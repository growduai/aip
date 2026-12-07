//! 全流程实况检查：真供应方 + 语义向量检索。
//!
//! 与 `minimax_live` 的区别：那个只验「能不能调通」，这个验**整条链路**
//! 在真实凭据下走一遍：
//!
//! 1. 建一个临时实例
//! 2. 导入一条知识（会触发向量索引——用的是真嵌入模型）
//! 3. 用一个**用词不同、意思相近**的句子检索（向量那路的用武之地）
//! 4. 问一句需要那条知识的话，看真实模型的回答与引用
//!
//! **不进测试套件**：要网络、要凭据，进了 CI 就是 flaky 的来源。
//!
//! ```text
//! cargo run -p v-people-desktop --example vpeople_live
//! ```

use v_people_desktop_lib::chat::{create_conversation_of, send_message_of};
use v_people_desktop_lib::knowledge::{import_knowledge_of, search_knowledge_of, ImportKnowledgeRequest};
use v_people_desktop_lib::persona::{publish_persona_of, save_persona_draft_of};
use v_people_desktop_lib::AppState;
use vp_domain::persona::{Identity, PersonaContract, Stance, Taste, Tone};
use vp_provider::adapter::ModelAdapter;

/// 导入的知识。
///
/// 说的是「字节流 → 源程序」这件事，用的词故意偏编译器那边。
const 知识正文: &str = "逻辑解码是把目标代码的字节流还原成源程序的过程，\
    它是数据库内核的执行入口。编译期生成的机器码由逻辑解码器逐条翻译，\
    每条指令的执行都要先取到对应的源程序语义。";

/// 检索用的句子。
///
/// 与知识正文**没有任何共同的三元组**——FTS5 的 trigram 匹配不到它，
/// 关键词检索必然空手而归。说的却是同一件事：只有向量那路能捞到。
const 检索句: &str = "编译器把源码变成的那堆二进制，又怎么变回源码？";

fn main() {
    let 临时 = match tempfile::tempdir() {
        Ok(临时) => 临时,
        Err(错误) => {
            eprintln!("建临时目录失败：{错误}");
            std::process::exit(1);
        }
    };
    let root = 临时.path().join("实例");

    let state = match AppState::open(&root, "v-people") {
        Ok(state) => state,
        Err(错误) => {
            eprintln!("初始化实例失败：{错误}");
            std::process::exit(1);
        }
    };
    println!("实例：{}", state.instance.root.display());
    println!(
        "供应方：{}（多模态）/ {}（文本）/ {}（嵌入）",
        state.provider.provider_id(),
        state.text_provider.provider_id(),
        state.embedding.provider_id()
    );

    // 0. 先发布一版人格：没有生效的人格版本，对话跑不起来。
    let person_id = state.instance.person_id.clone();
    let 契约 = PersonaContract {
        schema_version: "1.0".into(),
        person_id: person_id.clone(),
        identity: Identity {
            display_name: "v-people".into(),
            positioning: "技术型数字人".into(),
            audience: vec!["技术读者".into()],
            redlines: vec!["没有来源就不下结论".into()],
            ..Default::default()
        },
        tone: Tone {
            language: "平实".into(),
            style: vec!["简洁".into()],
            forbidden_phrases: vec!["空话".into()],
            ..Default::default()
        },
        stance: Stance {
            traits: vec!["克制".into()],
            principles: vec!["先查再答".into()],
            ..Default::default()
        },
        taste: Taste {
            topics: vec!["技术".into()],
            preferred_models: vec!["MiniMax-M3.1-Flash".into()],
            ..Default::default()
        },
    };
    match save_persona_draft_of(&state, 契约) {
        Ok(草稿) => {
            if let Err(错误) = publish_persona_of(&state, &草稿.release_id, "human:owner", "eval-live") {
                eprintln!("发布人格失败：{错误}");
                std::process::exit(1);
            }
            println!("人格已发布");
        }
        Err(错误) => {
            eprintln!("存人格草稿失败：{错误}");
            std::process::exit(1);
        }
    }

    // 1. 导入知识：会顺带算向量（用的是真嵌入模型）。
    let 导入 = import_knowledge_of(
        &state,
        ImportKnowledgeRequest {
            title: "逻辑解码".into(),
            knowledge_type: "技术笔记".into(),
            content: 知识正文.into(),
            source_uri: "file:///notes/logical-decode.md".into(),
            source_locator: None,
            sensitivity: Default::default(),
            valid_from: None,
            valid_until: None,
            needs_human: None,
            // 语义核验（L2）默认关着：`None` 是「跟随全局默认」
            // （`docs/kernel.md` §2.7.4）。
            enable_semantic_verification: None,
        },
    );
    match 导入 {
        Ok(结果) => {
            println!(
                "导入完成：{} 条切片，核验 {:?}",
                结果.chunk_count, 结果.verification.decision
            );
            if let Some(警告) = &结果.vector_warning {
                println!("向量告警：{警告}");
            } else {
                println!("向量：已建成");
            }
        }
        Err(错误) => {
            eprintln!("导入失败：{错误}");
            std::process::exit(1);
        }
    }

    // 2. 检索：用词不同、意思相近的句子。
    match search_knowledge_of(&state, 检索句.into(), Some(5)) {
        Ok(命中) => {
            println!("\n检索「{检索句}」命中 {} 条：", 命中.len());
            for 一条 in &命中 {
                println!(
                    "  · {}（分数 {:.4}）{}",
                    一条.title,
                    一条.score,
                    一条.content.chars().take(28).collect::<String>()
                );
            }
            if 命中.is_empty() {
                eprintln!("一条都没命中——检索这条路有问题");
                std::process::exit(1);
            }
        }
        Err(错误) => {
            eprintln!("检索失败：{错误}");
            std::process::exit(1);
        }
    }

    // 3. 对话：真模型 + 检索到的上下文。
    let conversation = match create_conversation_of(&state, None) {
        Ok(会话) => 会话,
        Err(错误) => {
            eprintln!("开对话失败：{错误}");
            std::process::exit(1);
        }
    };
    match send_message_of(&state, conversation.conversation_id.clone(), 检索句.into()) {
        Ok(结局) => {
            println!("\n数字人回答：\n{}", 结局.assistant_message.content);
            println!(
                "\n任务 {} 的状态：{:?}",
                结局.task.task_id, 结局.task.status
            );
        }
        Err(错误) => {
            eprintln!("对话失败：{错误}");
            std::process::exit(1);
        }
    }
}
