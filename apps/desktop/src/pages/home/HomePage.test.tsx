import { render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { getHomeOverview, type HomeOverview } from '../../services/home';
import { HomePage } from './HomePage';

vi.mock('../../services/home', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/home')>();
  return { ...actual, getHomeOverview: vi.fn() };
});

const overviewMock = vi.mocked(getHomeOverview);

function 概览(overrides: Partial<HomeOverview> = {}): HomeOverview {
  return {
    person_id: 'v-people-growdu',
    display_name: 'Growdu',
    positioning: '技术型数字人',
    conversation_count: 12,
    knowledge_count: 34,
    artifact_count: 5,
    growth_score: 0.9,
    activities: [
      {
        kind: 'artifact',
        title: '逻辑解码',
        happened_at: '2026-01-01T00:00:02Z',
      },
      {
        kind: 'knowledge',
        title: '所有权',
        happened_at: '2026-01-01T00:00:01Z',
      },
    ],
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  overviewMock.mockResolvedValue(概览());
});

describe('首页工作台', () => {
  it('渲染当前数字人与快捷入口两个区域', async () => {
    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    expect(
      await screen.findByRole('region', { name: '当前数字人' }),
    ).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '快捷入口' })).toBeInTheDocument();
  });

  it('展示数字人的名字与定位', async () => {
    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    expect(await screen.findByText('Growdu')).toBeInTheDocument();
    expect(screen.getByText('技术型数字人')).toBeInTheDocument();
  });

  it('展示四项关键数据', async () => {
    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    expect(await screen.findByText('12')).toBeInTheDocument();
    expect(screen.getByText('34')).toBeInTheDocument();
    expect(screen.getByText('5')).toBeInTheDocument();
    expect(screen.getByText('90%')).toBeInTheDocument();
  });

  it('没评测过就不显示成长评分', async () => {
    overviewMock.mockResolvedValue(概览({ growth_score: null }));

    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    expect(await screen.findByText('还没评过分')).toBeInTheDocument();
  });

  it('列出最近活动', async () => {
    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    expect(await screen.findByText('逻辑解码')).toBeInTheDocument();
    expect(screen.getByText('所有权')).toBeInTheDocument();
  });

  it('快捷入口指向对话、创作、知识与成长', async () => {
    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    const 对话 = await screen.findByRole('link', { name: '开始对话' });
    expect(对话).toHaveAttribute('href', '/chat');
    expect(screen.getByRole('link', { name: '创作内容' })).toHaveAttribute('href', '/studio');
    expect(screen.getByRole('link', { name: '管理知识' })).toHaveAttribute('href', '/knowledge');
    expect(screen.getByRole('link', { name: '查看成长' })).toHaveAttribute('href', '/evolution');
  });

  it('读不到概览时如实说读失败', async () => {
    overviewMock.mockRejectedValue(new Error('数据库不可用'));

    render(
      <MemoryRouter>
        <HomePage />
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByText(/读取失败：数据库不可用/)).toBeInTheDocument();
    });
  });
});
