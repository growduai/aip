import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  deleteKnowledge,
  fetchKnowledgeItems,
  importKnowledge,
  importKnowledgeFile,
  reindexKnowledge,
  reviewKnowledge,
  searchKnowledge,
  type KnowledgeItem,
} from '../../services/knowledge';
import { getCapabilityConfig } from '../../services/settings';
import { KnowledgePage } from './KnowledgePage';

vi.mock('../../services/knowledge', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/knowledge')>();
  return {
    ...actual,
    fetchKnowledgeItems: vi.fn(),
    importKnowledge: vi.fn(),
    importKnowledgeFile: vi.fn(),
    searchKnowledge: vi.fn(),
    deleteKnowledge: vi.fn(),
    reviewKnowledge: vi.fn(),
    reindexKnowledge: vi.fn(),
  };
});

vi.mock('../../services/settings', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/settings')>();
  return {
    ...actual,
    getCapabilityConfig: vi.fn(),
  };
});

const fetchItemsMock = vi.mocked(fetchKnowledgeItems);
const importMock = vi.mocked(importKnowledge);
const importFileMock = vi.mocked(importKnowledgeFile);
const searchMock = vi.mocked(searchKnowledge);
const deleteMock = vi.mocked(deleteKnowledge);
const reviewMock = vi.mocked(reviewKnowledge);
const reindexMock = vi.mocked(reindexKnowledge);
const capabilityMock = vi.mocked(getCapabilityConfig);

function 条目(overrides: Partial<KnowledgeItem> = {}): KnowledgeItem {
  return {
    knowledge_id: 'k-1',
    person_id: 'v-people-growdu',
    title: 'Rust 所有权',
    type: '技术笔记',
    content: '所有权是 Rust 的核心概念。',
    source_uri: 'file:///notes/rust.md',
    source_locator: '#所有权',
    source_sha256: 'a'.repeat(64),
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-02T00:00:00Z',
    valid_from: null,
    valid_until: null,
    verification_status: 'passed',
    verification_layers: 'L0:pass,L1:pass,L2:skip,L3:n/a',
    verification_details: [],
    verifier: 'deterministic',
    verified_at: '2026-01-02T00:00:00Z',
    confidence: null,
    lifecycle: 'active',
    version: 1,
    sensitivity: 'normal',
    supersedes: null,
    conflicts_with: null,
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  fetchItemsMock.mockResolvedValue([]);
  // 默认：设置里的语义核验开关是关的。
  capabilityMock.mockResolvedValue({
    capability_config_id: 'c-1',
    person_id: 'v-people-growdu',
    capability: 'knowledge_verification',
    config: { l2_semantic: 'false' },
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
  });
  importMock.mockResolvedValue({
    item: 条目(),
    chunk_count: 2,
    verification: { decision: 'activate', layers: [], confidence: null },
    vector_warning: null,
  });
  searchMock.mockResolvedValue([]);
  deleteMock.mockResolvedValue(undefined);
  reviewMock.mockResolvedValue(条目());
  importFileMock.mockResolvedValue({
    item: 条目(),
    chunk_count: 2,
    verification: { decision: 'activate', layers: [], confidence: null },
    format: 'markdown',
    detected_title: '笔记',
    vector_warning: null,
  });
});

describe('知识页面', () => {
  it('向量没建成时把原因说清楚', async () => {
    importMock.mockResolvedValue({
      item: 条目(),
      chunk_count: 2,
      verification: { decision: 'activate', layers: [], confidence: null },
      vector_warning: '向量索引没建成，检索少了一条向量那路：嵌入模型不可用',
    });

    render(<KnowledgePage />);

    await userEvent.type(screen.getByLabelText('标题'), '逻辑解码');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///notes/a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    expect(await screen.findByText(/向量索引没建成/)).toBeInTheDocument();
  });

  it('列出知识条目并显示核验状态', async () => {
    fetchItemsMock.mockResolvedValue([条目()]);

    render(<KnowledgePage />);

    expect(await screen.findByText('Rust 所有权')).toBeInTheDocument();
    expect(screen.getByText('状态：生效中')).toBeInTheDocument();
    expect(screen.getByText('核验：核验通过')).toBeInTheDocument();
  });

  it('未启用语义核验时置信度显示为未核验', async () => {
    fetchItemsMock.mockResolvedValue([条目({ confidence: null })]);

    render(<KnowledgePage />);

    expect(await screen.findByText('置信度：未核验')).toBeInTheDocument();
  });

  it('展开后显示核验记录', async () => {
    fetchItemsMock.mockResolvedValue([条目()]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    // 逐层展示：哪一层做了什么、结论是什么（`docs/ui.md` §4.4.3）。
    expect(await screen.findByText('L0 确定性核验：通过')).toBeInTheDocument();
    expect(screen.getByText('L1 结构核验：通过')).toBeInTheDocument();
    expect(screen.getByText('L3 人工复核：不适用')).toBeInTheDocument();
    // 原始英文摘要串不再直接给人看。
    expect(screen.queryByText(/L0:pass,L1:pass/)).toBeNull();
  });

  it('语义核验未启用时显示未启用而不是通过', async () => {
    fetchItemsMock.mockResolvedValue([条目()]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    // 没启用 L2 就不是「通过」——那会把没做的核验说成做了。
    expect(await screen.findByText('L2 语义核验：未启用')).toBeInTheDocument();
    expect(screen.queryByText('L2 语义核验：通过')).toBeNull();
  });

  it('展开后显示每层的说明、核验人与核验时间', async () => {
    // 「为什么没过」要答得上来：判据逐条结果、谁核的、什么时候核的
    // 都在明细里（`docs/kernel.md` §2.7.5）。
    fetchItemsMock.mockResolvedValue([
      条目({
        verification_details: [
          {
            layer: 'L0',
            outcome: 'pass',
            note: null,
            verifier: 'deterministic',
            verified_at: '2026-01-02T00:00:00Z',
          },
          {
            layer: 'L1',
            outcome: 'fail',
            note: '元数据不完整、时效字段缺失',
            verifier: 'deterministic',
            verified_at: '2026-01-02T00:00:00Z',
          },
          {
            layer: 'L3',
            outcome: 'pass',
            note: '人工复核通过',
            verifier: 'human:editor-1',
            verified_at: '2026-01-03T00:00:00Z',
          },
        ],
      }),
    ]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    expect(
      await screen.findByText('L1 结构核验：未通过——元数据不完整、时效字段缺失'),
    ).toBeInTheDocument();
    // L0 与 L1 都是确定性判据核的，同一句话出现两次
    expect(
      screen.getAllByText('（确定性判据，2026-01-02T00:00:00Z）'),
    ).toHaveLength(2);
    expect(screen.getByText('L3 人工复核：通过——人工复核通过')).toBeInTheDocument();
    expect(
      screen.getByText('（人工复核（editor-1），2026-01-03T00:00:00Z）'),
    ).toBeInTheDocument();
  });

  it('没跑过的层说没人核过', async () => {
    fetchItemsMock.mockResolvedValue([
      条目({
        verification_details: [
          {
            layer: 'L2',
            outcome: 'skip',
            note: '语义核验未启用',
            verifier: null,
            verified_at: null,
          },
        ],
      }),
    ]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    // 没跑过的层没有核验人——显示「系统核验」是把没做的事说成做了。
    expect(await screen.findByText('L2 语义核验：未启用——语义核验未启用')).toBeInTheDocument();
  });

  it('核验未做时说不曾核验', async () => {
    fetchItemsMock.mockResolvedValue([条目({ verification_layers: null })]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    expect(await screen.findByText('尚未核验')).toBeInTheDocument();
  });

  it('能重建索引重新处理', async () => {
    fetchItemsMock.mockResolvedValue([条目()]);
    reindexMock.mockResolvedValue(undefined);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '重新处理' }));

    await waitFor(() => {
      expect(reindexMock).toHaveBeenCalled();
    });
    // 这是全量重建，不是单条重处理——说清楚。
    expect(await screen.findByText(/已重建全部知识条目的索引/)).toBeInTheDocument();
  });

  it('待复核分组只列出待人工复核的条目', async () => {
    fetchItemsMock.mockResolvedValue([
      条目({ knowledge_id: 'k-ok', verification_status: 'passed' }),
      条目({
        knowledge_id: 'k-flagged',
        title: '待复核条目',
        verification_status: 'flagged',
        lifecycle: 'validating',
      }),
    ]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '待复核' }));

    expect(await screen.findByText('待复核条目')).toBeInTheDocument();
    expect(screen.queryByText('Rust 所有权')).not.toBeInTheDocument();
  });

  it('待复核条目可以直接通过或驳回', async () => {
    fetchItemsMock.mockResolvedValue([
      条目({
        knowledge_id: 'k-flagged',
        verification_status: 'flagged',
        lifecycle: 'validating',
      }),
    ]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '通过' }));

    await waitFor(() => {
      expect(reviewMock).toHaveBeenCalledWith('k-flagged', true);
    });
  });

  it('搜索展示命中结果', async () => {
    fetchItemsMock.mockResolvedValue([条目()]);
    searchMock.mockResolvedValue([
      {
        chunk_id: 'c-0',
        knowledge_id: 'k-1',
        title: 'Rust 所有权',
        content: '所有权是 Rust 的核心概念。',
        seq: 0,
        source_uri: 'file:///notes/rust.md',
        source_locator: '#所有权',
        source_sha256: null,
        score: 1.2,
      },
    ]);

    render(<KnowledgePage />);
    await userEvent.type(await screen.findByLabelText('搜索知识'), '所有权');
    await userEvent.click(screen.getByRole('button', { name: '搜索' }));

    await waitFor(() => {
      expect(searchMock).toHaveBeenCalledWith('所有权', 20);
    });
    expect(await screen.findByText('来源：file:///notes/rust.md')).toBeInTheDocument();
  });

  it('导入表单把内容交给导入服务', async () => {
    render(<KnowledgePage />);

    await userEvent.type(await screen.findByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    await waitFor(() => {
      expect(importMock).toHaveBeenCalledWith({
        title: '新知识',
        type: '技术笔记',
        content: '正文内容',
        source_uri: 'file:///a.md',
        // 没动勾选框就是「跟着全局开关走」，不是「这一批不要」。
        enable_semantic_verification: null,
      });
    });
  });

  it('没动勾选框时这一批跟着全局开关走', async () => {
    capabilityMock.mockResolvedValue({
      capability_config_id: 'c-1',
      person_id: 'v-people-growdu',
      capability: 'knowledge_verification',
      config: { l2_semantic: 'true' },
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    });

    render(<KnowledgePage />);

    const 勾选框 = await screen.findByLabelText('本次导入启用语义核验');
    await waitFor(() => {
      expect(勾选框).toBeChecked();
    });

    await userEvent.type(screen.getByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    await waitFor(() => {
      expect(importMock).toHaveBeenCalled();
    });
    // `null` 是「跟随全局默认」——后端按设置里的开关决定。
    expect(importMock.mock.calls[0][0].enable_semantic_verification).toBeNull();
  });

  it('勾上勾选框后这一批显式启用语义核验', async () => {
    render(<KnowledgePage />);

    const 勾选框 = await screen.findByLabelText('本次导入启用语义核验');
    await userEvent.click(勾选框);

    await userEvent.type(screen.getByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    await waitFor(() => {
      expect(importMock).toHaveBeenCalled();
    });
    expect(importMock.mock.calls[0][0].enable_semantic_verification).toBe(true);
  });

  it('取消勾选后这一批显式不做语义核验', async () => {
    capabilityMock.mockResolvedValue({
      capability_config_id: 'c-1',
      person_id: 'v-people-growdu',
      capability: 'knowledge_verification',
      config: { l2_semantic: 'true' },
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    });

    render(<KnowledgePage />);

    const 勾选框 = await screen.findByLabelText('本次导入启用语义核验');
    await waitFor(() => {
      expect(勾选框).toBeChecked();
    });
    await userEvent.click(勾选框);

    await userEvent.type(screen.getByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    await waitFor(() => {
      expect(importMock).toHaveBeenCalled();
    });
    // 显式关掉这一批，跟全局开关开着不冲突。
    expect(importMock.mock.calls[0][0].enable_semantic_verification).toBe(false);
  });

  it('文件导入也带上这一批的语义核验选择', async () => {
    render(<KnowledgePage />);

    const 勾选框 = await screen.findByLabelText('本次导入启用语义核验');
    await userEvent.click(勾选框);

    const 文件 = new File(['这是正文内容'], '笔记.md', { type: 'text/markdown' });
    await userEvent.upload(await screen.findByLabelText('选择文件'), 文件);
    await userEvent.click(screen.getByRole('button', { name: '导入文件' }));

    await waitFor(() => {
      expect(importFileMock).toHaveBeenCalledTimes(1);
    });
    expect(importFileMock.mock.calls[0][0].enable_semantic_verification).toBe(true);
  });

  it('两个勾选框说的是同一件事', async () => {
    render(<KnowledgePage />);

    const 资料勾选框 = await screen.findByLabelText('本次导入启用语义核验');
    const 文件勾选框 = screen.getByLabelText('本次文件导入启用语义核验');

    await userEvent.click(资料勾选框);

    // 两条路都是「这一批要不要做语义核验」——动一处另一处跟着动。
    expect(资料勾选框).toBeChecked();
    expect(文件勾选框).toBeChecked();
  });

  it('语义核验启用了却没跑成时把原因说清楚', async () => {
    importMock.mockResolvedValue({
      item: 条目(),
      chunk_count: 2,
      verification: {
        decision: 'review',
        layers: [
          {
            layer: 'L2',
            outcome: 'pending',
            note: '语义核验没跑成：模型没有响应',
            verifier: 'model',
            verified_at: '2026-01-02T00:00:00Z',
          },
        ],
        confidence: null,
      },
      vector_warning: null,
    });

    render(<KnowledgePage />);

    await userEvent.type(await screen.findByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    // 没跑成不是「没开」——原因得跟着导入提示出来。
    expect(await screen.findByText(/语义核验没跑成：模型没有响应/)).toBeInTheDocument();
  });

  it('语义核验没启用时导入提示不啰嗦', async () => {
    importMock.mockResolvedValue({
      item: 条目(),
      chunk_count: 2,
      verification: {
        decision: 'activate',
        layers: [
          {
            layer: 'L2',
            outcome: 'skip',
            note: '语义核验未启用',
            verifier: null,
            verified_at: null,
          },
        ],
        confidence: null,
      },
      vector_warning: null,
    });

    render(<KnowledgePage />);

    await userEvent.type(await screen.findByLabelText('标题'), '新知识');
    await userEvent.type(screen.getByLabelText('来源'), 'file:///a.md');
    await userEvent.type(screen.getByLabelText('内容'), '正文内容');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    // 没启用只是复述默认状态，不是要解释的事——每次导入都跟一遍是噪音。
    expect(await screen.findByText('导入完成，条目已生效')).toBeInTheDocument();
    expect(screen.queryByText(/语义核验未启用/)).toBeNull();
  });

  it('语义核验跳过了时说已跳过而不是未启用', async () => {
    fetchItemsMock.mockResolvedValue([
      条目({
        verification_details: [
          {
            layer: 'L2',
            outcome: 'skip',
            note: '语义核验已跳过：用户禁止把知识内容发往远程',
            verifier: null,
            verified_at: null,
          },
        ],
      }),
    ]);

    render(<KnowledgePage />);
    await userEvent.click(await screen.findByRole('button', { name: '核验记录' }));

    // 启用了却没跑，说「已跳过」——说成「未启用」就看不出发生过什么。
    expect(
      await screen.findByText(
        'L2 语义核验：已跳过——语义核验已跳过：用户禁止把知识内容发往远程',
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText('L2 语义核验：未启用')).toBeNull();
  });

  it('缺少内容时不调用导入服务', async () => {
    render(<KnowledgePage />);

    await userEvent.type(await screen.findByLabelText('标题'), '新知识');
    await userEvent.click(screen.getByRole('button', { name: '导入' }));

    expect(importMock).not.toHaveBeenCalled();
    expect(await screen.findByText('标题、来源与内容都要填')).toBeInTheDocument();
  });

  it('选择文件后把文件名与内容交给文件导入服务', async () => {
    render(<KnowledgePage />);

    const 文件 = new File(['这是正文内容'], '笔记.md', { type: 'text/markdown' });
    await userEvent.upload(await screen.findByLabelText('选择文件'), 文件);
    await userEvent.click(screen.getByRole('button', { name: '导入文件' }));

    await waitFor(() => {
      expect(importFileMock).toHaveBeenCalledTimes(1);
    });
    const 调用 = importFileMock.mock.calls[0][0];
    expect(调用.file_name).toBe('笔记.md');
    expect(调用.type).toBe('技术笔记');

    const 二进制 = atob(调用.content_base64);
    const 字节 = Uint8Array.from(二进制, (字符) => 字符.charCodeAt(0));
    expect(new TextDecoder().decode(字节)).toBe('这是正文内容');
  });

  it('没选文件就导入时给出提示', async () => {
    render(<KnowledgePage />);

    await userEvent.click(await screen.findByRole('button', { name: '导入文件' }));

    expect(importFileMock).not.toHaveBeenCalled();
    expect(await screen.findByText('先选一个文件')).toBeInTheDocument();
  });

  it('文件导入失败时把原因显示出来', async () => {
    importFileMock.mockRejectedValue(new Error('暂不支持的文档格式：Image'));
    render(<KnowledgePage />);

    const 文件 = new File(['内容'], '笔记.md', { type: 'text/markdown' });
    await userEvent.upload(await screen.findByLabelText('选择文件'), 文件);
    await userEvent.click(screen.getByRole('button', { name: '导入文件' }));

    expect(
      await screen.findByText('文件导入失败：暂不支持的文档格式：Image'),
    ).toBeInTheDocument();
  });

  it('空库显示空状态，指向导入表单（docs/ui.md §5.4）', async () => {
    render(<KnowledgePage />);

    // 默认 mock 就是空列表：空状态说清下一步是「下面的表单」，不是让人对空列表发呆。
    expect(await screen.findByText('还没有知识条目')).toBeInTheDocument();
    expect(screen.getByText(/从下面的表单粘贴一段/)).toBeInTheDocument();
  });

  it('分类筛空了显示空状态，一键回到全部知识', async () => {
    fetchItemsMock.mockResolvedValue([
      条目({ knowledge_id: 'k-1', type: '技术笔记' }),
    ]);
    render(<KnowledgePage />);

    // 等列表出来再切分类：确保空的是「这一类」，不是库本身。
    await screen.findByText('Rust 所有权');
    await userEvent.click(screen.getByRole('button', { name: '待复核' }));

    expect(await screen.findByText('这一类还没有条目')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: '回到全部知识' }));
    expect(await screen.findByText('Rust 所有权')).toBeInTheDocument();
  });
});
