//! 企业微信群机器人，文档：https://developer.work.weixin.qq.com/document/path/91770

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AT_ALL, CARD_HINT, CONFIRM, Field, Form, Format, MOBILES, Message, Provider, deliver, list, set};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wecom {
    url: String,
    format: Format,
    /// 要 @ 的手机号，逗号分隔。
    mobiles: String,
    at_all: bool,
}

impl Provider for Wecom {
    const FORM: Form = Form {
        name: "企业微信",
        note: "",
        fields: &[Field::text("url", "机器人 Webhook 地址").placeholder("https://qyapi.weixin.qq.com/cgi-bin/webhook/send?key=…")],
        style: &[Field::select("format", "消息格式", &[("text", "文本"), ("card", "模板卡片")]).hint(CARD_HINT), MOBILES, AT_ALL],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let payload = match (self.format, &msg.link) {
            (Format::Card, Some(link)) => card(msg, link),
            (Format::Card, None) => {
                json!({ "msgtype": "markdown", "markdown": { "content": format!("**{}**\n\n{}", msg.title, msg.markdown()) } })
            }
            (Format::Text, _) => {
                let mut at: Vec<&str> = list(&self.mobiles).collect();
                if self.at_all {
                    at.push("@all");
                }
                json!({ "msgtype": "text", "text": { "content": msg.plain(), "mentioned_mobile_list": at } })
            }
        };
        deliver(http.post(&self.url).json(&payload), |r| r["errcode"] == 0).await
    }
}

/// 文本通知卡片：补充信息排成键值，确认链接做成跳转按钮，整张卡片也能点。
fn card(msg: &Message, link: &str) -> Value {
    let mut card = json!({
        "card_type": "text_notice",
        "main_title": { "title": msg.title },
        "horizontal_content_list": msg.fields.iter().map(|(k, v)| json!({ "keyname": k, "value": v })).collect::<Vec<_>>(),
        "jump_list": [{ "type": 1, "url": link, "title": CONFIRM }],
        "card_action": { "type": 1, "url": link },
    });
    set(&mut card, "sub_title_text", &msg.content);
    json!({ "msgtype": "template_card", "template_card": card })
}
