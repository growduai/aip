//! 计划与依赖。
//!
//! 依据 `docs/kernel.md` §2.6.2（依赖是显式的、计划有版本也有摘要）
//! 与 §2.6.4（计划先给人看，批准了才跑）。
//!
//! **计划与任务是两件事**：计划是短期、可重算的审批对象（跑之前给人看的
//! 那个东西），任务是已启动、有恢复语义的执行对象。计划在这里是值对象——
//! 它不落库，落库的是「这笔计划批没批、批的是哪一版」。
//!
//! **依赖的算法只有这一处**：上游与后继各算一次，别处自己算一遍，
//! 两边对不上，「重跑一步波及到哪」就没人答得上来。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 步骤之间的依赖：步骤名 → 它依赖的上游步骤名。
///
/// **依赖是显式的**：排在后面不等于依赖前面——没有依赖的两步可以并行，
/// 也不该因为「碰巧排得靠后」就被作废（`docs/kernel.md` §2.6.2）。
pub type 依赖表 = Vec<(String, Vec<String>)>;

/// 沿依赖图找后继（传递闭包）。
///
/// **为什么算闭包而不是一层**：A 依赖上游、B 依赖 A、C 依赖 B——
/// 动了 A，C 的输入也跟着换过了。只算一层就会漏掉 C，
/// 让「上一版的结果」继续冒充这次的事实。
///
/// **起点自己不在结果里**：重跑的那一步不是后继，它是**又试了一次**
/// （旧行由尝试号区分，`docs/kernel.md` §2.6.2）。
///
/// **有环也不怕**：走过的点不再走，闭包算得完。
pub fn 后继闭包(依赖: &依赖表, 起点: &str) -> Vec<String> {
    let mut 结果: Vec<String> = Vec::new();
    let mut 已看: Vec<String> = vec![起点.to_string()];
    let mut 待看: Vec<String> = vec![起点.to_string()];

    while let Some(当前) = 待看.pop() {
        for (名字, 上游) in 依赖 {
            if 上游.iter().any(|项| 项 == &当前) && !已看.contains(名字) {
                已看.push(名字.clone());
                结果.push(名字.clone());
                待看.push(名字.clone());
            }
        }
    }
    结果
}

/// 依赖表不合规矩。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 依赖错误 {
    /// 这一步依赖的上游不在计划里：它永远等不到那个上游完成。
    #[error("步骤「{步骤}」依赖的「{上游}」不在计划里")]
    上游不在计划 { 步骤: String, 上游: String },
    /// 依赖成环：环上的每一步都在等别人，谁也不会先动。
    #[error("步骤依赖成环，「{0}」在环上")]
    成环(String),
}

/// 验证一份依赖表：上游都得在计划里，且不许成环。
///
/// **为什么在跑之前验**：依赖写错的计划，跑到一半才暴露——某一步永远
/// 等不到它的上游，任务就卡在「还有步骤没跑」。上来先验一遍，
/// 错的计划连第一步都不该起。
///
/// **环怎么找**：从每个步骤沿上游往回走，走回自己就是环；
/// 走过的点不再走，有环也算得完。
pub fn 验证依赖(依赖: &依赖表) -> Result<(), 依赖错误> {
    for (名, 上游) in 依赖 {
        for 项 in 上游 {
            if !依赖.iter().any(|(名, _)| 名 == 项) {
                return Err(依赖错误::上游不在计划 {
                    步骤: 名.clone(),
                    上游: 项.clone(),
                });
            }
        }
    }
    for (名, 上游) in 依赖 {
        let mut 已看: Vec<&str> = vec![名];
        let mut 待看: Vec<&str> = 上游.iter().map(String::as_str).collect();
        while let Some(当前) = 待看.pop() {
            if 当前 == 名.as_str() {
                return Err(依赖错误::成环(名.clone()));
            }
            if 已看.contains(&当前) {
                continue;
            }
            已看.push(当前);
            if let Some((_, 再上游)) = 依赖.iter().find(|(名, _)| 名 == 当前) {
                待看.extend(再上游.iter().map(String::as_str));
            }
        }
    }
    Ok(())
}

/// 按依赖图挑出**现在就能跑**的步骤。
///
/// **「能跑」只认依赖，不认位置**：排在前面的步骤没完成，
/// 不挡不依赖它的步骤——没有依赖的两步可以并行
/// （`docs/kernel.md` §2.6.2）。调度器拿它决定这一波跑哪几步，
/// **算法只有这一处**：调度器自己再数一遍位置，并行就名存实亡。
///
/// `待跑` 是还没跑的步骤名（按要跑的顺序给）；`已完成` 是已经有结果的
/// 步骤名。返回 `待跑` 里依赖全部满足的那些，保持给的顺序。
/// 依赖表里没有的步骤当没有依赖——缺条目的表按「谁都不挡」算，
/// 挡不挡是表里写得清的事。
pub fn 就绪步骤(依赖: &依赖表, 待跑: &[String], 已完成: &[String]) -> Vec<String> {
    待跑
        .iter()
        .filter(|名| match 依赖.iter().find(|(表名, _)| 表名 == *名) {
            Some((_, 上游)) => 上游.iter().all(|项| 已完成.contains(项)),
            None => true,
        })
        .cloned()
        .collect()
}

/// 沿依赖图找上游（传递闭包）。
///
/// **方向跟 [`后继闭包`] 相反**：上游是「这一步的输入来自谁」，
/// 后继是「这一步的输出喂给谁」。重跑一步时，
/// 上游的产物是这次要用的输入——它们没重跑，结果还是上一次的；
/// 后继的产物作废了，因为它们的输入换过了（`docs/kernel.md` §2.6.2）。
///
/// **起点自己不在结果里**：这一步依赖谁，不等于它依赖自己。
pub fn 上游闭包(依赖: &依赖表, 起点: &str) -> Vec<String> {
    let mut 结果: Vec<String> = Vec::new();
    let mut 已看: Vec<String> = vec![起点.to_string()];
    let mut 待看: Vec<String> = vec![起点.to_string()];

    while let Some(当前) = 待看.pop() {
        for (名字, 上游) in 依赖 {
            if 名字 == &当前 {
                for 项 in 上游 {
                    if !已看.contains(项) {
                        已看.push(项.clone());
                        结果.push(项.clone());
                        待看.push(项.clone());
                    }
                }
            }
        }
    }
    结果
}

/// 计划里的一步。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 计划步骤 {
    /// 步骤名。与技能工作流里的名字逐字一致。
    pub name: String,
    /// 这一步依赖哪几步（上游步骤名）。
    pub depends_on: Vec<String>,
    /// 这一步调哪个通道（引擎）。
    pub channel: String,
    /// 这一步的产物在通道输出里是哪个键。
    pub artifact_key: String,
    /// 这一步有没有对外副作用（发到外面去、撤不回来）。
    ///
    /// **这是要不要人点头的分水岭**：计划里全在本地做的，
    /// 按产品策略可以直接跑；有一步发出去的，就得人点头
    /// （`docs/kernel.md` §2.6.4）。
    pub external: bool,
}

/// 一份计划：跑之前给人看的那个东西。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 计划 {
    /// 这次要做什么。
    pub goal: String,
    /// 步骤，按要跑的顺序排。
    pub steps: Vec<计划步骤>,
    /// 第几版计划。
    ///
    /// **版本号是人写的**：改了计划要把版本号加一，
    /// 它不会自己涨（`docs/kernel.md` §2.6.2）。
    pub version: i64,
    /// 计划内容的摘要。
    ///
    /// **自己算，不许外面塞进来**：摘要认的是内容，
    /// 外面塞一个值进来，就成了「说是哪一版就是哪一版」。
    pub digest: String,
}

impl 计划 {
    /// 造一份计划，摘要自己算。
    pub fn new(goal: impl Into<String>, steps: Vec<计划步骤>, version: i64) -> Self {
        let mut 计划 = Self {
            goal: goal.into(),
            steps,
            version,
            digest: String::new(),
        };
        计划.digest = 计划摘要(&计划);
        计划
    }

    /// 这份计划的依赖表。
    pub fn 依赖表(&self) -> 依赖表 {
        self.steps
            .iter()
            .map(|步| (步.name.clone(), 步.depends_on.clone()))
            .collect()
    }

    /// 这份计划要不要人点头。
    ///
    /// **口径只有这一条**：计划里有一步对外的步骤就要人点头。
    /// 别的理由（贵不贵、跑不跑得完）都不算数——
    /// 要人点头就得说得清为什么，多几条口径就没人说得清了
    /// （`docs/kernel.md` §2.6.4）。
    pub fn 要人点头(&self) -> bool {
        self.steps.iter().any(|步| 步.external)
    }
}

/// 计划内容的摘要。
///
/// **认的是内容**：步骤、依赖、通道、产物或对外标记改了，摘要就变；
/// 只改版本号，摘要不变——摘要说明的是「跑的是哪一套步骤」，
/// 不是「这是第几次改的」（`docs/kernel.md` §2.6.2）。
///
/// **算法只有这一处**：别处自己拼一份摘要，两边就会算出不一样的值，
/// 任务再说不出自己跑的是哪一版计划。
pub fn 计划摘要(计划: &计划) -> String {
    let mut 文本 = String::new();
    文本.push_str(&计划.goal);
    for 步 in &计划.steps {
        文本.push('\n');
        文本.push_str(&步.name);
        文本.push('|');
        文本.push_str(&步.depends_on.join(","));
        文本.push('|');
        文本.push_str(&步.channel);
        文本.push('|');
        文本.push_str(&步.artifact_key);
        文本.push('|');
        文本.push_str(if 步.external { "对外" } else { "本地" });
    }
    vp_common::文本摘要(&文本)
}

/// 计划审批的决定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum 审批决定 {
    /// 批了。
    Approved,
    /// 驳回了。
    Rejected,
}

/// 一笔计划审批。
///
/// **记的是「批的是哪一版」**：光记「批过了」不够——
/// 计划改了以后，旧的那笔批还在，它批的却是另一份计划
/// （`docs/kernel.md` §2.6.4）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 计划审批 {
    /// 批还是驳回。
    pub decision: 审批决定,
    /// 批的时候看到的那一版计划的摘要。
    pub plan_digest: String,
    /// 批的时候看到的那一版计划的版本号。
    pub plan_version: i64,
    /// 谁点的：人名，或者「产品策略」（按策略自动批的）。
    pub decided_by: String,
    /// 什么时候点的。
    pub decided_at: DateTime<Utc>,
    /// 为什么批，或者为什么不批。
    pub reason: String,
}

impl 计划审批 {
    /// 记一笔批准。
    pub fn 批准(计划: &计划, 谁: &str, 理由: &str) -> Self {
        Self {
            decision: 审批决定::Approved,
            plan_digest: 计划.digest.clone(),
            plan_version: 计划.version,
            decided_by: 谁.to_string(),
            decided_at: Utc::now(),
            reason: 理由.to_string(),
        }
    }

    /// 记一笔驳回。
    pub fn 驳回(计划: &计划, 谁: &str, 理由: &str) -> Self {
        Self {
            decision: 审批决定::Rejected,
            plan_digest: 计划.digest.clone(),
            plan_version: 计划.version,
            decided_by: 谁.to_string(),
            decided_at: Utc::now(),
            reason: 理由.to_string(),
        }
    }

    /// 这笔批准还对得上现在这份计划吗。
    ///
    /// **摘要与版本都要对**：改了关键字段摘要就变；版本号是人写的，
    /// 人加了一版就是「这是新一版」，旧的批自然不算数
    /// （`docs/kernel.md` §2.6.4）。
    ///
    /// **重算摘要，不信缓存**：`计划.digest` 是构造时算好的缓存，
    /// 内容改了缓存不会自己跟——审批闸认的是内容，不是那串缓存；
    /// 拿缓存对缓存，改了对外标记的旧批准还能蒙混过关。
    ///
    /// **驳回不算批准**：驳回的那笔不许拿去跑。
    pub fn 对得上(&self, 计划: &计划) -> bool {
        self.decision == 审批决定::Approved
            && self.plan_digest == 计划摘要(计划)
            && self.plan_version == 计划.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一条计划：三步，一路依赖下去。
    fn 计划样例() -> 计划 {
        计划::new(
            "写一篇稿子、编译成图文、出一支片子",
            vec![
                计划步骤 {
                    name: "写母稿".to_string(),
                    depends_on: vec![],
                    channel: "draft.write".to_string(),
                    artifact_key: "路径".to_string(),
                    external: false,
                },
                计划步骤 {
                    name: "图文编译".to_string(),
                    depends_on: vec!["写母稿".to_string()],
                    channel: "aid.compile".to_string(),
                    artifact_key: "units".to_string(),
                    external: false,
                },
                计划步骤 {
                    name: "成片".to_string(),
                    depends_on: vec!["图文编译".to_string()],
                    channel: "aiv.render".to_string(),
                    artifact_key: "片子".to_string(),
                    external: false,
                },
            ],
            2,
        )
    }

    #[test]
    fn 后继闭包沿依赖一路走到底() {
        // 写母稿 → 图文编译 → 成片：动了头一个，后面两个都算后继。
        let 依赖 = 计划样例().依赖表();
        let 后继 = 后继闭包(&依赖, "写母稿");
        assert!(后继.contains(&"图文编译".to_string()));
        assert!(后继.contains(&"成片".to_string()), "闭包要一路走到底");
        assert!(!后继.contains(&"写母稿".to_string()), "起点自己不是后继");
    }

    #[test]
    fn 上游闭包往回走() {
        let 依赖 = 计划样例().依赖表();
        let 上游 = 上游闭包(&依赖, "成片");
        assert!(上游.contains(&"图文编译".to_string()));
        assert!(上游.contains(&"写母稿".to_string()), "闭包要一路走到底");
        assert!(!上游.contains(&"成片".to_string()), "起点自己不是上游");
        assert!(
            上游闭包(&依赖, "写母稿").is_empty(),
            "头一步没有上游"
        );
    }

    #[test]
    fn 不在下游的步骤不算后继() {
        // 两条支线：动了这边，另一边不受影响。
        let 依赖: 依赖表 = vec![
            ("母稿".to_string(), vec![]),
            ("图文".to_string(), vec!["母稿".to_string()]),
            ("成片".to_string(), vec!["图文".to_string()]),
            ("封面".to_string(), vec!["母稿".to_string()]),
        ];
        let 后继 = 后继闭包(&依赖, "图文");
        assert_eq!(后继, vec!["成片".to_string()], "只走这条支线");
        assert!(!后继.contains(&"封面".to_string()));
    }

    #[test]
    fn 依赖成环也算得完() {
        // 环是不该出现的，但真出现了也不能把程序挂住。
        let 依赖: 依赖表 = vec![
            ("甲".to_string(), vec!["乙".to_string()]),
            ("乙".to_string(), vec!["甲".to_string()]),
        ];
        let 后继 = 后继闭包(&依赖, "甲");
        assert_eq!(后继.len(), 1, "环上的点各算一次");
    }

    #[test]
    fn 摘要认的是内容() {
        // **改了依赖就是另一版计划**：摘要跟着变。
        let 甲 = 计划样例();
        let mut 乙 = 甲.clone();
        乙.steps[1].depends_on = vec![];
        assert_ne!(计划摘要(&甲), 计划摘要(&乙), "依赖改了摘要就变");

        // **同样的内容摘要一样**：同一版计划算两次得同一个值。
        assert_eq!(计划摘要(&甲), 计划摘要(&甲.clone()));

        // **版本号不算进摘要**：版本号是人写的，摘要认的是内容。
        let mut 丙 = 甲.clone();
        丙.version = 99;
        assert_eq!(计划摘要(&甲), 计划摘要(&丙));
    }

    #[test]
    fn 摘要变了旧的批准就对不上() {
        // **改了关键字段，旧审批失效**：这是审批闸的要害。
        let 甲 = 计划样例();
        let 批 = 计划审批::批准(&甲, "产品策略", "没有对外副作用");
        assert!(批.对得上(&甲), "同一版计划对得上");

        let mut 乙 = 甲.clone();
        乙.steps[2].external = true;
        assert!(!批.对得上(&乙), "计划改了就对不上");
    }

    #[test]
    fn 涨了版本旧的批准就对不上() {
        // **版本号是人写的**：人加了一版就是「这是新一版」，
        // 旧的那笔批批的是上一版，得重新看一眼。
        let 甲 = 计划样例();
        let 批 = 计划审批::批准(&甲, "产品策略", "没有对外副作用");
        let mut 乙 = 甲.clone();
        乙.version = 甲.version + 1;
        assert!(!批.对得上(&乙), "新一版计划得重新批");
    }

    #[test]
    fn 驳回的那笔不算批准() {
        let 甲 = 计划样例();
        let 驳 = 计划审批::驳回(&甲, "人", "不想要了");
        assert!(!驳.对得上(&甲), "驳回不许拿去跑");
    }

    #[test]
    fn 全在本地做的不要人点头() {
        assert!(!计划样例().要人点头(), "创作三步都在本地做");

        let mut 有对外 = 计划样例();
        有对外.steps[2].external = true;
        assert!(有对外.要人点头(), "有一步发出去就要人点头");
    }

    #[test]
    fn 依赖的上游不在计划里就报错() {
        // 「封面」依赖「母稿」，但表里没有「母稿」——它永远等不到上游。
        let 依赖: 依赖表 = vec![("封面".to_string(), vec!["母稿".to_string()])];
        let 错 = 验证依赖(&依赖).expect_err("缺上游要报错");
        assert!(
            错.to_string().contains("母稿") && 错.to_string().contains("封面"),
            "{错}"
        );
    }

    #[test]
    fn 依赖成环就报错() {
        let 依赖: 依赖表 = vec![
            ("甲".to_string(), vec!["乙".to_string()]),
            ("乙".to_string(), vec!["甲".to_string()]),
        ];
        let 错 = 验证依赖(&依赖).expect_err("成环要报错");
        assert!(错.to_string().contains("成环"), "{错}");

        // 自己依赖自己也是环。
        let 依赖: 依赖表 = vec![("甲".to_string(), vec!["甲".to_string()])];
        assert!(验证依赖(&依赖).is_err(), "自依赖也是环");
    }

    #[test]
    fn 好的依赖表验得过() {
        assert!(验证依赖(&计划样例().依赖表()).is_ok(), "一条链验得过");
        // 两条支线也验得过。
        let 依赖: 依赖表 = vec![
            ("母稿".to_string(), vec![]),
            ("图文".to_string(), vec!["母稿".to_string()]),
            ("封面".to_string(), vec!["母稿".to_string()]),
        ];
        assert!(验证依赖(&依赖).is_ok(), "两条支线验得过");
    }

    #[test]
    fn 就绪步骤只看依赖不看位置() {
        // 两条支线：图文与封面都只依赖母稿。母稿完成之后，
        // 两支的下一步**同时**就绪——排在后面的成片反而不就绪。
        let 依赖: 依赖表 = vec![
            ("母稿".to_string(), vec![]),
            ("图文".to_string(), vec!["母稿".to_string()]),
            ("成片".to_string(), vec!["图文".to_string()]),
            ("封面".to_string(), vec!["母稿".to_string()]),
        ];
        let 就绪 = 就绪步骤(
            &依赖,
            &["图文".to_string(), "成片".to_string(), "封面".to_string()],
            &["母稿".to_string()],
        );
        assert_eq!(就绪, vec!["图文".to_string(), "封面".to_string()]);
    }

    #[test]
    fn 上游没完成的不就绪() {
        let 依赖 = 计划样例().依赖表();
        // 什么都还没完成：只有头一步就绪。
        let 就绪 = 就绪步骤(
            &依赖,
            &["写母稿".to_string(), "图文编译".to_string(), "成片".to_string()],
            &[],
        );
        assert_eq!(就绪, vec!["写母稿".to_string()]);
    }

    #[test]
    fn 依赖表里没有的步骤当没有依赖() {
        // 表里没写它：按「谁都不挡」算——挡不挡是表里写得清的事。
        let 依赖: 依赖表 = vec![];
        let 就绪 = 就绪步骤(&依赖, &["孤步".to_string()], &[]);
        assert_eq!(就绪, vec!["孤步".to_string()]);
    }

    #[test]
    fn 摘要自己算不靠外面塞() {
        let 甲 = 计划样例();
        assert_eq!(甲.digest, 计划摘要(&甲));
        assert!(!甲.digest.is_empty(), "摘要不能是空的");
    }
}
