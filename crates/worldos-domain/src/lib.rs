pub mod epistemic;
pub mod provenance;
pub mod scenario;
pub mod world;

use serde::Serialize;
use sha2::{Digest, Sha256};

pub use epistemic::{DataClassification, EpistemicStatus};
pub use provenance::ProvenanceRecord;
pub use scenario::{
    CausalDriver, FirmTierMetric, ModelMetadata, ModelParadigm, ModelValidationStatus,
    QuintileMetric, ReproducibilityManifest, RunExplainabilityReport, ScenarioConfig,
    ScheduledEvent, SimulationResult, TickMetrics,
};
pub use world::{EntityRecord, EntityType, WorldKind, WorldMetadata, WorldSnapshot};

/// Computes a deterministic SHA-256 hex digest over canonicalized JSON.
/// Because all maps in `worldos-domain` use `BTreeMap` and `Decimal` serializes as exact strings,
/// this produces bit-identical hashes across platforms.
pub fn canonical_sha256<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let bytes = serde_json::to_vec(value)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}
