use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

/// Application-level error type returned by repository functions and handlers.
///
/// Each variant maps to a distinct HTTP status code via [`IntoResponse`].
#[derive(Debug)]
pub enum AppError {
    /// Wraps a raw [`sqlx::Error`]; results in HTTP 500.
    Database(sqlx::Error),
    /// The requested resource was not found; results in HTTP 404.
    NotFound,
    /// The request payload or parameters are invalid; results in HTTP 400.
    BadRequest(String),
}

/// Converts a [`sqlx::Error`] into [`AppError::Database`] so the `?` operator
/// can be used directly in async repository functions.
impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Database(e)
    }
}

/// Serialises the error as a JSON `{ "error": "…" }` body and sets the
/// appropriate HTTP status code.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::Database(e) => {
                tracing::error!("database error: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "database error".to_string())
            }
            AppError::NotFound => (StatusCode::NOT_FOUND, "not found".to_string()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::IntoResponse;

    /// `sqlx::Error` values are wrapped in `AppError::Database`.
    #[test]
    fn from_sqlx_error() {
        let app_err = AppError::from(sqlx::Error::RowNotFound);
        assert!(matches!(app_err, AppError::Database(_)));
    }

    /// `AppError::NotFound` produces an HTTP 404 response.
    #[test]
    fn not_found_is_404() {
        let resp = AppError::NotFound.into_response();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    /// `AppError::BadRequest` produces an HTTP 400 response.
    #[test]
    fn bad_request_is_400() {
        let resp = AppError::BadRequest("oops".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    /// `AppError::Database` produces an HTTP 500 response.
    #[test]
    fn database_error_is_500() {
        let resp = AppError::Database(sqlx::Error::RowNotFound).into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
