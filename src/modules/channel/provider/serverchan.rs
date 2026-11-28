//! Server酱 Turbo 与 Server酱³，按 SendKey 自动区分。文档：https://sct.ftqq.com/sendkey 、https://sc3.ft07.com/doc

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Field, Form, Message, Provider, deliver, set};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Serverchan {
    key: String,
    /// Turbo 的消息通道编号，`|` 分隔。
    channel: String,
    /// Server酱³ 的标签，`|` 分隔。
    tags: String,
}

impl Provider for Serverchan {
    const FORM: Form = Form {
        name: "Server酱",
        note: "正文按 Markdown 排版，确认链接可点",
        fields: &[Field::text("key", "SendKey").hint("Turbo 版（SCT 开头）和 Server酱³（sctp 开头）都可以")],
        style: &[
            Field::text("channel", "消息通道")
                .optional()
                .placeholder("9|66")
                .hint("Turbo 版：通道编号，多个用 | 分隔；留空用 Server酱 后台的设置"),
            Field::text("tags", "标签").optional().placeholder("提醒|生活").hint("Server酱³：多个用 | 分隔"),
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let url = match sc3_uid(&self.key) {
            Some(uid) => format!("https://{uid}.push.ft07.com/send/{}.send", self.key),
            None => format!("https://sctapi.ftqq.com/{}.send", self.key),
        };
        // short 是消息卡片上的摘要，最长 64 字。
        let short: String = msg.body().chars().take(64).collect();
        let mut payload = json!({ "title": msg.title, "desp": msg.markdown_with_link(), "short": short });
        set(&mut payload, "channel", &self.channel);
        set(&mut payload, "tags", &self.tags);
        deliver(http.post(url).json(&payload), |r| r["code"] == 0).await
    }
}

/// Server酱³ 的 SendKey 形如 `sctp{uid}t…`，推送地址里要用到 uid。
fn sc3_uid(key: &str) -> Option<&str> {
    let (uid, _) = key.strip_prefix("sctp")?.split_once('t')?;
    (!uid.is_empty() && uid.bytes().all(|b| b.is_ascii_digit())).then_some(uid)
}
