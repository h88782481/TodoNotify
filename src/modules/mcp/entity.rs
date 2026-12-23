//! `mcp_tokens` 表：AI 客户端用的令牌，每人一个，只存摘要不存原文。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "mcp_tokens")]
pub struct Model {
    /// 谁的令牌。
    #[sea_orm(primary_key, auto_increment = false)]
    pub user_id: String,
    /// 令牌的 SHA-256 摘要。
    #[sea_orm(unique)]
    pub token_hash: String,
    /// 生成时密钥的摘要：密钥换了（如改了 `ADMIN_KEY`），令牌随之作废。
    pub key_hash: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
