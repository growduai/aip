//! 期路径：母稿相对路径 → 期节目录。
//!
//! 母稿树是 `docs/<分类>/<文档>.md`（一层分类，D-8），
//! 期树是 `<系列>/<合集>/<文档>/<档位>`（四层，aiv 定的）。
//! 两棵树形状不一样，所以要有个**纯函数**的映射（设计的 M13）——
//! 不另建映射表，和 aiv「目录就是登记表」的口径一致。

/// 系列。固定一个——平台就是这一个数字创作人。
pub const 系列: &str = "数字创作人";

/// 第一版要做的档位。
///
/// **平台第一版做哪一档，是平台的事实**——它说的是这一版产品做哪一档。
/// 而**档位的词汇**（一共有哪几档、叫什么）是 **aiv 的事实**：
/// aiv 在 `rules/episode-shape.json` 的 `tiers` 里声明它，
/// 平台从那儿读（`services/episode_shape.rs` 的 `读期目录形状`），
/// 平台不自己抄一份词汇。
///
/// **两个事实对不上，就在成片通道里当场停**（`核档位`）：
/// aiv 改了档位词汇而平台还在按旧名字派活，报错会落在 aiv 那一头
/// （「档位不认识」），根因却在平台这一头——用户只会去折腾 aiv。
///
/// `short` / `mid` 的字数与压缩比另算（设计的 P9）。
pub const 第一版档位: &str = "full";

/// 一期的位置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 期路径 {
    pub 系列: String,
    pub 合集: String,
    pub 文档: String,
    pub 档位: String,
}

impl 期路径 {
    /// 从母稿树的相对路径推一期。
    ///
    /// 母稿相对路径形如 `docs/<分类>/<文档>.md`：
    /// 少一层（`docs/<文档>.md`）、多一层（`docs/<分类>/<子目录>/<文档>.md`）
    /// 都不在母稿树里——一期只做一层分类（D-8）。
    pub fn 从母稿(相对路径: &str) -> Result<Self, 期路径错误> {
        let 段: Vec<&str> = 相对路径.split('/').collect();
        if 段.first() != Some(&"docs") {
            return Err(期路径错误::不在母稿树(相对路径.to_string()));
        }
        let 余 = &段[1..];
        if 余.len() < 2 {
            return Err(期路径错误::不在母稿树(相对路径.to_string()));
        }
        if 余.len() > 2 {
            return Err(期路径错误::太深(相对路径.to_string()));
        }
        let 合集 = 余[0];
        let 文档 = 余[1]
            .strip_suffix(".md")
            .ok_or_else(|| 期路径错误::不在母稿树(相对路径.to_string()))?;
        if 合集.trim().is_empty() || 文档.trim().is_empty() {
            return Err(期路径错误::不在母稿树(相对路径.to_string()));
        }
        Ok(Self {
            系列: 系列.to_string(),
            合集: 合集.to_string(),
            文档: 文档.to_string(),
            档位: 第一版档位.to_string(),
        })
    }

    /// 文档目录（三层）：**骨架住这儿**。
    pub fn 文档目录(&self) -> String {
        format!("{}/{}/{}", self.系列, self.合集, self.文档)
    }

    /// 档位目录（四层）：口播稿、契约、配音、storyboard 住这儿。
    pub fn 档位目录(&self) -> String {
        format!("{}/{}", self.文档目录(), self.档位)
    }
}

/// 期路径映射的错。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 期路径错误 {
    #[error("母稿路径 {0} 不在母稿树里（母稿树是 docs/<分类>/<文档>.md）")]
    不在母稿树(String),
    #[error("一期只做一层分类，母稿路径 {0} 太深了")]
    太深(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 母稿路径映射成期路径() {
        let 期 = 期路径::从母稿("docs/我的分类/一篇文章.md").expect("映射");
        assert_eq!(期.系列, "数字创作人");
        assert_eq!(期.合集, "我的分类");
        assert_eq!(期.文档, "一篇文章");
        assert_eq!(期.档位, "full");
    }

    #[test]
    fn 骨架住文档目录档位目录多一层() {
        let 期 = 期路径::从母稿("docs/我的分类/一篇文章.md").expect("映射");
        assert_eq!(期.文档目录(), "数字创作人/我的分类/一篇文章");
        assert_eq!(期.档位目录(), "数字创作人/我的分类/一篇文章/full");
    }

    #[test]
    fn 不是母稿树的路径要被拒绝() {
        assert!(期路径::从母稿("docs/一篇文章.md").is_err(), "少一层目录不行");
        assert!(期路径::从母稿("别处/一篇文章.md").is_err(), "不是 docs/ 开头不行");
        assert!(期路径::从母稿("docs/分类/子目录/文档.md").is_err(), "一期一层分类");
    }

    #[test]
    fn 不是md的母稿要被拒绝() {
        // 母稿树是 `docs/<分类>/<文档>.md`——后缀不对就不是母稿。
        // 硬映射过去的话，下游会照着期目录去找一个根本不存在的文件。
        assert!(
            期路径::从母稿("docs/我的分类/一篇文章.txt").is_err(),
            "不是 .md 要拒绝"
        );
    }

    #[test]
    fn 太深的路径要说太深() {
        // 一期只做一层分类——深了要说「太深」，不是笼统的「不在母稿树」。
        // 只断言「是错」的话，这两条错路分不开：删掉「太深」那条判据，
        // 路径照样会因为后缀不对而被拒，测试照样绿。
        let 错 = 期路径::从母稿("docs/分类/子目录/文档.md").expect_err("太深要报错");
        assert!(matches!(错, 期路径错误::太深(_)), "{错:?}");
    }
}
