//! Gotify，文档：https://gotify.net/docs/msgextras

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Field, Form, Message, Provider, deliver};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gotify {
    server: String,
    /// 应用令牌。
    token: String,
    priority: Priority,
}

/// 优先级，按 Android 客户端的四档取值：≤0 最低，1-3 低，4-7 默认，≥8 高。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Priority {
    Min = 0,
    Low = 2,
    Default = 5,
    High = 8,
}

impl Provider for Gotify {
    const FORM: Form = Form {
        name: "Gotify",
        note: "正文按 Markdown 排版，点通知打开确认页",
        fields: &[
            Field::text("server", "服务器").placeholder("https://gotify.example.com"),
            Field::text("token", "应用 Token"),
        ],
        style: &[Field::select(
            "priority",
            "优先级",
            &[("default", "默认：响铃"), ("high", "高：响铃并弹出横幅"), ("low", "低：不响铃"), ("min", "最低：静默收起")],
        )
        .hint("按 Gotify Android 客户端的表现")],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let mut extras = json!({ "client::display": { "contentType": "text/markdown" } });
        if let Some(link) = &msg.link {
            extras["client::notification"] = json!({ "click": { "url": link } });
        }
        let payload =
            json!({ "title": msg.title, "message": msg.markdown_with_link(), "priority": self.priority as u8, "extras": extras });
        let req = http.post(format!("{}/message", self.server.trim_end_matches('/'))).header("X-Gotify-Key", &self.token);
        deliver(req.json(&payload), |_| true).await
    }
}
