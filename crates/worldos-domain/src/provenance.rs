use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// W3C PROV-O aligned provenance metadata attached to datasets, observations, and world entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceRecord {
    pub provenance_id: Uuid,
    pub source_name: String,
    pub source_uri: Option<String>,
    pub source_type: String,
    pub collected_at: DateTime<Utc>,
    pub applicable_start: Option<NaiveDate>,
    pub applicable_end: Option<NaiveDate>,
    pub geographic_scope: String,
    pub methodology_notes: Option<String>,
    pub license_code: String,
    pub reliability_score: Option<u8>,
    pub update_frequency: Option<String>,
    pub uncertainty_notes: Option<String>,
}
