export type EpistemicStatus =
  | "VERIFIED_OBSERVATION"
  | "STATISTICAL_ESTIMATE"
  | "FORECAST"
  | "MODEL_PROJECTION"
  | "USER_ASSUMPTION"
  | "SYNTHETIC"
  | "HYPOTHETICAL";

export type DataClassification =
  | "PUBLIC_OPEN"
  | "LICENSED_COMMERCIAL"
  | "SYNTHETIC"
  | "ANONYMOUS_AGGREGATED"
  | "PERSONAL_PRIVATE"
  | "CONFIDENTIAL_BUSINESS"
  | "GOVERNMENT_RESTRICTED";

export type WorldKind = "REALITY_BASELINE" | "CLONED_SCENARIO" | "FICTIONAL";

export type UxMode = "SIMPLE" | "ADVANCED" | "RESEARCH" | "INSTITUTIONAL";

export interface AuthResponse {
  access_token: string;
  token_type: string;
  user_id: string;
  email: string;
  display_name: string;
  tenant_id: string;
  workspace_name: string;
  universe_kind: string;
  role: string;
}

export interface ModelMetadata {
  model_id: string;
  version: string;
  name: string;
  description: string;
  paradigms: string[];
  validation_status: string;
  deterministic: boolean;
  tick_unit: string;
  explicitly_modeled: string[];
  simplifications: string[];
  out_of_scope: string[];
  parameter_schema: Record<string, unknown>;
}

export interface WorldMetadata {
  world_id: string;
  tenant_id: string;
  name: string;
  description: string;
  world_kind: WorldKind;
  is_immutable: boolean;
  parent_world_id: string | null;
  parent_snapshot_id: string | null;
  fork_tick: number | null;
  default_currency: string;
  calendar_system: string;
  epistemic_status: EpistemicStatus;
  classification: DataClassification;
  created_at: string;
}

export interface SnapshotSummary {
  snapshot_id: string;
  world_id: string;
  tick: number;
  snapshot_sha256: string;
  created_at: string;
}

export interface WorldDetailResponse {
  world: WorldMetadata;
  entity_count: number;
  snapshots: SnapshotSummary[];
}

export interface EntityRecord {
  entity_id: string;
  entity_type: string;
  display_name: string;
  external_codes: Record<string, string>;
  epistemic_status: EpistemicStatus;
  provenance_id: string;
  attributes: Record<string, unknown>;
}

export interface WorldEntitiesResponse {
  world_id: string;
  tick: number;
  epistemic_status: EpistemicStatus;
  entities: EntityRecord[];
}

export interface ScheduledEvent {
  tick: number;
  label: string;
  parameter_overrides: Record<string, string>;
}

export interface ExperimentBranchInput {
  label: string;
  initial_overrides: Record<string, string>;
  scheduled_events?: ScheduledEvent[];
}

export interface EnqueuedBranchRun {
  label: string;
  world_id: string;
  scenario_id: string;
  run_id: string;
  status: string;
}

export interface CreateExperimentResponse {
  experiment_id: string;
  name: string;
  baseline_world_id: string;
  model_id: string;
  model_version: string;
  runs: EnqueuedBranchRun[];
}

export interface CausalDriver {
  metric: string;
  mechanism: string;
  direction: string;
  magnitude: string;
  unit: string;
}

export interface QuintileMetric {
  quintile: number;
  household_count: number;
  avg_nominal_income: string;
  avg_real_purchasing_power: string;
  avg_cash_balance: string;
  employment_rate: string;
}

export interface FirmTierMetric {
  tier: string;
  active_count: number;
  insolvent_count: number;
  total_revenue: string;
  total_profit: string;
}

export interface TickMetrics {
  tick: number;
  gdp_nominal: string;
  gdp_real: string;
  cpi_index: string;
  inflation_rate_pct: string;
  unemployment_rate_pct: string;
  gov_revenue: string;
  gov_expenditure: string;
  gov_fiscal_balance: string;
  gov_treasury: string;
  total_household_cash: string;
  total_business_cash: string;
  active_businesses: number;
  gini_cash: string;
  conservation_delta: string;
  quintiles: QuintileMetric[];
  firm_tiers: FirmTierMetric[];
  causal_drivers: CausalDriver[];
}

export interface ReproducibilityManifest {
  input_sha256: string;
  output_sha256: string;
  model_id: string;
  model_version: string;
  validation_status: string;
  baseline_snapshot_sha256: string;
  seed: number;
  horizon_ticks: number;
  engine_version: string;
}

export interface RunExplainabilityReport {
  model_metadata: ModelMetadata;
  baseline_epistemic_status: EpistemicStatus;
  output_epistemic_status: EpistemicStatus;
  applied_assumptions: Record<string, string>;
  scheduled_events: ScheduledEvent[];
  summary_drivers: CausalDriver[];
}

export interface RunStatusRecord {
  run_id: string;
  scenario_id: string;
  world_id: string;
  status: "QUEUED" | "RUNNING" | "COMPLETED" | "FAILED";
  input_sha256: string | null;
  output_sha256: string | null;
  manifest_json: ReproducibilityManifest | null;
  explainability_json: RunExplainabilityReport | null;
  error_message: string | null;
  created_at: string;
  completed_at: string | null;
}

export interface RunDetailResponse {
  run: RunStatusRecord;
  metrics: TickMetrics[];
}

export interface ReproducibilityCheckReport {
  run_id: string;
  scenario_id: string;
  original_output_sha256: string;
  recomputed_output_sha256: string;
  matched: boolean;
}

export interface ObservationRecord {
  observation_id: string;
  country_iso3: string;
  country_name: string;
  indicator_code: string;
  indicator_name: string;
  observed_year: number;
  value_numeric: string | null;
  unit_code: string;
  epistemic_status: EpistemicStatus;
  source_name: string;
  source_uri: string | null;
  license_code: string;
  recorded_at: string;
}

export interface CountryMacroProfile {
  country_iso3: string;
  country_name: string;
  latest_by_indicator: Record<string, ObservationRecord>;
  recent_ledger: ObservationRecord[];
  total_observations: number;
  source_name: string;
  license_code: string;
}

export interface IngestedCountrySummary {
  country_iso3: string;
  country_name: string;
  observation_count: number;
}
