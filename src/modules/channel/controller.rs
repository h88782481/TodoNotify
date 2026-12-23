//! 渠道接口：每人只能看到、改动自己的渠道。

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    util::now,
};
use crate::modules::{auth::User, reminder, task};

use super::{
    dto::{ChannelReq, SendReq, TestReq},
    entity::Model,
    provider::Message,
    repository, service,
};

pub async fn list(State(st): State<AppState>, Extension(me): Extension<User>) -> ApiResult<Json<Vec<Model>>> {
    Ok(Json(repository::list(&st.db, &me.id).await?))
}

pub async fn create(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Json(req): Json<ChannelReq>,
) -> ApiResult<Json<Model>> {
    Ok(Json(repository::insert(&st.db, &me.id, req.validated()?).await?))
}

pub async fn update(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Path(id): Path<String>,
    Json(req): Json<ChannelReq>,
) -> ApiResult<Json<Model>> {
    repository::update(&st.db, &me.id, &id, req.validated()?).await?.map(Json).ok_or(AppError::NotFound("渠道"))
}

/// 删除渠道；还有任务在用就不让删。
pub async fn delete(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let tasks = task::repository::list(&st.db, &me.id).await?;
    if let Some(t) = tasks.iter().find(|t| t.config.channels.contains(&id)) {
        return Err(AppError::BadRequest(format!("任务「{}」还在用这个渠道", t.config.name)));
    }
    if repository::delete(&st.db, &me.id, &id).await? { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound("渠道")) }
}

/// 用正在填写的配置发一条测试通知，不必先保存。设了 `PUBLIC_URL` 就附上确认链接（指向一个说明页），好看到按钮的样子。
pub async fn test(State(st): State<AppState>, Json(req): Json<TestReq>) -> ApiResult<StatusCode> {
    let req = req.validated()?;
    let msg = Message {
        id: None,
        title: "TodoNotify 测试通知".into(),
        content: "收到这条消息，说明渠道配置正确。".into(),
        fields: vec![("提醒时间", st.calendar().format(now()))],
        link: st.cfg.public_url.as_deref().map(|base| reminder::ack_link(base, reminder::TEST_ID)),
    };
    let http = st.http_via(&req.proxy).map_err(AppError::Upstream)?;
    req.config.send(&http, &msg).await.map_err(AppError::Upstream)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 即时通知：把填的标题和正文马上发往选中的渠道，不记提醒。
pub async fn send(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Json(req): Json<SendReq>,
) -> ApiResult<StatusCode> {
    let req = req.validated()?;
    let msg = Message { id: None, title: req.title, content: req.content, fields: vec![], link: None };
    service::send(&st, &me.id, &req.channels, &msg).await?;
    Ok(StatusCode::NO_CONTENT)
}
