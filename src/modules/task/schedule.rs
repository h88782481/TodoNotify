//! 提醒规则：哪些日子（[`Dates`]）× 当天哪几个时刻，再按日历筛一道（[`DayFilter`]）。
//!
//! 纯计算，不碰 IO：给定时刻和日历，算出严格晚于它的下一次提醒。调度引擎、任务列表与预览共用。

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::modules::calendar::Calendar;

/// 周期最长天数。
const MAX_CYCLE: u32 = 3650;
/// 往后最多找多少天：盖得住最长的周期，也盖得住 2 月 29 日这种最多隔 8 年才有一次的日子。
const HORIZON: Days = Days::new(MAX_CYCLE as u64 + 10);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Schedule {
    pub dates: Dates,
    /// 当天的提醒时刻，如 `09:00`。
    pub times: Vec<NaiveTime>,
    pub filter: DayFilter,
}

/// 哪些日子提醒。日、周几、周期内第几天都从 1 数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Dates {
    /// 周期循环：从 `start` 起每 `length` 天为一个周期，提醒每个周期里的第 `days` 天。
    Cycle { start: NaiveDate, length: u32, days: Vec<u32> },
    /// 日程：指定的日期。
    Once { dates: Vec<NaiveDate> },
    /// 每月的这几号；当月没有这一天（如 2 月 31 日）就不提醒。
    Monthly { days: Vec<u32> },
    /// 每年的这几天 `(月, 日)`；2 月 29 日只在闰年提醒。
    Yearly {
        // 说明里按定长数组写：元组的 Schema 没有 `items`，VS Code、OpenAI 会拒收。
        #[schemars(with = "Vec<[u32; 2]>")]
        days: Vec<(u32, u32)>,
    },
    /// 每周的这几天，1 为周一、7 为周日。
    Weekly { days: Vec<u32> },
    /// 每天。
    Daily,
}

/// 按日历再筛一道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DayFilter {
    All,
    /// 工作日，含调休上班的周末。
    Workday,
    /// 休息日：周末与法定节假日，调休上班的除外。
    Restday,
    /// 法定节假日。
    Holiday,
}

impl Schedule {
    /// 严格晚于 `after` 的下一次提醒；往后再没有就是 `None`。
    pub fn next_after(&self, after: i64, cal: &Calendar) -> Option<i64> {
        self.dates
            .days_from(cal.date_of(after))
            .filter(|day| self.filter.allows(*day, cal))
            .flat_map(|day| self.times.iter().filter_map(move |t| cal.timestamp(day.and_time(*t))))
            .find(|at| *at > after)
    }

    /// 从 `at` 这次往后、不晚于 `until` 的最后一次：停机期间错过的几次合并成一次时用。
    pub fn last_until(&self, mut at: i64, until: i64, cal: &Calendar) -> i64 {
        while let Some(next) = self.next_after(at, cal).filter(|next| *next <= until) {
            at = next;
        }
        at
    }

    /// 校验并规范化：各列表排序去重，不能为空也不能越界。
    pub fn normalize(mut self) -> Result<Self, String> {
        tidy(&mut self.times, "提醒时刻", |_| true)?;
        match &mut self.dates {
            Dates::Cycle { length, days, .. } => {
                let length = *length;
                if !(1..=MAX_CYCLE).contains(&length) {
                    return Err(format!("周期天数须在 1～{MAX_CYCLE} 之间"));
                }
                tidy(days, "周期内的提醒日", |d| (1..=length).contains(&d))?;
            }
            Dates::Once { dates } => tidy(dates, "提醒日期", |_| true)?,
            Dates::Monthly { days } => tidy(days, "每月的提醒日", |d| (1..=31).contains(&d))?,
            Dates::Yearly { days } => tidy(days, "每年的提醒日", |(m, d)| NaiveDate::from_ymd_opt(2000, m, d).is_some())?,
            Dates::Weekly { days } => tidy(days, "每周的提醒日", |d| (1..=7).contains(&d))?,
            Dates::Daily => {}
        }
        Ok(self)
    }
}

impl Dates {
    /// 从 `from`（含）起逐日给出命中的日子：周期从起始日开始；日程找到最后一个日期为止，其余最多往后找 `HORIZON`。
    fn days_from(&self, from: NaiveDate) -> impl Iterator<Item = NaiveDate> + '_ {
        let first = match self {
            Dates::Cycle { start, .. } => from.max(*start),
            _ => from,
        };
        let last = match self {
            Dates::Once { dates } => dates.last().copied().unwrap_or(first),
            _ => first.checked_add_days(HORIZON).unwrap_or(NaiveDate::MAX),
        };
        first.iter_days().take_while(move |day| *day <= last).filter(move |day| self.matches(*day))
    }

    fn matches(&self, day: NaiveDate) -> bool {
        match self {
            Dates::Cycle { start, length, days } => {
                let nth = (day - *start).num_days().rem_euclid(i64::from(*length)) + 1;
                days.binary_search(&(nth as u32)).is_ok()
            }
            Dates::Once { dates } => dates.binary_search(&day).is_ok(),
            Dates::Monthly { days } => days.binary_search(&day.day()).is_ok(),
            Dates::Yearly { days } => days.binary_search(&(day.month(), day.day())).is_ok(),
            Dates::Weekly { days } => days.binary_search(&day.weekday().number_from_monday()).is_ok(),
            Dates::Daily => true,
        }
    }
}

impl DayFilter {
    fn allows(self, day: NaiveDate, cal: &Calendar) -> bool {
        match self {
            DayFilter::All => true,
            DayFilter::Workday => cal.is_workday(day),
            DayFilter::Restday => !cal.is_workday(day),
            DayFilter::Holiday => cal.is_holiday(day),
        }
    }
}

/// 排序去重；为空或有越界项就报错。
fn tidy<T: Ord + Copy>(list: &mut Vec<T>, what: &str, valid: impl Fn(T) -> bool) -> Result<(), String> {
    list.sort_unstable();
    list.dedup();
    if list.is_empty() {
        return Err(format!("{what}至少要有一个"));
    }
    if !list.iter().all(|x| valid(*x)) {
        return Err(format!("{what}超出范围"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDateTime;

    use super::*;
    use crate::modules::calendar::Holiday;

    /// 2026 年元旦：1 月 1 日至 3 日放假，1 月 4 日（周日）调休上班。
    fn calendar() -> Calendar {
        let day = |date: &str, off| Holiday { date: date.parse().unwrap(), name: "元旦".into(), off };
        let days = [day("2026-01-01", true), day("2026-01-02", true), day("2026-01-03", true), day("2026-01-04", false)];
        Calendar::new(chrono_tz::Asia::Shanghai, days)
    }

    fn at(cal: &Calendar, s: &str) -> i64 {
        cal.timestamp(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()).unwrap()
    }

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn time(s: &str) -> NaiveTime {
        s.parse().unwrap()
    }

    fn at_nine(dates: Dates, filter: DayFilter) -> Schedule {
        Schedule { dates, times: vec![time("09:00")], filter }
    }

    /// `from` 之后依次 `n` 次提醒的本地时间。
    fn upcoming(schedule: Schedule, from: &str, n: usize) -> Vec<String> {
        let cal = calendar();
        let s = schedule.normalize().unwrap();
        std::iter::successors(s.next_after(at(&cal, from), &cal), |t| s.next_after(*t, &cal))
            .take(n)
            .map(|t| cal.format(t))
            .collect()
    }

    #[test]
    fn cycle_repeats_chosen_days() {
        // 7 天一周期，选第 1、2、5 天；起始日 2026-11-02 是周一。
        let s = at_nine(Dates::Cycle { start: date("2026-11-02"), length: 7, days: vec![5, 1, 2] }, DayFilter::All);
        let got = upcoming(s, "2026-10-01 00:00", 4);
        assert_eq!(got, ["2026-11-02 09:00", "2026-11-03 09:00", "2026-11-06 09:00", "2026-11-09 09:00"]);
    }

    #[test]
    fn cycle_with_ranges() {
        // 30 天一周期，选第 1-19、23-25 天。
        let days = (1..=19).chain(23..=25).collect();
        let s = at_nine(Dates::Cycle { start: date("2026-11-01"), length: 30, days }, DayFilter::All);
        let got = upcoming(s, "2026-11-19 10:00", 4);
        assert_eq!(got, ["2026-11-23 09:00", "2026-11-24 09:00", "2026-11-25 09:00", "2026-12-01 09:00"]);
    }

    #[test]
    fn once_reaches_far_dates_and_stops_after_last() {
        let dates = vec![date("2040-01-01"), date("2026-12-25"), date("2026-11-30"), date("2026-11-01")];
        let got = upcoming(at_nine(Dates::Once { dates }, DayFilter::All), "2026-11-27 12:00", 4);
        assert_eq!(got, ["2026-11-30 09:00", "2026-12-25 09:00", "2040-01-01 09:00"]);
    }

    #[test]
    fn monthly_skips_months_without_the_day() {
        let got = upcoming(at_nine(Dates::Monthly { days: vec![31] }, DayFilter::All), "2026-01-01 00:00", 3);
        assert_eq!(got, ["2026-01-31 09:00", "2026-03-31 09:00", "2026-05-31 09:00"]);
    }

    #[test]
    fn yearly_leap_day_only_in_leap_years() {
        let got = upcoming(at_nine(Dates::Yearly { days: vec![(2, 29)] }, DayFilter::All), "2026-01-01 00:00", 2);
        assert_eq!(got, ["2028-02-29 09:00", "2032-02-29 09:00"]);
    }

    #[test]
    fn filters_follow_holidays_and_adjusted_workdays() {
        let workdays = upcoming(at_nine(Dates::Daily, DayFilter::Workday), "2025-12-31 00:00", 3);
        assert_eq!(workdays, ["2025-12-31 09:00", "2026-01-04 09:00", "2026-01-05 09:00"]);
        let holidays = upcoming(at_nine(Dates::Daily, DayFilter::Holiday), "2025-12-31 00:00", 3);
        assert_eq!(holidays, ["2026-01-01 09:00", "2026-01-02 09:00", "2026-01-03 09:00"]);
        // 1 月 4 日周日调休上班，下一个休息日是 10 日周六。
        let restdays = upcoming(at_nine(Dates::Daily, DayFilter::Restday), "2026-01-03 10:00", 2);
        assert_eq!(restdays, ["2026-01-10 09:00", "2026-01-11 09:00"]);
    }

    #[test]
    fn next_is_strictly_after_and_missed_ones_merge() {
        let cal = calendar();
        let s = Schedule { dates: Dates::Daily, times: vec![time("18:00"), time("09:00")], filter: DayFilter::All };
        let s = s.normalize().unwrap();
        assert_eq!(s.next_after(at(&cal, "2026-11-27 09:00"), &cal), Some(at(&cal, "2026-11-27 18:00")));
        let last = s.last_until(at(&cal, "2026-11-25 09:00"), at(&cal, "2026-11-27 12:00"), &cal);
        assert_eq!(last, at(&cal, "2026-11-27 09:00"));
    }

    #[test]
    fn normalize_rejects_out_of_range() {
        let s = at_nine(Dates::Cycle { start: date("2026-11-01"), length: 7, days: vec![8] }, DayFilter::All);
        assert!(s.normalize().is_err());
        assert!(at_nine(Dates::Yearly { days: vec![(2, 30)] }, DayFilter::All).normalize().is_err());
        assert!(at_nine(Dates::Monthly { days: vec![] }, DayFilter::All).normalize().is_err());
    }
}
