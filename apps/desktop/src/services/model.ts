/**
 * 跨服务共享的领域模型。
 *
 * 字段名沿用 `vp_domain` 的 snake_case 序列化结果，
 * 与后端逐字对应——两边不能各写一套。
 */

/** 任务状态（`docs/ui.md` §3.4 的 12 态）。 */
export type TaskStatus =
  | 'created'
  | 'validating'
  | 'pending'
  | 'running'
  | 'waiting_tool'
  | 'reviewing'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'rejected'
  | 'archived';

/** 任务状态标签（`docs/ui.md` §3.4）。 */
export const TASK_STATUS_LABELS: Record<TaskStatus, string> = {
  created: '待执行',
  validating: '处理中',
  pending: '待执行',
  running: '运行中',
  waiting_tool: '等待外部工具',
  reviewing: '待审核',
  paused: '已暂停',
  completed: '已完成',
  failed: '失败',
  cancelled: '已取消',
  rejected: '已驳回',
  archived: '已归档',
};

/** 任务主记录。 */
export interface Task {
  person_id: string;
  task_id: string;
  task_type: string;
  status: TaskStatus;
  input: string | null;
  current_step: number;
  error: string | null;
  retry_count: number;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
}

/**
 * 一次反查的命中：这个技能/工具出现在哪些任务里。
 *
 * `version` 是执行上下文里登记的那一版；只有某一步真的调过它、
 * 上下文没登记过的那次，它是没有的。
 */
export interface TaskHit {
  task: Task;
  version?: string;
  /** 是不是某一步真的调过它（只有工具有这一说）。 */
  executed: boolean;
}

/**
 * 步骤状态。
 *
 * `invalidated`（已失效）是重跑带来的：**输入换过了，上一版的结果不算数**。
 */
export type StepStatus =
  | 'pending'
  | 'running'
  | 'completed'
  | 'failed'
  | 'skipped'
  | 'invalidated';

/** 步骤状态标签（`docs/ui.md` §3.4）。 */
export const STEP_STATUS_LABELS: Record<StepStatus, string> = {
  pending: '待执行',
  running: '运行中',
  completed: '已完成',
  failed: '失败',
  skipped: '已跳过',
  invalidated: '已失效',
};

/** 任务步骤。 */
export interface TaskStep {
  step_id: string;
  task_id: string;
  seq: number;
  /**
   * 第几次尝试。
   *
   * **重跑是追加行**：同一个步骤名在一条任务里于是有好几行，
   * 尝试号说清哪一行是第几次跑的（`docs/kernel.md` §2.6.2）。
   */
  attempt: number;
  name: string;
  /**
   * 这一步依赖哪几步（上游步骤名）。
   *
   * **依赖是显式的**：排在后面不等于依赖前面（`docs/kernel.md` §2.6.2）。
   * 老任务的步骤没有这一列，按「不依赖谁」算。
   */
  depends_on?: string[];
  /** 这一步调的是哪个工具（老任务的步骤没有）。 */
  tool?: string | null;
  /** 这一步的输入模板（老任务的步骤没有）。 */
  input_template?: string | null;
  status: StepStatus;
  idempotency_key: string | null;
  payload: string | null;
  output: string | null;
  error: string | null;
  started_at: string | null;
  finished_at: string | null;
}

/** 实际使用的一条长期记忆及其版本。 */
export interface MemorySelection {
  memory_id: string;
  version: number;
}

/** 实际使用的技能版本。 */
export interface SkillVersionRef {
  skill_id: string;
  version: string;
}

/** 实际使用的工具版本。 */
export interface ToolVersionRef {
  tool_id: string;
  version: string;
}

/** 任务启动时冻结的执行上下文。 */
export interface TaskContextSnapshot {
  task_id: string;
  persona_release_id: string;
  knowledge_snapshot_id: string;
  memory_selection: MemorySelection[];
  skill_versions: SkillVersionRef[];
  prompt_template_version: string;
  provider_id: string;
  model_id: string;
  model_version: string | null;
  model_parameters: Record<string, string>;
  tool_versions: ToolVersionRef[];
  privacy_policy_version: string;
  content_ir_id: string | null;
  /**
   * 这次跑的是第几版计划。
   *
   * **计划有版本**：步骤与依赖改了就是新一版计划
   * （`docs/kernel.md` §2.6.2）。0 = 没有计划版本（老数据）。
   */
  plan_version?: number;
  /** 计划内容的摘要（老数据没有这一项）。 */
  plan_digest?: string;
  /** 启动那一刻那份输入的摘要（老数据没有这一项）。 */
  input_digest?: string;
  created_at: string;
}

/** 产物模态。 */
export type Modality = 'text' | 'image' | 'audio' | 'video' | 'document';

/** 记忆类型，六类之一。 */
export type MemoryKind =
  | 'preference'
  | 'experience'
  | 'project'
  | 'context'
  | 'interaction'
  | 'reflection';

/** 产物。 */
export interface Artifact {
  artifact_id: string;
  person_id: string;
  task_id: string | null;
  modality: Modality;
  title: string | null;
  /**
   * 产出它的那次尝试（第几次尝试出来的）。
   *
   * **重跑不改旧产物**：重跑出来的是新的一件（新的标识），
   * 旧的那件还在，只是路径挪到了版本目录（`docs/kernel.md` §7.5）。
   */
  version: number;
  path: string;
  sha256: string | null;
  size_bytes: number | null;
  mime_type: string | null;
  content_ir_id: string | null;
  /**
   * 产出这件产物的那一步。
   *
   * **只记任务不够**：重跑是追加步骤行，同一个步骤名会有好几行，
   * 光看 `task_id` 认不出这件是哪一次跑出来的（`docs/kernel.md` §7.5.1）。
   */
  source_step_id: string | null;
  /** 父产物：这一步的输入是哪件产物（`docs/kernel.md` §7.5.1）。 */
  parent_artifact_id: string | null;
  created_at: string;
  updated_at: string;
}

/** 产物引用的一条知识。 */
export interface KnowledgeClaimRef {
  knowledge_id: string;
  chunk_id: string | null;
  source_uri: string | null;
}

/** 产物溯源。 */
export interface Provenance {
  artifact_id: string;
  persona_release_id: string | null;
  knowledge_snapshot_id: string | null;
  memory_selection: string | null;
  skill_version_id: string | null;
  prompt_template_version: string | null;
  provider_id: string | null;
  model_id: string | null;
  model_version: string | null;
  model_parameters: string | null;
  claim_refs: KnowledgeClaimRef[];
  evaluation_id: string | null;
  /** 生成产物时固定的身份契约版本（`model.json` 的内容哈希）。 */
  identity_contract_version: string | null;
  /**
   * 实际跑这一步的引擎仓（`aim` / `aid` / `aiv`）。
   *
   * **平台自己做的步骤没有引擎**（写母稿走的是模型供应方），所以可空。
   */
  engine_id: string | null;
  /** 实际跑这一步的引擎提交号（记「实际跑的」，不是「产品核对过的」）。 */
  engine_version: string | null;
  created_at: string;
}

/**
 * 身份资产类型。
 *
 * 说的是「同一套数字人在不同模态里怎么说话、怎么好看」——
 * 音色、语速、主色、构图（`docs/kernel.md` §2.11）。
 */
export type IdentityAssetKind = 'voice' | 'visual';

/**
 * 声音参数。
 *
 * 音调 `-12`～`12`、语速 `0.5`～`2.0`（MiniMax 的口径，
 * `docs/kernel.md` §2.11）——超范围的参数后端不会收。
 *
 * `speed` 是引擎那边的**倍率**，`speech_rate` 是实测值（每秒几个字），
 * 不是一回事。
 */
export interface VoiceParams {
  /** 引擎认的音色标识；空 = 还没定音色。 */
  voice_id: string;
  /** 音调；没填 = 不调。 */
  pitch: number | null;
  /** 语速倍率；没填 = 用引擎默认。 */
  speed: number | null;
  /** 情绪；没填 = 不指定。 */
  emotion: string | null;
  base_frequency: number;
  speech_rate: number;
  timbre: string;
}

/** 视觉参数。 */
export interface VisualParams {
  primary_color: string;
  palette: string[];
  composition: string;
}

/**
 * 身份资产的参数。
 *
 * 后端用的是内部标签枚举：`kind` 字段决定是声音参数还是视觉参数。
 */
export type AssetParams =
  | ({ kind: 'voice' } & VoiceParams)
  | ({ kind: 'visual' } & VisualParams);

/**
 * 身份资产的授权。
 *
 * 授权不是摆设：过期、超出可用模态、命中禁止范围都不许出活。
 */
export interface AssetLicense {
  owner: string;
  proof_ref: string;
  valid_from: string | null;
  valid_until: string | null;
  allowed_modalities: Modality[];
  forbidden_scopes: string[];
}

/** 一个身份资产。 */
export interface IdentityAsset {
  asset_id: string;
  kind: IdentityAssetKind;
  version: number;
  checksum: string;
  params: AssetParams;
  license: AssetLicense;
  created_at: string;
}

/**
 * 产物的内容。
 *
 * 文本类产物给正文，二进制类产物给 base64——
 * 界面要能预览正文、播放音频、显示图片（`docs/ui.md` §5.6）。
 */
export interface ArtifactContent {
  artifact_id: string;
  modality: Modality;
  mime_type: string;
  path: string;
  size_bytes: number;
  text: string | null;
  data_base64: string | null;
}

/**
 * 产物的内容摘要。
 *
 * **只给摘要，不给全文**：详情页要一眼看出这是什么，
 * 正文得单独调「读产物内容」。
 */
export interface ArtifactSummary {
  mime_type: string;
  size_bytes: number;
  sha256: string | null;
  /** 产物文件还在不在磁盘上。 */
  file_exists: boolean;
  /** 文本类产物的开头若干字。 */
  text_preview: string | null;
}

/**
 * 产物详情：产物本体 + 溯源 + 内容摘要。
 *
 * 溯源单列：产物溯源是 `docs/kernel.md` §7.5 的硬要求，
 * 详情页不带着它，用户就看不出这作品是谁做的。
 */
export interface ArtifactDetail {
  artifact: Artifact;
  provenance: Provenance | null;
  content: ArtifactSummary;
}

/**
 * 模型供应方的种类。
 *
 * 六类服务：文本大模型、向量嵌入、语音转写、语音合成、
 * 图像生成、视频生成。
 */
export type ProviderKind = 'llm' | 'embedding' | 'asr' | 'tts' | 'image' | 'video';

/**
 * 一个模型供应方的配置。
 *
 * **密钥不落库**：`api_key_ref` 只是系统钥匙串里的那把钥匙的引用，
 * 明文密钥不会出现在这里。
 */
export interface ProviderConfig {
  provider_id: string;
  display_name: string;
  kind: ProviderKind;
  endpoint: string | null;
  api_key_ref: string | null;
  enabled: boolean;
  config: Record<string, string>;
  created_at: string;
  updated_at: string;
}

/** 一个模型档案：用哪个供应方的哪个模型，按什么参数跑。 */
export interface ModelProfile {
  model_profile_id: string;
  provider_id: string;
  model_id: string;
  model_version: string | null;
  temperature: number | null;
  context_window: number | null;
  timeout_ms: number | null;
  created_at: string;
  updated_at: string;
}

/**
 * 一个模型供应方的配置详情。
 *
 * **凭据不进来**：密钥引用本身也不带出去，只给「配了没有」——
 * 钥匙串里那把钥匙叫什么，界面用不着知道（`docs/kernel.md` §11.2）。
 */
export interface ProviderConfigDetail {
  provider_id: string;
  display_name: string;
  kind: ProviderKind;
  endpoint: string | null;
  enabled: boolean;
  /** 附加配置：长得像密钥的项已经被剔掉。 */
  config: Record<string, string>;
  /** 配了密钥引用没有。 */
  has_api_key_ref: boolean;
  /** 这个供应方名下挂了哪些模型。 */
  model_ids: string[];
  created_at: string;
  updated_at: string;
}

/**
 * 本地模型的状态：探活的结果。
 *
 * **结论只有两种**：连上了，或者连不上（外加一句为什么）。
 * `model_count` 是服务自己报出来的模型个数，不是界面上记的。
 */
export interface 本地模型状态 {
  /** 探测的地址。 */
  endpoint: string;
  /** 连上了没有。 */
  reachable: boolean;
  /** 服务报出来的模型个数。 */
  model_count: number;
  /** 说清楚：通了，还是为什么不通。 */
  detail: string;
}

/**
 * 一项能力配置。
 *
 * 开关统一存成 `"true"` / `"false"`。
 */
export interface CapabilityConfig {
  capability_config_id: string;
  person_id: string | null;
  capability: string;
  config: Record<string, string>;
  created_at: string;
  updated_at: string;
}

/**
 * 一个技能。
 *
 * 技能描述「这个能力是什么」，版本描述「某次执行具体用了哪一版」
 * （`docs/kernel.md` §13.4）。
 */
export interface Skill {
  skill_id: string;
  display_name: string;
  description: string;
  input_schema: string | null;
  output_schema: string | null;
  permissions: string | null;
  enabled: boolean;
  created_at: string;
  updated_at: string;
}

/** 一个技能版本。 */
export interface SkillVersion {
  skill_version_id: string;
  skill_id: string;
  version: string;
  workflow: string | null;
  enabled: boolean;
  created_at: string;
}

/** 一个工具版本。 */
export interface ToolVersion {
  tool_version_id: string;
  tool_id: string;
  version: string;
  created_at: string;
}

/**
 * 任务的执行上下文选项。
 *
 * 用户能看见并调整的那几项（`docs/ui.md` §4.6.3）：
 * 人格版本、知识范围、记忆范围、模型档案。
 */
export interface TaskExecutionOptions {
  persona_release_id: string | null;
  knowledge_scope: string[];
  memory_scope: MemoryKind[];
  model_profile_id: string | null;
}
