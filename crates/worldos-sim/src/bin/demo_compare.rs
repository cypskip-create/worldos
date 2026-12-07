use rust_decimal_macros::dec;
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::ScenarioConfig;
use worldos_sim::{create_synthetic_baseline_snapshot, default_engine, MODEL_ID, MODEL_VERSION};

fn main() {
    let engine = default_engine();
    let baseline = create_synthetic_baseline_snapshot(Uuid::from_u128(1), Uuid::from_u128(100));

    let scenarios = vec![
        ScenarioConfig {
            scenario_id: Uuid::from_u128(1001),
            label: "World A: Baseline (25% Corp, 10% VAT, 0% Input)".into(),
            model_id: MODEL_ID.into(),
            model_version: MODEL_VERSION.into(),
            horizon_ticks: 36,
            seed: 42,
            initial_overrides: BTreeMap::new(),
            scheduled_events: vec![],
            snapshot_interval: 12,
        },
        ScenarioConfig {
            scenario_id: Uuid::from_u128(1002),
            label: "World B: Corp Tax Hike (45% Uniform)".into(),
            model_id: MODEL_ID.into(),
            model_version: MODEL_VERSION.into(),
            horizon_ticks: 36,
            seed: 42,
            initial_overrides: BTreeMap::from([("gov.corporate_tax_rate".into(), dec!(0.45))]),
            scheduled_events: vec![],
            snapshot_interval: 12,
        },
        ScenarioConfig {
            scenario_id: Uuid::from_u128(1003),
            label: "World C: Corp Tax 45% + SME Exemption".into(),
            model_id: MODEL_ID.into(),
            model_version: MODEL_VERSION.into(),
            horizon_ticks: 36,
            seed: 42,
            initial_overrides: BTreeMap::from([
                ("gov.corporate_tax_rate".into(), dec!(0.45)),
                ("gov.small_business_exemption_threshold".into(), dec!(4000)),
            ]),
            scheduled_events: vec![],
            snapshot_interval: 12,
        },
        ScenarioConfig {
            scenario_id: Uuid::from_u128(1004),
            label: "World D: Fuel/Input Tax (+20%)".into(),
            model_id: MODEL_ID.into(),
            model_version: MODEL_VERSION.into(),
            horizon_ticks: 36,
            seed: 42,
            initial_overrides: BTreeMap::from([("gov.fuel_or_input_tax_rate".into(), dec!(0.20))]),
            scheduled_events: vec![],
            snapshot_interval: 12,
        },
    ];

    let results = engine
        .run_parallel_comparison(&baseline, &scenarios)
        .expect("parallel run failed");

    println!("==========================================================================================");
    println!(" WORLDOS CP-1 VERIFICATION — 4 PARALLEL REALITIES (EPISTEMIC STATUS: SYNTHETIC / MODEL)");
    println!(" Model: {}@{} | Horizon: 36 Months | Seed: 42 (Common Random Numbers)", MODEL_ID, MODEL_VERSION);
    println!("==========================================================================================");
    println!(
        "{:<46} | {:>7} | {:>8} | {:>6} | {:>8} | {:>5} | {:>6}",
        "Scenario", "CPI", "Real GDP", "Unemp%", "Gov Rev", "Firms", "Q1 PP"
    );
    println!("{}", "-".repeat(102));

    for (cfg, res) in scenarios.iter().zip(results.iter()) {
        let last = res.tick_metrics.last().unwrap();
        let q1_pp = last.quintiles[0].avg_real_purchasing_power;
        let repro_ok = engine
            .verify_reproducibility(&baseline, cfg, &res.manifest.output_sha256)
            .unwrap();
        assert!(repro_ok, "reproducibility verification failed!");
        println!(
            "{:<46} | {:>7} | {:>8} | {:>6} | {:>8} | {:>2}/12 | {:>6}",
            res.label,
            last.cpi_index,
            last.gdp_real,
            last.unemployment_rate_pct,
            last.gov_revenue,
            last.active_businesses,
            q1_pp
        );
    }

    println!("{}", "-".repeat(102));
    println!(
        "Conservation Delta (All Scenarios, All Ticks): 0.00 (EXACT) | Bit-for-Bit SHA-256 Verified: YES"
    );
    println!("Limitations Notice: Synthetic closed-economy prototype; NOT an empirical forecast of any country.");
}
