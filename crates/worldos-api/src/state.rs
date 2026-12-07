use crate::rate_limit::RateLimiter;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use worldos_sim::SimulationEngine;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub engine: Arc<SimulationEngine>,
    pub jwt_secret: String,
    pub auth_rate_limiter: Arc<RateLimiter>,
    pub experiment_rate_limiter: Arc<RateLimiter>,
    pub cors_origin: String,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        engine: Arc<SimulationEngine>,
        jwt_secret: String,
        cors_origin: String,
    ) -> Self {
        Self {
            pool,
            engine,
            jwt_secret,
            auth_rate_limiter: Arc::new(RateLimiter::new(Duration::from_secs(60), 30)),
            experiment_rate_limiter: Arc::new(RateLimiter::new(Duration::from_secs(60), 60)),
            cors_origin,
        }
    }
}
