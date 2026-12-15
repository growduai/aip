import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/diagnostics.json';

/**
 * 诊断报告。
 *
 * 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
 * 用户可以查看和管理所有本地数据——出了事要能查。
 */
export interface DiagnosticReport {
  /** 应用版本。 */
  app_version: string;
  /** 实例根目录。 */
  root: string;
  /** 数据库位置。 */
  database: string;
  /** 当前的 schema 版本。 */
  schema_version: number;
  /** 内置迁移的最新版本。 */
  latest_schema_version: number;
  /** 业务表数量。 */
  table_count: number;
  /** 资产文件数。 */
  asset_files: number;
  /** 资产字节数。 */
  asset_bytes: number;
  /** 备份数量。 */
  backup_count: number;
  /** 正在用的模型供应方。 */
  provider_id: string;
}

/** 一条日志。 */
export interface LogEntry {
  /** 级别：info / warn / error。 */
  level: string;
  /** 内容。 */
  message: string;
  /** 什么时候写的。 */
  at: string;
}

/** 出一份诊断报告。 */
export async function getDiagnostics(): Promise<DiagnosticReport> {
  return await invoke<DiagnosticReport>(contract.commands.getDiagnostics);
}

/** 列出最近的日志。 */
export async function listLogs(limit = 100): Promise<LogEntry[]> {
  return await invoke<LogEntry[]>(contract.commands.listLogs, { limit });
}

/**
 * 导出诊断包：报告与脱敏配置结构落成一个 zip。
 *
 * **日志默认不带**（产品化设计 §9.2 的「可选日志片段」）：
 * 勾了才带。返回包的落盘位置。
 */
export async function exportDiagnostics(includeLogs: boolean): Promise<string> {
  return await invoke<string>(contract.commands.exportDiagnostics, { includeLogs });
}

/** 清空日志。轮转会自动删旧的，这里是「现在全清」。 */
export async function clearLogs(): Promise<void> {
  return await invoke<void>(contract.commands.clearLogs);
}
