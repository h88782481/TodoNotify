//! MCP 令牌的数据访问。

use sea_orm::{ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, sea_query::OnConflict};

use super::entity::{ActiveModel, Column, Entity, Model};

pub async fn find_by_token(db: &impl ConnectionTrait, token_hash: &str) -> Result<Option<Model>, DbErr> {
    Entity::find().filter(Column::TokenHash.eq(token_hash)).one(db).await
}

/// 记下某人的令牌，已有就换掉。
pub async fn save(db: &impl ConnectionTrait, user_id: String, token_hash: String, key_hash: String) -> Result<(), DbErr> {
    let am = ActiveModel { user_id: Set(user_id), token_hash: Set(token_hash), key_hash: Set(key_hash) };
    Entity::insert(am)
        .on_conflict(OnConflict::column(Column::UserId).update_columns([Column::TokenHash, Column::KeyHash]).to_owned())
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// 删掉某人的令牌。
pub async fn delete_by_user(db: &impl ConnectionTrait, user_id: &str) -> Result<(), DbErr> {
    Entity::delete_by_id(user_id).exec(db).await?;
    Ok(())
}
