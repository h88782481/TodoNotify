//! 渠道的数据访问，都限定在某个人名下。

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Select,
};

use crate::core::util::{new_id, now};

use super::{
    dto::ChannelReq,
    entity::{ActiveModel, Column, Entity, Model},
};

fn of_user(user_id: &str) -> Select<Entity> {
    Entity::find().filter(Column::UserId.eq(user_id))
}

/// 某人的全部渠道，按创建顺序。
pub async fn list(db: &impl ConnectionTrait, user_id: &str) -> Result<Vec<Model>, DbErr> {
    of_user(user_id).order_by_asc(Column::CreatedAt).all(db).await
}

/// 某人名下按 id 取一批，不存在的略过。
pub async fn find(db: &impl ConnectionTrait, user_id: &str, ids: &[String]) -> Result<Vec<Model>, DbErr> {
    of_user(user_id).filter(Column::Id.is_in(ids.iter().cloned())).all(db).await
}

pub async fn insert(db: &impl ConnectionTrait, user_id: &str, req: ChannelReq) -> Result<Model, DbErr> {
    ActiveModel {
        id: Set(new_id()),
        user_id: Set(user_id.to_string()),
        name: Set(req.name),
        proxy: Set(req.proxy),
        config: Set(req.config),
        created_at: Set(now()),
    }
    .insert(db)
    .await
}

/// 整份覆盖名称、代理与配置；不存在或不是他的回 `None`。
pub async fn update(db: &impl ConnectionTrait, user_id: &str, id: &str, req: ChannelReq) -> Result<Option<Model>, DbErr> {
    let Some(m) = of_user(user_id).filter(Column::Id.eq(id)).one(db).await? else {
        return Ok(None);
    };
    let mut am: ActiveModel = m.into();
    am.name = Set(req.name);
    am.proxy = Set(req.proxy);
    am.config = Set(req.config);
    am.update(db).await.map(Some)
}

/// 删除，回是否删到了。
pub async fn delete(db: &impl ConnectionTrait, user_id: &str, id: &str) -> Result<bool, DbErr> {
    let res = Entity::delete_many().filter(Column::UserId.eq(user_id)).filter(Column::Id.eq(id)).exec(db).await?;
    Ok(res.rows_affected > 0)
}

/// 删掉某人的全部渠道。
pub async fn delete_by_user(db: &impl ConnectionTrait, user_id: &str) -> Result<(), DbErr> {
    Entity::delete_many().filter(Column::UserId.eq(user_id)).exec(db).await?;
    Ok(())
}
