import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/skill.json';
import { listSkillVersions, listSkills, saveSkill, toggleSkill } from './skill';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('技能服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('列技能时只列启用的开关用驼峰传', async () => {
    invokeMock.mockResolvedValue([]);

    await listSkills(true);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listSkills, {
      enabledOnly: true,
    });
  });

  it('存技能时整个技能按驼峰传过去', async () => {
    invokeMock.mockResolvedValue({});
    const skill = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: null,
      output_schema: null,
      permissions: null,
      enabled: true,
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };

    await saveSkill(skill);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.saveSkill, { skill });
  });

  it('启停技能时标识与开关都传过去', async () => {
    invokeMock.mockResolvedValue({});

    await toggleSkill('skill-article', false);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.toggleSkill, {
      skillId: 'skill-article',
      enabled: false,
    });
  });

  it('列版本时技能标识用驼峰传', async () => {
    invokeMock.mockResolvedValue([]);

    await listSkillVersions('skill-article');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listSkillVersions, {
      skillId: 'skill-article',
    });
  });
});
