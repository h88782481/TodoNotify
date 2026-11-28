//! 调度引擎：一个循环，睡到最近的提醒或重发时间；任务、日历有变动时被唤醒立即重算。
//!
//! 每次醒来先看哪些任务到点了，各开一轮新提醒，再把到了发送时间的提醒发出去。
//! 下一次提醒每次都由规则和日历现算、不缓存，改了任务或换了日历都不用另外失效什么。

use std::time::Duration;

use futures_util::{StreamExt, future::join_all, stream};
use sea_orm::{DbErr, TransactionTrait};
use tokio::{sync::oneshot, task::JoinHandle};

use crate::core::{state::AppState, util::now};
use crate::modules::{
    channel::{self, provider::Message},
    task::{self, dto::TaskConfig},
};

use super::{ack_link, entity::Model as Reminder, repository};

/// 最长睡多久：系统时间被调整或漏掉唤醒时，最晚这么久也会重算。
const MAX_SLEEP: Duration = Duration::from_secs(60);
/// 同时发送的提醒数。
const CONCURRENCY: usize = 8;

pub struct Engine {
    stop: oneshot::Sender<()>,
    done: JoinHandle<()>,
}

impl Engine {
    /// 停下来，等手上这一轮处理完。
    pub async fn shutdown(self) {
        let _ = self.stop.send(());
        let _ = self.done.await;
    }
}

pub fn spawn(st: AppState) -> Engine {
    let (stop, mut stopped) = oneshot::channel();
    let done = tokio::spawn(async move {
        loop {
            let next = tick(&st).await.unwrap_or_else(|e| {
                tracing::error!("调度出错：{e}");
                None
            });
            let sleep = next.map_or(MAX_SLEEP, |at| Duration::from_secs((at - now()).max(0) as u64).min(MAX_SLEEP));
            tokio::select! {
                biased;
                _ = &mut stopped => break,
                _ = st.wake.notified() => {}
                _ = tokio::time::sleep(sleep) => {}
            }
        }
    });
    Engine { stop, done }
}

/// 处理到点的任务和该发的提醒，回下一次该醒来的时间。
async fn tick(st: &AppState) -> Result<Option<i64>, DbErr> {
    let now = now();
    let cal = st.calendar();
    let mut wake_at = Vec::new();
    for t in task::repository::enabled(&st.db).await? {
        let s = &t.config.schedule;
        let mut next = s.next_after(t.handled_until, &cal);
        if let Some(at) = next.filter(|at| *at <= now) {
            // 停机期间错过的几次合并成一次，只发最近的那次。
            let at = s.last_until(at, now, &cal);
            fire(st, &t.id, at).await?;
            next = s.next_after(at, &cal);
        }
        wake_at.extend(next);
    }

    let due = repository::due(&st.db, now).await?;
    stream::iter(due)
        .for_each_concurrent(CONCURRENCY, |r| async move {
            if let Err(e) = send(st, &r, now).await {
                tracing::error!(reminder = %r.id, "发送提醒出错：{e}");
            }
        })
        .await;

    wake_at.extend(repository::next_send_at(&st.db).await?);
    Ok(wake_at.into_iter().min())
}

/// 任务到点：结束上一轮还没确认的提醒，开新的一轮，记下处理到的时刻。
async fn fire(st: &AppState, task_id: &str, at: i64) -> Result<(), DbErr> {
    let txn = st.db.begin().await?;
    repository::finish_task(&txn, task_id).await?;
    repository::create(&txn, task_id, at).await?;
    task::repository::set_handled(&txn, task_id, at).await?;
    txn.commit().await
}

/// 发一次提醒，记下结果并排好下一次；任务已停用、删除或已发够次数就结束这一轮。
async fn send(st: &AppState, r: &Reminder, now: i64) -> Result<(), DbErr> {
    let Some(task) = task::repository::get(&st.db, &r.task_id).await?.filter(|t| t.enabled) else {
        return repository::finish(&st.db, &r.id).await;
    };
    let ack = task.config.ack.as_ref();
    let limit = ack.map_or(1, |a| a.limit);
    if limit != 0 && r.sent >= limit {
        return repository::finish(&st.db, &r.id).await;
    }
    let sent = r.sent + 1;
    let msg = &message(st, &task.config, r, sent);
    let channels = channel::repository::find(&st.db, &task.user_id, &task.config.channels).await?;
    let results = join_all(channels.iter().map(|c| async move {
        let sent = match st.http_via(&c.proxy) {
            Ok(http) => c.config.send(&http, msg).await,
            Err(e) => Err(e),
        };
        sent.map_err(|e| format!("{}：{e}", c.name))
    }))
    .await;
    let failures: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    let error = (!failures.is_empty()).then(|| failures.join("\n"));
    if let Some(e) = &error {
        tracing::warn!(task = %task.config.name, "通知发送失败：{e}");
    }
    let next = ack.filter(|_| limit == 0 || sent < limit).map(|a| now + i64::from(a.interval) * 60);
    repository::record(&st.db, &r.id, sent, next, error).await
}

/// 通知内容：正文与提醒时间；需要确认的再加上第几次，设了 `PUBLIC_URL` 的再附上确认链接。
fn message(st: &AppState, c: &TaskConfig, r: &Reminder, sent: u32) -> Message {
    let mut fields = vec![("提醒时间", st.calendar().format(r.due_at))];
    if let Some(ack) = &c.ack {
        fields.push((
            "提醒次数",
            match ack.limit {
                0 => format!("第 {sent} 次，确认后停止"),
                limit => format!("第 {sent}/{limit} 次"),
            },
        ));
    }
    let link = c.ack.as_ref().and(st.cfg.public_url.as_deref()).map(|base| ack_link(base, &r.id));
    Message { id: Some(r.id.clone()), title: c.name.clone(), content: c.content.clone(), fields, link }
}
