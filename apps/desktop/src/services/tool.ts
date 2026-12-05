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

/**
 * 用户自己加的一个工具。
 *
 * **形态只有一个：HTTP**（方法 + 地址 + 超时）。
 *
 * **secret_ref 是引用不是密钥**：密钥本身从环境变量读，
 * 不进界面、不进数据库。
 */
export interface UserTool {
  tool_id: string;
  display_name: string;
  description: string;
  /** HTTP 方法。 */
  method: string;
  /** 地址。 */
  url: string;
  /** 时限（秒）。 */
  timeout_seconds: number;
  /** 密钥引用（如 `env:MY_API_TOKEN`）。空 = 不带凭据。 */
  secret_ref: string | null;
  /** 是不是只读的方法——只读的不用人工点头。 */
  read_only: boolean;
}

/**
 * 注册一个用户自定义工具。
 *
 * **secretRef 填引用**（`env:变量名`），不是密钥本身。
 *
 * **整个工具收在 `tool` 这一个键里**：七个字段平铺传，
 * 后端少收一个、多收一个都不会有编译器提醒——收成一个对象之后，
 * 漏填与错位都摆在明面上。字段名用下划线：这是数据字段，
 * 不是命令参数名。
 */
export async function registerUserTool(
  toolId: string,
  displayName: string,
  description: string,
  method: string,
  url: string,
  timeoutSeconds: number,
  secretRef: string | null,
): Promise<UserTool> {
  return await invoke<UserTool>(contract.commands.registerUserTool, {
    tool: {
      tool_id: toolId,
      display_name: displayName,
      description,
      method,
      url,
      timeout_seconds: timeoutSeconds,
      secret_ref: secretRef,
    },
  });
}

/** 列出全部用户自定义工具。 */
export async function listUserTools(): Promise<UserTool[]> {
  return await invoke<UserTool[]>(contract.commands.listUserTools);
}

/** 读一个用户自定义工具。 */
export async function getUserTool(toolId: string): Promise<UserTool> {
  return await invoke<UserTool>(contract.commands.getUserTool, { toolId });
}

/** 删掉一个用户自定义工具。 */
export async function deleteUserTool(toolId: string): Promise<void> {
  return await invoke<void>(contract.commands.deleteUserTool, { toolId });
}
