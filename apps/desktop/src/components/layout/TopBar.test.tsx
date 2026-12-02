import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { ArtifactDrawerProvider } from '../../app/providers/ArtifactDrawerProvider';
import { fetchUserGuide } from '../../services/help';
import type { InstanceView } from '../../hooks/useInstanceInfo';
import { TopBar } from './TopBar';

vi.mock('../../services/help', () => ({
  fetchUserGuide: vi.fn(),
}));

const fetchMock = vi.mocked(fetchUserGuide);

const 实例: InstanceView = {
  state: 'ready',
  displayName: 'Growdu',
  statusLabel: '运行中',
  info: null,
  reload: () => {},
};

const 手册 = {
  title: 'v-people 用户手册',
  markdown: '# 一、安装\n\n正文一段。\n',
  source: '应用资源：/tmp/user-guide.md',
};

/** 渲染顶栏。 */
function 渲染顶栏() {
  return render(
    <MemoryRouter>
      <ArtifactDrawerProvider>
        <TopBar instance={实例} />
      </ArtifactDrawerProvider>
    </MemoryRouter>,
  );
}

describe('顶栏帮助入口', () => {
  beforeEach(() => {
    fetchMock.mockReset();
  });

  it('帮助按钮是可点的', () => {
    fetchMock.mockResolvedValue(手册);

    渲染顶栏();

    expect(screen.getByRole('button', { name: '帮助' })).toBeEnabled();
  });

  it('点帮助打开用户手册', async () => {
    fetchMock.mockResolvedValue(手册);
    渲染顶栏();

    await userEvent.click(screen.getByRole('button', { name: '帮助' }));

    expect(await screen.findByRole('heading', { level: 1, name: '一、安装' })).toBeInTheDocument();
    expect(screen.getByText('正文一段。')).toBeInTheDocument();
  });

  it('手册读不到时顶栏还是能用', async () => {
    fetchMock.mockRejectedValue(new Error('后端没应答'));
    渲染顶栏();

    await userEvent.click(screen.getByRole('button', { name: '帮助' }));

    expect(await screen.findByText(/读用户手册失败/)).toBeInTheDocument();
  });
});
