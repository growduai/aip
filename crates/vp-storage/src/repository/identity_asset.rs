//! 身份资产的文件仓储。
//!
//! 声音与视觉身份资产是**文件**，不是数据库行：它们要能整份拷走、
//! 整份校验，授权信息也跟着一份资产走
//! （`docs/kernel.md` §13.6、`docs/design-alignment-v1.0.md` 缺口 G-04）。
//!
//! 清单文件里存全部版本：同一份身份可以有多个版本，
//! 用哪一版由执行上下文决定。

use std::path::{Path, PathBuf};

use vp_domain::expression_asset::{IdentityAsset, IdentityAssetKind};
use vp_domain::ports::{IdentityAssetRepository, RepositoryError};

/// 清单文件的格式版本。
const 清单版本: u32 = 1;

/// 身份资产清单。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct 资产清单 {
    /// 清单格式版本。
    manifest_version: u32,
    /// 全部资产的全部版本。
    assets: Vec<IdentityAsset>,
}

/// 身份资产的文件仓储。
#[derive(Debug, Clone)]
pub struct FileIdentityAssetRepository {
    manifest_path: PathBuf,
}

impl FileIdentityAssetRepository {
    /// 清单放在资产根目录的 expression/ 下。
    pub fn new(assets_root: impl Into<PathBuf>) -> Self {
        Self {
            manifest_path: assets_root.into().join("expression").join("manifest.json"),
        }
    }

    /// 清单文件路径。
    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    /// 读清单。
    ///
    /// 文件不在就当空清单：还没有资产是很正常的状态，不是错误。
    fn read(&self) -> Result<资产清单, RepositoryError> {
        if !self.manifest_path.exists() {
            return Ok(资产清单 {
                manifest_version: 清单版本,
                assets: Vec::new(),
            });
        }
        let 文本 = std::fs::read_to_string(&self.manifest_path)
            .map_err(|e| RepositoryError::Storage(format!("读取身份资产清单失败：{e}")))?;
        serde_json::from_str(&文本)
            .map_err(|e| RepositoryError::InvalidData(format!("身份资产清单格式不合法：{e}")))
    }

    /// 写清单。
    fn write(&self, 清单: &资产清单) -> Result<(), RepositoryError> {
        if let Some(目录) = self.manifest_path.parent() {
            std::fs::create_dir_all(目录)
                .map_err(|e| RepositoryError::Storage(format!("创建身份资产目录失败：{e}")))?;
        }
        let 文本 = serde_json::to_string_pretty(清单)
            .map_err(|e| RepositoryError::InvalidData(format!("身份资产清单序列化失败：{e}")))?;
        std::fs::write(&self.manifest_path, 文本)
            .map_err(|e| RepositoryError::Storage(format!("写入身份资产清单失败：{e}")))
    }
}

impl IdentityAssetRepository for FileIdentityAssetRepository {
    fn list_assets(
        &self,
        kind: Option<IdentityAssetKind>,
    ) -> Result<Vec<IdentityAsset>, RepositoryError> {
        let 清单 = self.read()?;
        Ok(match kind {
            Some(类型) => 清单
                .assets
                .into_iter()
                .filter(|资产| 资产.kind == 类型)
                .collect(),
            None => 清单.assets,
        })
    }

    fn load_asset(
        &self,
        asset_id: &str,
        version: u32,
    ) -> Result<Option<IdentityAsset>, RepositoryError> {
        let 清单 = self.read()?;
        Ok(清单
            .assets
            .into_iter()
            .find(|资产| 资产.asset_id == asset_id && 资产.version == version))
    }

    fn save_asset(&self, asset: &IdentityAsset) -> Result<(), RepositoryError> {
        let mut 清单 = self.read()?;
        match 清单
            .assets
            .iter_mut()
            .find(|已有| 已有.asset_id == asset.asset_id && 已有.version == asset.version)
        {
            Some(已有) => *已有 = asset.clone(),
            None => 清单.assets.push(asset.clone()),
        }
        self.write(&清单)
    }

    fn 最新版本(&self, asset_id: &str) -> Result<Option<u32>, RepositoryError> {
        let 清单 = self.read()?;
        // **取最大的那个**，不是最后写进去的那个：
        // 版本是乱序存的（补写一版旧版本是常事），按清单顺序取会取错。
        Ok(清单
            .assets
            .iter()
            .filter(|资产| 资产.asset_id == asset_id)
            .map(|资产| 资产.version)
            .max())
    }
}
