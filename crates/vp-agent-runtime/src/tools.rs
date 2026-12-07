//! 工具接口。
//!
//! 智能体在执行步骤时调用的是「工具」：知识检索、记忆检索、模型生成、
//! 质量检查都是工具。智能体运行时只认这个接口，具体工具由调用方装进来，
//! 因此本层不需要知道任何具体能力的实现。

use vp_domain::artifact::KnowledgeClaimRef;
use vp_persona_runtime::context::PersonaRuntimeContext;

use crate::runtime::ExecutionRequest;

/// 工具错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("工具 {0} 不存在")]
    NotFound(String),

    #[error("工具 {name} 执行失败：{reason}")]
    Failed { name: String, reason: String },

    /// 工具要等外部的东西回来：有人点头，或者外面系统给结果。
    ///
    /// **这不是失败**：任务得停在「等工具」上，等东西到了再接着跑
    /// （`docs/kernel.md` §2.6.1 的 `waiting_tool`）。
    #[error("工具 {name} 要等外部确认或结果：{reason}")]
    NeedsApproval { name: String, reason: String },
}

/// 工具的输出。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolOutput {
    /// 文本输出。会传给后面的步骤。
    pub output: String,
    /// 这一步引用了哪几条知识条目。
    ///
    /// 检索类工具会填；生成类工具把它带进溯源，
    /// 回答里引用的来源因此能追到具体切片。
    pub claim_refs: Vec<KnowledgeClaimRef>,
}

/// 工具执行时能看到的上下文。
///
/// 人格上下文是从人格运行时拿到的**投影**结果，智能体运行时只是转交，
/// 不自己拼另一套人格定义。
pub struct ToolContext<'a> {
    /// 本次执行请求。
    pub request: &'a ExecutionRequest,
    /// 人格上下文。
    pub persona: &'a PersonaRuntimeContext,
    /// 前面步骤的输出。
    pub history: &'a [String],
    /// 前面步骤引用到的知识条目。
    pub claim_refs: &'a [KnowledgeClaimRef],
    /// 拼好的系统提示。
    pub system_prompt: &'a str,
}

/// 智能体在执行步骤时能调用的外部能力。
///
/// 生命周期是工具借用外部资源的范围——检索工具要借检索仓储，
/// 生成工具要借产物仓储与资产目录。
///
/// 这里不要求 `Send + Sync`：P3 的执行是同步的，
/// 而仓储实现未必跨线程安全——`rusqlite::Connection` 就不是 `Sync`。
/// 强制这个约束只会逼着存储层绕开自己的连接模型。
pub trait Tool<'a> {
    /// 工具名。计划里按名字引用。
    fn name(&self) -> &str;

    /// 幂等键：同样的输入重跑不会造成额外副作用。
    ///
    /// 有键的步骤可以在恢复时自动重跑，没有键的步骤要人工处理
    /// （`docs/kernel.md` §2.6.3）。
    fn idempotency_key(&self, input: &str) -> Option<String> {
        let _ = input;
        None
    }

    /// 执行。
    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError>;
}
