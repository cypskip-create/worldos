use crate::error::SimError;
use rand_chacha::ChaCha8Rng;
use rust_decimal::Decimal;
use std::any::Any;
use std::collections::BTreeMap;
use worldos_domain::{ModelMetadata, ScheduledEvent, TickMetrics, WorldSnapshot};

/// Mutable opaque state held by a running simulation model.
pub trait ModelState: Send {
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn to_json(&self) -> Result<serde_json::Value, SimError>;
}

/// Core trait implemented by all native Rust simulation models registered in WORLDOS.
/// Implementations MUST be 100% deterministic and free of I/O or system clock reads.
pub trait SimulationModel: Send + Sync {
    fn metadata(&self) -> ModelMetadata;

    fn validate_overrides(
        &self,
        overrides: &BTreeMap<String, Decimal>,
    ) -> Result<(), SimError>;

    fn init(
        &self,
        snapshot: &WorldSnapshot,
        initial_overrides: &BTreeMap<String, Decimal>,
        rng: &mut ChaCha8Rng,
    ) -> Result<Box<dyn ModelState>, SimError>;

    fn step(
        &self,
        state: &mut dyn ModelState,
        tick: u64,
        events: &[&ScheduledEvent],
        rng: &mut ChaCha8Rng,
    ) -> Result<TickMetrics, SimError>;
}

/// Deterministic registry storing available simulation models by `(model_id, version)`.
pub struct ModelRegistry {
    models: BTreeMap<(String, String), Box<dyn SimulationModel>>,
}

impl Default for ModelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelRegistry {
    pub fn new() -> Self {
        Self {
            models: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, model: Box<dyn SimulationModel>) {
        let meta = model.metadata();
        self.models.insert((meta.model_id, meta.version), model);
    }

    pub fn get(&self, model_id: &str, version: &str) -> Result<&dyn SimulationModel, SimError> {
        self.models
            .get(&(model_id.to_string(), version.to_string()))
            .map(|m| m.as_ref())
            .ok_or_else(|| SimError::ModelNotFound {
                model_id: model_id.to_string(),
                version: version.to_string(),
            })
    }

    pub fn list_metadata(&self) -> Vec<ModelMetadata> {
        self.models.values().map(|m| m.metadata()).collect()
    }
}
