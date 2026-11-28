//! `sessions` 表：登录换来的令牌，只存摘要不存原文。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "sessions")]
pub struct Model {
    /// 令牌的 SHA-256 摘要。
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// 谁的令牌。
    pub user_id: String,
    /// 登录所用密钥的摘要：密钥换了（如改了 `ADMIN_KEY`），令牌随之作废。
    pub key_hash: String,
    /// 最近一次使用的时间，精确到小时左右。
    pub used_at: i64,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
