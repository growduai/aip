import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/diagnostics.json';
import { getDiagnostics, listLogs } from './diagnostics';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('诊断服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('读诊断用契约里的命令名', async () => {
    invokeMock.mockResolvedValue({ app_version: '0.1.0' });

    const 报告 = await getDiagnostics();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getDiagnostics);
    expect(报告.app_version).toBe('0.1.0');
  });

  it('读日志时条数用驼峰传', async () => {
    invokeMock.mockResolvedValue([]);

    await listLogs(20);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listLogs, { limit: 20 });
  });
});
