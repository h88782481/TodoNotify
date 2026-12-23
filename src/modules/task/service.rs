//! 任务的保存、校验与下一次提醒的计算。

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    time,
    util::now,
};
use crate::modules::{
    calendar::Calendar,
    channel::{self, provider::Message},
    reminder,
};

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

/// 删除任务，连同它的提醒记录。
pub async fn delete(st: &AppState, user_id: &str, id: &str) -> ApiResult<()> {
    if repository::delete(&st.db, user_id, id).await? { Ok(()) } else { Err(AppError::NotFound("任务")) }
}

/// 立即按任务的设置发一条测试通知到它的全部渠道，标题标上「测试」；不记提醒，不影响调度。
/// 需要确认的照常附上确认链接，但指向说明页，好看到按钮的样子。
pub async fn test(st: &AppState, user_id: &str, id: &str) -> ApiResult<()> {
    let c = repository::find(&st.db, user_id, id).await?.ok_or(AppError::NotFound("任务"))?.config;
    let msg = Message {
        id: None,
        title: format!("【测试】{}", c.name),
        content: c.content,
        fields: vec![("提醒时间", st.calendar().format(now()))],
        link: c.ack.and(st.cfg.public_url.as_deref()).map(|base| reminder::ack_link(base, reminder::TEST_ID)),
    };
    channel::service::send(st, user_id, &c.channels, &msg).await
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
    channel::service::chosen(st, user_id, &c.channels).await?;
    Ok(c)
}

fn view(m: Model, cal: &Calendar) -> Task {
    let next_at = m.enabled.then(|| m.config.schedule.next_after(m.handled_until, cal)).flatten();
    Task { id: m.id, config: m.config, enabled: m.enabled, next_at, created_at: m.created_at }
}
