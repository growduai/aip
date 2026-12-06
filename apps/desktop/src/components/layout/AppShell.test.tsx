import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { NAVIGATION } from '../../app/navigation';
import { createBackup, fetchRestoreResult } from '../../services/backup';
import { fetchInstanceInfo } from '../../services/instance';
import { fetchUserGuide } from '../../services/help';
import { publishPersona, savePersonaDraft } from '../../services/persona';
import { completeSetup, fetchSetupStatus, renamePerson } from '../../services/setup';
import { fetchArtifacts } from '../../services/studio';
import { AppShell } from './AppShell';

vi.mock('../../services/instance', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/instance')>();
  return {
    ...actual,
    fetchInstanceInfo: vi.fn(),
  };
});

vi.mock('../../services/backup', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/backup')>();
  return {
    ...actual,
    createBackup: vi.fn(),
    fetchRestoreResult: vi.fn(),
  };
});

vi.mock('../../services/setup', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/setup')>();
  return {
    ...actual,
    fetchSetupStatus: vi.fn(),
    completeSetup: vi.fn(),
    renamePerson: vi.fn(),
  };
});

vi.mock('../../services/persona', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/persona')>();
  return {
    ...actual,
    savePersonaDraft: vi.fn(),
    publishPersona: vi.fn(),
  };
});

vi.mock('../../services/help', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/help')>();
  return {
    ...actual,
    fetchUserGuide: vi.fn(),
  };
});

vi.mock('../../services/studio', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/studio')>();
  return {
    ...actual,
    fetchArtifacts: vi.fn(),
    fetchProvenance: vi.fn(),
    readArtifactContent: vi.fn(),
    exportArtifact: vi.fn(),
  };
});

const fetchMock = vi.mocked(fetchInstanceInfo);
const restoreMock = vi.mocked(fetchRestoreResult);
const setupMock = vi.mocked(fetchSetupStatus);
const artifactsMock = vi.mocked(fetchArtifacts);
const createBackupMock = vi.mocked(createBackup);
const completeMock = vi.mocked(completeSetup);
const renameMock = vi.mocked(renamePerson);
const draftMock = vi.mocked(savePersonaDraft);
const publishMock = vi.mocked(publishPersona);
const userGuideMock = vi.mocked(fetchUserGuide);

describe('应用外壳', () => {
  beforeEach(() => {
    restoreMock.mockReset();
    restoreMock.mockResolvedValue(null);
    // 默认实例已经走过向导，外壳里不该出现向导。
    setupMock.mockResolvedValue({
      setup_completed: true,
      display_name: 'v-people',
      person_id: 'v-people-1',
      root: '/tmp/vpeople',
      schema_version: 2,
    });
  });

  it('渲染八个一级导航项', async () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    const nav = screen.getByRole('navigation', { name: '一级导航' });
    expect(nav).toBeInTheDocument();
    // 链接数按导航区算：顶栏还有个全局设置入口，不是一级导航。
    expect(within(nav).getAllByRole('link')).toHaveLength(8);
    for (const item of NAVIGATION) {
      expect(screen.getByRole('link', { name: item.label })).toBeInTheDocument();
    }
  });

  it('当前页面的导航项高亮', () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter initialEntries={['/persona']}>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    const active = screen.getByRole('link', { name: '人格' });
    expect(active.className).toContain('app-nav-link-active');

    const inactive = screen.getByRole('link', { name: '主界面' });
    expect(inactive.className).not.toContain('app-nav-link-active');
  });

  it('渲染中央工作区内容', () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    expect(screen.getByText('工作区内容')).toBeInTheDocument();
  });

  it('实例状态展示后端返回的数字人', async () => {
    fetchMock.mockResolvedValue({
      instanceId: 'instance-1',
      personId: 'v-people-abcd1234',
      displayName: '小 v',
      schemaVersion: 1,
      root: '/tmp/vpeople',
      personCreated: true,
    });

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByRole('status', { name: '实例状态' })).toHaveTextContent('小 v');
    });
  });

  it('未连接桌面端时如实显示未连接', async () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByRole('status', { name: '实例状态' })).toHaveTextContent('未连接');
    });
  });

  it('后端失败时显示实例异常而不是假装运行中', async () => {
    fetchMock.mockRejectedValue(new Error('数据库不可用'));

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByRole('status', { name: '实例状态' })).toHaveTextContent('实例异常');
    });
  });

  it('顶栏显示当前页面名称与说明', () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter initialEntries={['/studio']}>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    expect(screen.getByRole('banner')).toHaveTextContent('创作工坊');
    expect(screen.getByRole('banner')).toHaveTextContent('通过能力卡片发起多模态创作任务');
  });

  it('顶栏有全局设置入口', () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    const 设置 = screen.getByRole('link', { name: '设置' });
    expect(设置).toHaveAttribute('href', '/settings');
  });

  it('备份入口能一键建备份，帮助入口能打开用户手册', async () => {
    fetchMock.mockResolvedValue(null);
    createBackupMock.mockResolvedValue({
      backup_id: 'backup-2026',
      created_at: '2026-11-28T00:00:00Z',
      schema_version: 2,
      database_bytes: 100,
      asset_bytes: 0,
      path: '/tmp/backup',
    });

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    const 备份 = screen.getByRole('button', { name: '备份' });
    expect(备份).not.toBeDisabled();
    await userEvent.click(备份);

    expect(createBackupMock).toHaveBeenCalled();
    expect(await screen.findByText(/备份已创建/)).toBeInTheDocument();

    // 帮助能点开随应用打包的用户手册。
    userGuideMock.mockResolvedValue({
      title: 'v-people 用户手册',
      markdown: '# 一、安装\n\n正文一段。\n',
      source: '应用资源：/tmp/user-guide.md',
    });
    const 帮助 = screen.getByRole('button', { name: '帮助' });
    expect(帮助).not.toBeDisabled();
    await userEvent.click(帮助);
    expect(await screen.findByRole('heading', { level: 1, name: '一、安装' })).toBeInTheDocument();
  });

  it('备份失败时顶栏要说清原因', async () => {
    fetchMock.mockResolvedValue(null);
    createBackupMock.mockRejectedValue(new Error('磁盘满了'));

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await userEvent.click(screen.getByRole('button', { name: '备份' }));

    expect(await screen.findByText(/磁盘满了/)).toBeInTheDocument();
  });

  it('顶栏的作品入口能打开作品抽屉', async () => {
    fetchMock.mockResolvedValue(null);
    artifactsMock.mockResolvedValue([]);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await userEvent.click(screen.getByRole('button', { name: '作品' }));

    expect(await screen.findByRole('dialog', { name: '作品抽屉' })).toBeInTheDocument();
  });

  it('关掉抽屉不丢当前页面状态', async () => {
    fetchMock.mockResolvedValue(null);
    artifactsMock.mockResolvedValue([]);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await userEvent.click(screen.getByRole('button', { name: '作品' }));
    await screen.findByRole('dialog', { name: '作品抽屉' });
    await userEvent.click(screen.getByRole('button', { name: '关闭抽屉' }));

    await waitFor(() => {
      expect(screen.queryByRole('dialog', { name: '作品抽屉' })).not.toBeInTheDocument();
    });
    expect(screen.getByText('工作区内容')).toBeInTheDocument();
  });

  it('空白实例时首次启动向导出现在外壳里', async () => {
    fetchMock.mockResolvedValue(null);
    setupMock.mockResolvedValue({
      setup_completed: false,
      display_name: 'v-people',
      person_id: 'v-people-1',
      root: '/tmp/vpeople',
      schema_version: 2,
    });

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    expect(await screen.findByRole('dialog')).toBeInTheDocument();
    expect(screen.getByText('/tmp/vpeople')).toBeInTheDocument();
  });

  it('走过向导的实例不弹向导', async () => {
    fetchMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(setupMock).toHaveBeenCalled();
    });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('向导改完名字，侧边栏跟着变', async () => {
    // 实例信息先读到旧名，改完名再读到新名。
    fetchMock
      .mockResolvedValueOnce({
        instanceId: 'instance-1',
        personId: 'v-people-abcd1234',
        displayName: 'v-people',
        schemaVersion: 2,
        root: '/tmp/vpeople',
        personCreated: true,
      })
      .mockResolvedValue({
        instanceId: 'instance-1',
        personId: 'v-people-abcd1234',
        displayName: 'Growdu',
        schemaVersion: 2,
        root: '/tmp/vpeople',
        personCreated: true,
      });
    setupMock.mockResolvedValue({
      setup_completed: false,
      display_name: 'v-people',
      person_id: 'v-people-1',
      root: '/tmp/vpeople',
      schema_version: 2,
    });
    renameMock.mockResolvedValue({
      setup_completed: true,
      display_name: 'Growdu',
      person_id: 'v-people-1',
      root: '/tmp/vpeople',
      schema_version: 2,
    });
    completeMock.mockResolvedValue(undefined);
    draftMock.mockResolvedValue({
      release_id: 'release-1',
      person_id: 'v-people-1',
      status: 'draft',
      previous_release_id: null,
      anchor_snapshot: null,
      evaluation_id: null,
      approved_by: null,
      created_at: '2026-11-30T00:00:00Z',
      published_at: null,
      items: [],
    });
    publishMock.mockResolvedValue({
      release_id: 'release-1',
      person_id: 'v-people-1',
      status: 'released',
      previous_release_id: null,
      anchor_snapshot: null,
      evaluation_id: 'setup',
      approved_by: 'human:owner',
      created_at: '2026-11-30T00:00:00Z',
      published_at: '2026-11-30T00:00:01Z',
      items: [],
    });

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));

    const 输入框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(输入框);
    await userEvent.type(输入框, 'Growdu');

    await userEvent.click(screen.getByRole('button', { name: '下一步' }));

    // 向导还要定人格才能走完：填上定位与红线。
    await userEvent.type(await screen.findByLabelText('角色定位'), '技术型数字人');
    await userEvent.type(screen.getByLabelText('核心边界（红线）'), '没有来源就不下结论');
    await userEvent.click(screen.getByRole('button', { name: '下一步' }));
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    // 名字改完，侧边栏要跟着刷新，不能还显示旧名。
    await waitFor(() => {
      expect(screen.getByRole('status', { name: '实例状态' })).toHaveTextContent('Growdu');
    });
  });

  it('恢复过就把结果说出来，缺文件也要说', async () => {
    fetchMock.mockResolvedValue(null);
    restoreMock.mockResolvedValue({
      backup_id: 'backup-2026',
      missing_files: ['/tmp/缺失的产物.txt'],
    });

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    expect(await screen.findByText(/已从备份 backup-2026 恢复/)).toBeInTheDocument();
    expect(screen.getByText(/有 1 个文件没回来/)).toBeInTheDocument();
  });

  it('没恢复过就不显示提示', async () => {
    fetchMock.mockResolvedValue(null);
    restoreMock.mockResolvedValue(null);

    render(
      <MemoryRouter>
        <AppShell>
          <p>工作区内容</p>
        </AppShell>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(restoreMock).toHaveBeenCalled();
    });
    expect(screen.queryByRole('status', { name: '恢复结果' })).toBeNull();
  });
});
