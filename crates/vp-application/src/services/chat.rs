//! 对话编排服务。
//!
//! 依据 `docs/kernel.md` §5.1 与 `docs/ui.md` §4.2：对话页是多轮会话，
//! 每条数字人回复要能显示引用来源。
//!
//! 一次发送会：记下用户消息 → 建任务并冻结执行上下文 → 跑智能体 →
//! 记下数字人回复（带引用）。

use vp_agent_runtime::ExecutionRequest;
use vp_domain::conversation::{Conversation, Message, MessageRole};
use vp_domain::events::{任务事件, 事件名};
use vp_domain::ports::{AuditRepository, MemoryRepository, RepositoryError, SkillRepository};
use vp_domain::task::Task;

use crate::services::env::{ExecutionEnv, 对话模板版本, 隐私策略版本};
use crate::services::tools::{生成工具, 浏览网页工具, 用户工具执行器};

/// 对话编排错误。
#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("智能体运行时错误：{0}")]
    Agent(#[from] vp_agent_runtime::AgentError),

    #[error("找不到会话：{0}")]
    ConversationNotFound(String),

    #[error("找不到任务：{0}")]
    TaskNotFound(String),

    #[error("找不到这个任务对应的会话：{0}")]
    ConversationOfTaskNotFound(String),

    #[error("消息内容为空")]
    EmptyContent,

    #[error("技能服务错误：{0}")]
    Skill(#[from] crate::services::skill::SkillServiceError),

    #[error("记忆运行时错误：{0}")]
    Memory(#[from] vp_memory_runtime::MemoryError),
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

/// 一次最多带进上下文的记忆条数。
///
/// 记忆是上下文的一部分，不是全部：带太多会把这次请求撑爆，
/// 也把不相关的经验一股脑塞给模型。
const 记忆条数: usize = 5;

/// 对话编排服务。
pub struct ChatService<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 技能仓储。没挂上的话不挑技能，任务的技能版本就是空的。
    skills: Option<&'a dyn SkillRepository>,
    /// 记忆仓储。没挂上的话不检索记忆，执行上下文里的记忆选择就是空的。
    memory: Option<&'a dyn MemoryRepository>,
    /// 审计仓储。挂上之后，执行通道的每次调用都留痕。
    audits: Option<&'a dyn AuditRepository>,
    /// 用户明确指定的技能。留空就按任务类型挑。
    skill_id: Option<String>,
}

impl<'a> ChatService<'a> {
    pub fn new(env: &'a ExecutionEnv<'a>) -> Self {
        Self {
            env,
            skills: None,
            skill_id: None,
            memory: None,
            audits: None,
        }
    }

    /// 挂上审计仓储。
    ///
    /// 挂上之后，执行通道的每次调用（成了败了）都留一条 `audit_events`
    /// （`docs/kernel.md` §2.9.1）。
    pub fn with_audit(mut self, audits: &'a dyn AuditRepository) -> Self {
        self.audits = Some(audits);
        self
    }


    /// 挂上技能仓储。
    ///
    /// 挂上之后，任务会记下实际用的技能版本，
    /// 技能的工作流也会成为这次执行的计划。
    pub fn with_skills(mut self, skills: &'a dyn SkillRepository) -> Self {
        self.skills = Some(skills);
        self
    }

    /// 挂上记忆仓储。
    ///
    /// 挂上之后，这次对话会按用户说的话检索长期记忆，
    /// 选中的记忆进执行上下文（标识与版本），
    /// 正文也跟着进提示——数字人才真的「用记忆说话」。
    /// 指定用哪个技能。
    ///
    /// 留空就按任务类型挑（`SkillService::挑技能`）。
    pub fn with_skill(mut self, skill_id: Option<String>) -> Self {
        self.skill_id = skill_id;
        self
    }

    pub fn with_memory(mut self, memory: &'a dyn MemoryRepository) -> Self {
        self.memory = Some(memory);
        self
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

        // 任务标识先定下来：用户这条消息要指回这次任务，
        // 应用崩在中间时，恢复才找得到它属于哪段对话。
        let task_id = new_id("t");

        // 任务先落库：消息要指回它，外键才不会悬空
        // （`messages.task_id` 引用 `tasks.task_id`）。
        let mut task = Task::new(&conversation.person_id, &task_id, "chat")
            .map_err(|_| ChatError::EmptyContent)?;
        task.set_input(content);
        self.env.tasks.save_task(&task)?;
        // 任务建好了就说一声：界面上立刻能看到它，
        // 不用等跑完才出现（`docs/kernel.md` §9.2）。
        if let Some(events) = self.env.events {
            events.发布(&任务事件(
                事件名::任务已创建,
                &task.task_id,
                &task.person_id,
                &task.task_type,
                task.status.as_str(),
            ));
        }

        let user_message = Message::new(
            new_id("m"),
            conversation_id,
            MessageRole::User,
            content,
            下一个序号,
        )
        .map_err(|_| ChatError::EmptyContent)?
        .with_task_id(&task_id);
        self.env.conversations.append_message(&user_message)?;

        let request = self.build_request(
            &conversation.person_id,
            &task_id,
            "chat",
            content,
            对话模板版本,
        )?;

        let 结局 = self.跑任务(task, request)?;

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

    /// 恢复一个对话任务：接着上次没做完的地方跑。
    ///
    /// 依据 `docs/kernel.md` §2.6.3：应用崩在中间时，任务要能接着跑，
    /// 而不是从头再来一遍——做过的步骤复用，没做完的接着做。
    ///
    /// **已经答过的不再答一遍**：这次任务已经有数字人回复了，
    /// 说明它当时其实跑完了，只是状态没来得及落库。
    pub fn resume_task(&self, task_id: &str) -> Result<ChatOutcome, ChatError> {
        let task = self
            .env
            .tasks
            .load_task(task_id)?
            .ok_or_else(|| ChatError::TaskNotFound(task_id.to_string()))?;

        let conversation = self.找会话(task_id, &task.person_id)?;
        let conversation_id = conversation.conversation_id.clone();

        let 已有 = self.env.conversations.list_messages(&conversation_id)?;
        let 下一个序号 = 已有.last().map(|m| m.seq + 1).unwrap_or(0);

        // 已经答过就不重答：重复发同一条回复比不恢复更糟。
        if 已有
            .iter()
            .any(|m| m.role == MessageRole::Assistant && m.task_id.as_deref() == Some(task_id))
        {
            let user_message = 已有
                .iter()
                .find(|m| m.task_id.as_deref() == Some(task_id))
                .cloned()
                .unwrap_or_else(|| {
                    Message::new(
                        new_id("m"),
                        &conversation_id,
                        MessageRole::User,
                        "",
                        下一个序号,
                    )
                    .unwrap_or_else(|_| {
                        Message::new(new_id("m"), &conversation_id, MessageRole::User, "-", 0).unwrap()
                    })
                });
            let assistant_message = 已有
                .iter()
                .find(|m| m.role == MessageRole::Assistant && m.task_id.as_deref() == Some(task_id))
                .cloned()
                .expect("上面刚确认过它在");
            return Ok(ChatOutcome {
                conversation,
                user_message,
                assistant_message,
                task,
            });
        }

        let content = task.input.clone().unwrap_or_default();
        if content.trim().is_empty() {
            return Err(ChatError::EmptyContent);
        }

        let request = self.build_request(
            &task.person_id,
            &task.task_id,
            &task.task_type,
            &content,
            对话模板版本,
        )?;

        let task_id = task.task_id.clone();
        let 结局 = self.跑任务(task, request)?;

        let assistant_message = Message::new(
            new_id("m"),
            &conversation_id,
            MessageRole::Assistant,
            &结局.output,
            下一个序号,
        )
        .map_err(|_| ChatError::EmptyContent)?
        .with_task_id(&task_id)
        .with_citations(结局.claim_refs.clone());
        self.env
            .conversations
            .append_message(&assistant_message)?;

        let user_message = 已有
            .iter()
            .find(|m| m.task_id.as_deref() == Some(task_id.as_str()))
            .cloned()
            .unwrap_or_else(|| {
                Message::new(
                    new_id("m"),
                    &conversation_id,
                    MessageRole::User,
                    &content,
                    下一个序号.saturating_sub(1),
                )
                .expect("消息内容不为空")
            });

        Ok(ChatOutcome {
            conversation,
            user_message,
            assistant_message,
            task: 结局.task,
        })
    }

    /// 找出这次任务属于哪段对话。
    ///
    /// 任务与对话之间靠消息上的任务标识连着：任务本身不记会话，
    /// 应用崩在中间时只能从消息反查。
    fn 找会话(&self, task_id: &str, person_id: &str) -> Result<Conversation, ChatError> {
        for conversation in self.env.conversations.list_conversations(person_id)? {
            let 命中 = self
                .env
                .conversations
                .list_messages(&conversation.conversation_id)?
                .iter()
                .any(|m| m.task_id.as_deref() == Some(task_id));
            if 命中 {
                return Ok(conversation);
            }
        }
        Err(ChatError::ConversationOfTaskNotFound(task_id.to_string()))
    }

    /// 跑一个任务：装好工具，交给智能体运行时。
    fn 跑任务(
        &self,
        task: Task,
        request: vp_agent_runtime::ExecutionRequest,
    ) -> Result<vp_agent_runtime::ExecutionOutcome, ChatError> {
        let planner = self.env.planner();
        // 工具按注册表来：停用的工具不注册——「停用」得是真的停用。
        let mut runtime = vp_agent_runtime::AgentRuntime::new(self.env.persona, self.env.tasks, &planner);
        // 事件发布口挂上：任务跑到第几步，界面得看得见
        // （`docs/kernel.md` §9.2）。没挂上就没有事件，
        // 但任务本身照样跑完。
        if let Some(events) = self.env.events {
            runtime = runtime.with_events(events);
        }
        if self.env.工具可用(vp_domain::skill::tool::知识检索工具名) {
            runtime = runtime.with_tool(Box::new(self.env.知识检索工具()));
        }
        if self.env.工具可用(vp_domain::skill::tool::浏览网页工具名) {
            runtime = runtime.with_tool(Box::new(浏览网页工具(
                self.env.tools,
                self.skills,
                self.audits,
            )));
        }
        if self.env.工具可用(vp_domain::skill::tool::生成工具名) {
            runtime = runtime.with_tool(Box::new(生成工具::new(
                self.env.text_provider,
                self.env.artifacts,
                &self.env.assets_dir,
            )));
        }
        // **用户自己加的工具也注册进来**：它们是执行通道，
        // 一样过五道闸（`docs/kernel.md` §2.9.1）。
        for 工具 in self.env.用户工具() {
            runtime = runtime.with_tool(Box::new(用户工具执行器(
                vp_executor_runtime::user::用户工具通道::new(&工具),
                self.env.tools,
                self.skills,
                self.audits,
            )));
        }

        Ok(runtime.execute_existing(task, request)?)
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

        // 检索记忆：按用户这句话找相关长期记忆。
        // 记忆是给模型看的内容，正文也跟着进上下文。
        let 记忆 = match self.memory {
            Some(仓储) => {
                let 运行时 = vp_memory_runtime::runtime::MemoryRuntime::new(仓储);
                运行时.retrieve(person_id, user_request, &[], 记忆条数)?
            }
            None => Vec::new(),
        };

        // 挑技能：用户指定了就用他指定的，没指定就按任务类型挑。
        // 挑不到就不填——执行上下文里的技能版本该是空的。
        let 技能 = match self.skills {
            Some(仓储) => {
                let 服务 = crate::services::skill::SkillService::new(仓储);
                match self.skill_id.as_deref() {
                    Some(技能标识) => 服务.挑指定技能(技能标识)?,
                    None => 服务.挑技能(task_type)?,
                }
            }
            None => None,
        };

        // 这次执行用到的工具与版本：填进执行上下文，
        // 「本次用了哪个工具的哪一版」才答得上来。
        let 计划 = 技能
            .as_ref()
            .and_then(|选中| 选中.计划.clone())
            .unwrap_or_else(|| self.env.planner().template_of(task_type).clone());
        let tool_versions = self.env.工具版本(&计划);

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
            memory_selection: 记忆
                .iter()
                .map(|条目| vp_domain::task::MemorySelection {
                    memory_id: 条目.memory_id.clone(),
                    version: 条目.version as i64,
                })
                .collect(),
            memory_context: 记忆.iter().map(|条目| 条目.content.clone()).collect(),
            // 对话页没有「选执行上下文」这回事（`docs/ui.md` §4.2），范围就是不限。
            knowledge_scope: Vec::new(),
            skill_versions: 技能
                .as_ref()
                .map(|选中| vec![选中.引用.clone()])
                .unwrap_or_default(),
            tool_versions,
            privacy_policy_version: 隐私策略版本.to_string(),
            // 对话回复是单体模态：没有共享的内容中间层。
            content_ir_id: None,
            plan_override: 技能.and_then(|选中| 选中.计划),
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
