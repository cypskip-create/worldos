use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use tracing::error;
use worldos_db::DbError;
use worldos_ingest::IngestError;
use worldos_sim::SimError;
use worldos_worker::WorkerError;

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: &'static str,
    pub error: String,
}

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    TooManyRequests(String),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, msg) = match self {
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", m),
            ApiError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", m),
            ApiError::Forbidden(m) => (StatusCode::FORBIDDEN, "FORBIDDEN", m),
            ApiError::NotFound(m) => (StatusCode::NOT_FOUND, "NOT_FOUND", m),
            ApiError::Conflict(m) => (StatusCode::CONFLICT, "CONFLICT", m),
            ApiError::TooManyRequests(m) => (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", m),
            ApiError::Internal(m) => {
                // Log detailed internal error server-side; never expose raw SQL or internals to clients.
                error!(detail = %m, "internal API error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "an internal server error occurred".to_string(),
                )
            }
        };
        (status, Json(ErrorBody { code, error: msg })).into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::NotFound(m) => ApiError::NotFound(m),
            DbError::ImmutableWorld(id) => {
                ApiError::Forbidden(format!("world {id} is an immutable baseline and cannot be mutated"))
            }
            DbError::InvalidState(m) => ApiError::BadRequest(m),
            DbError::Sqlx(sqlx::Error::Database(db_err)) if db_err.code().as_deref() == Some("23505") => {
                ApiError::Conflict("resource already exists".to_string())
            }
            other => ApiError::Internal(other.to_string()),
        }
    }
}

impl From<SimError> for ApiError {
    fn from(err: SimError) -> Self {
        match err {
            SimError::ModelNotFound { model_id, version } => {
                ApiError::NotFound(format!("model {model_id}@{version} not found"))
            }
            SimError::ValidationError(m) => ApiError::BadRequest(m),
            other => ApiError::Internal(other.to_string()),
        }
    }
}

impl From<WorkerError> for ApiError {
    fn from(err: WorkerError) -> Self {
        match err {
            WorkerError::Db(db) => ApiError::from(db),
            WorkerError::Sim(sim) => ApiError::from(sim),
            WorkerError::ResourceLimitExceeded(m) => ApiError::BadRequest(m),
            other => ApiError::Internal(other.to_string()),
        }
    }
}

impl From<IngestError> for ApiError {
    fn from(err: IngestError) -> Self {
        match err {
            IngestError::InvalidCountryCode(c) => {
                ApiError::BadRequest(format!("invalid ISO-3 country code '{c}'"))
            }
            IngestError::NoData(c) => {
                ApiError::NotFound(format!("no verified observations available for '{c}'"))
            }
            IngestError::Db(db) => ApiError::from(db),
            other => ApiError::Internal(other.to_string()),
        }
    }
}
