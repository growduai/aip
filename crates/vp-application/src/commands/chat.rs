//! 对话命令：把前端意图翻译成编排层调用。
//!
//! 依据 `docs/ui.md` §4.2：对话页是多轮会话，每条数字人回复要能显示引用来源。
//!
//! 对话相关的 JSON 字段沿用领域模型的 snake_case，
//! 与 `vp_domain::conversation` 的序列化结果逐字对应。
//!
//! 业务规则在 `vp_application::services::chat`；
//! 这一层只做两件事：装配依赖、把结果摆成前后端之间的词汇。
//!
//! DTO 的类型名与字段名一个字都不改——它们是前后端之间的契约
//! （`apps/desktop/contract/chat.json`），改名要连着改契约。

use serde::Serialize;
use vp_domain::conversation::{Conversation, Message};
use vp_domain::ports::{AuditRepository, MemoryRepository, SkillRepository};
use vp_domain::task::Task;

use crate::services::chat::ChatService;
use crate::services::env::ExecutionEnv;

/// 一轮对话的结果。
#[derive(Debug, Clone, Serialize)]
pub struct ChatTurn {
    /// 这一轮所属的会话。
    pub conversation: Conversation,
    /// 用户这一条。
    pub user_message: Message,
    /// 数字人这一条，带引用来源。
    pub assistant_message: Message,
    /// 这一轮跑出来的任务。
    pub task: Task,
}

/// 对话命令。
///
/// 依赖一次带齐：一次发送要走完「记用户消息 → 建任务并冻结执行上下文 →
/// 跑智能体 → 记数字人回复」这一整条链路，人格、知识、技能、记忆与审计
/// 都要在（`docs/kernel.md` §5.1）。执行环境由组合根装配好再交进来——
/// 这一层不碰具体存储实现（`docs/kernel.md` §8.1 约束 3）。
pub struct 对话命令<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 技能仓储：挑技能要用。
    skills: &'a dyn SkillRepository,
    /// 记忆仓储：检索长期记忆要用。
    memory: &'a dyn MemoryRepository,
    /// 审计仓储：执行通道的每次调用都要留痕（`docs/kernel.md` §2.9.1）。
    audits: &'a dyn AuditRepository,
    /// 当前数字人。
    person_id: String,
}

impl<'a> 对话命令<'a> {
    /// 造一个对话命令。
    pub fn new(
        env: &'a ExecutionEnv<'a>,
        skills: &'a dyn SkillRepository,
        memory: &'a dyn MemoryRepository,
        audits: &'a dyn AuditRepository,
        person_id: &str,
    ) -> Self {
        Self {
            env,
            skills,
            memory,
            audits,
            person_id: person_id.to_string(),
        }
    }

    /// 对话编排服务。
    fn service(&self) -> ChatService<'a> {
        ChatService::new(self.env)
            .with_skills(self.skills)
            .with_memory(self.memory)
            .with_audit(self.audits)
    }

    /// 列出当前数字人的会话。
    pub fn 列出会话(&self) -> Result<Vec<Conversation>, String> {
        self.service()
            .conversations(&self.person_id)
            .map_err(to_string)
    }

    /// 开一段对话。
    pub fn 开一段对话(&self, title: Option<String>) -> Result<Conversation, String> {
        self.service()
            .create_conversation(&self.person_id, title.as_deref())
            .map_err(to_string)
    }

    /// 读出某个会话的消息。
    pub fn 读出消息(&self, conversation_id: String) -> Result<Vec<Message>, String> {
        self.service().messages(&conversation_id).map_err(to_string)
    }

    /// 发一条消息。
    ///
    /// 指定了技能就用他指定的——用户点了哪个技能，就用哪个，
    /// 不再按任务类型猜。留空就按任务类型挑。
    pub fn 发一条消息(
        &self,
        conversation_id: String,
        content: String,
        skill_id: Option<String>,
    ) -> Result<ChatTurn, String> {
        let 服务 = self.service().with_skill(skill_id);
        let 结局 = 服务
            .send_message(&conversation_id, &content)
            .map_err(to_string)?;

        Ok(ChatTurn {
            conversation: 结局.conversation,
            user_message: 结局.user_message,
            assistant_message: 结局.assistant_message,
            task: 结局.task,
        })
    }
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
