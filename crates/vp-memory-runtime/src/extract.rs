//! 记忆候选提取。
//!
//! 依据 `docs/kernel.md` §2.2.5：记忆的**自动提取**允许，**自动写入**必须经人工确认。
//! 这一层只回答「哪些句子是潜在记忆」——产出的候选一律落在待确认态，
//! 进不进长期记忆由人决定。
//!
//! 依据 `docs/kernel.md` §2.2.2：记忆不承载可独立核验的外部事实。
//! 命中外部事实句式的句子归知识库，这里**不产候选**。
//!
//! 规则式提取，不调模型：本机没有可用的真实供应方，模型抽取既没法测
//! 也没法验证（与 `docs/kernel.md` §13.5 同一道理）。规则写死在这里，
//! 每条都有理由，命中哪条也说得清。
//!
//! 规则表在 `docs/kernel.md` §2.2.6，守卫逐条对着代码查。

use chrono::{DateTime, Utc};
use vp_domain::conversation::{Message, MessageRole};
use vp_domain::memory::MemoryKind;

/// 一条记忆候选。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryCandidate {
    /// 命中的规则名：稳定标识，写进事件载荷与跨文档契约。
    pub rule: String,
    /// 判定出的记忆类型（六类之一）。
    pub memory_type: MemoryKind,
    /// 置信度：反映规则强度，不是恒定的 1.0。
    pub confidence: f64,
    /// 候选内容：命中的那一句。
    pub content: String,
    /// 来源消息标识：溯源链的第一环。
    pub source_message_id: String,
    /// 来源会话标识。
    pub source_conversation_id: String,
    /// 来源消息的产生时间。
    pub occurred_at: Option<DateTime<Utc>>,
}

/// 句式：规则靠它认句子。
enum 句式 {
    /// 句中任意位置出现任一触发词即命中。
    包含(&'static [&'static str]),
    /// 「我的…是…」：以「我的」开头，且其后不远处出现「是」。
    ///
    /// 为什么单列一类：「我的偏好是先给结论」这类句子说的是用户自己的属性，
    /// 句式是「我的 + 短名词 + 是 + 值」，光靠词表凑不齐。
    我的自述,
}

impl 句式 {
    /// 是否命中。
    fn 命中(&self, 句子: &str) -> bool {
        match self {
            句式::包含(触发词) => 触发词.iter().any(|词| 句子.contains(词)),
            句式::我的自述 => match 句子.strip_prefix("我的") {
                Some(余下) => 余下.chars().take(10).any(|字| 字 == '是'),
                None => false,
            },
        }
    }
}

/// 记忆候选规则。
///
/// 顺序即优先级：一条句子只产一条候选，命中第一条命中的规则。
/// 排在前面的规则句式更明确，置信度也更高。
struct 候选规则 {
    /// 规则名：稳定标识。
    名: &'static str,
    /// 句子长什么样。
    句式: 句式,
    /// 判定出的记忆类型。
    记忆类型: MemoryKind,
    /// 置信度：反映规则强度。
    ///
    /// 用户明确开口要求的最高（0.95），只描述自己属性的最低（0.70）。
    /// 不给 1.0——那是把规则强度说成了确定。
    置信度: f64,
}

/// 外部事实规则。
///
/// 命中即**不产记忆候选**：这类句子说的是可独立核验的外部事实，
/// 归知识库（`docs/kernel.md` §2.2.2）。
struct 外部事实规则 {
    /// 规则名：稳定标识。
    名: &'static str,
    /// 句中任意位置出现任一触发词即命中。
    触发词: &'static [&'static str],
    /// 排除词：出现在触发词**之前**就不算外部事实。
    ///
    /// 为什么按位置排除：「我的 Rust 版本是 1.80」说的是用户自己的工具链，
    /// 是上下文；「Rust 的版本是 1.80」说的是外部事实，归知识库。
    /// 一刀切会把前者也误判成事实。
    排除词: &'static [&'static str],
}

/// 记忆候选规则表。
///
/// 每条都写清「为什么这么定」——判定型规则最容易出的是「说不清为什么」。
const 候选规则: &[候选规则] = &[
    候选规则 {
        名: "显式记住",
        句式: 句式::包含(&["记住", "记一下", "记下来", "帮我记", "备忘", "remember"]),
        记忆类型: MemoryKind::Context,
        置信度: 0.95,
    },
    候选规则 {
        名: "偏好陈述",
        句式: 句式::包含(&[
            "我喜欢",
            "我讨厌",
            "我不喜欢",
            "我偏好",
            "我的偏好是",
            "我最爱",
            "i prefer",
            "i like",
            "i dislike",
        ]),
        记忆类型: MemoryKind::Preference,
        置信度: 0.90,
    },
    候选规则 {
        名: "长期要求",
        句式: 句式::包含(&[
            "以后都",
            "以后请",
            "以后一律",
            "以后记得",
            "从今以后",
            "今后",
            "from now on",
            "going forward",
        ]),
        记忆类型: MemoryKind::Preference,
        置信度: 0.85,
    },
    候选规则 {
        名: "项目背景",
        句式: 句式::包含(&[
            "我在做",
            "我在写",
            "我在开发",
            "我在搞",
            "我的项目",
            "我负责",
            "i'm working on",
            "i am working on",
            "i'm building",
        ]),
        记忆类型: MemoryKind::Project,
        置信度: 0.85,
    },
    候选规则 {
        名: "工具上下文",
        句式: 句式::包含(&["我在用", "我用的是", "我在用的", "i'm using", "i am using"]),
        记忆类型: MemoryKind::Context,
        置信度: 0.80,
    },
    候选规则 {
        名: "反复做法",
        句式: 句式::包含(&["我通常", "我一般", "我习惯", "我都是", "i usually", "i tend to"]),
        记忆类型: MemoryKind::Experience,
        置信度: 0.70,
    },
    候选规则 {
        名: "自述属性",
        句式: 句式::我的自述,
        记忆类型: MemoryKind::Context,
        置信度: 0.70,
    },
];

/// 外部事实规则表。
///
/// 命中即不产候选：可独立核验的外部事实归知识库（`docs/kernel.md` §2.2.2）。
const 外部事实规则: &[外部事实规则] = &[
    外部事实规则 {
        名: "版本事实",
        触发词: &["版本是", "版本为", "最新版", "版本号", "版本更新到"],
        排除词: &["我的"],
    },
    外部事实规则 {
        名: "官方文档",
        触发词: &["官方文档", "官方说明", "文档里说", "文档写道", "文档中提到"],
        排除词: &[],
    },
    外部事实规则 {
        名: "第三方陈述",
        触发词: &["据说", "据报道", "消息称", "新闻报道", "有报道称"],
        排除词: &[],
    },
];

/// 短句门槛（按字符数）。
///
/// 太短的句子没有可记的内容——「好的」「嗯」「谢谢」不是记忆。
const 最短句长: usize = 4;

/// 长句门槛（按字符数）。
///
/// 超过这个长度，置信度再降一档：长句里真正想记的那部分不明确。
const 长句门槛: usize = 40;

/// 长句的置信度折扣。
const 长句折扣: f64 = 0.05;

/// 从消息里提取记忆候选。
///
/// 只看**用户消息**：记忆是「我经历过什么」，说的是用户自己的经历与取向。
/// 数字人自己的回复是它的话，不是用户的记忆，不该进记忆库。
///
/// 重复的内容只产一条：同一句话在一次会话里说两遍，
/// 候选也只该有一条。
pub fn 提取候选(消息列表: &[Message]) -> Vec<MemoryCandidate> {
    let mut 结果: Vec<MemoryCandidate> = Vec::new();
    let mut 已见过: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for 消息 in 消息列表 {
        if 消息.role != MessageRole::User {
            continue;
        }

        for 句子 in 切句(&消息.content) {
            let 候选 = match 判定(&句子, 消息) {
                Some(候选) => 候选,
                None => continue,
            };
            if !已见过.insert(候选.content.clone()) {
                continue;
            }
            结果.push(候选);
        }
    }

    结果
}

/// 判定一句话是不是潜在记忆。
///
/// 先判外部事实，再判候选规则：外部事实优先，
/// 因为「归知识库」是硬边界，而候选规则之间只是优先级差别。
fn 判定(句子: &str, 消息: &Message) -> Option<MemoryCandidate> {
    if 命中外部事实(句子).is_some() {
        return None;
    }

    let 小写 = 句子.to_lowercase();
    let 规则 = 候选规则.iter().find(|规则| 规则.句式.命中(&小写))?;

    let 置信度 = if 句子.chars().count() > 长句门槛 {
        (规则.置信度 - 长句折扣).max(0.0)
    } else {
        规则.置信度
    };

    Some(MemoryCandidate {
        rule: 规则.名.to_string(),
        memory_type: 规则.记忆类型,
        confidence: 置信度,
        content: 句子.to_string(),
        source_message_id: 消息.message_id.clone(),
        source_conversation_id: 消息.conversation_id.clone(),
        occurred_at: Some(消息.created_at),
    })
}

/// 是不是可独立核验的外部事实。
///
/// 命中返回规则名，不命中返回 None。
fn 命中外部事实(句子: &str) -> Option<&'static str> {
    let 小写 = 句子.to_lowercase();
    for 规则 in 外部事实规则 {
        for 触发词 in 规则.触发词 {
            let Some(位置) = 小写.find(触发词) else {
                continue;
            };
            // 排除词出现在触发词之前，说明说的是「我自己的…」，不算外部事实。
            if 规则.排除词.iter().any(|词| 小写[..位置].contains(词)) {
                continue;
            }
            return Some(规则.名);
        }
    }
    None
}

/// 切句。
///
/// 中文按句号类标点切；英文的句点只在「前后都不是数字」时切——
/// 「版本是 1.80」不能被切成两半。
///
/// 疑问句直接丢掉：提问不是陈述，提不出「我经历过什么」。
fn 切句(正文: &str) -> Vec<String> {
    let 字符: Vec<char> = 正文.chars().collect();
    let mut 结果: Vec<String> = Vec::new();
    let mut 当前 = String::new();

    for (下标, 字) in 字符.iter().enumerate() {
        match 字 {
            '？' | '?' => {
                // 疑问句不产候选：连同已经攒下的内容一起丢掉，
                // 否则问句的前半截会漏进下一句。
                当前.clear();
            }
            '。' | '！' | '；' | '!' | ';' | '…' | '\n' => {
                收句(&mut 结果, &mut 当前);
            }
            '.' => {
                let 前一个是数字 = 下标
                    .checked_sub(1)
                    .and_then(|前| 字符.get(前))
                    .map(|字| 字.is_ascii_digit())
                    .unwrap_or(false);
                let 后一个是数字 = 字符
                    .get(下标 + 1)
                    .map(|字| 字.is_ascii_digit())
                    .unwrap_or(false);
                if 前一个是数字 && 后一个是数字 {
                    当前.push(*字);
                } else {
                    收句(&mut 结果, &mut 当前);
                }
            }
            _ => 当前.push(*字),
        }
    }
    收句(&mut 结果, &mut 当前);

    结果
}

/// 收一句：去掉首尾空白与句末标点，太短的丢掉。
fn 收句(结果: &mut Vec<String>, 当前: &mut String) {
    let 句子 = 当前.trim().trim_end_matches(['，', ',', '、', '：', ':']).to_string();
    当前.clear();

    if 句子.chars().count() < 最短句长 {
        return;
    }
    // 「你喜欢咖啡吗」这种疑问句没有问号也要丢掉。
    if 句子.ends_with('吗') || 句子.ends_with('呢') {
        return;
    }
    结果.push(句子);
}
