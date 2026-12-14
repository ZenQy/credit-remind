pub mod cards;
pub mod channels;

use axum::extract::Request;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde_json::json;
use std::sync::Arc;

use crate::app::AppState;
use crate::auth::{is_authenticated, SESSION_COOKIE, SESSION_TTL_SECS, sign_session};
use crate::error::{AppError, AppResult};

pub fn routes() -> Router {
    Router::new()
        .route("/api/auth/login", post(handlers::login))
        .route("/api/auth/logout", post(handlers::logout))
        .route("/api/auth/me", get(handlers::me))
        .route("/api/settings/password", post(handlers::change_password))
        .route("/api/cards", get(cards::list).post(cards::create))
        .route("/api/cards/{id}", get(cards::get).put(cards::update).delete(cards::delete))
        .route("/api/channels", get(channels::list).post(channels::create))
        .route(
            "/api/channels/{id}",
            get(channels::get)
                .put(channels::update)
                .delete(channels::delete),
        )
        .route("/api/channels/{id}/test", post(channels::test))
        // 登录态中间件：login / logout 路径放行
        .route_layer(axum::middleware::from_fn(require_auth))
}

mod handlers {
    use super::*;

    fn session_cookie(value: &str, expire: bool) -> HeaderMap {
        let mut builder = cookie::CookieBuilder::new(SESSION_COOKIE, value)
            .http_only(true)
            .same_site(cookie::SameSite::Lax)
            .path("/");
        if expire {
            builder = builder.max_age(cookie::time::Duration::days(-1));
        }
        let mut headers = HeaderMap::new();
        headers.insert(header::SET_COOKIE, builder.build().to_string().parse().unwrap());
        headers
    }

    pub async fn login(
        Extension(auth): Extension<Arc<AppState>>,
        Json(body): Json<serde_json::Map<String, serde_json::Value>>,
    ) -> AppResult<Response> {
        let password = body
            .get("password")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::BadRequest("缺少 password".into()))?;
        if !crate::auth::verify_password(&auth.pool, password).await? {
            return Err(AppError::Unauthorized);
        }
        let expire = chrono::Utc::now().timestamp() + SESSION_TTL_SECS;
        let value = sign_session(&auth.secret, expire);
        let headers = session_cookie(&value, false);
        Ok(json_with_headers(StatusCode::OK, headers, json!({ "ok": true })))
    }

    pub async fn logout() -> Response {
        let headers = session_cookie("", true);
        json_with_headers(StatusCode::OK, headers, json!({ "ok": true }))
    }

    pub async fn me(Extension(_auth): Extension<Arc<AppState>>) -> AppResult<Response> {
        // 中间件已保证登录态
        Ok(json_with_headers(
            StatusCode::OK,
            HeaderMap::new(),
            json!({ "authenticated": true }),
        ))
    }

    pub async fn change_password(
        Extension(auth): Extension<Arc<AppState>>,
        Json(body): Json<ChangePassword>,
    ) -> AppResult<Response> {
        // 中间件已保证登录态
        crate::auth::change_password(&auth.pool, &body.old, &body.new).await?;
        Ok(json_with_headers(StatusCode::OK, HeaderMap::new(), json!({ "ok": true })))
    }
}

#[derive(serde::Deserialize)]
pub struct ChangePassword {
    pub old: String,
    pub new: String,
}

/// 登录态中间件：未认证返回 401（前端拦截后跳转登录页）；login / logout 公开放行
pub async fn require_auth(
    Extension(auth): Extension<Arc<AppState>>,
    req: Request,
    next: axum::middleware::Next,
) -> AppResult<Response> {
    let path = req.uri().path();
    if path.ends_with("/api/auth/login") || path.ends_with("/api/auth/logout") {
        return Ok(next.run(req).await);
    }
    if !is_authenticated(&auth.secret, &req) {
        return Err(AppError::Unauthorized);
    }
    Ok(next.run(req).await)
}

fn json_with_headers(status: StatusCode, headers: HeaderMap, body: serde_json::Value) -> Response {
    let mut resp = axum::Json(body).into_response();
    *resp.status_mut() = status;
    resp.headers_mut().extend(headers);
    resp
}
