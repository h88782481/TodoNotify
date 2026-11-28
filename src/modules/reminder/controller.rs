//! 提醒记录接口与确认页。

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
    response::Html,
};

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    util::{escape_html, now},
};
use crate::modules::{auth::User, task};

use super::{TEST_ID, entity::Model, repository};

/// 确认页模板，内容填在 `{{main}}` 处。
const ACK_HTML: &str = include_str!("../../web/ack.html");
/// 记录页显示的条数。
const RECENT: u64 = 200;

pub async fn list(State(st): State<AppState>, Extension(me): Extension<User>) -> ApiResult<Json<Vec<Model>>> {
    Ok(Json(repository::recent(&st.db, &me.id, RECENT).await?))
}

/// 在面板里确认。
pub async fn confirm(
    State(st): State<AppState>,
    Extension(me): Extension<User>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    repository::owned(&st.db, &me.id, &id).await?.ok_or(AppError::NotFound("提醒"))?;
    repository::confirm(&st.db, &id, now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// 通知里的确认链接。打开只显示页面，点按钮（POST）才确认，免得聊天软件预览链接时误触。
pub async fn ack_page(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<Html<String>> {
    page(&st, &id).await
}

pub async fn ack(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<Html<String>> {
    repository::confirm(&st.db, &id, now()).await?;
    page(&st, &id).await
}

async fn page(st: &AppState, id: &str) -> ApiResult<Html<String>> {
    let reminder = repository::get(&st.db, id).await?;
    let task = match &reminder {
        Some(r) => task::repository::get(&st.db, &r.task_id).await?,
        None => None,
    };
    let main = match (reminder, task) {
        (Some(r), Some(t)) => {
            let cal = st.calendar();
            let action = match r.confirmed_at {
                Some(at) => format!("<p class=\"done\">已于 {} 确认</p>", cal.format(at)),
                None => "<form method=\"post\"><button>确认已处理</button></form>".to_string(),
            };
            format!(
                "<h1>{}</h1><p class=\"content\">{}</p><p class=\"muted\">提醒时间：{}</p>{action}",
                escape_html(&t.config.name),
                escape_html(&t.config.content),
                cal.format(r.due_at)
            )
        }
        _ if id == TEST_ID => "<h1>测试通知</h1><p class=\"muted\">渠道配置正确。真实提醒点开确认链接后，在这里确认。</p>".to_string(),
        _ => "<h1>链接已失效</h1><p class=\"muted\">这条提醒不存在或已被删除。</p>".to_string(),
    };
    Ok(Html(ACK_HTML.replace("{{main}}", &main)))
}
