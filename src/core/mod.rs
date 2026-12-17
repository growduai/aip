//! 内核 vpeople-core（detailed-design §2.1）：数据边界、时间线、对象协议、
//! 策略审批、审计、端口注册。不含业务流程。

pub mod pathsafe;
pub mod person;
pub mod policy;
pub mod timeline;
pub mod workspace;
