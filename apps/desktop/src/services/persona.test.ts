import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/persona.json';
import {
  comparePersonaVersions,
  fetchPersona,
  fetchPersonaVersions,
  publishPersona,
  rollbackPersona,
  savePersonaDraft,
  type PersonaContract,
} from './persona';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

function 契约(): PersonaContract {
  return {
    schema_version: '1.0',
    person_id: 'v-people-growdu',
    identity: {
      display_name: 'Growdu',
      positioning: '技术型数字人',
      background: null,
      audience: [],
      redlines: ['不编造技术事实'],
    },
    tone: {
      language: 'zh-CN',
      style: [],
      preferences: [],
      forbidden_phrases: [],
      vocabulary: {},
      output_format: null,
    },
    stance: {
      traits: [],
      temperament: [],
      values: [],
      principles: [],
      decision_rules: [],
      allowed_behaviors: [],
      forbidden_behaviors: [],
      uncertainty_policy: null,
      safety_constraints: [],
    },
    taste: {
      topics: [],
      formats: [],
      aesthetic: [],
      preferred_models: [],
      preferred_tools: [],
      modality_preferences: {},
    },
  };
}

describe('人格服务', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('读取人格调用契约里声明的命令', async () => {
    invokeMock.mockResolvedValue(null);

    await fetchPersona();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getPersona);
  });

  it('列出版本调用契约里声明的命令', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchPersonaVersions();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listVersions);
  });

  it('保存草稿把契约原样传给后端', async () => {
    invokeMock.mockResolvedValue(null);
    const persona = 契约();

    await savePersonaDraft(persona);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.saveDraft, { contract: persona });
  });

  it('发布与回滚都带审批人与评测记录', async () => {
    invokeMock.mockResolvedValue(null);

    await publishPersona('rel-001', 'human:owner', 'eval-001');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.publish, {
      releaseId: 'rel-001',
      approvedBy: 'human:owner',
      evaluationId: 'eval-001',
    });

    await rollbackPersona('rel-002', 'human:owner', 'eval-002');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.rollback, {
      targetReleaseId: 'rel-002',
      approvedBy: 'human:owner',
      evaluationId: 'eval-002',
    });
  });

  it('比较版本调用契约里声明的命令', async () => {
    invokeMock.mockResolvedValue([]);

    await comparePersonaVersions('rel-001', 'rel-002');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.compare, {
      leftReleaseId: 'rel-001',
      rightReleaseId: 'rel-002',
    });
  });

  it('契约里的命令名互不重复', () => {
    const names = Object.values(contract.commands);
    expect(new Set(names).size).toBe(names.length);
  });

  it('契约里的资产类别与权威定义一致', () => {
    expect(contract.assetKinds).toEqual(['identity', 'tone', 'stance', 'taste']);
  });
});
