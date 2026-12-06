import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { publishPersona, savePersonaDraft } from '../../services/persona';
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

vi.mock('../../services/persona', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/persona')>();
  return {
    ...actual,
    savePersonaDraft: vi.fn(),
    publishPersona: vi.fn(),
  };
});

const statusMock = vi.mocked(fetchSetupStatus);
const completeMock = vi.mocked(completeSetup);
const renameMock = vi.mocked(renamePerson);
const draftMock = vi.mocked(savePersonaDraft);
const publishMock = vi.mocked(publishPersona);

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

/** 走完「定人格」那一步。 */
async function 填人格() {
  await userEvent.type(await screen.findByLabelText('角色定位'), '技术型数字人');
  const 语言框 = screen.getByLabelText('语言');
  await userEvent.clear(语言框);
  await userEvent.type(语言框, '中文');
  await userEvent.type(
    screen.getByLabelText('核心边界（红线）'),
    '没有来源就不下结论',
  );
  await userEvent.click(screen.getByRole('button', { name: '下一步' }));
}

describe('首次启动向导', () => {
  beforeEach(() => {
    statusMock.mockReset();
    completeMock.mockReset();
    renameMock.mockReset();
    draftMock.mockReset();
    publishMock.mockReset();
    completeMock.mockResolvedValue(undefined);
    renameMock.mockResolvedValue(状态({ display_name: 'Growdu' }));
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
    await 填人格();
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    await waitFor(() => expect(renameMock).toHaveBeenCalledWith('Growdu'));
    expect(completeMock).toHaveBeenCalled();
    await waitFor(() => expect(走完了).toHaveBeenCalled());
  });

  it('定完人格要存草稿并发布——不然第一次对话进不去', async () => {
    statusMock.mockResolvedValue(状态());
    const 走完了 = vi.fn();

    render(<SetupWizard onDone={走完了} />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));
    const 名字框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(名字框);
    await userEvent.type(名字框, 'Growdu');
    await userEvent.click(screen.getByRole('button', { name: '下一步' }));

    await 填人格();
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    await waitFor(() => expect(draftMock).toHaveBeenCalled());
    const 契约 = draftMock.mock.calls[0][0];
    expect(契约.person_id).toBe('v-people-1');
    expect(契约.identity.display_name).toBe('Growdu');
    expect(契约.identity.positioning).toBe('技术型数字人');
    expect(契约.identity.redlines).toEqual(['没有来源就不下结论']);
    expect(契约.tone.language).toBe('中文');

    await waitFor(() =>
      expect(publishMock).toHaveBeenCalledWith('release-1', 'human:owner', 'setup'),
    );
    expect(completeMock).toHaveBeenCalled();
    await waitFor(() => expect(走完了).toHaveBeenCalled());
  });

  it('人格没填全不能往下走', async () => {
    statusMock.mockResolvedValue(状态());

    render(<SetupWizard />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));
    const 名字框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(名字框);
    await userEvent.type(名字框, 'Growdu');
    await userEvent.click(screen.getByRole('button', { name: '下一步' }));

    // 角色定位还没填：不能往下走。
    expect(screen.getByRole('button', { name: '下一步' })).toBeDisabled();

    await userEvent.type(screen.getByLabelText('角色定位'), '技术型数字人');
    expect(screen.getByRole('button', { name: '下一步' })).toBeDisabled();

    // 红线也填了，但还是没填语言——语言有默认值，所以这时能走。
    await userEvent.type(screen.getByLabelText('核心边界（红线）'), '不乱下结论');
    expect(screen.getByRole('button', { name: '下一步' })).toBeEnabled();
  });

  it('发布失败要说清楚，而且不能标记完成', async () => {
    statusMock.mockResolvedValue(状态());
    publishMock.mockRejectedValue(new Error('评测记录不对'));

    render(<SetupWizard />);

    await userEvent.click(await screen.findByRole('button', { name: '下一步' }));
    const 名字框 = screen.getByLabelText('数字人名称');
    await userEvent.clear(名字框);
    await userEvent.type(名字框, 'Growdu');
    await userEvent.click(screen.getByRole('button', { name: '下一步' }));
    await 填人格();
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    expect(await screen.findByText(/评测记录不对/)).toBeInTheDocument();
    expect(completeMock).not.toHaveBeenCalled();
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
    await 填人格();
    await userEvent.click(screen.getByRole('button', { name: '开始使用' }));

    expect(await screen.findByText(/数据库锁住了/)).toBeInTheDocument();
    expect(completeMock).not.toHaveBeenCalled();
  });
});
