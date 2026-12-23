//! 任务设置与接口参数。派生 `JsonSchema` 的也是 MCP 工具的参数，文档注释会作为说明发给 AI。

use schemars::JsonSchema;
use sea_orm::FromJsonQueryResult;
use serde::{Deserialize, Serialize};

use super::schedule::Schedule;

/// 任务设置，整份存成 JSON。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJsonQueryResult, JsonSchema)]
pub struct TaskConfig {
    pub name: String,
    /// 通知正文，可为空。
    pub content: String,
    pub schedule: Schedule,
    /// 发往哪些渠道（渠道 id）。
    pub channels: Vec<String>,
    /// 需要确认时的重发设置；为空表示不需要确认，只发一次。
    pub ack: Option<Ack>,
}

/// 到点后没确认就每 `interval` 分钟再发一次，最多发 `limit` 次；`limit` 为 0 表示不限，直到确认。
/// 设了 `PUBLIC_URL` 时通知里附确认链接。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ack {
    pub interval: u32,
    pub limit: u32,
}

/// 新建、修改任务的参数。
#[derive(Deserialize, JsonSchema)]
pub struct TaskReq {
    pub config: TaskConfig,
    pub enabled: bool,
}

/// 接口返回的任务。
#[derive(Serialize)]
pub struct Task {
    pub id: String,
    pub config: TaskConfig,
    pub enabled: bool,
    /// 下一次提醒；停用或往后再没有提醒时为空。
    #[serde(with = "crate::core::time::option")]
    pub next_at: Option<i64>,
    #[serde(with = "crate::core::time")]
    pub created_at: i64,
}
