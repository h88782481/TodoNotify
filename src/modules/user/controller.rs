//! 密钥接口，只有管理员能调。

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::core::{error::ApiResult, state::AppState};

use super::{
    entity::Model,
    repository,
    service::{self, UserReq},
};

pub async fn list(State(st): State<AppState>) -> ApiResult<Json<Vec<Model>>> {
    Ok(Json(repository::list(&st.db).await?))
}

pub async fn create(State(st): State<AppState>, Json(req): Json<UserReq>) -> ApiResult<Json<Model>> {
    Ok(Json(service::create(&st, req).await?))
}

pub async fn delete(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    service::delete(&st, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
