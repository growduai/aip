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

/**
 * 一步在流水线里的位置，以及它最新的一次尝试。
 *
 * **重跑是追加行**：同一个步骤名在一条任务里于是有好几行，
 * 旧的那几行是上一次的事实（`docs/kernel.md` §2.6.2）。
 */
export interface 步骤组 {
  /** 最新那一行：尝试号最大的那行。 */
  行: TaskStep;
  /** 这一步在流水线里的次序（0 起）——重跑要的是它。 */
  步序: number;
  /** 这一步名下的所有行，按先后排。 */
  全部: TaskStep[];
}

/**
 * 把步骤行按名字分组，每组留最新的一次尝试。
 *
 * **次序取这一组最早的那行的行号**：第一次跑时三步的行号就是 0、1、2，
 * 正好是流水线里的次序；重跑追加的行往后排，不影响它。
 */
export function 分步骤(步们: TaskStep[]): 步骤组[] {
  const 表 = new Map<string, TaskStep[]>();
  for (const 步 of 步们) {
    const 组 = 表.get(步.name);
    if (组 === undefined) {
      表.set(步.name, [步]);
      continue;
    }
    组.push(步);
  }
  return [...表.entries()]
    .map(([, 全部]) => {
      const 排好的 = [...全部].sort(
        (一, 二) => 尝试号(一) - 尝试号(二) || 一.seq - 二.seq,
      );
      const 最新 = 排好的[排好的.length - 1];
      return {
        行: 最新,
        步序: Math.min(...排好的.map((步) => 步.seq)),
        全部: 排好的,
      };
    })
    .sort((一, 二) => 一.步序 - 二.步序);
}

/**
 * 这一行的尝试号。
 *
 * **没有这一列的老数据算第一次**：老库的行没有尝试号，
 * 界面上不该因此空出「第 0 次」这种看不懂的东西。
 */
export function 尝试号(步: TaskStep): number {
  return 步.attempt ?? 1;
}

/**
 * 这一步依赖哪几步（人话）。
 *
 * **依赖是显式的**：排在后面不等于依赖前面——界面上要说得清
 * 「这一步的上游是谁」，用户才知道换输入会波及到哪
 * （`docs/kernel.md` §2.6.2）。
 *
 * 没有上游就返回空串：老数据没有这一列，不该显示成「依赖：无」。
 */
export function 依赖说明(步: TaskStep): string {
  const 上游 = 步.depends_on ?? [];
  if (上游.length === 0) {
    return '';
  }
  return `依赖 ${上游.join('、')}`;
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
