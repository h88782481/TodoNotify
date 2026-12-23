//! 提醒：任务每到点一次开一轮，由调度引擎发送，需要确认的按间隔重发，直到确认、发够次数或被下一轮接替。

pub mod controller;
pub mod engine;
pub mod entity;
pub mod repository;
pub mod service;

/// 测试通知里确认链接用的 id，确认页认得它。
pub const TEST_ID: &str = "test";

/// 确认链接：`base` 为站点地址。
pub fn ack_link(base: &str, id: &str) -> String {
    format!("{}/ack/{id}", base.trim_end_matches('/'))
}
