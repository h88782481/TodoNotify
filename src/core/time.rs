//! 接口里的时间：一律给服务器时区的 RFC 3339，如 `2026-11-28T09:30:00+08:00`。
//!
//! 库里存 Unix 秒，出接口时在这里转。客户端截前 16 位就是要显示的时间，不用自己按时区换算
//! （安卓小程序没有 `Intl`，换算不了）。

use std::sync::OnceLock;

use chrono::{DateTime, SecondsFormat};
use chrono_tz::Tz;
use serde::Serializer;

static TZ: OnceLock<Tz> = OnceLock::new();

/// 启动时按配置设一次。
pub fn init(tz: Tz) {
    let _ = TZ.set(tz);
}

/// Unix 秒转成服务器时区的 RFC 3339。
pub fn format(ts: i64) -> String {
    let tz = TZ.get().copied().unwrap_or(Tz::UTC);
    DateTime::from_timestamp(ts, 0).unwrap_or_default().with_timezone(&tz).to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// 字段标 `#[serde(with = "crate::core::time")]` 时用。
pub fn serialize<S: Serializer>(ts: &i64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format(*ts))
}

/// 可空的时间，字段标 `#[serde(with = "crate::core::time::option")]` 时用。
pub mod option {
    use serde::Serializer;

    pub fn serialize<S: Serializer>(ts: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
        match ts {
            Some(ts) => s.serialize_some(&super::format(*ts)),
            None => s.serialize_none(),
        }
    }
}
