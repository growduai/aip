import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/studio.json';
import type {
  Artifact,
  IdentityAsset,
  Modality,
  Provenance,
  Task,
} from './model';

/**
 * 创作相关的数据结构。
 *
 * 字段名沿用 `vp_domain::artifact` 的 snake_case 序列化结果，
 * 与后端逐字对应。
 */

/** 一次创作的结果。 */
export interface StudioRun {
  task: Task;
  artifacts: Artifact[];
  output: string;
}

/**
 * 一次多模态表达的结果。
 *
 * 几个产物共享同一份内容中间层（`content_ir_id`）：
 * 它们说的是同一件事。
 */
export interface MultimodalRun {
  content_ir_id: string;
  content_ir_path: string;
  artifacts: Artifact[];
}

/** 创建一个创作任务。 */
export async function createStudioTask(
  taskType: string,
  input: string,
): Promise<Task> {
  return await invoke<Task>(contract.commands.createTask, { taskType, input });
}

/** 跑一个创作任务。 */
export async function runStudioTask(taskId: string): Promise<StudioRun> {
  return await invoke<StudioRun>(contract.commands.runTask, { taskId });
}

/** 一次产出多种模态。 */
export async function expressMultimodal(
  input: string,
  modalities: Modality[],
  scopes: string[],
): Promise<MultimodalRun> {
  return await invoke<MultimodalRun>(contract.commands.expressMultimodal, {
    input,
    modalities,
    scopes,
  });
}

/** 列出声音与视觉身份资产。 */
export async function listIdentityAssets(): Promise<IdentityAsset[]> {
  return await invoke<IdentityAsset[]>(contract.commands.listIdentityAssets);
}

/** 列出全部产物。 */
export async function fetchArtifacts(): Promise<Artifact[]> {
  return await invoke<Artifact[]>(contract.commands.listArtifacts);
}

/** 读出某个产物的溯源。 */
export async function fetchProvenance(
  artifactId: string,
): Promise<Provenance | null> {
  return await invoke<Provenance | null>(contract.commands.getProvenance, {
    artifactId,
  });
}
