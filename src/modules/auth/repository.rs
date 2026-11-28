//! 登录令牌的数据访问。

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, sea_query::Expr,
};

use super::entity::{ActiveModel, Column, Entity, Model};

pub async fn insert(db: &impl ConnectionTrait, id: String, user_id: String, key_hash: String, now: i64) -> Result<(), DbErr> {
    ActiveModel { id: Set(id), user_id: Set(user_id), key_hash: Set(key_hash), used_at: Set(now), created_at: Set(now) }
        .insert(db)
        .await?;
    Ok(())
}

pub async fn get(db: &impl ConnectionTrait, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id).one(db).await
}

/// 记下使用时间。
pub async fn touch(db: &impl ConnectionTrait, id: &str, now: i64) -> Result<(), DbErr> {
    Entity::update_many().col_expr(Column::UsedAt, Expr::value(now)).filter(Column::Id.eq(id)).exec(db).await?;
    Ok(())
}

pub async fn delete(db: &impl ConnectionTrait, id: &str) -> Result<(), DbErr> {
    Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

/// 删掉某人的全部令牌。
pub async fn delete_by_user(db: &impl ConnectionTrait, user_id: &str) -> Result<(), DbErr> {
    Entity::delete_many().filter(Column::UserId.eq(user_id)).exec(db).await?;
    Ok(())
}

/// 删掉 `before` 之后再没用过的令牌。
pub async fn delete_idle(db: &impl ConnectionTrait, before: i64) -> Result<(), DbErr> {
    Entity::delete_many().filter(Column::UsedAt.lt(before)).exec(db).await?;
    Ok(())
}
