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
                    Self::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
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
