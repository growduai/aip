import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/backup.json';
import { createBackup, listBackups, restoreBackup } from './backup';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('备份服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('建备份用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({ backup_id: 'backup-1' });

    const 备份 = await createBackup();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.createBackup);
    expect(备份.backup_id).toBe('backup-1');
  });

  it('列备份用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await listBackups();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listBackups);
  });

  it('恢复备份时标识用驼峰传', async () => {
    invokeMock.mockResolvedValue('重启后生效');

    const 提示 = await restoreBackup('backup-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.restoreBackup, {
      backupId: 'backup-1',
    });
    expect(提示).toBe('重启后生效');
  });
});
