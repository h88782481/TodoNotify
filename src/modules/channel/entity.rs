//! `channels` 表：渠道配置以带类型的 JSON 存一列。

use sea_orm::entity::prelude::*;
use serde::Serialize;

use super::provider::ChannelConfig;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "channels")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// 属于谁。
    pub user_id: String,
    pub name: String,
    /// 发这个渠道走的代理，空着直连。
    pub proxy: String,
    pub config: ChannelConfig,
    #[serde(with = "crate::core::time")]
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
