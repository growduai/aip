import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/instance-info.json';
import { fetchInstanceInfo, isDesktopRuntime, type InstanceInfo } from './instance';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

const SAMPLE: InstanceInfo = {
  instanceId: 'instance-1',
  personId: 'v-people-abcd1234',
  displayName: '小 v',
  schemaVersion: 1,
  root: '/tmp/vpeople',
  personCreated: true,
};

function enterDesktopRuntime() {
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    value: {},
    configurable: true,
    writable: true,
  });
}

describe('实例服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('浏览器预览下不假装有实例', async () => {
    expect(isDesktopRuntime()).toBe(false);

    await expect(fetchInstanceInfo()).resolves.toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it('桌面运行时读取后端实例信息', async () => {
    enterDesktopRuntime();
    expect(isDesktopRuntime()).toBe(true);

    invokeMock.mockResolvedValue(SAMPLE);

    await expect(fetchInstanceInfo()).resolves.toEqual(SAMPLE);
    expect(invokeMock).toHaveBeenCalledWith(contract.command);
  });

  it('实例信息字段与后端契约一致', () => {
    expect(Object.keys(SAMPLE).sort()).toEqual([...contract.fields].sort());
  });

  it('后端失败时错误向上抛出，不吞掉', async () => {
    enterDesktopRuntime();
    invokeMock.mockRejectedValue(new Error('数据库不可用'));

    await expect(fetchInstanceInfo()).rejects.toThrow('数据库不可用');
  });
});
