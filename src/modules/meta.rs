//! 客户端（网页面板、小程序）登录后取的服务端信息。

use axum::{Json, extract::State};
use serde::Serialize;

use crate::core::{state::AppState, time, util::now};
use crate::modules::channel::provider::{self, ChannelForm};

#[derive(Serialize)]
pub struct Meta {
    /// 时区名，接口里的时间都按它给出。
    tz: &'static str,
    /// 服务器现在的时间；客户端用它末尾的时差按服务器时区算「今天」。
    now: String,
    /// 对外访问地址；为空时通知里附不了确认链接。
    public_url: Option<String>,
    /// 各渠道的表单，按登记顺序。
    channels: Vec<ChannelForm>,
}

pub async fn get(State(st): State<AppState>) -> Json<Meta> {
    Json(Meta {
        tz: st.cfg.tz.name(),
        now: time::format(now()),
        public_url: st.cfg.public_url.clone(),
        channels: provider::forms(),
    })
}
