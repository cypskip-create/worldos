pub mod auth;
pub mod error;
pub mod openapi;
pub mod rate_limit;
pub mod routes;
pub mod state;

use crate::openapi::openapi_spec;
use crate::routes::{
    auth_routes, experiments_routes, intelligence_routes, runs_routes, worlds_routes,
};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{HeaderValue, Method};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

async fn health_check(State(state): State<AppState>) -> Json<Value> {
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await
        .is_ok();
    Json(json!({
        "service": "worldos-api",
        "status": if db_ok { "ok" } else { "degraded" },
        "database": db_ok,
    }))
}

pub fn build_router(state: AppState) -> Router {
    let cors = match HeaderValue::from_str(&state.cors_origin) {
        Ok(origin) => CorsLayer::new()
            .allow_origin(origin)
            .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
            .allow_headers(Any),
        Err(_) => CorsLayer::new()
            .allow_origin(Any)
            .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
            .allow_headers(Any),
    };

    let api_v1 = Router::new()
        .route("/openapi.json", get(openapi_spec))
        .route("/auth/register", post(auth_routes::register))
        .route("/auth/login", post(auth_routes::login))
        .route("/auth/me", get(auth_routes::me))
        .route("/models", get(worlds_routes::list_models))
        .route("/worlds", get(worlds_routes::list_tenant_worlds))
        .route(
            "/worlds/synthetic-baseline",
            post(worlds_routes::create_synthetic_baseline),
        )
        .route(
            "/worlds/from-country",
            post(intelligence_routes::create_world_from_country),
        )
        .route(
            "/intelligence/ingest",
            post(intelligence_routes::ingest_country),
        )
        .route(
            "/intelligence/countries",
            get(intelligence_routes::list_countries),
        )
        .route(
            "/intelligence/countries/{iso3}",
            get(intelligence_routes::get_country_profile),
        )
        .route("/worlds/{world_id}", get(worlds_routes::get_world_detail))
        .route(
            "/worlds/{world_id}/entities",
            get(worlds_routes::get_world_entities).post(worlds_routes::upsert_world_entity),
        )
        .route(
            "/worlds/{world_id}/clone",
            post(worlds_routes::clone_world_handler),
        )
        .route(
            "/worlds/{world_a}/diff/{world_b}",
            get(worlds_routes::diff_two_worlds),
        )
        .route(
            "/experiments",
            post(experiments_routes::create_parallel_experiment),
        )
        .route("/runs", get(runs_routes::list_runs))
        .route("/runs/{run_id}", get(runs_routes::get_run_detail))
        .route(
            "/runs/{run_id}/reproduce",
            post(runs_routes::verify_run_reproducibility),
        )
        .route("/ws/runs/{run_id}", get(runs_routes::ws_run_status));

    Router::new()
        .route("/health", get(health_check))
        .nest("/api/v1", api_v1)
        .layer(RequestBodyLimitLayer::new(2 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
