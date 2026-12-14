use argon2::{
    password_hash::{rand_core::OsRng, rand_core::RngCore, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use argon2::password_hash::PasswordHash;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tracing::info;

use crate::error::{AppError, AppResult};
use crate::models::RemindConfig;
use sqlx::SqlitePool;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct AuthState {
    pub pool: SqlitePool,
    pub secret: Vec<u8>,
}

/// 首次启动：随机生成 16 位密码并打印日志，argon2 哈希后写入 DB
pub async fn ensure_initial_password(pool: &SqlitePool) -> AppResult<()> {
    let exists: Option<String> =
        sqlx::query_scalar("SELECT value FROM meta WHERE key = 'password_hash'")
            .fetch_optional(pool)
            .await?;
    if exists.is_some() {
        return Ok(());
    }
    let password = gen_password(16);
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::BadRequest(format!("密码哈希失败: {e}")))?
        .to_string();
    sqlx::query("INSERT INTO meta (key, value) VALUES ('password_hash', ?)")
        .bind(&hash)
        .execute(pool)
        .await?;
    info!("首次运行，已生成随机密码（仅展示一次）：{password}");
    Ok(())
}

fn gen_password(len: usize) -> String {
    // 易读字符集，避免易混淆字符
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";
    let mut buf = [0u8; 32];
    OsRng.fill_bytes(&mut buf);
    let mut out = String::with_capacity(len);
    for _ in 0..len {
        out.push(CHARSET[buf[buf.len() - 1] as usize % CHARSET.len()] as char);
        buf.rotate_left(1);
    }
    out
}

/// 校验密码
pub async fn verify_password(pool: &SqlitePool, password: &str) -> AppResult<bool> {
    let hash: Option<String> =
        sqlx::query_scalar("SELECT value FROM meta WHERE key = 'password_hash'")
            .fetch_optional(pool)
            .await?;
    let Some(hash) = hash else {
        return Err(AppError::BadRequest("密码尚未初始化".into()));
    };
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &PasswordHash::new(&hash).map_err(|e| {
            AppError::BadRequest(format!("密码哈希解析失败: {e}"))
        })?)
        .is_ok())
}

/// 修改密码：校验旧密码后写入新哈希
pub async fn change_password(pool: &SqlitePool, old: &str, new: &str) -> AppResult<()> {
    if !verify_password(pool, old).await? {
        return Err(AppError::BadRequest("旧密码不正确".into()));
    }
    if new.len() < 4 {
        return Err(AppError::BadRequest("新密码至少 4 位".into()));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(new.as_bytes(), &salt)
        .map_err(|e| AppError::BadRequest(format!("密码哈希失败: {e}")))?
        .to_string();
    sqlx::query("UPDATE meta SET value = ? WHERE key = 'password_hash'")
        .bind(&hash)
        .execute(pool)
        .await?;
    info!("密码已修改");
    Ok(())
}

// ---- Session cookie（HMAC 签名，内含过期时间戳）----

pub fn sign_session(secret: &[u8], expire_ts: i64) -> String {
    let payload = expire_ts.to_string();
    let mut mac = HmacSha256::new_from_slice(secret).expect("hmac key");
    mac.update(payload.as_bytes());
    let tag = mac.finalize().into_bytes();
    format!("{payload}.{}", B64.encode(tag))
}

pub fn verify_session(secret: &[u8], cookie_value: &str) -> Option<i64> {
    let (payload, tag_b64) = cookie_value.split_once('.')?;
    let tag = B64.decode(tag_b64).ok()?;
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(payload.as_bytes());
    mac.verify_slice(&tag).ok()?;
    let expire: i64 = payload.parse().ok()?;
    if expire < chrono::Utc::now().timestamp() {
        return None;
    }
    Some(expire)
}

pub const SESSION_COOKIE: &str = "cr_session";
pub const SESSION_TTL_SECS: i64 = 7 * 24 * 3600;

/// 从请求头提取并校验 session cookie
pub fn is_authenticated(secret: &[u8], req: &axum::extract::Request) -> bool {
    let Some(header) = req.headers().get("cookie") else {
        return false;
    };
    let Ok(value) = header.to_str() else {
        return false;
    };
    // 手动按 ';' 分割 header，解析全部 cookie（而非仅第一个）
    for pair in value.split(';') {
        let trimmed = pair.trim();
        let Some((name, val)) = trimmed.split_once('=') else {
            continue;
        };
        if name == SESSION_COOKIE {
            return verify_session(secret, val).is_some();
        }
    }
    false
}

/// 校验提醒配置中引用的渠道是否存在
pub async fn channel_exists(pool: &SqlitePool, id: Option<i64>) -> AppResult<()> {
    if let Some(id) = id {
        let found: Option<i64> = sqlx::query_scalar("SELECT id FROM channels WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        if found.is_none() {
            return Err(AppError::BadRequest("引用的推送渠道不存在".into()));
        }
    }
    Ok(())
}

/// 解析提醒配置 JSON 并校验
pub fn parse_remind(raw: &Option<String>) -> AppResult<Option<RemindConfig>> {
    match raw {
        Some(s) => {
            let cfg: RemindConfig =
                serde_json::from_str(s).map_err(|e| AppError::BadRequest(e.to_string()))?;
            cfg.validate()?;
            Ok(Some(cfg))
        }
        None => Ok(None),
    }
}
