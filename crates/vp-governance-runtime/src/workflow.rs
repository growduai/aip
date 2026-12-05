//! 技能工作流的形状检查。
//!
//! 技能发布前要确认「这套做法至少是个能跑的流程」：JSON 合法、
//! 有任务类型、有步骤，每步说清调什么工具、传什么。
//!
//! 它还检查**工具存不存在**：工作流里引用的工具得在已知工具里。
//! 沉淀出来的技能要是调了个不存在的工具，跑到那一步才炸。

use serde_json::Value;

/// 工作流检查的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 工作流结论 {
    /// 能不能发布。
    pub 可发布: bool,
    /// 每一条问题。空 = 没有问题。
    pub 问题: Vec<String>,
}

/// 检查一段工作流能不能当技能发出去。
///
/// `已知工具` 是这次能调到的工具名——**从目录或运行时注册表来**。
///
/// **收得下两种列表**：内置目录给的是 `&str`，注册表给的是 `String`——
/// 两者都要能传进来（用户自己加的工具在注册表里）。
pub fn 检查工作流<S: AsRef<str>>(workflow: &str, 已知工具: &[S]) -> 工作流结论 {
    let mut 问题: Vec<String> = Vec::new();

    let 解析: Value = match serde_json::from_str(workflow) {
        Ok(值) => 值,
        Err(错误) => {
            return 工作流结论 {
                可发布: false,
                问题: vec![format!("工作流不是合法 JSON：{错误}")],
            }
        }
    };

    let 对象 = match 解析.as_object() {
        Some(对象) => 对象,
        None => {
            return 工作流结论 {
                可发布: false,
                问题: vec!["工作流得是一个 JSON 对象".into()],
            }
        }
    };

    // 任务类型：这套做法服务哪类任务。
    match 对象.get("task_types").and_then(|值| 值.as_array()) {
        Some(数组) if !数组.is_empty() => {}
        _ => 问题.push("工作流要声明 task_types（这套做法服务哪类任务）".into()),
    }

    // 步骤：这套做法分几步。
    let 步骤 = match 对象.get("steps").and_then(|值| 值.as_array()) {
        Some(数组) if !数组.is_empty() => 数组.clone(),
        _ => {
            问题.push("工作流要有 steps（这套做法分几步）".into());
            return 工作流结论 {
                可发布: false,
                问题,
            };
        }
    };

    for (序号, 步) in 步骤.iter().enumerate() {
        let 步对象 = match 步.as_object() {
            Some(对象) => 对象,
            None => {
                问题.push(format!("第 {} 步不是一个对象", 序号 + 1));
                continue;
            }
        };
        for 字段 in ["name", "tool", "input"] {
            let 有 = 步对象
                .get(字段)
                .and_then(|值| 值.as_str())
                .map(|值| !值.trim().is_empty())
                .unwrap_or(false);
            if !有 {
                问题.push(format!("第 {} 步缺 {字段}", 序号 + 1));
            }
        }

        // 工具得是真的有：跑不到那一步才知道的话，用户只看到一句莫名的错。
        if let Some(工具) = 步对象.get("tool").and_then(|值| 值.as_str()) {
            let 工具 = 工具.trim();
            if !工具.is_empty() && !已知工具.iter().any(|已知| 已知.as_ref() == 工具) {
                问题.push(format!("第 {} 步调的工具 {工具} 不存在", 序号 + 1));
            }
        }
    }

    工作流结论 {
        可发布: 问题.is_empty(),
        问题,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 合法工作流() -> &'static str {
        r#"{"task_types":["article"],
            "steps":[{"name":"检索知识","tool":"knowledge.search","input":"{request}"},
                     {"name":"生成正文","tool":"expression.generate","input":"{request}"}]}"#
    }

    /// 测试用的已知工具。
    fn 已知工具() -> Vec<&'static str> {
        vec!["knowledge.search", "expression.generate"]
    }

    #[test]
    fn 形状对得上就能发() {
        let 结论 = 检查工作流(合法工作流(), &已知工具());

        assert!(结论.可发布, "合法工作流应当能发布：{:?}", 结论.问题);
        assert!(结论.问题.is_empty(), "不该有问题：{:?}", 结论.问题);
    }

    #[test]
    fn 不是_json就不许发() {
        let 结论 = 检查工作流("随便写的一段字", &已知工具());

        assert!(!结论.可发布);
        assert!(结论.问题[0].contains("JSON"), "要说清是 JSON 的问题：{:?}", 结论.问题);
    }

    #[test]
    fn 缺任务类型与步骤要分别说出来() {
        let 结论 = 检查工作流(r#"{"steps":[]}"# , &已知工具());

        assert!(!结论.可发布);
        assert!(
            结论.问题.iter().any(|问题| 问题.contains("task_types")),
            "要指出缺 task_types：{:?}",
            结论.问题
        );
        assert!(
            结论.问题.iter().any(|问题| 问题.contains("steps")),
            "要指出缺 steps：{:?}",
            结论.问题
        );
    }

    #[test]
    fn 步骤缺字段要指出是哪一步() {
        let 结论 = 检查工作流(
            r#"{"task_types":["article"],
                "steps":[{"name":"检索知识","tool":"knowledge.search","input":"{request}"},
                         {"name":"生成正文","input":"{request}"}]}"#,
            &已知工具(),
        );

        assert!(!结论.可发布);
        assert!(
            结论.问题.iter().any(|问题| 问题.contains("第 2 步") && 问题.contains("tool")),
            "要指出第 2 步缺 tool：{:?}",
            结论.问题
        );
    }

    #[test]
    fn 工具不存在就不许发() {
        let 结论 = 检查工作流(
            r#"{"task_types":["article"],
                "steps":[{"name":"检索知识","tool":"knowlege.search","input":"{request}"}]}"#,
            &已知工具(),
        );

        assert!(!结论.可发布, "调了个不存在的工具就不能发");
        assert!(
            结论.问题.iter().any(|问题| 问题.contains("knowlege.search")),
            "要指出是哪个工具不存在：{:?}",
            结论.问题
        );
    }

    #[test]
    fn 空字符串不算有值() {
        let 结论 = 检查工作流(
            r#"{"task_types":["article"],
                "steps":[{"name":"  ","tool":"knowledge.search","input":"{request}"}]}"#,
            &已知工具(),
        );

        assert!(!结论.可发布, "空白字段等于没填");
    }
}
