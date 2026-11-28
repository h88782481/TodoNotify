//! 小工具。

use std::error::Error;

/// 密钥要手输，只用这几种字符，免得混进空白、全角符号。
pub const KEY_RULE: &str = "密钥只能包含字母、数字、_、-，且至少 8 位";

/// 当前 Unix 秒。
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// 随机 id（UUID v4）：也用作确认链接里的令牌，不可猜。
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 密钥是否符合 [`KEY_RULE`]。
pub fn valid_key(key: &str) -> bool {
    key.len() >= 8 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// HTML 转义。
pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 把错误连同底层原因展开成一行。
pub fn error_chain(e: &(dyn Error + 'static)) -> String {
    std::iter::successors(Some(e), |&e| e.source()).map(ToString::to_string).collect::<Vec<_>>().join("：")
}
