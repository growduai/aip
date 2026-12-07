import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/studio.json';
import type {
  Artifact,
  ArtifactContent,
  ArtifactDetail,
  IdentityAsset,
  Modality,
  Provenance,
  Task,
  TaskExecutionOptions,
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

/**
 * 创建一个创作任务。
 *
 * `options` 是用户选好的执行上下文（`docs/ui.md` §4.6.3）：
 * 人格版本、知识范围、记忆范围、模型档案。
 * 选项跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
 */
export async function createStudioTask(
  taskType: string,
  input: string,
  options?: TaskExecutionOptions,
): Promise<Task> {
  return await invoke<Task>(contract.commands.createTask, { taskType, input, options });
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

/**
 * 保存一份声音资产。
 *
 * **存的是新一版**：版本号 +1、校验和重算，旧版本留在清单里
 * （`docs/kernel.md` §2.11）。
 *
 * `pitch` / `speed` 传 `null` = 不调，用引擎的默认；
 * 超出范围（音调 -12～12、语速 0.5～2.0）后端会拒，
 * 这里把后端的报错原样带出去——不自己改口径。
 */
export async function saveVoiceAsset(input: {
  voice_id: string;
  pitch: number | null;
  speed: number | null;
  emotion: string | null;
}): Promise<IdentityAsset> {
  return await invoke<IdentityAsset>(contract.commands.saveVoiceAsset, {
    voiceId: input.voice_id,
    pitch: input.pitch,
    speed: input.speed,
    emotion: input.emotion,
  });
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

/**
 * 读出一个产物的详情。
 *
 * 详情 = 产物本体 + 溯源 + 内容摘要。
 * 正文不在这儿：要正文得单独调 `readArtifactContent`。
 */
export async function fetchArtifact(artifactId: string): Promise<ArtifactDetail> {
  return await invoke<ArtifactDetail>(contract.commands.getArtifact, {
    artifactId,
  });
}

/**
 * 读出一个产物的内容。
 *
 * 文本类产物给正文，二进制类产物给 base64——
 * 界面要能预览正文、播放音频、显示图片（`docs/ui.md` §5.6）。
 */
export async function readArtifactContent(
  artifactId: string,
): Promise<ArtifactContent> {
  return await invoke<ArtifactContent>(contract.commands.readArtifactContent, {
    artifactId,
  });
}

/** 导出一个产物，返回导出件在磁盘上的位置。 */
export async function exportArtifact(artifactId: string): Promise<string> {
  return await invoke<string>(contract.commands.exportArtifact, { artifactId });
}
