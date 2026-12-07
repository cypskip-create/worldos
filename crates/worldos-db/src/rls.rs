use crate::error::DbError;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Scoped tenant security context passed into every tenant-aware database operation.
#[derive(Debug, Clone, Copy)]
pub struct TenantContext {
    pub tenant_id: Uuid,
    pub actor_id: Uuid,
}

/// Starts a PostgreSQL transaction and sets transaction-local RLS session parameter
/// `app.current_tenant_id` so Row-Level Security policies enforce strict tenant isolation.
pub async fn begin_tenant_tx(
    pool: &PgPool,
    ctx: TenantContext,
) -> Result<Transaction<'_, Postgres>, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.current_tenant_id', $1, true)")
        .bind(ctx.tenant_id.to_string())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// Starts a worker-scoped transaction authorized to claim queued jobs and write run metrics
/// across tenants while still setting explicit tenant context when reading world data.
pub async fn begin_worker_tx(pool: &PgPool) -> Result<Transaction<'_, Postgres>, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.worker_mode', 'true', true)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}
