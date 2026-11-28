//! 任务接口：每人只能看到、改动自己的任务。

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
};
use crate::modules::auth::User;

use super::{
    dto::{Task, TaskReq},
    repository,
    schedule::Schedule,
    service,
};

pub async fn list(State(st): State<AppState>, Extension(me): Extension<User>) -> ApiResult<Json<Vec<Task>>> {
    Ok(Json(service::list(&st, &me.id).await?))
}

pub async fn create(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Json(req): Json<TaskReq>,
) -> ApiResult<Json<Task>> {
    Ok(Json(service::save(&st, &me.id, None, req).await?))
}

pub async fn update(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Path(id): Path<String>,
    Json(req): Json<TaskReq>,
) -> ApiResult<Json<Task>> {
    Ok(Json(service::save(&st, &me.id, Some(&id), req).await?))
}

/// 删除任务，连同它的提醒记录。
pub async fn delete(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    if repository::delete(&st.db, &me.id, &id).await? { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound("任务")) }
}

/// 立即按任务的设置发一条测试通知。
pub async fn test(State(st): State<AppState>, Extension(me): Extension<User>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    service::test(&st, &me.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// 按填写中的规则预览往后几次提醒。
pub async fn preview(State(st): State<AppState>, Json(schedule): Json<Schedule>) -> ApiResult<Json<Vec<String>>> {
    Ok(Json(service::preview(&st, schedule)?))
}
