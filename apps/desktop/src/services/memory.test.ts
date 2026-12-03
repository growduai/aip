import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/memory.json';
import {
  confirmMemory,
  deleteMemory,
  extractMemoryCandidates,
  fetchMemories,
  type ExtractedMemoryCandidate,
} from './memory';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

function 候选(overrides: Partial<ExtractedMemoryCandidate> = {}): ExtractedMemoryCandidate {
  return {
    memory_id: 'm-1',
    person_id: 'v-people-growdu',
    type: 'preference',
    content: '我喜欢先给结论再解释',
    status: 'candidate',
    confidence: 0.9,
    confirmed_by: null,
    confirmed_at: null,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    version: 1,
    sensitivity: 'normal',
    rule: '偏好陈述',
    source_message_id: 'msg-1',
    ...overrides,
  };
}

describe('记忆服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('列记忆用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchMemories();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.list);
  });

  it('从会话提取候选时传驼峰会话标识', async () => {
    invokeMock.mockResolvedValue([候选()]);

    const 结果 = await extractMemoryCandidates('conv-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.extract, {
      conversationId: 'conv-1',
    });
    expect(结果[0].rule).toBe('偏好陈述');
    expect(结果[0].source_message_id).toBe('msg-1');
  });

  it('提取出来的候选是待确认态', async () => {
    invokeMock.mockResolvedValue([候选()]);

    const 结果 = await extractMemoryCandidates('conv-1');

    expect(结果[0].status).toBe('candidate');
    expect(结果[0].confirmed_by).toBeNull();
  });

  it('确认候选要传确认人', async () => {
    invokeMock.mockResolvedValue(候选());

    await confirmMemory('m-1', 'editor-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.confirm, {
      memoryId: 'm-1',
      confirmedBy: 'editor-1',
    });
  });

  it('删记忆用驼峰传记忆标识与操作人', async () => {
    invokeMock.mockResolvedValue(候选({ status: 'expired' }));

    const 结果 = await deleteMemory('m-1', 'editor-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.delete, {
      memoryId: 'm-1',
      actor: 'editor-1',
    });
    expect(结果.status).toBe('expired');
  });

  it('删记忆不给操作人时传空', async () => {
    invokeMock.mockResolvedValue(候选({ status: 'expired' }));

    await deleteMemory('m-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.delete, {
      memoryId: 'm-1',
      actor: null,
    });
  });
});
