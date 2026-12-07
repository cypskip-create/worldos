use crate::epistemic::{DataClassification, EpistemicStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorldKind {
    RealityBaseline,
    ClonedScenario,
    Fictional,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldMetadata {
    pub world_id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub description: String,
    pub world_kind: WorldKind,
    pub is_immutable: bool,
    pub parent_world_id: Option<Uuid>,
    pub parent_snapshot_id: Option<Uuid>,
    pub fork_tick: Option<u64>,
    pub default_currency: String,
    pub calendar_system: String,
    pub epistemic_status: EpistemicStatus,
    pub classification: DataClassification,
    pub created_at: DateTime<Utc>,
}

/// Canonical entity types from WORLDOS_GLOBAL_DATA_MODEL.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    Country,
    AdminRegion,
    City,
    PopulationGroup,
    Household,
    SimulationAgent,
    Business,
    Government,
    Institution,
    Industry,
    Market,
    Currency,
    Resource,
    InfrastructureAsset,
    Policy,
    Law,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityRecord {
    pub entity_id: Uuid,
    pub entity_type: EntityType,
    pub display_name: String,
    pub external_codes: BTreeMap<String, String>,
    pub epistemic_status: EpistemicStatus,
    pub provenance_id: Uuid,
    pub attributes: serde_json::Value,
}

/// Self-contained, deterministic world snapshot used as input to the pure simulation kernel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub snapshot_id: Uuid,
    pub world_id: Uuid,
    pub tick: u64,
    pub default_currency: String,
    pub epistemic_status: EpistemicStatus,
    /// Deterministic ordering by entity_id ensures identical serialization & hashing.
    pub entities: BTreeMap<Uuid, EntityRecord>,
    /// Model-specific serialized state payload (for resuming mid-run forks cleanly).
    pub model_state_payload: Option<serde_json::Value>,
}
