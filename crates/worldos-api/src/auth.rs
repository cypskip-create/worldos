use crate::error::ApiError;
use crate::state::AppState;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;
use worldos_db::TenantContext;

type HmacSha256 = Hmac<Sha256>;

pub const JWT_ISSUER: &str = "worldos-api";

#[derive(Debug, Serialize, Deserialize)]
struct JwtHeader {
    alg: String,
    typ: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: Uuid,
    pub tid: Uuid,
    pub email: String,
    pub role: String,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub role: String,
}

impl AuthUser {
    pub fn tenant_ctx(&self) -> TenantContext {
        TenantContext {
            tenant_id: self.tenant_id,
            actor_id: self.user_id,
        }
    }

    /// Enforces RBAC write privileges (OWNER, ADMIN, MODELER).
    pub fn require_modeler_or_above(&self) -> Result<(), ApiError> {
        match self.role.as_str() {
            "OWNER" | "ADMIN" | "MODELER" => Ok(()),
            _ => Err(ApiError::Forbidden(
                "insufficient workspace role for mutating operation".into(),
            )),
        }
    }
}

pub fn hash_password(plain: &str) -> Result<String, ApiError> {
    if plain.len() < 10 {
        return Err(ApiError::BadRequest(
            "password must be at least 10 characters (OWASP ASVS baseline)".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map_err(|e| ApiError::Internal(format!("argon2 hash failed: {e}")))?
        .to_string();
    Ok(hash)
}

pub fn verify_password(plain: &str, encoded_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

/// Pure-Rust RFC 7519 HS256 JWT issuer (constant-time HMAC-SHA256, zero C dependencies).
pub fn issue_jwt(
    secret: &str,
    user_id: Uuid,
    tenant_id: Uuid,
    email: &str,
    role: &str,
) -> Result<String, ApiError> {
    let header = JwtHeader {
        alg: "HS256".to_string(),
        typ: "JWT".to_string(),
    };
    let now = Utc::now();
    let claims = JwtClaims {
        sub: user_id,
        tid: tenant_id,
        email: email.to_string(),
        role: role.to_string(),
        iss: JWT_ISSUER.to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::hours(12)).timestamp(),
    };

    let header_b64 = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&header).map_err(|e| ApiError::Internal(e.to_string()))?,
    );
    let claims_b64 = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&claims).map_err(|e| ApiError::Internal(e.to_string()))?,
    );
    let signing_input = format!("{header_b64}.{claims_b64}");

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| ApiError::Internal(format!("hmac init error: {e}")))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{signing_input}.{sig_b64}"))
}

/// Pure-Rust HS256 JWT verifier enforcing strict algorithm pinning, constant-time HMAC
/// verification, issuer validation, and expiration checking.
pub fn verify_jwt(secret: &str, token: &str) -> Result<AuthUser, ApiError> {
    let mut parts = token.split('.');
    let (Some(header_b64), Some(claims_b64), Some(sig_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ApiError::Unauthorized(
            "invalid or expired authentication token".into(),
        ));
    };

    let header_bytes = URL_SAFE_NO_PAD
        .decode(header_b64)
        .map_err(|_| ApiError::Unauthorized("invalid authentication token".into()))?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| ApiError::Unauthorized("invalid authentication token".into()))?;
    if header.alg != "HS256" || header.typ != "JWT" {
        return Err(ApiError::Unauthorized(
            "unsupported authentication token algorithm".into(),
        ));
    }

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| ApiError::Unauthorized("invalid authentication token".into()))?;
    let signing_input = format!("{header_b64}.{claims_b64}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| ApiError::Internal(format!("hmac init error: {e}")))?;
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&sig_bytes)
        .map_err(|_| ApiError::Unauthorized("invalid or expired authentication token".into()))?;

    let claims_bytes = URL_SAFE_NO_PAD
        .decode(claims_b64)
        .map_err(|_| ApiError::Unauthorized("invalid authentication token".into()))?;
    let claims: JwtClaims = serde_json::from_slice(&claims_bytes)
        .map_err(|_| ApiError::Unauthorized("invalid authentication token".into()))?;

    if claims.iss != JWT_ISSUER || claims.exp <= Utc::now().timestamp() {
        return Err(ApiError::Unauthorized(
            "invalid or expired authentication token".into(),
        ));
    }

    Ok(AuthUser {
        user_id: claims.sub,
        tenant_id: claims.tid,
        email: claims.email,
        role: claims.role,
    })
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ApiError::Unauthorized("missing Authorization Bearer header".into()))?;

        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| ApiError::Unauthorized("invalid Authorization header scheme".into()))?;

        verify_jwt(&state.jwt_secret, token)
    }
}
