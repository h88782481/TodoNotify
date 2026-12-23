//! MCP：让 AI 客户端管理提醒。每人在面板上生成一个长期有效的令牌，客户端凭它连 `/mcp`，能做的事见 [`tools`]。

pub mod controller;
pub mod entity;
pub mod repository;
mod tools;
