//! 任务的保存、校验与下一次提醒的计算。

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    time,
    util::now,
};
use crate::modules::{calendar::Calendar, channel, reminder};

use super::{
    dto::{Task, TaskConfig, TaskReq},
    entity::Model,
    repository,
    schedule::Schedule,
};

/// 预览往后几次提醒。
const PREVIEW: usize = 5;

pub async fn list(st: &AppState, user_id: &str) -> ApiResult<Vec<Task>> {
    let cal = st.calendar();
    Ok(repository::list(&st.db, user_id).await?.into_iter().map(|m| view(m, &cal)).collect())
}

/// 新建（`id` 为空）或修改。保存后从现在起重新算提醒；停用时顺带停掉还在重发的提醒。
pub async fn save(st: &AppState, user_id: &str, id: Option<&str>, mut req: TaskReq) -> ApiResult<Task> {
    req.config = validate(st, user_id, req.config).await?;
    let m = match id {
        None => repository::insert(&st.db, user_id, req).await?,
        Some(id) => repository::update(&st.db, user_id, id, req).await?.ok_or(AppError::NotFound("任务"))?,
    };
    if !m.enabled {
        reminder::repository::finish_task(&st.db, &m.id).await?;
    }
    st.wake.notify_one();
    Ok(view(m, &st.calendar()))
}

/// 按填写中的规则算出往后几次提醒，编辑时预览用。
pub fn preview(st: &AppState, schedule: Schedule) -> ApiResult<Vec<String>> {
    let s = schedule.normalize().map_err(AppError::BadRequest)?;
    let cal = st.calendar();
    let next = std::iter::successors(s.next_after(now(), &cal), |t| s.next_after(*t, &cal));
    Ok(next.take(PREVIEW).map(time::format).collect())
}

async fn validate(st: &AppState, user_id: &str, mut c: TaskConfig) -> ApiResult<TaskConfig> {
    c.name = c.name.trim().to_string();
    c.content = c.content.trim().to_string();
    if c.name.is_empty() {
        return Err(AppError::BadRequest("名称不能为空".into()));
    }
    c.schedule = c.schedule.normalize().map_err(AppError::BadRequest)?;
    if c.ack.as_ref().is_some_and(|a| a.interval == 0) {
        return Err(AppError::BadRequest("重发间隔至少 1 分钟".into()));
    }
    c.channels.sort_unstable();
    c.channels.dedup();
    if c.channels.is_empty() {
        return Err(AppError::BadRequest("至少选一个渠道".into()));
    }
    if channel::repository::find(&st.db, user_id, &c.channels).await?.len() != c.channels.len() {
        return Err(AppError::BadRequest("选中的渠道有的已被删除".into()));
    }
    Ok(c)
}

fn view(m: Model, cal: &Calendar) -> Task {
    let next_at = m.enabled.then(|| m.config.schedule.next_after(m.handled_until, cal)).flatten();
    Task { id: m.id, config: m.config, enabled: m.enabled, next_at, created_at: m.created_at }
}
