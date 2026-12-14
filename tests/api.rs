//! 端到端集成测试：API 鉴权、卡片 CRUD、渠道 CRUD、校验规则、还款日计算、推送

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::Response;
use argon2::password_hash::PasswordHasher;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tower::ServiceExt;

use credit_remind::api;
use credit_remind::app::AppState;
use credit_remind::auth::{self, AuthState};
use credit_remind::db;
use credit_remind::pusher;

type HmacSha256 = Hmac<Sha256>;

const SECRET: &[u8] = b"test-secret";

/// 启动一个带已知密码的应用实例
async fn setup() -> (axum::Router, Arc<AppState>, argon2::password_hash::SaltString) {
    let temp_dir = std::env::temp_dir().join(format!(
        "credit-remind-test-{}.db",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let pool = db::connect(&temp_dir).await.unwrap();
    // 写入已知密码，避免随机密码导致无法登录
    let salt = argon2::password_hash::SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
    let hash = argon2::Argon2::default()
        .hash_password(b"known-pass", &salt)
        .map_err(|e| panic!("hash failed: {e}"))
        .unwrap()
        .to_string();
    sqlx::query("INSERT INTO meta (key, value) VALUES ('password_hash', ?)")
        .bind(&hash)
        .execute(&pool)
        .await
        .unwrap();

    let state = Arc::new(AppState {
        pool: pool.clone(),
        secret: SECRET.to_vec(),
    });
    let app = api::routes()
        .layer(tower_http::cors::CorsLayer::permissive())
        .layer(axum::Extension(state.clone()));
    (app, state, salt)
}

async fn call(app: &axum::Router, req: Request<Body>) -> Response {
    app.clone().oneshot(req).await.unwrap()
}

async fn login(app: &axum::Router) -> String {
    let resp = call(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"password":"known-pass"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let set_cookie = resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    set_cookie
}

fn authed(method: &str, uri: &str, cookie: &str, body: Option<&str>) -> Request<Body> {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("cookie", cookie);
    match body {
        Some(b) => builder
            .header("content-type", "application/json")
            .body(Body::from(b.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}

// ---------- 鉴权 ----------

#[tokio::test]
async fn unauthenticated_access_rejected() {
    let (app, _, _) = setup().await;
    // 未登录访问受保护接口 → 401
    let resp = call(
        &app,
        authed("GET", "/api/cards", "", None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = call(
        &app,
        authed("GET", "/api/channels", "", None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_works_when_session_cookie_not_first() {
    let (app, _, _) = setup().await;
    // 先登录拿 cookie，再拼一个干扰 cookie 在前
    let cookie = login(&app).await;
    let spoofed = format!("foo=bar; {cookie}");
    let resp = call(
        &app,
        authed("GET", "/api/cards", &spoofed, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn login_wrong_password_rejected() {
    let (app, _, _) = setup().await;
    let resp = call(
        &app,
        Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"password":"wrong"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_cookie_sign_verify_roundtrip() {
    // 直接测试签名/校验逻辑
    let expire = 9999999999i64;
    let value = auth::sign_session(SECRET, expire);
    assert_eq!(auth::verify_session(SECRET, &value), Some(expire));

    // 错误密钥校验失败
    assert_eq!(auth::verify_session(b"other", &value), None);
    // 篡改 payload
    let tampered = format!("1.{}", value.split_once('.').unwrap().1);
    assert_eq!(auth::verify_session(SECRET, &tampered), None);
}

// ---------- 信用卡 CRUD ----------

const VALID_CARD: &str = r#"{
  "bank":"招商银行",
  "limit":50000,
  "billing_day":5,
  "due_day_type":"fixed",
  "due_day_value":25,
  "annual_fee":0,
  "annual_fee_month":6,
  "annual_fee_day":18,
  "due_remind":"{\"advance_days\":1,\"hh_mm\":\"09:00\",\"channel_id\":null}",
  "fee_remind":null
}"#;

#[tokio::test]
async fn card_crud_flow() {
    let (app, _, _) = setup().await;
    let cookie = login(&app).await;

    // 创建
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(VALID_CARD))).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap(),
    )
    .unwrap();
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["bank"], "招商银行");

    // 列表
    let resp = call(&app, authed("GET", "/api/cards", &cookie, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let list: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap(),
    )
    .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    // 更新
    let update = VALID_CARD.replace("\"招商银行\"", "\"中信银行\"").replace("\"fixed\"", "\"after_billing\"");
    let resp = call(&app, authed("PUT", &format!("/api/cards/{id}"), &cookie, Some(&update))).await;
    assert_eq!(resp.status(), StatusCode::OK);

    // 删除
    let resp = call(&app, authed("DELETE", &format!("/api/cards/{id}"), &cookie, None)).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // 删除后列表为空
    let resp = call(&app, authed("GET", "/api/cards", &cookie, None)).await;
    let list: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap(),
    )
    .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn card_validation_rejects_bad_input() {
    let (app, _, _) = setup().await;
    let cookie = login(&app).await;

    // 账单日越界
    let bad = serde_json::json!({
        "bank":"x","limit":1,"billing_day":99,"due_day_type":"fixed","due_day_value":1,
        "annual_fee":0,"annual_fee_month":1,"annual_fee_day":1,
        "due_remind":null,"fee_remind":null
    });
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(&bad.to_string()))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 还款日模式无效
    let bad = serde_json::json!({
        "bank":"x","limit":1,"billing_day":5,"due_day_type":"weird","due_day_value":1,
        "annual_fee":0,"annual_fee_month":1,"annual_fee_day":1,
        "due_remind":null,"fee_remind":null
    });
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(&bad.to_string()))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 提醒时间格式错误（非零填充）
    let bad = serde_json::json!({
        "bank":"x","limit":1,"billing_day":5,"due_day_type":"fixed","due_day_value":1,
        "annual_fee":0,"annual_fee_month":1,"annual_fee_day":1,
        "due_remind":"{\"advance_days\":1,\"hh_mm\":\"9:00\",\"channel_id\":null}",
        "fee_remind":null
    });
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(&bad.to_string()))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 提醒时间格式错误（小时越界）
    let bad = serde_json::json!({
        "bank":"x","limit":1,"billing_day":5,"due_day_type":"fixed","due_day_value":1,
        "annual_fee":0,"annual_fee_month":1,"annual_fee_day":1,
        "due_remind":"{\"advance_days\":1,\"hh_mm\":\"24:00\",\"channel_id\":null}",
        "fee_remind":null
    });
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(&bad.to_string()))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 引用不存在的渠道
    let bad = serde_json::json!({
        "bank":"x","limit":1,"billing_day":5,"due_day_type":"fixed","due_day_value":1,
        "annual_fee":0,"annual_fee_month":1,"annual_fee_day":1,
        "due_remind":"{\"advance_days\":1,\"hh_mm\":\"09:00\",\"channel_id\":999}",
        "fee_remind":null
    });
    let resp = call(&app, authed("POST", "/api/cards", &cookie, Some(&bad.to_string()))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

// ---------- 渠道 CRUD ----------

const VALID_CHANNEL: &str = r#"{
  "name":"测试渠道",
  "url":"http://localhost:1/hook",
  "content_type":"json",
  "post_data":"{\"bank\":\"{bank}\"}"
}"#;

#[tokio::test]
async fn channel_crud_flow() {
    let (app, _, _) = setup().await;
    let cookie = login(&app).await;

    let resp = call(&app, authed("POST", "/api/channels", &cookie, Some(VALID_CHANNEL))).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap(),
    )
    .unwrap();
    let id = created["id"].as_i64().unwrap();

    // content_type 非法
    let bad = VALID_CHANNEL.replace("\"json\"", "\"xml\"");
    let resp = call(&app, authed("POST", "/api/channels", &cookie, Some(&bad))).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 删除
    let resp = call(&app, authed("DELETE", &format!("/api/channels/{id}"), &cookie, None)).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
}

// ---------- 还款日计算 ----------

#[test]
fn due_date_fixed_mode() {
    use credit_remind::api::cards::compute_due_date;
    // 固定每月 25 日
    let d = compute_due_date(5, "fixed", 25, 2026, 1);
    assert_eq!(d.format("%Y-%m-%d").to_string(), "2026-01-25");
    // 1 月没有 31 日时固定 31 日 → 取月末
    let d = compute_due_date(5, "fixed", 31, 2026, 2);
    assert_eq!(d.format("%Y-%m-%d").to_string(), "2026-02-28");
    // 闰年
    let d = compute_due_date(5, "fixed", 31, 2028, 2);
    assert_eq!(d.format("%Y-%m-%d").to_string(), "2028-02-29");
}

#[test]
fn due_date_after_billing_mode() {
    use credit_remind::api::cards::compute_due_date;
    // 账单日 5 日 + 20 天 = 1 月 25 日
    let d = compute_due_date(5, "after_billing", 20, 2026, 1);
    assert_eq!(d.format("%Y-%m-%d").to_string(), "2026-01-25");
    // 跨月：账单日 25 日 + 10 天 → 3 月 7 日（2 月只有 28 天）
    let d = compute_due_date(25, "after_billing", 10, 2026, 2);
    assert_eq!(d.format("%Y-%m-%d").to_string(), "2026-03-07");
}

// ---------- 推送 ----------

#[tokio::test]
async fn pusher_sends_json_with_bank_placeholder() {
    // 起一个 mock 接收服务，收集 POST body
    let received = Arc::new(tokio::sync::Mutex::new(String::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let received_clone = received.clone();
    tokio::spawn(async move {
        let app = axum::Router::new().route(
            "/hook",
            axum::routing::post(move |body: axum::body::Bytes| async move {
                let s = String::from_utf8_lossy(&body).to_string();
                received_clone.lock().await.push_str(&s);
                StatusCode::OK
            }),
        );
        let _ = axum::serve(listener, app).await;
    });

    let ch = credit_remind::models::Channel {
        id: Some(1),
        name: "mock".into(),
        url: format!("http://{addr}/hook"),
        content_type: "json".into(),
        post_data: r#"{"bank":"{bank}"}"#.into(),
        created_at: None,
        updated_at: None,
    };
    pusher::send(&ch, "招商银行").await.unwrap();

    let body = received.lock().await;
    assert_eq!(*body, r#"{"bank":"招商银行"}"#);
}

#[tokio::test]
async fn pusher_sends_form_with_bank_placeholder() {
    let received = Arc::new(tokio::sync::Mutex::new(String::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let received_clone = received.clone();
    tokio::spawn(async move {
        let app = axum::Router::new().route(
            "/hook",
            axum::routing::post(move |body: axum::body::Bytes| async move {
                received_clone.lock().await.push_str(&String::from_utf8_lossy(&body));
                StatusCode::OK
            }),
        );
        let _ = axum::serve(listener, app).await;
    });

    let ch = credit_remind::models::Channel {
        id: Some(1),
        name: "mock".into(),
        url: format!("http://{addr}/hook"),
        content_type: "form".into(),
        post_data: r#"{"bank":"{bank}","amount":100}"#.into(),
        created_at: None,
        updated_at: None,
    };
    pusher::send(&ch, "中信银行").await.unwrap();

    let body = received.lock().await;
    assert!(body.contains("bank=%E4%B8%AD%E4%BF%A1%E9%93%B6%E8%A1%8C"), "body={body}");
    assert!(body.contains("amount=100"));
}
