use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_db::worlds_repo::{
    clone_world, create_world_with_snapshot, diff_worlds, get_world, insert_provenance,
    list_world_snapshots, list_worlds, resolve_world_snapshot, upsert_entity_delta,
    SnapshotSummary,
};
use worldos_db::{begin_tenant_tx, WorldDiff};
use worldos_domain::{
    DataClassification, EntityRecord, EntityType, EpistemicStatus, ModelMetadata, ProvenanceRecord,
    WorldKind, WorldMetadata,
};
use worldos_sim::create_synthetic_baseline_snapshot;

#[derive(Debug, Deserialize)]
pub struct CreateSyntheticBaselineRequest {
    pub name: String,
    pub description: Option<String>,
    pub immutable: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CloneWorldRequest {
    pub name: String,
    pub description: Option<String>,
    pub fork_tick: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertEntityRequest {
    pub entity_id: Option<Uuid>,
    pub entity_type: EntityType,
    pub display_name: String,
    pub epistemic_status: Option<EpistemicStatus>,
    pub attributes: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct WorldDetailResponse {
    pub world: WorldMetadata,
    pub entity_count: usize,
    pub snapshots: Vec<SnapshotSummary>,
}

#[derive(Debug, Serialize)]
pub struct WorldEntitiesResponse {
    pub world_id: Uuid,
    pub tick: u64,
    pub epistemic_status: EpistemicStatus,
    pub entities: Vec<EntityRecord>,
}

pub async fn list_models(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Json<Vec<ModelMetadata>> {
    Json(state.engine.registry().list_metadata())
}

pub async fn list_tenant_worlds(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<WorldMetadata>>, ApiError> {
    let worlds = list_worlds(&state.pool, user.tenant_ctx()).await?;
    Ok(Json(worlds))
}

pub async fn create_synthetic_baseline(
    user: AuthUser,
    State(state): State<AppState>,
    Json(req): Json<CreateSyntheticBaselineRequest>,
) -> Result<(StatusCode, Json<WorldDetailResponse>), ApiError> {
    user.require_modeler_or_above()?;
    if req.name.trim().is_empty() {
        return Err(ApiError::BadRequest("world name cannot be empty".into()));
    }

    let ctx = user.tenant_ctx();
    let world_id = Uuid::new_v4();
    let snap = create_synthetic_baseline_snapshot(world_id, Uuid::new_v4());
    let is_immutable = req.immutable.unwrap_or(true);
    let world_kind = if is_immutable {
        WorldKind::RealityBaseline
    } else {
        WorldKind::Fictional
    };

    let meta = WorldMetadata {
        world_id,
        tenant_id: user.tenant_id,
        name: req.name.trim().to_string(),
        description: req.description.unwrap_or_else(|| {
            "Synthetic 200-household, 12-business closed-economy baseline (Milestone 1).".into()
        }),
        world_kind,
        is_immutable,
        parent_world_id: None,
        parent_snapshot_id: None,
        fork_tick: None,
        default_currency: snap.default_currency.clone(),
        calendar_system: "ISO_8601".into(),
        epistemic_status: EpistemicStatus::Synthetic,
        classification: DataClassification::Synthetic,
        created_at: Utc::now(),
    };

    create_world_with_snapshot(&state.pool, ctx, &meta, &snap).await?;
    let snapshots = list_world_snapshots(&state.pool, ctx, world_id).await?;

    Ok((
        StatusCode::CREATED,
        Json(WorldDetailResponse {
            world: meta,
            entity_count: snap.entities.len(),
            snapshots,
        }),
    ))
}

pub async fn get_world_detail(
    user: AuthUser,
    State(state): State<AppState>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<WorldDetailResponse>, ApiError> {
    let ctx = user.tenant_ctx();
    let world = get_world(&state.pool, ctx, world_id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("world {world_id} not found")))?;
    let snap = resolve_world_snapshot(&state.pool, ctx, world_id).await?;
    let snapshots = list_world_snapshots(&state.pool, ctx, world_id).await?;

    Ok(Json(WorldDetailResponse {
        world,
        entity_count: snap.entities.len(),
        snapshots,
    }))
}

pub async fn get_world_entities(
    user: AuthUser,
    State(state): State<AppState>,
    Path(world_id): Path<Uuid>,
) -> Result<Json<WorldEntitiesResponse>, ApiError> {
    let ctx = user.tenant_ctx();
    let _ = get_world(&state.pool, ctx, world_id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("world {world_id} not found")))?;
    let snap = resolve_world_snapshot(&state.pool, ctx, world_id).await?;

    Ok(Json(WorldEntitiesResponse {
        world_id,
        tick: snap.tick,
        epistemic_status: snap.epistemic_status,
        entities: snap.entities.into_values().collect(),
    }))
}

pub async fn clone_world_handler(
    user: AuthUser,
    State(state): State<AppState>,
    Path(world_id): Path<Uuid>,
    Json(req): Json<CloneWorldRequest>,
) -> Result<(StatusCode, Json<WorldMetadata>), ApiError> {
    user.require_modeler_or_above()?;
    if req.name.trim().is_empty() {
        return Err(ApiError::BadRequest("cloned world name cannot be empty".into()));
    }
    let child = clone_world(
        &state.pool,
        user.tenant_ctx(),
        world_id,
        req.name.trim(),
        req.description.as_deref().unwrap_or("Cloned scenario branch"),
        req.fork_tick,
        DataClassification::Synthetic,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(child)))
}

pub async fn upsert_world_entity(
    user: AuthUser,
    State(state): State<AppState>,
    Path(world_id): Path<Uuid>,
    Json(req): Json<UpsertEntityRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    user.require_modeler_or_above()?;
    let ctx = user.tenant_ctx();

    let prov_id = Uuid::new_v4();
    {
        let mut tx = begin_tenant_tx(&state.pool, ctx).await?;
        insert_provenance(
            &mut tx,
            Some(user.tenant_id),
            &ProvenanceRecord {
                provenance_id: prov_id,
                source_name: format!("User Assumption ({})", user.email),
                source_uri: None,
                source_type: "user_input".into(),
                collected_at: Utc::now(),
                applicable_start: None,
                applicable_end: None,
                geographic_scope: "SCENARIO_BRANCH".into(),
                methodology_notes: Some("Manual entity edit via WORLDOS API".into()),
                license_code: "INTERNAL".into(),
                reliability_score: None,
                update_frequency: None,
                uncertainty_notes: Some("User-supplied assumption".into()),
            },
        )
        .await?;
        tx.commit()
            .await
            .map_err(worldos_db::DbError::from)?;
    }

    let entity_id = req.entity_id.unwrap_or_else(Uuid::new_v4);
    let record = EntityRecord {
        entity_id,
        entity_type: req.entity_type,
        display_name: req.display_name,
        external_codes: BTreeMap::new(),
        epistemic_status: req.epistemic_status.unwrap_or(EpistemicStatus::UserAssumption),
        provenance_id: prov_id,
        attributes: req.attributes,
    };

    let version_id = upsert_entity_delta(
        &state.pool,
        ctx,
        world_id,
        &record,
        DataClassification::Synthetic,
        Utc::now(),
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "entity_id": entity_id,
            "version_id": version_id,
            "world_id": world_id,
        })),
    ))
}

pub async fn diff_two_worlds(
    user: AuthUser,
    State(state): State<AppState>,
    Path((world_a, world_b)): Path<(Uuid, Uuid)>,
) -> Result<Json<WorldDiff>, ApiError> {
    let diff = diff_worlds(&state.pool, user.tenant_ctx(), world_a, world_b).await?;
    Ok(Json(diff))
}
