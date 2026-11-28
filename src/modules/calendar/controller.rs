//! 节假日接口。

use axum::{Json, extract::State};

use crate::core::{error::ApiResult, state::AppState};

use super::{entity::Model, repository};

pub async fn list(State(st): State<AppState>) -> ApiResult<Json<Vec<Model>>> {
    Ok(Json(repository::all(&st.db).await?))
}
