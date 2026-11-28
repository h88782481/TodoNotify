//! 运行配置，全部来自环境变量。

use std::path::PathBuf;

use chrono_tz::Tz;

use crate::core::util::{KEY_RULE, valid_key};

pub struct Config {
    /// 监听地址，`BIND_ADDR`，默认 `0.0.0.0:8080`。
    pub bind_addr: String,
    /// 数据目录，`DATA_DIR`，默认 `data`，库文件为其中的 `data.db`。
    pub data_dir: PathBuf,
    /// 管理员密钥，`ADMIN_KEY`，必填：用它登录可以创建、删除其他密钥。
    pub admin_key: String,
    /// 提醒规则按这个时区算，`TZ`，默认 `Asia/Shanghai`。
    pub tz: Tz,
    /// 节假日数据地址模板，`HOLIDAY_URL`，`{year}` 换成年份；格式同 holiday-cn。
    pub holiday_url: String,
    /// 对外访问地址，`PUBLIC_URL`，和反代的地址一致，如 `https://todo.example.com`，不带末尾的 `/`。
    /// 确认链接以它开头；不设就附不了链接。
    pub public_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let admin_key = env("ADMIN_KEY").ok_or("必须设置 ADMIN_KEY")?;
        if !valid_key(&admin_key) {
            return Err(format!("ADMIN_KEY 不符合要求：{KEY_RULE}"));
        }
        let tz = env("TZ").unwrap_or_else(|| "Asia/Shanghai".into());
        let public_url = env("PUBLIC_URL").map(|u| u.trim_end_matches('/').to_string());
        if let Some(u) = &public_url
            && !reqwest::Url::parse(u).is_ok_and(|p| matches!(p.scheme(), "http" | "https") && p.has_host())
        {
            return Err(format!("PUBLIC_URL 要是 http:// 或 https:// 开头的地址：{u}"));
        }
        Ok(Self {
            bind_addr: env("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data_dir: env("DATA_DIR").unwrap_or_else(|| "data".into()).into(),
            admin_key,
            tz: tz.parse().map_err(|_| format!("TZ 不是有效的时区名：{tz}"))?,
            holiday_url: env("HOLIDAY_URL")
                .unwrap_or_else(|| "https://cdn.jsdelivr.net/gh/NateScarlet/holiday-cn@master/{year}.json".into()),
            public_url,
        })
    }
}

/// 读环境变量，空白视为未设置。
fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
