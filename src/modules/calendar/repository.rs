//! 节假日数据的存取。

use sea_orm::{ActiveValue::Set, ConnectionTrait, DbErr, EntityTrait, QueryOrder, sea_query::OnConflict};

use crate::core::util::now;

use super::{
    Holiday,
    entity::{ActiveModel, Column, Entity, Holidays, Model},
};

/// 全部年份，按年排序。
pub async fn all(db: &impl ConnectionTrait) -> Result<Vec<Model>, DbErr> {
    Entity::find().order_by_asc(Column::Year).all(db).await
}

/// 写入一年的数据，已有就覆盖。
pub async fn save(db: &impl ConnectionTrait, year: i32, days: Vec<Holiday>) -> Result<(), DbErr> {
    let am = ActiveModel { year: Set(year), days: Set(Holidays(days)), synced_at: Set(now()) };
    Entity::insert(am)
        .on_conflict(OnConflict::column(Column::Year).update_columns([Column::Days, Column::SyncedAt]).to_owned())
        .exec_without_returning(db)
        .await?;
    Ok(())
}
