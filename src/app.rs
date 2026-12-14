use std::sync::Arc;

use crate::api;
use axum::{Extension, Router};
use tower_http::cors::CorsLayer;

pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub secret: Vec<u8>,
}

pub fn build_app(state: Arc<AppState>) -> Router {
    api::routes()
        .layer(CorsLayer::permissive())
        .layer(Extension(state))
}
