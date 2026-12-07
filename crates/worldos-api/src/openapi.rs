use axum::Json;
use serde_json::{json, Value};

/// Serves the canonical WORLDOS OpenAPI 3.1 contract document.
pub async fn openapi_spec() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "WORLDOS Control Plane API",
            "version": "0.1.0",
            "description": "Global Digital Twin, Programmable World Simulation and Decision Intelligence Platform API (Milestone 1)."
        },
        "servers": [{ "url": "/api/v1" }],
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer", "bearerFormat": "JWT" }
            }
        },
        "paths": {
            "/auth/register": { "post": { "summary": "Register user and default tenant workspace" } },
            "/auth/login": { "post": { "summary": "Authenticate user with Argon2id and issue JWT" } },
            "/auth/me": { "get": { "summary": "Get authenticated principal and tenant role", "security": [{"bearerAuth": []}] } },
            "/models": { "get": { "summary": "List registered simulation models with validation status and limitations", "security": [{"bearerAuth": []}] } },
            "/worlds": { "get": { "summary": "List worlds visible to active tenant under PostgreSQL RLS", "security": [{"bearerAuth": []}] } },
            "/worlds/synthetic-baseline": { "post": { "summary": "Create a clearly labeled SYNTHETIC miniature economy baseline world", "security": [{"bearerAuth": []}] } },
            "/worlds/{world_id}": { "get": { "summary": "Get world metadata, entity count, and available checkpoint ticks", "security": [{"bearerAuth": []}] } },
            "/worlds/{world_id}/entities": { "get": { "summary": "Resolve effective Copy-on-Write entities for a world", "security": [{"bearerAuth": []}] } },
            "/worlds/{world_id}/clone": { "post": { "summary": "Zero-copy Copy-on-Write world clone (optionally at fork_tick)", "security": [{"bearerAuth": []}] } },
            "/worlds/{world_a}/diff/{world_b}": { "get": { "summary": "Compute structural, parameter, and epistemic diff between two worlds", "security": [{"bearerAuth": []}] } },
            "/experiments": { "post": { "summary": "Clone and enqueue a parallel multi-world Scenario Lab experiment", "security": [{"bearerAuth": []}] } },
            "/runs": { "get": { "summary": "List simulation runs for active tenant (optional world_id filter)", "security": [{"bearerAuth": []}] } },
            "/runs/{run_id}": { "get": { "summary": "Inspect run status, reproducibility manifest, explainability report, and tick metrics", "security": [{"bearerAuth": []}] } },
            "/runs/{run_id}/reproduce": { "post": { "summary": "Re-execute and verify bit-for-bit SHA-256 reproducibility", "security": [{"bearerAuth": []}] } },
            "/ws/runs/{run_id}": { "get": { "summary": "WebSocket stream of live simulation run status transitions" } }
        }
    }))
}
