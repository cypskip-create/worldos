use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;
use uuid::Uuid;
use worldos_api::build_router;
use worldos_api::state::AppState;
use worldos_db::{connect_pool, run_migrations};
use worldos_sim::{default_engine, MODEL_ID, MODEL_VERSION};
use worldos_worker::{LocalFsArtifactStore, WorkerConfig, WorkerRuntime};

fn admin_database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok()
}

fn app_database_url() -> Option<String> {
    let admin = admin_database_url()?;
    Some(admin.replace(
        "postgres://worldos:worldos_dev_password@",
        "postgres://worldos_app:worldos_app_dev_password@",
    ))
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024).await.unwrap();
    let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, parsed)
}

#[tokio::test]
async fn cp4_api_auth_owasp_rls_4_world_experiment_and_reproduce_integration() {
    let Some(admin_url) = admin_database_url() else {
        eprintln!("Skipping CP-4 live Postgres API test: DATABASE_URL not set");
        return;
    };
    let app_url = app_database_url().unwrap();

    let admin_pool = connect_pool(&admin_url, 4).await.expect("admin pool");
    run_migrations(&admin_pool).await.expect("migrations");
    let app_pool = connect_pool(&app_url, 12).await.expect("app pool");

    let engine = Arc::new(default_engine());
    let state = AppState::new(
        app_pool.clone(),
        engine.clone(),
        "cp4_test_jwt_secret_at_least_32_bytes_long".into(),
        "http://localhost:5173".into(),
    );
    let app = build_router(state);

    // 1. Health & OpenAPI 3.1 contract checks.
    let (st, health) = send_json(&app, Method::GET, "/health", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(health["database"], true);

    let (st, spec) = send_json(&app, Method::GET, "/api/v1/openapi.json", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(spec["openapi"], "3.1.0");

    // 2. OWASP Unauthenticated & Forged-Token negative checks.
    let (st, _) = send_json(&app, Method::GET, "/api/v1/worlds", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _) = send_json(&app, Method::GET, "/api/v1/worlds", Some("forged.jwt.token"), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // 3. Register Tenant A (rejecting weak password first per OWASP ASVS).
    let email_a = format!("alice_{}@worldos.test", Uuid::new_v4());
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email_a,
            "display_name": "Alice Economist",
            "password": "short",
            "workspace_name": "Alice Lab",
            "universe_kind": "RESEARCH"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, reg_a) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email_a,
            "display_name": "Alice Economist",
            "password": "StrongPassword!2026",
            "workspace_name": "Alice Lab",
            "universe_kind": "RESEARCH"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let token_a = reg_a["access_token"].as_str().unwrap().to_string();

    // Verify Argon2id login & wrong password rejection.
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": email_a, "password": "WrongPassword!2026" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, login_a) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": email_a, "password": "StrongPassword!2026" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(login_a["access_token"].as_str().is_some());

    // Register Tenant B to test strict cross-tenant RLS isolation over HTTP.
    let email_b = format!("bob_{}@worldos.test", Uuid::new_v4());
    let (st, reg_b) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email_b,
            "display_name": "Bob Ministry",
            "password": "AnotherStrongPassword!2026",
            "workspace_name": "Treasury Sandbox",
            "universe_kind": "GOVERNMENT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let token_b = reg_b["access_token"].as_str().unwrap().to_string();

    // 4. Inspect registered models & create an immutable Synthetic Baseline world in Tenant A.
    let (st, models) = send_json(&app, Method::GET, "/api/v1/models", Some(&token_a), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(models.as_array().unwrap()[0]["model_id"], MODEL_ID);

    let (st, base_resp) = send_json(
        &app,
        Method::POST,
        "/api/v1/worlds/synthetic-baseline",
        Some(&token_a),
        Some(json!({ "name": "API Synthetic Baseline", "immutable": true })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let base_world_id = base_resp["world"]["world_id"].as_str().unwrap().to_string();
    assert_eq!(base_resp["world"]["epistemic_status"], "SYNTHETIC");
    assert_eq!(base_resp["world"]["is_immutable"], true);

    // Mutating immutable baseline over HTTP MUST return 403 Forbidden.
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/worlds/{base_world_id}/entities"),
        Some(&token_a),
        Some(json!({
            "entity_type": "policy",
            "display_name": "Illegal Baseline Edit",
            "attributes": {}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 5. Reject invalid scenario parameter with 400 Bad Request.
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/experiments",
        Some(&token_a),
        Some(json!({
            "name": "Invalid Param Test",
            "baseline_world_id": base_world_id,
            "model_id": MODEL_ID,
            "model_version": MODEL_VERSION,
            "horizon_ticks": 12,
            "seed": 42,
            "scenarios": [{
                "label": "Bad Rate",
                "initial_overrides": { "gov.corporate_tax_rate": "9.99" }
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 6. Launch valid 4-world Parallel Realities Experiment over HTTP!
    let (st, exp_resp) = send_json(
        &app,
        Method::POST,
        "/api/v1/experiments",
        Some(&token_a),
        Some(json!({
            "name": "CP-4 Fiscal Policy Comparison",
            "baseline_world_id": base_world_id,
            "model_id": MODEL_ID,
            "model_version": MODEL_VERSION,
            "horizon_ticks": 18,
            "seed": 42,
            "snapshot_interval": 6,
            "scenarios": [
                { "label": "World A: Baseline", "initial_overrides": {} },
                { "label": "World B: Corp Tax 45%", "initial_overrides": { "gov.corporate_tax_rate": "0.45" } },
                { "label": "World C: Corp Tax 45% + SME Shield", "initial_overrides": { "gov.corporate_tax_rate": "0.45", "gov.small_business_exemption_threshold": "4000" } },
                { "label": "World D: Fuel/Input Tax +20%", "initial_overrides": { "gov.fuel_or_input_tax_rate": "0.20" } }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let runs = exp_resp["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 4);

    // 7. Drain queued jobs via `worldos-worker`, then inspect results & verify reproducibility over HTTP.
    let artifact_dir = std::env::temp_dir().join(format!("worldos_cp4_artifacts_{}", Uuid::new_v4()));
    let worker = WorkerRuntime::new(
        app_pool.clone(),
        engine.clone(),
        Arc::new(LocalFsArtifactStore::new(&artifact_dir)),
        WorkerConfig {
            worker_id: "cp4-api-test-worker".into(),
            max_concurrency: 4,
            max_horizon_ticks: 600,
            run_timeout: Duration::from_secs(30),
            poll_interval: Duration::from_millis(50),
        },
    );
    worker.drain_queue_concurrently().await.expect("worker drain");

    let run_a_id = runs[0]["run_id"].as_str().unwrap();
    let run_d_id = runs[3]["run_id"].as_str().unwrap();

    let (st, detail_a) = send_json(&app, Method::GET, &format!("/api/v1/runs/{run_a_id}"), Some(&token_a), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_a["run"]["status"], "COMPLETED");
    assert_eq!(detail_a["metrics"].as_array().unwrap().len(), 18);

    let (st, detail_d) = send_json(&app, Method::GET, &format!("/api/v1/runs/{run_d_id}"), Some(&token_a), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_d["run"]["status"], "COMPLETED");

    let cpi_a: f64 = detail_a["metrics"].as_array().unwrap().last().unwrap()["cpi_index"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let cpi_d: f64 = detail_d["metrics"].as_array().unwrap().last().unwrap()["cpi_index"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(cpi_d > cpi_a, "expected Fuel Tax CPI ({cpi_d}) > Baseline CPI ({cpi_a})");

    // Verify bit-for-bit reproducibility endpoint over HTTP.
    let (st, repro) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/runs/{run_d_id}/reproduce"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(repro["matched"], true);

    // 8. OWASP CROSS-TENANT ISOLATION CHECK: Tenant B MUST get 404 on Tenant A's world & run!
    let (st, _) = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/worlds/{base_world_id}"),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/runs/{run_a_id}"),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(&artifact_dir);
}
