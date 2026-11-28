import { render, screen, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi } from 'vitest';

import { fetchInstanceInfo } from '../services/instance';
import { App } from './App';

vi.mock('../services/instance', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/instance')>();
  return {
    ...actual,
    fetchInstanceInfo: vi.fn(),
  };
});

describe('应用根组件', () => {
  it('组合外壳与路由', () => {
    vi.mocked(fetchInstanceInfo).mockResolvedValue(null);

    render(
      <MemoryRouter initialEntries={['/']}>
        <App />
      </MemoryRouter>,
    );

    expect(screen.getByRole('navigation', { name: '一级导航' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 1 })).toBeInTheDocument();
    // 链接数按导航区算：顶栏还有个全局设置入口，不是一级导航。
    const nav = screen.getByRole('navigation', { name: '一级导航' });
    expect(within(nav).getAllByRole('link')).toHaveLength(8);
  });
});
