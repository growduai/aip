import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/backup.json';
import {
  createBackup,
  exportInstance,
  importInstance,
  listBackups,
  restoreBackup,
} from './backup';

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

  it('导出实例用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({
      backup: { backup_id: 'backup-1' },
      exported_path: '/instance/data/exports/backup-1.zip',
    });

    const 导出 = await exportInstance();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.exportInstance);
    expect(导出.exported_path).toBe('/instance/data/exports/backup-1.zip');
  });

  it('导入实例把包路径用驼峰传', async () => {
    invokeMock.mockResolvedValue({ backup_id: 'backup-9' });

    const 包 = await importInstance('/tmp/带给新机器.zip');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.importInstance, {
      packagePath: '/tmp/带给新机器.zip',
    });
    expect(包.backup_id).toBe('backup-9');
  });
});
