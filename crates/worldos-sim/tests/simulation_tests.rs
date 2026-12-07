use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::{EpistemicStatus, ScenarioConfig, ScheduledEvent};
use worldos_sim::{
    create_synthetic_baseline_snapshot, default_engine, SimulationEngine, MODEL_ID, MODEL_VERSION,
};

fn base_scenario(label: &str, overrides: BTreeMap<String, Decimal>) -> ScenarioConfig {
    ScenarioConfig {
        scenario_id: Uuid::new_v4(),
        label: label.to_string(),
        model_id: MODEL_ID.to_string(),
        model_version: MODEL_VERSION.to_string(),
        horizon_ticks: 24,
        seed: 42,
        initial_overrides: overrides,
        scheduled_events: vec![],
        snapshot_interval: 6,
    }
}

#[test]
fn determinism_produces_identical_sha256_hashes() {
    let engine = default_engine();
    let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(1), Uuid::from_u128(2));
    let mut overrides = BTreeMap::new();
    overrides.insert("gov.fuel_or_input_tax_rate".into(), dec!(0.20));
    let cfg = base_scenario("Deterministic Fuel Tax", overrides);

    let r1 = engine.run(&baseline, &cfg).expect("first run succeeds");
    let r2 = engine.run(&baseline, &cfg).expect("second run succeeds");

    assert_eq!(r1.manifest.input_sha256, r2.manifest.input_sha256);
    assert_eq!(r1.manifest.output_sha256, r2.manifest.output_sha256);
    assert!(engine
        .verify_reproducibility(&baseline, &cfg, &r1.manifest.output_sha256)
        .expect("reproducibility check succeeds"));
}

#[test]
fn rejects_invalid_or_unknown_parameters() {
    let engine = default_engine();
    let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(1), Uuid::from_u128(2));

    let mut unknown = BTreeMap::new();
    unknown.insert("gov.nonexistent_policy".into(), dec!(0.1));
    assert!(engine.run(&baseline, &base_scenario("Unknown", unknown)).is_err());

    let mut out_of_bounds = BTreeMap::new();
    out_of_bounds.insert("gov.corporate_tax_rate".into(), dec!(1.50));
    assert!(engine
        .run(&baseline, &base_scenario("OOB", out_of_bounds))
        .is_err());
}

#[test]
fn four_parallel_worlds_exhibit_coherent_economic_divergence() {
    let engine = default_engine();
    let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(10), Uuid::from_u128(20));

    let world_a = base_scenario("World A — Baseline", BTreeMap::new());

    let mut b_ov = BTreeMap::new();
    b_ov.insert("gov.corporate_tax_rate".into(), dec!(0.55));
    let world_b = base_scenario("World B — High Corp Tax (55%)", b_ov);

    let mut c_ov = BTreeMap::new();
    c_ov.insert("gov.corporate_tax_rate".into(), dec!(0.55));
    c_ov.insert("gov.small_business_exemption_threshold".into(), dec!(5000));
    let world_c = base_scenario("World C — High Corp Tax + SME Exemption", c_ov);

    let mut d_ov = BTreeMap::new();
    d_ov.insert("gov.fuel_or_input_tax_rate".into(), dec!(0.25));
    let world_d = base_scenario("World D — Fuel/Input Tax (+25%)", d_ov);

    let results = engine
        .run_parallel_comparison(&baseline, &[world_a, world_b, world_c, world_d])
        .expect("all 4 parallel worlds execute");

    for res in &results {
        assert_eq!(res.explainability.baseline_epistemic_status, EpistemicStatus::Synthetic);
        assert_eq!(res.explainability.output_epistemic_status, EpistemicStatus::ModelProjection);
        assert!(!res.explainability.model_metadata.out_of_scope.is_empty());
        for tick in &res.tick_metrics {
            assert_eq!(tick.conservation_delta, Decimal::ZERO);
            assert_eq!(tick.quintiles.len(), 5);
            assert_eq!(tick.firm_tiers.len(), 3);
        }
    }

    let final_a = results[0].tick_metrics.last().unwrap();
    let final_d = results[3].tick_metrics.last().unwrap();

    // Fuel/input tax pass-through MUST push CPI strictly higher than baseline.
    assert!(
        final_d.cpi_index > final_a.cpi_index,
        "expected fuel/input tax CPI ({}) > baseline CPI ({})",
        final_d.cpi_index,
        final_a.cpi_index
    );

    // Government revenue under fuel/input tax should differ from baseline.
    assert_ne!(final_d.gov_revenue, final_a.gov_revenue);
}

#[test]
fn mid_run_fork_preserves_parent_and_diverges_on_policy_change() {
    let engine = default_engine();
    let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(100), Uuid::from_u128(101));

    let parent_cfg = base_scenario("Parent Baseline", BTreeMap::new());
    let parent_run = engine.run(&baseline, &parent_cfg).expect("parent run");

    let forked_snap = SimulationEngine::fork_from_checkpoint(
        &baseline,
        &parent_run,
        12,
        Uuid::from_u128(200),
        Uuid::from_u128(201),
    )
    .expect("fork at tick 12");

    let mut fork_cfg = base_scenario("Forked at Tick 12: Emergency Input Tax Shock", BTreeMap::new());
    fork_cfg.horizon_ticks = 12;
    fork_cfg.scheduled_events.push(ScheduledEvent {
        tick: 13,
        label: "Emergency Fuel Levy".into(),
        parameter_overrides: BTreeMap::from([("gov.fuel_or_input_tax_rate".into(), dec!(0.30))]),
    });

    let fork_run = engine.run(&forked_snap, &fork_cfg).expect("fork run");
    assert_eq!(fork_run.tick_metrics.first().unwrap().tick, 13);
    assert_eq!(fork_run.tick_metrics.last().unwrap().tick, 24);
    assert!(
        fork_run.tick_metrics.last().unwrap().cpi_index
            > parent_run.tick_metrics.last().unwrap().cpi_index
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn stock_flow_conservation_holds_across_random_policy_space(
        corp_bp in 0u32..=85,
        vat_bp in 0u32..=45,
        inc_bp in 0u32..=65,
        fuel_bp in 0u32..=90,
        transfer in 0u32..=200,
        seed in 1u64..=1000,
    ) {
        let engine = default_engine();
        let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(7), Uuid::from_u128(8));
        let mut overrides = BTreeMap::new();
        overrides.insert("gov.corporate_tax_rate".into(), Decimal::new(corp_bp as i64, 2));
        overrides.insert("gov.vat_sales_tax_rate".into(), Decimal::new(vat_bp as i64, 2));
        overrides.insert("gov.income_tax_rate".into(), Decimal::new(inc_bp as i64, 2));
        overrides.insert("gov.fuel_or_input_tax_rate".into(), Decimal::new(fuel_bp as i64, 2));
        overrides.insert("gov.transfer_per_household".into(), Decimal::from(transfer));

        let mut cfg = base_scenario("PropTest", overrides);
        cfg.horizon_ticks = 18;
        cfg.seed = seed;

        let res = engine.run(&baseline, &cfg).expect("valid policy run must conserve money");
        for m in &res.tick_metrics {
            prop_assert_eq!(m.conservation_delta, Decimal::ZERO);
        }
    }
}
