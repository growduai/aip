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
  /**
   * 导出报告（`identity.bundle/1`）：同步了哪一版人、哪些字段进了契约、
   * 省略了什么、用了哪些资产。后端没写成报告时是 `undefined`。
   *
   * **有它才许说「已同步」**：界面上的每句结论都要有这份账撑着
   * （`docs/kernel.md` §2.9.1——没有报告不能称为身份已同步）。
   */
  bundle?: IdentityBundleReport;
}

/** 导出报告里的一省略项：没写进契约的字段与原因。 */
export interface IdentityBundleOmission {
  field: string;
  reason: string;
}

/** 导出报告：平台同步给 aim 的那份账（`identity-bundle.json`）。 */
export interface IdentityBundleReport {
  /** 报告 schema（`identity.bundle/1`）。 */
  schema: string;
  /** 契约内容摘要（任务快照记的同一份）。 */
  bundle_digest: string;
  /** 同步时 aim 契约形状的版本。 */
  aim_schema: number;
  /** 来源人格：谁、哪一版。 */
  persona: { person_id: string; release_id: string };
  /** 进了契约的字段与出处。 */
  mapped: { field: string; from: string }[];
  /** 被省略的项与原因。 */
  omitted: IdentityBundleOmission[];
  /** 生效的身份资产（校验和与授权）。 */
  assets: {
    asset_id: string;
    kind: string;
    version: number;
    checksum: string;
  }[];
  /** doctor 的结论（体检跑完才有）。 */
  doctor: { exit_code: number; ready: boolean } | null;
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
