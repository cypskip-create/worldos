use crate::error::DbError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAccount {
    pub user_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenantMembershipInfo {
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub universe_kind: String,
    pub role: String,
}

/// Registers a new user together with their default workspace/tenant (`OWNER` role) atomically.
pub async fn register_user_with_tenant(
    pool: &PgPool,
    email: &str,
    display_name: &str,
    password_hash: &str,
    tenant_name: &str,
    universe_kind: &str,
) -> Result<(UserAccount, TenantMembershipInfo), DbError> {
    let mut tx = pool.begin().await?;
    let user_id = Uuid::new_v4();
    let tenant_id = Uuid::new_v4();
    let normalized_email = email.trim().to_lowercase();

    let u_row = sqlx::query(
        r#"
        INSERT INTO users (user_id, email, display_name, password_hash)
        VALUES ($1, $2, $3, $4)
        RETURNING created_at
        "#,
    )
    .bind(user_id)
    .bind(&normalized_email)
    .bind(display_name)
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO tenants (tenant_id, name, universe_kind) VALUES ($1, $2, $3)")
        .bind(tenant_id)
        .bind(tenant_name)
        .bind(universe_kind)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "INSERT INTO tenant_memberships (tenant_id, user_id, role) VALUES ($1, $2, 'OWNER')",
    )
    .bind(tenant_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let created_at: DateTime<Utc> = u_row.try_get("created_at")?;
    Ok((
        UserAccount {
            user_id,
            email: normalized_email,
            display_name: display_name.to_string(),
            password_hash: password_hash.to_string(),
            created_at,
        },
        TenantMembershipInfo {
            tenant_id,
            tenant_name: tenant_name.to_string(),
            universe_kind: universe_kind.to_string(),
            role: "OWNER".to_string(),
        },
    ))
}

pub async fn find_user_by_email(
    pool: &PgPool,
    email: &str,
) -> Result<Option<(UserAccount, Vec<TenantMembershipInfo>)>, DbError> {
    let normalized_email = email.trim().to_lowercase();
    let row = sqlx::query(
        "SELECT user_id, email, display_name, password_hash, created_at FROM users WHERE email = $1",
    )
    .bind(&normalized_email)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let user_id: Uuid = r.try_get("user_id")?;
    let account = UserAccount {
        user_id,
        email: r.try_get("email")?,
        display_name: r.try_get("display_name")?,
        password_hash: r.try_get("password_hash")?,
        created_at: r.try_get("created_at")?,
    };

    let m_rows = sqlx::query(
        r#"
        SELECT m.tenant_id, t.name AS tenant_name, t.universe_kind, m.role
        FROM tenant_memberships m
        JOIN tenants t ON t.tenant_id = m.tenant_id
        WHERE m.user_id = $1
        ORDER BY m.created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let mut memberships = Vec::with_capacity(m_rows.len());
    for mr in m_rows {
        memberships.push(TenantMembershipInfo {
            tenant_id: mr.try_get("tenant_id")?,
            tenant_name: mr.try_get("tenant_name")?,
            universe_kind: mr.try_get("universe_kind")?,
            role: mr.try_get("role")?,
        });
    }

    Ok(Some((account, memberships)))
}
