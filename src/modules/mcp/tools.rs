//! 给 AI 用的工具，只动令牌主人自己的数据。工具和参数上的文档注释会作为说明发给 AI。

use rmcp::{
    handler::server::wrapper::Parameters,
    model::{ContentBlock, IntoContents},
    tool, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::core::{
    error::{ApiResult, AppError},
    state::AppState,
    time,
    util::now,
};
use crate::modules::{
    auth::User,
    channel, reminder,
    task::{self, dto::TaskReq},
};

/// 给 AI 看的提醒条数。
const RECENT: u64 = 50;

#[derive(Clone)]
pub struct Tools {
    pub st: AppState,
    pub me: User,
}

#[derive(Deserialize, JsonSchema)]
struct IdReq {
    id: String,
}

#[derive(Deserialize, JsonSchema)]
struct UpdateReq {
    id: String,
    #[serde(flatten)]
    task: TaskReq,
}

#[tool_router(server_handler)]
impl Tools {
    /// 取当前时间、时区和可用的通知渠道。新建、修改任务前先调用：日期和时刻按这个时区填，渠道填这里的 id。
    #[tool(annotations(read_only_hint = true))]
    async fn get_context(&self) -> ApiResult<String> {
        // 渠道只给名称和类型，机器人地址、Token 不给 AI 看。
        let channels: Vec<_> = channel::repository::list(&self.st.db, &self.me.id)
            .await?
            .iter()
            .map(|c| json!({ "id": c.id, "name": c.name, "type": c.config.form().name }))
            .collect();
        Ok(json!({ "now": time::format(now()), "tz": self.st.cfg.tz.name(), "channels": channels }).to_string())
    }

    /// 列出全部任务，含完整设置和下次提醒时间。
    #[tool(annotations(read_only_hint = true))]
    async fn list_tasks(&self) -> ApiResult<String> {
        Ok(json!(task::service::list(&self.st, &self.me.id).await?).to_string())
    }

    /// 新建任务，返回任务和接下来几次提醒的时间，供核对。每次新建前都要列出 get_context 里的渠道，问用户用哪些发，不要替他选。
    #[tool(annotations(destructive_hint = false))]
    async fn create_task(&self, Parameters(req): Parameters<TaskReq>) -> ApiResult<String> {
        self.save(None, req).await
    }

    /// 修改、启用或停用任务，返回同 create_task。设置整份覆盖：先用 list_tasks 取出原来的，改好后完整传回。
    #[tool]
    async fn update_task(&self, Parameters(req): Parameters<UpdateReq>) -> ApiResult<String> {
        self.save(Some(&req.id), req.task).await
    }

    /// 删除任务，连同它的提醒记录，不能恢复。只是暂停就用 update_task 停用。
    #[tool(annotations(destructive_hint = true))]
    async fn delete_task(&self, Parameters(req): Parameters<IdReq>) -> ApiResult<()> {
        task::service::delete(&self.st, &self.me.id, &req.id).await
    }

    /// 列出最近的提醒记录，新的在前。task_id 对应 list_tasks 里的任务；任务设了 ack 而 confirmed_at 为空的，就是还没确认。
    #[tool(annotations(read_only_hint = true))]
    async fn list_reminders(&self) -> ApiResult<String> {
        Ok(json!(reminder::repository::recent(&self.st.db, &self.me.id, RECENT).await?).to_string())
    }

    /// 确认一条提醒，不再重发。
    #[tool(annotations(destructive_hint = false))]
    async fn confirm_reminder(&self, Parameters(req): Parameters<IdReq>) -> ApiResult<()> {
        reminder::service::confirm(&self.st, &self.me.id, &req.id).await
    }

    async fn save(&self, id: Option<&str>, req: TaskReq) -> ApiResult<String> {
        let task = task::service::save(&self.st, &self.me.id, id, req).await?;
        let upcoming = task::service::preview(&self.st, task.config.schedule.clone())?;
        Ok(json!({ "task": task, "upcoming": upcoming }).to_string())
    }
}

/// 出错时把原因告诉 AI，好让它改了再试。
impl IntoContents for AppError {
    fn into_contents(self) -> Vec<ContentBlock> {
        self.parts().1.into_contents()
    }
}
