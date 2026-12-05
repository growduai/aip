import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/creation.json';

/**
 * 创作相关的数据结构与调用。
 *
 * 命令名取自 `contract/creation.json`——前端不另写一份命令名
 * （`contract/*.json` 就是前后端之间的词汇表）。
 */

/**
 * 形象体检的报告。
 *
 * **字段名用英文**：这是前后端之间的词汇，前端这边全是英文
 * （`contract/*.json` 与 `services/*.ts`）。后端的 DTO 也是英文
 * （`src-tauri/src/creation.rs` 的 `身份体检Dto`）。
 */
export interface IdentityDoctorReport {
  /** 退出码：`0` 齐了、`1` 缺东西。 */
  exit_code: number;
  /** doctor 的输出行。 */
  lines: string[];
  /** 齐了没有。 */
  ready: boolean;
}

/**
 * 起一个创作任务。
 *
 * **立刻返回任务标识**：活儿在后台线程里跑，跑片子的那几分钟里
 * 界面得能用。
 */
export async function startCreation(request: string): Promise<string> {
  return await invoke<string>(contract.commands.start, { request });
}

/**
 * 重跑某一步。
 *
 * **`seq` 是这条流水线里的第几步**（0 写母稿、1 图文编译、2 成片），
 * 不是 `task_steps` 里的行号——重跑是**追加新行**，行号接着往下排，
 * 拿行号去重跑会被后端当成「没有第几步」。
 */
export async function rerunCreationStep(taskId: string, seq: number): Promise<void> {
  await invoke<void>(contract.commands.rerun, { taskId, seq });
}

/** 形象体检：契约齐不齐。 */
export async function fetchIdentityDoctor(): Promise<IdentityDoctorReport> {
  return await invoke<IdentityDoctorReport>(contract.commands.identityDoctor);
}
