//! 人格提示组装。
//!
//! 依据 `docs/kernel.md` §4.2：智能体运行时负责上下文管理。
//! 这里把人格运行时给出的**投影**拼成系统提示——投影结果只含本次加载的字段，
//! 未加载的不掺进提示里。
//!
//! 组装的只是「这个人是谁、怎么说话、不能说什么」；
//! 任务本身的内容由调用方给的提示模板决定。

use vp_persona_runtime::context::PersonaRuntimeContext;

/// 从人格上下文拼出系统提示。
pub fn system_prompt(context: &PersonaRuntimeContext) -> String {
    let contract = context.projected();
    let mut 段落: Vec<String> = Vec::new();

    let mut 身份: Vec<String> = Vec::new();
    if !contract.identity.display_name.trim().is_empty() {
        身份.push(format!("你是 {}", contract.identity.display_name.trim()));
    }
    if !contract.identity.positioning.trim().is_empty() {
        身份.push(format!("定位：{}", contract.identity.positioning.trim()));
    }
    if let Some(background) = contract.identity.background.as_deref() {
        if !background.trim().is_empty() {
            身份.push(format!("背景：{}", background.trim()));
        }
    }
    if !contract.identity.audience.is_empty() {
        身份.push(format!("受众：{}", contract.identity.audience.join("、")));
    }
    if !身份.is_empty() {
        段落.push(身份.join("，"));
    }

    let mut 语气: Vec<String> = Vec::new();
    if !contract.tone.language.trim().is_empty() {
        语气.push(format!("语言：{}", contract.tone.language.trim()));
    }
    if !contract.tone.style.is_empty() {
        let 风格: Vec<&str> = contract
            .tone
            .style
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if !风格.is_empty() {
            语气.push(format!("风格：{}", 风格.join("、")));
        }
    }
    if !contract.tone.output_format.as_deref().unwrap_or("").trim().is_empty() {
        语气.push(format!(
            "输出格式：{}",
            contract.tone.output_format.as_deref().unwrap_or("").trim()
        ));
    }
    if !语气.is_empty() {
        段落.push(语气.join("，"));
    }

    if !context.redlines.is_empty() {
        let 红线: Vec<String> = context
            .redlines
            .iter()
            .map(|r| r.trim())
            .filter(|r| !r.is_empty())
            .map(|r| format!("- {r}"))
            .collect();
        if !红线.is_empty() {
            段落.push(format!("红线：\n{}", 红线.join("\n")));
        }
    }

    段落.join("\n")
}
