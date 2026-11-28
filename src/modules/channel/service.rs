//! 发通知：一条通知同时发往多个渠道，各走各的代理。

use futures_util::future::join_all;

use crate::core::state::AppState;

use super::{entity::Model, provider::Message};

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
