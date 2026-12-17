//! 服务层（detailed-design §2.1 用户态服务）：单一领域职责，
//! 只经内核与仓储交互，互相禁止 import。

pub mod audit;
pub mod conversation;
pub mod memory;
pub mod parser;
pub mod patch;
pub mod tools;
