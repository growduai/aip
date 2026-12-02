import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { fetchUserGuide } from '../../services/help';
import { UserGuidePanel } from './UserGuidePanel';

vi.mock('../../services/help', () => ({
  fetchUserGuide: vi.fn(),
}));

const fetchMock = vi.mocked(fetchUserGuide);

/** 一份够用的手册正文。 */
const 手册 = {
  title: 'v-people 用户手册',
  markdown: [
    '# 一、安装',
    '',
    '## 1.1 怎么装',
    '',
    '正文一段。',
    '',
    '| 名称 | 位置 |',
    '|---|---|',
    '| 程序 | 系统目录 |',
    '',
  ].join('\n'),
  source: '应用资源：/tmp/user-guide.md',
};

describe('用户手册面板', () => {
  beforeEach(() => {
    fetchMock.mockReset();
  });

  it('打开后读手册并渲染标题、正文与表格', async () => {
    fetchMock.mockResolvedValue(手册);

    render(<UserGuidePanel open onClose={() => {}} />);

    expect(await screen.findByRole('heading', { level: 1, name: '一、安装' })).toBeInTheDocument();
    expect(screen.getByText('正文一段。')).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: '名称' })).toBeInTheDocument();
  });

  it('给出目录，目录项指到正文标题的锚点', async () => {
    fetchMock.mockResolvedValue(手册);

    render(<UserGuidePanel open onClose={() => {}} />);

    const 目录项 = await screen.findByRole('link', { name: '1.1 怎么装' });
    const 锚点 = 目录项.getAttribute('href');
    expect(锚点).toBeTruthy();
    expect(锚点?.startsWith('#')).toBe(true);
    expect(document.getElementById(锚点?.slice(1) ?? '')).not.toBeNull();
  });

  it('关闭按钮回调关闭', async () => {
    fetchMock.mockResolvedValue(手册);
    const onClose = vi.fn();

    render(<UserGuidePanel open onClose={onClose} />);
    await screen.findByRole('heading', { level: 1, name: '一、安装' });

    await userEvent.click(screen.getByRole('button', { name: '关闭手册' }));

    expect(onClose).toHaveBeenCalled();
  });

  it('读不到手册时说清原因', async () => {
    fetchMock.mockRejectedValue(new Error('后端没应答'));

    render(<UserGuidePanel open onClose={() => {}} />);

    expect(await screen.findByText(/读用户手册失败/)).toBeInTheDocument();
  });

  it('关着的时候什么都不渲染，也不去读手册', () => {
    fetchMock.mockResolvedValue(手册);

    const { container } = render(<UserGuidePanel open={false} onClose={() => {}} />);

    expect(container).toBeEmptyDOMElement();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
