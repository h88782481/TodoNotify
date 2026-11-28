//! 登录与鉴权：管理员用 `ADMIN_KEY`，其他人用管理员创建的密钥。
//!
//! 密钥只在登录时用一次，换来一个随机令牌，库里只存它的摘要。网页登录时令牌放进 HttpOnly Cookie，
//! 页面脚本读不到；小程序等客户端拿到令牌后放在请求头 `Authorization: Bearer <令牌>` 里。
//! 令牌猜不到，想爆破只能走登录接口，那里逐个处理、密钥不对等一秒。

pub mod entity;
pub mod repository;

use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sea_orm::DbErr;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    util::{now, valid_key},
};
use crate::modules::user;

const COOKIE: &str = "todo_notify";
/// 管理员不在密钥表里，他的渠道和任务记在这个 id 下。
const ADMIN_ID: &str = "admin";
/// 令牌多久没用就作废（秒）：30 天。网页的 Cookie 也存这么久。
const IDLE: i64 = 30 * 24 * 3600;
/// 令牌的使用时间隔这么久（秒）才记一次，免得每个请求都写库。
const TOUCH: i64 = 3600;

/// 当前请求的人，由 [`require_user`] 放进请求扩展。
#[derive(Clone, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub admin: bool,
}

#[derive(Deserialize)]
pub struct LoginReq {
    key: String,
}

#[derive(Serialize)]
pub struct TokenResp {
    token: String,
}

/// 网页登录：令牌放进 HttpOnly Cookie。
pub async fn login(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<LoginReq>) -> ApiResult<Response> {
    let token = issue(&st, &req.key).await?;
    Ok(cookie(&token, IDLE, https(&headers)))
}

/// 小程序等客户端登录：回令牌，之后放在请求头里。
pub async fn token(State(st): State<AppState>, Json(req): Json<LoginReq>) -> ApiResult<Json<TokenResp>> {
    Ok(Json(TokenResp { token: issue(&st, &req.key).await? }))
}

/// 退出：作废请求头或 Cookie 里的令牌，并清掉 Cookie；令牌本来就无效也算成功。
pub async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = bearer(&headers).or_else(|| read_cookie(&headers)) {
        repository::delete(&st.db, &digest(token)).await?;
    }
    Ok(cookie("", 0, https(&headers)))
}

pub async fn me(Extension(me): Extension<User>) -> Json<User> {
    Json(me)
}

/// 按请求头或 Cookie 里的令牌认人。
pub async fn require_user(State(st): State<AppState>, mut req: Request, next: Next) -> ApiResult<Response> {
    let token = match bearer(req.headers()) {
        Some(token) => Some(token),
        // 浏览器会自动带上 Cookie，所以别的网站发起的请求不认，防跨站请求伪造
        None if !cross_site(req.headers()) => read_cookie(req.headers()),
        None => None,
    };
    let id = digest(token.ok_or(AppError::Unauthorized)?);
    let user = authenticate(&st, &id).await?.ok_or(AppError::Unauthorized)?;
    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}

/// 只放行管理员，须在 [`require_user`] 之后。
pub async fn require_admin(Extension(me): Extension<User>, req: Request, next: Next) -> ApiResult<Response> {
    if !me.admin {
        return Err(AppError::Forbidden);
    }
    Ok(next.run(req).await)
}

/// 用密钥换令牌。逐个处理，密钥不对等一秒再回，压住爆破速度。
async fn issue(st: &AppState, key: &str) -> ApiResult<String> {
    let _turn = st.login.lock().await;
    let key = key.trim();
    let Some(user) = resolve(st, key).await? else {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Err(AppError::BadRequest("密钥不对".into()));
    };
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let now = now();
    repository::delete_idle(&st.db, now - IDLE).await?;
    repository::insert(&st.db, digest(&token), user.id, digest(key), now).await?;
    Ok(token)
}

/// 摘要为 `id` 的令牌是谁的。久没用、密钥换了或人已删除的令牌就此作废。
async fn authenticate(st: &AppState, id: &str) -> Result<Option<User>, DbErr> {
    let Some(s) = repository::get(&st.db, id).await? else {
        return Ok(None);
    };
    let now = now();
    let owner = if now - s.used_at > IDLE { None } else { owner(st, &s.user_id).await? };
    let Some(user) = owner.filter(|(_, key)| digest(key) == s.key_hash).map(|(user, _)| user) else {
        repository::delete(&st.db, id).await?;
        return Ok(None);
    };
    if now - s.used_at > TOUCH {
        repository::touch(&st.db, id, now).await?;
    }
    Ok(Some(user))
}

/// 密钥对应的人；格式不对的直接不认，不查库。
async fn resolve(st: &AppState, key: &str) -> Result<Option<User>, DbErr> {
    if !valid_key(key) {
        return Ok(None);
    }
    if same(key, &st.cfg.admin_key) {
        return Ok(Some(admin()));
    }
    let found = user::repository::find_by_key(&st.db, key).await?;
    Ok(found.map(|u| User { id: u.id, name: u.name, admin: false }))
}

/// 某人和他现在的密钥。
async fn owner(st: &AppState, user_id: &str) -> Result<Option<(User, String)>, DbErr> {
    if user_id == ADMIN_ID {
        return Ok(Some((admin(), st.cfg.admin_key.clone())));
    }
    let found = user::repository::get(&st.db, user_id).await?;
    Ok(found.map(|u| (User { id: u.id, name: u.name, admin: false }, u.key)))
}

fn admin() -> User {
    User { id: ADMIN_ID.into(), name: "管理员".into(), admin: true }
}

/// `secure` 时只走 HTTPS 连接。
fn cookie(value: &str, max_age: i64, secure: bool) -> Response {
    let secure = if secure { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Strict{secure}");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

fn read_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| kv.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

/// 请求头 `Authorization: Bearer <令牌>` 里的令牌。
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = headers.get(header::AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// 浏览器标明请求是别的网站发起的（`Sec-Fetch-Site`），同一主域下的其他子域也算。
fn cross_site(headers: &HeaderMap) -> bool {
    headers.get("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none")
}

/// 外面是 HTTPS：程序本身不管 TLS，靠反代在 `X-Forwarded-Proto` 里说明。
fn https(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("https"))
}

/// SHA-256 摘要，十六进制。
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}

/// 比较摘要而不是原文，耗时与内容无关。
fn same(a: &str, b: &str) -> bool {
    Sha256::digest(a) == Sha256::digest(b)
}
