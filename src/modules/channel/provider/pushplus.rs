//! PushPlus，文档：https://www.pushplus.plus/doc/guide/api.html

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Field, Form, Message, Provider, deliver, set};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pushplus {
    token: String,
    channel: Channel,
    /// 渠道编码：webhook、cp、mail 等渠道在 PushPlus 里配好后的编码。
    option: String,
    /// 群组编码，即接口里的 `topic`。
    group: String,
}

/// 发送渠道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Channel {
    Wechat,
    App,
    Extension,
    Webhook,
    Clawbot,
    Cmcc,
    Qq,
    Cp,
    Mail,
    Sms,
    Voice,
}

impl Provider for Pushplus {
    const FORM: Form = Form {
        name: "PushPlus",
        note: "正文按 Markdown 排版，确认链接可点",
        fields: &[Field::text("token", "Token")],
        style: &[
            Field::select(
                "channel",
                "发送渠道",
                &[
                    ("wechat", "微信公众号"),
                    ("app", "App"),
                    ("extension", "浏览器插件、桌面程序"),
                    ("webhook", "第三方 Webhook"),
                    ("clawbot", "微信 ClawBot"),
                    ("cmcc", "新消息 ClawBot"),
                    ("qq", "QQ 机器人"),
                    ("cp", "企业微信应用"),
                    ("mail", "邮件"),
                    ("sms", "短信（收费）"),
                    ("voice", "语音（收费）"),
                ],
            ),
            Field::text("option", "渠道编码").optional().hint("Webhook、企业微信应用、邮件等渠道在 PushPlus 里配好后的编码"),
            Field::text("group", "群组编码").optional().hint("填了就发给群组里的所有人"),
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let mut payload = json!({
            "token": self.token, "title": msg.title, "content": msg.markdown_with_link(), "template": "markdown",
            "channel": self.channel,
        });
        set(&mut payload, "option", &self.option);
        set(&mut payload, "topic", &self.group);
        deliver(http.post("https://www.pushplus.plus/send").json(&payload), |r| r["code"] == 200).await
    }
}
