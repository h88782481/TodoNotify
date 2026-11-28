//! `reminders` 表：任务每到点一次记一行；`id` 同时是确认链接里的令牌。

use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "reminders")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub task_id: String,
    /// 本该提醒的时刻。
    #[serde(with = "crate::core::time")]
    pub due_at: i64,
    /// 已发送次数。
    pub sent: u32,
    /// 下次发送时间；为空表示这一轮已结束（发够、确认或被下一轮接替）。
    #[serde(with = "crate::core::time::option")]
    pub next_send_at: Option<i64>,
    #[serde(with = "crate::core::time::option")]
    pub confirmed_at: Option<i64>,
    /// 最近一次发送失败的渠道与原因。
    pub error: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// 删除任务时一并删除它的提醒。
    #[sea_orm(
        belongs_to = "crate::modules::task::entity::Entity",
        from = "Column::TaskId",
        to = "crate::modules::task::entity::Column::Id",
        on_delete = "Cascade"
    )]
    Task,
}

impl Related<crate::modules::task::entity::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Task.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
