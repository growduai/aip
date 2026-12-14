import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { ArtifactDrawerProvider } from '../../app/providers/ArtifactDrawerProvider';
import { ArtifactDrawer } from '../../components/drawers/ArtifactDrawer';
import { fetchPersonaVersions } from '../../services/persona';
import { fetchKnowledgeItems } from '../../services/knowledge';
import { listModelProfiles } from '../../services/settings';
import {
  createStudioTask,
  expressMultimodal,
  fetchArtifacts,
  fetchProvenance,
  listIdentityAssets,
  readArtifactContent,
  runStudioTask,
  saveVoiceAsset,
  type MultimodalRun,
  type StudioRun,
} from '../../services/studio';
import {
  cancelTask,
  deleteTask,
  fetchRecoveryPlans,
  fetchTaskDetail,
  fetchTasks,
  pauseTask,
  recoverTask,
  resumeTask,
  retryTask,
  type TaskDetail,
} from '../../services/task';
import type { Artifact, IdentityAsset, Provenance, Task } from '../../services/model';
import { StudioPage } from './StudioPage';

vi.mock('../../services/persona', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/persona')>();
  return { ...actual, fetchPersonaVersions: vi.fn() };
});

vi.mock('../../services/knowledge', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/knowledge')>();
  return { ...actual, fetchKnowledgeItems: vi.fn() };
});

vi.mock('../../services/settings', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/settings')>();
  return { ...actual, listModelProfiles: vi.fn() };
});

vi.mock('../../services/studio', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/studio')>();
  return {
    ...actual,
    createStudioTask: vi.fn(),
    runStudioTask: vi.fn(),
    fetchArtifacts: vi.fn(),
    fetchProvenance: vi.fn(),
    expressMultimodal: vi.fn(),
    listIdentityAssets: vi.fn(),
    saveVoiceAsset: vi.fn(),
    readArtifactContent: vi.fn(),
    exportArtifact: vi.fn(),
  };
});

vi.mock('../../services/task', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/task')>();
  return {
    ...actual,
    fetchTasks: vi.fn(),
    fetchRecoveryPlans: vi.fn(),
    fetchTaskDetail: vi.fn(),
    pauseTask: vi.fn(),
    resumeTask: vi.fn(),
    cancelTask: vi.fn(),
    retryTask: vi.fn(),
    deleteTask: vi.fn(),
    recoverTask: vi.fn(),
  };
});

const createMock = vi.mocked(createStudioTask);
const runMock = vi.mocked(runStudioTask);
const artifactsMock = vi.mocked(fetchArtifacts);
const provenanceMock = vi.mocked(fetchProvenance);
const multimodalMock = vi.mocked(expressMultimodal);
const assetsMock = vi.mocked(listIdentityAssets);
const saveVoiceMock = vi.mocked(saveVoiceAsset);
const versionsMock = vi.mocked(fetchPersonaVersions);
const knowledgeMock = vi.mocked(fetchKnowledgeItems);
const profilesMock = vi.mocked(listModelProfiles);
const contentMock = vi.mocked(readArtifactContent);
const tasksMock = vi.mocked(fetchTasks);
const plansMock = vi.mocked(fetchRecoveryPlans);
const detailMock = vi.mocked(fetchTaskDetail);
const pauseMock = vi.mocked(pauseTask);
const resumeMock = vi.mocked(resumeTask);
const cancelMock = vi.mocked(cancelTask);
const retryMock = vi.mocked(retryTask);
const deleteMock = vi.mocked(deleteTask);
const recoverMock = vi.mocked(recoverTask);

function 任务(overrides: Partial<Task> = {}): Task {
  return {
    person_id: 'v-people-growdu',
    task_id: 't-1',
    task_type: 'article',
    status: 'completed',
    input: '写一篇讲逻辑解码的技术文章',
    current_step: 2,
    error: null,
    retry_count: 0,
    created_at: '2026-01-01T00:00:00Z',
    started_at: '2026-01-01T00:00:00Z',
    finished_at: '2026-01-01T00:00:02Z',
    ...overrides,
  };
}

function 产物(overrides: Partial<Artifact> = {}): Artifact {
  return {
    artifact_id: 'art-1',
    person_id: 'v-people-growdu',
    task_id: 't-1',
    modality: 'text',
    title: '逻辑解码',
    version: 1,
    path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
    sha256: 'a'.repeat(64),
    size_bytes: 128,
    mime_type: 'text/plain',
    content_ir_id: null,
    source_step_id: null,
    parent_artifact_id: null,
    created_at: '2026-01-01T00:00:02Z',
    updated_at: '2026-01-01T00:00:02Z',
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
    claim_refs: [],
    evaluation_id: null,
    identity_contract_version: null,
    engine_id: null,
    engine_version: null,
    created_at: '2026-01-01T00:00:02Z',
  };
}

function 身份资产(overrides: Partial<IdentityAsset> = {}): IdentityAsset {
  return {
    asset_id: 'voice-1',
    kind: 'voice',
    version: 1,
    checksum: 'c'.repeat(64),
    params: {
      kind: 'voice',
      voice_id: 'Chinese (Mandarin)_Radio_Host',
      pitch: -2,
      speed: 1,
      emotion: '平静',
      base_frequency: 120,
      speech_rate: 4.5,
      timbre: '沉稳',
    },
    license: {
      owner: 'growdu',
      proof_ref: 'contract-2026',
      valid_from: null,
      valid_until: '2027-01-01T00:00:00Z',
      allowed_modalities: ['audio', 'video'],
      forbidden_scopes: ['external'],
    },
    created_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

function 详情(): TaskDetail {
  return {
    task: 任务(),
    steps: [
      {
        step_id: 's-0',
        task_id: 't-1',
        seq: 0,
        attempt: 1,
        name: '检索知识',
        status: 'completed',
        idempotency_key: null,
        payload: null,
        output: null,
        error: null,
        started_at: null,
        finished_at: null,
      },
      {
        step_id: 's-1',
        task_id: 't-1',
        seq: 1,
        attempt: 1,
        name: '生成产出',
        status: 'completed',
        idempotency_key: null,
        payload: null,
        output: null,
        error: null,
        started_at: null,
        finished_at: null,
      },
    ],
    context: {
      task_id: 't-1',
      persona_release_id: 'rel-001',
      knowledge_snapshot_id: 'ks-001',
      memory_selection: [],
      skill_versions: [],
      prompt_template_version: 'studio-v1',
      provider_id: 'local',
      model_id: 'mock-text',
      model_version: '1.0.0',
      model_parameters: {},
      tool_versions: [],
      privacy_policy_version: 'privacy-v1',
      content_ir_id: null,
      created_at: '2026-01-01T00:00:00Z',
    },
    artifacts: [产物()],
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  tasksMock.mockResolvedValue([任务()]);
  plansMock.mockResolvedValue([]);
  artifactsMock.mockResolvedValue([产物()]);
  createMock.mockResolvedValue(任务());
  runMock.mockResolvedValue({
    task: 任务(),
    artifacts: [产物()],
    output: '逻辑解码把字节流还原成源程序。',
  } as StudioRun);
  detailMock.mockResolvedValue(详情());
  provenanceMock.mockResolvedValue(溯源());
  multimodalMock.mockResolvedValue({
    content_ir_id: 'ir-1',
    content_ir_path: '/tmp/vpeople/data/assets/content-ir/ir-1.json',
    artifacts: [产物({ modality: 'audio', content_ir_id: 'ir-1' })],
  } as MultimodalRun);
  assetsMock.mockResolvedValue([身份资产()]);
  saveVoiceMock.mockResolvedValue(身份资产({ version: 2 }));
  versionsMock.mockResolvedValue([
    {
      release_id: 'rel-001',
      person_id: 'v-people-growdu',
      status: 'released',
      previous_release_id: null,
      anchor_snapshot: null,
      evaluation_id: null,
      approved_by: 'human:owner',
      created_at: '2026-01-01T00:00:00Z',
      published_at: '2026-01-01T00:00:00Z',
      items: [],
    },
  ]);
  knowledgeMock.mockResolvedValue([
    {
      knowledge_id: 'kn-1',
      person_id: 'v-people-growdu',
      title: '所有权',
      type: '技术',
      content: '正文',
      source_uri: 'file:///notes/rust.md',
      source_locator: null,
      source_sha256: null,
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
      valid_from: null,
      valid_until: null,
      verification_status: 'passed',
      verification_layers: null,
      verification_details: [],
      verifier: null,
      verified_at: null,
      confidence: null,
      lifecycle: 'active',
      version: 1,
      sensitivity: 'normal',
      supersedes: null,
      conflicts_with: null,
    },
  ]);
  profilesMock.mockResolvedValue([]);
  contentMock.mockResolvedValue({
    artifact_id: 'art-1',
    modality: 'text',
    mime_type: 'text/markdown',
    path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
    size_bytes: 128,
    text: '逻辑解码把字节流还原成源程序。',
    data_base64: null,
  });
  pauseMock.mockResolvedValue(任务({ status: 'paused' }));
  resumeMock.mockResolvedValue(任务({ status: 'pending' }));
  cancelMock.mockResolvedValue(任务({ status: 'cancelled' }));
  retryMock.mockResolvedValue(任务({ status: 'pending', retry_count: 1 }));
  deleteMock.mockResolvedValue(undefined);
});

describe('创作工坊页面', () => {
  it('列出创作任务并显示状态标签', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    expect(await screen.findByText('写一篇讲逻辑解码的技术文章')).toBeInTheDocument();
    expect(screen.getByText('状态：已完成')).toBeInTheDocument();
  });

  it('能力卡片全部解禁，不再标着待支持', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    const 音频 = await screen.findByRole('button', { name: /音频生成/ });
    expect(音频).toBeEnabled();
    expect(音频.textContent).not.toContain('P5 支持');

    for (const 名称 of ['文章创作', '视频脚本', '图像创作']) {
      expect(screen.getByRole('button', { name: new RegExp(名称) })).toBeEnabled();
    }
  });

  it('选中音频生成后默认带上音频模态', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: /音频生成/ }));

    expect(screen.getByRole('checkbox', { name: '音频' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: '文本' })).toBeChecked();
  });

  it('一次生成多种模态时把要求、模态与范围传过去', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: /音频生成/ }));
    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇讲逻辑解码的文章');
    await userEvent.type(screen.getByLabelText('使用范围'), 'internal, external');
    await userEvent.click(screen.getByRole('button', { name: '一次生成多种模态' }));

    await waitFor(() => {
      expect(multimodalMock).toHaveBeenCalledWith(
        '写一篇讲逻辑解码的文章',
        ['text', 'audio'],
        ['internal', 'external'],
      );
    });
  });

  it('可以自己勾掉默认模态，按剩下的出活', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: /音频生成/ }));
    await userEvent.click(screen.getByRole('checkbox', { name: '文本' }));
    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇讲逻辑解码的文章');
    await userEvent.click(screen.getByRole('button', { name: '一次生成多种模态' }));

    await waitFor(() => {
      expect(multimodalMock).toHaveBeenCalledWith(
        '写一篇讲逻辑解码的文章',
        ['audio'],
        [],
      );
    });
  });

  it('多模态产出显示共享的内容中间层', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: /图像创作/ }));
    await userEvent.type(await screen.findByLabelText('创作要求'), '画一张封面');
    await userEvent.click(screen.getByRole('button', { name: '一次生成多种模态' }));

    expect(await screen.findByText('内容中间层：ir-1')).toBeInTheDocument();
    expect(screen.getByText('audio · 逻辑解码')).toBeInTheDocument();
  });

  it('模态表达失败时把原因显示出来', async () => {
    multimodalMock.mockRejectedValue(new Error('身份资产授权已过期'));

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await userEvent.click(await screen.findByRole('button', { name: /图像创作/ }));
    await userEvent.type(await screen.findByLabelText('创作要求'), '画一张封面');
    await userEvent.click(screen.getByRole('button', { name: '一次生成多种模态' }));

    expect(await screen.findByText('创作失败：身份资产授权已过期')).toBeInTheDocument();
  });

  it('身份资产显示归属与授权期限', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    expect(await screen.findByText('voice-1')).toBeInTheDocument();
    expect(
      screen.getByText('归属：growdu · 授权截止：2027-01-01T00:00:00Z'),
    ).toBeInTheDocument();
    expect(screen.getByText('可用模态：audio、video')).toBeInTheDocument();
  });

  it('声音那一栏填上最新那一版的参数', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    // **填的是最新那一版**：清单里存着全部版本，
    // 界面要显示的是现在生效的那一版。
    await waitFor(() => {
      expect(screen.getByLabelText('音色标识')).toHaveValue(
        'Chinese (Mandarin)_Radio_Host',
      );
    });
    expect(screen.getByLabelText('音调')).toHaveValue('-2');
    expect(screen.getByLabelText('语速')).toHaveValue('1');
    expect(screen.getByLabelText('情绪')).toHaveValue('平静');
  });

  it('保存声音把四个参数发给后端', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await waitFor(() => {
      expect(screen.getByLabelText('音色标识')).toHaveValue(
        'Chinese (Mandarin)_Radio_Host',
      );
    });

    await userEvent.clear(screen.getByLabelText('音色标识'));
    await userEvent.type(screen.getByLabelText('音色标识'), 'male-qn-qingse');
    await userEvent.click(screen.getByRole('button', { name: '保存声音' }));

    await waitFor(() => {
      expect(saveVoiceMock).toHaveBeenCalledWith({
        voice_id: 'male-qn-qingse',
        pitch: -2,
        speed: 1,
        emotion: '平静',
      });
    });
  });

  it('留空的音调与语速当作不调', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await waitFor(() => {
      expect(screen.getByLabelText('音调')).toHaveValue('-2');
    });

    await userEvent.clear(screen.getByLabelText('音调'));
    await userEvent.clear(screen.getByLabelText('语速'));
    await userEvent.click(screen.getByRole('button', { name: '保存声音' }));

    await waitFor(() => {
      expect(saveVoiceMock).toHaveBeenCalledWith({
        voice_id: 'Chinese (Mandarin)_Radio_Host',
        pitch: null,
        speed: null,
        emotion: '平静',
      });
    });
  });

  it('音调填了不是数字就当面说，不当成没填', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await waitFor(() => {
      expect(screen.getByLabelText('音调')).toHaveValue('-2');
    });

    await userEvent.clear(screen.getByLabelText('音调'));
    await userEvent.type(screen.getByLabelText('音调'), 'abc');
    await userEvent.click(screen.getByRole('button', { name: '保存声音' }));

    expect(
      await screen.findByText('音调与语速得是数字（留空表示不调）'),
    ).toBeInTheDocument();
    expect(saveVoiceMock).not.toHaveBeenCalled();
  });

  it('存完把输入框填回后端存进去的那一版', async () => {
    // 后端存回来的那一版：音调与本地输入不一样（后端夹过）。
    saveVoiceMock.mockResolvedValue(
      身份资产({
        version: 2,
        params: {
          kind: 'voice',
          voice_id: 'female-shaonv',
          pitch: 0,
          speed: null,
          emotion: null,
          base_frequency: 120,
          speech_rate: 4.5,
          timbre: '沉稳',
        },
      }),
    );

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await waitFor(() => {
      expect(screen.getByLabelText('音色标识')).toHaveValue(
        'Chinese (Mandarin)_Radio_Host',
      );
    });

    await userEvent.click(screen.getByRole('button', { name: '保存声音' }));

    // **界面显示的是真存进去的那一版**：不是本地那份输入。
    await waitFor(() => {
      expect(screen.getByLabelText('音色标识')).toHaveValue('female-shaonv');
    });
    expect(screen.getByLabelText('音调')).toHaveValue('0');
    expect(screen.getByLabelText('语速')).toHaveValue('');
    expect(screen.getByLabelText('情绪')).toHaveValue('');
  });

  it('保存失败时把后端的错原样说出来', async () => {
    saveVoiceMock.mockRejectedValue(new Error('身份资产参数不合法：音调 99 超出 -12～12'));

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await waitFor(() => {
      expect(screen.getByLabelText('音色标识')).toHaveValue(
        'Chinese (Mandarin)_Radio_Host',
      );
    });

    await userEvent.click(screen.getByRole('button', { name: '保存声音' }));

    expect(
      await screen.findByText(
        '保存失败：身份资产参数不合法：音调 99 超出 -12～12',
      ),
    ).toBeInTheDocument();
  });

  it('我的作品可以按模态筛选', async () => {
    artifactsMock.mockResolvedValue([
      产物(),
      产物({ artifact_id: 'art-2', modality: 'image', title: '封面图' }),
    ]);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await screen.findByText('逻辑解码');

    await userEvent.selectOptions(screen.getByLabelText('模态筛选'), 'image');

    expect(screen.getByText('封面图')).toBeInTheDocument();
    expect(screen.queryByText('逻辑解码')).not.toBeInTheDocument();
  });

  it('我的作品可以按时间筛选', async () => {
    const 四十天前 = new Date(Date.now() - 40 * 24 * 3600 * 1000).toISOString();
    artifactsMock.mockResolvedValue([
      产物({ artifact_id: 'art-old', title: '旧作品', created_at: 四十天前 }),
    ]);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await screen.findByText('旧作品');

    await userEvent.selectOptions(screen.getByLabelText('时间筛选'), '30d');

    expect(screen.queryByText('旧作品')).not.toBeInTheDocument();
  });

  it('填了创作要求后创建并运行任务', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇技术文章');
    await userEvent.click(screen.getByRole('button', { name: '创建并运行' }));

    await waitFor(() => {
      expect(createMock).toHaveBeenCalledWith('article', '写一篇技术文章', {
        persona_release_id: null,
        knowledge_scope: [],
        memory_scope: [],
        model_profile_id: null,
      });
    });
    expect(await screen.findByText('逻辑解码把字节流还原成源程序。')).toBeInTheDocument();
  });

  it('产出按 Markdown 摊开', async () => {
    // 产出是稿子：标题与代码块原样摊开才是能读的样子
    // （`docs/ui.md` §4.6.5「产出按 Markdown 显示」）。
    runMock.mockResolvedValue({
      task: 任务(),
      artifacts: [产物()],
      output: '## 逻辑解码\n\n先这样：\n\n```rust\nlet x = 1;\n```\n',
    } as StudioRun);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇技术文章');
    await userEvent.click(screen.getByRole('button', { name: '创建并运行' }));

    const 标题 = await screen.findByRole('heading', { name: '逻辑解码' });
    expect(标题.tagName).toBe('H2');
    expect((await screen.findByText('let x = 1;')).tagName).toBe('CODE');
  });

  it('空白创作要求不发出去', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '创建并运行' }));

    expect(createMock).not.toHaveBeenCalled();
  });

  it('任务详情显示步骤与冻结的模型', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    expect(await screen.findByText('任务详情')).toBeInTheDocument();
    expect(screen.getByText('模型：local / mock-text')).toBeInTheDocument();
    expect(screen.getByText('第 1 步 · 检索知识：已完成')).toBeInTheDocument();
  });

  it('任务详情里重跑过的那一步要看出是第几次尝试', async () => {
    // **重跑是追加行**：同一个步骤名有好几行，画的是最新那一行，
    // 还要说清它是第几次跑出来的（`docs/kernel.md` §2.6.2）。
    const 重跑过的详情: TaskDetail = {
      ...详情(),
      steps: [
        // 第一次跑的那一行：留着，是上一次的事实。
        { ...详情().steps[0], attempt: 1, seq: 0 },
        // 重跑追加的那一行：尝试号是 2，画的是这一行。
        {
          ...详情().steps[0],
          step_id: 's-0-rerun',
          attempt: 2,
          seq: 3,
        },
        { ...详情().steps[1], attempt: 1 },
      ],
    };
    detailMock.mockResolvedValue(重跑过的详情);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    expect(await screen.findByText('任务详情')).toBeInTheDocument();
    expect(screen.getByText('第 1 步 · 检索知识：已完成（第 2 次尝试）')).toBeInTheDocument();
  });

  it('步骤行要认得出它产出了哪件产物', async () => {
    // **产物认步骤行不认步骤名**：来源步骤记的是具体那一行的标识
    // （kernel §7.5.1）——重跑之后同名的步骤有好几行，
    // 旧那一步的产物不能算到新一次头上。
    const 带产物的详情: TaskDetail = {
      ...详情(),
      steps: [
        详情().steps[0],
        { ...详情().steps[1], step_id: 's-1' },
        // 重跑追加的生成步骤：最新一行是它，产物记的也是它。
        { ...详情().steps[1], step_id: 's-1-rerun', attempt: 2, seq: 3 },
      ],
      artifacts: [
        // 上一代产物：来源是旧的那一行。
        产物({ artifact_id: 'art-old', title: '旧产出', source_step_id: 's-1' }),
        // 这一代产物：来源是重跑的那一行。
        产物({ artifact_id: 'art-new', title: '新产出', source_step_id: 's-1-rerun' }),
      ],
    };
    detailMock.mockResolvedValue(带产物的详情);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));
    await screen.findByText('任务详情');

    // 最新一步只认它自己产的那件。
    const 生成步 = screen.getByText((_, element) => {
      return (
        element?.tagName === 'LI' &&
        element.textContent?.startsWith('第 2 步 · 生成产出：已完成（第 2 次尝试）') === true
      );
    });
    expect(生成步).toBeInTheDocument();
    expect(生成步.textContent).toContain('产出：');
    expect(生成步.textContent).toContain('新产出');
    expect(生成步.textContent).not.toContain('旧产出');
  });

  it('任务详情说清跑的是哪一版计划与哪份输入', async () => {
    // **任务得说清自己跑的是哪一版计划、哪份输入**：事后答不出来，
    // 「这次的结果是怎么来的」就只能靠猜（`docs/kernel.md` §2.6.2、§7.3.1）。
    detailMock.mockResolvedValue({
      ...详情(),
      context: {
        ...详情().context!,
        plan_version: 2,
        plan_digest: 'abcdef0123456789abcdef',
        input_digest: '1234567890abcdef1234',
      },
      steps: [
        { ...详情().steps[0], depends_on: [] },
        { ...详情().steps[1], depends_on: ['检索知识'] },
      ],
    });

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    expect(await screen.findByText('计划版本：第 2 版')).toBeInTheDocument();
    // 计划摘要认的是内容：界面上给个能认是哪一份的短摘要。
    expect(screen.getByText('计划摘要：abcdef012345')).toBeInTheDocument();
    expect(screen.getByText('输入摘要：1234567890ab')).toBeInTheDocument();
    // 依赖是显式的：这一步的上游是谁，界面上要说得清。
    expect(screen.getByText(/依赖 检索知识/)).toBeInTheDocument();
  });

  it('任务详情没记着的就说没记着', async () => {
    // **没记录就写「没有记录」**：老任务的快照里没有计划版本与摘要，
    // 显示成「第 0 版」或空摘要都是句假话（`docs/kernel.md` §2.6.2）。
    detailMock.mockResolvedValue({
      ...详情(),
      context: {
        ...详情().context!,
        plan_version: 0,
        plan_digest: '',
        input_digest: '',
      },
    });

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    expect(await screen.findByText('计划版本：没有记录')).toBeInTheDocument();
    expect(screen.getByText('计划摘要：没有记录')).toBeInTheDocument();
    expect(screen.getByText('输入摘要：没有记录')).toBeInTheDocument();
  });

  it('任务详情显示这次用了哪个技能版本与哪个工具版本', async () => {
    detailMock.mockResolvedValue({
      ...详情(),
      context: {
        ...详情().context!,
        skill_versions: [{ skill_id: 'knowledge-qa', version: '1.1.0' }],
        tool_versions: [{ tool_id: 'knowledge.search', version: '1.0.0' }],
      },
    });

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    // 后端一直记着用了哪一版，界面上却从来没显示过。
    expect(await screen.findByText(/技能版本：knowledge-qa 1\.1\.0/)).toBeInTheDocument();
    expect(screen.getByText(/工具版本：knowledge\.search 1\.0\.0/)).toBeInTheDocument();
  });

  it('没用到技能与工具时说没用到', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '详情' }));

    expect(await screen.findByText('技能版本：没用到')).toBeInTheDocument();
    expect(screen.getByText('工具版本：没用到')).toBeInTheDocument();
  });

  it('任务可以暂停继续取消重试与删除', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '暂停' }));
    await waitFor(() => {
      expect(pauseMock).toHaveBeenCalledWith('t-1');
    });

    await userEvent.click(screen.getByRole('button', { name: '继续' }));
    await waitFor(() => {
      expect(resumeMock).toHaveBeenCalledWith('t-1');
    });

    await userEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() => {
      expect(cancelMock).toHaveBeenCalledWith('t-1');
    });

    await userEvent.click(screen.getByRole('button', { name: '重试' }));
    await waitFor(() => {
      expect(retryMock).toHaveBeenCalledWith('t-1');
    });

    await userEvent.click(screen.getByRole('button', { name: '删除' }));

    // **删除不可逆，先确认**（docs/ui.md §5.1）：对话框说清删的是哪一条。
    const 对话框 = await screen.findByRole('alertdialog', { name: '删除任务记录' });
    expect(within(对话框).getByText(/t-1/)).toBeInTheDocument();
    expect(deleteMock).not.toHaveBeenCalled();

    await userEvent.click(within(对话框).getByRole('button', { name: '删除' }));
    await waitFor(() => {
      expect(deleteMock).toHaveBeenCalledWith('t-1');
    });
  });

  it('点作品打开作品抽屉并看到溯源', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.click(await screen.findByRole('button', { name: '逻辑解码' }));

    expect(await screen.findByRole('dialog', { name: '作品抽屉' })).toBeInTheDocument();
    expect(screen.getByText('溯源')).toBeInTheDocument();
    expect(screen.getByText('人格版本：rel-001')).toBeInTheDocument();
    expect(screen.getByText('模型：local / mock-text')).toBeInTheDocument();
    expect(screen.getByText('模板版本：studio-v1')).toBeInTheDocument();
  });

  it('创作失败时把原因显示出来', async () => {
    createMock.mockRejectedValue(new Error('创作要求为空'));

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇技术文章');
    await userEvent.click(screen.getByRole('button', { name: '创建并运行' }));

    expect(await screen.findByText('创作失败：创作要求为空')).toBeInTheDocument();
  });

  it('未完成任务会给出恢复决策', async () => {
    plansMock.mockResolvedValue([
      {
        task: 任务({ task_id: 't-2', status: 'pending', input: '上次没写完的文章' }),
        action: { action: 'resume', task_id: 't-2', next_step: 1 },
      },
    ]);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    expect(await screen.findByText('待恢复任务')).toBeInTheDocument();
    expect(screen.getByText('上次没写完的文章')).toBeInTheDocument();
    expect(screen.getByText('从第 2 步继续')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '恢复并接着跑' })).toBeInTheDocument();
  });

  it('需要人工处理的任务把原因说清楚', async () => {
    plansMock.mockResolvedValue([
      {
        task: 任务({ task_id: 't-3', status: 'running', input: '半途而废的任务' }),
        action: {
          action: 'needs_human',
          task_id: 't-3',
          step_id: 's-1',
          step_seq: 1,
          reason: '这一步没有幂等键，自动重跑可能造成重复副作用',
        },
      },
    ]);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    expect(
      await screen.findByText(
        '第 2 步需要人工处理：这一步没有幂等键，自动重跑可能造成重复副作用',
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '恢复并接着跑' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: '取消任务' })).toBeInTheDocument();
  });

  it('恢复任务走后端的恢复命令，由它按幂等性决定怎么接', async () => {
    plansMock.mockResolvedValue([
      {
        task: 任务({ task_id: 't-2', status: 'pending' }),
        action: { action: 'resume', task_id: 't-2', next_step: 1 },
      },
    ]);

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await userEvent.click(await screen.findByRole('button', { name: '恢复并接着跑' }));

    await waitFor(() => {
      expect(recoverMock).toHaveBeenCalledWith('t-2');
    });
    // 恢复不是简单改状态：机器不替人拍板，
    // 所以恢复命令才说了算（`docs/kernel.md` §2.6.3）。
    expect(resumeMock).not.toHaveBeenCalled();
  });

  it('恢复后需要人工处理时把原因说清楚', async () => {
    plansMock.mockResolvedValue([
      {
        task: 任务({ task_id: 't-2', status: 'running' }),
        action: { action: 'resume', task_id: 't-2', next_step: 1 },
      },
    ]);
    recoverMock.mockResolvedValue({
      task_id: 't-2',
      action: 'needs_human',
      status: 'running',
      needs_human: true,
      reason: '这一步没有幂等键，自动重跑可能造成重复副作用',
    });

    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );
    await userEvent.click(await screen.findByRole('button', { name: '恢复并接着跑' }));

    expect(
      await screen.findByText('这一步需要人工处理：这一步没有幂等键，自动重跑可能造成重复副作用'),
    ).toBeInTheDocument();
  });
});

describe('创作工坊的执行上下文', () => {
  it('给出人格版本、知识范围、记忆范围与模型档案的选择', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    expect(await screen.findByLabelText('人格版本')).toBeInTheDocument();
    expect(screen.getByRole('checkbox', { name: '知识范围：技术' })).toBeInTheDocument();
    expect(screen.getByRole('checkbox', { name: '记忆范围：经验' })).toBeInTheDocument();
    expect(screen.getByLabelText('模型档案')).toBeInTheDocument();
  });

  it('选好的选项会跟着建任务一起发出去', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.selectOptions(await screen.findByLabelText('人格版本'), 'rel-001');
    await userEvent.click(screen.getByRole('checkbox', { name: '知识范围：技术' }));
    await userEvent.click(screen.getByRole('checkbox', { name: '记忆范围：经验' }));

    await userEvent.type(screen.getByLabelText('创作要求'), '写一篇技术文章');
    await userEvent.click(screen.getByRole('button', { name: '创建并运行' }));

    await waitFor(() => {
      expect(createMock).toHaveBeenCalled();
    });
    const 参数 = createMock.mock.calls[0];
    expect(参数[2]).toEqual({
      persona_release_id: 'rel-001',
      knowledge_scope: ['技术'],
      memory_scope: ['experience'],
      model_profile_id: null,
    });
  });

  it('不选就是没选，不给系统替用户做决定', async () => {
    render(
      <ArtifactDrawerProvider>
        <StudioPage />
        <ArtifactDrawer />
      </ArtifactDrawerProvider>,
    );

    await userEvent.type(await screen.findByLabelText('创作要求'), '写一篇技术文章');
    await userEvent.click(screen.getByRole('button', { name: '创建并运行' }));

    await waitFor(() => {
      expect(createMock).toHaveBeenCalled();
    });
    const 参数 = createMock.mock.calls[0];
    expect(参数[2]).toEqual({
      persona_release_id: null,
      knowledge_scope: [],
      memory_scope: [],
      model_profile_id: null,
    });
  });
});
