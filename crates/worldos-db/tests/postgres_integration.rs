use chrono::Utc;
use rust_decimal_macros::dec;
use serde_json::json;
use sqlx::Row;
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_db::audit_repo::{verify_audit_chain, AuditEventRecord};
use worldos_db::runs_repo::{
    claim_next_queued_run, complete_run, create_scenario_and_enqueue_run, get_run_with_metrics,
};
use worldos_db::worlds_repo::{
    clone_world, create_tenant, create_world_with_snapshot, diff_worlds, get_world,
    insert_provenance, resolve_world_snapshot, tombstone_entity, upsert_entity_delta,
};
use worldos_db::{begin_tenant_tx, connect_pool, run_migrations, DbError, TenantContext};
use worldos_domain::{
    DataClassification, EntityRecord, EntityType, EpistemicStatus, ProvenanceRecord,
    ScenarioConfig, WorldKind, WorldMetadata,
};
use worldos_sim::{create_synthetic_baseline_snapshot, default_engine, MODEL_ID, MODEL_VERSION};

fn admin_database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok()
}

fn app_database_url() -> Option<String> {
    let admin = admin_database_url()?;
    // Connect as non-superuser `worldos_app` role created in migration 0002 so PostgreSQL RLS is enforced.
    Some(admin.replace(
        "postgres://worldos:worldos_dev_password@",
        "postgres://worldos_app:worldos_app_dev_password@",
    ))
}

#[tokio::test]
async fn cp2_postgres_rls_cow_immutability_queue_and_audit_integration() {
    let Some(admin_url) = admin_database_url() else {
        eprintln!("Skipping live Postgres integration test: DATABASE_URL not set");
        return;
    };
    let app_url = app_database_url().unwrap();

    // 1. Run migrations as admin/owner, then connect as non-superuser `worldos_app` for strict RLS.
    let admin_pool = connect_pool(&admin_url, 4).await.expect("connect admin pool");
    run_migrations(&admin_pool).await.expect("migrations succeed");

    let app_pool = connect_pool(&app_url, 8).await.expect("connect non-superuser app pool");

    let tenant_a = Uuid::new_v4();
    let tenant_b = Uuid::new_v4();
    let actor_a = Uuid::new_v4();
    let actor_b = Uuid::new_v4();
    create_tenant(&admin_pool, tenant_a, "Tenant A Research", "RESEARCH")
        .await
        .expect("create tenant A");
    create_tenant(&admin_pool, tenant_b, "Tenant B Treasury", "GOVERNMENT")
        .await
        .expect("create tenant B");

    let ctx_a = TenantContext {
        tenant_id: tenant_a,
        actor_id: actor_a,
    };
    let ctx_b = TenantContext {
        tenant_id: tenant_b,
        actor_id: actor_b,
    };

    // Insert provenance record.
    let prov_id = Uuid::new_v4();
    {
        let mut tx = begin_tenant_tx(&app_pool, ctx_a).await.unwrap();
        insert_provenance(
            &mut tx,
            Some(tenant_a),
            &ProvenanceRecord {
                provenance_id: prov_id,
                source_name: "WORLDOS Synthetic Generator v0.1".into(),
                source_uri: None,
                source_type: "synthetic".into(),
                collected_at: Utc::now(),
                applicable_start: None,
                applicable_end: None,
                geographic_scope: "SYNTHETIC".into(),
                methodology_notes: Some("CP-2 integration test synthetic baseline".into()),
                license_code: "CC0-1.0".into(),
                reliability_score: Some(100),
                update_frequency: None,
                uncertainty_notes: Some("Synthetic test data".into()),
            },
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }

    // 2. Create an IMMUTABLE Reality Baseline world inside Tenant A (private classification).
    let base_world_id = Uuid::new_v4();
    let base_snap_id = Uuid::new_v4();
    let base_snap = create_synthetic_baseline_snapshot(base_world_id, base_snap_id);
    let base_entity_count = base_snap.entities.len();
    assert!(base_entity_count >= 13);

    let base_meta = WorldMetadata {
        world_id: base_world_id,
        tenant_id: tenant_a,
        name: "Immutable Synthetic Baseline".into(),
        description: "Protected reference world".into(),
        world_kind: WorldKind::RealityBaseline,
        is_immutable: true,
        parent_world_id: None,
        parent_snapshot_id: None,
        fork_tick: None,
        default_currency: "XSY".into(),
        calendar_system: "ISO_8601".into(),
        epistemic_status: EpistemicStatus::Synthetic,
        classification: DataClassification::ConfidentialBusiness,
        created_at: Utc::now(),
    };

    create_world_with_snapshot(&app_pool, ctx_a, &base_meta, &base_snap)
        .await
        .expect("create baseline world");

    // 3. RLS CROSS-TENANT ISOLATION CHECK: Tenant B MUST NOT see Tenant A's private world.
    let invisible_to_b = get_world(&app_pool, ctx_b, base_world_id)
        .await
        .expect("query succeeds");
    assert!(
        invisible_to_b.is_none(),
        "SECURITY FAILURE: Tenant B could read Tenant A's confidential world!"
    );

    // 4. IMMUTABILITY GUARD CHECK: Repository AND DB trigger must reject mutating immutable baseline.
    let first_entity_id = *base_snap.entities.keys().next().unwrap();
    let mut modified_rec = base_snap.entities[&first_entity_id].clone();
    modified_rec.provenance_id = prov_id;
    modified_rec.display_name = "Illegal Mutation".into();

    let repo_err = upsert_entity_delta(
        &app_pool,
        ctx_a,
        base_world_id,
        &modified_rec,
        DataClassification::ConfidentialBusiness,
        Utc::now(),
    )
    .await;
    assert!(matches!(repo_err, Err(DbError::ImmutableWorld(_))));

    // Also prove the raw SQL trigger fires even if repository checks are bypassed!
    let mut raw_tx = begin_tenant_tx(&app_pool, ctx_a).await.unwrap();
    let trigger_res = sqlx::query(
        r#"
        INSERT INTO entity_versions (
            version_id, entity_id, world_id, tenant_id, entity_type, display_name,
            valid_from, is_tombstone, epistemic_status, provenance_id, classification, attributes
        )
        VALUES ($1,$2,$3,$4,'government','Raw Bypass Attempt',NOW(),FALSE,'USER_ASSUMPTION',$5,'CONFIDENTIAL_BUSINESS','{}'::jsonb)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(first_entity_id)
    .bind(base_world_id)
    .bind(tenant_a)
    .bind(prov_id)
    .execute(&mut *raw_tx)
    .await;
    assert!(
        trigger_res.is_err(),
        "DB trigger MUST block raw INSERT into immutable world"
    );
    raw_tx.rollback().await.unwrap();

    // 5. ZERO-COPY COPY-ON-WRITE CLONE CHECK.
    let child_meta = clone_world(
        &app_pool,
        ctx_a,
        base_world_id,
        "World B — Fuel Tax Branch",
        "Cloned from immutable baseline",
        Some(0),
        DataClassification::ConfidentialBusiness,
    )
    .await
    .expect("clone world");

    let mut count_tx = begin_tenant_tx(&app_pool, ctx_a).await.unwrap();
    let child_delta_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM entity_versions WHERE world_id = $1")
            .bind(child_meta.world_id)
            .fetch_one(&mut *count_tx)
            .await
            .unwrap();
    count_tx.commit().await.unwrap();
    assert_eq!(
        child_delta_rows, 0,
        "CoW clone MUST copy 0 entity rows initially"
    );

    // Modify 1 entity & tombstone 1 entity & add 1 new entity in the child branch.
    let second_entity_id = *base_snap.entities.keys().nth(1).unwrap();
    modified_rec.display_name = "Treasury (Policy Override)".into();
    modified_rec.epistemic_status = EpistemicStatus::UserAssumption;
    modified_rec.attributes = json!({ "fuel_tax_note": "raised +20%" });

    upsert_entity_delta(
        &app_pool,
        ctx_a,
        child_meta.world_id,
        &modified_rec,
        DataClassification::ConfidentialBusiness,
        Utc::now(),
    )
    .await
    .expect("upsert child entity override");

    tombstone_entity(
        &app_pool,
        ctx_a,
        child_meta.world_id,
        second_entity_id,
        prov_id,
        DataClassification::ConfidentialBusiness,
    )
    .await
    .expect("tombstone child entity");

    let new_entity = EntityRecord {
        entity_id: Uuid::new_v4(),
        entity_type: EntityType::Policy,
        display_name: "SME Tax Shield Act".into(),
        external_codes: BTreeMap::new(),
        epistemic_status: EpistemicStatus::Hypothetical,
        provenance_id: prov_id,
        attributes: json!({ "threshold": 4000 }),
    };
    upsert_entity_delta(
        &app_pool,
        ctx_a,
        child_meta.world_id,
        &new_entity,
        DataClassification::ConfidentialBusiness,
        Utc::now(),
    )
    .await
    .expect("add new child entity");

    // Verify diff between baseline and child world.
    let diff = diff_worlds(&app_pool, ctx_a, base_world_id, child_meta.world_id)
        .await
        .expect("diff worlds");
    assert_eq!(diff.added_entities.len(), 1);
    assert_eq!(diff.removed_entity_ids, vec![second_entity_id]);
    assert_eq!(diff.modified_entities.len(), 1);
    assert_eq!(
        diff.modified_entities[0].epistemic_after,
        EpistemicStatus::UserAssumption
    );

    // 6. END-TO-END JOB QUEUE (`SKIP LOCKED`) + SIMULATION EXECUTION + METRICS STORAGE.
    let scenario_cfg = ScenarioConfig {
        scenario_id: Uuid::new_v4(),
        label: "CP-2 Queued Run".into(),
        model_id: MODEL_ID.into(),
        model_version: MODEL_VERSION.into(),
        horizon_ticks: 12,
        seed: 42,
        initial_overrides: BTreeMap::from([("gov.fuel_or_input_tax_rate".into(), dec!(0.20))]),
        scheduled_events: vec![],
        snapshot_interval: 6,
    };

    let run_id = create_scenario_and_enqueue_run(
        &app_pool,
        ctx_a,
        child_meta.world_id,
        &scenario_cfg,
        DataClassification::ConfidentialBusiness,
    )
    .await
    .expect("enqueue run");

    let job = claim_next_queued_run(&app_pool, "worker-test-1")
        .await
        .expect("claim run")
        .expect("a queued run should exist");
    assert_eq!(job.run_id, run_id);

    // Second concurrent claim must NOT double-claim our run.
    let second_claim = claim_next_queued_run(&app_pool, "worker-test-2")
        .await
        .expect("second claim check");
    assert!(second_claim.is_none() || second_claim.unwrap().run_id != run_id);

    let resolved_for_sim = resolve_world_snapshot(&app_pool, ctx_a, job.world_id)
        .await
        .expect("resolve snapshot for worker");
    let sim_res = default_engine()
        .run(&resolved_for_sim, &job.config)
        .expect("run simulation");

    complete_run(&app_pool, &job, &resolved_for_sim, &sim_res)
        .await
        .expect("persist completed run");

    let (status_rec, stored_metrics) = get_run_with_metrics(&app_pool, ctx_a, run_id)
        .await
        .expect("fetch run")
        .expect("run visible to Tenant A");
    assert_eq!(status_rec.status, "COMPLETED");
    assert_eq!(stored_metrics.len(), 12);
    assert_eq!(
        status_rec.output_sha256.as_deref(),
        Some(sim_res.manifest.output_sha256.as_str())
    );

    // Tenant B still CANNOT see Tenant A's simulation run!
    let hidden_run = get_run_with_metrics(&app_pool, ctx_b, run_id)
        .await
        .expect("rls query");
    assert!(hidden_run.is_none());

    // 7. AUDIT HASH-CHAIN VERIFICATION & APPEND-ONLY TRIGGER CHECK.
    let mut audit_tx = begin_tenant_tx(&app_pool, ctx_a).await.unwrap();
    let rows = sqlx::query(
        r#"
        SELECT audit_id, tenant_id, actor_id, action, resource_type, resource_id,
               details_json, prev_hash, event_hash, created_at
        FROM audit_events
        WHERE tenant_id = $1
        ORDER BY created_at ASC, audit_id ASC
        "#,
    )
    .bind(tenant_a)
    .fetch_all(&mut *audit_tx)
    .await
    .unwrap();
    let events: Vec<AuditEventRecord> = rows
        .iter()
        .map(|r| AuditEventRecord {
            audit_id: r.try_get("audit_id").unwrap(),
            tenant_id: r.try_get("tenant_id").unwrap(),
            actor_id: r.try_get("actor_id").unwrap(),
            action: r.try_get("action").unwrap(),
            resource_type: r.try_get("resource_type").unwrap(),
            resource_id: r.try_get("resource_id").unwrap(),
            details_json: r.try_get("details_json").unwrap(),
            prev_hash: r.try_get("prev_hash").unwrap(),
            event_hash: r.try_get("event_hash").unwrap(),
            created_at: r.try_get("created_at").unwrap(),
        })
        .collect();
    assert!(events.len() >= 5);
    assert!(verify_audit_chain(&events).unwrap());

    // Attempting to DELETE an audit event MUST fail at DB trigger level!
    let del_res = sqlx::query("DELETE FROM audit_events WHERE audit_id = $1")
        .bind(events[0].audit_id)
        .execute(&mut *audit_tx)
        .await;
    assert!(del_res.is_err(), "audit_events MUST be append-only");
    audit_tx.rollback().await.unwrap();
}
