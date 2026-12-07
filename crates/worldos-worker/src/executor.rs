use crate::artifacts::ArtifactStore;
use crate::error::WorkerError;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tracing::{error, info, warn};
use uuid::Uuid;
use worldos_db::runs_repo::{claim_next_queued_run, complete_run, fail_run, QueuedRunJob};
use worldos_db::worlds_repo::resolve_world_snapshot;
use worldos_db::TenantContext;
use worldos_sim::SimulationEngine;

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub worker_id: String,
    pub max_concurrency: usize,
    pub max_horizon_ticks: u64,
    pub run_timeout: Duration,
    pub poll_interval: Duration,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            worker_id: format!("worldos-worker-{}", Uuid::new_v4()),
            max_concurrency: 4,
            max_horizon_ticks: 600,
            run_timeout: Duration::from_secs(30),
            poll_interval: Duration::from_millis(250),
        }
    }
}

pub struct WorkerRuntime {
    pool: PgPool,
    engine: Arc<SimulationEngine>,
    artifacts: Arc<dyn ArtifactStore>,
    config: WorkerConfig,
}

impl WorkerRuntime {
    pub fn new(
        pool: PgPool,
        engine: Arc<SimulationEngine>,
        artifacts: Arc<dyn ArtifactStore>,
        config: WorkerConfig,
    ) -> Self {
        Self {
            pool,
            engine,
            artifacts,
            config,
        }
    }

    /// Claims and executes a single queued simulation run, returning `Some(run_id)` if a job was processed.
    pub async fn process_one_job(&self) -> Result<Option<Uuid>, WorkerError> {
        let Some(job) = claim_next_queued_run(&self.pool, &self.config.worker_id).await? else {
            return Ok(None);
        };
        let run_id = job.run_id;
        self.execute_claimed_job(job).await;
        Ok(Some(run_id))
    }

    /// Drains all currently queued jobs concurrently up to `config.max_concurrency`,
    /// returning the list of processed run IDs. Ideal for parallel Scenario Lab batches and tests.
    pub async fn drain_queue_concurrently(&self) -> Result<Vec<Uuid>, WorkerError> {
        let sem = Arc::new(Semaphore::new(self.config.max_concurrency.max(1)));
        let mut join_set = JoinSet::new();
        let mut processed = Vec::new();

        loop {
            let permit = sem
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| WorkerError::TaskJoin(e.to_string()))?;

            let Some(job) = claim_next_queued_run(&self.pool, &self.config.worker_id).await? else {
                drop(permit);
                break;
            };

            let run_id = job.run_id;
            processed.push(run_id);

            let pool = self.pool.clone();
            let engine = self.engine.clone();
            let artifacts = self.artifacts.clone();
            let cfg = self.config.clone();

            join_set.spawn(async move {
                let _permit = permit;
                execute_job_inner(&pool, &engine, &artifacts, &cfg, job).await;
            });
        }

        while let Some(res) = join_set.join_next().await {
            if let Err(e) = res {
                error!(error = %e, "worker task panicked");
            }
        }

        Ok(processed)
    }

    /// Long-running worker daemon loop with graceful shutdown via Ctrl-C.
    pub async fn run_daemon(&self) -> Result<(), WorkerError> {
        info!(
            worker_id = %self.config.worker_id,
            max_concurrency = self.config.max_concurrency,
            max_horizon_ticks = self.config.max_horizon_ticks,
            "WORLDOS simulation worker started"
        );

        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                _ = &mut shutdown => {
                    info!(worker_id = %self.config.worker_id, "shutdown signal received; stopping worker");
                    break;
                }
                res = self.drain_queue_concurrently() => {
                    match res {
                        Ok(ran) if !ran.is_empty() => {
                            info!(count = ran.len(), "completed concurrent simulation batch");
                        }
                        Ok(_) => {
                            tokio::time::sleep(self.config.poll_interval).await;
                        }
                        Err(e) => {
                            error!(error = %e, "worker poll error");
                            tokio::time::sleep(self.config.poll_interval * 4).await;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    async fn execute_claimed_job(&self, job: QueuedRunJob) {
        execute_job_inner(&self.pool, &self.engine, &self.artifacts, &self.config, job).await;
    }
}

async fn execute_job_inner(
    pool: &PgPool,
    engine: &Arc<SimulationEngine>,
    artifacts: &Arc<dyn ArtifactStore>,
    config: &WorkerConfig,
    job: QueuedRunJob,
) {
    let run_id = job.run_id;
    let outcome = run_job_fallible(pool, engine, artifacts, config, &job).await;
    match outcome {
        Ok(artifact_uri) => {
            info!(
                run_id = %run_id,
                scenario_id = %job.scenario_id,
                artifact_uri = %artifact_uri,
                "simulation run completed"
            );
        }
        Err(err) => {
            warn!(run_id = %run_id, error = %err, "simulation run failed");
            if let Err(db_err) = fail_run(pool, run_id, &err.to_string()).await {
                error!(run_id = %run_id, error = %db_err, "failed to record FAILED run status");
            }
        }
    }
}

async fn run_job_fallible(
    pool: &PgPool,
    engine: &Arc<SimulationEngine>,
    artifacts: &Arc<dyn ArtifactStore>,
    config: &WorkerConfig,
    job: &QueuedRunJob,
) -> Result<String, WorkerError> {
    // Hard security & DoS resource cap enforcement before touching compute.
    if job.config.horizon_ticks > config.max_horizon_ticks {
        return Err(WorkerError::ResourceLimitExceeded(format!(
            "horizon_ticks {} exceeds worker cap {}",
            job.config.horizon_ticks, config.max_horizon_ticks
        )));
    }

    let ctx = TenantContext {
        tenant_id: job.tenant_id,
        actor_id: Uuid::nil(),
    };
    let baseline_snapshot = resolve_world_snapshot(pool, ctx, job.world_id).await?;

    // Offload deterministic CPU computation to blocking pool with hard timeout.
    let engine_clone = engine.clone();
    let snap_clone = baseline_snapshot.clone();
    let cfg_clone = job.config.clone();

    let sim_future = tokio::task::spawn_blocking(move || engine_clone.run(&snap_clone, &cfg_clone));
    let timeout_ms = config.run_timeout.as_millis() as u64;
    let sim_result = tokio::time::timeout(config.run_timeout, sim_future)
        .await
        .map_err(|_| WorkerError::Timeout(timeout_ms))?
        .map_err(|e| WorkerError::TaskJoin(e.to_string()))??;

    // Persist full run bundle artifact outside PostgreSQL, then atomically persist metrics + checkpoints.
    let artifact_uri = artifacts.write_run_bundle(job.tenant_id, job.run_id, &sim_result)?;
    complete_run(pool, job, &baseline_snapshot, &sim_result).await?;

    Ok(artifact_uri)
}
