//! 渠道接口的参数。

use serde::Deserialize;

use crate::core::error::AppError;

use super::provider::ChannelConfig;

/// 新建、修改渠道的参数。
#[derive(Deserialize)]
pub struct ChannelReq {
    pub name: String,
    /// 发这个渠道走的代理，空着直连。
    pub proxy: String,
    pub config: ChannelConfig,
}

impl ChannelReq {
    /// 去掉名称、代理两端空白并检查必填项。
    pub fn validated(mut self) -> Result<Self, AppError> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return Err(AppError::BadRequest("名称不能为空".into()));
        }
        self.proxy = proxy(&self.proxy)?;
        self.config.validate()?;
        Ok(self)
    }
}

/// 发测试通知的参数：正在填写的代理与配置。
#[derive(Deserialize)]
pub struct TestReq {
    pub proxy: String,
    pub config: ChannelConfig,
}

impl TestReq {
    pub fn validated(mut self) -> Result<Self, AppError> {
        self.proxy = proxy(&self.proxy)?;
        self.config.validate()?;
        Ok(self)
    }
}

/// 即时通知的参数。
#[derive(Deserialize)]
pub struct SendReq {
    /// 发往哪些渠道（渠道 id）。
    pub channels: Vec<String>,
    pub title: String,
    pub content: String,
}

impl SendReq {
    /// 去掉标题、正文两端空白；都要填，有的平台不收空正文。
    pub fn validated(mut self) -> Result<Self, AppError> {
        self.title = self.title.trim().to_string();
        self.content = self.content.trim().to_string();
        if self.title.is_empty() || self.content.is_empty() {
            return Err(AppError::BadRequest("标题和正文不能为空".into()));
        }
        Ok(self)
    }
}

/// 代理地址去掉两端空白；填了就得写明协议：不写时 reqwest 按 HTTP 代理处理，填的是 SOCKS 代理要到发送时才报错。
fn proxy(s: &str) -> Result<String, AppError> {
    let s = s.trim();
    let scheme = ["http://", "https://", "socks5://", "socks5h://"].iter().any(|p| s.starts_with(p));
    if !s.is_empty() && !(scheme && reqwest::Proxy::all(s).is_ok()) {
        return Err(AppError::BadRequest("代理地址格式不对，应像 http://127.0.0.1:7890 或 socks5h://127.0.0.1:1080".into()));
    }
    Ok(s.to_string())
}
