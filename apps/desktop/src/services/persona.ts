import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/persona.json';

/**
 * 人格契约。
 *
 * 字段名沿用 `kernel.md` §2.1.1 权威示例的 snake_case，
 * 与后端序列化结果逐字对应——两边不能各写一套。
 */
export interface PersonaContract {
  schema_version: string;
  person_id: string;
  identity: Identity;
  tone: Tone;
  stance: Stance;
  taste: Taste;
}

export interface Identity {
  display_name: string;
  positioning: string;
  background?: string | null;
  audience: string[];
  redlines: string[];
}

export interface Tone {
  language: string;
  style: string[];
  preferences: string[];
  forbidden_phrases: string[];
  vocabulary: Record<string, string>;
  output_format?: string | null;
}

export interface Stance {
  traits: string[];
  temperament: string[];
  values: string[];
  principles: string[];
  decision_rules: string[];
  allowed_behaviors: string[];
  forbidden_behaviors: string[];
  uncertainty_policy?: string | null;
  safety_constraints: string[];
}

export interface Taste {
  topics: string[];
  formats: string[];
  aesthetic: string[];
  preferred_models: string[];
  preferred_tools: string[];
  modality_preferences: Record<string, string>;
}

/** 人格发布版本状态。 */
export type ReleaseStatus = 'draft' | 'released' | 'archived';

/** 人格发布版本。 */
export interface PersonaVersion {
  release_id: string;
  person_id: string;
  status: ReleaseStatus;
  previous_release_id: string | null;
  anchor_snapshot: string | null;
  evaluation_id: string | null;
  approved_by: string | null;
  created_at: string;
  published_at: string | null;
}

/** Persona Anchor：身份与核心立场的基准。 */
export interface PersonaAnchor {
  display_name: string;
  positioning: string;
  background: string | null;
  redlines: string[];
  values: string[];
  principles: string[];
  safety_constraints: string[];
}

/** 人格详情。 */
export interface PersonaDetail {
  release_id: string | null;
  status: ReleaseStatus | null;
  contract: PersonaContract;
  redlines: string[];
  anchor: PersonaAnchor | null;
}

/** 一个字段在两个版本之间的差异。 */
export interface FieldChange {
  field: string;
  left: string;
  right: string;
}

/** 读取当前人格。浏览器预览下没有实例，返回 `null`。 */
export async function fetchPersona(): Promise<PersonaDetail | null> {
  return await invoke<PersonaDetail>(contract.commands.getPersona);
}

/** 列出全部人格版本。 */
export async function fetchPersonaVersions(): Promise<PersonaVersion[]> {
  return await invoke<PersonaVersion[]>(contract.commands.listVersions);
}

/** 保存人格草稿。不影响当前生效版本。 */
export async function savePersonaDraft(persona: PersonaContract): Promise<PersonaVersion> {
  return await invoke<PersonaVersion>(contract.commands.saveDraft, { contract: persona });
}

/** 发布人格版本。必须带审批人与评测记录。 */
export async function publishPersona(
  releaseId: string,
  approvedBy: string,
  evaluationId: string,
): Promise<PersonaVersion> {
  return await invoke<PersonaVersion>(contract.commands.publish, {
    releaseId,
    approvedBy,
    evaluationId,
  });
}

/** 回滚到历史版本。 */
export async function rollbackPersona(
  targetReleaseId: string,
  approvedBy: string,
  evaluationId: string,
): Promise<PersonaVersion> {
  return await invoke<PersonaVersion>(contract.commands.rollback, {
    targetReleaseId,
    approvedBy,
    evaluationId,
  });
}

/** 比较两个版本，返回发生变化的字段。 */
export async function comparePersonaVersions(
  leftReleaseId: string,
  rightReleaseId: string,
): Promise<FieldChange[]> {
  return await invoke<FieldChange[]>(contract.commands.compare, {
    leftReleaseId,
    rightReleaseId,
  });
}
