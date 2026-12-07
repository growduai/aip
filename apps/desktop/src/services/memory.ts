import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/memory.json';

/**
 * 记忆条目。
 *
 * 字段名沿用 `vp_domain::memory` 的 snake_case 序列化结果。
 */
export interface MemoryItem {
  memory_id: string;
  person_id: string;
  type: MemoryType;
  content: string;
  status: MemoryStatus;
  confidence: number | null;
  confirmed_by: string | null;
  confirmed_at: string | null;
  created_at: string;
  updated_at: string;
  version: number;
  sensitivity: 'normal' | 'high';
}

/** 记忆类型（六类，`docs/kernel.md` §2.2.2）。 */
export type MemoryType =
  | 'preference'
  | 'experience'
  | 'project'
  | 'context'
  | 'interaction'
  | 'reflection';

/** 记忆状态（`docs/ui.md` §3.4）。 */
export type MemoryStatus = 'candidate' | 'confirmed' | 'superseded' | 'expired';

/** 分类结果：`experience` 进记忆，`external_fact` 走知识库。 */
export type MemoryTriage = 'experience' | 'external_fact';

/** 记忆事件。 */
export interface MemoryEvent {
  event_id: string;
  memory_id: string;
  event_type: 'created' | 'confirmed' | 'revised' | 'merged' | 'expired' | 'deleted';
  payload: string | null;
  actor: string | null;
  occurred_at: string;
}

/** 记忆来源。 */
export interface MemorySource {
  source_id: string;
  memory_id: string;
  kind: string;
  reference: string | null;
  occurred_at: string | null;
}

/** 冲突种类：`polarity` 语气相反，`value` 取值不同。 */
export type ConflictKind = 'polarity' | 'value';

/** 一对互相矛盾的记忆候选。 */
export interface MemoryConflict {
  left: MemoryItem;
  right: MemoryItem;
  kind: ConflictKind;
  similarity: number;
  note: string;
}

/** 候选请求。 */
export interface ProposeMemoryRequest {
  type: MemoryType;
  content: string;
  confidence?: number | null;
  triage?: MemoryTriage;
  source_kind: string;
  source_reference?: string | null;
}

/**
 * 从会话里提取出来的记忆候选。
 *
 * 除了记忆条目本身，还带着**命中的规则名**与**来源消息标识**：
 * 事后回看这条候选是怎么来的，要能一眼看出出自哪条消息。
 */
export interface ExtractedMemoryCandidate extends MemoryItem {
  rule: string;
  source_message_id: string;
}

/** 列出全部记忆。 */
export async function fetchMemories(): Promise<MemoryItem[]> {
  return await invoke<MemoryItem[]>(contract.commands.list);
}

/** 生成记忆候选。 */
export async function proposeMemory(request: ProposeMemoryRequest): Promise<MemoryItem> {
  return await invoke<MemoryItem>(contract.commands.propose, { request });
}

/** 人工确认记忆，写入长期记忆。 */
export async function confirmMemory(
  memoryId: string,
  confirmedBy?: string,
): Promise<MemoryItem> {
  return await invoke<MemoryItem>(contract.commands.confirm, {
    memoryId,
    confirmedBy: confirmedBy ?? null,
  });
}

/** 拒绝记忆候选。 */
export async function rejectMemory(memoryId: string, actor?: string): Promise<void> {
  return await invoke<void>(contract.commands.reject, { memoryId, actor: actor ?? null });
}

/** 修订记忆内容。 */
export async function reviseMemory(
  memoryId: string,
  content: string,
  actor?: string,
): Promise<MemoryItem> {
  return await invoke<MemoryItem>(contract.commands.revise, {
    memoryId,
    content,
    actor: actor ?? null,
  });
}

/** 标记记忆失效。 */
export async function expireMemory(memoryId: string, actor?: string): Promise<void> {
  return await invoke<void>(contract.commands.expire, { memoryId, actor: actor ?? null });
}

/**
 * 删除一条记忆。
 *
 * **删除不是抹掉**：记忆落到「已失效」状态，条目与事件都留着，
 * 只是不再参与检索——硬删会把「谁在什么时候删的」一起抹掉。
 *
 * 返回删完之后的记忆条目，界面按它刷新状态。
 */
export async function deleteMemory(
  memoryId: string,
  actor?: string,
): Promise<MemoryItem> {
  return await invoke<MemoryItem>(contract.commands.delete, {
    memoryId,
    actor: actor ?? null,
  });
}

/** 找出互相矛盾的记忆候选对。 */
export async function fetchMemoryConflicts(): Promise<MemoryConflict[]> {
  return await invoke<MemoryConflict[]>(contract.commands.conflicts);
}

/**
 * 裁决一对冲突：保留 keepId，处置另一条。
 *
 * 被处置的那条若是候选就拒绝掉，若是已确认记忆就标记为被取代。
 */
export async function resolveMemoryConflict(
  keepId: string,
  dropId: string,
  actor?: string,
): Promise<void> {
  return await invoke<void>(contract.commands.resolveConflict, {
    keepId,
    dropId,
    actor: actor ?? null,
  });
}

/** 读取记忆事件。 */
export async function fetchMemoryEvents(memoryId: string): Promise<MemoryEvent[]> {
  return await invoke<MemoryEvent[]>(contract.commands.events, { memoryId });
}

/** 读取记忆来源。 */
export async function fetchMemorySources(memoryId: string): Promise<MemorySource[]> {
  return await invoke<MemorySource[]>(contract.commands.sources, { memoryId });
}

/**
 * 从一段会话提取记忆候选。
 *
 * 依据 `docs/kernel.md` §2.2.5：自动提取只产出**待确认**候选，
 * 写入长期记忆仍然要人在记忆页上点「确认」。
 */
export async function extractMemoryCandidates(
  conversationId: string,
): Promise<ExtractedMemoryCandidate[]> {
  return await invoke<ExtractedMemoryCandidate[]>(contract.commands.extract, {
    conversationId,
  });
}

/**
 * 合并记忆：把一条记忆标记为被另一条取代。
 *
 * 取代不是删除：旧的那条留在库里，标成「已被取代」，
 * 回头还能看出它当初被什么顶掉了。
 */
export async function mergeMemory(
  memoryId: string,
  intoId: string,
  actor?: string,
): Promise<void> {
  return await invoke<void>(contract.commands.merge, {
    memoryId,
    intoId,
    actor: actor ?? null,
  });
}
