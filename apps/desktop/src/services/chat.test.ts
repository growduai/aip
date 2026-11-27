import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/chat.json';
import {
  createConversation,
  fetchConversations,
  fetchMessages,
  sendMessage,
} from './chat';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('对话服务', () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it('列会话用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchConversations();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.list);
  });

  it('开会话时标题可以不给', async () => {
    invokeMock.mockResolvedValue({});

    await createConversation();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.create, { title: null });
  });

  it('开会话时标题按驼峰传', async () => {
    invokeMock.mockResolvedValue({});

    await createConversation('关于逻辑解码');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.create, {
      title: '关于逻辑解码',
    });
  });

  it('读消息用驼峰传会话标识', async () => {
    invokeMock.mockResolvedValue([]);

    await fetchMessages('c-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.messages, {
      conversationId: 'c-1',
    });
  });

  it('发消息同时传会话标识与内容', async () => {
    invokeMock.mockResolvedValue({});

    await sendMessage('c-1', '逻辑解码怎么用？');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.send, {
      conversationId: 'c-1',
      content: '逻辑解码怎么用？',
    });
  });
});
