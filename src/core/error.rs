//! 统一错误：每个变体对应一个 HTTP 状态，响应体为 `{"message": "…"}`。

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    /// 400：参数或业务错误。
    BadRequest(String),
    /// 401：没带令牌或令牌已作废。
    Unauthorized,
    /// 403：需要管理员密钥。
    Forbidden,
    /// 404：资源不存在，带资源名。
    NotFound(&'static str),
    /// 502：调用外部服务失败（发通知、拉节假日）。
    Upstream(String),
    /// 500：服务器内部错误。
    Internal(String),
}

/// 接口统一返回类型。
pub type ApiResult<T> = Result<T, AppError>;

impl AppError {
    /// 对应的状态码和说明；内部错误顺带记进日志。
    pub fn parts(self) -> (StatusCode, String) {
        match self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "未登录或登录已失效".to_string()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "需要管理员密钥".to_string()),
            AppError::NotFound(what) => (StatusCode::NOT_FOUND, format!("{what}不存在")),
            AppError::Upstream(m) => (StatusCode::BAD_GATEWAY, m),
            AppError::Internal(m) => {
                tracing::error!(error = %m, "内部错误");
                (StatusCode::INTERNAL_SERVER_ERROR, m)
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = self.parts();
        (status, Json(json!({ "message": message }))).into_response()
    }
}

impl From<sea_orm::DbErr> for AppError {
    fn from(e: sea_orm::DbErr) -> Self {
        AppError::Internal(e.to_string())
    }
}
