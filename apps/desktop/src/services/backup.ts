import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/backup.json';

/**
 * 一份备份的说明。
 *
 * 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
 * 可以完整备份并恢复到另一台机器。
 */
export interface BackupInfo {
  backup_id: string;
  created_at: string;
  /** 备份时的 schema 版本。 */
  schema_version: number;
  /** 数据库快照的字节数。 */
  database_bytes: number;
  /** 资产与配置的字节数。 */
  asset_bytes: number;
  /** 备份目录的绝对路径。 */
  path: string;
}

/** 创建一份备份。 */
export async function createBackup(): Promise<BackupInfo> {
  return await invoke<BackupInfo>(contract.commands.createBackup);
}

/** 列出全部备份。 */
export async function listBackups(): Promise<BackupInfo[]> {
  return await invoke<BackupInfo[]>(contract.commands.listBackups);
}

/**
 * 恢复某个备份。
 *
 * 恢复要重启之后才生效：应用开着数据库的时候把它换掉，
 * 连接会拿着旧文件继续跑。
 */
export async function restoreBackup(backupId: string): Promise<string> {
  return await invoke<string>(contract.commands.restoreBackup, { backupId });
}

/** 本次启动应用的恢复结果。 */
export interface RestoreResult {
  /** 被应用的备份标识。 */
  backup_id: string;
  /** 引用完整性检查中缺失的文件。 */
  missing_files: string[];
}

/**
 * 读本次启动的恢复结果。
 *
 * 恢复发生在启动时，没有恢复过就是 `null`。
 */
export async function fetchRestoreResult(): Promise<RestoreResult | null> {
  return await invoke<RestoreResult | null>(contract.commands.getRestoreResult);
}
