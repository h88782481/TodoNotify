//! 钉钉群机器人，文档：https://open.dingtalk.com/document/orgapp/custom-bot-send-message-type

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{AT_ALL, CARD_HINT, CONFIRM, Field, Form, Format, MOBILES, Message, Provider, deliver, list, sign};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dingtalk {
    url: String,
    /// 加签密钥，留空不加签。
    secret: String,
    format: Format,
    /// 要 @ 的手机号，逗号分隔。
    mobiles: String,
    at_all: bool,
}

impl Provider for Dingtalk {
    const FORM: Form = Form {
        name: "钉钉",
        note: "",
        fields: &[
            Field::text("url", "机器人 Webhook 地址").placeholder("https://oapi.dingtalk.com/robot/send?access_token=…"),
            Field::text("secret", "加签密钥").optional().placeholder("SEC…"),
        ],
        style: &[Field::select("format", "消息格式", &[("text", "文本"), ("card", "ActionCard 卡片")]).hint(CARD_HINT), MOBILES, AT_ALL],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let mut req = http.post(&self.url);
        if !self.secret.is_empty() {
            let ts = chrono::Utc::now().timestamp_millis().to_string();
            let signature = sign(&self.secret, &format!("{ts}\n{}", self.secret));
            req = req.query(&[("timestamp", ts), ("sign", signature)]);
        }
        let markdown = || format!("### {}\n\n{}", msg.title, msg.markdown());
        let payload = match (self.format, &msg.link) {
            (Format::Card, Some(link)) => json!({ "msgtype": "actionCard", "actionCard": {
                "title": msg.title, "text": markdown(), "singleTitle": CONFIRM, "singleURL": link,
            }}),
            (Format::Card, None) => json!({ "msgtype": "markdown", "markdown": { "title": msg.title, "text": markdown() } }),
            (Format::Text, _) => {
                // 被 @ 的手机号也要写进正文，才会显示成 @。
                let at: Vec<&str> = list(&self.mobiles).collect();
                let content = at.iter().fold(msg.plain(), |text, m| format!("{text} @{m}"));
                json!({ "msgtype": "text", "text": { "content": content }, "at": { "atMobiles": at, "isAtAll": self.at_all } })
            }
        };
        deliver(req.json(&payload), |r| r["errcode"] == 0).await
    }
}
