import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/skill.json';
import type { Skill, SkillVersion } from './model';

/**
 * 技能列表项。
 *
 * 在技能本身之外多带两样：版本号列表，与「服务哪些任务类型」——
 * 界面要一眼看见这个技能管什么事。
 */
export interface SkillView {
  skill_id: string;
  display_name: string;
  description: string;
  input_schema: string | null;
  output_schema: string | null;
  permissions: string | null;
  enabled: boolean;
  versions: string[];
  task_types: string[];
}

/** 列出技能。 */
export async function listSkills(enabledOnly: boolean): Promise<SkillView[]> {
  return await invoke<SkillView[]>(contract.commands.listSkills, { enabledOnly });
}

/** 保存一个技能。 */
export async function saveSkill(skill: Skill): Promise<Skill> {
  return await invoke<Skill>(contract.commands.saveSkill, { skill });
}

/** 启用或停用技能。 */
export async function toggleSkill(skillId: string, enabled: boolean): Promise<Skill> {
  return await invoke<Skill>(contract.commands.toggleSkill, { skillId, enabled });
}

/** 列出某个技能的全部版本。 */
export async function listSkillVersions(skillId: string): Promise<SkillVersion[]> {
  return await invoke<SkillVersion[]>(contract.commands.listSkillVersions, { skillId });
}
