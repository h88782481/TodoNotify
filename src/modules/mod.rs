//! 业务模块与路由装配。

pub mod auth;
pub mod calendar;
pub mod channel;
pub mod mcp;
pub mod meta;
pub mod reminder;
pub mod task;
pub mod user;
pub mod view;

use axum::{
    Router, middleware,
    routing::{delete, get, post, put},
};
use sea_orm::{DatabaseConnection, DbErr};

use crate::core::{db::create_table, state::AppState};

/// 建表；提醒表外键指向任务表，所以任务表要先建。
pub async fn migrate(db: &DatabaseConnection) -> Result<(), DbErr> {
    create_table(db, user::entity::Entity).await?;
    create_table(db, auth::entity::Entity).await?;
    create_table(db, mcp::entity::Entity).await?;
    create_table(db, channel::entity::Entity).await?;
    create_table(db, task::entity::Entity).await?;
    create_table(db, reminder::entity::Entity).await?;
    create_table(db, calendar::entity::Entity).await
}

pub fn routes(st: AppState) -> Router {
    let admin = Router::new()
        .route("/users", get(user::controller::list).post(user::controller::create))
        .route("/users/{id}", delete(user::controller::delete))
        .route_layer(middleware::from_fn(auth::require_admin));

    let api = Router::new()
        .route("/me", get(auth::me))
        .route("/meta", get(meta::get))
        .route("/channels", get(channel::controller::list).post(channel::controller::create))
        .route("/channels/test", post(channel::controller::test))
        .route("/channels/send", post(channel::controller::send))
        .route("/channels/{id}", put(channel::controller::update).delete(channel::controller::delete))
        .route("/tasks", get(task::controller::list).post(task::controller::create))
        .route("/tasks/preview", post(task::controller::preview))
        .route("/tasks/{id}", put(task::controller::update).delete(task::controller::delete))
        .route("/tasks/{id}/test", post(task::controller::test))
        .route("/reminders", get(reminder::controller::list))
        .route("/reminders/{id}/confirm", post(reminder::controller::confirm))
        .route("/calendar", get(calendar::controller::list))
        .route("/mcp/token", post(mcp::controller::create_token))
        .merge(admin)
        .route_layer(middleware::from_fn_with_state(st.clone(), auth::require_user))
        // 加在鉴权层之后，不受它管。
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout));

    Router::new()
        .nest("/api", api)
        .route("/ack/{id}", get(reminder::controller::ack_page).post(reminder::controller::ack))
        .route("/mcp", post(mcp::controller::serve))
        .merge(view::routes())
        .with_state(st)
}
