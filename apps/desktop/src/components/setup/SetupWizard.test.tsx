import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { completeSetup, fetchSetupStatus, renamePerson } from '../../services/setup';
import { SetupWizard } from './SetupWizard';

vi.mock('../../services/setup', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/setup')>();
  return {
    ...actual,
    fetchSetupStatus: vi.fn(),
    completeSetup: vi.fn(),
    renamePerson: vi.fn(),
  };
});

const statusMock = vi.mocked(fetchSetupStatus);
const completeMock = vi.mocked(completeSetup);
const renameMock = vi.mocked(renamePerson);

function 状态(覆盖: Partial<Awaited<ReturnType<typeof fetchSetupStatus>>> = {}) {
  return {
    setup_completed: false,
    display_name: 'v-people',
    person_id: 'v-people-1',
    root: '/tmp/实例',
    schema_version: 2,
    ...覆盖,
  };
}

describe('首次启动向导', () => {
  beforeEach(() => {
    statusMock.mockReset();
    completeMock.mockReset();
    renameMock.mockReset();
    completeMock.mockResolvedValue(undefined);
    renameMock.mockResolvedValue(状态({ display_name: 'Growdu' }));
  });

  it('已经走过向导就不弹', async () => {
    statusMock.mockResolvedValue(状态({ setup_completed: true }));

    render(<SetupWizard />);

    await waitFor(() => expect(statusMock).toHaveBeenCalled());
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('空白实例弹出向导并说清数据在哪', async () => {
    statusMock.mockResolvedValue(状态());

    render(<SetupWizard />);

    const 对话框 = await screen.findByRole('dialog');
    expect(对话框).toBeInTheDocument();
    expect(screen.getByText('/tmp/实例')).toBeInTheDocument();
  });

  it('起名后完成要走改名与标记两条命令', async () => {
    statusMock.mockResolvedValue(状态());
    const 走完了 = vi.fn();

    render(<SetupWizard onDone={走完了} />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));

    const 输入框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(输入框);
    await userEvent.type(输入框, 'Growdu');

    await userEvent.click(screen.getByRole('button', { name: '下一步' }));
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    await waitFor(() => expect(renameMock).toHaveBeenCalledWith('Growdu'));
    expect(completeMock).toHaveBeenCalled();
    await waitFor(() => expect(走完了).toHaveBeenCalled());
  });

  it('空名字不能往下走', async () => {
    statusMock.mockResolvedValue(状态());

    render(<SetupWizard />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));

    const 输入框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(输入框);

    expect(screen.getByRole('button', { name: '下一步' })).toBeDisabled();
  });

  it('命令失败要说清楚', async () => {
    statusMock.mockResolvedValue(状态());
    renameMock.mockRejectedValue(new Error('数据库锁住了'));

    render(<SetupWizard />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));
    await userEvent.click(screen.getByRole('button', { name: '下一步' }));
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    expect(await screen.findByText(/数据库锁住了/)).toBeInTheDocument();
    expect(completeMock).not.toHaveBeenCalled();
  });
});
