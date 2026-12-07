use crate::audit_repo::append_audit_event;
use crate::error::DbError;
use crate::resolver::{diff_resolved_entities, resolve_branch_entities, EntityDelta, WorldDiff};
use crate::rls::{begin_tenant_tx, TenantContext};
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::{
    canonical_sha256, DataClassification, EntityRecord, EntityType, EpistemicStatus,
    ProvenanceRecord, WorldKind, WorldMetadata, WorldSnapshot,
};

fn parse_enum<T: serde::de::DeserializeOwned>(s: &str, field: &str) -> Result<T, DbError> {
    serde_json::from_value(serde_json::Value::String(s.to_string()))
        .map_err(|e| DbError::InvalidState(format!("invalid {field} '{s}': {e}")))
}

fn serialize_enum<T: serde::Serialize>(val: &T, field: &str) -> Result<String, DbError> {
    match serde_json::to_value(val)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(DbError::InvalidState(format!(
            "expected string enum for {field}, got {other}"
        ))),
    }
}

pub async fn create_tenant(
    pool: &PgPool,
    tenant_id: Uuid,
    name: &str,
    universe_kind: &str,
) -> Result<(), DbError> {
    sqlx::query("INSERT INTO tenants (tenant_id, name, universe_kind) VALUES ($1, $2, $3)")
        .bind(tenant_id)
        .bind(name)
        .bind(universe_kind)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn insert_provenance(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Option<Uuid>,
    rec: &ProvenanceRecord,
) -> Result<(), DbError> {
    sqlx::query(
        r#"
        INSERT INTO provenance_records (
            provenance_id, tenant_id, source_name, source_uri, source_type,
            collected_at, applicable_start, applicable_end, geographic_scope,
            methodology_notes, license_code, reliability_score, update_frequency,
            uncertainty_notes
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        ON CONFLICT (provenance_id) DO NOTHING
        "#,
    )
    .bind(rec.provenance_id)
    .bind(tenant_id)
    .bind(&rec.source_name)
    .bind(&rec.source_uri)
    .bind(&rec.source_type)
    .bind(rec.collected_at)
    .bind(rec.applicable_start)
    .bind(rec.applicable_end)
    .bind(&rec.geographic_scope)
    .bind(&rec.methodology_notes)
    .bind(&rec.license_code)
    .bind(rec.reliability_score.map(i16::from))
    .bind(&rec.update_frequency)
    .bind(&rec.uncertainty_notes)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Creates a new world along with its initial tick-0 materialized snapshot in one ACID transaction.
pub async fn create_world_with_snapshot(
    pool: &PgPool,
    ctx: TenantContext,
    meta: &WorldMetadata,
    snapshot: &WorldSnapshot,
) -> Result<(), DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    let kind_str = serialize_enum(&meta.world_kind, "world_kind")?;
    let epistemic_str = serialize_enum(&meta.epistemic_status, "epistemic_status")?;
    let class_str = serialize_enum(&meta.classification, "classification")?;

    sqlx::query(
        r#"
        INSERT INTO worlds (
            world_id, tenant_id, name, description, world_kind, is_immutable,
            parent_world_id, parent_snapshot_id, fork_tick, default_currency,
            calendar_system, epistemic_status, classification, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        "#,
    )
    .bind(meta.world_id)
    .bind(ctx.tenant_id)
    .bind(&meta.name)
    .bind(&meta.description)
    .bind(&kind_str)
    .bind(meta.is_immutable)
    .bind(meta.parent_world_id)
    .bind(meta.parent_snapshot_id)
    .bind(meta.fork_tick.map(|t| t as i64))
    .bind(&meta.default_currency)
    .bind(&meta.calendar_system)
    .bind(&epistemic_str)
    .bind(&class_str)
    .bind(ctx.actor_id)
    .execute(&mut *tx)
    .await?;

    let snap_hash = canonical_sha256(snapshot)?;
    let snap_json = serde_json::to_value(snapshot)?;
    sqlx::query(
        r#"
        INSERT INTO world_snapshots (
            snapshot_id, world_id, tenant_id, tick, snapshot_sha256,
            epistemic_status, classification, payload_json
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
    )
    .bind(snapshot.snapshot_id)
    .bind(meta.world_id)
    .bind(ctx.tenant_id)
    .bind(snapshot.tick as i64)
    .bind(&snap_hash)
    .bind(&epistemic_str)
    .bind(&class_str)
    .bind(&snap_json)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        ctx,
        "WORLD_CREATED",
        "world",
        Some(meta.world_id),
        json!({
            "name": meta.name,
            "world_kind": kind_str,
            "is_immutable": meta.is_immutable,
            "snapshot_id": snapshot.snapshot_id,
        }),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn get_world(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
) -> Result<Option<WorldMetadata>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let row = sqlx::query(
        r#"
        SELECT world_id, tenant_id, name, description, world_kind, is_immutable,
               parent_world_id, parent_snapshot_id, fork_tick, default_currency,
               calendar_system, epistemic_status, classification, created_at
        FROM worlds
        WHERE world_id = $1
        "#,
    )
    .bind(world_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    match row {
        None => Ok(None),
        Some(r) => Ok(Some(row_to_world_meta(&r)?)),
    }
}

pub async fn list_worlds(
    pool: &PgPool,
    ctx: TenantContext,
) -> Result<Vec<WorldMetadata>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let rows = sqlx::query(
        r#"
        SELECT world_id, tenant_id, name, description, world_kind, is_immutable,
               parent_world_id, parent_snapshot_id, fork_tick, default_currency,
               calendar_system, epistemic_status, classification, created_at
        FROM worlds
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    rows.iter().map(row_to_world_meta).collect()
}

fn row_to_world_meta(r: &sqlx::postgres::PgRow) -> Result<WorldMetadata, DbError> {
    let kind_s: String = r.try_get("world_kind")?;
    let ep_s: String = r.try_get("epistemic_status")?;
    let cl_s: String = r.try_get("classification")?;
    let fork_tick: Option<i64> = r.try_get("fork_tick")?;

    Ok(WorldMetadata {
        world_id: r.try_get("world_id")?,
        tenant_id: r.try_get("tenant_id")?,
        name: r.try_get("name")?,
        description: r.try_get("description")?,
        world_kind: parse_enum::<WorldKind>(&kind_s, "world_kind")?,
        is_immutable: r.try_get("is_immutable")?,
        parent_world_id: r.try_get("parent_world_id")?,
        parent_snapshot_id: r.try_get("parent_snapshot_id")?,
        fork_tick: fork_tick.map(|t| t as u64),
        default_currency: r.try_get("default_currency")?,
        calendar_system: r.try_get("calendar_system")?,
        epistemic_status: parse_enum::<EpistemicStatus>(&ep_s, "epistemic_status")?,
        classification: parse_enum::<DataClassification>(&cl_s, "classification")?,
        created_at: r.try_get("created_at")?,
    })
}

/// Zero-copy Copy-on-Write world clone.
/// Creates a mutable `CLONED_SCENARIO` child world referencing `parent_world_id` and its snapshot
/// without copying any unchanged `entity_versions` rows.
pub async fn clone_world(
    pool: &PgPool,
    ctx: TenantContext,
    parent_world_id: Uuid,
    new_name: &str,
    new_description: &str,
    fork_tick: Option<u64>,
    classification: DataClassification,
) -> Result<WorldMetadata, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    let parent = sqlx::query(
        r#"
        SELECT world_id, default_currency, calendar_system, epistemic_status
        FROM worlds
        WHERE world_id = $1
        "#,
    )
    .bind(parent_world_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| DbError::NotFound(format!("parent world {parent_world_id}")))?;

    let target_tick = fork_tick.map(|t| t as i64);
    let snap_row = if let Some(t) = target_tick {
        sqlx::query(
            "SELECT snapshot_id, tick FROM world_snapshots WHERE world_id = $1 AND tick <= $2 ORDER BY tick DESC LIMIT 1",
        )
        .bind(parent_world_id)
        .bind(t)
        .fetch_optional(&mut *tx)
        .await?
    } else {
        sqlx::query(
            "SELECT snapshot_id, tick FROM world_snapshots WHERE world_id = $1 ORDER BY tick DESC LIMIT 1",
        )
        .bind(parent_world_id)
        .fetch_optional(&mut *tx)
        .await?
    };

    let (parent_snapshot_id, resolved_tick): (Option<Uuid>, Option<i64>) = match snap_row {
        Some(r) => (Some(r.try_get("snapshot_id")?), Some(r.try_get("tick")?)),
        None => (None, target_tick),
    };

    let child_id = Uuid::new_v4();
    let default_currency: String = parent.try_get("default_currency")?;
    let calendar_system: String = parent.try_get("calendar_system")?;
    let epistemic_s: String = parent.try_get("epistemic_status")?;
    let class_s = serialize_enum(&classification, "classification")?;

    let inserted = sqlx::query(
        r#"
        INSERT INTO worlds (
            world_id, tenant_id, name, description, world_kind, is_immutable,
            parent_world_id, parent_snapshot_id, fork_tick, default_currency,
            calendar_system, epistemic_status, classification, created_by
        )
        VALUES ($1,$2,$3,$4,'CLONED_SCENARIO',FALSE,$5,$6,$7,$8,$9,$10,$11,$12)
        RETURNING world_id, tenant_id, name, description, world_kind, is_immutable,
                  parent_world_id, parent_snapshot_id, fork_tick, default_currency,
                  calendar_system, epistemic_status, classification, created_at
        "#,
    )
    .bind(child_id)
    .bind(ctx.tenant_id)
    .bind(new_name)
    .bind(new_description)
    .bind(parent_world_id)
    .bind(parent_snapshot_id)
    .bind(resolved_tick)
    .bind(&default_currency)
    .bind(&calendar_system)
    .bind(&epistemic_s)
    .bind(&class_s)
    .bind(ctx.actor_id)
    .fetch_one(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        ctx,
        "WORLD_CLONED",
        "world",
        Some(child_id),
        json!({
            "parent_world_id": parent_world_id,
            "parent_snapshot_id": parent_snapshot_id,
            "fork_tick": resolved_tick,
            "name": new_name,
        }),
    )
    .await?;

    let meta = row_to_world_meta(&inserted)?;
    tx.commit().await?;
    Ok(meta)
}

/// Inserts a new bitemporal entity delta version (superseding any active version in this world).
/// Protected by both repository check and PostgreSQL `trg_guard_immutable_entity_versions`.
pub async fn upsert_entity_delta(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
    record: &EntityRecord,
    classification: DataClassification,
    valid_from: DateTime<Utc>,
) -> Result<Uuid, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    let is_immutable: Option<bool> =
        sqlx::query_scalar("SELECT is_immutable FROM worlds WHERE world_id = $1")
            .bind(world_id)
            .fetch_optional(&mut *tx)
            .await?;

    match is_immutable {
        None => return Err(DbError::NotFound(format!("world {world_id}"))),
        Some(true) => return Err(DbError::ImmutableWorld(world_id)),
        Some(false) => {}
    }

    // Supersede prior active assertion in this branch (never overwrite history).
    sqlx::query(
        r#"
        UPDATE entity_versions
        SET superseded_at = NOW()
        WHERE world_id = $1 AND entity_id = $2 AND superseded_at IS NULL
        "#,
    )
    .bind(world_id)
    .bind(record.entity_id)
    .execute(&mut *tx)
    .await?;

    let version_id = Uuid::new_v4();
    let entity_type_s = serialize_enum(&record.entity_type, "entity_type")?;
    let epistemic_s = serialize_enum(&record.epistemic_status, "epistemic_status")?;
    let class_s = serialize_enum(&classification, "classification")?;
    let ext_codes = serde_json::to_value(&record.external_codes)?;

    sqlx::query(
        r#"
        INSERT INTO entity_versions (
            version_id, entity_id, world_id, tenant_id, entity_type, display_name,
            external_codes, valid_from, is_tombstone, epistemic_status,
            provenance_id, classification, attributes
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,FALSE,$9,$10,$11,$12)
        "#,
    )
    .bind(version_id)
    .bind(record.entity_id)
    .bind(world_id)
    .bind(ctx.tenant_id)
    .bind(&entity_type_s)
    .bind(&record.display_name)
    .bind(&ext_codes)
    .bind(valid_from)
    .bind(&epistemic_s)
    .bind(record.provenance_id)
    .bind(&class_s)
    .bind(&record.attributes)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        ctx,
        "ENTITY_UPSERTED",
        "entity",
        Some(record.entity_id),
        json!({ "world_id": world_id, "version_id": version_id }),
    )
    .await?;

    tx.commit().await?;
    Ok(version_id)
}

/// Tombstones an entity inside a mutable child world without affecting parent worlds.
pub async fn tombstone_entity(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
    entity_id: Uuid,
    provenance_id: Uuid,
    classification: DataClassification,
) -> Result<Uuid, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    let is_immutable: Option<bool> =
        sqlx::query_scalar("SELECT is_immutable FROM worlds WHERE world_id = $1")
            .bind(world_id)
            .fetch_optional(&mut *tx)
            .await?;
    match is_immutable {
        None => return Err(DbError::NotFound(format!("world {world_id}"))),
        Some(true) => return Err(DbError::ImmutableWorld(world_id)),
        Some(false) => {}
    }

    sqlx::query(
        "UPDATE entity_versions SET superseded_at = NOW() WHERE world_id = $1 AND entity_id = $2 AND superseded_at IS NULL",
    )
    .bind(world_id)
    .bind(entity_id)
    .execute(&mut *tx)
    .await?;

    let version_id = Uuid::new_v4();
    let class_s = serialize_enum(&classification, "classification")?;
    sqlx::query(
        r#"
        INSERT INTO entity_versions (
            version_id, entity_id, world_id, tenant_id, entity_type, display_name,
            valid_from, is_tombstone, epistemic_status, provenance_id, classification, attributes
        )
        VALUES ($1,$2,$3,$4,'policy','TOMBSTONE',NOW(),TRUE,'USER_ASSUMPTION',$5,$6,'{}'::jsonb)
        "#,
    )
    .bind(version_id)
    .bind(entity_id)
    .bind(world_id)
    .bind(ctx.tenant_id)
    .bind(provenance_id)
    .bind(&class_s)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        ctx,
        "ENTITY_TOMBSTONED",
        "entity",
        Some(entity_id),
        json!({ "world_id": world_id, "version_id": version_id }),
    )
    .await?;

    tx.commit().await?;
    Ok(version_id)
}

/// Resolves the effective `WorldSnapshot` for `world_id` by walking its ancestry chain,
/// loading the nearest base snapshot, and applying all active Copy-on-Write delta layers.
pub async fn resolve_world_snapshot(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
) -> Result<WorldSnapshot, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;

    // Recursive CTE returning lineage from root (highest depth) down to target world (depth 0).
    let chain_rows = sqlx::query(
        r#"
        WITH RECURSIVE lineage AS (
            SELECT world_id, parent_world_id, parent_snapshot_id, 0 AS depth
            FROM worlds
            WHERE world_id = $1
            UNION ALL
            SELECT w.world_id, w.parent_world_id, w.parent_snapshot_id, l.depth + 1
            FROM worlds w
            JOIN lineage l ON w.world_id = l.parent_world_id
            WHERE l.depth < 64
        )
        SELECT world_id, parent_snapshot_id, depth
        FROM lineage
        ORDER BY depth DESC
        "#,
    )
    .bind(world_id)
    .fetch_all(&mut *tx)
    .await?;

    if chain_rows.is_empty() {
        return Err(DbError::NotFound(format!("world {world_id}")));
    }

    // Find the exact starting snapshot along the lineage.
    // Rule: If a world has an explicit `parent_snapshot_id` (it was cloned/forked at a specific tick),
    // ALWAYS start from that exact `parent_snapshot_id` so post-run checkpoints on the child world
    // never overwrite its initial state during `reproduce_run`. Otherwise (root world), load its
    // own earliest (tick-0) baseline snapshot.
    let mut base_snapshot: Option<WorldSnapshot> = None;
    let mut apply_from_idx = 0usize;

    for (idx, row) in chain_rows.iter().enumerate().rev() {
        let wid: Uuid = row.try_get("world_id")?;
        let parent_snap_id: Option<Uuid> = row.try_get("parent_snapshot_id")?;

        if let Some(psid) = parent_snap_id {
            let forked_payload: Option<serde_json::Value> = sqlx::query_scalar(
                "SELECT payload_json FROM world_snapshots WHERE snapshot_id = $1",
            )
            .bind(psid)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(payload) = forked_payload {
                base_snapshot = Some(serde_json::from_value(payload)?);
                apply_from_idx = idx;
                break;
            }
        } else {
            let own_payload: Option<serde_json::Value> = sqlx::query_scalar(
                "SELECT payload_json FROM world_snapshots WHERE world_id = $1 ORDER BY tick ASC LIMIT 1",
            )
            .bind(wid)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(payload) = own_payload {
                base_snapshot = Some(serde_json::from_value(payload)?);
                apply_from_idx = idx;
                break;
            }
        }
    }

    let mut resolved_snap = base_snapshot
        .ok_or_else(|| DbError::NotFound(format!("no materialized snapshot for lineage of {world_id}")))?;
    resolved_snap.world_id = world_id;

    // Collect active delta layers from snapshot world down to target world.
    let mut delta_layers: Vec<Vec<EntityDelta>> = Vec::new();
    for row in &chain_rows[apply_from_idx..] {
        let wid: Uuid = row.try_get("world_id")?;
        let ev_rows = sqlx::query(
            r#"
            SELECT entity_id, entity_type, display_name, external_codes,
                   is_tombstone, epistemic_status, provenance_id, attributes
            FROM entity_versions
            WHERE world_id = $1 AND superseded_at IS NULL
            ORDER BY recorded_at ASC
            "#,
        )
        .bind(wid)
        .fetch_all(&mut *tx)
        .await?;

        let mut layer = Vec::with_capacity(ev_rows.len());
        for er in ev_rows {
            let entity_id: Uuid = er.try_get("entity_id")?;
            let is_tombstone: bool = er.try_get("is_tombstone")?;
            if is_tombstone {
                layer.push(EntityDelta {
                    entity_id,
                    is_tombstone: true,
                    record: None,
                });
            } else {
                let et_s: String = er.try_get("entity_type")?;
                let ep_s: String = er.try_get("epistemic_status")?;
                let ext_json: serde_json::Value = er.try_get("external_codes")?;
                let external_codes: BTreeMap<String, String> = serde_json::from_value(ext_json)?;
                layer.push(EntityDelta {
                    entity_id,
                    is_tombstone: false,
                    record: Some(EntityRecord {
                        entity_id,
                        entity_type: parse_enum::<EntityType>(&et_s, "entity_type")?,
                        display_name: er.try_get("display_name")?,
                        external_codes,
                        epistemic_status: parse_enum::<EpistemicStatus>(&ep_s, "epistemic_status")?,
                        provenance_id: er.try_get("provenance_id")?,
                        attributes: er.try_get("attributes")?,
                    }),
                });
            }
        }
        delta_layers.push(layer);
    }

    tx.commit().await?;

    resolved_snap.entities = resolve_branch_entities(&resolved_snap.entities, &delta_layers);
    Ok(resolved_snap)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapshotSummary {
    pub snapshot_id: Uuid,
    pub world_id: Uuid,
    pub tick: u64,
    pub snapshot_sha256: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_world_snapshots(
    pool: &PgPool,
    ctx: TenantContext,
    world_id: Uuid,
) -> Result<Vec<SnapshotSummary>, DbError> {
    let mut tx = begin_tenant_tx(pool, ctx).await?;
    let rows = sqlx::query(
        r#"
        SELECT snapshot_id, world_id, tick, snapshot_sha256, created_at
        FROM world_snapshots
        WHERE world_id = $1
        ORDER BY tick ASC
        "#,
    )
    .bind(world_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let tick: i64 = r.try_get("tick")?;
        out.push(SnapshotSummary {
            snapshot_id: r.try_get("snapshot_id")?,
            world_id: r.try_get("world_id")?,
            tick: tick as u64,
            snapshot_sha256: r.try_get("snapshot_sha256")?,
            created_at: r.try_get("created_at")?,
        });
    }
    Ok(out)
}

/// Computes a structured entity, parameter, and epistemic diff between two worlds.
pub async fn diff_worlds(
    pool: &PgPool,
    ctx: TenantContext,
    world_a_id: Uuid,
    world_b_id: Uuid,
) -> Result<WorldDiff, DbError> {
    let snap_a = resolve_world_snapshot(pool, ctx, world_a_id).await?;
    let snap_b = resolve_world_snapshot(pool, ctx, world_b_id).await?;
    Ok(diff_resolved_entities(
        world_a_id,
        &snap_a.entities,
        world_b_id,
        &snap_b.entities,
    ))
}
