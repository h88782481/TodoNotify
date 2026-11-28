//! 节假日日历：法定节假日与调休数据，判工作日、节假日，并负责本地时间与时间戳互转。

pub mod controller;
pub mod entity;
pub mod repository;
pub mod service;

use std::collections::HashMap;

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeDelta, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

/// holiday-cn 里的一天：放假，或调休上班（`off` 为 false）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: String,
    #[serde(alias = "isOffDay")]
    pub off: bool,
}

/// 某个时区下的日历。
pub struct Calendar {
    tz: Tz,
    /// 日期 → 是否放假；不在表里的按周一到周五上班算。
    days: HashMap<NaiveDate, bool>,
}

impl Calendar {
    pub fn new(tz: Tz, holidays: impl IntoIterator<Item = Holiday>) -> Self {
        Self { tz, days: holidays.into_iter().map(|h| (h.date, h.off)).collect() }
    }

    /// 工作日：调休上班的周末算，法定假日不算。
    pub fn is_workday(&self, day: NaiveDate) -> bool {
        self.days.get(&day).map_or(day.weekday().number_from_monday() <= 5, |off| !off)
    }

    /// 法定节假日，含假期里连休的周末。
    pub fn is_holiday(&self, day: NaiveDate) -> bool {
        self.days.get(&day) == Some(&true)
    }

    /// 时间戳在本地是哪一天。
    pub fn date_of(&self, ts: i64) -> NaiveDate {
        self.local(ts).date_naive()
    }

    /// 本地时间转时间戳：夏令时重叠取较早的一个，被跳过的那一小时顺延一小时。
    pub fn timestamp(&self, at: NaiveDateTime) -> Option<i64> {
        let local = |at| self.tz.from_local_datetime(&at).earliest();
        local(at).or_else(|| local(at + TimeDelta::hours(1))).map(|t| t.timestamp())
    }

    /// 格式化成本地时间 `YYYY-MM-DD HH:MM`。
    pub fn format(&self, ts: i64) -> String {
        self.local(ts).format("%Y-%m-%d %H:%M").to_string()
    }

    fn local(&self, ts: i64) -> DateTime<Tz> {
        DateTime::from_timestamp(ts, 0).unwrap_or_default().with_timezone(&self.tz)
    }
}
