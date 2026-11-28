//! 全局共享状态：配置、数据库、HTTP 客户端、登录锁、调度唤醒信号与节假日日历。

use std::{
    ops::Deref,
    sync::{Arc, RwLock},
    time::Duration,
};

use sea_orm::DatabaseConnection;
use tokio::sync::{Mutex, Notify};

use crate::core::config::Config;
use crate::modules::calendar::Calendar;

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub struct Inner {
    pub cfg: Config,
    pub db: DatabaseConnection,
    /// 直连的 HTTP 客户端：拉节假日、发没设代理的通知。
    pub http: reqwest::Client,
    /// 登录逐个处理，配合密钥不对时的等待压住爆破速度。
    pub login: Mutex<()>,
    /// 唤醒调度引擎：任务、提醒或日历变了就立即重算，不必等它自己醒。
    pub wake: Notify,
    calendar: RwLock<Arc<Calendar>>,
}

impl Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(cfg: Config, db: DatabaseConnection, calendar: Calendar) -> Result<Self, reqwest::Error> {
        Ok(Self(Arc::new(Inner {
            cfg,
            db,
            http: client(None)?,
            login: Mutex::new(()),
            wake: Notify::new(),
            calendar: RwLock::new(Arc::new(calendar)),
        })))
    }

    /// 走 `proxy` 发请求的客户端；`proxy` 为空就是直连的那个。
    pub fn http_via(&self, proxy: &str) -> Result<reqwest::Client, String> {
        if proxy.is_empty() {
            return Ok(self.http.clone());
        }
        reqwest::Proxy::all(proxy).and_then(|p| client(Some(p))).map_err(|e| format!("代理不可用：{e}"))
    }

    /// 当前日历快照。
    pub fn calendar(&self) -> Arc<Calendar> {
        self.calendar.read().unwrap().clone()
    }

    /// 换上新日历并唤醒引擎。
    pub fn set_calendar(&self, calendar: Calendar) {
        *self.calendar.write().unwrap() = Arc::new(calendar);
        self.wake.notify_one();
    }
}

/// 不读 `HTTPS_PROXY` 等环境变量：代理只按渠道设置，面板上填什么就走什么。
fn client(proxy: Option<reqwest::Proxy>) -> reqwest::Result<reqwest::Client> {
    let builder = reqwest::Client::builder()
        .user_agent(concat!("TodoNotify/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15));
    match proxy {
        Some(p) => builder.proxy(p),
        None => builder.no_proxy(),
    }
    .build()
}
