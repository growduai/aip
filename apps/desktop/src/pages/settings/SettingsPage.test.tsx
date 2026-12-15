import { render, screen, waitFor, within } from '@testing-library/react';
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
  exportInstance,
  importInstance,
  listBackups,
  restoreBackup,
  type BackupInfo,
} from '../../services/backup';
import { clearLogs, exportDiagnostics, getDiagnostics, listLogs } from '../../services/diagnostics';
import {
  checkLocalModel,
  fetchLocalModelEndpoint,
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
} from '../../services/settings';
import type { CapabilityConfig, ModelProfile, ProviderConfig } from '../../services/model';
import { fetchTasksByTool } from '../../services/task';
import { SettingsPage } from './SettingsPage';

vi.mock('../../services/diagnostics', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/diagnostics')>();
  return {
    ...actual,
    getDiagnostics: vi.fn(),
    listLogs: vi.fn(),
    exportDiagnostics: vi.fn(),
    clearLogs: vi.fn(),
  };
});

vi.mock('../../services/backup', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/backup')>();
  return {
    ...actual,
    createBackup: vi.fn(),
    listBackups: vi.fn(),
    restoreBackup: vi.fn(),
    exportInstance: vi.fn(),
    importInstance: vi.fn(),
  };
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

vi.mock('../../services/task', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/task')>();
  return { ...actual, fetchTasksByTool: vi.fn() };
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
    fetchLocalModelEndpoint: vi.fn(),
    saveLocalModelEndpoint: vi.fn(),
    listLocalModels: vi.fn(),
    checkLocalModel: vi.fn(),
    selectLocalModel: vi.fn(),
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
const exportDiagnosticsMock = vi.mocked(exportDiagnostics);
const clearLogsMock = vi.mocked(clearLogs);
const listLogsMock = vi.mocked(listLogs);
const listBackupsMock = vi.mocked(listBackups);
const byToolMock = vi.mocked(fetchTasksByTool);
const restoreBackupMock = vi.mocked(restoreBackup);
const exportInstanceMock = vi.mocked(exportInstance);
const importInstanceMock = vi.mocked(importInstance);
const localEndpointMock = vi.mocked(fetchLocalModelEndpoint);
const saveLocalEndpointMock = vi.mocked(saveLocalModelEndpoint);
const listLocalModelsMock = vi.mocked(listLocalModels);
const checkLocalModelMock = vi.mocked(checkLocalModel);
const selectLocalModelMock = vi.mocked(selectLocalModel);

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
  exportDiagnosticsMock.mockResolvedValue('/tmp/vpeople/data/exports/diagnostics-1.zip');
  clearLogsMock.mockResolvedValue(undefined);
  createBackupMock.mockResolvedValue({
    backup_id: 'backup-1',
    created_at: '2026-01-01T00:00:00Z',
    schema_version: 2,
    database_bytes: 1024,
    asset_bytes: 2048,
    path: '/tmp/vpeople/data/backups/backup-1',
  });
  restoreBackupMock.mockResolvedValue('备份已就位，重启应用后恢复生效。');
  exportInstanceMock.mockResolvedValue({
    backup: {
      backup_id: 'backup-1',
      created_at: '2026-01-01T00:00:00Z',
      schema_version: 2,
      database_bytes: 1024,
      asset_bytes: 2048,
      path: '/tmp/vpeople/data/backups/backup-1',
    },
    exported_path: '/tmp/vpeople/data/exports/backup-1.zip',
  });
  importInstanceMock.mockResolvedValue({
    backup_id: 'backup-9',
    created_at: '2025-12-01T00:00:00Z',
    schema_version: 2,
    database_bytes: 4096,
    asset_bytes: 8192,
    path: '/tmp/vpeople/data/backups/backup-9',
  });
  capabilityListMock.mockResolvedValue([]);
  capabilityMock.mockResolvedValue(能力配置());
  switchMock.mockResolvedValue(能力配置());
  saveProviderMock.mockResolvedValue(供应方());
  saveProfileMock.mockResolvedValue(档案());
  selectLocalModelMock.mockResolvedValue(
    档案({
      model_profile_id: 'local-openai-qwen2.5:7b',
      provider_id: 'local-openai',
      model_id: 'qwen2.5:7b',
      temperature: null,
      context_window: null,
      timeout_ms: null,
    }),
  );
  skillsMock.mockResolvedValue([]);
  versionsMock.mockResolvedValue([]);
  toolsMock.mockResolvedValue([]);
  toolVersionsMock.mockResolvedValue([]);
  byToolMock.mockResolvedValue([]);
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
    exports: '/tmp/vpeople/data/exports',
  });
  localEndpointMock.mockResolvedValue('');
  saveLocalEndpointMock.mockResolvedValue('');
  listLocalModelsMock.mockResolvedValue([]);
  checkLocalModelMock.mockResolvedValue({
    endpoint: '',
    reachable: false,
    model_count: 0,
    detail: '还没填本地模型地址',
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

  it('恢复备份前先确认，说清后果；取消不恢复，确认才恢复', async () => {
    const 备份: BackupInfo = {
      backup_id: 'backup-1',
      created_at: '2026-01-01T00:00:00Z',
      schema_version: 2,
      database_bytes: 1024,
      asset_bytes: 2048,
      path: '/tmp/vpeople/data/backups/backup-1',
    };
    listBackupsMock.mockResolvedValue([备份]);
    restoreBackupMock.mockResolvedValue('已恢复备份，重启应用后生效');

    render(<SettingsPage />);
    await userEvent.click(await screen.findByRole('button', { name: '恢复这份备份' }));

    // **先确认**（docs/ui.md §5.1）：对话框说清覆盖什么、什么时候生效；
    // 不点确认就不动。
    const 对话框 = await screen.findByRole('alertdialog', { name: '恢复备份' });
    expect(within(对话框).getByText(/现在库里的数据会被覆盖/)).toBeInTheDocument();
    expect(within(对话框).getByText(/重启应用后才生效/)).toBeInTheDocument();
    expect(restoreBackupMock).not.toHaveBeenCalled();

    await userEvent.click(within(对话框).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('alertdialog', { name: '恢复备份' })).not.toBeInTheDocument();
    expect(restoreBackupMock).not.toHaveBeenCalled();

    // 再点一次，这次确认——才真的恢复。
    await userEvent.click(await screen.findByRole('button', { name: '恢复这份备份' }));
    await userEvent.click(screen.getByRole('button', { name: '恢复' }));
    await waitFor(() => {
      expect(restoreBackupMock).toHaveBeenCalledWith('backup-1');
    });
    // 精确匹配动作带回的说明：页面上还有别处写「重启应用后生效」，
    // 宽泛的正则会撞上它们。
    expect(await screen.findByText('已恢复备份，重启应用后生效')).toBeInTheDocument();
  });

  it('导出实例后把包的落盘位置显示出来', async () => {
    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '导出实例' }));

    await waitFor(() => {
      expect(exportInstanceMock).toHaveBeenCalled();
    });
    // 「去哪拿」要原样显示——只说「导出成功」等于没说。
    expect(await screen.findByText(/已导出到：\/tmp\/vpeople\/data\/exports\/backup-1\.zip/)).toBeInTheDocument();
  });

  it('导入实例包前先确认；校验过后报包的来历与生效时机', async () => {
    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('实例包路径'), '/优盘/带给新机器.zip');
    await userEvent.click(screen.getByRole('button', { name: '导入这个包' }));

    // **先确认**（docs/ui.md §5.1）：覆盖什么、什么时候生效，说清才动手。
    const 对话框 = await screen.findByRole('alertdialog', { name: '导入实例包' });
    expect(within(对话框).getByText(/会被包里的覆盖/)).toBeInTheDocument();
    expect(importInstanceMock).not.toHaveBeenCalled();

    await userEvent.click(within(对话框).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('alertdialog', { name: '导入实例包' })).not.toBeInTheDocument();
    expect(importInstanceMock).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole('button', { name: '导入这个包' }));
    await userEvent.click(screen.getByRole('button', { name: '导入' }));
    await waitFor(() => {
      expect(importInstanceMock).toHaveBeenCalledWith('/优盘/带给新机器.zip');
    });
    expect(await screen.findByText(/包 backup-9 已校验并就位，重启应用后生效/)).toBeInTheDocument();
  });

  it('诊断包默认不带日志，勾了才带；导出后显示落盘位置', async () => {
    render(<SettingsPage />);

    // **默认不勾**：本机优先，用户不点头就不往外多给东西。
    expect(screen.getByRole('checkbox', { name: /带上最近 200 条日志/ })).not.toBeChecked();

    await userEvent.click(await screen.findByRole('button', { name: '生成诊断包' }));

    await waitFor(() => {
      expect(exportDiagnosticsMock).toHaveBeenCalledWith(false);
    });
    expect(
      await screen.findByText(/已导出到：\/tmp\/vpeople\/data\/exports\/diagnostics-1\.zip/),
    ).toBeInTheDocument();

    // 勾上再生成——这次带日志。
    await userEvent.click(screen.getByRole('checkbox', { name: /带上最近 200 条日志/ }));
    await userEvent.click(screen.getByRole('button', { name: '生成诊断包' }));
    await waitFor(() => {
      expect(exportDiagnosticsMock).toHaveBeenCalledWith(true);
    });
  });

  it('清空日志前先确认；确认才清', async () => {
    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '清空日志' }));

    // **先确认**（docs/ui.md §5.1）：删了找不回，还提示先留诊断包。
    const 对话框 = await screen.findByRole('alertdialog', { name: '清空日志' });
    expect(within(对话框).getByText(/删了找不回/)).toBeInTheDocument();
    expect(clearLogsMock).not.toHaveBeenCalled();

    await userEvent.click(within(对话框).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('alertdialog', { name: '清空日志' })).not.toBeInTheDocument();
    expect(clearLogsMock).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole('button', { name: '清空日志' }));
    await userEvent.click(screen.getByRole('button', { name: '清空' }));
    await waitFor(() => {
      expect(clearLogsMock).toHaveBeenCalled();
    });
    expect(await screen.findByText('日志已清空')).toBeInTheDocument();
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

    // 契约在设置页也要看得见（`docs/ui.md` §4.8 的技能管理）。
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

  it('能看这个工具跑过哪些任务', async () => {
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
    byToolMock.mockResolvedValue([
      {
        task: {
          person_id: 'v-people-1',
          task_id: 't-7',
          task_type: 'chat',
          status: 'completed',
          input: '抓个网页',
          current_step: 2,
          error: null,
          retry_count: 0,
          created_at: '2026-11-30T00:00:00Z',
          started_at: null,
          finished_at: null,
        },
        version: '1.0.0',
        executed: true,
      },
    ]);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '看用过它的任务' }));

    expect(await screen.findByText(/chat · 已完成/)).toBeInTheDocument();
    expect(screen.getByText(/用的第 1.0.0 版/)).toBeInTheDocument();
    // 真的调过与只是登记过，要分开说。
    expect(screen.getByText(/某一步真的调过它/)).toBeInTheDocument();
    expect(byToolMock).toHaveBeenCalledWith('web.fetch');
  });

  it('没有任务用过这个工具时照实说', async () => {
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
    byToolMock.mockResolvedValue([]);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '看用过它的任务' }));

    expect(await screen.findByText('没有任务用过这个工具。')).toBeInTheDocument();
  });

  it('查工具的任务查不到时说出错，不拿空列表充数', async () => {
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
    byToolMock.mockRejectedValue(new Error('数据库锁着'));

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '看用过它的任务' }));

    expect(await screen.findByText(/查不到：数据库锁着/)).toBeInTheDocument();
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

  it('写母稿是通道——write 权限的内置通道按 id 认出来', async () => {
    // **只认 execute 的话它就不存在了**（UI-P33）：draft.write 与
    // aid.compile 是 write 权限的内置通道（§2.9.1），一样过五道闸，
    // 设置页得让它现身、给到配额入口。
    const 工具: Tool = {
      tool_id: 'draft.write',
      display_name: '写母稿',
      description: '按人格与形象契约写母稿，落盘到作品目录',
      permissions: '["write"]',
      enabled: true,
      quota_limit: null,
      quota_window_seconds: null,
      versions: ['1.0.0'],
      created_at: '2026-11-30T00:00:00Z',
      updated_at: '2026-11-30T00:00:00Z',
    };
    toolsMock.mockResolvedValue([工具]);

    render(<SettingsPage />);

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

    // 工具版本不能只活在库里——界面要看得见（`docs/ui.md` §4.8 的工具）。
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

  it('能删掉一个用户工具，删除前先确认', async () => {
    listUserToolsMock.mockResolvedValue([用户工具()]);
    deleteUserToolMock.mockResolvedValue(undefined);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '删除' }));

    // **先确认**：对话框说清删的是哪一条，确认键才真删。
    const 对话框 = await screen.findByRole('alertdialog', { name: '删除用户自定义工具' });
    expect(within(对话框).getByText(/我的接口/)).toBeInTheDocument();
    expect(deleteUserToolMock).not.toHaveBeenCalled();

    await userEvent.click(within(对话框).getByRole('button', { name: '删除' }));
    await waitFor(() => {
      expect(deleteUserToolMock).toHaveBeenCalledWith('my.api');
    });
  });

  it('说清写方法要有人点头', async () => {
    render(<SettingsPage />);

    // 界面不许让人以为写方法现在就能跑。
    expect(await screen.findByText(/要有人点头才能跑/)).toBeInTheDocument();
  });

  it('本地模型地址能存下去', async () => {
    saveLocalEndpointMock.mockResolvedValue('http://127.0.0.1:11434/v1');

    render(<SettingsPage />);

    await userEvent.type(await screen.findByLabelText('本地模型地址'), 'http://127.0.0.1:11434/v1');
    await userEvent.click(screen.getByRole('button', { name: '保存地址' }));

    await waitFor(() => {
      expect(saveLocalEndpointMock).toHaveBeenCalledWith('http://127.0.0.1:11434/v1');
    });
  });

  it('本地供应方不填密钥', async () => {
    render(<SettingsPage />);

    // **本机服务默认没有密钥**：本地模型那一栏里就没有密钥这一项。
    const 地址输入 = await screen.findByLabelText('本地模型地址');
    const 本地表单 = 地址输入.closest('.settings-form');
    expect(本地表单).not.toBeNull();
    expect(within(本地表单 as HTMLElement).queryByLabelText(/密钥/)).not.toBeInTheDocument();
  });

  it('模型列表是后端读出来的', async () => {
    listLocalModelsMock.mockResolvedValue(['qwen2.5:7b', 'llama3.2:3b']);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '读模型列表' }));

    expect(await screen.findByText('qwen2.5:7b')).toBeInTheDocument();
    expect(screen.getByText('llama3.2:3b')).toBeInTheDocument();
  });

  it('读不到模型清单时如实报错', async () => {
    listLocalModelsMock.mockRejectedValue(new Error('连不上模型服务（http://127.0.0.1:1/v1）'));

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '读模型列表' }));

    // **报错要说出来**：不拿一个空列表冒充「服务上就这些模型」。
    expect(await screen.findByText(/读不到模型清单/)).toBeInTheDocument();
    expect(screen.queryByText('qwen2.5:7b')).not.toBeInTheDocument();
  });

  it('状态检查说清楚连上了没有', async () => {
    checkLocalModelMock.mockResolvedValue({
      endpoint: 'http://127.0.0.1:11434/v1',
      reachable: true,
      model_count: 2,
      detail: '连上了，服务说有 2 个模型',
    });

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '状态检查' }));

    expect(await screen.findByText(/连上了/)).toBeInTheDocument();
  });

  it('连不上时状态检查说连不上', async () => {
    checkLocalModelMock.mockResolvedValue({
      endpoint: 'http://127.0.0.1:1/v1',
      reachable: false,
      model_count: 0,
      detail: '连不上：连不上模型服务（http://127.0.0.1:1/v1）',
    });

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '状态检查' }));

    expect(await screen.findByText(/^连不上：/)).toBeInTheDocument();
  });

  it('选了模型就请后端存成本地供应方的模型档案', async () => {
    listLocalModelsMock.mockResolvedValue(['qwen2.5:7b']);

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '读模型列表' }));
    await userEvent.click(await screen.findByRole('button', { name: '用它' }));

    await waitFor(() => {
      expect(selectLocalModelMock).toHaveBeenCalled();
    });
    // **档案由后端建**：界面只报「选了哪个模型」，
    // 档案归哪个供应方、标识怎么拼，规矩在应用层。
    expect(selectLocalModelMock).toHaveBeenCalledWith('qwen2.5:7b');
    expect(saveProfileMock).not.toHaveBeenCalled();
  });

  it('存不下来的档案就说存不下来', async () => {
    listLocalModelsMock.mockResolvedValue(['qwen2.5:7b']);
    selectLocalModelMock.mockRejectedValue(new Error('本地模型还没配地址'));

    render(<SettingsPage />);

    await userEvent.click(await screen.findByRole('button', { name: '读模型列表' }));
    await userEvent.click(await screen.findByRole('button', { name: '用它' }));

    expect(await screen.findByText(/操作失败/)).toBeInTheDocument();
  });
});
