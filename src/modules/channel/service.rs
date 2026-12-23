//! 发通知：一条通知同时发往多个渠道，各走各的代理。

use futures_util::future::join_all;

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
};

use super::{entity::Model, provider::Message, repository};

/// 取某人选中的渠道；一个没选，或有的已被删除就报错。
pub async fn chosen(st: &AppState, user_id: &str, ids: &[String]) -> ApiResult<Vec<Model>> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("至少选一个渠道".into()));
    }
    let channels = repository::find(&st.db, user_id, ids).await?;
    if channels.len() != ids.len() {
        return Err(AppError::BadRequest("选中的渠道有的已被删除".into()));
    }
    Ok(channels)
}

/// 立即发往某人选中的渠道；有没发成的就报错，说明是哪些、为什么。
pub async fn send(st: &AppState, user_id: &str, ids: &[String], msg: &Message) -> ApiResult<()> {
    let channels = chosen(st, user_id, ids).await?;
    let failures = send_all(st, &channels, msg).await;
    match failures.len() {
        0 => Ok(()),
        n if n < channels.len() => Err(AppError::Upstream(format!("其余渠道已发出，以下失败：{}", failures.join("；")))),
        _ => Err(AppError::Upstream(failures.join("；"))),
    }
}

/// 同时发往这些渠道，回发送失败的那些，每条为「渠道名：原因」。
pub async fn send_all(st: &AppState, channels: &[Model], msg: &Message) -> Vec<String> {
    let results = join_all(channels.iter().map(|c| async move {
        let sent = match st.http_via(&c.proxy) {
            Ok(http) => c.config.send(&http, msg).await,
            Err(e) => Err(e),
        };
        sent.map_err(|e| format!("{}：{e}", c.name))
    }))
    .await;
    results.into_iter().filter_map(Result::err).collect()
}
