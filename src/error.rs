use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("unauthorized")]
    Unauthorized,
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("not found")]
    NotFound,
    #[error("server error: {0}")]
    Server(#[from] sqlx::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("pusher error: {0}")]
    Pusher(String),
}

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, msg) = match &self {
            AppError::Unauthorized => (axum::http::StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::BadRequest(m) => (axum::http::StatusCode::BAD_REQUEST, m.as_str()),
            AppError::NotFound => (axum::http::StatusCode::NOT_FOUND, "not found"),
            AppError::Server(_) => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "server error"),
            AppError::Io(_) => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "io error"),
            AppError::Pusher(m) => {
                (axum::http::StatusCode::INTERNAL_SERVER_ERROR, m.as_str())
            }
        };
        (status, axum::Json(serde_json::json!({ "error": msg }))).into_response()
    }
}

impl From<String> for AppError {
    fn from(s: String) -> Self {
        AppError::BadRequest(s)
    }
}

pub type AppResult<T> = Result<T, AppError>;
