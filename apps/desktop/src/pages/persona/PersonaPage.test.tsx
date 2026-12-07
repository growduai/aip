import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  comparePersonaVersions,
  fetchPersona,
  fetchPersonaVersions,
  publishPersona,
  rollbackPersona,
  savePersonaDraft,
  type PersonaContract,
  type PersonaDetail,
  type PersonaVersion,
} from '../../services/persona';
import { PersonaPage } from './PersonaPage';

vi.mock('../../services/persona', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/persona')>();
  return {
    ...actual,
    fetchPersona: vi.fn(),
    fetchPersonaVersions: vi.fn(),
    savePersonaDraft: vi.fn(),
    publishPersona: vi.fn(),
    rollbackPersona: vi.fn(),
    comparePersonaVersions: vi.fn(),
  };
});

const fetchPersonaMock = vi.mocked(fetchPersona);
const fetchVersionsMock = vi.mocked(fetchPersonaVersions);
const saveDraftMock = vi.mocked(savePersonaDraft);
const publishMock = vi.mocked(publishPersona);
const rollbackMock = vi.mocked(rollbackPersona);
const compareMock = vi.mocked(comparePersonaVersions);

function 契约(): PersonaContract {
  return {
    schema_version: '1.0',
    person_id: 'v-people-growdu',
    identity: {
      display_name: 'Growdu',
      positioning: '技术型数字人',
      background: '长期从事数据库内核研究',
      audience: ['数据库工程师'],
      redlines: ['不编造技术事实'],
    },
    tone: {
      language: 'zh-CN',
      style: ['准确'],
      preferences: ['先给结论，再解释机制'],
      forbidden_phrases: ['未经证实的绝对化宣传'],
      vocabulary: {},
      output_format: 'markdown',
    },
    stance: {
      traits: ['严谨'],
      temperament: ['冷静'],
      values: ['先保真，再润色'],
      principles: ['区分事实、推断和观点'],
      decision_rules: ['证据不足时明确表达不确定性'],
      allowed_behaviors: ['解释技术机制'],
      forbidden_behaviors: ['代替用户作决策承诺'],
      uncertainty_policy: '明确说明不确定的部分',
      safety_constraints: ['不输出可被直接利用的漏洞细节'],
    },
    taste: {
      topics: ['数据库内核'],
      formats: ['技术文章'],
      aesthetic: ['结构清晰'],
      preferred_models: ['claude-sonnet'],
      preferred_tools: ['ripgrep'],
      modality_preferences: {},
    },
  };
}

function 详情(): PersonaDetail {
  return {
    release_id: 'rel-001',
    active_release_id: 'rel-001',
    previous_release_id: 'rel-000',
    status: 'released',
    asset_versions: { identity: 1, tone: 2, stance: 1, taste: 3 },
    contract: 契约(),
    redlines: ['不编造技术事实'],
    anchor: null,
  };
}

function 版本(id: string, status: PersonaVersion['status']): PersonaVersion {
  return {
    release_id: id,
    person_id: 'v-people-growdu',
    status,
    previous_release_id: null,
    anchor_snapshot: null,
    evaluation_id: status === 'released' ? 'eval-001' : null,
    approved_by: status === 'released' ? 'human:owner' : null,
    created_at: '2026-11-27T00:00:00Z',
    published_at: status === 'released' ? '2026-11-27T00:00:00Z' : null,
    items: [
      { asset_kind: 'identity', asset_id: `p:identity:1`, asset_version: 1, checksum: 'c1' },
      { asset_kind: 'tone', asset_id: `p:tone:2`, asset_version: 2, checksum: 'c2' },
      { asset_kind: 'stance', asset_id: `p:stance:1`, asset_version: 1, checksum: 'c3' },
      { asset_kind: 'taste', asset_id: `p:taste:3`, asset_version: 3, checksum: 'c4' },
    ],
  };
}

describe('人格页面', () => {
  beforeEach(() => {
    fetchPersonaMock.mockResolvedValue(详情());
    fetchVersionsMock.mockResolvedValue([版本('rel-001', 'released'), 版本('rel-draft', 'draft')]);
    saveDraftMock.mockResolvedValue(版本('rel-draft', 'draft'));
    publishMock.mockResolvedValue(版本('rel-002', 'released'));
    rollbackMock.mockResolvedValue(版本('rel-003', 'released'));
    compareMock.mockResolvedValue([]);
  });

  it('渲染四个资产页签', async () => {
    render(<PersonaPage />);

    const tabs = await screen.findAllByRole('tab');
    // 页签上带着这一类资产自己的版本号——四类资产独立版本化
    // （`docs/ui.md` §4.3.2）。
    expect(tabs.map((tab) => tab.textContent)).toEqual([
      '身份 v1',
      '语气 v2',
      '立场 v1',
      '审美 v3',
    ]);
  });

  it('切换页签显示对应字段', async () => {
    const user = userEvent.setup();
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    expect(screen.getByLabelText('角色定位')).toHaveValue('技术型数字人');

    await user.click(screen.getByRole('tab', { name: /^语气/ }));
    expect(screen.getByLabelText('语言')).toHaveValue('zh-CN');
    expect(screen.queryByLabelText('角色定位')).toBeNull();
  });

  it('每个编辑项都标出变更等级', async () => {
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    // 身份的五项字段同属 L0，因此这里断言「每一项都标了等级」。
    expect(screen.getAllByText('L0 · 禁止自动修改')).toHaveLength(5);

    await userEvent.setup().click(screen.getByRole('tab', { name: /^语气/ }));
    expect(screen.getAllByText('L3 · 低风险可自动发布')).toHaveLength(6);
  });

  it('预览区显示名称与当前人格版本', async () => {
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getByText('Growdu')).toBeInTheDocument();
    });
    // 版本号在预览区与版本记录里都会出现。
    expect(screen.getAllByText('rel-001').length).toBeGreaterThan(0);
  });

  it('回滚目标显示上一生效版本而不是当前版本', async () => {
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getByText('Growdu')).toBeInTheDocument();
    });

    // 「当前人格版本」是 rel-001，「回滚目标」是上一版 rel-000——
    // 两个标题不能指向同一个值（docs/kernel.md §7.3）。
    const 回滚目标 = screen.getByText('回滚目标').nextElementSibling;
    expect(回滚目标?.textContent).toBe('rel-000');
    expect(回滚目标?.textContent).not.toBe('rel-001');
  });

  it('没有上一版时回滚目标说没有', async () => {
    fetchPersonaMock.mockResolvedValue({ ...详情(), previous_release_id: null });
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getByText('Growdu')).toBeInTheDocument();
    });

    const 回滚目标 = screen.getByText('回滚目标').nextElementSibling;
    expect(回滚目标?.textContent).toBe('没有上一版');
  });

  it('保存草稿不影响当前发布版本', async () => {
    const user = userEvent.setup();
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.click(screen.getByRole('button', { name: '保存草稿' }));

    await waitFor(() => {
      expect(saveDraftMock).toHaveBeenCalledTimes(1);
    });
    // 保存之后要说清楚哪几类资产升了版本，而不是只说一句「已保存」。
    expect(screen.getByText(/草稿已保存/)).toBeInTheDocument();
    expect(screen.getByText(/当前发布版本未受影响/)).toBeInTheDocument();
  });

  it('保存后说清楚哪一类资产升了版本', async () => {
    // 四类资产独立版本化：语气升到第 3 版，其余三类版本号不动。
    // 界面上要照实说，不能笼统地说一句「已保存」。
    const user = userEvent.setup();
    saveDraftMock.mockResolvedValue({
      ...版本('rel-draft', 'draft'),
      items: [
        { asset_kind: 'identity', asset_id: 'p:identity:1', asset_version: 1, checksum: 'c1' },
        { asset_kind: 'tone', asset_id: 'p:tone:3', asset_version: 3, checksum: 'c2' },
        { asset_kind: 'stance', asset_id: 'p:stance:1', asset_version: 1, checksum: 'c3' },
        { asset_kind: 'taste', asset_id: 'p:taste:3', asset_version: 3, checksum: 'c4' },
      ],
    });
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.click(screen.getByRole('button', { name: '保存草稿' }));

    await waitFor(() => {
      expect(screen.getByText(/语气升到 v3/)).toBeInTheDocument();
    });
    expect(screen.getByText(/其余3类资产的版本号没动/)).toBeInTheDocument();
  });

  it('内容没变时说明版本号没动', async () => {
    const user = userEvent.setup();
    saveDraftMock.mockResolvedValue(版本('rel-draft', 'draft'));
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.click(screen.getByRole('button', { name: '保存草稿' }));

    await waitFor(() => {
      expect(screen.getByText(/四类资产的版本号都没动/)).toBeInTheDocument();
    });
  });

  it('版本记录列出这一版引用的各类资产版本', async () => {
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getAllByText(/资产版本：/).length).toBeGreaterThan(0);
    });
    expect(screen.getAllByText(/身份 v1、语气 v2、立场 v1、审美 v3/).length).toBeGreaterThan(0);
  });

  it('有草稿时当前人格版本仍说生效版本', async () => {
    // 草稿不是生效版本：「当前人格版本」那一栏说的必须是发布版，
    // 草稿另起一行说清楚正在编辑的是哪一版。
    fetchPersonaMock.mockResolvedValue({
      ...详情(),
      release_id: 'rel-draft',
      status: 'draft',
      asset_versions: { identity: 1, tone: 3, stance: 1, taste: 3 },
    });
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getByText('Growdu')).toBeInTheDocument();
    });

    const 当前版本 = screen.getByText('当前人格版本').nextElementSibling;
    expect(当前版本?.textContent).toBe('rel-001');

    const 草稿 = screen.getByText('正在编辑的草稿').nextElementSibling;
    expect(草稿?.textContent).toBe('rel-draft');
  });

  it('发布必须记录审批人与评测记录', async () => {
    const user = userEvent.setup();
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.click(screen.getByRole('button', { name: '发布新版本' }));

    expect(publishMock).not.toHaveBeenCalled();
    expect(screen.getByText('发布必须记录审批人与评测记录')).toBeInTheDocument();
  });

  it('填好审批人与评测记录后可以发布', async () => {
    const user = userEvent.setup();
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.type(screen.getByLabelText('审批人'), 'human:owner');
    await user.type(screen.getByLabelText('评测记录'), 'eval-002');
    await user.click(screen.getByRole('button', { name: '发布新版本' }));

    await waitFor(() => {
      expect(publishMock).toHaveBeenCalledWith('rel-draft', 'human:owner', 'eval-002');
    });
  });

  it('版本记录列出历史版本与状态', async () => {
    render(<PersonaPage />);

    await waitFor(() => {
      expect(screen.getByText('rel-draft')).toBeInTheDocument();
    });
    expect(screen.getByText('草稿')).toBeInTheDocument();
    expect(screen.getByText('已发布')).toBeInTheDocument();
  });

  it('版本记录带审批人与评测记录', async () => {
    fetchVersionsMock.mockResolvedValue([
      { ...版本('rel-001', 'released'), approved_by: 'human:owner', evaluation_id: 'eval-001' },
    ]);

    render(<PersonaPage />);

    // 「查看版本变更记录」要看得见谁批的、凭哪次评测（docs/ui.md §4.3.4）。
    expect(await screen.findByText(/审批人：human:owner/)).toBeInTheDocument();
    expect(screen.getByText(/评测记录：eval-001/)).toBeInTheDocument();
  });

  it('可以回滚到历史版本', async () => {
    const user = userEvent.setup();
    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    await user.type(screen.getByLabelText('审批人'), 'human:owner');
    await user.type(screen.getByLabelText('评测记录'), 'eval-003');

    const rollbackButton = await screen.findByRole('button', { name: '回滚到此版本' });
    await user.click(rollbackButton);

    await waitFor(() => {
      expect(rollbackMock).toHaveBeenCalledWith('rel-001', 'human:owner', 'eval-003');
    });
  });

  it('比较版本后展示差异字段', async () => {
    const user = userEvent.setup();
    compareMock.mockResolvedValue([
      { field: 'taste_topics', left: '["数据库内核"]', right: '["数据库内核","分布式系统"]' },
    ]);

    render(<PersonaPage />);

    await screen.findByRole('tab', { name: /^身份/ });
    const compareButtons = await screen.findAllByRole('button', { name: '与当前版本比较' });
    await user.click(compareButtons[0]);

    await waitFor(() => {
      expect(screen.getByText('taste_topics')).toBeInTheDocument();
    });
  });
});
