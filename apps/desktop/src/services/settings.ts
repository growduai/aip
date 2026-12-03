import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/settings.json';
import type {
  CapabilityConfig,
  ModelProfile,
  ProviderConfig,
  ProviderConfigDetail,
} from './model';

/**
 * 设置相关的数据结构与命令。
 *
 * 字段名沿用后端 `vp_domain::settings` 的 snake_case 序列化结果，
 * 与后端逐字对应。
 */

/** 实例的目录清单（`ui.md` §4.8「数据管理」）。 */
export interface InstancePaths {
  root: string;
  database: string;
  assets: string;
  models: string;
  logs: string;
  backups: string;
}

/** 列出全部模型供应方配置。 */
export async function listProviderConfigs(): Promise<ProviderConfig[]> {
  return await invoke<ProviderConfig[]>(contract.commands.listProviderConfigs);
}

/**
 * 读一个模型供应方的配置详情。
 *
 * **只有非密信息**：密钥引用本身不在这儿，只给「配了没有」
 * （`kernel.md` §11.2）。
 */
export async function fetchProviderConfig(
  providerId: string,
): Promise<ProviderConfigDetail> {
  return await invoke<ProviderConfigDetail>(contract.commands.getProviderConfig, {
    providerId,
  });
}

/** 保存一个模型供应方配置。 */
export async function saveProviderConfig(
  provider: ProviderConfig,
): Promise<ProviderConfig> {
  return await invoke<ProviderConfig>(contract.commands.saveProviderConfig, { provider });
}

/** 列出模型档案。不给供应方就列全部。 */
export async function listModelProfiles(providerId?: string): Promise<ModelProfile[]> {
  return await invoke<ModelProfile[]>(contract.commands.listModelProfiles, { providerId });
}

/** 保存一个模型档案。 */
export async function saveModelProfile(profile: ModelProfile): Promise<ModelProfile> {
  return await invoke<ModelProfile>(contract.commands.saveModelProfile, { profile });
}

/** 列出能力配置。不给数字人就列全部。 */
export async function listCapabilityConfigs(personId?: string): Promise<CapabilityConfig[]> {
  return await invoke<CapabilityConfig[]>(contract.commands.listCapabilityConfigs, { personId });
}

/** 读一项能力配置。没有的话后端会给一份默认的。 */
export async function getCapabilityConfig(
  capability: string,
  personId?: string,
): Promise<CapabilityConfig> {
  return await invoke<CapabilityConfig>(contract.commands.getCapabilityConfig, {
    capability,
    personId,
  });
}

/**
 * 设一个能力开关。
 *
 * 必开的核验层（L0、L1）后端会拒绝——界面上也不该给它们开关。
 */
export async function setCapabilitySwitch(
  capability: string,
  personId: string | undefined,
  key: string,
  value: boolean,
): Promise<CapabilityConfig> {
  return await invoke<CapabilityConfig>(contract.commands.setCapabilitySwitch, {
    capability,
    personId,
    key,
    value,
  });
}

/** 列出实例的目录清单。 */
export async function listInstancePaths(): Promise<InstancePaths> {
  return await invoke<InstancePaths>(contract.commands.listInstancePaths);
}
