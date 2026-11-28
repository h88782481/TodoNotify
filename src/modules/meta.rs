//! 客户端（网页面板、小程序）登录后取的服务端信息。

use axum::{Json, extract::State};
use serde::Serialize;

use crate::core::state::AppState;
use crate::modules::channel::provider::{self, ChannelForm};

#[derive(Serialize)]
pub struct Meta {
    /// 时区名，时间都按它显示。
    tz: &'static str,
    /// 对外访问地址；为空时通知里附不了确认链接。
    public_url: Option<String>,
    /// 各渠道的表单，按登记顺序。
    channels: Vec<ChannelForm>,
}

pub async fn get(State(st): State<AppState>) -> Json<Meta> {
    Json(Meta { tz: st.cfg.tz.name(), public_url: st.cfg.public_url.clone(), channels: provider::forms() })
}
