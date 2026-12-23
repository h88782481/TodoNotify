//! 登录与鉴权：管理员用 `ADMIN_KEY`，其他人用管理员创建的密钥。
//!
//! 密钥只在登录时用一次，换来一个随机令牌，库里只存它的摘要。网页和小程序都把令牌放在请求头
//! `Authorization: Bearer <令牌>` 里，`/api` 下的接口都要。令牌猜不到，想爆破只能走登录接口，
//! 那里逐个处理、密钥不对等一秒。AI 客户端用的令牌另发，见 [`crate::modules::mcp`]。

pub mod entity;
pub mod repository;

use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::Response,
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

/// 管理员不在密钥表里，他的渠道和任务记在这个 id 下。
const ADMIN_ID: &str = "admin";
/// 令牌多久没用就作废（秒）：30 天。
const IDLE: i64 = 30 * 24 * 3600;
/// 令牌的使用时间隔这么久（秒）才记一次，免得每个请求都写库。
const TOUCH: i64 = 3600;

/// 当前请求的人，由 [`require_user`] 放进请求扩展。
#[derive(Clone, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub admin: bool,
    /// 他现在的密钥的摘要，发令牌时一并记下。
    #[serde(skip)]
    pub key_hash: String,
}

#[derive(Deserialize)]
pub struct LoginReq {
    key: String,
}

/// 新发的令牌，原文只在这里给一次。
#[derive(Serialize)]
pub struct TokenResp {
    pub token: String,
}

/// 用密钥换令牌。逐个处理，密钥不对等一秒再回，压住爆破速度。
pub async fn login(State(st): State<AppState>, Json(req): Json<LoginReq>) -> ApiResult<Json<TokenResp>> {
    let _turn = st.login.lock().await;
    let key = req.key.trim();
    let Some(user) = resolve(&st, key).await? else {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Err(AppError::BadRequest("密钥不对".into()));
    };
    let token = new_token();
    let now = now();
    repository::delete_idle(&st.db, now - IDLE).await?;
    repository::insert(&st.db, digest(&token), user.id, user.key_hash, now).await?;
    Ok(Json(TokenResp { token }))
}

/// 退出：作废请求头里的令牌；令牌本来就无效也算成功。
pub async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<StatusCode> {
    if let Some(token) = bearer(&headers) {
        repository::delete(&st.db, &digest(token)).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(Extension(me): Extension<User>) -> Json<User> {
    Json(me)
}

/// 按请求头里的令牌认人。
pub async fn require_user(State(st): State<AppState>, mut req: Request, next: Next) -> ApiResult<Response> {
    let id = bearer(req.headers()).map(digest).ok_or(AppError::Unauthorized)?;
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

/// 摘要为 `id` 的令牌是谁的。久没用、密钥换了或人已删除的令牌就此作废。
async fn authenticate(st: &AppState, id: &str) -> Result<Option<User>, DbErr> {
    let Some(s) = repository::get(&st.db, id).await? else {
        return Ok(None);
    };
    let now = now();
    let owner = if now - s.used_at > IDLE { None } else { owner(st, &s.user_id, &s.key_hash).await? };
    let Some(user) = owner else {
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
        return Ok(Some(admin(st)));
    }
    Ok(user::repository::find_by_key(&st.db, key).await?.map(member))
}

/// 令牌的主人；人已删除，或密钥换了、摘要不再是 `key_hash` 的不认。
pub async fn owner(st: &AppState, user_id: &str, key_hash: &str) -> Result<Option<User>, DbErr> {
    let user = match user_id {
        ADMIN_ID => Some(admin(st)),
        _ => user::repository::get(&st.db, user_id).await?.map(member),
    };
    Ok(user.filter(|u| u.key_hash == key_hash))
}

fn admin(st: &AppState) -> User {
    User { id: ADMIN_ID.into(), name: "管理员".into(), admin: true, key_hash: digest(&st.cfg.admin_key) }
}

fn member(u: user::entity::Model) -> User {
    User { id: u.id, name: u.name, admin: false, key_hash: digest(&u.key) }
}

/// 随机令牌。
pub fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// 请求头 `Authorization: Bearer <令牌>` 里的令牌。
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = headers.get(header::AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// SHA-256 摘要，十六进制。
pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}

/// 比较摘要而不是原文，耗时与内容无关。
fn same(a: &str, b: &str) -> bool {
    Sha256::digest(a) == Sha256::digest(b)
}
