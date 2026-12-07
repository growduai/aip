//! 执行运行时：对外动作的通道。
//!
//! 依据 `docs/kernel.md` §2.9.1：执行器是「让数字人对外做事」的机制。
//! 这一层只管**通道**——怎么把输入变成输出。
//! 五道闸（权限、配额、人工确认、超时、审计）由编排层（`vp-application`）串起来，
//! 这一层不碰存储，也不碰界面。

pub mod channel;
pub mod user;
pub mod wechat;
pub mod web;

pub use channel::{执行通道, 通道错误};
pub use user::用户工具通道;
pub use wechat::{微信文章, 微信配置, 微信限额, 微信公众号通道, 按限额核};
pub use web::{浏览网页通道, 网页抓取配置};
