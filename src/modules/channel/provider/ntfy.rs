//! ntfy，文档：https://docs.ntfy.sh/publish/

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{CONFIRM, Field, Form, Message, Provider, base, deliver, list, set};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ntfy {
    /// 留空用 ntfy.sh。
    server: String,
    topic: String,
    /// 访问令牌，留空不鉴权。
    token: String,
    priority: Priority,
    /// 逗号分隔，对得上 emoji 短码的显示成 emoji。
    tags: String,
    icon: String,
}

/// 优先级，即 ntfy 的 1-5 级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Priority {
    Min = 1,
    Low,
    Default,
    High,
    Max,
}

impl Provider for Ntfy {
    const FORM: Form = Form {
        name: "ntfy",
        note: "点通知打开确认页，点「确认已处理」直接确认；同一条提醒重发时替换掉上一条",
        fields: &[
            Field::text("topic", "Topic"),
            Field::text("server", "服务器").optional().placeholder("https://ntfy.sh"),
            Field::text("token", "访问令牌").optional(),
        ],
        style: &[
            Field::select(
                "priority",
                "优先级",
                &[
                    ("default", "默认：短振动、提示音"),
                    ("max", "紧急：持续长振动、弹出横幅"),
                    ("high", "高：长振动、弹出横幅"),
                    ("low", "低：不响不振，下拉才看到"),
                    ("min", "最低：收进「其他通知」"),
                ],
            ),
            Field::text("tags", "标签").optional().placeholder("alarm_clock, warning").hint("逗号分隔，是 emoji 短码的显示成 emoji"),
            Field::text("icon", "图标地址").optional().placeholder("https://…").hint("JPEG 或 PNG，Android 上显示"),
        ],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let mut payload = json!({
            "topic": self.topic, "title": msg.title, "message": msg.body(),
            "priority": self.priority as u8, "tags": list(&self.tags).collect::<Vec<_>>(),
        });
        set(&mut payload, "icon", &self.icon);
        set(&mut payload, "sequence_id", msg.id.as_deref().unwrap_or_default());
        if let Some(link) = &msg.link {
            // 点通知打开确认页；点按钮直接确认，成功后清掉通知。
            payload["click"] = link.as_str().into();
            payload["actions"] = json!([{ "action": "http", "label": CONFIRM, "url": link, "clear": true }]);
        }
        let mut req = http.post(base(&self.server, "https://ntfy.sh")).json(&payload);
        if !self.token.is_empty() {
            req = req.bearer_auth(&self.token);
        }
        deliver(req, |_| true).await
    }
}
