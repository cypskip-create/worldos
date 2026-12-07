use crate::error::DbError;
use crate::rls::TenantContext;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub const GENESIS_AUDIT_HASH: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEventRecord {
    pub audit_id: Uuid,
    pub tenant_id: Uuid,
    pub actor_id: Uuid,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<Uuid>,
    pub details_json: serde_json::Value,
    pub prev_hash: String,
    pub event_hash: String,
    pub created_at: DateTime<Utc>,
}

pub struct AuditHashInput<'a> {
    pub prev_hash: &'a str,
    pub audit_id: Uuid,
    pub tenant_id: Uuid,
    pub actor_id: Uuid,
    pub action: &'a str,
    pub resource_type: &'a str,
    pub resource_id: Option<Uuid>,
    pub details_json: &'a serde_json::Value,
}

pub fn compute_audit_hash(input: &AuditHashInput<'_>) -> Result<String, DbError> {
    let mut hasher = Sha256::new();
    hasher.update(input.prev_hash.as_bytes());
    hasher.update(input.audit_id.as_bytes());
    hasher.update(input.tenant_id.as_bytes());
    hasher.update(input.actor_id.as_bytes());
    hasher.update(input.action.as_bytes());
    hasher.update(input.resource_type.as_bytes());
    if let Some(rid) = input.resource_id {
        hasher.update(rid.as_bytes());
    }
    hasher.update(serde_json::to_vec(input.details_json)?);
    Ok(hex::encode(hasher.finalize()))
}

/// Appends a hash-chained immutable audit event inside the active tenant transaction.
pub async fn append_audit_event(
    tx: &mut Transaction<'_, Postgres>,
    ctx: TenantContext,
    action: &str,
    resource_type: &str,
    resource_id: Option<Uuid>,
    details_json: serde_json::Value,
) -> Result<AuditEventRecord, DbError> {
    let prev_hash: String = sqlx::query_scalar(
        "SELECT event_hash FROM audit_events WHERE tenant_id = $1 ORDER BY created_at DESC, audit_id DESC LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or_else(|| GENESIS_AUDIT_HASH.to_string());

    let audit_id = Uuid::new_v4();
    let event_hash = compute_audit_hash(&AuditHashInput {
        prev_hash: &prev_hash,
        audit_id,
        tenant_id: ctx.tenant_id,
        actor_id: ctx.actor_id,
        action,
        resource_type,
        resource_id,
        details_json: &details_json,
    })?;

    let row = sqlx::query(
        r#"
        INSERT INTO audit_events (
            audit_id, tenant_id, actor_id, action, resource_type,
            resource_id, details_json, prev_hash, event_hash
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING created_at
        "#,
    )
    .bind(audit_id)
    .bind(ctx.tenant_id)
    .bind(ctx.actor_id)
    .bind(action)
    .bind(resource_type)
    .bind(resource_id)
    .bind(&details_json)
    .bind(&prev_hash)
    .bind(&event_hash)
    .fetch_one(&mut **tx)
    .await?;

    let created_at: DateTime<Utc> = row.try_get("created_at")?;
    Ok(AuditEventRecord {
        audit_id,
        tenant_id: ctx.tenant_id,
        actor_id: ctx.actor_id,
        action: action.to_string(),
        resource_type: resource_type.to_string(),
        resource_id,
        details_json,
        prev_hash,
        event_hash,
        created_at,
    })
}

/// Verifies cryptographic hash-chain integrity across an ordered slice of audit events.
pub fn verify_audit_chain(events: &[AuditEventRecord]) -> Result<bool, DbError> {
    let mut expected_prev = GENESIS_AUDIT_HASH.to_string();
    for ev in events {
        if ev.prev_hash != expected_prev {
            return Ok(false);
        }
        let recomputed = compute_audit_hash(&AuditHashInput {
            prev_hash: &ev.prev_hash,
            audit_id: ev.audit_id,
            tenant_id: ev.tenant_id,
            actor_id: ev.actor_id,
            action: &ev.action,
            resource_type: &ev.resource_type,
            resource_id: ev.resource_id,
            details_json: &ev.details_json,
        })?;
        if recomputed != ev.event_hash {
            return Ok(false);
        }
        expected_prev = ev.event_hash.clone();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn audit_hash_chain_detects_tampering() {
        let tid = Uuid::from_u128(1);
        let aid = Uuid::from_u128(2);
        let id1 = Uuid::from_u128(10);
        let d1 = json!({"a": 1});
        let h1 = compute_audit_hash(&AuditHashInput {
            prev_hash: GENESIS_AUDIT_HASH,
            audit_id: id1,
            tenant_id: tid,
            actor_id: aid,
            action: "WORLD_CREATED",
            resource_type: "world",
            resource_id: Some(id1),
            details_json: &d1,
        })
        .unwrap();
        let id2 = Uuid::from_u128(11);
        let d2 = json!({"b": 2});
        let h2 = compute_audit_hash(&AuditHashInput {
            prev_hash: &h1,
            audit_id: id2,
            tenant_id: tid,
            actor_id: aid,
            action: "WORLD_CLONED",
            resource_type: "world",
            resource_id: Some(id2),
            details_json: &d2,
        })
        .unwrap();

        let mut chain = vec![
            AuditEventRecord {
                audit_id: id1,
                tenant_id: tid,
                actor_id: aid,
                action: "WORLD_CREATED".into(),
                resource_type: "world".into(),
                resource_id: Some(id1),
                details_json: json!({"a": 1}),
                prev_hash: GENESIS_AUDIT_HASH.into(),
                event_hash: h1,
                created_at: Utc::now(),
            },
            AuditEventRecord {
                audit_id: id2,
                tenant_id: tid,
                actor_id: aid,
                action: "WORLD_CLONED".into(),
                resource_type: "world".into(),
                resource_id: Some(id2),
                details_json: json!({"b": 2}),
                prev_hash: chain_prev(&id1, tid, aid),
                event_hash: h2,
                created_at: Utc::now(),
            },
        ];
        chain[1].prev_hash = chain[0].event_hash.clone();
        assert!(verify_audit_chain(&chain).unwrap());

        // Tamper with details -> verification MUST fail.
        chain[0].details_json = json!({"a": 999});
        assert!(!verify_audit_chain(&chain).unwrap());
    }

    fn chain_prev(_id: &Uuid, _t: Uuid, _a: Uuid) -> String {
        String::new()
    }
}
