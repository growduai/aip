import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/task.json';
import {
  cancelTask,
  deleteTask,
  fetchRecoveryPlans,
  fetchTaskDetail,
  fetchTasksBySkill,
  fetchTasksByTool,
  recoverTask,
  fetchTasks,
  pauseTask,
  resumeTask,
  retryTask,
} from './task';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('任务服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('恢复任务时按驼峰传任务标识', async () => {
    invokeMock.mockResolvedValue({
      task_id: 't-1',
      action: 'resume',
      status: 'pending',
      needs_human: false,
      next_step: 1,
    });

    await recoverTask('t-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.recoverOne, { taskId: 't-1' });
  });

  it('列任务不给状态时传空', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchTasks();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.list, { statuses: null });
  });

  it('列任务时按驼峰传状态列表', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchTasks(['pending']);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.list, {
      statuses: ['pending'],
    });
  });

  it('读详情用驼峰传任务标识', async () => {
    invokeMock.mockResolvedValue({});

    await fetchTaskDetail('t-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.detail, { taskId: 't-1' });
  });

  it('四个任务动作各用各的命令名', async () => {
    invokeMock.mockResolvedValue({});

    await pauseTask('t-1');
    await resumeTask('t-1');
    await cancelTask('t-1');
    await retryTask('t-1');

    expect(invokeMock).toHaveBeenNthCalledWith(1, contract.commands.pause, { taskId: 't-1' });
    expect(invokeMock).toHaveBeenNthCalledWith(2, contract.commands.resume, { taskId: 't-1' });
    expect(invokeMock).toHaveBeenNthCalledWith(3, contract.commands.cancel, { taskId: 't-1' });
    expect(invokeMock).toHaveBeenNthCalledWith(4, contract.commands.retry, { taskId: 't-1' });
  });

  it('删任务用驼峰传任务标识', async () => {
    invokeMock.mockResolvedValue(undefined);

    await deleteTask('t-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.remove, { taskId: 't-1' });
  });

  it('按技能查用驼峰传技能标识', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchTasksBySkill('learned-chat');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.bySkill, {
      skillId: 'learned-chat',
    });
  });

  it('按工具查用驼峰传工具标识', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchTasksByTool('web.fetch');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.byTool, {
      toolId: 'web.fetch',
    });
  });

  it('恢复扫描用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchRecoveryPlans();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.recover);
  });
});
