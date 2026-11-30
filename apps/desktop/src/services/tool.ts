import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/tool.json';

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
  created_at: string;
  updated_at: string;
}

/** 列出注册表里的工具。 */
export async function listTools(): Promise<Tool[]> {
  return await invoke<Tool[]>(contract.commands.listTools);
}

/** 启用或停用一个工具。停用后它不再被注册进运行时。 */
export async function toggleTool(toolId: string, enabled: boolean): Promise<Tool> {
  return await invoke<Tool>(contract.commands.toggleTool, { toolId, enabled });
}
