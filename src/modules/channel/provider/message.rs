//! 一条通知，以及几个渠道共用的排版。

use super::CONFIRM;

/// 一条通知，各渠道按自己的格式排版。
pub struct Message {
    /// 同一条提醒重发时不变，Bark、ntfy 用它把上一次的通知替换掉。
    pub id: Option<String>,
    pub title: String,
    /// 正文，可为空。
    pub content: String,
    /// 补充信息，如提醒时间、提醒次数。
    pub fields: Vec<(&'static str, String)>,
    /// 确认链接，能做按钮或点击跳转的渠道会用上。
    pub link: Option<String>,
}

impl Message {
    /// 正文和补充信息，一项一行。
    pub(super) fn body(&self) -> String {
        let content = (!self.content.is_empty()).then(|| self.content.clone());
        let fields = self.fields.iter().map(|(k, v)| format!("{k}：{v}"));
        content.into_iter().chain(fields).collect::<Vec<_>>().join("\n")
    }

    /// 纯文本：标题、正文，再附上确认链接。
    pub(super) fn plain(&self) -> String {
        let mut text = format!("{}\n{}", self.title, self.body());
        if let Some(link) = &self.link {
            text += &format!("\n确认：{link}");
        }
        text
    }

    /// Markdown 正文，不含标题和链接；每行单独成段，钉钉、Gotify 里单个换行不分行。
    pub(super) fn markdown(&self) -> String {
        self.body().lines().collect::<Vec<_>>().join("\n\n")
    }

    /// Markdown 正文，再附上可点的确认链接。
    pub(super) fn markdown_with_link(&self) -> String {
        match &self.link {
            Some(link) => format!("{}\n\n[{CONFIRM}]({link})", self.markdown()),
            None => self.markdown(),
        }
    }
}
