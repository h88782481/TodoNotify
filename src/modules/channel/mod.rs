//! 通知渠道：增删改查接口，以及把一条通知发往多个渠道；各渠道的配置、表单与发送在 [`provider`] 里，一个渠道一个文件。

pub mod controller;
pub mod dto;
pub mod entity;
pub mod provider;
pub mod repository;
pub mod service;
