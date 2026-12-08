use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Row};
use std::collections::BTreeMap;
use std::str::FromStr;
use thiserror::Error;
use uuid::Uuid;
use worldos_db::worlds_repo::insert_provenance;
use worldos_db::DbError;
use worldos_domain::{
    EntityRecord, EntityType, EpistemicStatus, ProvenanceRecord, WorldSnapshot,
};
use worldos_sim::create_synthetic_baseline_snapshot;

#[derive(Debug, Error)]
pub enum IngestError {
    #[error("HTTP connector error: {0}")]
    Http(String),

    #[error("database error: {0}")]
    Db(#[from] DbError),

    #[error("sqlx error: {0}")]
    Sqlx(#[from] sqlx::Error),

    #[error("invalid country ISO-3 code '{0}'")]
    InvalidCountryCode(String),

    #[error("external source returned no usable observations for {0}")]
    NoData(String),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct IndicatorSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub unit_code: &'static str,
}

/// Core global macroeconomic indicators fetched live from World Bank Indicators API v2.
/// Country-agnostic: works for any ISO-3 country code worldwide.
pub const CORE_INDICATORS: &[IndicatorSpec] = &[
    IndicatorSpec {
        code: "NY.GDP.MKTP.CD",
        label: "GDP (current US$)",
        unit_code: "USD",
    },
    IndicatorSpec {
        code: "NY.GDP.MKTP.KD.ZG",
        label: "GDP growth (annual %)",
        unit_code: "PCT",
    },
    IndicatorSpec {
        code: "FP.CPI.TOTL.ZG",
        label: "Inflation, consumer prices (annual %)",
        unit_code: "PCT",
    },
    IndicatorSpec {
        code: "SL.UEM.TOTL.ZS",
        label: "Unemployment (% of total labor force)",
        unit_code: "PCT",
    },
    IndicatorSpec {
        code: "GC.TAX.TOTL.GD.ZS",
        label: "Tax revenue (% of GDP)",
        unit_code: "PCT",
    },
    IndicatorSpec {
        code: "SP.POP.TOTL",
        label: "Population, total",
        unit_code: "COUNT",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservationRecord {
    pub observation_id: Uuid,
    pub country_iso3: String,
    pub country_name: String,
    pub indicator_code: String,
    pub indicator_name: String,
    pub observed_year: i32,
    pub value_numeric: Option<Decimal>,
    pub unit_code: String,
    pub epistemic_status: EpistemicStatus,
    pub source_name: String,
    pub source_uri: Option<String>,
    pub license_code: String,
    pub recorded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CountryMacroProfile {
    pub country_iso3: String,
    pub country_name: String,
    pub latest_by_indicator: BTreeMap<String, ObservationRecord>,
    pub recent_ledger: Vec<ObservationRecord>,
    pub total_observations: usize,
    pub source_name: String,
    pub license_code: String,
}

#[derive(Debug, Deserialize)]
struct WbCountryRef {
    value: String,
}

#[derive(Debug, Deserialize)]
struct WbDataPoint {
    country: WbCountryRef,
    date: String,
    value: Option<f64>,
}

async fn fetch_json_url(url: &str) -> Result<serde_json::Value, IngestError> {
    let output = tokio::process::Command::new("curl")
        .args([
            "-sS",
            "--fail",
            "--max-time",
            "15",
            "-H",
            "User-Agent: WORLDOS-Intelligence/0.1",
            url,
        ])
        .output()
        .await
        .map_err(|e| IngestError::Http(format!("failed to spawn curl: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(IngestError::Http(format!(
            "World Bank API request failed ({}): {}",
            output.status,
            stderr.trim()
        )));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// Fetches live verified macroeconomic indicators from the official World Bank Indicators API v2,
/// records full W3C PROV-O provenance, and appends bitemporal observations into PostgreSQL
/// without silently overwriting prior history.
pub async fn ingest_world_bank_country(
    pool: &PgPool,
    country_iso3: &str,
) -> Result<CountryMacroProfile, IngestError> {
    let iso3 = country_iso3.trim().to_uppercase();
    if iso3.len() != 3 || !iso3.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(IngestError::InvalidCountryCode(iso3));
    }

    // Fetch all 6 core indicators concurrently from World Bank Indicators API v2.
    let mut join_set = tokio::task::JoinSet::new();
    for spec in CORE_INDICATORS {
        let iso_clone = iso3.clone();
        join_set.spawn(async move {
            let url = format!(
                "https://api.worldbank.org/v2/country/{iso_clone}/indicator/{}?format=json&per_page=15",
                spec.code
            );
            let payload = fetch_json_url(&url).await.ok()?;
            Some((spec, url, payload))
        });
    }

    let mut fetched_points: Vec<(String, &'static IndicatorSpec, i32, Decimal, String)> = Vec::new();
    while let Some(res) = join_set.join_next().await {
        let Ok(Some((spec, url, payload))) = res else {
            continue;
        };
        let Some(rows_val) = payload.as_array().and_then(|arr| arr.get(1)) else {
            continue;
        };
        let Ok(points) = serde_json::from_value::<Vec<WbDataPoint>>(rows_val.clone()) else {
            continue;
        };

        for p in points {
            let Some(val_f64) = p.value else {
                continue;
            };
            let Ok(year) = p.date.parse::<i32>() else {
                continue;
            };
            if let Ok(dec_val) = Decimal::from_str(&format!("{val_f64:.4}")) {
                fetched_points.push((p.country.value.clone(), spec, year, dec_val, url.clone()));
            }
        }
    }

    if fetched_points.is_empty() {
        return Err(IngestError::NoData(iso3));
    }

    let prov_id = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    insert_provenance(
        &mut tx,
        None,
        &ProvenanceRecord {
            provenance_id: prov_id,
            source_name: "World Bank Indicators API v2".into(),
            source_uri: Some(format!("https://api.worldbank.org/v2/country/{iso3}/indicator/")),
            source_type: "official_api".into(),
            collected_at: Utc::now(),
            applicable_start: None,
            applicable_end: None,
            geographic_scope: iso3.clone(),
            methodology_notes: Some(
                "Live ingestion from World Bank Open Data Indicators API v2 (SDMX-aligned)".into(),
            ),
            license_code: "CC-BY-4.0".into(),
            reliability_score: Some(92),
            update_frequency: Some("P1Y".into()),
            uncertainty_notes: Some(
                "National accounts and tax-to-GDP ratios may lag 1-2 years and exclude informal-sector activity.".into(),
            ),
        },
    )
    .await?;

    for (cname, spec, year, val, _url) in &fetched_points {
        // Bitemporal update: mark prior assertion superseded instead of silently deleting it.
        sqlx::query(
            r#"
            UPDATE observations
            SET superseded_at = NOW()
            WHERE country_iso3 = $1 AND indicator_code = $2 AND observed_year = $3 AND superseded_at IS NULL
            "#,
        )
        .bind(&iso3)
        .bind(spec.code)
        .bind(*year)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO observations (
                observation_id, country_iso3, country_name, indicator_code, indicator_name,
                observed_year, value_numeric, unit_code, epistemic_status, classification, provenance_id
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'VERIFIED_OBSERVATION','PUBLIC_OPEN',$9)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(&iso3)
        .bind(cname)
        .bind(spec.code)
        .bind(spec.label)
        .bind(*year)
        .bind(*val)
        .bind(spec.unit_code)
        .bind(prov_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    get_country_macro_profile(pool, &iso3).await
}

pub async fn get_country_macro_profile(
    pool: &PgPool,
    country_iso3: &str,
) -> Result<CountryMacroProfile, IngestError> {
    let iso3 = country_iso3.trim().to_uppercase();
    let rows = sqlx::query(
        r#"
        SELECT o.observation_id, o.country_iso3, o.country_name, o.indicator_code,
               o.indicator_name, o.observed_year, o.value_numeric, o.unit_code,
               o.recorded_at, p.source_name, p.source_uri, p.license_code
        FROM observations o
        JOIN provenance_records p ON p.provenance_id = o.provenance_id
        WHERE o.country_iso3 = $1 AND o.superseded_at IS NULL
        ORDER BY o.observed_year DESC, o.indicator_code ASC
        LIMIT 120
        "#,
    )
    .bind(&iso3)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Err(IngestError::NoData(iso3));
    }

    let mut country_name = iso3.clone();
    let mut latest_by_indicator: BTreeMap<String, ObservationRecord> = BTreeMap::new();
    let mut recent_ledger = Vec::with_capacity(rows.len());

    for r in rows {
        let cname: String = r.try_get("country_name")?;
        country_name = cname.clone();
        let rec = ObservationRecord {
            observation_id: r.try_get("observation_id")?,
            country_iso3: r.try_get("country_iso3")?,
            country_name: cname,
            indicator_code: r.try_get("indicator_code")?,
            indicator_name: r.try_get("indicator_name")?,
            observed_year: r.try_get("observed_year")?,
            value_numeric: r.try_get("value_numeric")?,
            unit_code: r.try_get("unit_code")?,
            epistemic_status: EpistemicStatus::VerifiedObservation,
            source_name: r.try_get("source_name")?,
            source_uri: r.try_get("source_uri")?,
            license_code: r.try_get("license_code")?,
            recorded_at: r.try_get("recorded_at")?,
        };
        latest_by_indicator
            .entry(rec.indicator_code.clone())
            .or_insert_with(|| rec.clone());
        recent_ledger.push(rec);
    }

    let total_observations = recent_ledger.len();
    Ok(CountryMacroProfile {
        country_iso3: iso3,
        country_name,
        latest_by_indicator,
        recent_ledger,
        total_observations,
        source_name: "World Bank Indicators API v2".into(),
        license_code: "CC-BY-4.0".into(),
    })
}

pub async fn list_ingested_countries(pool: &PgPool) -> Result<Vec<(String, String, i64)>, IngestError> {
    let rows = sqlx::query(
        r#"
        SELECT country_iso3, MAX(country_name) AS country_name, COUNT(*) AS obs_count
        FROM observations
        WHERE superseded_at IS NULL
        GROUP BY country_iso3
        ORDER BY country_iso3 ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push((
            r.try_get("country_iso3")?,
            r.try_get("country_name")?,
            r.try_get("obs_count")?,
        ));
    }
    Ok(out)
}

/// Bridges Reality -> Simulation: initializes a country-anchored baseline `WorldSnapshot`
/// calibrated to the country's latest verified World Bank tax-to-GDP and inflation anchor
/// while transparently labeling its epistemic status as `STATISTICAL_ESTIMATE` (micro-agents
/// remain synthetic scaled representations).
pub fn build_country_anchored_snapshot(
    world_id: Uuid,
    snapshot_id: Uuid,
    profile: &CountryMacroProfile,
) -> WorldSnapshot {
    let mut snap = create_synthetic_baseline_snapshot(world_id, snapshot_id);
    snap.epistemic_status = EpistemicStatus::StatisticalEstimate;

    // Derive an empirically anchored effective corporate/fiscal parameter from live World Bank tax-to-GDP ratio
    // and input cost baseline from observed inflation, clamped cleanly inside validated model bounds.
    let tax_pct = profile
        .latest_by_indicator
        .get("GC.TAX.TOTL.GD.ZS")
        .and_then(|o| o.value_numeric)
        .unwrap_or(dec!(18.0));
    let inflation_pct = profile
        .latest_by_indicator
        .get("FP.CPI.TOTL.ZG")
        .and_then(|o| o.value_numeric)
        .unwrap_or(dec!(5.0));

    let anchored_corp_rate = ((tax_pct / dec!(100)) * dec!(1.25))
        .max(dec!(0.10))
        .min(dec!(0.45))
        .round_dp(2);
    let anchored_input_mult = (Decimal::ONE + (inflation_pct / dec!(100)).max(dec!(-0.10)).min(dec!(0.50)))
        .round_dp(2);

    if let Some(ref mut payload) = snap.model_state_payload {
        if let Some(policy) = payload.get_mut("policy").and_then(|p| p.as_object_mut()) {
            policy.insert("corporate_tax_rate".into(), json!(anchored_corp_rate.to_string()));
            policy.insert(
                "input_cost_shock_multiplier".into(),
                json!(anchored_input_mult.to_string()),
            );
        }
    }

    // Add a verified Country anchor entity carrying the real-world World Bank indicators.
    let country_entity_id = Uuid::new_v4();
    let provenance_id = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0002);
    let mut ext = BTreeMap::new();
    ext.insert("iso3166_a3".into(), profile.country_iso3.clone());

    let mut indicator_summary = serde_json::Map::new();
    for (code, obs) in &profile.latest_by_indicator {
        indicator_summary.insert(
            code.clone(),
            json!({
                "name": obs.indicator_name,
                "year": obs.observed_year,
                "value": obs.value_numeric.map(|v| v.to_string()),
                "unit": obs.unit_code,
                "epistemic_status": obs.epistemic_status,
                "source": obs.source_name,
            }),
        );
    }

    snap.entities.insert(
        country_entity_id,
        EntityRecord {
            entity_id: country_entity_id,
            entity_type: EntityType::Country,
            display_name: format!("{} ({})", profile.country_name, profile.country_iso3),
            external_codes: ext,
            epistemic_status: EpistemicStatus::VerifiedObservation,
            provenance_id,
            attributes: json!({
                "iso3": profile.country_iso3,
                "anchored_corporate_tax_rate": anchored_corp_rate.to_string(),
                "anchored_input_cost_multiplier": anchored_input_mult.to_string(),
                "verified_indicators": indicator_summary,
                "calibration_note": "Macro policy anchors derived from live World Bank API v2 observations; underlying 200-household/12-firm micro-agents remain synthetic scaled cohorts."
            }),
        },
    );

    snap
}
