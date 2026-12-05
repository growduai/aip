import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/settings.json';
import {
  checkLocalModel,
  fetchLocalModelEndpoint,
  fetchProviderConfig,
  getCapabilityConfig,
  listCapabilityConfigs,
  listInstancePaths,
  listLocalModels,
  listModelProfiles,
  listProviderConfigs,
  saveLocalModelEndpoint,
  saveModelProfile,
  saveProviderConfig,
  selectLocalModel,
  setCapabilitySwitch,
} from './settings';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('设置服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('列供应方用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await listProviderConfigs();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listProviderConfigs);
  });

  it('存供应方时整个配置按驼峰传过去', async () => {
    invokeMock.mockResolvedValue({});
    const provider = {
      provider_id: 'openai',
      display_name: 'OpenAI',
      kind: 'llm' as const,
      endpoint: 'https://api.openai.com/v1',
      api_key_ref: 'keychain:openai',
      enabled: true,
      config: { region: 'cn-north' },
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };

    await saveProviderConfig(provider);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.saveProviderConfig, { provider });
  });

  it('读供应方配置用驼峰传供应方标识', async () => {
    invokeMock.mockResolvedValue({
      provider_id: 'openai',
      display_name: 'OpenAI',
      kind: 'llm',
      endpoint: 'https://api.openai.com/v1',
      enabled: true,
      config: { region: 'cn-north' },
      has_api_key_ref: true,
      model_ids: ['gpt-4o-mini'],
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    });

    const 详情 = await fetchProviderConfig('openai');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getProviderConfig, {
      providerId: 'openai',
    });
    expect(详情.has_api_key_ref).toBe(true);
    expect(详情.model_ids).toEqual(['gpt-4o-mini']);
  });

  it('读供应方配置时不带密钥引用本身', async () => {
    invokeMock.mockResolvedValue({
      provider_id: 'openai',
      display_name: 'OpenAI',
      kind: 'llm',
      endpoint: 'https://api.openai.com/v1',
      enabled: true,
      config: {},
      has_api_key_ref: false,
      model_ids: [],
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    });

    const 详情 = await fetchProviderConfig('openai');

    expect(详情.has_api_key_ref).toBe(false);
    expect('api_key_ref' in 详情).toBe(false);
  });

  it('列模型档案时供应方用驼峰传', async () => {
    invokeMock.mockResolvedValue([]);

    await listModelProfiles('openai');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listModelProfiles, {
      providerId: 'openai',
    });
  });

  it('存模型档案时整个档案按驼峰传过去', async () => {
    invokeMock.mockResolvedValue({});
    const profile = {
      model_profile_id: 'mp-1',
      provider_id: 'openai',
      model_id: 'gpt-4o-mini',
      model_version: null,
      temperature: 0.7,
      context_window: 128000,
      timeout_ms: 30000,
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };

    await saveModelProfile(profile);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.saveModelProfile, { profile });
  });

  it('读能力配置时能力名与数字人都按驼峰传', async () => {
    invokeMock.mockResolvedValue({});

    await getCapabilityConfig('privacy', 'v-people-growdu');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getCapabilityConfig, {
      capability: 'privacy',
      personId: 'v-people-growdu',
    });
  });

  it('设开关时键与值都传过去', async () => {
    invokeMock.mockResolvedValue({});

    await setCapabilitySwitch('privacy', undefined, 'allow_remote_calls', true);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.setCapabilitySwitch, {
      capability: 'privacy',
      personId: undefined,
      key: 'allow_remote_calls',
      value: true,
    });
  });

  it('列能力配置用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await listCapabilityConfigs();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listCapabilityConfigs, {
      personId: undefined,
    });
  });

  it('列实例目录清单用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({
      root: '/tmp/vpeople',
      database: '/tmp/vpeople/data/vpeople.sqlite',
      assets: '/tmp/vpeople/data/assets',
      models: '/tmp/vpeople/data/models',
      logs: '/tmp/vpeople/data/logs',
      backups: '/tmp/vpeople/data/backups',
    });

    const 路径 = await listInstancePaths();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listInstancePaths);
    expect(路径.database).toBe('/tmp/vpeople/data/vpeople.sqlite');
  });

  it('读本地模型地址用契约里的命令名', async () => {
    invokeMock.mockResolvedValue('http://127.0.0.1:11434/v1');

    const 地址 = await fetchLocalModelEndpoint();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.localModelGetEndpoint);
    expect(地址).toBe('http://127.0.0.1:11434/v1');
  });

  it('存本地模型地址时地址按驼峰传过去', async () => {
    invokeMock.mockResolvedValue('http://127.0.0.1:11434/v1');

    await saveLocalModelEndpoint('http://127.0.0.1:11434/v1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.localModelSaveEndpoint, {
      endpoint: 'http://127.0.0.1:11434/v1',
    });
  });

  it('读本地模型列表用契约里的命令名', async () => {
    invokeMock.mockResolvedValue(['qwen2.5:7b']);

    const 列表 = await listLocalModels();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.localModelList);
    expect(列表).toEqual(['qwen2.5:7b']);
  });

  it('本地模型状态检查用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({
      endpoint: 'http://127.0.0.1:11434/v1',
      reachable: true,
      model_count: 2,
      detail: '连上了',
    });

    const 状态 = await checkLocalModel();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.localModelStatus);
    expect(状态.reachable).toBe(true);
    expect(状态.model_count).toBe(2);
  });

  it('选用本地模型时只报模型名，档案由后端建', async () => {
    invokeMock.mockResolvedValue({});

    await selectLocalModel('qwen2.5:7b');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.localModelSelect, {
      model: 'qwen2.5:7b',
    });
  });
});
