//! 人格领域模型：契约、变更等级与发布版本。

pub mod change_level;
pub mod contract;
pub mod release;

pub use change_level::{AssetKind, ChangeLevel, ChangeLevelParseError, ContractField};
pub use contract::{
    AssetVersions, ContractError, Identity, PersonaAsset, PersonaContract, Stance, Taste, Tone,
    SUPPORTED_SCHEMA_VERSION,
};
pub use release::{PersonaRelease, ReleaseError, ReleaseItem, ReleaseStatus};
