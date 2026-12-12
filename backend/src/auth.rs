use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher as _, PasswordVerifier, SaltString},
};
use axum::{
    Json,
    body::Bytes,
    extract::{FromRequest, FromRequestParts, Path, Query, Request},
    http::{HeaderMap, HeaderValue, header, request::Parts},
};
use blake2::{Blake2s256, Digest};
use rand::RngCore;
use serde::de::DeserializeOwned;
use std::sync::{Arc, OnceLock};

use crate::AppState;
use crate::error::AppError;
use crate::models::{Role, UserRecord};

pub const SESSION_COOKIE_NAME: &str = "session";
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60;

#[derive(Clone)]
pub struct PasswordConfig {
    params: Params,
    dummy_hash: Arc<OnceLock<String>>,
}

impl PasswordConfig {
    pub fn production() -> Self {
        Self {
            params: Params::default(),
            dummy_hash: Arc::new(OnceLock::new()),
        }
    }

    pub fn fast_for_tests() -> Self {
        Self {
            params: Params::new(1024, 1, 1, None).expect("valid test argon2 params"),
            dummy_hash: Arc::new(OnceLock::new()),
        }
    }

    pub fn hash_password(&self, password: &str) -> Result<String, AppError> {
        let mut salt_bytes = [0u8; 16];
        rand::rng().fill_bytes(&mut salt_bytes);
        let salt = SaltString::encode_b64(&salt_bytes)
            .map_err(|e| AppError::Internal(format!("salt error: {e}")))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, self.params.clone());
        argon2
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| AppError::Internal(format!("hash error: {e}")))
    }

    pub fn verify_password(password: &str, hash: &str) -> bool {
        let Ok(parsed) = PasswordHash::new(hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    }

    pub fn dummy_verify(&self, password: &str) {
        let hash = self.dummy_hash.get_or_init(|| {
            self.hash_password("dummy-timing-mitigation-secret")
                .expect("dummy password hash")
        });
        let _ = Self::verify_password(password, hash);
    }
}

pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_session_token(token: &str) -> String {
    let digest = Blake2s256::digest(token.as_bytes());
    hex::encode(digest)
}

pub fn session_cookie_header(token: &str, secure: bool) -> HeaderValue {
    let suffix = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={SESSION_TTL_SECS}{suffix}"
    ))
    .expect("valid session cookie header")
}

pub fn clear_session_cookie_header(secure: bool) -> HeaderValue {
    let suffix = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE_NAME}=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0{suffix}"
    ))
    .expect("valid clear cookie header")
}

pub fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    for val in headers.get_all(header::COOKIE) {
        let Ok(raw) = val.to_str() else { continue };
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some((k, v)) = trimmed.split_once('=')
                && k.trim() == SESSION_COOKIE_NAME
            {
                let token = v.trim();
                if !token.is_empty() {
                    return Some(token.to_string());
                }
            }
        }
    }
    None
}

pub struct OptionalAuthUser(pub Option<UserRecord>);

impl FromRequestParts<AppState> for OptionalAuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(token) = extract_session_cookie(&parts.headers) else {
            return Ok(Self(None));
        };
        let db = state.db.clone();
        let user = tokio::task::spawn_blocking(move || db.find_user_by_session(&token))
            .await
            .map_err(|e| AppError::Internal(format!("session task join: {e}")))??;
        Ok(Self(user))
    }
}

pub struct AuthUser(pub UserRecord);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let OptionalAuthUser(user) = OptionalAuthUser::from_request_parts(parts, state).await?;
        user.map(Self)
            .ok_or_else(|| AppError::Unauthorized("authentication required".into()))
    }
}

pub struct AdminUser(pub UserRecord);

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        if user.role != Role::Admin {
            return Err(AppError::Forbidden("admin role required".into()));
        }
        Ok(Self(user))
    }
}

pub struct AppJson<T>(pub T);

impl<S, T> FromRequest<S> for AppJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(v)| Self(v))
            .map_err(|e| AppError::Status(e.status(), e.body_text()))
    }
}

pub struct AppQuery<T>(pub T);

impl<S, T> FromRequestParts<S> for AppQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Query::<T>::from_request_parts(parts, state)
            .await
            .map(|Query(v)| Self(v))
            .map_err(|e| AppError::Status(e.status(), e.body_text()))
    }
}

pub struct AppPath<T>(pub T);

impl<S, T> FromRequestParts<S> for AppPath<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Path::<T>::from_request_parts(parts, state)
            .await
            .map(|Path(v)| Self(v))
            .map_err(|e| AppError::Status(e.status(), e.body_text()))
    }
}

pub struct OptionalJson<T>(pub Option<T>);

impl<S, T> FromRequest<S> for OptionalJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|e| AppError::Status(e.status(), e.body_text()))?;
        if bytes.iter().all(|b| b.is_ascii_whitespace()) {
            return Ok(Self(None));
        }
        let parsed = serde_json::from_slice::<T>(&bytes)
            .map_err(|e| AppError::BadRequest(format!("invalid json body: {e}")))?;
        Ok(Self(Some(parsed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn session_cookie_sets_max_age_and_secure_flag() {
        let insecure = session_cookie_header("abc", false)
            .to_str()
            .unwrap()
            .to_string();
        assert!(insecure.contains("HttpOnly"));
        assert!(insecure.contains(&format!("Max-Age={SESSION_TTL_SECS}")));
        assert!(!insecure.contains("Secure"));

        let secure = session_cookie_header("abc", true)
            .to_str()
            .unwrap()
            .to_string();
        assert!(secure.contains("; Secure"));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]
        #[test]
        fn password_hash_roundtrip_and_unique_salt(
            p1 in ".{1,40}",
            p2 in ".{1,40}"
        ) {
            let cfg = PasswordConfig::fast_for_tests();
            let h1 = cfg.hash_password(&p1).unwrap();
            let h2 = cfg.hash_password(&p1).unwrap();
            prop_assert_ne!(&h1, &h2);
            prop_assert!(PasswordConfig::verify_password(&p1, &h1));
            prop_assert!(PasswordConfig::verify_password(&p1, &h2));
            prop_assert_eq!(PasswordConfig::verify_password(&p2, &h1), p1 == p2);
        }
    }

    proptest! {
        #[test]
        fn cookie_extraction_finds_session_anywhere(
            prefix in proptest::collection::vec(("[a-z]{1,8}", "[a-z0-9]{1,12}"), 0..4),
            suffix in proptest::collection::vec(("[a-z]{1,8}", "[a-z0-9]{1,12}"), 0..4),
            token in "[0-9a-f]{16,64}"
        ) {
            let mut parts: Vec<String> = prefix
                .into_iter()
                .filter(|(k, _)| k != SESSION_COOKIE_NAME)
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            parts.push(format!("{SESSION_COOKIE_NAME}={token}"));
            parts.extend(
                suffix
                    .into_iter()
                    .filter(|(k, _)| k != SESSION_COOKIE_NAME)
                    .map(|(k, v)| format!("{k}={v}")),
            );
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, HeaderValue::from_str(&parts.join("; ")).unwrap());
            prop_assert_eq!(extract_session_cookie(&headers), Some(token));
        }

        #[test]
        fn cookie_extraction_returns_none_when_absent(
            pairs in proptest::collection::vec(("[a-z]{1,8}", "[a-z0-9]{1,12}"), 0..5)
        ) {
            let cookie_str = pairs
                .into_iter()
                .filter(|(k, _)| k != SESSION_COOKIE_NAME)
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            let mut headers = HeaderMap::new();
            if !cookie_str.is_empty() {
                headers.insert(header::COOKIE, HeaderValue::from_str(&cookie_str).unwrap());
            }
            prop_assert_eq!(extract_session_cookie(&headers), None);
        }
    }
}
