use crate::audit_repo::append_audit_event;
use crate::error::DbError;
use crate::rls::{begin_tenant_tx, begin_worker_tx, TenantContext};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Row};
use uuid::Uuid;
use worldos_domain::{
    canonical_sha256, DataClassification, EpistemicStatus, ScenarioConfig, SimulationResult,
    TickMetrics, WorldSnapshot,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedRunJob {
    pub run_id: Uuid,
    pub scenario_id: Uuid,
    pub world_id: Uuid,
    pub tenant_id: Uuid,
    pub classification: DataClassification,
    pub config: ScenarioConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunStatusRecord {
    pub run_id: Uuid,
    pub scenario_id: Uuid,
    pub world_id: Uuid,
    pub status: String,
    pub input_sha256: Option<String>,
    pub output_sha256: Option<String>,
    pub manifest_json: Option<serde_json::Value>,
    pub explainability_json: Option<serde_json::Value>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

fn enum_to_str<T: Serialize>(v: &T) -> Result<String, DbError> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(DbError::InvalidState(format!("expected enum string, got {other}"))),
    }
}

pub async fn create_scenario_and_enqueue_run(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
    config: &ScenarioConfig,
    classification: DataClassification,
) -> Result<Uuid, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let class_s = enum_to_str(&classification)?;
    let overrides_json = serde_json::to_value(&config.initial_overrides)?;
    let events_json = serde_json::to_value(&config.scheduled_events)?;

    sqlx::query(
        r#"
        INSERT INTO scenarios (
            scenario_id, tenant_id, world_id, label, model_id, model_version,
            horizon_ticks, seed, snapshot_interval, initial_overrides,
            scheduled_events, classification, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
        "#,
    )
    .bind(config.scenario_id)
    .bind(ctx.tenant_id)
    .bind(world_id)
    .bind(&config.label)
    .bind(&config.model_id)
    .bind(&config.model_version)
    .bind(config.horizon_ticks as i64)
    .bind(config.seed as i64)
    .bind(config.snapshot_interval as i64)
    .bind(&overrides_json)
    .bind(&events_json)
    .bind(&class_s)
    .bind(ctx.actor_id)
    .execute(&mut *tx)
    .await?;

    let run_id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO simulation_runs (
            run_id, scenario_id, world_id, tenant_id, status, classification
        )
        VALUES ($1,$2,$3,$4,'QUEUED',$5)
        "#,
    )
    .bind(run_id)
    .bind(config.scenario_id)
    .bind(world_id)
    .bind(ctx.tenant_id)
    .bind(&class_s)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        ctx,
        "SIMULATION_RUN_ENQUEUED",
        "simulation_run",
        Some(run_id),
        json!({
            "scenario_id": config.scenario_id,
            "world_id": world_id,
            "model_id": config.model_id,
            "model_version": config.model_version,
            "horizon_ticks": config.horizon_ticks,
            "seed": config.seed,
        }),
    )
    .await?;

    tx.commit().await?;
    Ok(run_id)
}

/// Atomically claims the oldest queued simulation run using `FOR UPDATE SKIP LOCKED`
/// so concurrent `worldos-worker` processes never double-execute the same job.
pub async fn claim_next_queued_run(
    pool: &PgPool,
    worker_id: &str,
) -> Result<Option<QueuedRunJob>, DbError> {
    let mut tx = begin_worker_tx(pool).await?;

    let claimed = sqlx::query(
        r#"
        WITH next_job AS (
            SELECT run_id
            FROM simulation_runs
            WHERE status = 'QUEUED'
            ORDER BY created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE simulation_runs r
        SET status = 'RUNNING', claimed_by = $1, claimed_at = NOW()
        FROM next_job
        WHERE r.run_id = next_job.run_id
        RETURNING r.run_id, r.scenario_id, r.world_id, r.tenant_id, r.classification
        "#,
    )
    .bind(worker_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = claimed else {
        tx.commit().await?;
        return Ok(None);
    };

    let run_id: Uuid = row.try_get("run_id")?;
    let scenario_id: Uuid = row.try_get("scenario_id")?;
    let world_id: Uuid = row.try_get("world_id")?;
    let tenant_id: Uuid = row.try_get("tenant_id")?;
    let class_s: String = row.try_get("classification")?;
    let classification: DataClassification =
        serde_json::from_value(serde_json::Value::String(class_s))?;

    // Set tenant context to read scenario row cleanly under RLS.
    sqlx::query("SELECT set_config('app.current_tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;

    let s_row = sqlx::query(
        r#"
        SELECT label, model_id, model_version, horizon_ticks, seed,
               snapshot_interval, initial_overrides, scheduled_events
        FROM scenarios
        WHERE scenario_id = $1
        "#,
    )
    .bind(scenario_id)
    .fetch_one(&mut *tx)
    .await?;

    let horizon_ticks: i64 = s_row.try_get("horizon_ticks")?;
    let seed: i64 = s_row.try_get("seed")?;
    let snapshot_interval: i64 = s_row.try_get("snapshot_interval")?;

    let config = ScenarioConfig {
        scenario_id,
        label: s_row.try_get("label")?,
        model_id: s_row.try_get("model_id")?,
        model_version: s_row.try_get("model_version")?,
        horizon_ticks: horizon_ticks as u64,
        seed: seed as u64,
        snapshot_interval: snapshot_interval as u64,
        initial_overrides: serde_json::from_value(s_row.try_get("initial_overrides")?)?,
        scheduled_events: serde_json::from_value(s_row.try_get("scheduled_events")?)?,
    };

    tx.commit().await?;
    Ok(Some(QueuedRunJob {
        run_id,
        scenario_id,
        world_id,
        tenant_id,
        classification,
        config,
    }))
}

/// Persists completed simulation results, tick metrics, and checkpoint snapshots atomically.
pub async fn complete_run(
    pool: &PgPool,
    job: &QueuedRunJob,
    baseline_snapshot: &WorldSnapshot,
    result: &SimulationResult,
) -> Result<(), DbError> {
    let mut tx = begin_worker_tx(pool).await?;
    sqlx::query("SELECT set_config('app.current_tenant_id', $1, true)")
        .bind(job.tenant_id.to_string())
        .execute(&mut *tx)
        .await?;

    let class_s = enum_to_str(&job.classification)?;
    let manifest_json = serde_json::to_value(&result.manifest)?;
    let explain_json = serde_json::to_value(&result.explainability)?;

    sqlx::query(
        r#"
        UPDATE simulation_runs
        SET status = 'COMPLETED',
            completed_at = NOW(),
            input_sha256 = $2,
            output_sha256 = $3,
            manifest_json = $4,
            explainability_json = $5
        WHERE run_id = $1
        "#,
    )
    .bind(job.run_id)
    .bind(&result.manifest.input_sha256)
    .bind(&result.manifest.output_sha256)
    .bind(&manifest_json)
    .bind(&explain_json)
    .execute(&mut *tx)
    .await?;

    for m in &result.tick_metrics {
        let m_json = serde_json::to_value(m)?;
        sqlx::query(
            r#"
            INSERT INTO run_metrics (
                run_id, tenant_id, tick, classification,
                cpi_index, gdp_real, unemployment_rate_pct,
                gov_revenue, conservation_delta, metrics_json
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
            ON CONFLICT (run_id, tick) DO UPDATE SET metrics_json = EXCLUDED.metrics_json
            "#,
        )
        .bind(job.run_id)
        .bind(job.tenant_id)
        .bind(m.tick as i64)
        .bind(&class_s)
        .bind(m.cpi_index)
        .bind(m.gdp_real)
        .bind(m.unemployment_rate_pct)
        .bind(m.gov_revenue)
        .bind(m.conservation_delta)
        .bind(&m_json)
        .execute(&mut *tx)
        .await?;
    }

    // Persist periodic tick snapshots so the world can be rewound & forked mid-run.
    let ep_s = enum_to_str(&EpistemicStatus::ModelProjection)?;
    for (&tick, payload) in &result.checkpoints {
        if tick == baseline_snapshot.tick {
            continue;
        }
        let snap = WorldSnapshot {
            snapshot_id: Uuid::new_v4(),
            world_id: job.world_id,
            tick,
            default_currency: baseline_snapshot.default_currency.clone(),
            epistemic_status: EpistemicStatus::ModelProjection,
            entities: baseline_snapshot.entities.clone(),
            model_state_payload: Some(payload.clone()),
        };
        let snap_hash = canonical_sha256(&snap)?;
        let snap_json = serde_json::to_value(&snap)?;
        sqlx::query(
            r#"
            INSERT INTO world_snapshots (
                snapshot_id, world_id, tenant_id, tick, snapshot_sha256,
                epistemic_status, classification, payload_json
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
            ON CONFLICT (world_id, tick) DO NOTHING
            "#,
        )
        .bind(snap.snapshot_id)
        .bind(job.world_id)
        .bind(job.tenant_id)
        .bind(tick as i64)
        .bind(&snap_hash)
        .bind(&ep_s)
        .bind(&class_s)
        .bind(&snap_json)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn fail_run(pool: &PgPool, run_id: Uuid, error_message: &str) -> Result<(), DbError> {
    let mut tx = begin_worker_tx(pool).await?;
    sqlx::query(
        "UPDATE simulation_runs SET status = 'FAILED', completed_at = NOW(), error_message = $2 WHERE run_id = $1",
    )
    .bind(run_id)
    .bind(error_message)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn get_scenario_by_id(
    pool: &PgPool,
    ctx: TenantContext,
    scenario_id: Uuid,
) -> Result<Option<ScenarioConfig>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let row = sqlx::query(
        r#"
        SELECT label, model_id, model_version, horizon_ticks, seed,
               snapshot_interval, initial_overrides, scheduled_events
        FROM scenarios
        WHERE scenario_id = $1
        "#,
    )
    .bind(scenario_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let Some(s_row) = row else {
        return Ok(None);
    };
    let horizon_ticks: i64 = s_row.try_get("horizon_ticks")?;
    let seed: i64 = s_row.try_get("seed")?;
    let snapshot_interval: i64 = s_row.try_get("snapshot_interval")?;

    Ok(Some(ScenarioConfig {
        scenario_id,
        label: s_row.try_get("label")?,
        model_id: s_row.try_get("model_id")?,
        model_version: s_row.try_get("model_version")?,
        horizon_ticks: horizon_ticks as u64,
        seed: seed as u64,
        snapshot_interval: snapshot_interval as u64,
        initial_overrides: serde_json::from_value(s_row.try_get("initial_overrides")?)?,
        scheduled_events: serde_json::from_value(s_row.try_get("scheduled_events")?)?,
    }))
}

pub async fn list_runs_for_tenant(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Option<Uuid>,
) -> Result<Vec<RunStatusRecord>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let rows = if let Some(wid) = world_id {
        sqlx::query(
            r#"
            SELECT run_id, scenario_id, world_id, status, input_sha256, output_sha256,
                   manifest_json, explainability_json, error_message, created_at, completed_at
            FROM simulation_runs
            WHERE world_id = $1
            ORDER BY created_at DESC
            LIMIT 100
            "#,
        )
        .bind(wid)
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query(
            r#"
            SELECT run_id, scenario_id, world_id, status, input_sha256, output_sha256,
                   manifest_json, explainability_json, error_message, created_at, completed_at
            FROM simulation_runs
            ORDER BY created_at DESC
            LIMIT 100
            "#,
        )
        .fetch_all(&mut *tx)
        .await?
    };
    tx.commit().await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push(RunStatusRecord {
            run_id: r.try_get("run_id")?,
            scenario_id: r.try_get("scenario_id")?,
            world_id: r.try_get("world_id")?,
            status: r.try_get("status")?,
            input_sha256: r.try_get("input_sha256")?,
            output_sha256: r.try_get("output_sha256")?,
            manifest_json: r.try_get("manifest_json")?,
            explainability_json: r.try_get("explainability_json")?,
            error_message: r.try_get("error_message")?,
            created_at: r.try_get("created_at")?,
            completed_at: r.try_get("completed_at")?,
        });
    }
    Ok(out)
}

pub async fn get_run_with_metrics(
    pool: &PgPool,
    ctx: TenantContext,
    run_id: Uuid,
) -> Result<Option<(RunStatusRecord, Vec<TickMetrics>)>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    let row = sqlx::query(
        r#"
        SELECT run_id, scenario_id, world_id, status, input_sha256, output_sha256,
               manifest_json, explainability_json, error_message, created_at, completed_at
        FROM simulation_runs
        WHERE run_id = $1
        "#,
    )
    .bind(run_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(r) = row else {
        tx.commit().await?;
        return Ok(None);
    };

    let status_rec = RunStatusRecord {
        run_id: r.try_get("run_id")?,
        scenario_id: r.try_get("scenario_id")?,
        world_id: r.try_get("world_id")?,
        status: r.try_get("status")?,
        input_sha256: r.try_get("input_sha256")?,
        output_sha256: r.try_get("output_sha256")?,
        manifest_json: r.try_get("manifest_json")?,
        explainability_json: r.try_get("explainability_json")?,
        error_message: r.try_get("error_message")?,
        created_at: r.try_get("created_at")?,
        completed_at: r.try_get("completed_at")?,
    };

    let m_rows = sqlx::query(
        "SELECT metrics_json FROM run_metrics WHERE run_id = $1 ORDER BY tick ASC",
    )
    .bind(run_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut metrics = Vec::with_capacity(m_rows.len());
    for mr in m_rows {
        let mj: serde_json::Value = mr.try_get("metrics_json")?;
        metrics.push(serde_json::from_value(mj)?);
    }

    Ok(Some((status_rec, metrics)))
}
