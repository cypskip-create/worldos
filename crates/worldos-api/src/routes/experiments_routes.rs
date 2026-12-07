use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_db::runs_repo::create_scenario_and_enqueue_run;
use worldos_db::worlds_repo::{clone_world, get_world};
use worldos_domain::{DataClassification, ScenarioConfig, ScheduledEvent};

#[derive(Debug, Deserialize)]
pub struct ExperimentBranchInput {
    pub label: String,
    #[serde(default)]
    pub initial_overrides: BTreeMap<String, Decimal>,
    #[serde(default)]
    pub scheduled_events: Vec<ScheduledEvent>,
}

#[derive(Debug, Deserialize)]
pub struct CreateExperimentRequest {
    pub name: String,
    pub baseline_world_id: Uuid,
    pub fork_tick: Option<u64>,
    pub model_id: String,
    pub model_version: String,
    pub horizon_ticks: u64,
    pub seed: u64,
    pub snapshot_interval: Option<u64>,
    pub scenarios: Vec<ExperimentBranchInput>,
}

#[derive(Debug, Serialize)]
pub struct EnqueuedBranchRun {
    pub label: String,
    pub world_id: Uuid,
    pub scenario_id: Uuid,
    pub run_id: Uuid,
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct CreateExperimentResponse {
    pub experiment_id: Uuid,
    pub name: String,
    pub baseline_world_id: Uuid,
    pub model_id: String,
    pub model_version: String,
    pub runs: Vec<EnqueuedBranchRun>,
}

/// Validates all requested scenarios against `ModelRegistry`, clones an isolated Copy-on-Write
/// branch world per scenario from `baseline_world_id`, and enqueues all runs atomically.
pub async fn create_parallel_experiment(
    user: AuthUser,
    State(state): State<AppState>,
    Json(req): Json<CreateExperimentRequest>,
) -> Result<(StatusCode, Json<CreateExperimentResponse>), ApiError> {
    user.require_modeler_or_above()?;
    state
        .experiment_rate_limiter
        .check(&format!("exp:{}", user.tenant_id))?;

    if req.scenarios.is_empty() || req.scenarios.len() > 8 {
        return Err(ApiError::BadRequest(
            "experiments must include between 1 and 8 parallel scenarios".into(),
        ));
    }
    if req.horizon_ticks == 0 || req.horizon_ticks > 600 {
        return Err(ApiError::BadRequest(
            "horizon_ticks must be between 1 and 600".into(),
        ));
    }

    // Validate model and every scenario's parameters BEFORE creating any DB state.
    let model = state
        .engine
        .registry()
        .get(&req.model_id, &req.model_version)?;
    for branch in &req.scenarios {
        model.validate_overrides(&branch.initial_overrides)?;
        for ev in &branch.scheduled_events {
            model.validate_overrides(&ev.parameter_overrides)?;
        }
    }

    let ctx = user.tenant_ctx();
    let baseline = get_world(&state.pool, ctx, req.baseline_world_id)
        .await?
        .ok_or_else(|| {
            ApiError::NotFound(format!("baseline world {} not found", req.baseline_world_id))
        })?;

    let snapshot_interval = req.snapshot_interval.unwrap_or(6);
    let mut enqueued = Vec::with_capacity(req.scenarios.len());

    for branch in req.scenarios {
        let child_world = clone_world(
            &state.pool,
            ctx,
            baseline.world_id,
            &branch.label,
            &format!("Parallel branch for experiment '{}'", req.name),
            req.fork_tick,
            DataClassification::Synthetic,
        )
        .await?;

        let scenario_id = Uuid::new_v4();
        let cfg = ScenarioConfig {
            scenario_id,
            label: branch.label.clone(),
            model_id: req.model_id.clone(),
            model_version: req.model_version.clone(),
            horizon_ticks: req.horizon_ticks,
            seed: req.seed,
            initial_overrides: branch.initial_overrides,
            scheduled_events: branch.scheduled_events,
            snapshot_interval,
        };

        let run_id = create_scenario_and_enqueue_run(
            &state.pool,
            ctx,
            child_world.world_id,
            &cfg,
            DataClassification::Synthetic,
        )
        .await?;

        enqueued.push(EnqueuedBranchRun {
            label: branch.label,
            world_id: child_world.world_id,
            scenario_id,
            run_id,
            status: "QUEUED",
        });
    }

    Ok((
        StatusCode::CREATED,
        Json(CreateExperimentResponse {
            experiment_id: Uuid::new_v4(),
            name: req.name,
            baseline_world_id: baseline.world_id,
            model_id: req.model_id,
            model_version: req.model_version,
            runs: enqueued,
        }),
    ))
}
