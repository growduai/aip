import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  ArtifactDrawerProvider,
  useArtifactDrawer,
} from '../../app/providers/ArtifactDrawerProvider';
import {
  exportArtifact,
  fetchArtifacts,
  fetchProvenance,
  readArtifactContent,
} from '../../services/studio';
import { submitArtifactFeedback } from '../../services/evolution';
import { approveAction, listApprovals, publishToWechat } from '../../services/executor';
import type { Artifact, ArtifactContent, Provenance } from '../../services/model';
import { ArtifactDrawer } from './ArtifactDrawer';

vi.mock('../../services/evolution', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/evolution')>();
  return { ...actual, submitArtifactFeedback: vi.fn() };
});

vi.mock('../../services/executor', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/executor')>();
  return {
    ...actual,
    approveAction: vi.fn(),
    publishToWechat: vi.fn(),
    listApprovals: vi.fn(),
  };
});

vi.mock('../../services/studio', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/studio')>();
  return {
    ...actual,
    fetchArtifacts: vi.fn(),
    fetchProvenance: vi.fn(),
    readArtifactContent: vi.fn(),
    exportArtifact: vi.fn(),
  };
});

const artifactsMock = vi.mocked(fetchArtifacts);
const artifactFeedbackMock = vi.mocked(submitArtifactFeedback);
const provenanceMock = vi.mocked(fetchProvenance);
const contentMock = vi.mocked(readArtifactContent);
const exportMock = vi.mocked(exportArtifact);
const approveMock = vi.mocked(approveAction);
const publishMock = vi.mocked(publishToWechat);
const listApprovalsMock = vi.mocked(listApprovals);

function 产物(overrides: Partial<Artifact> = {}): Artifact {
  return {
    artifact_id: 'art-1',
    person_id: 'v-people-growdu',
    task_id: null,
    modality: 'text',
    title: '逻辑解码',
    version: 1,
    path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
    sha256: 'a'.repeat(64),
    size_bytes: 128,
    mime_type: 'text/markdown',
    content_ir_id: null,
    source_step_id: null,
    parent_artifact_id: null,
    created_at: '2026-01-01T00:00:02Z',
    updated_at: '2026-01-01T00:00:02Z',
    ...overrides,
  };
}

function 内容(overrides: Partial<ArtifactContent> = {}): ArtifactContent {
  return {
    artifact_id: 'art-1',
    modality: 'text',
    mime_type: 'text/markdown',
    path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
    size_bytes: 12,
    text: '逻辑解码把字节流还原成源程序。',
    data_base64: null,
    ...overrides,
  };
}

function 溯源(): Provenance {
  return {
    artifact_id: 'art-1',
    persona_release_id: 'rel-001',
    knowledge_snapshot_id: 'ks-001',
    memory_selection: null,
    skill_version_id: null,
    prompt_template_version: 'studio-v1',
    provider_id: 'local',
    model_id: 'mock-text',
    model_version: '1.0.0',
    model_parameters: null,
    claim_refs: [
      {
        knowledge_id: 'kn-1',
        chunk_id: 'ck-1',
        source_uri: 'file:///notes/logic-decoding.md',
      },
    ],
    evaluation_id: 'ev-1',
    identity_contract_version: 'b'.repeat(64),
    engine_id: null,
    engine_version: null,
    created_at: '2026-01-01T00:00:02Z',
  };
}

/** 打开抽屉的按钮。 */
function 触发器() {
  const { openDrawer } = useArtifactDrawer();
  return (
    <button type="button" onClick={() => openDrawer()}>
      打开抽屉
    </button>
  );
}

function 渲染() {
  return render(
    <ArtifactDrawerProvider>
      <触发器 />
      <ArtifactDrawer />
    </ArtifactDrawerProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  artifactsMock.mockResolvedValue([产物()]);
  contentMock.mockResolvedValue(内容());
  provenanceMock.mockResolvedValue(溯源());
  // **批准记录默认给一条已用掉的**：抽屉一打开就查这篇的留痕。
  listApprovalsMock.mockResolvedValue([
    {
      approval_id: 'ap-1',
      channel_id: 'wechat.draft',
      subject_id: 'art-1',
      approved_by: 'human:owner',
      approved_at: '2026-01-01T08:30:00Z',
      consumed: true,
    },
  ]);
  exportMock.mockResolvedValue('/tmp/vpeople/data/exports/art-1-art-1.txt');
  artifactFeedbackMock.mockResolvedValue({
    event_id: 'feedback-1',
    person_id: 'v-people-growdu',
    event_type: 'artifact_edited',
    category: 'technical',
    source: 'artifact_edit',
    owner: 'governance',
    edits: '改写后的正文',
    actor: null,
    occurred_at: '2026-01-01T00:00:00Z',
  });
});

// `convertFileSrc` 读 `window.__TAURI_INTERNALS__`——浏览器里没有这个对象，
// 垫上它渲染才不会炸；用完要撤掉，别漏给别的用例。
afterEach(() => {
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
});

describe('作品抽屉', () => {
  it('没打开的时候不渲染', () => {
    渲染();

    expect(screen.queryByRole('dialog', { name: '作品抽屉' })).not.toBeInTheDocument();
  });

  it('打开后把批准留痕亮出来（谁批的、用掉没有）', async () => {
    // **留痕要能翻回去看**（ui.md §发布到渠道）：库里有账、界面上没有，
    // 用户就没法核对「刚才那次发布是谁点的头」。
    渲染();
    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    // **先进作品详情**：批准记录挂在作品那一侧（发布是从作品发起的）。
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(
      await screen.findByText(/human:owner · 2026-01-01 08:30 · 已用掉（发布发生）/),
    ).toBeInTheDocument();
    expect(listApprovalsMock).toHaveBeenCalledWith('wechat.draft', 'art-1');
  });

  it('还没有批准记录时如实说，不拿别的东西充数', async () => {
    listApprovalsMock.mockResolvedValue([]);

    渲染();
    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(
      await screen.findByText(/这篇还没有批准记录/),
    ).toBeInTheDocument();
  });

  it('打开后列出最近的作品', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));

    expect(await screen.findByRole('dialog', { name: '作品抽屉' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '逻辑解码' })).toBeInTheDocument();
  });

  it('按类型筛选只留该类型的作品', async () => {
    artifactsMock.mockResolvedValue([
      产物(),
      产物({ artifact_id: 'art-2', modality: 'audio', title: '口播稿' }),
    ]);
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await screen.findByRole('button', { name: '逻辑解码' });

    await userEvent.selectOptions(screen.getByLabelText('类型筛选'), 'audio');

    expect(screen.getByRole('button', { name: '口播稿' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '逻辑解码' })).not.toBeInTheDocument();
  });

  it('按时间筛选把旧的挡在外面', async () => {
    const 四十天前 = new Date(Date.now() - 40 * 24 * 3600 * 1000).toISOString();
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-old', title: '旧作品', created_at: 四十天前 }),
    ]);
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await screen.findByRole('button', { name: '旧作品' });

    await userEvent.selectOptions(screen.getByLabelText('时间筛选'), '30d');

    expect(screen.queryByRole('button', { name: '旧作品' })).not.toBeInTheDocument();
  });

  it('作品按博客 / 图文 / 视频分组，空组不出现', async () => {
    // 视频产物带真路径会渲染播放器：垫上 Tauri 的地址转换，
    // 浏览器里没有这个对象（与下面的视频用例同一套垫法）。
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      value: { convertFileSrc: (路径: string) => `asset://localhost/${路径}` },
      configurable: true,
      writable: true,
    });

    // 一条创作链：母稿（博客）→ 内容单元（图文）→ 成片（视频），
    // 外加一件音频（其他）。四个组各有一件。
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-1', title: '母稿', modality: 'text' }),
      产物({
        artifact_id: 'art-2',
        title: '内容单元',
        modality: 'text',
        parent_artifact_id: 'art-1',
        source_step_id: 'step-2',
      }),
      产物({
        artifact_id: 'art-3',
        title: '成片',
        modality: 'video',
        parent_artifact_id: 'art-2',
        source_step_id: 'step-3',
        path: '/tmp/a.mp4',
        mime_type: 'video/mp4',
      }),
      产物({ artifact_id: 'art-4', title: '口播稿', modality: 'audio' }),
    ]);
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await screen.findByRole('button', { name: '母稿' });

    expect(screen.getByRole('region', { name: '博客' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '图文' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '视频' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '其他' })).toBeInTheDocument();
  });

  it('只有视频时图文与博客的组不出现', async () => {
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-v', title: '成片', modality: 'video', path: '/tmp/a.mp4' }),
    ]);
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await screen.findByRole('button', { name: '成片' });

    expect(screen.getByRole('region', { name: '视频' })).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: '博客' })).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: '图文' })).not.toBeInTheDocument();
  });

  it('图文条目标出它从哪件来的', async () => {
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-1', title: '母稿', modality: 'text' }),
      产物({
        artifact_id: 'art-2',
        title: '内容单元',
        modality: 'text',
        parent_artifact_id: 'art-1',
      }),
    ]);
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));

    expect(await screen.findByText('← 母稿')).toBeInTheDocument();
  });

  it('点作品进预览并显示正文', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByText('逻辑解码把字节流还原成源程序。')).toBeInTheDocument();
    expect(screen.getByText('模态：text')).toBeInTheDocument();
  });

  it('Markdown 母稿按 Markdown 摊开', async () => {
    // 母稿是 Markdown 写的：标题与代码块摊开才是能读的样子
    // （`docs/ui.md` §5.6「正文 / 播放 / 导出」）。
    contentMock.mockResolvedValue(
      内容({
        text: '## 逻辑解码怎么做\n\n先这样：\n\n```rust\nlet x = 1;\n```\n',
      }),
    );

    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    const 标题 = await screen.findByRole('heading', { name: '逻辑解码怎么做' });
    expect(标题.tagName).toBe('H2');
    expect((await screen.findByText('let x = 1;')).tagName).toBe('CODE');
  });

  it('不是 Markdown 的正文原样摊着', async () => {
    // JSON 之类的正文不是稿子：按 Markdown 排会把结构显示乱了。
    contentMock.mockResolvedValue(
      内容({ mime_type: 'application/json', text: '{"doc":"/tmp/母稿.md"}' }),
    );

    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByText('{"doc":"/tmp/母稿.md"}')).toBeInTheDocument();
    expect(
      screen.queryByRole('heading', { name: '逻辑解码怎么做' }),
    ).not.toBeInTheDocument();
  });

  it('音频产物能播放', async () => {
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-a', modality: 'audio', title: '口播稿' }),
    ]);
    contentMock.mockResolvedValue(
      内容({
        artifact_id: 'art-a',
        modality: 'audio',
        mime_type: 'audio/wav',
        text: null,
        data_base64: 'UklGRg==',
      }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '口播稿' }));

    const 播放器 = await screen.findByLabelText('音频预览');
    expect(播放器).toHaveAttribute('src', 'data:audio/wav;base64,UklGRg==');
  });

  it('图像产物能显示', async () => {
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-i', modality: 'image', title: '封面图' }),
    ]);
    contentMock.mockResolvedValue(
      内容({
        artifact_id: 'art-i',
        modality: 'image',
        mime_type: 'image/png',
        text: null,
        data_base64: 'iVBORw0KGgo=',
      }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '封面图' }));

    expect(await screen.findByRole('img', { name: '图片预览' })).toHaveAttribute(
      'src',
      'data:image/png;base64,iVBORw0KGgo=',
    );
  });

  it('视频产物给一个能播的播放器', async () => {
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      value: { convertFileSrc: (路径: string) => `asset://localhost/${路径}` },
      configurable: true,
      writable: true,
    });

    artifactsMock.mockResolvedValue([
      产物({
        artifact_id: 'art-v',
        modality: 'video',
        title: '成片',
        path: '/tmp/a.mp4',
        mime_type: 'video/mp4',
      }),
    ]);
    // 视频走的是文件路径：`data_base64` 是 `null`。
    contentMock.mockResolvedValue(
      内容({
        artifact_id: 'art-v',
        modality: 'video',
        mime_type: 'video/mp4',
        text: null,
        data_base64: null,
      }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '成片' }));

    const 播放器 = await screen.findByLabelText('视频预览');
    expect(播放器.getAttribute('src')).toContain('a.mp4');
  });

  it('视频产物没有真路径就不给播放器', async () => {
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      value: { convertFileSrc: (路径: string) => `asset://localhost/${路径}` },
      configurable: true,
      writable: true,
    });

    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-v', modality: 'video', title: '成片', path: '' }),
    ]);
    contentMock.mockResolvedValue(
      内容({
        artifact_id: 'art-v',
        modality: 'video',
        mime_type: 'video/mp4',
        text: null,
        data_base64: null,
      }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '成片' }));

    // **没有真路径就不渲染播放器**：拿假 URL 糊弄用户是最糟的一种。
    expect(screen.queryByLabelText('视频预览')).toBeNull();
  });

  it('导出后把导出路径说清楚', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));
    await userEvent.click(await screen.findByRole('button', { name: '导出' }));

    expect(
      await screen.findByText('已导出到：/tmp/vpeople/data/exports/art-1-art-1.txt'),
    ).toBeInTheDocument();
    expect(exportMock).toHaveBeenCalledWith('art-1');
  });

  it('溯源面板说清人格版本知识条目模型与模板版本', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByText('溯源')).toBeInTheDocument();
    expect(screen.getByText('人格版本：rel-001')).toBeInTheDocument();
    expect(screen.getByText('知识快照：ks-001')).toBeInTheDocument();
    expect(screen.getByText('知识条目：kn-1')).toBeInTheDocument();
    expect(screen.getByText('模型：local / mock-text')).toBeInTheDocument();
    expect(screen.getByText('模板版本：studio-v1')).toBeInTheDocument();
    expect(screen.getByText('评测结果：ev-1')).toBeInTheDocument();
  });

  it('平台自己做的产物在溯源里如实说没有引擎', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByText('引擎：无（平台自己做的）')).toBeInTheDocument();
    // 身份契约是内容哈希：太长不看，给头 12 位。
    expect(screen.getByText(`身份契约：${'b'.repeat(12)}`)).toBeInTheDocument();
  });

  it('引擎产物在溯源里说清是哪一版引擎做的', async () => {
    provenanceMock.mockResolvedValue({
      ...溯源(),
      engine_id: 'aiv',
      engine_version: 'c'.repeat(40),
    });
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByText(`引擎：aiv @ ${'c'.repeat(12)}`)).toBeInTheDocument();
  });

  it('预览把父产物链摊开，能点回上一环', async () => {
    // 视频产物带真路径会渲染播放器：垫上 Tauri 的地址转换。
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      value: { convertFileSrc: (路径: string) => `asset://localhost/${路径}` },
      configurable: true,
      writable: true,
    });

    // 母稿 → 内容单元 → 成片：在成片的预览里，
    // 链上的每一环都得能点回去。
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-1', title: '母稿', modality: 'text' }),
      产物({
        artifact_id: 'art-2',
        title: '内容单元',
        modality: 'text',
        parent_artifact_id: 'art-1',
      }),
      产物({
        artifact_id: 'art-3',
        title: '成片',
        modality: 'video',
        parent_artifact_id: 'art-2',
        path: '/tmp/a.mp4',
        mime_type: 'video/mp4',
      }),
    ]);
    contentMock.mockResolvedValue(
      内容({ artifact_id: 'art-3', modality: 'video', mime_type: 'video/mp4', text: null }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '成片' }));

    // 网格里也有「母稿」：链上的那枚得在来源段里找。
    const 来源段 = await screen.findByText('来源：');
    await userEvent.click(
      within(来源段.parentElement as HTMLElement).getByRole('button', { name: '母稿' }),
    );

    // 点了链上的母稿：预览换成了母稿。
    expect(await screen.findByText('模态：text')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '母稿', pressed: true })).toBeInTheDocument();
  });

  it('记录里指着的父产物不在列表里时，把标识原样说出来', async () => {
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      value: { convertFileSrc: (路径: string) => `asset://localhost/${路径}` },
      configurable: true,
      writable: true,
    });

    artifactsMock.mockResolvedValue([
      产物({
        artifact_id: 'art-3',
        title: '成片',
        modality: 'video',
        parent_artifact_id: 'art-丢了',
        path: '/tmp/a.mp4',
      }),
    ]);
    contentMock.mockResolvedValue(
      内容({ artifact_id: 'art-3', modality: 'video', mime_type: 'video/mp4', text: null }),
    );
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '成片' }));

    expect(await screen.findByText('来源：art-丢了')).toBeInTheDocument();
  });

  it('关掉抽屉就收起面板', async () => {
    渲染();

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await screen.findByRole('dialog', { name: '作品抽屉' });

    await userEvent.click(screen.getByRole('button', { name: '关闭抽屉' }));

    await waitFor(() => {
      expect(screen.queryByRole('dialog', { name: '作品抽屉' })).not.toBeInTheDocument();
    });
  });
});

describe('作品抽屉的编辑', () => {
  it('编辑作品会产生一条反馈', async () => {
    render(
      <ArtifactDrawerProvider>
        <触发器 />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));
    await userEvent.click(await screen.findByRole('button', { name: '编辑作品' }));

    await userEvent.type(screen.getByLabelText('编辑内容'), '这段说错了');
    await userEvent.click(screen.getByRole('button', { name: '保存并生成反馈' }));

    await waitFor(() => {
      expect(artifactFeedbackMock).toHaveBeenCalledWith('art-1', '这段说错了');
    });
  });

  it('编辑不会改写原作品', async () => {
    render(
      <ArtifactDrawerProvider>
        <触发器 />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(screen.getByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));
    await userEvent.click(await screen.findByRole('button', { name: '编辑作品' }));

    await userEvent.type(screen.getByLabelText('编辑内容'), '这段说错了');
    await userEvent.click(screen.getByRole('button', { name: '保存并生成反馈' }));

    expect(
      await screen.findByText('反馈已生成，原作品没有被改写。'),
    ).toBeInTheDocument();
  });
});

describe('发到公众号', () => {
  it('先确认再发，确认之前不调用发布', async () => {
    artifactsMock.mockResolvedValue([产物()]);
    contentMock.mockResolvedValue({
      artifact_id: 'art-1',
      modality: 'text',
      mime_type: 'text/plain',
      path: '/tmp/art-1.txt',
      size_bytes: 10,
      text: '正文',
      data_base64: null,
    });

    render(
      <ArtifactDrawerProvider>
        <触发器 />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));
    await userEvent.click(await screen.findByRole('button', { name: '发到公众号' }));

    // 确认之前什么都不该发生。
    expect(approveMock).not.toHaveBeenCalled();
    expect(publishMock).not.toHaveBeenCalled();

    await userEvent.click(await screen.findByRole('button', { name: '确认发到草稿箱' }));

    await waitFor(() => {
      expect(approveMock).toHaveBeenCalledWith('wechat.draft', 'art-1', 'human:owner');
    });
    expect(publishMock).toHaveBeenCalledWith('art-1');
  });

  it('发布失败要把原因说清楚', async () => {
    artifactsMock.mockResolvedValue([产物()]);
    contentMock.mockResolvedValue({
      artifact_id: 'art-1',
      modality: 'text',
      mime_type: 'text/plain',
      path: '/tmp/art-1.txt',
      size_bytes: 10,
      text: '正文',
      data_base64: null,
    });
    publishMock.mockRejectedValue(new Error('没配微信公众号凭据'));

    render(
      <ArtifactDrawerProvider>
        <触发器 />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '打开抽屉' }));
    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));
    await userEvent.click(await screen.findByRole('button', { name: '发到公众号' }));
    await userEvent.click(await screen.findByRole('button', { name: '确认发到草稿箱' }));

    expect(await screen.findByText(/没配微信公众号凭据/)).toBeInTheDocument();
  });
});
