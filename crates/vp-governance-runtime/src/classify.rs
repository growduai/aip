//! 反馈分类。
//!
//! 依据 `docs/kernel.md` §2.4.2：反馈来源记录「从哪来」，
//! 反馈分类决定「归谁管」。分类由系统判定，允许人工纠正
//! （`docs/ui.md` §4.7.4）。
//!
//! **这里是规则判定，不是模型判定。** P3 的模型供应方是本地 mock
//! 供应方（`vp_provider::MockProvider`），不联网也不做语义理解；
//! 拿它来「理解」用户到底在抱怨什么，只会得到像模像样的假结果。
//! 规则判定朴素，但每一条都说得出理由，也便于人在反馈详情里纠正。

use vp_domain::feedback::{FeedbackCategory, FeedbackOwner};

/// 分类判定的依据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 判定依据 {
    /// 命中了关键词。
    关键词 { 命中: String },
    /// 没命中任何规则。
    未命中规则,
}

/// 一次分类的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 分类结果 {
    /// 判定出来的分类。
    pub category: FeedbackCategory,
    /// 判定依据。
    pub basis: 判定依据,
}

impl 分类结果 {
    /// 这条反馈归谁管。归属由分类决定。
    pub fn owner(&self) -> FeedbackOwner {
        self.category.owner()
    }

    /// 是否命中了规则。
    ///
    /// 没命中说明这是机器的兜底判断，等人在反馈详情里纠正分类。
    pub fn 命中规则(&self) -> bool {
        matches!(self.basis, 判定依据::关键词 { .. })
    }
}

/// 一条分类规则：命中关键词就归到某个分类。
struct 分类规则 {
    category: FeedbackCategory,
    关键词: &'static [&'static str],
}

/// 反馈分类器。
pub struct 反馈分类器 {
    规则: Vec<分类规则>,
}

impl 反馈分类器 {
    /// 默认识别器。
    ///
    /// 规则的顺序就是判定的优先级：先命中先算。
    /// 合规排在最前——它一旦漏判，后面几条规则就会把它当成别的抱怨；
    /// 表达排在技术前面——「解释机制」这种话常出现在抱怨语气的话里。
    pub fn 默认识别器() -> Self {
        Self {
            规则: vec![
                分类规则 {
                    category: FeedbackCategory::Compliance,
                    关键词: &["合规", "越权", "承诺", "泄露", "隐私", "违规"],
                },
                分类规则 {
                    category: FeedbackCategory::Fact,
                    关键词: &["事实", "说错", "记错", "不准确", "数据不对"],
                },
                分类规则 {
                    category: FeedbackCategory::Stance,
                    关键词: &["立场", "原则", "不应该", "不该", "价值取向"],
                },
                分类规则 {
                    category: FeedbackCategory::Taste,
                    关键词: &["审美", "选题", "太俗", "品味", "无趣"],
                },
                分类规则 {
                    category: FeedbackCategory::Tone,
                    关键词: &["语气", "口吻", "啰嗦", "太正式", "开头", "结尾"],
                },
                分类规则 {
                    category: FeedbackCategory::Technical,
                    关键词: &["技术", "机制", "原理", "实现", "算法", "源码"],
                },
                分类规则 {
                    category: FeedbackCategory::Retrieval,
                    关键词: &["检索", "搜不到", "没搜到", "查不到", "找不到", "召回"],
                },
                分类规则 {
                    category: FeedbackCategory::Structural,
                    关键词: &["结构", "分段", "组织", "排版", "布局", "冗长"],
                },
                分类规则 {
                    category: FeedbackCategory::SessionPreference,
                    关键词: &["这次", "本次", "临时", "先这样", "回头", "眼下"],
                },
            ],
        }
    }

    /// 判定一段反馈文本的分类。
    ///
    /// 没命中任何规则时按 `session_preference` 处理：它不进入人格提案，
    /// 也就是说一条没看懂的反馈不会被变成人格变更——
    /// 等人在反馈详情里纠正分类之后，它才有去处。
    pub fn 分类(&self, 文本: &str) -> 分类结果 {
        let 文本 = 文本.trim();

        for 规则 in &self.规则 {
            for 词 in 规则.关键词 {
                if 文本.contains(词) {
                    return 分类结果 {
                        category: 规则.category,
                        basis: 判定依据::关键词 {
                            命中: (*词).to_string(),
                        },
                    };
                }
            }
        }

        分类结果 {
            category: FeedbackCategory::SessionPreference,
            basis: 判定依据::未命中规则,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 规则顺序里合规最靠前() {
        // 「有越权承诺，不该这么讲」里既有合规词也有立场词，
        // 判成合规才对——它归治理管，不该进人格提案。
        let 分类器 = 反馈分类器::默认识别器();
        let 结果 = 分类器.分类("这句话有越权承诺，不该这么讲");

        assert_eq!(结果.category, FeedbackCategory::Compliance);
    }

    #[test]
    fn 表达排在技术前面() {
        // 「解释机制」里的「机制」不该把一条抱怨语气的反馈判成技术问题。
        let 分类器 = 反馈分类器::默认识别器();
        let 结果 = 分类器.分类("开头太啰嗦，先给结论再解释机制");

        assert_eq!(结果.category, FeedbackCategory::Tone);
    }

    #[test]
    fn 判定依据说得出命中了哪个词() {
        let 分类器 = 反馈分类器::默认识别器();
        let 结果 = 分类器.分类("这个选题太俗了");

        assert_eq!(结果.category, FeedbackCategory::Taste);
        match 结果.basis {
            判定依据::关键词 { 命中 } => assert!(!命中.is_empty(), "要说得出命中了哪个词"),
            判定依据::未命中规则 => panic!("应当命中规则"),
        }
    }

    #[test]
    fn 空文本按未命中规则处理() {
        let 分类器 = 反馈分类器::默认识别器();
        let 结果 = 分类器.分类("   ");

        assert_eq!(结果.basis, 判定依据::未命中规则);
        assert_eq!(结果.category, FeedbackCategory::SessionPreference);
        assert!(!结果.命中规则());
    }
}
