// sqlx query_as 行元组类型与编排层多参数是结构性惯例（D11 简单形态），
// 而非设计缺陷；此处统一豁免这两类 lint，其余 clippy 全量开启。
#![allow(clippy::type_complexity)]
#![allow(clippy::too_many_arguments)]

pub mod adapters;
pub mod app;
pub mod cli;
pub mod config;
pub mod core;
pub mod error;
pub mod ids;
pub mod ports;
pub mod services;

mod timeline_api {
    pub use crate::app::timeline_store::*;
}
