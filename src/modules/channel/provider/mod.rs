//! 各渠道的实现，一个渠道一个文件：配置项、面板上的表单和发送方式都写在里面，见 [`Provider`]。
//!
//! 加渠道：新建文件实现 [`Provider`]，在下面 `mod` 一行、`channels!` 里登记一行；删渠道反过来。
//! 成败按平台自己的业务码判：企业微信、钉钉等出错时也回 HTTP 200。

mod bark;
mod dingtalk;
mod feishu;
mod form;
mod gotify;
mod message;
mod ntfy;
mod pushplus;
mod serverchan;
mod telegram;
mod webhook;
mod wecom;

use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use reqwest::{Client, RequestBuilder};
use sea_orm::FromJsonQueryResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;

use crate::core::{error::AppError, util::error_chain};

use form::{Field, Form};
pub use form::ChannelForm;
pub use message::Message;

/// 一种渠道的实现：实现者就是它的配置，存进 [`ChannelConfig`] 时以 `type` 区分。
trait Provider {
    /// 客户端上的表单。客户端按它拼出完整的配置，所以要列出配置的每一项；没标可选的文本项必填。
    const FORM: Form;
    /// 发一条通知；失败回原因，附平台返回的原文。
    async fn send(&self, http: &Client, msg: &Message) -> Result<(), String>;
}

/// 登记渠道，每项 `模块::类型`：生成 [`ChannelConfig`]，并把调用分派到各渠道。
/// `type` 取类型名的 snake_case，要和模块名一致。
macro_rules! channels {
    ($($module:ident::$name:ident),* $(,)?) => {
        /// 渠道配置，按 `type` 区分。
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJsonQueryResult)]
        #[serde(tag = "type", rename_all = "snake_case")]
        pub enum ChannelConfig {
            $($name($module::$name),)*
        }

        impl ChannelConfig {
            /// 发一条通知；失败回原因，附平台返回的原文。
            pub async fn send(&self, http: &Client, msg: &Message) -> Result<(), String> {
                match self {
                    $(Self::$name(c) => c.send(http, msg).await,)*
                }
            }

            pub fn form(&self) -> Form {
                match self {
                    $(Self::$name(_) => $module::$name::FORM,)*
                }
            }
        }

        /// 各渠道的表单，按登记的顺序。
        pub fn forms() -> Vec<ChannelForm> {
            vec![$(ChannelForm { kind: stringify!($module), form: $module::$name::FORM },)*]
        }
    };
}

channels! {
    wecom::Wecom,
    dingtalk::Dingtalk,
    feishu::Feishu,
    serverchan::Serverchan,
    pushplus::Pushplus,
    bark::Bark,
    telegram::Telegram,
    ntfy::Ntfy,
    gotify::Gotify,
    webhook::Webhook,
}

impl ChannelConfig {
    /// 检查必填项都填了。
    pub fn validate(&self) -> Result<(), AppError> {
        match self.form().missing(&serde_json::to_value(self).unwrap_or_default()) {
            Some(label) => Err(AppError::BadRequest(format!("「{label}」不能为空"))),
            None => Ok(()),
        }
    }
}

/// 确认按钮上的字。
const CONFIRM: &str = "确认已处理";

/// 群机器人的消息格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Format {
    /// 纯文本，可以 @ 人。
    Text,
    /// 卡片，确认链接做成按钮。
    Card,
}

/// 企业微信、钉钉卡片的说明。
const CARD_HINT: &str = "卡片带「确认已处理」按钮，但不能 @ 人；任务没开确认链接时改发 Markdown";
/// 企业微信、钉钉：要 @ 的手机号。
const MOBILES: Field = Field::text("mobiles", "@ 手机号")
    .optional()
    .placeholder("13800000000, 13900000000")
    .hint("多个用逗号分隔，只对文本格式生效");
/// 群机器人：@所有人。
const AT_ALL: Field = Field::checkbox("at_all", "@所有人");

/// 发出请求：HTTP 非 2xx 或响应体没通过 `ok` 都算失败。
async fn deliver(req: RequestBuilder, ok: impl Fn(&Value) -> bool) -> Result<(), String> {
    // 报错去掉 URL：Telegram、Server酱等把密钥放在地址里。
    let resp = req.send().await.map_err(|e| error_chain(&e.without_url()))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.is_success() && ok(&serde_json::from_str(&text).unwrap_or(Value::Null)) {
        Ok(())
    } else {
        Err(format!("HTTP {}：{}", status.as_u16(), text.chars().take(300).collect::<String>()))
    }
}

/// HMAC-SHA256 后转 Base64，钉钉、飞书加签共用。
fn sign(key: &str, data: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC 接受任意长度的密钥");
    mac.update(data.as_bytes());
    STANDARD.encode(mac.finalize().into_bytes())
}

/// 留空用默认值。
fn or<'a>(value: &'a str, default: &'a str) -> &'a str {
    if value.is_empty() { default } else { value }
}

/// 服务地址去掉末尾的 `/`，留空用默认地址。
fn base<'a>(server: &'a str, default: &'a str) -> &'a str {
    or(server.trim_end_matches('/'), default)
}

/// 拆开逗号、空白分隔的列表。
fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', '，', '、', ' ', '\n']).map(str::trim).filter(|x| !x.is_empty())
}

/// 非空才写进请求体。
fn set(payload: &mut Value, key: &str, value: &str) {
    if !value.is_empty() {
        payload[key] = value.into();
    }
}
