use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub database_path: PathBuf,
    pub static_dir: PathBuf,
    pub session_secret: Vec<u8>,
}

impl Config {
    pub fn from_env() -> Self {
        let port = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3000);
        let database_path =
            std::env::var("DATABASE_PATH").map(PathBuf::from).unwrap_or_else(|_| {
                std::fs::create_dir_all("data").ok();
                PathBuf::from("data/credit_remind.db")
            });
        let static_dir =
            std::env::var("STATIC_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("static"));
        let session_secret = std::env::var("SESSION_SECRET")
            .map(|s| s.into_bytes())
            .unwrap_or_else(|_| {
                // 开发环境固定密钥；生产环境务必设置 SESSION_SECRET
                b"dev-secret-change-me".to_vec()
            });
        Self {
            port,
            database_path,
            static_dir,
            session_secret,
        }
    }
}
