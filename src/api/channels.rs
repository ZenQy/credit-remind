use axum::extract::{Path};
use axum::http::StatusCode;
use axum::{Extension, Json, response::IntoResponse, response::Response};
use std::sync::Arc;
use chrono::Utc;

use crate::app::AppState;
use crate::error::{AppError, AppResult};
use crate::models::Channel;
use crate::pusher;

pub async fn list(Extension(auth): Extension<Arc<AppState>>) -> AppResult<Json<Vec<Channel>>> {
    let channels = sqlx::query_as::<_, Channel>(
        "SELECT id, name, url, content_type, post_data, created_at, updated_at FROM channels ORDER BY id",
    )
    .fetch_all(&auth.pool)
    .await?;
    Ok(Json(channels))
}

async fn get_one(auth: Arc<AppState>, id: i64) -> AppResult<Channel> {
    let ch = sqlx::query_as::<_, Channel>(
        "SELECT id, name, url, content_type, post_data, created_at, updated_at FROM channels WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&auth.pool)
    .await?
    .ok_or(AppError::NotFound)?;
    Ok(ch)
}

pub async fn get(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<Channel>> {
    Ok(Json(get_one(auth, id).await?))
}

pub async fn create(
    Extension(auth): Extension<Arc<AppState>>,
    Json(ch): Json<Channel>,
) -> AppResult<Response> {
    ch.validate()?;
    let now = Utc::now().to_rfc3339();
    let result = sqlx::query(
        "INSERT INTO channels (name, url, content_type, post_data, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&ch.name)
    .bind(&ch.url)
    .bind(&ch.content_type)
    .bind(&ch.post_data)
    .bind(&now)
    .bind(&now)
    .execute(&auth.pool)
    .await?;
    let ch = get_one(auth, result.last_insert_rowid()).await?;
    let mut resp = Json(ch).into_response();
    *resp.status_mut() = StatusCode::CREATED;
    Ok(resp)
}

pub async fn update(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(mut ch): Json<Channel>,
) -> AppResult<Response> {
    ch.id = Some(id);
    ch.validate()?;
    let now = Utc::now().to_rfc3339();
    let result = sqlx::query(
        "UPDATE channels SET name = ?, url = ?, content_type = ?, post_data = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&ch.name)
    .bind(&ch.url)
    .bind(&ch.content_type)
    .bind(&ch.post_data)
    .bind(&now)
    .bind(id)
    .execute(&auth.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    let ch = get_one(auth, id).await?;
    Ok(Json(ch).into_response())
}

pub async fn delete(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<StatusCode> {
    let result = sqlx::query("DELETE FROM channels WHERE id = ?")
        .bind(id)
        .execute(&auth.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 测试推送：向渠道发送一条含占位符的测试消息
pub async fn test(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    let ch = get_one(auth, id).await?;
    pusher::send(&ch, "测试银行").await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
