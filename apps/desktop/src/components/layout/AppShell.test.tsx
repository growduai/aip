import { render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi } from 'vitest';

import { NAVIGATION } from '../../app/navigation';
import { fetchInstanceInfo } from '../../services/instance';
import { AppShell } from './AppShell';

vi.mock('../../services/instance', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/instance')>();
  return {
    ...actual,
    fetchInstanceInfo: vi.fn(),
  };
});

const fetchMock = vi.mocked(fetchInstanceInfo);

describe('应用外壳', () => {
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
    expect(screen.getAllByRole('link')).toHaveLength(8);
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

    const inactive = screen.getByRole('link', { name: '首页' });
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
});
