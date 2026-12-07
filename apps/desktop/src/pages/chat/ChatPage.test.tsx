import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  createConversation,
  fetchConversations,
  fetchMessages,
  sendMessage,
  type Conversation,
  type Message,
} from '../../services/chat';
import { submitAnswerFeedback, type FeedbackEvent } from '../../services/evolution';
import { importKnowledge, type ImportKnowledgeOutcome } from '../../services/knowledge';
import { proposeMemory, type MemoryItem } from '../../services/memory';
import { fetchTaskDetail, type TaskDetail } from '../../services/task';
import { ChatPage } from './ChatPage';

vi.mock('../../services/chat', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/chat')>();
  return {
    ...actual,
    fetchConversations: vi.fn(),
    createConversation: vi.fn(),
    fetchMessages: vi.fn(),
    sendMessage: vi.fn(),
  };
});

vi.mock('../../services/evolution', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/evolution')>();
  return {
    ...actual,
    submitAnswerFeedback: vi.fn(),
  };
});

vi.mock('../../services/knowledge', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/knowledge')>();
  return {
    ...actual,
    importKnowledge: vi.fn(),
  };
});

vi.mock('../../services/memory', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/memory')>();
  return {
    ...actual,
    proposeMemory: vi.fn(),
  };
});

vi.mock('../../services/task', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/task')>();
  return {
    ...actual,
    fetchTaskDetail: vi.fn(),
  };
});

const conversationsMock = vi.mocked(fetchConversations);
const createMock = vi.mocked(createConversation);
const messagesMock = vi.mocked(fetchMessages);
const sendMock = vi.mocked(sendMessage);
const feedbackMock = vi.mocked(submitAnswerFeedback);
const knowledgeMock = vi.mocked(importKnowledge);
const memoryMock = vi.mocked(proposeMemory);
const detailMock = vi.mocked(fetchTaskDetail);

function 会话(overrides: Partial<Conversation> = {}): Conversation {
  return {
    conversation_id: 'c-1',
    person_id: 'v-people-growdu',
    title: '关于逻辑解码',
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:01Z',
    ...overrides,
  };
}

function 消息(overrides: Partial<Message> = {}): Message {
  return {
    message_id: 'm-1',
    conversation_id: 'c-1',
    role: 'user',
    content: '逻辑解码怎么用？',
    citations: [],
    task_id: null,
    seq: 0,
    created_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

function 任务详情(): TaskDetail {
  return {
    task: {
      person_id: 'v-people-growdu',
      task_id: 't-1',
      task_type: 'chat',
      status: 'completed',
      input: '逻辑解码怎么用？',
      current_step: 2,
      error: null,
      retry_count: 0,
      created_at: '2026-01-01T00:00:00Z',
      started_at: '2026-01-01T00:00:00Z',
      finished_at: '2026-01-01T00:00:02Z',
    },
    steps: [],
    context: {
      task_id: 't-1',
      persona_release_id: 'rel-001',
      knowledge_snapshot_id: 'ks-001',
      memory_selection: [],
      skill_versions: [],
      prompt_template_version: 'chat-v1',
      provider_id: 'local',
      model_id: 'mock-text',
      model_version: '1.0.0',
      model_parameters: {},
      tool_versions: [],
      privacy_policy_version: 'privacy-v1',
      content_ir_id: null,
      created_at: '2026-01-01T00:00:00Z',
    },
    artifacts: [],
  };
}

/** 服务端当前存着的消息。发送之后会多出一条数字人回复。 */
let 消息列表: Message[] = [];

beforeEach(() => {
  vi.clearAllMocks();
  消息列表 = [消息()];
  conversationsMock.mockResolvedValue([会话()]);
  createMock.mockResolvedValue(会话({ conversation_id: 'c-2', title: null }));
  messagesMock.mockImplementation(async () => 消息列表);
  sendMock.mockImplementation(async () => {
    const 回复 = 消息({
      message_id: 'm-2',
      role: 'assistant',
      content: '逻辑解码把字节流还原成源程序。',
      citations: [{ knowledge_id: 'k-1', chunk_id: 'c-0', source_uri: 'file:///a.md' }],
      seq: 1,
    });
    消息列表 = [消息(), 回复];
    return {
      conversation: 会话(),
      user_message: 消息(),
      assistant_message: 回复,
      task: 任务详情().task,
    };
  });
  detailMock.mockResolvedValue(任务详情());
  feedbackMock.mockResolvedValue({
    event_id: 'f-1',
    person_id: 'v-people-growdu',
    event_type: 'answer_rated',
    category: 'session_preference',
    source: 'answer_rating',
    owner: 'session',
    edits: '有帮助',
    actor: 'user',
    occurred_at: '2026-01-01T00:00:00Z',
  } as FeedbackEvent);
  knowledgeMock.mockResolvedValue({
    item: { knowledge_id: 'k-1' },
    chunk_count: 1,
    verification: { decision: 'activate', layers: [], confidence: 0.9 },
  } as unknown as ImportKnowledgeOutcome);
  memoryMock.mockResolvedValue({ memory_id: 'mem-1' } as unknown as MemoryItem);
});

describe('对话页面', () => {
  it('打开页面时会话出现在侧栏', async () => {
    render(<ChatPage />);

    expect(await screen.findByText('关于逻辑解码')).toBeInTheDocument();
  });

  it('没有会话时自动开一段', async () => {
    conversationsMock.mockResolvedValue([]);

    render(<ChatPage />);

    await waitFor(() => {
      expect(createMock).toHaveBeenCalledTimes(1);
    });
  });

  it('显示已有多轮消息', async () => {
    messagesMock.mockResolvedValue([
      消息(),
      消息({ message_id: 'm-2', role: 'assistant', content: '第一轮回答', seq: 1 }),
      消息({ message_id: 'm-3', role: 'user', content: '再讲讲执行器', seq: 2 }),
    ]);

    render(<ChatPage />);

    expect(await screen.findByText('第一轮回答')).toBeInTheDocument();
    expect(await screen.findByText('再讲讲执行器')).toBeInTheDocument();
  });

  it('发送消息后显示数字人回复与引用来源', async () => {
    render(<ChatPage />);

    await userEvent.type(await screen.findByLabelText('输入问题'), '逻辑解码怎么用？');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await waitFor(() => {
      expect(sendMock).toHaveBeenCalledWith('c-1', '逻辑解码怎么用？', undefined);
    });
    expect(await screen.findByText('逻辑解码把字节流还原成源程序。')).toBeInTheDocument();
    expect(await screen.findByText('引用：k-1')).toBeInTheDocument();
  });

  it('空白消息不发出去', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '发送' }));

    expect(sendMock).not.toHaveBeenCalled();
  });

  it('上下文面板显示这次执行真正用到的上下文', async () => {
    render(<ChatPage />);

    await userEvent.type(await screen.findByLabelText('输入问题'), '逻辑解码怎么用？');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    expect(await screen.findByText('rel-001')).toBeInTheDocument();
    expect(await screen.findByText('local / mock-text / 1.0.0')).toBeInTheDocument();
    expect(await screen.findByText('chat-v1')).toBeInTheDocument();
  });

  it('没有发起过时上下文面板显示未发起对话', async () => {
    render(<ChatPage />);

    expect(await screen.findAllByText('尚未发起对话')).not.toHaveLength(0);
  });

  it('数字人的回复按 Markdown 渲染', async () => {
    // 回复是技术文章：代码块与标题原样摊开才是能读的样子
    // （`docs/ui.md` §4.2.3「Markdown 渲染」「代码块」）。
    messagesMock.mockResolvedValue([
      消息(),
      消息({
        message_id: 'm-2',
        role: 'assistant',
        content: '## 用法\n\n先这样：\n\n```rust\nlet x = 1;\n```\n',
        seq: 1,
      }),
    ]);

    render(<ChatPage />);

    const 标题 = await screen.findByRole('heading', { name: '用法' });
    expect(标题.tagName).toBe('H2');
    expect((await screen.findByText('let x = 1;')).tagName).toBe('CODE');
  });

  it('用户自己发的话原样显示', async () => {
    // 用户的话是人的话，不是稿子：`**` 就是两个星号。
    messagesMock.mockResolvedValue([
      消息({ message_id: 'm-1', role: 'user', content: '**不是**粗体' }),
    ]);

    render(<ChatPage />);

    expect(await screen.findByText('**不是**粗体')).toBeInTheDocument();
  });

  it('发送失败时把原因显示出来', async () => {
    sendMock.mockRejectedValue(new Error('没有生效的人格版本'));

    render(<ChatPage />);
    await userEvent.type(await screen.findByLabelText('输入问题'), '你好');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    expect(await screen.findByText('发送失败：没有生效的人格版本')).toBeInTheDocument();
  });
});

describe('对话页的消息反馈', () => {
  beforeEach(() => {
    messagesMock.mockResolvedValue([
      消息(),
      消息({
        message_id: 'm-2',
        role: 'assistant',
        content: '逻辑解码把字节流还原成源程序。',
        seq: 1,
      }),
    ]);
  });

  it('每条数字人回复下面都有六个动作', async () => {
    render(<ChatPage />);

    expect(await screen.findByText('逻辑解码把字节流还原成源程序。')).toBeInTheDocument();
    for (const 名称 of [
      '有帮助',
      '没有帮助',
      '修改回答',
      '加入知识库',
      '生成记忆',
      '提交人格改进建议',
    ]) {
      expect(screen.getByRole('button', { name: 名称 })).toBeInTheDocument();
    }
  });

  it('用户消息下面没有反馈动作', async () => {
    render(<ChatPage />);

    await screen.findByText('逻辑解码把字节流还原成源程序。');
    expect(screen.getAllByRole('button', { name: '有帮助' })).toHaveLength(1);
  });

  it('点有帮助会记一条评价反馈', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '有帮助' }));

    await waitFor(() => {
      expect(feedbackMock).toHaveBeenCalledWith(
        'c-1',
        'm-2',
        'answer_rating',
        '有帮助',
        expect.anything(),
      );
    });
  });

  it('点没有帮助会记一条评价反馈', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '没有帮助' }));

    await waitFor(() => {
      expect(feedbackMock).toHaveBeenCalledWith(
        'c-1',
        'm-2',
        'answer_rating',
        '没有帮助',
        expect.anything(),
      );
    });
  });

  it('改写回答后提交会带上原回答与改写内容', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '修改回答' }));
    await userEvent.type(await screen.findByLabelText('改写后的回答'), '逻辑解码就是还原源码');
    await userEvent.click(screen.getByRole('button', { name: '提交修改' }));

    await waitFor(() => {
      expect(feedbackMock).toHaveBeenCalledWith(
        'c-1',
        'm-2',
        'answer_edit',
        expect.stringContaining('逻辑解码就是还原源码'),
        expect.anything(),
      );
    });
    expect(feedbackMock.mock.calls[0][3]).toContain('逻辑解码把字节流还原成源程序。');
  });

  it('改进建议按自己的来源记下', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '提交人格改进建议' }));
    await userEvent.type(await screen.findByLabelText('改进建议'), '开头太啰嗦了，先给结论');
    await userEvent.click(screen.getByRole('button', { name: '提交建议' }));

    await waitFor(() => {
      expect(feedbackMock).toHaveBeenCalledWith(
        'c-1',
        'm-2',
        'user_suggestion',
        '开头太啰嗦了，先给结论',
        expect.anything(),
      );
    });
  });

  it('加入知识库会把这条回答存成知识条目', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '加入知识库' }));

    await waitFor(() => {
      expect(knowledgeMock).toHaveBeenCalledWith(
        expect.objectContaining({
          content: '逻辑解码把字节流还原成源程序。',
          source_uri: 'chat://c-1/m-2',
        }),
      );
    });
  });

  it('生成记忆会落成待确认的记忆候选', async () => {
    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '生成记忆' }));

    await waitFor(() => {
      expect(memoryMock).toHaveBeenCalledWith(
        expect.objectContaining({
          type: 'interaction',
          source_kind: 'chat',
          source_reference: 'chat://c-1/m-2',
        }),
      );
    });
  });

  it('反馈提交失败时把原因显示出来', async () => {
    feedbackMock.mockRejectedValue(new Error('找不到这条回复：m-2'));

    render(<ChatPage />);

    await userEvent.click(await screen.findByRole('button', { name: '有帮助' }));

    expect(await screen.findByText('反馈提交失败：找不到这条回复：m-2')).toBeInTheDocument();
  });
});
