use crate::error::WorkerError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use worldos_db::audit_repo::append_audit_event;
use worldos_db::runs_repo::{get_run_with_metrics, get_scenario_by_id};
use worldos_db::worlds_repo::resolve_world_snapshot;
use worldos_db::{begin_tenant_tx, DbError, TenantContext};
use worldos_sim::SimulationEngine;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReproducibilityCheckReport {
    pub run_id: Uuid,
    pub scenario_id: Uuid,
    pub original_output_sha256: String,
    pub recomputed_output_sha256: String,
    pub matched: bool,
}

/// Re-executes a completed simulation run from its stored baseline snapshot, scenario config,
/// and seed, asserting bit-for-bit SHA-256 output parity and recording an immutable audit entry.
pub async fn reproduce_run(
    pool: &PgPool,
    ctx: TenantContext,
    engine: Arc<SimulationEngine>,
    run_id: Uuid,
) -> Result<ReproducibilityCheckReport, WorkerError> {
    let (status_rec, _) = get_run_with_metrics(pool, ctx, run_id)
        .await?
        .ok_or_else(|| DbError::NotFound(format!("simulation run {run_id}")))?;

    let original_hash = status_rec.output_sha256.ok_or_else(|| {
        DbError::InvalidState(format!(
            "run {run_id} has status '{}' and no stored output_sha256",
            status_rec.status
        ))
    })?;

    let scenario = get_scenario_by_id(pool, ctx, status_rec.scenario_id)
        .await?
        .ok_or_else(|| DbError::NotFound(format!("scenario {}", status_rec.scenario_id)))?;

    let baseline_snapshot = resolve_world_snapshot(pool, ctx, status_rec.world_id).await?;

    let rerun = tokio::task::spawn_blocking(move || engine.run(&baseline_snapshot, &scenario))
        .await
        .map_err(|e| WorkerError::TaskJoin(e.to_string()))??;

    let recomputed_hash = rerun.manifest.output_sha256;
    let matched = recomputed_hash == original_hash;

    let mut tx = begin_tenant_tx(pool, ctx).await?;
    append_audit_event(
        &mut tx,
        ctx,
        "RUN_REPRODUCIBILITY_VERIFIED",
        "simulation_run",
        Some(run_id),
        json!({
            "scenario_id": status_rec.scenario_id,
            "original_output_sha256": original_hash,
            "recomputed_output_sha256": recomputed_hash,
            "matched": matched,
        }),
    )
    .await?;
    tx.commit().await.map_err(DbError::from)?;

    Ok(ReproducibilityCheckReport {
        run_id,
        scenario_id: status_rec.scenario_id,
        original_output_sha256: original_hash,
        recomputed_output_sha256: recomputed_hash,
        matched,
    })
}
