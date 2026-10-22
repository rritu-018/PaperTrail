use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use papertrail_core::error::DomainError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug)]
pub enum ApiError {
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    BadRequest(String),
    UnsupportedMedia(String),
    PayloadTooLarge(String),
    RateLimited { retry_after: u64, message: String },
    Validation(Vec<FieldError>),
    Internal(anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn internal(err: impl Into<anyhow::Error>) -> Self {
        Self::Internal(err.into())
    }
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorPayload<'a>,
}

#[derive(Serialize)]
struct ErrorPayload<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<&'a [FieldError]>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message, details) = match &self {
            Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, "unauthorized", m.as_str(), None),
            Self::Forbidden(m) => (StatusCode::FORBIDDEN, "forbidden", m.as_str(), None),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, "not_found", m.as_str(), None),
            Self::Conflict(m) => (StatusCode::CONFLICT, "conflict", m.as_str(), None),
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, "bad_request", m.as_str(), None),
            Self::UnsupportedMedia(m) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                m.as_str(),
                None,
            ),
            Self::PayloadTooLarge(m) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                m.as_str(),
                None,
            ),
            Self::RateLimited { message, .. } => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                message.as_str(),
                None,
            ),
            Self::Validation(fields) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_failed",
                "One or more fields are invalid.",
                Some(fields.as_slice()),
            ),
            Self::Internal(err) => {
                tracing::error!(error = ?err, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "An internal error occurred. The request was not processed.",
                    None,
                )
            }
        };

        let mut response = (
            status,
            Json(ErrorBody {
                error: ErrorPayload {
                    code,
                    message,
                    details,
                },
            }),
        )
            .into_response();
        if let Self::RateLimited { retry_after, .. } = self {
            if let Ok(value) = retry_after.to_string().parse() {
                response
                    .headers_mut()
                    .insert(axum::http::header::RETRY_AFTER, value);
            }
        }
        response.headers_mut().insert(
            axum::http::header::CACHE_CONTROL,
            "no-store".parse().unwrap(),
        );
        response
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::NotFound("Resource not found.".into()),
            sqlx::Error::Database(db) if db.is_unique_violation() => {
                Self::Conflict("That record already exists.".into())
            }
            sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                Self::Conflict("A referenced record does not exist or is still in use.".into())
            }
            _ => Self::Internal(anyhow::Error::new(err)),
        }
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match &err {
            DomainError::InvalidValue(_) => Self::BadRequest(err.to_string()),
            DomainError::InvalidTransition { .. } => Self::Conflict(err.to_string()),
            DomainError::ApprovalBlocked(_) => Self::Conflict(err.to_string()),
            DomainError::InvalidFile(_) | DomainError::UnsupportedFileType(_) => {
                Self::UnsupportedMedia(err.to_string())
            }
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        Self::Internal(err)
    }
}
