import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/studio.json';
import type { Artifact, Provenance, Task } from './model';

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
