import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/setup.json';

/**
 * 首次启动向导的状态。
 *
 * 依据 `docs/design-alignment-v1.0.md` G-08：首版向导可简化。
 *
 * 字段名沿用后端 `vp_storage::setup::SetupStatus` 的 snake_case
 * 序列化结果，与后端逐字对应。
 */
export interface SetupStatus {
  /** 是否已经不需要走向导了。 */
  setup_completed: boolean;
  /** 数字人当前显示名。 */
  display_name: string;
  /** 数字人标识。 */
  person_id: string;
  /** 实例根目录。 */
  root: string;
  /** 当前数据库 schema 版本。 */
  schema_version: number;
}

/** 读向导状态。 */
export async function fetchSetupStatus(): Promise<SetupStatus> {
  return await invoke<SetupStatus>(contract.commands.getSetupStatus);
}

/** 标记向导已完成：之后不再弹。 */
export async function completeSetup(): Promise<void> {
  await invoke<void>(contract.commands.completeSetup);
}

/** 改数字人显示名，返回改完之后的向导状态。 */
export async function renamePerson(displayName: string): Promise<SetupStatus> {
  return await invoke<SetupStatus>(contract.commands.renamePerson, { displayName });
}
