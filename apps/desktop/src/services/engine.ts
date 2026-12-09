import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/engine.json';

/**
 * 引擎配置：三个仓的路径与解释器的路径。
 *
 * **引擎不在安装包里**：这三个仓要另外装（`docs/kernel.md` §2.12）。
 * 这里配的是「它们在哪儿」。
 */
export interface EngineConfig {
  aim: string;
  aid: string;
  aiv: string;
  python: string;
}

/**
 * 一个路径从哪来、现在生效的是哪个。
 *
 * 界面里配的值与环境变量里的值都在这儿，用户能看出**现在用的是哪一个**。
 */
export interface PathSource {
  /** 界面里配的值。 */
  界面: string;
  /** 环境变量里的值。 */
  环境: string;
  /** 实际生效的值。没配就是空串。 */
  生效: string;
  /** 生效值来自哪儿：「界面配置」/「环境变量」/「缺省路径」/「未配」。 */
  来自: string;
}

/** 引擎状态：四个路径各自的情况。 */
export interface EngineStatus {
  aim: PathSource;
  aid: PathSource;
  aiv: PathSource;
  python: PathSource;
}

/**
 * 体检一项的结论。
 *
 * **结论分四档**：「通过」/「不通过」/「提醒」/「未知」——
 * 版本对不上不等于装坏了，把它算成「不通过」会让人以为流水线跑不了；
 * 探针超时是「未知」不是「通过」——说不准的结果不许当成能跑。
 */
export interface EngineCheckItem {
  项: string;
  结论: string;
  详情: string;
}

/** 体检报告。 */
export interface EngineCheckReport {
  项: EngineCheckItem[];
}

/** 读引擎配置。 */
export async function getEngineConfig(): Promise<EngineConfig> {
  return await invoke<EngineConfig>(contract.commands.engineGetConfig);
}

/** 存引擎配置。 */
export async function saveEngineConfig(config: EngineConfig): Promise<EngineConfig> {
  return await invoke<EngineConfig>(contract.commands.engineSaveConfig, { config });
}

/** 读当前生效的引擎路径状态。 */
export async function getEngineStatus(): Promise<EngineStatus> {
  return await invoke<EngineStatus>(contract.commands.engineGetStatus);
}

/**
 * 体检：解释器、依赖、三个仓、版本。
 *
 * **这一条是真的去跑**：探针、目录、版本都得有实际执行的结果。
 */
export async function checkEngine(): Promise<EngineCheckReport> {
  return await invoke<EngineCheckReport>(contract.commands.engineCheck);
}
