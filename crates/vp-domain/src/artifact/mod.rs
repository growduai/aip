//! 产物与溯源。
//!
//! 依据 `docs/kernel.md` §7.4：溯源记录产物生成链路，
//! 目标是**可追溯和尽可能复现**，不承诺随机生成系统逐字确定性。
//!
//! P3 的验收要求产物能追溯模型、人格、知识、Skill 和模板版本
//! （`docs/kernel.md` §13.4）。这里把「追到了哪些环节」做成可查询的事实，
//! 而不是散落在各处的空字段。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 产物模态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    /// 文本。
    Text,
    /// 图片。
    Image,
    /// 音频。
    Audio,
    /// 视频。
    Video,
    /// 文档。
    Document,
}

/// 模态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的产物模态：{0}")]
pub struct ModalityParseError(pub String);

impl Modality {
    /// 全部模态。
    pub fn all() -> [Modality; 5] {
        [
            Modality::Text,
            Modality::Image,
            Modality::Audio,
            Modality::Video,
            Modality::Document,
        ]
    }

    /// 模态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            Modality::Text => "text",
            Modality::Image => "image",
            Modality::Audio => "audio",
            Modality::Video => "video",
            Modality::Document => "document",
        }
    }

    /// 解析模态字符串。
    pub fn parse(text: &str) -> Result<Self, ModalityParseError> {
        Modality::all()
            .into_iter()
            .find(|m| m.as_str() == text)
            .ok_or_else(|| ModalityParseError(text.to_string()))
    }
}

impl std::str::FromStr for Modality {
    type Err = ModalityParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Modality::parse(text)
    }
}

/// 产物参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArtifactError {
    #[error("产物缺少 artifact_id")]
    EmptyArtifactId,

    #[error("产物缺少 person_id")]
    EmptyPersonId,

    #[error("产物缺少落盘路径")]
    EmptyPath,
}

/// 产物。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub artifact_id: String,
    pub person_id: String,
    /// 产出这个产物的任务。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub modality: Modality,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 落盘路径：产物一律存在本机资产目录里。
    pub path: String,
    /// 内容摘要，用于校验产物没有被改动。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// 内容中间表示标识。P5 之前保持为空（`docs/kernel.md` §2.10）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_ir_id: Option<String>,
    /// 产出这件产物的那一步。
    ///
    /// **只记任务不够**：一条任务重跑过之后，同一个步骤名会有好几行
    /// （`task_steps` 里追加行、旧行留着），光看 `task_id` 认不出
    /// 这件产物是哪一次跑出来的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_step_id: Option<String>,
    /// 父产物：这一步的输入是哪件产物。
    ///
    /// **没有它就只剩猜**：图文编译的输入是母稿、成片的输入是内容单元，
    /// 路径长得像不代表就是那一次的那一份。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_artifact_id: Option<String>,
    /// 第几版：产出它的那次尝试是第几次。
    ///
    /// **旧版本留着**：重跑产生新的一件，版本号 +1。
    /// 「当前版本」是最新一次尝试登记的那件（`docs/kernel.md` §7.5）。
    #[serde(default = "默认版本号")]
    pub version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Artifact {
    /// 登记一个产物。
    pub fn new(
        person_id: impl Into<String>,
        artifact_id: impl Into<String>,
        modality: Modality,
        path: impl Into<String>,
    ) -> Result<Self, ArtifactError> {
        let person_id = person_id.into();
        let artifact_id = artifact_id.into();
        let path = path.into();

        if artifact_id.trim().is_empty() {
            return Err(ArtifactError::EmptyArtifactId);
        }
        if person_id.trim().is_empty() {
            return Err(ArtifactError::EmptyPersonId);
        }
        if path.trim().is_empty() {
            return Err(ArtifactError::EmptyPath);
        }

        let now = Utc::now();
        Ok(Self {
            artifact_id,
            person_id,
            task_id: None,
            modality,
            title: None,
            path,
            sha256: None,
            size_bytes: None,
            mime_type: None,
            content_ir_id: None,
            source_step_id: None,
            parent_artifact_id: None,
            version: 默认版本号(),
            created_at: now,
            updated_at: now,
        })
    }

    /// 回填内容摘要与大小。
    pub fn record_digest(&mut self, sha256: &str, size_bytes: i64) {
        self.sha256 = Some(sha256.to_string());
        self.size_bytes = Some(size_bytes);
        self.updated_at = Utc::now();
    }

    /// 记下这是第几版。
    pub fn set_version(&mut self, version: i64) {
        self.version = version.max(1);
    }
}

/// 老数据的版本号：没有这一列的产物都是第一版。
fn 默认版本号() -> i64 {
    1
}

/// 产物引用的一条知识。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeClaimRef {
    /// 知识条目标识。
    pub knowledge_id: String,
    /// 命中的切片标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chunk_id: Option<String>,
    /// 来源位置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_uri: Option<String>,
}

impl KnowledgeClaimRef {
    /// 引用是否有效：必须有知识条目标识。
    pub fn is_valid(&self) -> bool {
        !self.knowledge_id.trim().is_empty()
    }
}

/// 溯源校验错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProvenanceError {
    #[error("溯源缺少 artifact_id")]
    EmptyArtifactId,

    #[error("溯源缺少人格版本")]
    EmptyPersonaReleaseId,

    #[error("溯源缺少模型供应方")]
    EmptyProviderId,

    #[error("溯源缺少模型标识")]
    EmptyModelId,

    #[error("溯源缺少提示模板版本")]
    EmptyPromptTemplateVersion,
}

/// 产物溯源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// 对应的产物。
    pub artifact_id: String,
    /// 生成产物时固定的人格版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_release_id: Option<String>,
    /// 生成产物时固定的知识快照。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knowledge_snapshot_id: Option<String>,
    /// 实际使用的记忆选择（JSON）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_selection: Option<String>,
    /// 实际使用的技能版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_version_id: Option<String>,
    /// 提示模板版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_template_version: Option<String>,
    /// 模型供应方。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    /// 模型标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// 模型版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    /// 模型参数（JSON）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_parameters: Option<String>,
    /// 产物引用的知识条目。
    #[serde(default)]
    pub claim_refs: Vec<KnowledgeClaimRef>,
    /// 评测记录标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluation_id: Option<String>,
    /// 生成产物时固定的身份契约版本（`model.json` 的内容哈希）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_contract_version: Option<String>,
    /// 实际跑这一步的引擎仓（`aim` / `aid` / `aiv`）。
    ///
    /// **平台自己做的步骤没有引擎**（写母稿走的是模型供应方），所以可空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_id: Option<String>,
    /// 实际跑这一步的引擎提交号。
    ///
    /// **记「实际跑的」而不是「产品核对过的」**：引擎仓在平台外面，
    /// 用户随时可能换版本。事后要说清「这条片子是哪一版引擎做的」，
    /// 只能靠执行当时读到的那个提交号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_version: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Provenance {
    /// 校验溯源是否足以复现这次生成。
    ///
    /// 必填项对应 P3 验收里的「追溯模型、人格与模板版本」；
    /// 知识快照与技能版本按产物实际用到的能力决定，可以没有。
    pub fn validate(&self) -> Result<(), ProvenanceError> {
        if self.artifact_id.trim().is_empty() {
            return Err(ProvenanceError::EmptyArtifactId);
        }
        if !self.traces_persona() {
            return Err(ProvenanceError::EmptyPersonaReleaseId);
        }
        if self.provider_id.as_deref().unwrap_or("").trim().is_empty() {
            return Err(ProvenanceError::EmptyProviderId);
        }
        if self.model_id.as_deref().unwrap_or("").trim().is_empty() {
            return Err(ProvenanceError::EmptyModelId);
        }
        if !self.traces_template() {
            return Err(ProvenanceError::EmptyPromptTemplateVersion);
        }
        Ok(())
    }

    /// 是否追到了人格版本。
    pub fn traces_persona(&self) -> bool {
        !self.persona_release_id.as_deref().unwrap_or("").trim().is_empty()
    }

    /// 是否追到了模型（供应方与标识）。
    pub fn traces_model(&self) -> bool {
        !self.provider_id.as_deref().unwrap_or("").trim().is_empty()
            && !self.model_id.as_deref().unwrap_or("").trim().is_empty()
    }

    /// 是否追到了知识快照。
    pub fn traces_knowledge(&self) -> bool {
        !self.knowledge_snapshot_id.as_deref().unwrap_or("").trim().is_empty()
    }

    /// 是否追到了技能版本。
    pub fn traces_skill(&self) -> bool {
        !self.skill_version_id.as_deref().unwrap_or("").trim().is_empty()
    }

    /// 是否追到了提示模板版本。
    pub fn traces_template(&self) -> bool {
        !self
            .prompt_template_version
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 模态标识互不重复() {
        let mut seen = std::collections::BTreeSet::new();
        for modality in Modality::all() {
            assert!(seen.insert(modality.as_str()), "{} 标识重复", modality.as_str());
        }
    }

    #[test]
    fn 模态可以按字符串往返() {
        for modality in Modality::all() {
            assert_eq!(Modality::parse(modality.as_str()).unwrap(), modality);
        }
    }

    #[test]
    fn 产物缺标识或路径时被拒绝() {
        assert_eq!(
            Artifact::new("p-1", "", Modality::Text, "/tmp/a.md").unwrap_err(),
            ArtifactError::EmptyArtifactId
        );
        assert_eq!(
            Artifact::new("", "art-1", Modality::Text, "/tmp/a.md").unwrap_err(),
            ArtifactError::EmptyPersonId
        );
        assert_eq!(
            Artifact::new("p-1", "art-1", Modality::Text, " ").unwrap_err(),
            ArtifactError::EmptyPath
        );
    }

    #[test]
    fn 回填摘要会更新修改时间() {
        let mut artifact = Artifact::new("p-1", "art-1", Modality::Text, "/tmp/a.md").unwrap();
        let 之前 = artifact.updated_at;
        artifact.record_digest("abc", 12);
        assert_eq!(artifact.sha256.as_deref(), Some("abc"));
        assert!(artifact.updated_at >= 之前);
    }

    #[test]
    fn 溯源缺项时报对应错误() {
        let 基准 = Provenance {
            artifact_id: "art-1".into(),
            persona_release_id: Some("rel".into()),
            knowledge_snapshot_id: None,
            memory_selection: None,
            skill_version_id: None,
            prompt_template_version: Some("tpl".into()),
            provider_id: Some("p".into()),
            model_id: Some("m".into()),
            model_version: None,
            model_parameters: None,
            claim_refs: Vec::new(),
            evaluation_id: None,
            identity_contract_version: None,
            engine_id: None,
            engine_version: None,
            created_at: Utc::now(),
        };
        assert!(基准.validate().is_ok());

        let mut 缺人格 = 基准.clone();
        缺人格.persona_release_id = None;
        assert_eq!(
            缺人格.validate(),
            Err(ProvenanceError::EmptyPersonaReleaseId)
        );

        let mut 缺供应方 = 基准.clone();
        缺供应方.provider_id = None;
        assert_eq!(缺供应方.validate(), Err(ProvenanceError::EmptyProviderId));

        let mut 缺模型 = 基准;
        缺模型.model_id = None;
        assert_eq!(缺模型.validate(), Err(ProvenanceError::EmptyModelId));
    }

    #[test]
    fn 空串不算追到了() {
        let p = Provenance {
            artifact_id: "art-1".into(),
            persona_release_id: Some("  ".into()),
            knowledge_snapshot_id: Some("  ".into()),
            memory_selection: None,
            skill_version_id: Some(" ".into()),
            prompt_template_version: Some(" ".into()),
            provider_id: Some(" ".into()),
            model_id: Some(" ".into()),
            model_version: None,
            model_parameters: None,
            claim_refs: Vec::new(),
            evaluation_id: None,
            identity_contract_version: None,
            engine_id: None,
            engine_version: None,
            created_at: Utc::now(),
        };
        assert!(!p.traces_persona());
        assert!(!p.traces_model());
        assert!(!p.traces_knowledge());
        assert!(!p.traces_skill());
        assert!(!p.traces_template());
    }
}
