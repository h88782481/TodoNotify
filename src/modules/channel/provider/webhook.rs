//! 通用 Webhook：把通知 POST 到任意地址。

use std::collections::BTreeMap;

use reqwest::{Client, header::CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Field, Form, Message, Provider, deliver};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Webhook {
    url: String,
    headers: BTreeMap<String, String>,
    /// 请求体模板，留空发 `{"title", "body", "link"}`。
    body: String,
}

impl Provider for Webhook {
    const FORM: Form = Form {
        name: "Webhook",
        note: "",
        fields: &[
            Field::text("url", "地址").hint("以 POST 发送"),
            Field::headers("headers", "请求头").optional().placeholder("Authorization: Bearer …").hint("每行一个"),
            Field::multiline("body", "请求体模板").optional().placeholder(r#"{"text": "{title}\n{body}\n{link}"}"#).hint(
                r#"{title}、{body}、{link}（确认链接，没开时为空）会换成 JSON 转义后的内容；留空发送 {"title": …, "body": …, "link": …}"#,
            ),
        ],
        style: &[],
    };

    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
        let body = msg.body();
        let payload = if self.body.is_empty() {
            json!({ "title": msg.title, "body": body, "link": msg.link }).to_string()
        } else {
            let link = msg.link.as_deref().unwrap_or_default();
            self.body
                .replace("{title}", &escape_json(&msg.title))
                .replace("{body}", &escape_json(&body))
                .replace("{link}", &escape_json(link))
        };
        let mut req = http.post(&self.url).body(payload);
        if !self.headers.keys().any(|k| k.eq_ignore_ascii_case("content-type")) {
            req = req.header(CONTENT_TYPE, "application/json");
        }
        for (k, v) in &self.headers {
            req = req.header(k, v);
        }
        deliver(req, |_| true).await
    }
}

/// 转义成 JSON 字符串的内容（不含两边引号），用来填模板。
fn escape_json(s: &str) -> String {
    let quoted = Value::from(s).to_string();
    quoted[1..quoted.len() - 1].to_string()
}
