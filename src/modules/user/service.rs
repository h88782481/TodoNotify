//! 密钥的创建与删除。

use sea_orm::TransactionTrait;
use serde::Deserialize;

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    util::{KEY_RULE, valid_key},
};
use crate::modules::{auth, channel, mcp, task};

use super::{entity::Model, repository};

/// 新建密钥的参数；`key` 留空则随机生成。
#[derive(Deserialize)]
pub struct UserReq {
    pub name: String,
    pub key: String,
}

pub async fn create(st: &AppState, req: UserReq) -> ApiResult<Model> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("名称不能为空".into()));
    }
    let key = match req.key.trim() {
        "" => format!("tn_{}", uuid::Uuid::new_v4().simple()),
        key if valid_key(key) => key.to_string(),
        _ => return Err(AppError::BadRequest(KEY_RULE.into())),
    };
    if key == st.cfg.admin_key || repository::find_by_key(&st.db, &key).await?.is_some() {
        return Err(AppError::BadRequest("这个密钥已被占用".into()));
    }
    Ok(repository::insert(&st.db, name.to_string(), key).await?)
}

/// 删除密钥，连同它的登录令牌、MCP 令牌、渠道、任务和提醒记录。
pub async fn delete(st: &AppState, id: &str) -> ApiResult<()> {
    let txn = st.db.begin().await?;
    auth::repository::delete_by_user(&txn, id).await?;
    mcp::repository::delete_by_user(&txn, id).await?;
    task::repository::delete_by_user(&txn, id).await?;
    channel::repository::delete_by_user(&txn, id).await?;
    if !repository::delete(&txn, id).await? {
        return Err(AppError::NotFound("密钥"));
    }
    txn.commit().await?;
    Ok(())
}
