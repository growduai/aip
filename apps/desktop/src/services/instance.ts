import { invoke } from '@tauri-apps/api/core';

/**
 * 桌面端实例信息。
 *
 * 字段与后端 `get_instance_info` 命令的返回值一一对应，
 * 由 `vp-storage` 的 `InstanceInfo` 序列化而来。
 */
export interface InstanceInfo {
  instanceId: string;
  personId: string;
  displayName: string;
  schemaVersion: number;
  root: string;
  personCreated: boolean;
}

/** 是否运行在 Tauri 桌面运行时内。 */
export function isDesktopRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/**
 * 读取当前实例信息。
 *
 * 浏览器预览下没有实例，返回 `null`——不伪造实例状态。
 */
export async function fetchInstanceInfo(): Promise<InstanceInfo | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  return await invoke<InstanceInfo>('get_instance_info');
}
