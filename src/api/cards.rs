use axum::extract::{Path};
use axum::http::StatusCode;
use axum::{Extension, Json, response::IntoResponse, response::Response};
use std::sync::Arc;
use chrono::Utc;
use serde_json::json;

use crate::app::AppState;
use crate::auth::{channel_exists, parse_remind};
use crate::error::{AppError, AppResult};
use crate::models::Card;

pub async fn list(Extension(auth): Extension<Arc<AppState>>) -> AppResult<Json<Vec<Card>>> {
    let cards = sqlx::query_as::<_, Card>(
        "SELECT id, bank, \"limit\", billing_day, due_day_type, due_day_value, annual_fee,
                annual_fee_month, annual_fee_day, due_remind, fee_remind, created_at, updated_at
         FROM cards ORDER BY created_at",
    )
    .fetch_all(&auth.pool)
    .await?;
    Ok(Json(cards))
}

pub async fn create(Extension(auth): Extension<Arc<AppState>>, Json(card): Json<Card>) -> AppResult<Response> {
    card.validate()?;
    parse_remind(&card.due_remind)?;
    parse_remind(&card.fee_remind)?;
    channel_exists(&auth.pool, parse_remind(&card.due_remind)?.and_then(|c| c.channel_id)).await?;
    channel_exists(&auth.pool, parse_remind(&card.fee_remind)?.and_then(|c| c.channel_id)).await?;

    let now = Utc::now().to_rfc3339();
    let result = sqlx::query(
        "INSERT INTO cards (bank, \"limit\", billing_day, due_day_type, due_day_value, annual_fee,
                            annual_fee_month, annual_fee_day, due_remind, fee_remind, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&card.bank)
    .bind(card.limit)
    .bind(card.billing_day)
    .bind(&card.due_day_type)
    .bind(card.due_day_value)
    .bind(card.annual_fee)
    .bind(card.annual_fee_month)
    .bind(card.annual_fee_day)
    .bind(&card.due_remind)
    .bind(&card.fee_remind)
    .bind(&now)
    .bind(&now)
    .execute(&auth.pool)
    .await?;

    let id = result.last_insert_rowid();
    let card = get_one(auth, id).await?;
    let mut resp = Json(card).into_response();
    *resp.status_mut() = StatusCode::CREATED;
    Ok(resp)
}

pub async fn get_one(auth: Arc<AppState>, id: i64) -> AppResult<Card> {
    let card = sqlx::query_as::<_, Card>(
        "SELECT id, bank, \"limit\", billing_day, due_day_type, due_day_value, annual_fee,
                annual_fee_month, annual_fee_day, due_remind, fee_remind, created_at, updated_at
         FROM cards WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&auth.pool)
    .await?
    .ok_or(AppError::NotFound)?;
    Ok(card)
}

pub async fn get(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<Card>> {
    Ok(Json(get_one(auth, id).await?))
}

pub async fn update(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(mut card): Json<Card>,
) -> AppResult<Response> {
    card.id = Some(id);
    card.validate()?;
    parse_remind(&card.due_remind)?;
    parse_remind(&card.fee_remind)?;
    channel_exists(&auth.pool, parse_remind(&card.due_remind)?.and_then(|c| c.channel_id)).await?;
    channel_exists(&auth.pool, parse_remind(&card.fee_remind)?.and_then(|c| c.channel_id)).await?;

    let now = Utc::now().to_rfc3339();
    let result = sqlx::query(
        "UPDATE cards SET bank = ?, \"limit\" = ?, billing_day = ?, due_day_type = ?, due_day_value = ?,
                          annual_fee = ?, annual_fee_month = ?, annual_fee_day = ?,
                          due_remind = ?, fee_remind = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&card.bank)
    .bind(card.limit)
    .bind(card.billing_day)
    .bind(&card.due_day_type)
    .bind(card.due_day_value)
    .bind(card.annual_fee)
    .bind(card.annual_fee_month)
    .bind(card.annual_fee_day)
    .bind(&card.due_remind)
    .bind(&card.fee_remind)
    .bind(&now)
    .bind(id)
    .execute(&auth.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    let card = get_one(auth, id).await?;
    Ok(Json(card).into_response())
}

pub async fn delete(
    Extension(auth): Extension<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<StatusCode> {
    let result = sqlx::query("DELETE FROM cards WHERE id = ?")
        .bind(id)
        .execute(&auth.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 计算指定年月的还款日（供前端预览与调度器使用）
pub fn compute_due_date(
    billing_day: i32,
    due_day_type: &str,
    due_day_value: i32,
    year: i32,
    month: u32,
) -> chrono::NaiveDate {
    use chrono::NaiveDate;
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let days_in_month = {
        let next = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
        };
        (next - first).num_days() as i32
    };
    match due_day_type {
        "fixed" => {
            let day = due_day_value.min(days_in_month) as u32;
            NaiveDate::from_ymd_opt(year, month, day).unwrap()
        }
        "after_billing" => {
            let billing = first + chrono::Duration::days((billing_day as i64) - 1);
            billing + chrono::Duration::days(due_day_value as i64)
        }
        _ => first,
    }
}

#[allow(dead_code)]
pub fn preview_due(card: &Card, year: i32, month: u32) -> String {
    compute_due_date(card.billing_day, &card.due_day_type, card.due_day_value, year, month)
        .format("%Y-%m-%d")
        .to_string()
}

#[allow(dead_code)]
pub fn _unused() {
    let _ = json!({});
}
