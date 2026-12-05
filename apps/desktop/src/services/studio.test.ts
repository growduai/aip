import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/studio.json';
import {
  createStudioTask,
  exportArtifact,
  expressMultimodal,
  fetchArtifact,
  fetchArtifacts,
  fetchProvenance,
  listIdentityAssets,
  readArtifactContent,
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

  it('建任务时把执行上下文选项一起传过去', async () => {
    invokeMock.mockResolvedValue({});
    const options = {
      persona_release_id: 'rel-001',
      knowledge_scope: ['技术'],
      memory_scope: ['experience' as const],
      model_profile_id: null,
    };

    await createStudioTask('article', '写一篇技术文章', options);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.createTask, {
      taskType: 'article',
      input: '写一篇技术文章',
      options,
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

  it('一次多模态表达把要求、模态与范围一起传过去', async () => {
    invokeMock.mockResolvedValue({
      content_ir_id: 'ir-1',
      content_ir_path: '/tmp/vpeople/data/assets/content-ir/ir-1.json',
      artifacts: [],
    });

    await expressMultimodal('写一篇讲逻辑解码的文章', ['text', 'image'], ['internal']);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.expressMultimodal, {
      input: '写一篇讲逻辑解码的文章',
      modalities: ['text', 'image'],
      scopes: ['internal'],
    });
  });

  it('一次多模态表达把共享的内容中间层与产物带回来', async () => {
    invokeMock.mockResolvedValue({
      content_ir_id: 'ir-1',
      content_ir_path: '/tmp/vpeople/data/assets/content-ir/ir-1.json',
      artifacts: [
        {
          artifact_id: 'art-text',
          person_id: 'v-people-growdu',
          task_id: null,
          modality: 'text',
          title: '逻辑解码',
          path: '/tmp/vpeople/data/assets/artifacts/art-text.txt',
          sha256: 'a'.repeat(64),
          size_bytes: 128,
          mime_type: 'text/plain',
          content_ir_id: 'ir-1',
          created_at: '2026-01-01T00:00:02Z',
          updated_at: '2026-01-01T00:00:02Z',
        },
      ],
    });

    const 结局 = await expressMultimodal('写一篇讲逻辑解码的文章', ['text'], []);

    expect(结局.content_ir_id).toBe('ir-1');
    expect(结局.artifacts).toHaveLength(1);
    expect(结局.artifacts[0].modality).toBe('text');
    expect(结局.artifacts[0].content_ir_id).toBe('ir-1');
  });

  it('列身份资产用契约里的命令名', async () => {
    invokeMock.mockResolvedValue([]);

    await listIdentityAssets();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listIdentityAssets);
  });

  it('身份资产原样带回授权信息', async () => {
    const 资产 = {
      asset_id: 'voice-1',
      kind: 'voice',
      version: 2,
      checksum: 'b'.repeat(64),
      params: {
        kind: 'voice',
        voice_id: 'Chinese (Mandarin)_Radio_Host',
        pitch: -2,
        speed: 1,
        emotion: '平静',
        base_frequency: 132.5,
        speech_rate: 4.8,
        timbre: '沉稳',
      },
      license: {
        owner: 'growdu',
        proof_ref: 'contract-2026-01',
        valid_from: '2026-01-01T00:00:00Z',
        valid_until: '2027-01-01T00:00:00Z',
        allowed_modalities: ['audio', 'video'],
        forbidden_scopes: ['external'],
      },
      created_at: '2026-01-01T00:00:00Z',
    };
    invokeMock.mockResolvedValue([资产]);

    expect(await listIdentityAssets()).toEqual([资产]);
  });

  it('读产物内容用驼峰传产物标识', async () => {
    invokeMock.mockResolvedValue({
      artifact_id: 'art-1',
      modality: 'text',
      mime_type: 'text/markdown',
      path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
      size_bytes: 12,
      text: '正文',
      data_base64: null,
    });

    const 内容 = await readArtifactContent('art-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.readArtifactContent, {
      artifactId: 'art-1',
    });
    expect(内容.text).toBe('正文');
    expect(内容.data_base64).toBeNull();
  });

  it('导出产物用驼峰传产物标识并把导出路径带回来', async () => {
    invokeMock.mockResolvedValue('/tmp/vpeople/data/exports/art-1-art-1.txt');

    const 路径 = await exportArtifact('art-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.exportArtifact, {
      artifactId: 'art-1',
    });
    expect(路径).toBe('/tmp/vpeople/data/exports/art-1-art-1.txt');
  });

  it('读产物详情用驼峰传产物标识', async () => {
    invokeMock.mockResolvedValue({
      artifact: {
        artifact_id: 'art-1',
        person_id: 'v-people-growdu',
        task_id: 't-1',
        modality: 'text',
        title: '逻辑解码',
        path: '/tmp/vpeople/data/assets/artifacts/art-1.txt',
        sha256: 'a'.repeat(64),
        size_bytes: 128,
        mime_type: 'text/plain',
        content_ir_id: null,
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z',
      },
      provenance: null,
      content: {
        mime_type: 'text/plain',
        size_bytes: 128,
        sha256: 'a'.repeat(64),
        file_exists: true,
        text_preview: '正文开头',
      },
    });

    const 详情 = await fetchArtifact('art-1');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.getArtifact, {
      artifactId: 'art-1',
    });
    expect(详情.artifact.artifact_id).toBe('art-1');
    expect(详情.content.file_exists).toBe(true);
    expect(详情.content.text_preview).toBe('正文开头');
    expect(详情.provenance).toBeNull();
  });
});
