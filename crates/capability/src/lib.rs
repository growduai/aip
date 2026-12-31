use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityManifest {
    pub id: String,
    pub version: String,
    pub protocol: u32,
    #[serde(default)]
    pub dependencies: std::collections::BTreeMap<String, String>,
    pub entry: String,
    #[serde(default)]
    pub target_platform: Option<String>,
    /// Opt-in local text operations that chat can propose for user review.
    #[serde(default)]
    pub chat_operations: BTreeMap<String, String>,
    pub operations: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    /// 可选的自述信息，供能力管理界面展示；不影响安装与调用。
    #[serde(default)]
    pub meta: Option<CapabilityMeta>,
    /// 逐项操作声明：宿主据此校验外部影响、审核与凭据要求，无需在代码里登记能力。
    #[serde(default)]
    pub operation_specs: BTreeMap<String, OperationDeclaration>,
    /// 可选流水线声明：把多阶段业务顺序交给能力方描述。
    #[serde(default)]
    pub pipelines: BTreeMap<String, PipelineDeclaration>,
}

/// 能力方对单个操作的声明。宿主只按声明校验，不内置平台或业务知识。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct OperationDeclaration {
    /// Explicit opt-in for a single staged JSON document from a chat proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_document: Option<String>,
    /// Reviewed source kind consumed by a local renderer with speech and identity inputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrated_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narration_layout: Option<NarrationLayout>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 输入类型，按顺序对应请求 inputs；`*` 表示零到多个。
    #[serde(default)]
    pub input_kinds: Vec<String>,
    /// 支持的平台；为空表示不限制。
    #[serde(default)]
    pub platforms: Vec<String>,
    /// none：只读或本地转换；publish：会在外部平台产生可见结果。
    #[serde(default)]
    pub external: String,
    /// 完成后是否需要人工审核。
    #[serde(default)]
    pub review: bool,
    /// 需要宿主注入平台账号凭据。
    #[serde(default)]
    pub account: bool,
    /// 需要人工审核时，唯一可审核产物的类型。缺省表示唯一产物均可审。
    #[serde(default)]
    pub review_artifact: Option<String>,
    /// 账号凭据格式：前缀与长度。宿主不内置平台规则。
    #[serde(default)]
    pub account_prefix: Option<String>,
    #[serde(default)]
    pub account_length: Option<usize>,
}

/// 流水线声明：阶段顺序、每阶段的操作与人工门。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PipelineDeclaration {
    #[serde(default)]
    pub stages: Vec<PipelineStage>,
}

/// 阶段声明。宿主按此推进制作记录，不在代码里写死阶段顺序与业务名。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PipelineStage {
    pub id: String,
    pub operation: String,
    /// 该阶段结束后是否需要人工审核。
    #[serde(default)]
    pub review: bool,
    /// 该阶段需要的上游材料：`artifact`（上游已接受的审核产物）、`recording`（与该产物同稿的录音）、`identity`（人物素材）。
    #[serde(default)]
    pub context: Vec<String>,
    /// 该阶段是否要人物素材文件（渲染成片时需要）。
    #[serde(default)]
    pub assets: bool,
    /// 上游材料取自哪个阶段；缺省表示上一个阶段。
    #[serde(default)]
    pub from: Option<String>,
    /// 该阶段交付的产物类型；缺省表示该阶段只有一个产物。
    #[serde(default)]
    pub artifact: Option<String>,
}

/// 清单 `[meta]`：能力方对自己的一句介绍与逐项说明。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CapabilityMeta {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    /// Markdown 详细说明。
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    /// 提供方自述：市场按它把「系列能力」与「自己做的能力」分开。
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub operations: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub permissions: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledCapability {
    pub root: PathBuf,
    pub manifest_path: PathBuf,
    pub entry_path: PathBuf,
    pub manifest: CapabilityManifest,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Artifact {
    pub kind: String,
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityResponse {
    pub protocol: u32,
    pub request_id: String,
    pub ok: bool,
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    #[serde(default)]
    pub error: Option<CapabilityFailure>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityFailure {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapabilityStatus {
    pub id: String,
    pub version: String,
    pub root: String,
    pub enabled: bool,
    pub permissions: Vec<String>,
    pub granted: Vec<String>,
}

pub fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn valid_operation(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

pub fn decode_response(stdout: &[u8], request_id: &str) -> Result<CapabilityResponse, String> {
    let r: CapabilityResponse = serde_json::from_slice(stdout)
        .map_err(|e| format!("能力 stdout 不是单个有效 JSON 对象：{e}"))?;
    if r.protocol != PROTOCOL_VERSION || r.request_id != request_id {
        return Err("响应协议或 request_id 不匹配".into());
    }
    if !r.ok && r.error.is_none() {
        return Err("失败响应缺少 error".into());
    }
    Ok(r)
}
#[test]
fn receipt_bound_to_request() {
    let data = br#"{"protocol":1,"request_id":"r","ok":true}"#;
    assert!(decode_response(data, "r").is_ok());
    assert!(decode_response(data, "other").is_err());
    assert!(decode_response(br#"{"protocol":1,"request_id":"r","ok":false}"#, "r").is_err());
}

/// JSON pointers are relative to the reviewed document and each list item.
/// No executable expressions or external references are supported.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NarrationLayout {
    pub items: String,
    pub text: String,
    pub document: String,
}

impl Default for NarrationLayout {
    // Compatibility with the original v1 renderer.
    fn default() -> Self {
        Self {
            items: "/shots".into(),
            text: "/text".into(),
            document: "scene.json".into(),
        }
    }
}

impl NarrationLayout {
    pub fn valid(&self) -> bool {
        let pointer = |s: &str| {
            s.len() <= 256
                && s.strip_prefix('/')
                    .is_some_and(|path| path.split('/').all(valid_identifier))
        };
        pointer(&self.items)
            && (self.text.is_empty() || pointer(&self.text))
            && self.document.len() <= 80
            && self
                .document
                .strip_suffix(".json")
                .is_some_and(valid_identifier)
    }
    pub fn extract(&self, doc: &serde_json::Value) -> Option<Vec<String>> {
        if !self.valid() {
            return None;
        }
        let items = doc.pointer(&self.items)?.as_array()?;
        if items.is_empty() || items.len() > 64 {
            return None;
        }
        items
            .iter()
            .map(|item| {
                item.pointer(&self.text)?
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
            })
            .collect()
    }
}
