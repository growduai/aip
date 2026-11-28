import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/home.json';
import { getHomeOverview } from './home';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('首页服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('读概览用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({
      person_id: 'v-people-growdu',
      display_name: 'Growdu',
      positioning: '技术型数字人',
      conversation_count: 12,
      knowledge_count: 34,
      artifact_count: 5,
      growth_score: 0.9,
      activities: [],
    });

    const 概览 = await getHomeOverview();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getHomeOverview);
    expect(概览.display_name).toBe('Growdu');
  });
});
