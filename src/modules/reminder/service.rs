//! 提醒的确认。

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    util::now,
};

use super::repository;

/// 确认某人的一条提醒，不再重发。
pub async fn confirm(st: &AppState, user_id: &str, id: &str) -> ApiResult<()> {
    repository::owned(&st.db, user_id, id).await?.ok_or(AppError::NotFound("提醒"))?;
    repository::confirm(&st.db, id, now()).await?;
    Ok(())
}
