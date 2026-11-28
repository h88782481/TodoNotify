//! 节假日同步：启动时和之后每天从 holiday-cn 拉今明两年，存库后换上新日历。

use std::time::Duration;

use chrono::Datelike;
use chrono_tz::Tz;
use reqwest::StatusCode;
use sea_orm::{ConnectionTrait, DbErr};
use serde::Deserialize;

use crate::core::{
    state::AppState,
    util::{error_chain, now},
};

use super::{Calendar, Holiday, repository};

/// 同步成功后隔多久再同步。
const INTERVAL: Duration = Duration::from_secs(24 * 3600);
/// 同步失败后隔多久重试。
const RETRY: Duration = Duration::from_secs(3600);

/// 用库里已有的数据建日历。
pub async fn load(db: &impl ConnectionTrait, tz: Tz) -> Result<Calendar, DbErr> {
    let years = repository::all(db).await?;
    Ok(Calendar::new(tz, years.into_iter().flat_map(|y| y.days.0)))
}

/// 后台每天同步一次，失败了隔一小时重试。
pub fn spawn(st: AppState) {
    tokio::spawn(async move {
        loop {
            let wait = match sync(&st).await {
                Ok(()) => INTERVAL,
                Err(e) => {
                    tracing::warn!("同步节假日失败，一小时后重试：{e}");
                    RETRY
                }
            };
            tokio::time::sleep(wait).await;
        }
    });
}

/// 拉取今明两年；源里还没有的年份跳过，某年失败不影响另一年入库。
async fn sync(st: &AppState) -> Result<(), String> {
    let year = st.calendar().date_of(now()).year();
    let mut errors = Vec::new();
    for y in year..=year + 1 {
        match fetch(st, y).await {
            Ok(Some(days)) => repository::save(&st.db, y, days).await.map_err(|e| e.to_string())?,
            Ok(None) => {}
            Err(e) => errors.push(format!("{y} 年：{}", error_chain(&e))),
        }
    }
    st.set_calendar(load(&st.db, st.cfg.tz).await.map_err(|e| e.to_string())?);
    if errors.is_empty() { Ok(()) } else { Err(errors.join("；")) }
}

#[derive(Deserialize)]
struct YearFile {
    days: Vec<Holiday>,
}

/// 下载一年的数据；源里没有这一年回 `None`。
async fn fetch(st: &AppState, year: i32) -> Result<Option<Vec<Holiday>>, reqwest::Error> {
    let url = st.cfg.holiday_url.replace("{year}", &year.to_string());
    let resp = st.http.get(url).send().await?;
    if resp.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(resp.error_for_status()?.json::<YearFile>().await?.days))
}
