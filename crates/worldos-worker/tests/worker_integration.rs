use chrono::Utc;
use rust_decimal_macros::dec;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;
use worldos_db::runs_repo::{create_scenario_and_enqueue_run, get_run_with_metrics};
use worldos_db::worlds_repo::{clone_world, create_tenant, create_world_with_snapshot};
use worldos_db::{connect_pool, run_migrations, TenantContext};
use worldos_domain::{
    DataClassification, EpistemicStatus, ScenarioConfig, ScheduledEvent, WorldKind, WorldMetadata,
};
use worldos_sim::{create_synthetic_baseline_snapshot, default_engine, MODEL_ID, MODEL_VERSION};
use worldos_worker::{
    reproduce_run, ArtifactStore, LocalFsArtifactStore, WorkerConfig, WorkerRuntime,
};

fn admin_database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok()
}

fn app_database_url() -> Option<String> {
    let admin = admin_database_url()?;
    Some(admin.replace(
        "postgres://worldos:worldos_dev_password@",
        "postgres://worldos_app:worldos_app_dev_password@",
    ))
}

#[tokio::test]
async fn cp3_worker_concurrent_4_worlds_resource_cap_mid_run_fork_and_reproduce() {
    let Some(admin_url) = admin_database_url() else {
        eprintln!("Skipping CP-3 live Postgres worker test: DATABASE_URL not set");
        return;
    };
    let app_url = app_database_url().unwrap();

    let admin_pool = connect_pool(&admin_url, 4).await.expect("admin pool");
    run_migrations(&admin_pool).await.expect("migrations");
    let app_pool = connect_pool(&app_url, 12).await.expect("app pool");

    let tenant_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();
    create_tenant(&admin_pool, tenant_id, "CP-3 Scenario Lab Tenant", "RESEARCH")
        .await
        .expect("create tenant");
    let ctx = TenantContext {
        tenant_id,
        actor_id,
    };

    // 1. Create immutable synthetic baseline world.
    let base_world_id = Uuid::new_v4();
    let base_snap = create_synthetic_baseline_snapshot(base_world_id, Uuid::new_v4());
    let base_meta = WorldMetadata {
        world_id: base_world_id,
        tenant_id,
        name: "CP-3 Synthetic Baseline".into(),
        description: "Immutable baseline for 4-world worker batch".into(),
        world_kind: WorldKind::RealityBaseline,
        is_immutable: true,
        parent_world_id: None,
        parent_snapshot_id: None,
        fork_tick: None,
        default_currency: "XSY".into(),
        calendar_system: "ISO_8601".into(),
        epistemic_status: EpistemicStatus::Synthetic,
        classification: DataClassification::Synthetic,
        created_at: Utc::now(),
    };
    create_world_with_snapshot(&app_pool, ctx, &base_meta, &base_snap)
        .await
        .expect("create baseline");

    // 2. Clone 4 parallel worlds and enqueue all 4 scenarios simultaneously.
    let specs = vec![
        ("World A: Baseline", BTreeMap::new()),
        (
            "World B: Corp Tax 45%",
            BTreeMap::from([("gov.corporate_tax_rate".into(), dec!(0.45))]),
        ),
        (
            "World C: Corp Tax 45% + SME Shield",
            BTreeMap::from([
                ("gov.corporate_tax_rate".into(), dec!(0.45)),
                ("gov.small_business_exemption_threshold".into(), dec!(4000)),
            ]),
        ),
        (
            "World D: Fuel/Input Tax +20%",
            BTreeMap::from([("gov.fuel_or_input_tax_rate".into(), dec!(0.20))]),
        ),
    ];

    let mut world_ids = Vec::new();
    let mut run_ids = Vec::new();
    for (label, overrides) in specs {
        let cloned = clone_world(
            &app_pool,
            ctx,
            base_world_id,
            label,
            "Parallel branch",
            Some(0),
            DataClassification::Synthetic,
        )
        .await
        .expect("clone world");

        let cfg = ScenarioConfig {
            scenario_id: Uuid::new_v4(),
            label: label.into(),
            model_id: MODEL_ID.into(),
            model_version: MODEL_VERSION.into(),
            horizon_ticks: 24,
            seed: 42,
            initial_overrides: overrides,
            scheduled_events: vec![],
            snapshot_interval: 6,
        };
        let run_id = create_scenario_and_enqueue_run(
            &app_pool,
            ctx,
            cloned.world_id,
            &cfg,
            DataClassification::Synthetic,
        )
        .await
        .expect("enqueue scenario");

        world_ids.push(cloned.world_id);
        run_ids.push(run_id);
    }

    // Also enqueue a 5th run exceeding the worker's `max_horizon_ticks` cap (cap = 60, request = 120).
    let capped_cfg = ScenarioConfig {
        scenario_id: Uuid::new_v4(),
        label: "Over-Cap Resource Rejection Test".into(),
        model_id: MODEL_ID.into(),
        model_version: MODEL_VERSION.into(),
        horizon_ticks: 120,
        seed: 42,
        initial_overrides: BTreeMap::new(),
        scheduled_events: vec![],
        snapshot_interval: 12,
    };
    let capped_run_id = create_scenario_and_enqueue_run(
        &app_pool,
        ctx,
        world_ids[0],
        &capped_cfg,
        DataClassification::Synthetic,
    )
    .await
    .expect("enqueue over-cap run");

    // 3. Drain all 5 jobs concurrently with worker cap = 60 ticks.
    let artifact_dir = std::env::temp_dir().join(format!("worldos_cp3_artifacts_{}", Uuid::new_v4()));
    let store = Arc::new(LocalFsArtifactStore::new(&artifact_dir));
    let engine = Arc::new(default_engine());
    let worker = WorkerRuntime::new(
        app_pool.clone(),
        engine.clone(),
        store.clone(),
        WorkerConfig {
            worker_id: "cp3-test-worker".into(),
            max_concurrency: 4,
            max_horizon_ticks: 60,
            run_timeout: Duration::from_secs(30),
            poll_interval: Duration::from_millis(50),
        },
    );

    let drained = worker.drain_queue_concurrently().await.expect("drain queue");
    assert!(drained.len() >= 5);

    // 4. Verify all 4 parallel scenarios COMPLETED, wrote artifact bundles, and match bit-for-bit reproduction.
    let mut final_cpis = Vec::new();
    for &rid in &run_ids {
        let (rec, metrics) = get_run_with_metrics(&app_pool, ctx, rid)
            .await
            .expect("fetch run")
            .expect("run exists");
        assert_eq!(rec.status, "COMPLETED");
        assert_eq!(metrics.len(), 24);
        final_cpis.push(metrics.last().unwrap().cpi_index);

        let bundle = store.read_run_bundle(tenant_id, rid).expect("artifact bundle exists");
        assert_eq!(
            Some(bundle.manifest.output_sha256.as_str()),
            rec.output_sha256.as_deref()
        );

        let repro = reproduce_run(&app_pool, ctx, engine.clone(), rid)
            .await
            .expect("reproduce run");
        assert!(
            repro.matched,
            "bit-for-bit SHA-256 reproducibility check MUST pass for run {rid}"
        );
    }
    // World D (fuel/input tax) CPI strictly higher than World A baseline CPI.
    assert!(final_cpis[3] > final_cpis[0]);

    // 5. Verify over-cap run cleanly transitioned to FAILED with resource limit error.
    let (capped_rec, _) = get_run_with_metrics(&app_pool, ctx, capped_run_id)
        .await
        .expect("fetch capped run")
        .expect("capped run exists");
    assert_eq!(capped_rec.status, "FAILED");
    assert!(capped_rec
        .error_message
        .as_deref()
        .unwrap_or("")
        .contains("resource limit exceeded"));

    // 6. MID-RUN FORK FROM PERSISTED CHECKPOINT: Fork World A at Tick 12, apply Tick-13 Fuel Shock, run 12 ticks.
    let fork_world = clone_world(
        &app_pool,
        ctx,
        world_ids[0],
        "World A2: Forked at Tick 12 with Fuel Shock",
        "Counterfactual branch starting from persisted tick-12 checkpoint",
        Some(12),
        DataClassification::Synthetic,
    )
    .await
    .expect("fork at tick 12");
    assert_eq!(fork_world.fork_tick, Some(12));

    let fork_cfg = ScenarioConfig {
        scenario_id: Uuid::new_v4(),
        label: "Tick-13 Emergency Fuel Levy".into(),
        model_id: MODEL_ID.into(),
        model_version: MODEL_VERSION.into(),
        horizon_ticks: 12,
        seed: 42,
        initial_overrides: BTreeMap::new(),
        scheduled_events: vec![ScheduledEvent {
            tick: 13,
            label: "Emergency Fuel Tax +30%".into(),
            parameter_overrides: BTreeMap::from([("gov.fuel_or_input_tax_rate".into(), dec!(0.30))]),
        }],
        snapshot_interval: 6,
    };
    let fork_run_id = create_scenario_and_enqueue_run(
        &app_pool,
        ctx,
        fork_world.world_id,
        &fork_cfg,
        DataClassification::Synthetic,
    )
    .await
    .expect("enqueue fork run");

    worker.drain_queue_concurrently().await.expect("execute fork run");

    let (fork_rec, fork_metrics) = get_run_with_metrics(&app_pool, ctx, fork_run_id)
        .await
        .expect("fetch fork run")
        .expect("fork run exists");
    assert_eq!(fork_rec.status, "COMPLETED");
    assert_eq!(fork_metrics.first().unwrap().tick, 13);
    assert_eq!(fork_metrics.last().unwrap().tick, 24);
    assert!(
        fork_metrics.last().unwrap().cpi_index > final_cpis[0],
        "forked shock CPI ({}) must exceed unshocked parent World A CPI ({})",
        fork_metrics.last().unwrap().cpi_index,
        final_cpis[0]
    );

    // Mid-run fork must ALSO pass bit-for-bit reproducibility!
    let fork_repro = reproduce_run(&app_pool, ctx, engine.clone(), fork_run_id)
        .await
        .expect("reproduce mid-run fork");
    assert!(fork_repro.matched);

    // Cleanup temp artifacts.
    let _ = std::fs::remove_dir_all(&artifact_dir);
}
