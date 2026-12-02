import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/help.json';
import { fetchUserGuide } from './help';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('用户手册服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('读手册用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({
      title: 'v-people 用户手册',
      markdown: '# v-people 用户手册\n',
      source: '应用资源：/tmp/user-guide.md',
    });

    const 手册 = await fetchUserGuide();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.readUserGuide);
    expect(手册.markdown).toBe('# v-people 用户手册\n');
    expect(手册.source).toContain('user-guide.md');
  });
});
