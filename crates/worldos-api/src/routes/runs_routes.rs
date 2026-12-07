use crate::auth::{verify_jwt, AuthUser};
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;
use worldos_db::runs_repo::{get_run_with_metrics, list_runs_for_tenant, RunStatusRecord};
use worldos_domain::TickMetrics;
use worldos_worker::{reproduce_run, ReproducibilityCheckReport};

#[derive(Debug, Deserialize)]
pub struct ListRunsQuery {
    pub world_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct WsAuthQuery {
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct RunDetailResponse {
    pub run: RunStatusRecord,
    pub metrics: Vec<TickMetrics>,
}

pub async fn list_runs(
    user: AuthUser,
    State(state): State<AppState>,
    Query(query): Query<ListRunsQuery>,
) -> Result<Json<Vec<RunStatusRecord>>, ApiError> {
    let runs = list_runs_for_tenant(&state.pool, user.tenant_ctx(), query.world_id).await?;
    Ok(Json(runs))
}

pub async fn get_run_detail(
    user: AuthUser,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
) -> Result<Json<RunDetailResponse>, ApiError> {
    let (run, metrics) = get_run_with_metrics(&state.pool, user.tenant_ctx(), run_id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("run {run_id} not found")))?;
    Ok(Json(RunDetailResponse { run, metrics }))
}

pub async fn verify_run_reproducibility(
    user: AuthUser,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
) -> Result<Json<ReproducibilityCheckReport>, ApiError> {
    let report = reproduce_run(
        &state.pool,
        user.tenant_ctx(),
        state.engine.clone(),
        run_id,
    )
    .await?;
    Ok(Json(report))
}

/// WebSocket endpoint streaming live run status transitions until `COMPLETED` or `FAILED`.
pub async fn ws_run_status(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
    Query(q): Query<WsAuthQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let user = verify_jwt(&state.jwt_secret, &q.token)?;
    Ok(ws.on_upgrade(move |socket| stream_run_status(socket, state, user, run_id)))
}

async fn stream_run_status(
    mut socket: WebSocket,
    state: AppState,
    user: AuthUser,
    run_id: Uuid,
) {
    let mut last_status = String::new();
    for _ in 0..120 {
        match get_run_with_metrics(&state.pool, user.tenant_ctx(), run_id).await {
            Ok(Some((rec, metrics))) => {
                if rec.status != last_status {
                    last_status = rec.status.clone();
                    let payload = serde_json::json!({
                        "run_id": rec.run_id,
                        "status": rec.status,
                        "ticks_completed": metrics.len(),
                        "output_sha256": rec.output_sha256,
                        "error_message": rec.error_message,
                    });
                    if socket
                        .send(Message::Text(payload.to_string().into()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                    if rec.status == "COMPLETED" || rec.status == "FAILED" {
                        break;
                    }
                }
            }
            Ok(None) => {
                let _ = socket
                    .send(Message::Text(
                        serde_json::json!({"error": "not_found"}).to_string().into(),
                    ))
                    .await;
                break;
            }
            Err(_) => break,
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}
