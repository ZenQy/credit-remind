use credit_remind::{app, auth, config, db, scheduler};
use credit_remind::app::AppState;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::services::ServeDir;
use axum::response::IntoResponse;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = config::Config::from_env();
    let pool = db::connect(&config.database_path).await?;
    auth::ensure_initial_password(&pool).await?;

    let state = Arc::new(AppState {
        pool: pool.clone(),
        secret: config.session_secret.clone(),
    });

    // 启动提醒调度器
    scheduler::spawn(pool.clone());

    let app = app::build_app(state);
    // API 之外的所有路径：先按静态资源查找，
    // 未命中（如 SPA 路由 /cards）时回退返回 index.html
    let static_dir = config.static_dir.clone();
    let app = app.fallback_service(
        ServeDir::new(&config.static_dir).fallback(tower::service_fn(
            move |_req: axum::extract::Request| {
                let dir = static_dir.clone();
                async move {
                    let bytes = tokio::fs::read(dir.join("index.html")).await.unwrap_or_default();
                    if bytes.is_empty() {
                        return Ok::<_, std::convert::Infallible>(
                            (axum::http::StatusCode::NOT_FOUND, "index.html not found").into_response(),
                        );
                    }
                    Ok::<_, std::convert::Infallible>(
                        (
                            axum::http::StatusCode::OK,
                            [(axum::http::header::CONTENT_TYPE, "text/html")],
                            bytes,
                        )
                            .into_response(),
                    )
                }
            },
        )),
    );

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!("服务启动: http://{addr}");
    axum::serve(
        tokio::net::TcpListener::bind(addr).await?,
        app.into_make_service(),
    )
    .await?;
    Ok(())
}
