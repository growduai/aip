//! 作品目录的布局：平台自己那一棵树长什么样。
//!
//! **只有一处**：母稿树、身份契约、内容单元、期目录、素材目录
//! 各由这里算出来。**不许散着拼**。
//!
//! **为什么不能散着拼**：平台写的与引擎读的必须是**同一个文件**。
//! `model.json` 在好几处算过——导出器写它、aiv 的 `AIM_MODEL` 指它、
//! 成片通道读它、创作服务读它。哪一处单独改了，
//! 平台与引擎就按两套文件干活，而那样多半是**「悄悄读错」**：
//! 不报错，只是读到旧的那份或别的那份，
//! 直到成片出来的东西不对才有人发现。
//!
//! **这里只管作品目录里的东西**（`<作品目录>` 下面）。
//! 实例数据根（`data/works`、`data/assets` 那些）是另一层，
//! 由 `vp-storage` 管，不归这里。

use std::path::{Path, PathBuf};

/// 母稿树：`<作品目录>/docs`。
///
/// **平台写的与 aid 扫的、aiv 顺着 `AIK_DOCS` 找的，
/// 是同一棵树**——那两处都从这里取。
pub fn 母稿树路径(作品目录: &Path) -> PathBuf {
    作品目录.join("docs")
}

/// 内容单元目录：`<作品目录>/units`。
///
/// **aid 编出来的东西在这儿**（`build-content-units.py` 的 `--units`）。
pub fn 内容单元路径(作品目录: &Path) -> PathBuf {
    作品目录.join("units")
}

/// 身份契约：`<作品目录>/model.json`。
///
/// **平台写它、aiv 的 `AIM_MODEL` 指它、两边读的都是这一份**。
/// 契约的形状见 `docs/kernel.md` §2.11 与 §2.12.6。
pub fn 身份契约路径(作品目录: &Path) -> PathBuf {
    作品目录.join("model.json")
}

/// 身份表现包的导出报告：`<作品目录>/identity-bundle.json`。
///
/// **导出身份时同批落盘**（`docs/kernel.md` §2.9.1）：来源人格的
/// 发布版本、落到契约的字段与出处、被省略的项及原因、生效资产的
/// 校验和与授权事实、契约内容摘要——**没有报告不能称为
/// 「身份已同步」**（这轮提案的硬要求，`aim-design` §7）。
pub fn 导出报告路径(作品目录: &Path) -> PathBuf {
    作品目录.join("identity-bundle.json")
}

/// 期目录的根：`<作品目录>/episodes`。
///
/// 每期在自己的目录下（`期路径` 管那一层）。
pub fn 期目录路径(作品目录: &Path) -> PathBuf {
    作品目录.join("episodes")
}

/// 素材目录：`<作品目录>/assets`。
///
/// **契约里记的相对路径就是相对这个目录**（`model.json` 所在目录）。
pub fn 素材路径(作品目录: &Path) -> PathBuf {
    作品目录.join("assets")
}

/// 版本目录：`<作品目录>/versions/<产物标识>`。
///
/// **重跑会把工作区里的文件改写**：不归档的话，旧产物的路径会指向
/// 新内容——记录说的是那一版，文件是另一版。归档之后旧版有一个
/// 不会被改写的位置（`docs/kernel.md` §7.5）。
///
/// **按产物标识分目录**：每一件旧版各占一个目录，同名文件不打架。
pub fn 版本目录(作品目录: &Path, 产物标识: &str) -> PathBuf {
    作品目录.join("versions").join(产物标识)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 布局都挂在作品目录下() {
        let 作品 = Path::new("/tmp/作品");
        assert_eq!(母稿树路径(作品), Path::new("/tmp/作品/docs"));
        assert_eq!(内容单元路径(作品), Path::new("/tmp/作品/units"));
        assert_eq!(身份契约路径(作品), Path::new("/tmp/作品/model.json"));
        assert_eq!(期目录路径(作品), Path::new("/tmp/作品/episodes"));
        assert_eq!(素材路径(作品), Path::new("/tmp/作品/assets"));
        assert_eq!(
            版本目录(作品, "artifact-1"),
            Path::new("/tmp/作品/versions/artifact-1")
        );
    }

    #[test]
    fn 契约与素材是平级的() {
        // **相对路径是相对 `model.json` 所在目录的**——
        // 素材目录与契约文件平级，这条改了就全错。
        let 作品 = Path::new("/tmp/作品");
        assert_eq!(
            身份契约路径(作品).parent(),
            Some(作品),
            "契约与素材目录得在同一层：相对路径是相对契约算的"
        );
        assert_eq!(素材路径(作品).parent(), Some(作品));
    }
}
