use crate::error::ApiError;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Simple thread-safe sliding-window rate limiter protecting auth and experiment endpoints.
#[derive(Debug)]
pub struct RateLimiter {
    window: Duration,
    max_requests: usize,
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new(window: Duration, max_requests: usize) -> Self {
        Self {
            window,
            max_requests,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, key: &str) -> Result<(), ApiError> {
        let now = Instant::now();
        let mut guard = self
            .buckets
            .lock()
            .map_err(|_| ApiError::Internal("rate limiter mutex poisoned".into()))?;
        let queue = guard.entry(key.to_string()).or_default();

        while let Some(&ts) = queue.front() {
            if now.duration_since(ts) > self.window {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= self.max_requests {
            return Err(ApiError::TooManyRequests(
                "rate limit exceeded; please retry shortly".into(),
            ));
        }
        queue.push_back(now);
        Ok(())
    }
}
