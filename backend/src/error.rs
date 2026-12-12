use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::webm::WebmError;

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    PayloadTooLarge(String),
    UnsupportedMediaType(String),
    RangeNotSatisfiable { total_len: u64 },
    Status(StatusCode, String),
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::RangeNotSatisfiable { total_len } => {
                let mut res = (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    Json(json!({ "error": "range not satisfiable" })),
                )
                    .into_response();
                if let Ok(val) = HeaderValue::from_str(&format!("bytes */{total_len}")) {
                    res.headers_mut().insert(header::CONTENT_RANGE, val);
                }
                res
            }
            other => {
                let (status, msg) = match other {
                    Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
                    Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m),
                    Self::Forbidden(m) => (StatusCode::FORBIDDEN, m),
                    Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
                    Self::Conflict(m) => (StatusCode::CONFLICT, m),
                    Self::PayloadTooLarge(m) => (StatusCode::PAYLOAD_TOO_LARGE, m),
                    Self::UnsupportedMediaType(m) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, m),
                    Self::Status(code, m) => (code, m),
                    Self::Internal(m) => {
                        tracing::error!(error = %m, "internal server error");
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "internal server error".to_string(),
                        )
                    }
                    Self::RangeNotSatisfiable { .. } => unreachable!(),
                };
                (status, Json(json!({ "error": msg }))).into_response()
            }
        }
    }
}

impl From<WebmError> for AppError {
    fn from(err: WebmError) -> Self {
        match err {
            WebmError::TooLarge => Self::PayloadTooLarge(err.to_string()),
            WebmError::InvalidContentType => Self::UnsupportedMediaType(err.to_string()),
            _ => Self::BadRequest(err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn internal_error_does_not_leak_details() {
        let resp = AppError::Internal("sqlite path /secret/app.db failed".into()).into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let val: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(val["error"], "internal server error");
        assert!(!String::from_utf8_lossy(&body).contains("/secret/app.db"));
    }
}
