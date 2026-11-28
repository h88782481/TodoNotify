//! 提醒的数据访问。

use sea_orm::{
    ActiveValue::Set,
    ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Select,
    sea_query::{Expr, SimpleExpr},
};

use crate::core::util::new_id;
use crate::modules::task;

use super::entity::{ActiveModel, Column, Entity, Model};

/// 某人任务下的提醒。
fn of_user(user_id: &str) -> Select<Entity> {
    Entity::find().inner_join(task::entity::Entity).filter(task::entity::Column::UserId.eq(user_id))
}

pub async fn get(db: &impl ConnectionTrait, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id).one(db).await
}

/// 某人的一条提醒；不存在或不是他的回 `None`。
pub async fn owned(db: &impl ConnectionTrait, user_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    of_user(user_id).filter(Column::Id.eq(id)).one(db).await
}

/// 某人最近的提醒，新的在前。
pub async fn recent(db: &impl ConnectionTrait, user_id: &str, limit: u64) -> Result<Vec<Model>, DbErr> {
    of_user(user_id).order_by_desc(Column::DueAt).limit(limit).all(db).await
}

/// 到了发送时间的提醒。
pub async fn due(db: &impl ConnectionTrait, now: i64) -> Result<Vec<Model>, DbErr> {
    Entity::find().filter(Column::NextSendAt.lte(now)).all(db).await
}

/// 最早的待发送时间。
pub async fn next_send_at(db: &impl ConnectionTrait) -> Result<Option<i64>, DbErr> {
    let first = Entity::find().filter(Column::NextSendAt.is_not_null()).order_by_asc(Column::NextSendAt).one(db).await?;
    Ok(first.and_then(|r| r.next_send_at))
}

/// 开新的一轮，马上发第一次。
pub async fn create(db: &impl ConnectionTrait, task_id: &str, due_at: i64) -> Result<(), DbErr> {
    let am = ActiveModel {
        id: Set(new_id()),
        task_id: Set(task_id.to_string()),
        due_at: Set(due_at),
        sent: Set(0),
        next_send_at: Set(Some(due_at)),
        confirmed_at: Set(None),
        error: Set(None),
    };
    Entity::insert(am).exec_without_returning(db).await?;
    Ok(())
}

/// 记下一次发送：次数、下次发送时间与失败原因。已确认的不动，免得发送途中的确认被覆盖。
pub async fn record(db: &impl ConnectionTrait, id: &str, sent: u32, next: Option<i64>, error: Option<String>) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::Sent, Expr::value(sent))
        .col_expr(Column::NextSendAt, Expr::value(next))
        .col_expr(Column::Error, Expr::value(error))
        .filter(Column::Id.eq(id))
        .filter(Column::ConfirmedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}

/// 确认：记下时间并停止重发；已确认过的不变。
pub async fn confirm(db: &impl ConnectionTrait, id: &str, now: i64) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::ConfirmedAt, Expr::value(now))
        .col_expr(Column::NextSendAt, Expr::value(Option::<i64>::None))
        .filter(Column::Id.eq(id))
        .filter(Column::ConfirmedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}

/// 结束这一轮，不再发送。
pub async fn finish(db: &impl ConnectionTrait, id: &str) -> Result<(), DbErr> {
    stop(db, Column::Id.eq(id)).await
}

/// 结束任务还在进行的提醒：新一轮开始或任务停用时调用。
pub async fn finish_task(db: &impl ConnectionTrait, task_id: &str) -> Result<(), DbErr> {
    stop(db, Column::TaskId.eq(task_id)).await
}

async fn stop(db: &impl ConnectionTrait, cond: SimpleExpr) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::NextSendAt, Expr::value(Option::<i64>::None))
        .filter(cond)
        .filter(Column::NextSendAt.is_not_null())
        .exec(db)
        .await?;
    Ok(())
}
