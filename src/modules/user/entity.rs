//! `users` 表：管理员创建的密钥。管理员本人不在表里，用 `ADMIN_KEY` 登录。

use sea_orm::entity::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "users")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// 备注名，如「张三」。
    pub name: String,
    /// 登录用的密钥。
    #[sea_orm(unique)]
    pub key: String,
    #[serde(with = "crate::core::time")]
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
