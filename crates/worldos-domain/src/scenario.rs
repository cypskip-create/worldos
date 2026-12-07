use crate::epistemic::EpistemicStatus;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModelParadigm {
    Sfc,
    Abm,
    Des,
    SystemDynamics,
    Microsimulation,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModelValidationStatus {
    UnvalidatedPrototype,
    SyntheticVerified,
    HistoricallyCalibrated,
    PeerReviewed,
}

/// Complete scientific transparency record required for every registered WORLDOS model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelMetadata {
    pub model_id: String,
    pub version: String,
    pub name: String,
    pub description: String,
    pub paradigms: Vec<ModelParadigm>,
    pub validation_status: ModelValidationStatus,
    pub deterministic: bool,
    pub tick_unit: String,
    pub explicitly_modeled: Vec<String>,
    pub simplifications: Vec<String>,
    pub out_of_scope: Vec<String>,
    pub parameter_schema: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledEvent {
    pub tick: u64,
    pub label: String,
    pub parameter_overrides: BTreeMap<String, Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioConfig {
    pub scenario_id: Uuid,
    pub label: String,
    pub model_id: String,
    pub model_version: String,
    pub horizon_ticks: u64,
    pub seed: u64,
    pub initial_overrides: BTreeMap<String, Decimal>,
    pub scheduled_events: Vec<ScheduledEvent>,
    pub snapshot_interval: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReproducibilityManifest {
    pub input_sha256: String,
    pub output_sha256: String,
    pub model_id: String,
    pub model_version: String,
    pub validation_status: ModelValidationStatus,
    pub baseline_snapshot_sha256: String,
    pub seed: u64,
    pub horizon_ticks: u64,
    pub engine_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CausalDriver {
    pub metric: String,
    pub mechanism: String,
    pub direction: String,
    pub magnitude: Decimal,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuintileMetric {
    pub quintile: u8,
    pub household_count: u32,
    pub avg_nominal_income: Decimal,
    pub avg_real_purchasing_power: Decimal,
    pub avg_cash_balance: Decimal,
    pub employment_rate: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FirmTierMetric {
    pub tier: String,
    pub active_count: u32,
    pub insolvent_count: u32,
    pub total_revenue: Decimal,
    pub total_profit: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TickMetrics {
    pub tick: u64,
    pub gdp_nominal: Decimal,
    pub gdp_real: Decimal,
    pub cpi_index: Decimal,
    pub inflation_rate_pct: Decimal,
    pub unemployment_rate_pct: Decimal,
    pub gov_revenue: Decimal,
    pub gov_expenditure: Decimal,
    pub gov_fiscal_balance: Decimal,
    pub gov_treasury: Decimal,
    pub total_household_cash: Decimal,
    pub total_business_cash: Decimal,
    pub active_businesses: u32,
    pub gini_cash: Decimal,
    pub conservation_delta: Decimal,
    pub quintiles: Vec<QuintileMetric>,
    pub firm_tiers: Vec<FirmTierMetric>,
    pub causal_drivers: Vec<CausalDriver>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunExplainabilityReport {
    pub model_metadata: ModelMetadata,
    pub baseline_epistemic_status: EpistemicStatus,
    pub output_epistemic_status: EpistemicStatus,
    pub applied_assumptions: BTreeMap<String, Decimal>,
    pub scheduled_events: Vec<ScheduledEvent>,
    pub summary_drivers: Vec<CausalDriver>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationResult {
    pub scenario_id: Uuid,
    pub label: String,
    pub manifest: ReproducibilityManifest,
    pub explainability: RunExplainabilityReport,
    pub tick_metrics: Vec<TickMetrics>,
    /// Periodic full snapshots (tick -> serialized state) enabling rewind & mid-run forking.
    pub checkpoints: BTreeMap<u64, serde_json::Value>,
}
