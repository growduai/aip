//! 对话编排服务。
//!
//! 依据 `kernel.md` §5.1 与 `ui.md` §4.2：对话页是多轮会话，
//! 每条数字人回复要能显示引用来源。
//!
//! 一次发送会：记下用户消息 → 建任务并冻结执行上下文 → 跑智能体 →
//! 记下数字人回复（带引用）。

use vp_agent_runtime::ExecutionRequest;
use vp_domain::conversation::{Conversation, Message, MessageRole};
use vp_domain::ports::RepositoryError;
use vp_domain::task::Task;

use crate::services::env::{ExecutionEnv, 对话模板版本, 隐私策略版本};
use crate::services::tools::{生成工具, 知识检索工具};

/// 对话编排错误。
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("智能体运行时错误：{0}")]
    Agent(#[from] vp_agent_runtime::AgentError),

    #[error("找不到会话：{0}")]
    ConversationNotFound(String),

    #[error("消息内容为空")]
    EmptyContent,
}

/// 一轮对话的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatOutcome {
    pub conversation: Conversation,
    /// 用户这一条。
    pub user_message: Message,
    /// 数字人这一条，带引用来源。
    pub assistant_message: Message,
    /// 这一轮跑出来的任务。
    pub task: Task,
}

/// 对话编排服务。
pub struct ChatService<'a> {
    env: &'a ExecutionEnv<'a>,
}

impl<'a> ChatService<'a> {
    pub fn new(env: &'a ExecutionEnv<'a>) -> Self {
        Self { env }
    }

    /// 列出某个数字人的会话，按更新时间倒序。
    pub fn conversations(&self, person_id: &str) -> Result<Vec<Conversation>, ChatError> {
        Ok(self.env.conversations.list_conversations(person_id)?)
    }

    /// 读出某个会话的消息，按会话内顺序号排列。
    pub fn messages(&self, conversation_id: &str) -> Result<Vec<Message>, ChatError> {
        Ok(self.env.conversations.list_messages(conversation_id)?)
    }

    /// 开一段对话。
    pub fn create_conversation(
        &self,
        person_id: &str,
        title: Option<&str>,
    ) -> Result<Conversation, ChatError> {
        let mut conversation = Conversation::new(new_id("c"), person_id)
            .map_err(|_| ChatError::Repository(RepositoryError::InvalidData(
                "会话标识不合法".into(),
            )))?;
        if let Some(title) = title {
            conversation.set_title(title);
        }
        self.env.conversations.save_conversation(&conversation)?;
        Ok(conversation)
    }

    /// 发一条消息。
    pub fn send_message(
        &self,
        conversation_id: &str,
        content: &str,
    ) -> Result<ChatOutcome, ChatError> {
        if content.trim().is_empty() {
            return Err(ChatError::EmptyContent);
        }

        let mut conversation = self
            .env
            .conversations
            .load_conversation(conversation_id)?
            .ok_or_else(|| ChatError::ConversationNotFound(conversation_id.to_string()))?;

        let 已有 = self.env.conversations.list_messages(conversation_id)?;
        let 下一个序号 = 已有.last().map(|m| m.seq + 1).unwrap_or(0);

        let user_message = Message::new(
            new_id("m"),
            conversation_id,
            MessageRole::User,
            content,
            下一个序号,
        )
        .map_err(|_| ChatError::EmptyContent)?;
        self.env.conversations.append_message(&user_message)?;

        let task_id = new_id("t");
        let request = self.build_request(
            &conversation.person_id,
            &task_id,
            "chat",
            content,
            对话模板版本,
        )?;

        let mut task = Task::new(&conversation.person_id, &task_id, "chat")
            .map_err(|_| ChatError::EmptyContent)?;
        task.set_input(content);
        self.env.tasks.save_task(&task)?;

        let planner = self.env.planner();
        let runtime = vp_agent_runtime::AgentRuntime::new(self.env.persona, self.env.tasks, &planner)
            .with_tool(Box::new(知识检索工具::new(self.env.knowledge_search)))
            .with_tool(Box::new(生成工具::new(
                self.env.provider,
                self.env.artifacts,
                &self.env.assets_dir,
            )));

        let 结局 = runtime.execute_existing(task, request)?;

        // 消息要指回产生它的那次任务：对这条回复提的反馈得能追到出处。
        let assistant_message = Message::new(
            new_id("m"),
            conversation_id,
            MessageRole::Assistant,
            &结局.output,
            下一个序号 + 1,
        )
        .map_err(|_| ChatError::EmptyContent)?
        .with_task_id(&task_id)
        .with_citations(结局.claim_refs.clone());
        self.env
            .conversations
            .append_message(&assistant_message)?;

        // 第一条消息定下会话标题：没有标题的会话，界面上就是一片空白。
        if conversation.title.is_none() {
            conversation.set_title(标题(content));
            self.env.conversations.save_conversation(&conversation)?;
        }

        Ok(ChatOutcome {
            conversation,
            user_message,
            assistant_message,
            task: 结局.task,
        })
    }

    /// 造一份执行请求。
    fn build_request(
        &self,
        person_id: &str,
        task_id: &str,
        task_type: &str,
        user_request: &str,
        prompt_template_version: &str,
    ) -> Result<ExecutionRequest, ChatError> {
        let capability = self.env.capability();
        let knowledge_snapshot_id = self
            .env
            .freeze_knowledge_snapshot(person_id, &new_id("ks"))?;

        Ok(ExecutionRequest {
            person_id: person_id.to_string(),
            task_id: task_id.to_string(),
            task_type: task_type.to_string(),
            user_request: user_request.to_string(),
            persona_release_id: None,
            knowledge_snapshot_id,
            prompt_template_version: prompt_template_version.to_string(),
            provider_id: capability.provider_id,
            model_id: capability.model_id,
            model_version: capability.model_version,
            parameters: Default::default(),
            memory_selection: Vec::new(),
            skill_versions: Vec::new(),
            tool_versions: Vec::new(),
            privacy_policy_version: 隐私策略版本.to_string(),
            // 技能的工作流优先于默认计划；没挂技能仓储时就是没有覆盖。
            plan_override: None,
        })
    }
}

/// 会话标题：取用户第一句话的前若干个字。
fn 标题(content: &str) -> String {
    let 长度 = content.chars().take(20).collect::<String>();
    if content.chars().count() > 20 {
        format!("{长度}…")
    } else {
        长度
    }
}

/// 生成一个带前缀的标识。
pub(crate) fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4())
}
