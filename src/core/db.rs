//! SQLite 连接与建表助手。

use std::path::Path;

use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr, EntityTrait, Schema};

/// 打开 `data_dir/data.db`，目录和库文件不存在就创建。
pub async fn connect(data_dir: &Path) -> Result<DatabaseConnection, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("创建 {} 失败：{e}", data_dir.display()))?;
    let path = data_dir.join("data.db");
    let mut opt = ConnectOptions::new(format!("sqlite://{}?mode=rwc", path.to_string_lossy().replace('\\', "/")));
    opt.sqlx_logging(false);
    Database::connect(opt).await.map_err(|e| format!("打开 {} 失败：{e}", path.display()))
}

/// 按实体建表，已存在就跳过。
pub async fn create_table<E: EntityTrait>(db: &DatabaseConnection, entity: E) -> Result<(), DbErr> {
    let backend = db.get_database_backend();
    let mut stmt = Schema::new(backend).create_table_from_entity(entity);
    stmt.if_not_exists();
    db.execute(backend.build(&stmt)).await?;
    Ok(())
}
