use thiserror::Error;
use worldos_db::DbError;
use worldos_sim::SimError;

#[derive(Debug, Error)]
pub enum WorkerError {
    #[error("database error: {0}")]
    Db(#[from] DbError),

    #[error("simulation error: {0}")]
    Sim(#[from] SimError),

    #[error("artifact storage I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("resource limit exceeded: {0}")]
    ResourceLimitExceeded(String),

    #[error("simulation run timed out after {0}ms")]
    Timeout(u64),

    #[error("task join error: {0}")]
    TaskJoin(String),
}
