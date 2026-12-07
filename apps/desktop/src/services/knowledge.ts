import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/knowledge.json';

/**
 * 知识条目。
 *
 * 字段名沿用 `vp_domain::knowledge` 的 snake_case 序列化结果，
 * 与后端逐字对应——两边不能各写一套。
 */
export interface KnowledgeItem {
  knowledge_id: string;
  person_id: string;
  title: string;
  type: string;
  content: string;
  source_uri: string;
  source_locator: string | null;
  source_sha256: string | null;
  created_at: string;
  updated_at: string;
  valid_from: string | null;
  valid_until: string | null;
  verification_status: VerificationStatus;
  verification_layers: string | null;
  /**
   * 逐层核验明细：每层的结论、说明、核验人与核验时间。
   *
   * `verification_layers` 是摘要串（一眼看结论），
   * 这一栏是「为什么」——判据逐条结果、谁核的、什么时候核的。
   */
  verification_details: VerificationRecord[];
  verifier: string | null;
  verified_at: string | null;
  confidence: number | null;
  lifecycle: KnowledgeLifecycle;
  version: number;
  sensitivity: Sensitivity;
  supersedes: string | null;
  conflicts_with: string | null;
}

/** 知识生命周期状态（`docs/ui.md` §3.4）。 */
export type KnowledgeLifecycle =
  | 'candidate'
  | 'validating'
  | 'active'
  | 'rejected'
  | 'superseded'
  | 'expired'
  | 'archived';

/** 知识核验状态（`docs/ui.md` §3.4）。 */
export type VerificationStatus = 'unverified' | 'passed' | 'flagged' | 'rejected';

/** 敏感级别。 */
export type Sensitivity = 'normal' | 'high';

/** 核验分层。 */
export type VerificationLayer = 'L0' | 'L1' | 'L2' | 'L3';

/** 单层核验结论。 */
export type LayerOutcome = 'pass' | 'fail' | 'skip' | 'pending' | 'n/a';

/** 单层核验记录。 */
export interface VerificationRecord {
  layer: VerificationLayer;
  outcome: LayerOutcome;
  note: string | null;
  /**
   * 这一层是谁核的。
   *
   * **没跑过的层没有核验人**：后端给的是 `null`，
   * 界面就显示「没核过」——不能自己补一个「系统」。
   */
  verifier: string | null;
  /** 这一层核完的时间。 */
  verified_at: string | null;
}

/** 一次核验的结论。 */
export interface VerificationOutcome {
  decision: string;
  layers: VerificationRecord[];
  confidence: number | null;
}

/** 检索命中。 */
export interface SearchHit {
  chunk_id: string;
  knowledge_id: string;
  title: string;
  content: string;
  seq: number;
  source_uri: string;
  source_locator: string | null;
  source_sha256: string | null;
  score: number;
}

/** 导入结果。 */
export interface ImportKnowledgeOutcome {
  item: KnowledgeItem;
  chunk_count: number;
  verification: VerificationOutcome;
  /**
   * 向量没建成的说明。
   *
   * 导入本身是成功的，知识也在库里；只是检索少了一条向量那路。
   * 这一栏写清楚，别让人以为「全都好了」。
   */
  vector_warning: string | null;
}

/** 导入请求。 */
export interface ImportKnowledgeRequest {
  title: string;
  type: string;
  content: string;
  source_uri: string;
  source_locator?: string | null;
  sensitivity?: Sensitivity;
  valid_from?: string | null;
  valid_until?: string | null;
  needs_human?: boolean | null;
  /**
   * 本次导入要不要做语义核验（L2）。
   *
   * **`null` 是「跟随全局默认」**：设置里的开关关着就这次也不做。
   * 勾选框默认跟着全局走，用户改了才是这一批的显式选择
   * （`docs/ui.md` §4.8）。
   */
  enable_semantic_verification?: boolean | null;
}

/** 文件导入请求。 */
export interface ImportKnowledgeFileRequest {
  /** 原始文件名（含扩展名）。 */
  file_name: string;
  /** 文件内容的 base64 编码。 */
  content_base64: string;
  type: string;
  title?: string | null;
  source_uri?: string | null;
  sensitivity?: Sensitivity;
  valid_from?: string | null;
  valid_until?: string | null;
  needs_human?: boolean | null;
  /** 本次导入要不要做语义核验（L2）。`null` 是「跟随全局默认」。 */
  enable_semantic_verification?: boolean | null;
}

/** 文件导入结果。 */
export interface ImportKnowledgeFileOutcome extends ImportKnowledgeOutcome {
  /** 识别出的文档格式。 */
  format: string;
  /** 自动识别出的标题。 */
  detected_title: string | null;
}

/** 列出全部知识条目。 */
export async function fetchKnowledgeItems(): Promise<KnowledgeItem[]> {
  return await invoke<KnowledgeItem[]>(contract.commands.list);
}

/** 导入一份资料。 */
export async function importKnowledge(
  request: ImportKnowledgeRequest,
): Promise<ImportKnowledgeOutcome> {
  return await invoke<ImportKnowledgeOutcome>(contract.commands.import, { request });
}

/** 从文件导入一份资料。 */
export async function importKnowledgeFile(
  request: ImportKnowledgeFileRequest,
): Promise<ImportKnowledgeFileOutcome> {
  return await invoke<ImportKnowledgeFileOutcome>(contract.commands.importFile, { request });
}

/** 检索知识。 */
export async function searchKnowledge(text: string, limit = 10): Promise<SearchHit[]> {
  return await invoke<SearchHit[]>(contract.commands.search, { text, limit });
}

/** 删除知识条目。 */
export async function deleteKnowledge(knowledgeId: string): Promise<void> {
  return await invoke<void>(contract.commands.remove, { knowledgeId });
}

/** 人工裁决待复核条目。 */
export async function reviewKnowledge(
  knowledgeId: string,
  approved: boolean,
  editorId?: string,
): Promise<KnowledgeItem> {
  return await invoke<KnowledgeItem>(contract.commands.review, {
    knowledgeId,
    approved,
    editorId: editorId ?? null,
  });
}

/** 重建全文索引。 */
export async function reindexKnowledge(): Promise<void> {
  return await invoke<void>(contract.commands.reindex);
}
