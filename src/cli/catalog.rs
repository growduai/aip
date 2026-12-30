//! `aip capabilities`：能力目录 = 命令表的机器可读视图。
//!
//! 铁律「目录是命令表的视图，禁止手写第二份清单」的落法：命令组 id 与摘要
//! **从 clap 命令树现读**（`Cli::command()`），本模块不重复登记任何命令名；
//! 契约四格是能力元数据（单一出处），守卫测试保证它与命令树一一对应、不漂移。

use clap::{Command, CommandFactory};
use serde_json::{json, Value};

use super::Cli;

/// 契约四格。approval 用 aip 自己的 L0–L3 词汇（aip 的既有契约）。
struct Meta {
    id: &'static str,
    inputs: &'static str,
    outputs: &'static str,
    idempotency: &'static str,
    approval: &'static str,
}

const META: &[Meta] = &[
    Meta {
        id: "workshop",
        inputs: "人物 model.json 或 Studio 素材包、本地素材、制作参数",
        outputs: "检查报告、编辑模型、试读文本、声音分析、图片或品牌视频",
        idempotency: "doctor,measure=read-only / unpack=once / render=overwrite",
        approval: "本地制作按子命令写文件，联网生成须 --allow-remote",
    },
    Meta {id:"code", inputs:"--person、项目名和可选的 --confirm 快照摘要", outputs:"Python 文件摘要、Git 状态与受控测试报告", idempotency:"快照只读，确认后运行临时副本",approval:"L2 --confirm"},
    Meta{id:"goal",inputs:"--person、目标文件和来源文档",outputs:"工作计划、任务和验收证据",idempotency:"按目标版本推进",approval:"L1 本地任务，外部提交不支持"},
    Meta {
        id: "asset",
        inputs: "素材文件（--person 归属；--kind/--license/--notes）",
        outputs: "assets 行 + 对象库 objects/<hash>（登记事实，不含素材本体）",
        idempotency:
            "add=once（同 (person, 哈希) 幂等返回既有行） / list,show=read-only / remove=overwrite",
        approval: "L1（登记）；remove 须 --yes",
    },
    Meta {
        id: "workspace",
        inputs: "工作区路径",
        outputs: "工作区（aip.sqlite + config/ + objects/）",
        idempotency: "init=once / status,backup=read-only / restore=overwrite",
        approval: "L0；restore 覆盖须确认（L3）",
    },
    Meta {
        id: "person",
        inputs: "姓名与身份字段 / 导出包",
        outputs: "people 行 + 时间线提交 DAG",
        idempotency: "create=once / commit=once / export,history=read-only / import=once",
        approval: "L0；import 覆盖须确认",
    },
    Meta {
        id: "model",
        inputs: "profile 配置（provider/endpoint/model/凭据）",
        outputs: "model_profiles 行",
        idempotency: "configure=overwrite / list,test=read-only",
        approval: "L0（凭据不回显）",
    },
    Meta {
        id: "conversation",
        inputs: "conversation_id",
        outputs: "conversations + messages 行",
        idempotency: "list,show,resume=read-only / delete=overwrite",
        approval: "L0；delete 须确认",
    },
    Meta {
        id: "document",
        inputs: "授权目录 / 文档文件 / PatchSet JSON",
        outputs: "documents + document_revisions + 知识索引",
        idempotency: "workspace,add=once / patch=overwrite(草稿区)",
        approval: "L0–L2（覆盖/删除走 L3 逐项审批）",
    },
    Meta {
        id: "task",
        inputs: "目标与步骤 JSON",
        outputs: "tasks + task_steps + approval_requests",
        idempotency: "create=once / resume=overwrite / resolve=overwrite / cancel=once",
        approval: "L0–L3（按步骤审批分级）",
    },
    Meta {
        id: "learn",
        inputs: "学习资料与用户反馈",
        outputs: "learning_activities + memory_candidates",
        idempotency: "start=once / list=read-only / review=overwrite(候选生效)",
        approval: "L0–L2（候选经人审才生效）",
    },
    Meta {
        id: "media",
        inputs: "供应商配置（endpoint/api-key/models）",
        outputs: "config/models.json",
        idempotency: "add=overwrite / list,show=read-only",
        approval: "L0（api-key 明文存工作区配置，决策 D17）",
    },
    Meta {
        id: "provider",
        inputs: "工作区供应商及模型配置",
        outputs: "脱敏列表、能力、检查结果",
        idempotency: "add=once / list,capabilities,test=read-only",
        approval: "L1；test 可能发送测试请求",
    },
    Meta {
        id: "narration",
        inputs: "person + task + 已审口播；外部 TTS 调用须 allow_remote",
        outputs: "narration_candidates + 对象库音频；accept 后写入 script_recordings",
        idempotency: "generate=复用同请求 pending 候选，force=once / list,show,preview=read-only / reject,accept=once",
        approval: "L2：生成须显式授权，音频须人工确认",
    },
    Meta {
        id: "production",
        inputs: "person + UTF-8 来源文件；已配置且启用的 aiv",
        outputs: "productions 行 + 任务/配音/分镜/成片对象与导出文件",
        idempotency: "create=同一来源进行中记录唯一 / status,list,doctor=read-only / resume=断点推进 / export=create-new",
        approval: "L2：脚本、配音候选和成片导出均有人工门",
    },
    Meta {
        id: "presentation",
        inputs: "person + channel + provider",
        outputs: "presentations 行（随 Person 提交版本化）",
        idempotency: "show=read-only / configure=overwrite",
        approval: "L1",
    },
    Meta {
        id: "persona",
        inputs: "Markdown 契约文件（persona edit --from）",
        outputs: "persona_revisions（draft/proposed/published）",
        idempotency: "edit=once(draft) / show,history=read-only / publish=overwrite(旧发布降级)",
        approval: "L0；publish 即批准（同一时刻仅一份 published）",
    },
    Meta {
        id: "artifact",
        inputs: "artifact_id",
        outputs: "产物记录 + 溯源链",
        idempotency: "read-only",
        approval: "L0",
    },
    Meta {
        id: "speak",
        inputs: "person + 文本 + 供应商（缺省用 presentation 绑定）",
        outputs: "音频产物（对象存储 + artifacts）",
        idempotency: "once（每次生成新产物，不覆盖身份源素材）",
        approval: "L0",
    },
    Meta {
        id: "image",
        inputs: "person + 提示词 + 供应商",
        outputs: "图片产物（对象存储 + artifacts）",
        idempotency: "once",
        approval: "L0",
    },
    Meta {
        id: "video",
        inputs: "person + 提示词 + 供应商 + timeout",
        outputs: "视频产物（供应商侧异步任务）",
        idempotency: "once（提交任务；video-poll 恢复等待）",
        approval: "L0",
    },
    Meta {
        id: "video-poll",
        inputs: "person + task_id + 供应商",
        outputs: "任务状态 / 产物检索",
        idempotency: "read-only",
        approval: "L0",
    },
    Meta {
        id: "skill",
        inputs: "person",
        outputs: "skills 行（Person 私有）",
        idempotency: "list,show=read-only / practice,evaluate=once",
        approval: "L0–L2（master 生效须确认）",
    },
    Meta {
        id: "evaluate",
        inputs: "person + suite（可带 artifact）",
        outputs: "evaluation_runs",
        idempotency: "once / run --auto 内部断言只读",
        approval: "L0",
    },
    Meta {
        id: "eval-auto",
        inputs: "person + suite + model profile",
        outputs: "全自动评测报告（产物）",
        idempotency: "once",
        approval: "L0",
    },
    Meta {
        id: "chat",
        inputs: "person + 消息（单轮或 REPL）",
        outputs: "会话回复 + 带来源草稿（draft.create / patch.propose 经工具）",
        idempotency: "once（每回合新消息）",
        approval: "L0；对话内写动作按对应能力的审批分级",
    },
    Meta {
        id: "capabilities",
        inputs: "无",
        outputs: "能力目录 JSON（本命令自身）",
        idempotency: "read-only",
        approval: "L0",
    },
    Meta {
        id: "capability",
        inputs: "能力目录与 protocol v1 请求 JSON",
        outputs: "发现报告或经校验的能力调用回执与产物",
        idempotency: "discover,list=read-only / install=once / invoke=once（调用方负责幂等键）",
        approval: "L0（本地可信程序；能力权限策略仍待接入）",
    },
    Meta {
        id: "doctor",
        inputs: "工作区路径（可选 --person 聚焦）",
        outputs: "体检报告（只报告，不修改）",
        idempotency: "read-only",
        approval: "L0",
    },
];

/// 生成能力目录。命令组 id 与摘要全部来自 clap 命令树。
pub fn catalog_json() -> Value {
    let root = Cli::command();
    let mut entries = Vec::new();
    for group in root.get_subcommands() {
        let id = group.get_name().to_string();
        let Some(m) = META.iter().find(|m| m.id == id) else {
            // 运行时兜底：缺四格的组不进目录（守卫测试会让 CI 红，先于此处暴露）
            continue;
        };
        let mut commands = Vec::new();
        collect_paths(group, group.get_name(), &mut commands);
        // 叶子顶层命令（speak / chat / doctor 等）的 commands 就是它自己
        if commands.is_empty() {
            commands.push(id.clone());
        }
        entries.push(json!({
            "id": id,
            "summary": group.get_about().map(|s| s.to_string()).unwrap_or_default(),
            "commands": commands,
            "inputs": m.inputs,
            "outputs": m.outputs,
            "idempotency": m.idempotency,
            "approval": m.approval,
            "interface": {"json_envelope": true, "exit_code_tier": 8},
        }));
    }
    json!({"schema_version": 1, "capabilities": entries})
}

fn collect_paths(cmd: &Command, prefix: &str, out: &mut Vec<String>) {
    for sub in cmd.get_subcommands() {
        let path = format!("{prefix} {}", sub.get_name());
        if sub.has_subcommands() {
            collect_paths(sub, &path, out);
        } else {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 守卫：META 恰好覆盖全部顶层命令组——多了（id 拼写漂移）少了（新命令组缺四格）都红。
    #[test]
    fn meta_covers_every_top_level_group() {
        let root = Cli::command();
        let clap_ids: Vec<String> = root
            .get_subcommands()
            .map(|c| c.get_name().to_string())
            .collect();
        assert_eq!(
            clap_ids.len(),
            META.len(),
            "顶层命令组数（{}）与 META 条数（{}）不一致",
            clap_ids.len(),
            META.len()
        );
        for id in &clap_ids {
            assert!(
                META.iter().any(|m| m.id == id),
                "命令组 {id} 缺契约四格元数据"
            );
        }
        for m in META {
            assert!(
                clap_ids.iter().any(|c| c == m.id),
                "META id {} 不在命令树里（拼写漂移）",
                m.id
            );
        }
    }

    /// 守卫：四格不得为空——目录是契约，空格子等于没写完。
    #[test]
    fn meta_fields_all_non_empty() {
        for m in META {
            assert!(!m.inputs.is_empty(), "{}.inputs 为空", m.id);
            assert!(!m.outputs.is_empty(), "{}.outputs 为空", m.id);
            assert!(!m.idempotency.is_empty(), "{}.idempotency 为空", m.id);
            assert!(!m.approval.is_empty(), "{}.approval 为空", m.id);
        }
    }
}
