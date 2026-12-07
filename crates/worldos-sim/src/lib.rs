pub mod error;
pub mod invariants;
pub mod kernel;
pub mod models;
pub mod registry;

pub use error::SimError;
pub use kernel::SimulationEngine;
pub use models::mini_sfc_abm::{create_synthetic_baseline_snapshot, MiniSfcAbmModel, MODEL_ID, MODEL_VERSION};
pub use registry::{ModelRegistry, ModelState, SimulationModel};

/// Convenience constructor returning a `SimulationEngine` preloaded with all built-in native models.
pub fn default_engine() -> SimulationEngine {
    let mut registry = ModelRegistry::new();
    registry.register(Box::new(MiniSfcAbmModel));
    SimulationEngine::new(registry)
}
