//! Telegram Bot，文档：https://core.telegram.org/bots/api#sendmessage

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::core::util::escape_html;

use super::{CONFIRM, Field, Form, Message, Provider, base, deliver};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Telegram {
    token: String,
    chat_id: String,
    /// 留空用官方地址，也可以填自建的反代地址。
    api: String,
    /// 开了话题的群里的话题。
    thread_id: Option<i64>,
    /// 收到时不响铃。
    silent: bool,
}

impl Provider for Telegram {
    const FORM: Form = Form {
        name: "Telegram",
        note: "确认链接显示为按钮；Telegram 不收的链接（如内网地址）改附在正文里",
        fields: &[
            Field::text("token", "Bot Token"),
            Field::text("chat_id", "Chat ID"),
            Field::text("api", "API 地址").optional().placeholder("https://api.telegram.org").hint("国内可填自建的反代地址"),
        ],
        style: &[
            Field::number("thread_id", "话题 ID", 1, None).optional().hint("发到开了话题的群里的某个话题"),
            Field::checkbox("silent", "静默发送：收到时不响铃"),
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let url = format!("{}/bot{}/sendMessage", base(&self.api, "https://api.telegram.org"), self.token);
        let post = |payload: &Value| deliver(http.post(&url).json(payload), |r| r["ok"] == true);
        let mut payload =
            json!({ "chat_id": self.chat_id, "text": html(msg), "parse_mode": "HTML", "disable_notification": self.silent });
        if let Some(id) = self.thread_id {
            payload["message_thread_id"] = id.into();
        }
        let Some(link) = &msg.link else {
            return post(&payload).await;
        };
        let mut with_button = payload.clone();
        with_button["reply_markup"] = json!({ "inline_keyboard": [[{ "text": CONFIRM, "url": link }]] });
        match post(&with_button).await {
            // 内网地址等 Telegram 不收的按钮链接，改成正文里附链接。
            Err(e) if e.contains("BUTTON_URL_INVALID") => {
                payload["text"] = format!("{}\n确认：{}", html(msg), escape_html(link)).into();
                post(&payload).await
            }
            res => res,
        }
    }
}

/// HTML 正文：标题加粗。
fn html(msg: &Message) -> String {
    format!("<b>{}</b>\n{}", escape_html(&msg.title), escape_html(&msg.body()))
}
