import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { listSkills, listSkillVersions, toggleSkill, type SkillView } from '../../services/skill';
import {
  deleteUserTool,
  listTools,
  listToolVersions,
  listUserTools,
  registerUserTool,
  setToolQuota,
  toggleTool,
  toolQuotaUsage,
  type Tool,
  type UserTool,
} from '../../services/tool';
import {
  createBackup,
  listBackups,
  restoreBackup,
  type BackupInfo,
} from '../../services/backup';
import { getDiagnostics, listLogs } from '../../services/diagnostics';
import {
  getCapabilityConfig,
  listCapabilityConfigs,
  listInstancePaths,
  listModelProfiles,
  listProviderConfigs,
  saveModelProfile,
  saveProviderConfig,
  setCapabilitySwitch,
} from '../../services/settings';
import type { CapabilityConfig, ModelProfile, ProviderConfig } from '../../services/model';
import { SettingsPage } from './SettingsPage';

vi.mock('../../services/diagnostics', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/diagnostics')>();
  return { ...actual, getDiagnostics: vi.fn(), listLogs: vi.fn() };
});

vi.mock('../../services/backup', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/backup')>();
  return { ...actual, createBackup: vi.fn(), listBackups: vi.fn(), restoreBackup: vi.fn() };
});

vi.mock('../../services/skill', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/skill')>();
  return {
    ...actual,
    listSkills: vi.fn(),
    listSkillVersions: vi.fn(),
    toggleSkill: vi.fn(),
  };
});

vi.mock('../../services/tool', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/tool')>();
  return {
    ...actual,
    listTools: vi.fn(),
    listToolVersions: vi.fn(),
    toggleTool: vi.fn(),
    setToolQuota: vi.fn(),
    toolQuotaUsage: vi.fn(),
    registerUserTool: vi.fn(),
    listUserTools: vi.fn(),
    deleteUserTool: vi.fn(),
  };
});

vi.mock('../../services/settings', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/settings')>();
  return {
    ...actual,
    listProviderConfigs: vi.fn(),
    saveProviderConfig: vi.fn(),
    listModelProfiles: vi.fn(),
    saveModelProfile: vi.fn(),
    listCapabilityConfigs: vi.fn(),
    getCapabilityConfig: vi.fn(),
    setCapabilitySwitch: vi.fn(),
    listInstancePaths: vi.fn(),
  };
});

const providersMock = vi.mocked(listProviderConfigs);
const saveProviderMock = vi.mocked(saveProviderConfig);
const profilesMock = vi.mocked(listModelProfiles);
const saveProfileMock = vi.mocked(saveModelProfile);
const capabilityListMock = vi.mocked(listCapabilityConfigs);
const capabilityMock = vi.mocked(getCapabilityConfig);
const switchMock = vi.mocked(setCapabilitySwitch);
const pathsMock = vi.mocked(listInstancePaths);
const skillsMock = vi.mocked(listSkills);
const versionsMock = vi.mocked(listSkillVersions);
const toggleSkillMock = vi.mocked(toggleSkill);
const toolsMock = vi.mocked(listTools);
const toolVersionsMock = vi.mocked(listToolVersions);
const toggleToolMock = vi.mocked(toggleTool);
const setToolQuotaMock = vi.mocked(setToolQuota);
const toolQuotaUsageMock = vi.mocked(toolQuotaUsage);
const registerUserToolMock = vi.mocked(registerUserTool);
const listUserToolsMock = vi.mocked(listUserTools);
const deleteUserToolMock = vi.mocked(deleteUserTool);
const createBackupMock = vi.mocked(createBackup);
const getDiagnosticsMock = vi.mocked(getDiagnostics);
const listLogsMock = vi.mocked(listLogs);
const listBackupsMock = vi.mocked(listBackups);
const restoreBackupMock = vi.mocked(restoreBackup);

function 供应方(overrides: Partial<ProviderConfig> = {}): ProviderConfig {
  return {
    provider_id: 'openai',
    display_name: 'OpenAI',
    kind: 'llm',
    endpoint: 'https://api.openai.com/v1',
    api_key_ref: 'keychain:openai',
    enabled: true,
    config: {},
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

function 档案(overrides: Partial<ModelProfile> = {}): ModelProfile {
  return {
    model_profile_id: 'mp-1',
    provider_id: 'openai',
    model_id: 'gpt-4o-mini',
    model_version: null,
    temperature: 0.7,
    context_window: 128000,
    timeout_ms: 30000,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

function 能力配置(overrides: Partial<CapabilityConfig> = {}): CapabilityConfig {
  return {
    capability_config_id: 'knowledge_verification',
    person_id: null,
    capability: 'knowledge_verification',
    config: {},
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  providersMock.mockResolvedValue([供应方()]);
  profilesMock.mockResolvedValue([档案()]);
  listBackupsMock.mockResolvedValue([]);
  getDiagnosticsMock.mockResolvedValue({
    app_version: '0.1.0',
    root: '/tmp/vpeople',
    database: '/tmp/vpeople/data/vpeople.sqlite',
    schema_version: 2,
    latest_schema_version: 2,
    table_count: 31,
    asset_files: 3,
    asset_bytes: 2048,
    backup_count: 0,
    provider_id: 'local',
  });
  listLogsMock.mockResolvedValue([]);
  createBackupMock.mockResolvedValue({
    backup_id: 'backup-1',
    created_at: '2026-01-01T00:00:00Z',
    schema_version: 2,
    database_bytes: 1024,
    asset_bytes: 2048,
    path: '/tmp/vpeople/data/backups/backup-1',
  });
  restoreBackupMock.mockResolvedValue('备份已就位，重启应用后恢复生效。');
  capabilityListMock.mockResolvedValue([]);
  capabilityMock.mockResolvedValue(能力配置());
  switchMock.mockResolvedValue(能力配置());
  saveProviderMock.mockResolvedValue(供应方());
  saveProfileMock.mockResolvedValue(档案());
  skillsMock.mockResolvedValue([]);
  versionsMock.mockResolvedValue([]);
  toolsMock.mockResolvedValue([]);
  toolVersionsMock.mockResolvedValue([]);
  listUserToolsMock.mockResolvedValue([]);
  toolQuotaUsageMock.mockResolvedValue({
    tool_id: 'web.fetch',
    quota_limit: null,
    quota_window_seconds: null,
    used: 0,
    remaining: null,
  });
  toggleSkillMock.mockResolvedValue({
    skill_id: 'skill-article',
    display_name: '文章创作',
    description: '写一篇技术文章',
    input_schema: null,
    output_schema: null,
    permissions: null,
    enabled: false,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
  });
  pathsMock.mockResolvedValue({
    root: '/tmp/vpeople',
    database: '/tmp/vpeople/data/vpeople.sqlite',
    assets: '/tmp/vpeople/data/assets',
    models: '/tmp/vpeople/data/models',
    logs: '/tmp/vpeople/data/logs',
    backups: '/tmp/vpeople/data/backups',
  });
});

describe('设置页', () => {
  it('渲染三个配置区域', async () => {
    render(<SettingsPage />);

    expect(await screen.findByRole('region', { name: '实例配置' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '模型与能力配置' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '隐私配置' })).toBeInTheDocument();
  });

  it('展示实例的六个目录位置', async () => {
    render(<SettingsPage />);

    expect(await screen.findByText('/tmp/vpeople/data/vpeople.sqlite')).toBeInTheDocument();
    expect(screen.getByText('/tmp/vpeople/data/assets')).toBeInTheDocument();
    expect(screen.getByText('/tmp/vpeople/data/models')).toBeInTheDocument();
    expect(screen.getByText('/tmp/vpeople/data/logs')).toBeInTheDocument();
    expect(screen.getByText('/tmp/vpeople/data/backups')).toBeInTheDocument();
  });

  it('列出模型供应方', async () => {
    render(<SettingsPage />);

    // 显示名也出现在模型档案的供应方下拉里，所以按列表逐个查。
    expect((await screen.findAllByText('OpenAI')).length).toBeGreaterThan(0);
    expect(screen.getByText(/https:\/\/api\.openai\.com\/v1/)).toBeInTheDocument();
  });

  it('新增供应方时把配置存下去', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('供应方标识'), 'ollama');
    await userEvent.type(screen.getByLabelText('供应方显示名'), '本机推理');
    await userEvent.type(screen.getByLabelText('接口地址'), 'http://127.0.0.1:11434');
    await userEvent.click(screen.getByRole('button', { name: '保存供应方' }));

    await waitFor(() => {
      expect(saveProviderMock).toHaveBeenCalled();
    });
    const 参数 = saveProviderMock.mock.calls[0][0];
    expect(参数.provider_id).toBe('ollama');
    expect(参数.display_name).toBe('本机推理');
    expect(参数.endpoint).toBe('http://127.0.0.1:11434');
  });

  it('列出模型档案', async () => {
    render(<SettingsPage />);

    expect(await screen.findByText(/gpt-4o-mini/)).toBeInTheDocument();
  });

  it('新建模型档案能填超时配置', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('模型标识'), 'gpt-4o');
    await userEvent.selectOptions(screen.getByLabelText('供应方'), 'openai');
    await userEvent.type(screen.getByLabelText('超时（毫秒）'), '30000');
    await userEvent.click(screen.getByRole('button', { name: '保存模型档案' }));

    await waitFor(() => {
      expect(saveProfileMock).toHaveBeenCalled();
    });
    const 档案 = saveProfileMock.mock.calls[0][0];
    expect(档案.timeout_ms).toBe(30000);
  });

  it('必开的核验层不可关', async () => {
    render(<SettingsPage />);

    expect(await screen.findByRole('checkbox', { name: 'L0 确定性核验' })).toBeDisabled();
    expect(screen.getByRole('checkbox', { name: 'L1 结构核验' })).toBeDisabled();
  });

  it('语义核验默认关闭', async () => {
    render(<SettingsPage />);

    expect(await screen.findByRole('checkbox', { name: 'L2 语义核验' })).not.toBeChecked();
  });

  it('开启语义核验要先确认，确认后才真的开', async () => {
    render(<SettingsPage />);

    const 开关 = await screen.findByRole('checkbox', { name: 'L2 语义核验' });
    await userEvent.click(开关);

    expect(
      await screen.findByText('即将开启语义核验。'),
    ).toBeInTheDocument();
    expect(switchMock).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole('button', { name: '确认开启' }));

    await waitFor(() => {
      expect(switchMock).toHaveBeenCalledWith(
        'knowledge_verification',
        undefined,
        'l2_semantic',
        true,
      );
    });
  });

  it('取消确认就不开', async () => {
    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('checkbox', { name: 'L2 语义核验' }));
    await userEvent.click(screen.getByRole('button', { name: '取消' }));

    await waitFor(() => {
      expect(screen.queryByText('即将开启语义核验。')).not.toBeInTheDocument();
    });
    expect(switchMock).not.toHaveBeenCalled();
  });

  it('隐私开关能开关', async () => {
    render(<SettingsPage />);

    const 开关 = await screen.findByRole('checkbox', { name: '允许远程模型调用' });
    expect(开关).not.toBeChecked();

    await userEvent.click(开关);

    await waitFor(() => {
      expect(switchMock).toHaveBeenCalledWith(
        'privacy',
        undefined,
        'allow_remote_calls',
        true,
      );
    });
  });

  it('敏感信息过滤默认开着', async () => {
    render(<SettingsPage />);

    expect(await screen.findByRole('checkbox', { name: '敏感信息过滤' })).toBeChecked();
  });

  it('能创建备份并列出备份记录', async () => {
    const 备份: BackupInfo = {
      backup_id: 'backup-1',
      created_at: '2026-01-01T00:00:00Z',
      schema_version: 2,
      database_bytes: 1024,
      asset_bytes: 2048,
      path: '/tmp/vpeople/data/backups/backup-1',
    };
    listBackupsMock.mockResolvedValue([备份]);

    render(<SettingsPage />);

    expect(await screen.findByText('backup-1')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: '创建备份' }));
    await waitFor(() => {
      expect(createBackupMock).toHaveBeenCalled();
    });
  });

  it('恢复备份会明说要重启才生效', async () => {
    const 备份: BackupInfo = {
      backup_id: 'backup-1',
      created_at: '2026-01-01T00:00:00Z',
      schema_version: 2,
      database_bytes: 1024,
      asset_bytes: 2048,
      path: '/tmp/vpeople/data/backups/backup-1',
    };
    listBackupsMock.mockResolvedValue([备份]);

    render(<SettingsPage />);
    await userEvent.click(await screen.findByRole('button', { name: '恢复这份备份' }));

    await waitFor(() => {
      expect(restoreBackupMock).toHaveBeenCalledWith('backup-1');
    });
    expect(await screen.findByText(/重启应用后恢复生效/)).toBeInTheDocument();
  });

  it('备份恢复说明备份含什么与什么时候生效', async () => {
    render(<SettingsPage />);

    expect(
      await screen.findByText(/备份含数据库的一致快照、资产与配置/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/恢复要重启应用后才生效/),
    ).toBeInTheDocument();
  });

  it('技能管理列出技能与它服务的任务类型', async () => {
    const 技能: SkillView = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: null,
      output_schema: null,
      permissions: 'fs:read',
      enabled: true,
      versions: ['1.1.0', '1.0.0'],
      task_types: ['article'],
    };
    skillsMock.mockResolvedValue([技能]);

    render(<SettingsPage />);

    expect(await screen.findByText('文章创作')).toBeInTheDocument();
    expect(screen.getByText('写一篇技术文章')).toBeInTheDocument();
    expect(screen.getByText(/服务任务类型：article/)).toBeInTheDocument();
    expect(screen.getByText(/版本：1.1.0、1.0.0/)).toBeInTheDocument();
  });

  it('技能能停用', async () => {
    const 技能: SkillView = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: null,
      output_schema: null,
      permissions: null,
      enabled: true,
      versions: ['1.0.0'],
      task_types: ['article'],
    };
    skillsMock.mockResolvedValue([技能]);

    render(<SettingsPage />);
    await userEvent.click(await screen.findByRole('button', { name: '停用' }));

    await waitFor(() => {
      expect(toggleSkillMock).toHaveBeenCalledWith('skill-article', false);
    });
  });

  it('技能管理显示输入输出契约', async () => {
    const 技能: SkillView = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: '{"topic":"string"}',
      output_schema: '{"article":"string"}',
      permissions: 'fs:read',
      enabled: true,
      versions: ['1.1.0', '1.0.0'],
      task_types: ['article'],
    };
    skillsMock.mockResolvedValue([技能]);

    render(<SettingsPage />);

    // 契约在设置页也要看得见（`ui.md` §4.8 的技能管理）。
    expect(await screen.findByText(/输入契约：\{"topic":"string"\}/)).toBeInTheDocument();
    expect(screen.getByText(/输出契约：\{"article":"string"\}/)).toBeInTheDocument();
  });

  it('契约空着就说没有约定', async () => {
    const 技能: SkillView = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: null,
      output_schema: null,
      permissions: null,
      enabled: true,
      versions: ['1.0.0'],
      task_types: ['article'],
    };
    skillsMock.mockResolvedValue([技能]);

    render(<SettingsPage />);

    expect(await screen.findByText(/输入契约：还没有约定/)).toBeInTheDocument();
    expect(screen.getByText(/输出契约：还没有约定/)).toBeInTheDocument();
  });

  it('点版本能下钻看版本历史', async () => {
    const 技能: SkillView = {
      skill_id: 'skill-article',
      display_name: '文章创作',
      description: '写一篇技术文章',
      input_schema: null,
      output_schema: null,
      permissions: null,
      enabled: true,
      versions: ['1.1.0', '1.0.0'],
      task_types: ['article'],
    };
    skillsMock.mockResolvedValue([技能]);
    versionsMock.mockResolvedValue([
      {
        skill_version_id: 'skill-article-v1.1.0',
        skill_id: 'skill-article',
        version: '1.1.0',
        workflow: JSON.stringify({
          task_types: ['article'],
          steps: [{ name: '读资料', tool: 'knowledge.search', input: '{request}' }],
        }),
        enabled: true,
        created_at: '2026-12-01T00:00:00Z',
      },
    ]);

    render(<SettingsPage />);
    await userEvent.click(await screen.findByRole('button', { name: /看版本历史/ }));

    await waitFor(() => {
      expect(versionsMock).toHaveBeenCalledWith('skill-article');
    });
    // 版本历史里要看得见这一步调了哪个工具。
    expect(await screen.findByText(/1\.1\.0 · 2026-12-01/)).toBeInTheDocument();
    expect(screen.getByText(/读资料/)).toBeInTheDocument();
    expect(screen.getByText(/knowledge\.search/)).toBeInTheDocument();
  });

  it('音色那段把人指向真有这些参数的地方', async () => {
    render(<SettingsPage />);

    // **指的地方得真的有这些参数**：身份资产那一栏不显示音色参数，
    // 别再让人去那儿找；有入口的是创作工坊页的「声音」那一栏。
    expect(await screen.findByText(/音色/)).toBeInTheDocument();
    expect(screen.queryByText(/在身份资产里管/)).toBeNull();
    expect(screen.getByText(/创作工坊页的「声音」那一栏/)).toBeInTheDocument();
  });
});

describe('工具注册表', () => {
  it('列出工具与它要的权限', async () => {
    const 工具: Tool = {
      tool_id: 'knowledge.search',
      display_name: '知识检索',
      description: '检索知识库',
      permissions: '["read"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    expect(await screen.findByText('知识检索')).toBeInTheDocument();
    expect(screen.getByText(/knowledge\.search/)).toBeInTheDocument();
    expect(screen.getByText(/\["read"\]/)).toBeInTheDocument();
  });

  it('工具能停用', async () => {
    const 工具: Tool = {
      tool_id: 'knowledge.search',
      display_name: '知识检索',
      description: '检索知识库',
      permissions: '["read"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);
    toggleToolMock.mockResolvedValue({ ...工具, enabled: false });

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '停用' }));

    await waitFor(() =>
      expect(toggleToolMock).toHaveBeenCalledWith('knowledge.search', false),
    );
  });

  it('执行通道标出来——它会走出本机', async () => {
    const 工具: Tool = {
      tool_id: 'web.fetch',
      display_name: '浏览网页',
      description: '抓一个网页，取出正文',
      permissions: '["execute"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    // 用户得知道它会碰到外面的世界，和只读本地知识库不是一回事。
    expect(await screen.findByText(/执行通道/)).toBeInTheDocument();
  });

  it('本地读的工具不标执行通道', async () => {
    const 工具: Tool = {
      tool_id: 'knowledge.search',
      display_name: '知识检索',
      description: '检索知识库',
      permissions: '["read"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    expect(await screen.findByText('知识检索')).toBeInTheDocument();
    expect(screen.queryByText(/执行通道/)).toBeNull();
  });

  it('工具显示它有哪几版', async () => {
    const 工具: Tool = {
      tool_id: 'knowledge.search',
      display_name: '知识检索',
      description: '检索知识库',
      permissions: '["read"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.1.0', '1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    // 工具版本不能只活在库里——界面要看得见（`ui.md` §4.8 的工具）。
    expect(await screen.findByText(/版本：1\.1\.0、1\.0\.0/)).toBeInTheDocument();
  });

  it('点版本能下钻看工具版本历史', async () => {
    const 工具: Tool = {
      tool_id: 'knowledge.search',
      display_name: '知识检索',
      description: '检索知识库',
      permissions: '["read"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.1.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);
    toolVersionsMock.mockResolvedValue([
      {
        tool_version_id: 'knowledge.search-v1.1.0',
        tool_id: 'knowledge.search',
        version: '1.1.0',
        created_at: '2026-12-01T00:00:00Z',
      },
    ]);

    render(<SettingsPage />);
    await userEvent.click(await screen.findByRole('button', { name: /看版本历史/ }));

    await waitFor(() => {
      expect(toolVersionsMock).toHaveBeenCalledWith('knowledge.search');
    });
    expect(await screen.findByText(/1\.1\.0 · 2026-12-01/)).toBeInTheDocument();
  });
  it('执行通道能设配额', async () => {
    const 工具: Tool = {
      tool_id: 'web.fetch',
      display_name: '浏览网页',
      description: '抓一个网页，取出正文',
      permissions: '["execute"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);
    setToolQuotaMock.mockResolvedValue(工具);

    render(<SettingsPage />);

    const 限额 = await screen.findByLabelText(/窗口内最多调/);
    const 窗口 = screen.getByLabelText(/窗口（秒）/);
    await userEvent.type(限额, '5');
    await userEvent.type(窗口, '3600');
    await userEvent.click(screen.getByRole('button', { name: '保存配额' }));

    await waitFor(() =>
      expect(setToolQuotaMock).toHaveBeenCalledWith('web.fetch', 5, 3600),
    );
  });

  it('配额只填一个不许保存', async () => {
    const 工具: Tool = {
      tool_id: 'web.fetch',
      display_name: '浏览网页',
      description: '抓一个网页，取出正文',
      permissions: '["execute"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    // 只填限额说不清「多久调几次」——当场说清，不替用户猜默认值。
    await userEvent.type(await screen.findByLabelText(/窗口内最多调/), '5');
    await userEvent.click(screen.getByRole('button', { name: '保存配额' }));

    expect(await screen.findByText(/限额与窗口一起填/)).toBeInTheDocument();
    expect(setToolQuotaMock).not.toHaveBeenCalled();
  });

  it('配额余量是后端给的数', async () => {
    const 工具: Tool = {
      tool_id: 'web.fetch',
      display_name: '浏览网页',
      description: '抓一个网页，取出正文',
      permissions: '["execute"]',
      enabled: true,
      quota_limit: 5,
      quota_window_seconds: 3600,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);
    toolQuotaUsageMock.mockResolvedValue({
      tool_id: 'web.fetch',
      quota_limit: 5,
      quota_window_seconds: 3600,
      used: 3,
      remaining: 2,
    });

    render(<SettingsPage />);

    // **数字是后端数出来的**：界面上不许自己编一个「还剩 N 次」。
    expect(await screen.findByText(/已发起 3 次 · 还剩 2 次/)).toBeInTheDocument();
  });

  it('没配配额就写「不限」', async () => {
    const 工具: Tool = {
      tool_id: 'web.fetch',
      display_name: '浏览网页',
      description: '抓一个网页，取出正文',
      permissions: '["execute"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

    expect(await screen.findByText('配额：不限')).toBeInTheDocument();
  });
});

describe('用户自定义工具', () => {
  function 用户工具(overrides: Partial<UserTool> = {}): UserTool {
    return {
      tool_id: 'my.api',
      display_name: '我的接口',
      description: '调一个自己的接口',
      method: 'GET',
      url: 'https://example.com/api',
      timeout_seconds: 20,
      secret_ref: null,
      read_only: true,
      ...overrides,
    };
  }

  it('列出用户自定义工具与它的方法地址', async () => {
    listUserToolsMock.mockResolvedValue([用户工具()]);

    render(<SettingsPage />);

    expect(await screen.findByText('我的接口')).toBeInTheDocument();
    expect(screen.getByText(/my\.api/)).toBeInTheDocument();
    expect(screen.getByText(/GET https:\/\/example\.com\/api/)).toBeInTheDocument();
  });

  it('密钥只显示引用不显示密钥本身', async () => {
    // 后端要是哪次把值一起带回来了，界面也不许显示它——
    // 界面上多一个字段，值就等于摊在屏幕上（还会进截图、进日志）。
    const 带值的 = {
      ...用户工具({ secret_ref: 'env:MY_API_TOKEN' }),
      secret: 'sk-真密钥值',
    } as UserTool;
    listUserToolsMock.mockResolvedValue([带值的]);

    render(<SettingsPage />);

    expect(await screen.findByText(/env:MY_API_TOKEN/)).toBeInTheDocument();
    // 界面上只有引用，没有值。
    expect(screen.queryByText(/sk-/)).toBeNull();
  });

  it('写方法标出来要人点头', async () => {
    listUserToolsMock.mockResolvedValue([
      用户工具({ method: 'POST', read_only: false }),
    ]);

    render(<SettingsPage />);

    // **盯那枚标签本身**：说明段里也有「写方法」三个字，
    // 盯个模糊的片段的话，把标签删了照样绿。
    expect(
      await screen.findByText('写方法 · 要人点头'),
    ).toBeInTheDocument();
  });

  it('只读的工具不标写方法', async () => {
    listUserToolsMock.mockResolvedValue([
      用户工具({ method: 'GET', read_only: true }),
    ]);

    render(<SettingsPage />);

    // GET 不改外面的世界——标错了用户会白等一个不会来的「点头」。
    expect(await screen.findByText('我的接口')).toBeInTheDocument();
    expect(screen.queryByText('写方法 · 要人点头')).toBeNull();
  });

  it('填完表单能存下一个用户工具', async () => {
    registerUserToolMock.mockResolvedValue(用户工具());
    listUserToolsMock.mockResolvedValue([用户工具()]);

    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('标识'), 'my.api');
    await userEvent.type(screen.getByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'https://example.com/api');
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    await waitFor(() => {
      expect(registerUserToolMock).toHaveBeenCalled();
    });
    const 参数 = registerUserToolMock.mock.calls[0];
    expect(参数[0]).toBe('my.api');
    expect(参数[1]).toBe('我的接口');
    expect(参数[3]).toBe('GET');
    expect(参数[4]).toBe('https://example.com/api');
    expect(参数[5]).toBe(20);
    expect(参数[6]).toBeNull();
  });

  it('填了密钥引用就按原样发给后端', async () => {
    registerUserToolMock.mockResolvedValue(用户工具());
    listUserToolsMock.mockResolvedValue([用户工具()]);

    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('标识'), 'my.api');
    await userEvent.type(screen.getByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'https://example.com/api');
    await userEvent.type(
      screen.getByLabelText(/密钥引用（env/),
      'env:MY_API_TOKEN',
    );
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    await waitFor(() => {
      expect(registerUserToolMock).toHaveBeenCalled();
    });
    // **发的是引用本身**：后端要靠这个前缀去环境变量里取密钥。
    // 把它截短了、后端就取不到——而界面看着「填好了」。
    const 参数 = registerUserToolMock.mock.calls[0];
    expect(参数[6]).toBe('env:MY_API_TOKEN');
  });

  it('没填标识不许保存', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'https://example.com/api');
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    expect(await screen.findByText(/要给这个工具一个标识/)).toBeInTheDocument();
    expect(registerUserToolMock).not.toHaveBeenCalled();
  });

  it('地址不是http不许保存', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('标识'), 'my.api');
    await userEvent.type(screen.getByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'ftp://example.com');
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    expect(await screen.findByText(/http\(s\) 开头/)).toBeInTheDocument();
    expect(registerUserToolMock).not.toHaveBeenCalled();
  });

  it('时限超过上限不许保存', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('标识'), 'my.api');
    await userEvent.type(screen.getByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'https://example.com/api');
    await userEvent.type(screen.getByLabelText(/时限（秒）/), '60');
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    expect(await screen.findByText(/1 到 30 秒/)).toBeInTheDocument();
    expect(registerUserToolMock).not.toHaveBeenCalled();
  });

  it('密钥填了密钥本身不许保存', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('标识'), 'my.api');
    await userEvent.type(screen.getByLabelText('显示名'), '我的接口');
    await userEvent.type(screen.getByLabelText('地址'), 'https://example.com/api');
    await userEvent.type(
      screen.getByLabelText(/密钥引用（env/),
      'sk-真的密钥',
    );
    await userEvent.click(screen.getByRole('button', { name: '保存用户工具' }));

    // **密钥不进数据库**：界面就拦住，别指望后端兜底。
    expect(await screen.findByText(/不是密钥本身/)).toBeInTheDocument();
    expect(registerUserToolMock).not.toHaveBeenCalled();
  });

  it('能删掉一个用户工具', async () => {
    listUserToolsMock.mockResolvedValue([用户工具()]);
    deleteUserToolMock.mockResolvedValue(undefined);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '删除' }));

    await waitFor(() => {
      expect(deleteUserToolMock).toHaveBeenCalledWith('my.api');
    });
  });

  it('说清写方法要有人点头', async () => {
    render(<SettingsPage />);

    // 界面不许让人以为写方法现在就能跑。
    expect(await screen.findByText(/要有人点头才能跑/)).toBeInTheDocument();
  });
});
