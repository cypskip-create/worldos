use std::sync::Arc;
use tracing::info;
use tracing_subscriber::EnvFilter;
use worldos_api::build_router;
use worldos_api::state::AppState;
use worldos_db::{connect_pool, run_migrations};
use worldos_sim::default_engine;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,worldos_api=debug")),
        )
        .init();

    let admin_database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://worldos:worldos_dev_password@localhost:5433/worldos".into());
    // Run migrations via admin URL, then serve runtime traffic using the non-superuser RLS role.
    let admin_pool = connect_pool(&admin_database_url, 4).await?;
    run_migrations(&admin_pool).await?;
    drop(admin_pool);

    let app_database_url = std::env::var("APP_DATABASE_URL").unwrap_or_else(|_| {
        admin_database_url.replace(
            "postgres://worldos:worldos_dev_password@",
            "postgres://worldos_app:worldos_app_dev_password@",
        )
    });
    let app_pool = connect_pool(&app_database_url, 16).await?;

    let jwt_secret = std::env::var("WORLDOS_JWT_SECRET")
        .unwrap_or_else(|_| "worldos_dev_only_replace_in_production_32bytes!".into());
    let cors_origin =
        std::env::var("WORLDOS_CORS_ORIGIN").unwrap_or_else(|_| "http://localhost:5173".into());
    let bind_addr =
        std::env::var("WORLDOS_API_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());

    let state = AppState::new(app_pool, Arc::new(default_engine()), jwt_secret, cors_origin);
    let app = build_router(state);

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!(addr = %bind_addr, "WORLDOS Control Plane API listening");
    axum::serve(listener, app).await?;
    Ok(())
}
