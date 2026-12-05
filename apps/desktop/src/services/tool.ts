import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/tool.json';
import type { ToolVersion } from './model';

/**
 * 注册表里的一个工具。
 *
 * 工具表描述「这个工具是什么、要什么权限、能不能用」——
 * 停用的工具不注册进运行时，所以「停用」在这里是真停用。
 */
export interface Tool {
  tool_id: string;
  display_name: string;
  description: string;
  /** 这个工具要的权限（JSON 数组文本）。 */
  permissions: string;
  enabled: boolean;
  /** 配额窗口内最多调几次。空 = 不限。 */
  quota_limit: number | null;
  /** 配额窗口多长（秒）。 */
  quota_window_seconds: number | null;
  /** 版本号列表，从新到旧。 */
  versions: string[];
  created_at: string;
  updated_at: string;
}

/**
 * 配额余量。
 *
 * **「已发起」不是「已成功」**：额度花出去的是一次机会，
 * 失败的那次也算数。数字是后端从审计表数出来的，不是界面上记的。
 */
export interface ToolQuotaUsage {
  tool_id: string;
  /** 窗口内最多调几次。空 = 不限。 */
  quota_limit: number | null;
  /** 窗口多长（秒）。 */
  quota_window_seconds: number | null;
  /** 窗口内已经发起过几次。 */
  used: number;
  /** 还能发起几次。无限额时是空。 */
  remaining: number | null;
}

/** 列出注册表里的工具。 */
export async function listTools(): Promise<Tool[]> {
  return await invoke<Tool[]>(contract.commands.listTools);
}

/** 启用或停用一个工具。停用后它不再被注册进运行时。 */
export async function toggleTool(toolId: string, enabled: boolean): Promise<Tool> {
  return await invoke<Tool>(contract.commands.toggleTool, { toolId, enabled });
}

/** 列出某个工具的全部版本。 */
export async function listToolVersions(toolId: string): Promise<ToolVersion[]> {
  return await invoke<ToolVersion[]>(contract.commands.listToolVersions, { toolId });
}

/**
 * 设配额：窗口内最多调几次。
 *
 * 限额与窗口要一起填——只填一个说不清「多久调几次」。
 * 两个都传 null = 不限。
 */
export async function setToolQuota(
  toolId: string,
  quotaLimit: number | null,
  quotaWindowSeconds: number | null,
): Promise<Tool> {
  return await invoke<Tool>(contract.commands.setToolQuota, {
    toolId,
    quotaLimit,
    quotaWindowSeconds,
  });
}

/** 配额余量：窗口里已经发起过几次、还剩几次。 */
export async function toolQuotaUsage(toolId: string): Promise<ToolQuotaUsage> {
  return await invoke<ToolQuotaUsage>(contract.commands.toolQuotaUsage, { toolId });
}
