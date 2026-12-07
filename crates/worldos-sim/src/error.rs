use rust_decimal::Decimal;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SimError {
    #[error("model not found: {model_id}@{version}")]
    ModelNotFound { model_id: String, version: String },

    #[error("parameter validation failed: {0}")]
    ValidationError(String),

    #[error("accounting conservation invariant violated at tick {tick}: expected {expected}, actual {actual}, delta {delta}")]
    InvariantViolation {
        tick: u64,
        expected: Decimal,
        actual: Decimal,
        delta: Decimal,
    },

    #[error("invalid world snapshot or model state: {0}")]
    InvalidState(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
