use crate::auth::{hash_password, issue_jwt, verify_password, AuthUser};
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use worldos_db::auth_repo::{find_user_by_email, register_user_with_tenant};

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub workspace_name: String,
    pub universe_kind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub user_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub tenant_id: Uuid,
    pub workspace_name: String,
    pub universe_kind: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub role: String,
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), ApiError> {
    state
        .auth_rate_limiter
        .check(&format!("register:{}", req.email.trim().to_lowercase()))?;

    let email = req.email.trim();
    if email.is_empty() || !email.contains('@') {
        return Err(ApiError::BadRequest("valid email address is required".into()));
    }
    if req.display_name.trim().is_empty() || req.workspace_name.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "display_name and workspace_name are required".into(),
        ));
    }

    let universe_kind = req
        .universe_kind
        .as_deref()
        .unwrap_or("RESEARCH")
        .to_uppercase();
    if !matches!(
        universe_kind.as_str(),
        "PERSONAL" | "ENTERPRISE" | "GOVERNMENT" | "RESEARCH"
    ) {
        return Err(ApiError::BadRequest(
            "universe_kind must be PERSONAL, ENTERPRISE, GOVERNMENT, or RESEARCH".into(),
        ));
    }

    let pw_hash = hash_password(&req.password)?;
    let (user, membership) = register_user_with_tenant(
        &state.pool,
        email,
        req.display_name.trim(),
        &pw_hash,
        req.workspace_name.trim(),
        &universe_kind,
    )
    .await?;

    let token = issue_jwt(
        &state.jwt_secret,
        user.user_id,
        membership.tenant_id,
        &user.email,
        &membership.role,
    )?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            access_token: token,
            token_type: "Bearer",
            user_id: user.user_id,
            email: user.email,
            display_name: user.display_name,
            tenant_id: membership.tenant_id,
            workspace_name: membership.tenant_name,
            universe_kind: membership.universe_kind,
            role: membership.role,
        }),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    state
        .auth_rate_limiter
        .check(&format!("login:{}", req.email.trim().to_lowercase()))?;

    let Some((user, memberships)) = find_user_by_email(&state.pool, &req.email).await? else {
        return Err(ApiError::Unauthorized("invalid email or password".into()));
    };

    if !verify_password(&req.password, &user.password_hash) {
        return Err(ApiError::Unauthorized("invalid email or password".into()));
    }

    let primary = memberships
        .first()
        .ok_or_else(|| ApiError::Forbidden("user has no active workspace membership".into()))?;

    let token = issue_jwt(
        &state.jwt_secret,
        user.user_id,
        primary.tenant_id,
        &user.email,
        &primary.role,
    )?;

    Ok(Json(AuthResponse {
        access_token: token,
        token_type: "Bearer",
        user_id: user.user_id,
        email: user.email,
        display_name: user.display_name,
        tenant_id: primary.tenant_id,
        workspace_name: primary.tenant_name.clone(),
        universe_kind: primary.universe_kind.clone(),
        role: primary.role.clone(),
    }))
}

pub async fn me(user: AuthUser) -> Json<MeResponse> {
    Json(MeResponse {
        user_id: user.user_id,
        tenant_id: user.tenant_id,
        email: user.email,
        role: user.role,
    })
}
