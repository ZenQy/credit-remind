use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;

pub async fn connect(database_path: &std::path::Path) -> Result<SqlitePool, sqlx::Error> {
    if let Some(parent) = database_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let opts = SqliteConnectOptions::from_str(&format!(
        "sqlite://{}?mode=rwc",
        database_path.to_str().unwrap()
    ))?
    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
    .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    // 执行迁移脚本（幂等）
    let sql = include_str!("../migrations/0001_init.sql");
    sqlx::query(sql).execute(&pool).await?;
    Ok(pool)
}
