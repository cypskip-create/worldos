use crate::error::SimError;
use crate::registry::ModelRegistry;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::Serialize;
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::{
    canonical_sha256, EpistemicStatus, ReproducibilityManifest, RunExplainabilityReport,
    ScenarioConfig, ScheduledEvent, SimulationResult, WorldSnapshot,
};

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
struct CanonicalInputDigest<'a> {
    baseline_snapshot_sha256: &'a str,
    model_id: &'a str,
    model_version: &'a str,
    horizon_ticks: u64,
    seed: u64,
    initial_overrides: &'a BTreeMap<String, rust_decimal::Decimal>,
    scheduled_events: &'a [ScheduledEvent],
}

pub struct SimulationEngine {
    registry: ModelRegistry,
}

impl SimulationEngine {
    pub fn new(registry: ModelRegistry) -> Self {
        Self { registry }
    }

    pub fn registry(&self) -> &ModelRegistry {
        &self.registry
    }

    /// Executes a single deterministic simulation run from `baseline`, returning full tick metrics,
    /// periodic checkpoints for mid-run forking, causal explainability, and SHA-256 reproducibility hashes.
    pub fn run(
        &self,
        baseline: &WorldSnapshot,
        config: &ScenarioConfig,
    ) -> Result<SimulationResult, SimError> {
        let model = self.registry.get(&config.model_id, &config.model_version)?;
        model.validate_overrides(&config.initial_overrides)?;
        for ev in &config.scheduled_events {
            model.validate_overrides(&ev.parameter_overrides)?;
        }

        let baseline_snapshot_sha256 = canonical_sha256(baseline)?;
        let input_sha256 = canonical_sha256(&CanonicalInputDigest {
            baseline_snapshot_sha256: &baseline_snapshot_sha256,
            model_id: &config.model_id,
            model_version: &config.model_version,
            horizon_ticks: config.horizon_ticks,
            seed: config.seed,
            initial_overrides: &config.initial_overrides,
            scheduled_events: &config.scheduled_events,
        })?;

        let mut rng = ChaCha8Rng::seed_from_u64(config.seed);
        let mut state = model.init(baseline, &config.initial_overrides, &mut rng)?;

        let mut tick_metrics = Vec::with_capacity(config.horizon_ticks as usize);
        let mut checkpoints = BTreeMap::new();
        checkpoints.insert(baseline.tick, state.to_json()?);

        for offset in 1..=config.horizon_ticks {
            let current_tick = baseline.tick + offset;
            let due_events: Vec<&ScheduledEvent> = config
                .scheduled_events
                .iter()
                .filter(|e| e.tick == current_tick)
                .collect();

            let metrics = model.step(state.as_mut(), current_tick, &due_events, &mut rng)?;
            tick_metrics.push(metrics);

            if config.snapshot_interval > 0 && (offset % config.snapshot_interval == 0 || offset == config.horizon_ticks) {
                checkpoints.insert(current_tick, state.to_json()?);
            }
        }

        let output_sha256 = canonical_sha256(&tick_metrics)?;
        let metadata = model.metadata();
        let summary_drivers = tick_metrics
            .last()
            .map(|m| m.causal_drivers.clone())
            .unwrap_or_default();

        let manifest = ReproducibilityManifest {
            input_sha256,
            output_sha256,
            model_id: metadata.model_id.clone(),
            model_version: metadata.version.clone(),
            validation_status: metadata.validation_status,
            baseline_snapshot_sha256,
            seed: config.seed,
            horizon_ticks: config.horizon_ticks,
            engine_version: ENGINE_VERSION.to_string(),
        };

        let explainability = RunExplainabilityReport {
            model_metadata: metadata,
            baseline_epistemic_status: baseline.epistemic_status,
            output_epistemic_status: EpistemicStatus::ModelProjection,
            applied_assumptions: config.initial_overrides.clone(),
            scheduled_events: config.scheduled_events.clone(),
            summary_drivers,
        };

        Ok(SimulationResult {
            scenario_id: config.scenario_id,
            label: config.label.clone(),
            manifest,
            explainability,
            tick_metrics,
            checkpoints,
        })
    }

    /// Runs multiple parallel scenarios from the exact same baseline snapshot.
    pub fn run_parallel_comparison(
        &self,
        baseline: &WorldSnapshot,
        scenarios: &[ScenarioConfig],
    ) -> Result<Vec<SimulationResult>, SimError> {
        scenarios.iter().map(|cfg| self.run(baseline, cfg)).collect()
    }

    /// Creates a forked child `WorldSnapshot` from a saved checkpoint tick of a prior run,
    /// enabling rewind and counterfactual branching without mutating the original world.
    pub fn fork_from_checkpoint(
        original_baseline: &WorldSnapshot,
        prior_run: &SimulationResult,
        fork_tick: u64,
        new_world_id: Uuid,
        new_snapshot_id: Uuid,
    ) -> Result<WorldSnapshot, SimError> {
        let state_payload = prior_run.checkpoints.get(&fork_tick).ok_or_else(|| {
            SimError::InvalidState(format!(
                "no saved checkpoint found at tick {fork_tick} in run {}",
                prior_run.scenario_id
            ))
        })?;

        Ok(WorldSnapshot {
            snapshot_id: new_snapshot_id,
            world_id: new_world_id,
            tick: fork_tick,
            default_currency: original_baseline.default_currency.clone(),
            epistemic_status: original_baseline.epistemic_status,
            entities: original_baseline.entities.clone(),
            model_state_payload: Some(state_payload.clone()),
        })
    }

    /// Re-executes a scenario and verifies bit-for-bit SHA-256 output parity.
    pub fn verify_reproducibility(
        &self,
        baseline: &WorldSnapshot,
        config: &ScenarioConfig,
        expected_output_sha256: &str,
    ) -> Result<bool, SimError> {
        let rerun = self.run(baseline, config)?;
        Ok(rerun.manifest.output_sha256 == expected_output_sha256)
    }
}
