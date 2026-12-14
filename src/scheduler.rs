use chrono::{Datelike, NaiveDate, NaiveDateTime, Utc};
use sqlx::SqlitePool;
use std::collections::HashSet;
use tokio::time::{interval, Duration};
use tracing::{info, warn};

use crate::api::cards::compute_due_date;
use crate::auth::parse_remind;
use crate::error::AppResult;
use crate::models::Card;
use crate::pusher;

/// 一条到期提醒记录
struct Reminder {
    card_id: i64,
    remind_type: &'static str, // "due" | "fee"
    when: NaiveDateTime,
    channel_id: Option<i64>,
    bank: String,
}

pub fn spawn(pool: SqlitePool) {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(60));
        let mut pushed: HashSet<String> = HashSet::new();
        loop {
            ticker.tick().await;
            if let Err(e) = run_tick(&pool, &mut pushed).await {
                warn!("调度 tick 失败: {e}");
            }
        }
    });
}

async fn run_tick(pool: &SqlitePool, pushed: &mut HashSet<String>) -> AppResult<()> {
    let now = Utc::now().naive_utc();
    let cards = sqlx::query_as::<_, Card>(
        "SELECT id, bank, \"limit\", billing_day, due_day_type, due_day_value, annual_fee,
                annual_fee_month, annual_fee_day, due_remind, fee_remind, created_at, updated_at
         FROM cards",
    )
    .fetch_all(pool)
    .await?;

    let mut reminders = Vec::new();
    for card in cards {
        // 还款提醒
        if let Some(cfg) = parse_remind(&card.due_remind)? {
            let due = compute_due_date_for(&card, now.year(), now.month());
            let hh: u32 = cfg.hh_mm.split(':').next().unwrap_or("0").parse().unwrap_or(0);
            let mm: u32 = cfg.hh_mm.split(':').nth(1).unwrap_or("0").parse().unwrap_or(0);
            let when = due
                .and_hms_opt(hh, mm, 0)
                .unwrap_or_else(|| due.and_hms_opt(0, 0, 0).unwrap());
            // 提前 N 天：提醒时刻 = 还款日时刻 - N 天
            let when = when - chrono::Duration::days(cfg.advance_days as i64);
            if when == now {
                reminders.push(Reminder {
                    card_id: card.id.unwrap_or(0),
                    remind_type: "due",
                    when,
                    channel_id: cfg.channel_id,
                    bank: card.bank.clone(),
                });
            }
        }
        // 年费提醒
        if let Some(cfg) = parse_remind(&card.fee_remind)? {
            let fee_date = NaiveDate::from_ymd_opt(
                now.year(),
                card.annual_fee_month as u32,
                card.annual_fee_day as u32,
            )
            .unwrap_or_else(|| now.date());
            let hh: u32 = cfg.hh_mm.split(':').next().unwrap_or("0").parse().unwrap_or(0);
            let mm: u32 = cfg.hh_mm.split(':').nth(1).unwrap_or("0").parse().unwrap_or(0);
            let when = fee_date
                .and_hms_opt(hh, mm, 0)
                .unwrap_or_else(|| fee_date.and_hms_opt(0, 0, 0).unwrap());
            // 提前 N 天：提醒日 = 年费日 - N 天，若刚好等于当前时刻则触发
            let when = when - chrono::Duration::days(cfg.advance_days as i64);
            if when == now {
                reminders.push(Reminder {
                    card_id: card.id.unwrap_or(0),
                    remind_type: "fee",
                    when,
                    channel_id: cfg.channel_id,
                    bank: card.bank.clone(),
                });
            }
        }
    }

    for r in reminders {
        let key = format!("{}@{:?}", r.remind_type, r.when);
        if !pushed.insert(key.clone()) {
            continue; // 同一天只推一次
        }
        info!("触发提醒: card={} type={}", r.card_id, r.remind_type);
        if let Some(channel_id) = r.channel_id {
            if let Ok(ch) = fetch_channel(pool, channel_id).await {
                if let Err(e) = pusher::send(&ch, &r.bank).await {
                    warn!("推送失败 card={} channel={:?}: {e}", r.card_id, r.channel_id);
                }
            }
        }
    }
    Ok(())
}

async fn fetch_channel(
    pool: &SqlitePool,
    id: i64,
) -> Result<crate::models::Channel, crate::error::AppError> {
    let ch = sqlx::query_as::<_, crate::models::Channel>(
        "SELECT id, name, url, content_type, post_data, created_at, updated_at FROM channels WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(crate::error::AppError::NotFound)?;
    Ok(ch)
}

/// 计算卡片在指定年月 的还款日
pub fn compute_due_date_for(card: &Card, year: i32, month: u32) -> NaiveDate {
    compute_due_date(card.billing_day, &card.due_day_type, card.due_day_value, year, month)
}
