//! 密钥的数据访问。

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder,
};

use crate::core::util::{new_id, now};

use super::entity::{ActiveModel, Column, Entity, Model};

/// 全部密钥，按创建顺序。
pub async fn list(db: &impl ConnectionTrait) -> Result<Vec<Model>, DbErr> {
    Entity::find().order_by_asc(Column::CreatedAt).all(db).await
}

pub async fn get(db: &impl ConnectionTrait, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id).one(db).await
}

pub async fn find_by_key(db: &impl ConnectionTrait, key: &str) -> Result<Option<Model>, DbErr> {
    Entity::find().filter(Column::Key.eq(key)).one(db).await
}

pub async fn insert(db: &impl ConnectionTrait, name: String, key: String) -> Result<Model, DbErr> {
    ActiveModel { id: Set(new_id()), name: Set(name), key: Set(key), created_at: Set(now()) }.insert(db).await
}

/// 删除，回是否删到了。
pub async fn delete(db: &impl ConnectionTrait, id: &str) -> Result<bool, DbErr> {
    Ok(Entity::delete_by_id(id).exec(db).await?.rows_affected > 0)
}
