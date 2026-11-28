//! Bark（iOS 推送），文档：https://bark.day.app/#/tutorial

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Field, Form, Message, Provider, base, deliver, or, set};

/// 留空时的通知分组。
const GROUP: &str = "TodoNotify";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bark {
    /// 留空用官方服务。
    server: String,
    key: String,
    level: Level,
    /// 重要警告的音量，0-10，留空为 5。
    volume: Option<u8>,
    sound: String,
    /// 铃声持续响 30 秒。
    call: bool,
    group: String,
    icon: String,
}

/// 提醒级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Level {
    /// 亮屏提醒。
    Active,
    /// 时效性通知，专注模式下也提醒。
    TimeSensitive,
    /// 只进通知列表，不亮屏。
    Passive,
    /// 重要警告，静音和勿扰时也响铃。
    Critical,
}

impl Provider for Bark {
    const FORM: Form = Form {
        name: "Bark",
        note: "点通知打开确认页；同一条提醒重发时替换掉上一条",
        fields: &[
            Field::text("key", "Device Key"),
            Field::text("server", "服务器").optional().placeholder("https://api.day.app"),
        ],
        style: &[
            Field::select(
                "level",
                "提醒级别",
                &[
                    ("active", "默认：亮屏提醒"),
                    ("timeSensitive", "时效性：专注模式下也提醒"),
                    ("passive", "静默：只进通知列表"),
                    ("critical", "重要警告：静音、勿扰时也响铃"),
                ],
            )
            .hint("重要警告要先在 Bark 里授权"),
            Field::number("volume", "重要警告的音量", 0, Some(10)).optional().placeholder("5").hint("0-10，只对重要警告生效"),
            Field::text("sound", "铃声")
                .optional()
                .placeholder("minuet")
                .hint("内置铃声名如 alarm、bell、minuet，也可以用 Bark 里导入的铃声"),
            Field::checkbox("call", "持续响铃 30 秒"),
            Field::text("group", "分组").optional().placeholder(GROUP),
            Field::text("icon", "图标地址").optional().placeholder("https://…").hint("iOS 15 以上"),
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let url = format!("{}/push", base(&self.server, "https://api.day.app"));
        let mut payload = json!({
            "device_key": self.key, "title": msg.title, "body": msg.body(), "level": self.level, "group": or(&self.group, GROUP),
        });
        if let Some(volume) = self.volume {
            payload["volume"] = volume.min(10).to_string().into();
        }
        if self.call {
            payload["call"] = "1".into();
        }
        set(&mut payload, "sound", &self.sound);
        set(&mut payload, "icon", &self.icon);
        // 点通知打开确认页；同一条提醒重发时替换上一条通知。
        set(&mut payload, "url", msg.link.as_deref().unwrap_or_default());
        set(&mut payload, "id", msg.id.as_deref().unwrap_or_default());
        deliver(http.post(url).json(&payload), |r| r["code"] == 200).await
    }
}
