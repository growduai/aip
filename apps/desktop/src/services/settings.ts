import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/settings.json';
import type {
  CapabilityConfig,
  ModelProfile,
  ProviderConfig,
  ProviderConfigDetail,
  本地模型状态,
} from './model';

/**
 * 设置相关的数据结构与命令。
 *
 * 字段名沿用后端 `vp_domain::settings` 的 snake_case 序列化结果，
 * 与后端逐字对应。
 */

/** 实例的目录清单（`docs/ui.md` §4.8「数据管理」）。 */
export interface InstancePaths {
  root: string;
  database: string;
  assets: string;
  models: string;
  logs: string;
  backups: string;
  exports: string;
}

/** 列出全部模型供应方配置。 */
export async function listProviderConfigs(): Promise<ProviderConfig[]> {
  return await invoke<ProviderConfig[]>(contract.commands.listProviderConfigs);
}

/**
 * 读一个模型供应方的配置详情。
 *
 * **只有非密信息**：密钥引用本身不在这儿，只给「配了没有」
 * （`docs/kernel.md` §11.2）。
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

/**
 * 读本地模型的地址。
 *
 * 没配就是空字符串——不是一个猜的地址。
 */
export async function fetchLocalModelEndpoint(): Promise<string> {
  return await invoke<string>(contract.commands.localModelGetEndpoint);
}

/**
 * 存本地模型的地址。
 *
 * **只存地址**：本机推理服务默认没有密钥。
 */
export async function saveLocalModelEndpoint(endpoint: string): Promise<string> {
  return await invoke<string>(contract.commands.localModelSaveEndpoint, { endpoint });
}

/**
 * 读本机服务上的模型清单。
 *
 * **后端是真的发请求**（`GET {地址}/models`）：发不出去会报错，
 * 这里不会拿到一个空数组冒充「服务上就这些模型」。
 */
export async function listLocalModels(): Promise<string[]> {
  return await invoke<string[]>(contract.commands.localModelList);
}

/**
 * 本地模型的状态检查。
 *
 * 后端真的去连一下：连上了就说连上了，连不上就说连不上。
 */
export async function checkLocalModel(): Promise<本地模型状态> {
  return await invoke<本地模型状态>(contract.commands.localModelStatus);
}

/**
 * 选用本机服务上的一个模型。
 *
 * **档案由后端建**：这里只报「选了哪个模型」——
 * 档案归哪个供应方、标识怎么拼，规矩在应用层
 * （`docs/kernel.md` §2.13.4）。界面自己拼一份，拼歪了就是
 * 「界面选的模型」与「后端跑的模型」不是同一个。
 */
export async function selectLocalModel(model: string): Promise<ModelProfile> {
  return await invoke<ModelProfile>(contract.commands.localModelSelect, { model });
}
