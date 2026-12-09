import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/task.json';
import type {
  Artifact,
  Task,
  TaskContextSnapshot,
  TaskHit,
  TaskStatus,
  TaskStep,
} from './model';

/**
 * 任务管理相关的数据结构与调用。
 *
 * 任务状态只有 12 个，`docs/ui.md` §3.4 规定标签必须与后端枚举一一对应，
 * 不允许同义异名。
 */

/** 任务详情。 */
export interface TaskDetail {
  task: Task;
  steps: TaskStep[];
  context: TaskContextSnapshot | null;
  artifacts: Artifact[];
}

/** 恢复决策。 */
export type RecoveryAction =
  | { action: 'finished' }
  | { action: 'resume'; task_id: string; next_step: number }
  | { action: 'retry'; task_id: string; step_id: string; step_seq: number }
  | {
      action: 'needs_human';
      task_id: string;
      step_id: string;
      step_seq: number;
      reason: string;
    }
  | {
      /** 对外提交过、结果没记下来：先去外面的系统核实，别直接重发。 */
      action: 'external_unknown';
      task_id: string;
      step_id: string;
      step_seq: number;
      reason: string;
    };

/** 一个任务的恢复决策。 */
export interface RecoveryPlan {
  task: Task;
  action: RecoveryAction;
}

/** 列出任务。状态列表为空表示全部。 */
export async function fetchTasks(statuses?: TaskStatus[]): Promise<Task[]> {
  return await invoke<Task[]>(contract.commands.list, { statuses: statuses ?? null });
}

/**
 * 按技能查：这个技能跑过哪些任务。
 *
 * 查的是执行上下文里登记过的事实——没登记过的技能就是空列表。
 */
export async function fetchTasksBySkill(skillId: string): Promise<TaskHit[]> {
  return await invoke<TaskHit[]>(contract.commands.bySkill, { skillId });
}

/**
 * 按工具查：这个工具出现在哪些任务里。
 *
 * 两个来源都算：执行上下文登记过，或者某一步真的调过它。
 */
export async function fetchTasksByTool(toolId: string): Promise<TaskHit[]> {
  return await invoke<TaskHit[]>(contract.commands.byTool, { toolId });
}

/** 读出任务详情。 */
export async function fetchTaskDetail(taskId: string): Promise<TaskDetail> {
  return await invoke<TaskDetail>(contract.commands.detail, { taskId });
}

/** 暂停任务。 */
export async function pauseTask(taskId: string): Promise<Task> {
  return await invoke<Task>(contract.commands.pause, { taskId });
}

/** 继续任务。 */
export async function resumeTask(taskId: string): Promise<Task> {
  return await invoke<Task>(contract.commands.resume, { taskId });
}

/** 取消任务。 */
export async function cancelTask(taskId: string): Promise<Task> {
  return await invoke<Task>(contract.commands.cancel, { taskId });
}

/** 重试任务。 */
export async function retryTask(taskId: string): Promise<Task> {
  return await invoke<Task>(contract.commands.retry, { taskId });
}

/** 删除任务记录。产物与消息只是解绑，不会被删掉。 */
export async function deleteTask(taskId: string): Promise<void> {
  await invoke<void>(contract.commands.remove, { taskId });
}

/** 扫描未完成的任务，给出恢复决策。 */
export async function fetchRecoveryPlans(): Promise<RecoveryPlan[]> {
  return await invoke<RecoveryPlan[]>(contract.commands.recover);
}

/** 一次恢复的结果。 */
export interface RecoveryResult {
  task_id: string;
  /** 恢复动作：resume / retry / needs_human / external_unknown / finished。 */
  action: 'finished' | 'resume' | 'retry' | 'needs_human' | 'external_unknown';
  /** 任务现在的状态。 */
  status: string;
  /** 要不要人工处理。要的话机器就不动这个任务。 */
  needs_human: boolean;
  /** 为什么（需要人工处理时才有）。 */
  reason?: string;
  /** 恢复后从第几步接着跑。 */
  next_step?: number;
  /** 恢复后跑出来的正文（跑过了才有）。 */
  output?: string;
}

/**
 * 恢复一个任务：按步骤幂等性决定怎么恢复，然后接着跑。
 *
 * 需要人工处理的步骤机器不会替人拍板：那种情况下
 * 返回 `needs_human` 与原因，任务原地不动。
 */
export async function recoverTask(taskId: string): Promise<RecoveryResult> {
  return await invoke<RecoveryResult>(contract.commands.recoverOne, { taskId });
}
