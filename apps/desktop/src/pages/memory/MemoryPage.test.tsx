import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { fetchConversations } from '../../services/chat';
import {
  confirmMemory,
  expireMemory,
  extractMemoryCandidates,
  fetchMemories,
  fetchMemoryConflicts,
  fetchMemorySources,
  mergeMemory,
  proposeMemory,
  rejectMemory,
  resolveMemoryConflict,
  reviseMemory,
  type ExtractedMemoryCandidate,
  type MemoryConflict,
  type MemoryItem,
} from '../../services/memory';
import { MemoryPage } from './MemoryPage';

vi.mock('../../services/memory', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/memory')>();
  return {
    ...actual,
    fetchMemories: vi.fn(),
    fetchMemoryConflicts: vi.fn(),
    fetchMemorySources: vi.fn(),
    proposeMemory: vi.fn(),
    confirmMemory: vi.fn(),
    rejectMemory: vi.fn(),
    expireMemory: vi.fn(),
    mergeMemory: vi.fn(),
    resolveMemoryConflict: vi.fn(),
    reviseMemory: vi.fn(),
    extractMemoryCandidates: vi.fn(),
  };
});

vi.mock('../../services/chat', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/chat')>();
  return {
    ...actual,
    fetchConversations: vi.fn(),
  };
});

const fetchMemoriesMock = vi.mocked(fetchMemories);
const fetchConflictsMock = vi.mocked(fetchMemoryConflicts);
const fetchSourcesMock = vi.mocked(fetchMemorySources);
const resolveConflictMock = vi.mocked(resolveMemoryConflict);
const proposeMock = vi.mocked(proposeMemory);
const confirmMock = vi.mocked(confirmMemory);
const rejectMock = vi.mocked(rejectMemory);
const expireMock = vi.mocked(expireMemory);
const mergeMock = vi.mocked(mergeMemory);
const reviseMock = vi.mocked(reviseMemory);
const extractMock = vi.mocked(extractMemoryCandidates);
const fetchConversationsMock = vi.mocked(fetchConversations);

function 记忆(overrides: Partial<MemoryItem> = {}): MemoryItem {
  return {
    memory_id: 'm-1',
    person_id: 'v-people-growdu',
    type: 'preference',
    content: '用户偏好源码级分析',
    status: 'confirmed',
    confidence: 0.9,
    confirmed_by: 'editor-1',
    confirmed_at: '2026-01-02T00:00:00Z',
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-02T00:00:00Z',
    version: 1,
    sensitivity: 'normal',
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  fetchMemoriesMock.mockResolvedValue([]);
  fetchConflictsMock.mockResolvedValue([]);
  fetchSourcesMock.mockResolvedValue([]);
  fetchConversationsMock.mockResolvedValue([]);
  proposeMock.mockResolvedValue(记忆({ status: 'candidate', confirmed_by: null }));
  confirmMock.mockResolvedValue(记忆());
  rejectMock.mockResolvedValue(undefined);
  expireMock.mockResolvedValue(undefined);
  mergeMock.mockResolvedValue(undefined);
  reviseMock.mockResolvedValue(记忆());
  resolveConflictMock.mockResolvedValue(undefined);
  extractMock.mockResolvedValue([]);
});

/** 提取出来的候选。 */
function 提取候选(overrides: Partial<ExtractedMemoryCandidate> = {}): ExtractedMemoryCandidate {
  return {
    ...记忆({ memory_id: 'm-extracted', status: 'candidate', confirmed_by: null }),
    rule: '偏好陈述',
    source_message_id: 'msg-1',
    ...overrides,
  };
}

describe('记忆页面', () => {
  it('列出记忆并显示状态标签', async () => {
    fetchMemoriesMock.mockResolvedValue([记忆()]);

    render(<MemoryPage />);

    expect(await screen.findByRole('heading', { name: '用户偏好' })).toBeInTheDocument();
    expect(screen.getByText('用户偏好源码级分析')).toBeInTheDocument();
    expect(screen.getByText('状态：已确认')).toBeInTheDocument();
    expect(screen.getByText('确认人：editor-1')).toBeInTheDocument();
  });

  it('待确认的候选带确认与拒绝按钮', async () => {
    fetchMemoriesMock.mockResolvedValue([
      记忆({ memory_id: 'm-candidate', status: 'candidate', confirmed_by: null }),
    ]);

    render(<MemoryPage />);

    expect(await screen.findByText('状态：待确认')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '确认' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '拒绝' })).toBeInTheDocument();
  });

  it('能看一条记忆的来源', async () => {
    fetchMemoriesMock.mockResolvedValue([记忆()]);
    fetchSourcesMock.mockResolvedValue([
      {
        source_id: 's-1',
        memory_id: 'm-1',
        kind: 'chat',
        reference: 'conversation c-1',
        occurred_at: '2026-01-01T00:00:00Z',
      },
    ]);

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '看来源' }));

    await waitFor(() => {
      expect(fetchSourcesMock).toHaveBeenCalledWith('m-1');
    });
    expect(await screen.findByText(/chat · conversation c-1/)).toBeInTheDocument();
  });

  it('能修改一条记忆的内容', async () => {
    fetchMemoriesMock.mockResolvedValue([记忆()]);
    reviseMock.mockResolvedValue(记忆({ content: '用户偏好讲机制' }));

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '修改' }));

    const 输入框 = await screen.findByLabelText('修改后的内容');
    await userEvent.clear(输入框);
    await userEvent.type(输入框, '用户偏好讲机制');
    await userEvent.click(screen.getByRole('button', { name: '保存修改' }));

    await waitFor(() => {
      expect(reviseMock).toHaveBeenCalledWith('m-1', '用户偏好讲机制');
    });
  });

  it('能把一条记忆合并到另一条', async () => {
    fetchMemoriesMock.mockResolvedValue([
      记忆({ memory_id: 'm-1', content: '旧的说法' }),
      记忆({ memory_id: 'm-2', content: '新的说法' }),
    ]);

    render(<MemoryPage />);
    // 两条记忆各有一个「合并到另一条」——先挑第一条。
    const 按钮们 = await screen.findAllByRole('button', { name: '合并到另一条' });
    await userEvent.click(按钮们[0]);

    // 选目标，再确认合并。
    const 选择 = await screen.findByLabelText('合并到');
    await userEvent.selectOptions(选择, 'm-2');
    await userEvent.click(screen.getByRole('button', { name: '确认合并' }));

    await waitFor(() => {
      expect(mergeMock).toHaveBeenCalledWith('m-1', 'm-2');
    });
  });

  it('确认候选后调用确认服务', async () => {
    fetchMemoriesMock.mockResolvedValue([
      记忆({ memory_id: 'm-candidate', status: 'candidate', confirmed_by: null }),
    ]);

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '确认' }));

    await waitFor(() => {
      expect(confirmMock).toHaveBeenCalledWith('m-candidate');
    });
  });

  it('拒绝候选后调用拒绝服务', async () => {
    fetchMemoriesMock.mockResolvedValue([
      记忆({ memory_id: 'm-candidate', status: 'candidate', confirmed_by: null }),
    ]);

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '拒绝' }));

    await waitFor(() => {
      expect(rejectMock).toHaveBeenCalledWith('m-candidate');
    });
  });

  it('已确认的记忆可以标记失效', async () => {
    fetchMemoriesMock.mockResolvedValue([记忆()]);

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '标记失效' }));

    await waitFor(() => {
      expect(expireMock).toHaveBeenCalledWith('m-1');
    });
  });

  it('新增记忆提交为候选', async () => {
    render(<MemoryPage />);

    await userEvent.type(await screen.findByLabelText('内容'), '新的记忆内容');
    await userEvent.click(screen.getByRole('button', { name: '新增记忆' }));

    await waitFor(() => {
      expect(proposeMock).toHaveBeenCalledWith({
        type: 'preference',
        content: '新的记忆内容',
        triage: 'experience',
        source_kind: 'manual',
      });
    });
    expect(await screen.findByText('候选已生成，等待人工确认')).toBeInTheDocument();
  });

  it('内容为空时不提交', async () => {
    render(<MemoryPage />);

    await userEvent.click(await screen.findByRole('button', { name: '新增记忆' }));

    expect(proposeMock).not.toHaveBeenCalled();
    expect(await screen.findByText('记忆内容不能为空')).toBeInTheDocument();
  });

  it('按类型筛选记忆', async () => {
    fetchMemoriesMock.mockResolvedValue([
      记忆({ memory_id: 'm-1', type: 'preference' }),
      记忆({ memory_id: 'm-2', type: 'project', content: '项目背景内容' }),
    ]);

    render(<MemoryPage />);
    await userEvent.click(await screen.findByRole('button', { name: '项目背景' }));

    expect(await screen.findByText('项目背景内容')).toBeInTheDocument();
    expect(screen.queryByText('用户偏好源码级分析')).not.toBeInTheDocument();
  });

  it('冲突候选展示两条互相矛盾的记忆', async () => {
    const 冲突: MemoryConflict = {
      left: 记忆({ memory_id: 'm-1', content: '用户喜欢喝咖啡' }),
      right: 记忆({ memory_id: 'm-2', content: '用户不喜欢喝咖啡' }),
      kind: 'polarity',
      similarity: 1,
      note: '同一件事，两条记忆的语气相反',
    };
    fetchConflictsMock.mockResolvedValue([冲突]);

    render(<MemoryPage />);

    expect(await screen.findByText('用户喜欢喝咖啡')).toBeInTheDocument();
    expect(screen.getByText('用户不喜欢喝咖啡')).toBeInTheDocument();
    expect(screen.getByText(/语气相反/)).toBeInTheDocument();
  });

  it('没有冲突时给出说明', async () => {
    render(<MemoryPage />);

    expect(await screen.findByText('暂未发现互相矛盾的记忆。')).toBeInTheDocument();
  });

  it('保留某一条就把另一条处置掉', async () => {
    const 冲突: MemoryConflict = {
      left: 记忆({ memory_id: 'm-1', content: '用户喜欢喝咖啡' }),
      right: 记忆({ memory_id: 'm-2', content: '用户不喜欢喝咖啡' }),
      kind: 'polarity',
      similarity: 1,
      note: '同一件事，两条记忆的语气相反',
    };
    fetchConflictsMock.mockResolvedValue([冲突]);

    render(<MemoryPage />);

    const 按钮组 = await screen.findAllByRole('button', { name: '保留这条' });
    await userEvent.click(按钮组[0]);

    await waitFor(() => {
      expect(resolveConflictMock).toHaveBeenCalledWith('m-1', 'm-2');
    });
  });

  it('裁决失败时把原因显示出来', async () => {
    resolveConflictMock.mockRejectedValue(new Error('记忆当前状态是 Candidate，不接受该操作'));
    const 冲突: MemoryConflict = {
      left: 记忆({ memory_id: 'm-1', content: '用户喜欢喝咖啡' }),
      right: 记忆({ memory_id: 'm-2', content: '用户不喜欢喝咖啡' }),
      kind: 'polarity',
      similarity: 1,
      note: '同一件事，两条记忆的语气相反',
    };
    fetchConflictsMock.mockResolvedValue([冲突]);

    render(<MemoryPage />);

    const 按钮组 = await screen.findAllByRole('button', { name: '保留这条' });
    await userEvent.click(按钮组[0]);

    expect(
      await screen.findByText(/裁决失败：记忆当前状态是 Candidate/),
    ).toBeInTheDocument();
  });

  it('标记为不是冲突后本次会话不再提示', async () => {
    const 冲突: MemoryConflict = {
      left: 记忆({ memory_id: 'm-1', content: '用户喜欢喝咖啡' }),
      right: 记忆({ memory_id: 'm-2', content: '用户不喜欢喝咖啡' }),
      kind: 'polarity',
      similarity: 1,
      note: '同一件事，两条记忆的语气相反',
    };
    fetchConflictsMock.mockResolvedValue([冲突]);

    render(<MemoryPage />);

    await userEvent.click(await screen.findByRole('button', { name: '不是冲突' }));

    await waitFor(() => {
      expect(screen.queryByText('用户喜欢喝咖啡')).not.toBeInTheDocument();
    });
    expect(await screen.findByText('暂未发现互相矛盾的记忆。')).toBeInTheDocument();
  });

  it('能从选中的会话里提取候选', async () => {
    fetchConversationsMock.mockResolvedValue([
      {
        conversation_id: 'conv-1',
        person_id: 'v-people-growdu',
        title: '关于逻辑解码',
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z',
      },
    ]);
    extractMock.mockResolvedValue([提取候选({ content: '我喜欢先给结论再解释' })]);

    render(<MemoryPage />);
    const 选择 = await screen.findByLabelText('会话');
    await userEvent.selectOptions(选择, 'conv-1');
    await userEvent.click(screen.getByRole('button', { name: '提取候选' }));

    await waitFor(() => {
      expect(extractMock).toHaveBeenCalledWith('conv-1');
    });
    expect(await screen.findByText('我喜欢先给结论再解释')).toBeInTheDocument();
    expect(await screen.findByText(/规则 偏好陈述/)).toBeInTheDocument();
  });

  it('提取出的候选可以确认进长期记忆', async () => {
    fetchConversationsMock.mockResolvedValue([
      {
        conversation_id: 'conv-1',
        person_id: 'v-people-growdu',
        title: null,
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z',
      },
    ]);
    extractMock.mockResolvedValue([提取候选({ content: '我喜欢先给结论再解释' })]);

    render(<MemoryPage />);
    const 选择 = await screen.findByLabelText('会话');
    await userEvent.selectOptions(选择, 'conv-1');
    await userEvent.click(screen.getByRole('button', { name: '提取候选' }));

    await userEvent.click(await screen.findByRole('button', { name: '确认入长期记忆' }));

    await waitFor(() => {
      expect(confirmMock).toHaveBeenCalledWith('m-extracted');
    });
  });

  it('没选会话时不能提取', async () => {
    render(<MemoryPage />);

    await userEvent.click(await screen.findByRole('button', { name: '提取候选' }));

    expect(extractMock).not.toHaveBeenCalled();
    expect(await screen.findByText('先选一段会话')).toBeInTheDocument();
  });

  it('没认出候选时给出说明', async () => {
    fetchConversationsMock.mockResolvedValue([
      {
        conversation_id: 'conv-1',
        person_id: 'v-people-growdu',
        title: '空会话',
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z',
      },
    ]);
    extractMock.mockResolvedValue([]);

    render(<MemoryPage />);
    const 选择 = await screen.findByLabelText('会话');
    await userEvent.selectOptions(选择, 'conv-1');
    await userEvent.click(screen.getByRole('button', { name: '提取候选' }));

    expect(await screen.findByText('这段会话里没认出潜在记忆')).toBeInTheDocument();
  });
});
