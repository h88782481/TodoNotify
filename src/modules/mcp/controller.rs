//! 面板上生成令牌的接口，和 AI 客户端连的 MCP 地址。

use std::sync::Arc;

use axum::{
    Extension, Json,
    extract::{Request, State},
    response::{IntoResponse, Response},
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
};
use crate::modules::auth::{self, TokenResp, User};

use super::{repository, tools::Tools};

/// 生成令牌，之前的随即作废。
pub async fn create_token(State(st): State<AppState>, Extension(me): Extension<User>) -> ApiResult<Json<TokenResp>> {
    let token = auth::new_token();
    repository::save(&st.db, me.id, auth::digest(&token), me.key_hash).await?;
    Ok(Json(TokenResp { token }))
}

/// 按令牌认人，处理一条 MCP 请求。一问一答，不留会话，也不挂长连接。
pub async fn serve(State(st): State<AppState>, req: Request) -> ApiResult<Response> {
    let hash = auth::bearer(req.headers()).map(auth::digest).ok_or(AppError::Unauthorized)?;
    let token = repository::find_by_token(&st.db, &hash).await?.ok_or(AppError::Unauthorized)?;
    let me = auth::owner(&st, &token.user_id, &token.key_hash).await?.ok_or(AppError::Unauthorized)?;
    let tools = Tools { st, me };
    // SDK 默认只认本机的 Host；这里有令牌把关，局域网地址和反代域名都放行。
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .disable_allowed_hosts();
    let service = StreamableHttpService::new(move || Ok(tools.clone()), Arc::new(NeverSessionManager::default()), config);
    Ok(service.handle(req).await.into_response())
}
