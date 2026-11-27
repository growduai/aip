import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/studio.json';
import {
  createStudioTask,
  fetchArtifacts,
  fetchProvenance,
  runStudioTask,
} from './studio';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('创作服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('建任务时类型与要求都按驼峰传', async () => {
    invokeMock.mockResolvedValue({});

    await createStudioTask('article', '写一篇技术文章');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.createTask, {
      taskType: 'article',
      input: '写一篇技术文章',
    });
  });

  it('跑任务用驼峰传任务标识', async () => {
    invokeMock.mockResolvedValue({});

    await runStudioTask('t-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.runTask, { taskId: 't-1' });
  });

  it('列作品用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchArtifacts();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listArtifacts);
  });

  it('读溯源用驼峰传产物标识', async () => {
    invokeMock.mockResolvedValue(null);

    await fetchProvenance('art-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getProvenance, {
      artifactId: 'art-1',
    });
  });
});
