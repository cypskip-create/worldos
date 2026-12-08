use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::routes::worlds_routes::WorldDetailResponse;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use worldos_db::worlds_repo::{create_world_with_snapshot, list_world_snapshots};
use worldos_domain::{DataClassification, EpistemicStatus, WorldKind, WorldMetadata};
use worldos_ingest::{
    build_country_anchored_snapshot, get_country_macro_profile, ingest_world_bank_country,
    list_ingested_countries, CountryMacroProfile,
};

#[derive(Debug, Deserialize)]
pub struct IngestCountryRequest {
    pub country_iso3: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCountryWorldRequest {
    pub country_iso3: String,
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IngestedCountrySummary {
    pub country_iso3: String,
    pub country_name: String,
    pub observation_count: i64,
}

pub async fn ingest_country(
    user: AuthUser,
    State(state): State<AppState>,
    Json(req): Json<IngestCountryRequest>,
) -> Result<Json<CountryMacroProfile>, ApiError> {
    user.require_modeler_or_above()?;
    let profile = ingest_world_bank_country(&state.pool, &req.country_iso3).await?;
    Ok(Json(profile))
}

pub async fn get_country_profile(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(iso3): Path<String>,
) -> Result<Json<CountryMacroProfile>, ApiError> {
    let profile = get_country_macro_profile(&state.pool, &iso3).await?;
    Ok(Json(profile))
}

pub async fn list_countries(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<IngestedCountrySummary>>, ApiError> {
    let rows = list_ingested_countries(&state.pool).await?;
    Ok(Json(
        rows.into_iter()
            .map(|(iso3, name, cnt)| IngestedCountrySummary {
                country_iso3: iso3,
                country_name: name,
                observation_count: cnt,
            })
            .collect(),
    ))
}

/// Bridges real-world World Bank verified data into an immutable Country-Anchored Baseline World
/// ready for Copy-on-Write cloning and Parallel Realities simulation.
pub async fn create_world_from_country(
    user: AuthUser,
    State(state): State<AppState>,
    Json(req): Json<CreateCountryWorldRequest>,
) -> Result<(StatusCode, Json<WorldDetailResponse>), ApiError> {
    user.require_modeler_or_above()?;
    let iso3 = req.country_iso3.trim().to_uppercase();

    let profile = match get_country_macro_profile(&state.pool, &iso3).await {
        Ok(p) => p,
        Err(_) => ingest_world_bank_country(&state.pool, &iso3).await?,
    };

    let ctx = user.tenant_ctx();
    let world_id = Uuid::new_v4();
    let snap = build_country_anchored_snapshot(world_id, Uuid::new_v4(), &profile);

    let world_name = req
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{} ({}) — World Bank Anchored Baseline", profile.country_name, profile.country_iso3));

    let meta = WorldMetadata {
        world_id,
        tenant_id: user.tenant_id,
        name: world_name,
        description: format!(
            "Country-anchored simulation baseline calibrated from {} live World Bank API v2 verified observations ({}). Micro-agent cohorts remain scaled synthetic proxies.",
            profile.total_observations, profile.license_code
        ),
        world_kind: WorldKind::RealityBaseline,
        is_immutable: true,
        parent_world_id: None,
        parent_snapshot_id: None,
        fork_tick: None,
        default_currency: snap.default_currency.clone(),
        calendar_system: "ISO_8601".into(),
        epistemic_status: EpistemicStatus::StatisticalEstimate,
        classification: DataClassification::PublicOpen,
        created_at: Utc::now(),
    };

    create_world_with_snapshot(&state.pool, ctx, &meta, &snap).await?;
    let snapshots = list_world_snapshots(&state.pool, ctx, world_id).await?;

    Ok((
        StatusCode::CREATED,
        Json(WorldDetailResponse {
            world: meta,
            entity_count: snap.entities.len(),
            snapshots,
        }),
    ))
}
