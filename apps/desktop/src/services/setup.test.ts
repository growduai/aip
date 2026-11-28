import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/setup.json';
import { completeSetup, fetchSetupStatus, renamePerson } from './setup';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('向导服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('读状态用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({ setup_completed: false });

    const 状态 = await fetchSetupStatus();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getSetupStatus);
    expect(状态.setup_completed).toBe(false);
  });

  it('标记完成用契约里的命令名', async () => {
    invokeMock.mockResolvedValue(null);

    await completeSetup();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.completeSetup);
  });

  it('改名时显示名用驼峰传', async () => {
    invokeMock.mockResolvedValue({ setup_completed: false, display_name: 'Growdu' });

    const 状态 = await renamePerson('Growdu');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.renamePerson, {
      displayName: 'Growdu',
    });
    expect(状态.display_name).toBe('Growdu');
  });
});
