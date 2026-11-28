//! 飞书 / Lark 群机器人，文档：https://open.feishu.cn/document/client-docs/bot-v3/add-custom-bot

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AT_ALL, CONFIRM, Field, Form, Format, Message, Provider, deliver, sign};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feishu {
    url: String,
    /// 签名校验密钥，留空不签名。
    secret: String,
    format: Format,
    color: Color,
    at_all: bool,
}

/// 卡片标题栏的颜色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Color {
    Blue,
    Wathet,
    Turquoise,
    Green,
    Yellow,
    Orange,
    Red,
    Carmine,
    Violet,
    Purple,
    Indigo,
    Grey,
}

impl Provider for Feishu {
    const FORM: Form = Form {
        name: "飞书",
        note: "",
        fields: &[
            Field::text("url", "机器人 Webhook 地址").placeholder("https://open.feishu.cn/open-apis/bot/v2/hook/…"),
            Field::text("secret", "签名校验密钥").optional(),
        ],
        style: &[
            Field::select("format", "消息格式", &[("text", "文本"), ("card", "消息卡片")]).hint("卡片有确认链接时带「确认已处理」按钮"),
            Field::select(
                "color",
                "卡片标题颜色",
                &[
                    ("blue", "蓝"),
                    ("wathet", "浅蓝"),
                    ("turquoise", "青"),
                    ("green", "绿"),
                    ("yellow", "黄"),
                    ("orange", "橙"),
                    ("red", "红"),
                    ("carmine", "洋红"),
                    ("violet", "紫罗兰"),
                    ("purple", "紫"),
                    ("indigo", "靛青"),
                    ("grey", "灰"),
                ],
            ),
            AT_ALL,
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let mut payload = match self.format {
            Format::Text => {
                let at = if self.at_all { "\n<at user_id=\"all\">所有人</at>" } else { "" };
                json!({ "msg_type": "text", "content": { "text": msg.plain() + at } })
            }
            Format::Card => card(msg, self.color, self.at_all),
        };
        if !self.secret.is_empty() {
            let ts = chrono::Utc::now().timestamp().to_string();
            payload["sign"] = sign(&format!("{ts}\n{}", self.secret), "").into();
            payload["timestamp"] = ts.into();
        }
        deliver(http.post(&self.url).json(&payload), |r| r["code"] == 0).await
    }
}

/// 消息卡片（JSON 2.0）：标题栏带颜色，有确认链接时加一个按钮。
fn card(msg: &Message, color: Color, at_all: bool) -> Value {
    let mut text = msg.markdown();
    if at_all {
        text += "\n\n<at id=all></at>";
    }
    let mut elements = vec![json!({ "tag": "markdown", "content": text })];
    if let Some(link) = &msg.link {
        elements.push(json!({
            "tag": "button",
            "text": { "tag": "plain_text", "content": CONFIRM },
            "type": "primary",
            "behaviors": [{ "type": "open_url", "default_url": link }],
        }));
    }
    json!({ "msg_type": "interactive", "card": {
        "schema": "2.0",
        "header": { "title": { "tag": "plain_text", "content": msg.title }, "template": color },
        "body": { "elements": elements },
    }})
}
