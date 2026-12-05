import { listen } from '@tauri-apps/api/event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/events.json';
import {
  任务事件名,
  退订全部,
  订阅任务事件,
  订阅事件,
  type 任务事件载荷,
} from './events';

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

const listenMock = vi.mocked(listen);

describe('事件服务', () => {
  afterEach(() => {
    listenMock.mockReset();
  });

  it('事件名与契约一致', () => {
    expect(contract.events).toHaveLength(21);
    expect(contract.events).toContain('task-created');
    expect(contract.events).toContain('persona-evaluation-completed');
  });

  it('任务事件只挑出 task- 开头的', () => {
    expect(任务事件名).toHaveLength(11);
    expect(任务事件名.every((名字) => 名字.startsWith('task-'))).toBe(true);
  });

  it('订阅一个事件时按名字注册', async () => {
    const 退订 = vi.fn<() => void>();
    listenMock.mockResolvedValue(退订);

    await 订阅事件('task-created', () => {});

    expect(listenMock).toHaveBeenCalledWith('task-created', expect.any(Function));
  });

  it('回调拿到的是载荷', async () => {
    const 收到: unknown[] = [];
    listenMock.mockImplementation(async (_名字, 处理器) => {
      处理器?.({ event: 'task-created', id: 1, payload: { task_id: 't-1' } });
      return vi.fn<() => void>();
    });

    await 订阅事件('task-created', (载荷) => 收到.push(载荷));

    expect(收到).toEqual([{ task_id: 't-1' }]);
  });

  it('订阅任务事件会把十一个任务事件都订阅上', async () => {
    listenMock.mockResolvedValue(vi.fn<() => void>());

    const 退订 = await 订阅任务事件(() => {});

    expect(listenMock).toHaveBeenCalledTimes(11);
    expect(退订).toHaveLength(11);
  });

  it('退订时把每个退订函数都调一遍', async () => {
    const 退订列表 = [vi.fn(), vi.fn()];

    await 退订全部(退订列表);

    expect(退订列表[0]).toHaveBeenCalled();
    expect(退订列表[1]).toHaveBeenCalled();
  });

  it('任务事件载荷能带上步骤与进度', async () => {
    const 收到: 任务事件载荷[] = [];
    listenMock.mockImplementation(async (_名字, 处理器) => {
      处理器?.({
        event: 'task-progress',
        id: 2,
        payload: {
          task_id: 't-1',
          person_id: 'p-1',
          task_type: 'article',
          status: 'running',
          step: '写初稿',
          progress: 0.5,
        },
      });
      return vi.fn<() => void>();
    });

    await 订阅事件<任务事件载荷>('task-progress', (载荷) => 收到.push(载荷));

    expect(收到[0].step).toBe('写初稿');
    expect(收到[0].progress).toBe(0.5);
  });
});
