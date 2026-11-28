//! 客户端上的渠道表单：各渠道在自己的文件里声明，经 `/api/meta` 下发，网页和小程序照着渲染。

use serde::Serialize;
use serde_json::Value;

/// 一种渠道的表单，带上它的 `type`。
#[derive(Serialize)]
pub struct ChannelForm {
    #[serde(rename = "type")]
    pub(super) kind: &'static str,
    #[serde(flatten)]
    pub(super) form: Form,
}

/// 一个渠道的表单。
#[derive(Clone, Copy, Serialize)]
pub struct Form {
    /// 显示的名字。
    pub name: &'static str,
    /// 确认链接在这个渠道上怎么呈现，可为空。
    pub note: &'static str,
    /// 连接参数。
    pub fields: &'static [Field],
    /// 这个渠道特有的通知样式。
    pub style: &'static [Field],
}

impl Form {
    /// `config` 里第一个没填的必填项（没标可选、值是空白的文本项），回它的标签。
    pub fn missing(&self, config: &Value) -> Option<&'static str> {
        let blank = |f: &&Field| !f.optional && config[f.key].as_str().is_some_and(|s| s.trim().is_empty());
        self.fields.iter().chain(self.style).find(blank).map(|f| f.label)
    }
}

/// 表单的一项，`key` 为配置里的字段名。
#[derive(Clone, Copy, Serialize)]
pub struct Field {
    key: &'static str,
    label: &'static str,
    #[serde(flatten)]
    input: Input,
    optional: bool,
    placeholder: &'static str,
    hint: &'static str,
}

/// 输入方式，面板按 `type` 渲染。
#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Input {
    Text,
    Multiline,
    /// 请求头：每行一个 `名: 值`，存成对象。
    Headers,
    /// 勾选框，不勾为 false。
    Checkbox,
    /// 整数，留空为 null。
    Number { min: i64, max: Option<i64> },
    /// 下拉框，第一项为默认值。
    Select { options: &'static [(&'static str, &'static str)] },
}

impl Field {
    const fn new(key: &'static str, label: &'static str, input: Input) -> Self {
        Self { key, label, input, optional: false, placeholder: "", hint: "" }
    }

    pub const fn text(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Input::Text)
    }

    pub const fn multiline(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Input::Multiline)
    }

    pub const fn headers(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Input::Headers)
    }

    pub const fn checkbox(key: &'static str, label: &'static str) -> Self {
        Self::new(key, label, Input::Checkbox)
    }

    pub const fn number(key: &'static str, label: &'static str, min: i64, max: Option<i64>) -> Self {
        Self::new(key, label, Input::Number { min, max })
    }

    pub const fn select(key: &'static str, label: &'static str, options: &'static [(&'static str, &'static str)]) -> Self {
        Self::new(key, label, Input::Select { options })
    }

    /// 可以留空。
    pub const fn optional(self) -> Self {
        Self { optional: true, ..self }
    }

    pub const fn placeholder(self, placeholder: &'static str) -> Self {
        Self { placeholder, ..self }
    }

    pub const fn hint(self, hint: &'static str) -> Self {
        Self { hint, ..self }
    }
}
