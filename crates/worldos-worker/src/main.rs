use std::sync::Arc;
use tracing_subscriber::EnvFilter;
use worldos_db::{connect_pool, run_migrations};
use worldos_sim::default_engine;
use worldos_worker::{LocalFsArtifactStore, WorkerConfig, WorkerRuntime};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,worldos_worker=debug")),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://worldos:worldos_dev_password@localhost:5433/worldos".into());
    let artifact_dir = std::env::var("WORLDOS_ARTIFACT_DIR").unwrap_or_else(|_| "./artifacts".into());

    let pool = connect_pool(&database_url, 16).await?;
    run_migrations(&pool).await?;

    let engine = Arc::new(default_engine());
    let artifacts = Arc::new(LocalFsArtifactStore::new(artifact_dir));
    let worker = WorkerRuntime::new(pool, engine, artifacts, WorkerConfig::default());

    worker.run_daemon().await?;
    Ok(())
}
