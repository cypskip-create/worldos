use serde::{Deserialize, Serialize};

/// Epistemic status attached to every observation, entity state, assumption, and projection.
/// Ensures WORLDOS never presents synthetic or hypothetical inputs as verified reality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EpistemicStatus {
    VerifiedObservation,
    StatisticalEstimate,
    Forecast,
    ModelProjection,
    UserAssumption,
    Synthetic,
    Hypothetical,
}

/// Seven-tier data classification policy (WORLDOS_SECURITY_AND_GOVERNANCE.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DataClassification {
    PublicOpen,
    LicensedCommercial,
    Synthetic,
    AnonymousAggregated,
    PersonalPrivate,
    ConfidentialBusiness,
    GovernmentRestricted,
}
