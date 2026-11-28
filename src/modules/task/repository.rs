//! 任务的数据访问：面板的增删改限定在某人名下，调度引擎和确认页按 id 直接取。

use sea_orm::{
    ActiveModelTrait,
    ActiveValue::{Set, Unchanged},
    ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, Select,
};

use crate::core::util::{new_id, now};

use super::{
    dto::TaskReq,
    entity::{ActiveModel, Column, Entity, Model},
};

fn of_user(user_id: &str) -> Select<Entity> {
    Entity::find().filter(Column::UserId.eq(user_id))
}

/// 某人的全部任务，按创建顺序。
pub async fn list(db: &impl ConnectionTrait, user_id: &str) -> Result<Vec<Model>, DbErr> {
    of_user(user_id).order_by_asc(Column::CreatedAt).all(db).await
}

/// 所有人启用中的任务。
pub async fn enabled(db: &impl ConnectionTrait) -> Result<Vec<Model>, DbErr> {
    Entity::find().filter(Column::Enabled.eq(true)).all(db).await
}

pub async fn get(db: &impl ConnectionTrait, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id).one(db).await
}

/// 某人名下按 id 取一个；不存在或不是他的回 `None`。
pub async fn find(db: &impl ConnectionTrait, user_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    of_user(user_id).filter(Column::Id.eq(id)).one(db).await
}

/// 新建，从现在起算提醒。
pub async fn insert(db: &impl ConnectionTrait, user_id: &str, req: TaskReq) -> Result<Model, DbErr> {
    let ts = now();
    ActiveModel {
        id: Set(new_id()),
        user_id: Set(user_id.to_string()),
        config: Set(req.config),
        enabled: Set(req.enabled),
        handled_until: Set(ts),
        created_at: Set(ts),
    }
    .insert(db)
    .await
}

/// 整份覆盖设置，从现在起重新算提醒；不存在或不是他的回 `None`。
pub async fn update(db: &impl ConnectionTrait, user_id: &str, id: &str, req: TaskReq) -> Result<Option<Model>, DbErr> {
    let Some(m) = find(db, user_id, id).await? else {
        return Ok(None);
    };
    let mut am: ActiveModel = m.into();
    am.config = Set(req.config);
    am.enabled = Set(req.enabled);
    am.handled_until = Set(now());
    am.update(db).await.map(Some)
}

/// 记下已处理到的时刻。
pub async fn set_handled(db: &impl ConnectionTrait, id: &str, until: i64) -> Result<(), DbErr> {
    let am = ActiveModel { id: Unchanged(id.to_string()), handled_until: Set(until), ..Default::default() };
    am.update(db).await?;
    Ok(())
}

/// 删除，回是否删到了；它的提醒由外键级联删除。
pub async fn delete(db: &impl ConnectionTrait, user_id: &str, id: &str) -> Result<bool, DbErr> {
    let res = Entity::delete_many().filter(Column::UserId.eq(user_id)).filter(Column::Id.eq(id)).exec(db).await?;
    Ok(res.rows_affected > 0)
}

/// 删掉某人的全部任务。
pub async fn delete_by_user(db: &impl ConnectionTrait, user_id: &str) -> Result<(), DbErr> {
    Entity::delete_many().filter(Column::UserId.eq(user_id)).exec(db).await?;
    Ok(())
}
