//! `tasks` 表：设置整份存成 JSON。

use sea_orm::entity::prelude::*;

use super::dto::TaskConfig;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "tasks")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub user_id: String,
    pub config: TaskConfig,
    pub enabled: bool,
    /// 这个时刻及以前的提醒都已处理，调度从它之后找下一次。新建、修改时设为当时，不补发更早的。
    pub handled_until: i64,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
