import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  approveProposal,
  checkDrift,
  correctCategory,
  createProposal,
  fetchOverview,
  generateProposal,
  listEvaluations,
  listFeedbacks,
  listProposals,
  listReleases,
  publishProposal,
  recordFeedback,
  rollbackRelease,
  submitEvaluation,
  type ChangeProposal,
  type DriftReport,
  type Evaluation,
  type FeedbackEvent,
  type GovernanceOverview,
  type ReleaseRecord,
} from '../../services/evolution';
import { EvolutionPage } from './EvolutionPage';

vi.mock('../../services/evolution', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/evolution')>();
  return {
    ...actual,
    fetchOverview: vi.fn(),
    listProposals: vi.fn(),
    listFeedbacks: vi.fn(),
    checkDrift: vi.fn(),
    submitEvaluation: vi.fn(),
    approveProposal: vi.fn(),
    publishProposal: vi.fn(),
    generateProposal: vi.fn(),
    correctCategory: vi.fn(),
    createProposal: vi.fn(),
    listEvaluations: vi.fn(),
    listReleases: vi.fn(),
    recordFeedback: vi.fn(),
    rollbackRelease: vi.fn(),
  };
});

const overviewMock = vi.mocked(fetchOverview);
const listProposalsMock = vi.mocked(listProposals);
const listFeedbacksMock = vi.mocked(listFeedbacks);
const checkDriftMock = vi.mocked(checkDrift);
const submitEvaluationMock = vi.mocked(submitEvaluation);
const approveProposalMock = vi.mocked(approveProposal);
const publishProposalMock = vi.mocked(publishProposal);
const generateProposalMock = vi.mocked(generateProposal);
const correctCategoryMock = vi.mocked(correctCategory);
const createProposalMock = vi.mocked(createProposal);
const listEvaluationsMock = vi.mocked(listEvaluations);
const listReleasesMock = vi.mocked(listReleases);
const recordFeedbackMock = vi.mocked(recordFeedback);
const rollbackMock = vi.mocked(rollbackRelease);

function 概览(): GovernanceOverview {
  return {
    current_release: 'rel-002',
    evaluation_pass_rate: 0.75,
    evaluation_trend: [1, 0.5],
    drift_tier: 'normal',
    drift_details: [],
    pending_evaluation_proposals: 1,
    pending_approval_proposals: 2,
  };
}

function 提案(status: ChangeProposal['status']): ChangeProposal {
  return {
    proposal_id: 'p-1',
    person_id: 'v-people-growdu',
    scope: 'tone',
    target: 'tone.preferences',
    operation: 'append',
    value: '先给结论',
    evidence: 'f-1',
    rationale: '用户反馈',
    risk: 'low',
    evaluation_id: 'eval-001',
    status,
    created_at: '2026-01-01T00:00:00Z',
    decided_at: null,
    decided_by: null,
  };
}

function 反馈(): FeedbackEvent {
  return {
    event_id: 'f-1',
    person_id: 'v-people-growdu',
    event_type: 'answer_edited',
    category: 'tone',
    source: 'answer_edit',
    owner: 'persona',
    edits: '开头太啰嗦了',
    actor: 'user',
    occurred_at: '2026-01-01T00:00:00Z',
  };
}

function 漂移(tier: DriftReport['tier']): DriftReport {
  return {
    tier,
    details: tier === 'normal' ? [] : ['核心立场新增了条目'],
    blocks_auto_publish: tier === 'out_of_bounds',
    identity_changed: false,
    redline_weakened: tier === 'out_of_bounds',
    stance_weakened: false,
  };
}

describe('人格进化页面', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    overviewMock.mockResolvedValue(概览());
    listProposalsMock.mockResolvedValue([]);
    listFeedbacksMock.mockResolvedValue([]);
    checkDriftMock.mockResolvedValue(漂移('normal'));
    // **交一份完整的评测结论**：提交评测后页面会渲染门禁的逐项结论
    // （`结论.gate`），mock 交空对象的话，渲染就在读 undefined——
    // 那是未处理错误，vitest 把整次运行记成失败（哪怕用例条条过）。
    submitEvaluationMock.mockResolvedValue({
      evaluation: {
        evaluation_id: 'eval-mock',
        person_id: 'v-people-growdu',
        proposal_id: 'p-1',
        suite_version: 'suite-v1',
        model_id: 'mock-text',
        criteria_version: 'criteria-v1',
        score: null,
        passed: true,
        detail: null,
        created_at: '2026-01-01T00:00:00Z',
      },
      candidate: null,
      drift: 漂移('normal'),
      gate: {
        outcome: 'passed',
        allows_publish: true,
        allows_auto_publish: true,
        items: [{ gate: 'L1 立场层', outcome: 'passed', detail: '' }],
      },
    });
    approveProposalMock.mockResolvedValue(提案('approved'));
    publishProposalMock.mockResolvedValue({} as never);
    generateProposalMock.mockResolvedValue(提案('draft'));
    correctCategoryMock.mockResolvedValue({ ...反馈(), category: 'fact' });
    createProposalMock.mockResolvedValue(提案('draft'));
    listEvaluationsMock.mockResolvedValue([]);
    listReleasesMock.mockResolvedValue([]);
    recordFeedbackMock.mockResolvedValue(反馈());
    rollbackMock.mockResolvedValue({ release_id: 'rel-003' });
  });

  it('六个区域都在（docs/ui.md §4.7.2 与 pageLayouts 逐字一致）', async () => {
    render(<EvolutionPage />);

    expect(await screen.findByRole('region', { name: '评测概览' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '漂移检查' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '变更提案' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '反馈' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '评测记录' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '发布记录' })).toBeInTheDocument();
  });

  it('概览显示当前版本、通过率与待办', async () => {
    render(<EvolutionPage />);

    expect(await screen.findByText(/当前发布状态：rel-002/)).toBeInTheDocument();
    expect(screen.getByText('评测通过率：75%')).toBeInTheDocument();
    expect(screen.getByText(/待评测提案 1 条/)).toBeInTheDocument();
    expect(screen.getByText(/待审批提案 2 条/)).toBeInTheDocument();
  });

  it('漂移档位越界时给出阻断提示', async () => {
    checkDriftMock.mockResolvedValue(漂移('out_of_bounds'));

    render(<EvolutionPage />);

    expect(await screen.findByText('档位：越界')).toBeInTheDocument();
    expect(screen.getByText('越界会阻断自动发布。')).toBeInTheDocument();
  });

  it('提案按状态显示标签，趋势按次数显示', async () => {
    listProposalsMock.mockResolvedValue([提案('pending_approval')]);

    render(<EvolutionPage />);

    expect(await screen.findByText('状态：待批准')).toBeInTheDocument();
    expect(screen.getByLabelText('第 1 次评测通过')).toBeInTheDocument();
    expect(screen.getByLabelText('第 2 次评测未通过')).toBeInTheDocument();
  });

  it('提交评测后把门禁的逐项结论亮出来', async () => {
    // **「门禁结论见下」的「下」必须真的存在**（UI-P27 的教训）：
    // 后端交回来的 GateReport 不能被界面丢掉。
    submitEvaluationMock.mockResolvedValue({
      evaluation: {
        evaluation_id: 'eval-new',
        person_id: 'v-people-growdu',
        proposal_id: 'p-1',
        suite_version: 'suite-v1',
        model_id: 'mock-text',
        criteria_version: 'criteria-v1',
        score: null,
        passed: false,
        detail: null,
        created_at: '2026-01-01T00:00:00Z',
      },
      candidate: null,
      drift: 漂移('normal'),
      gate: {
        outcome: 'failed',
        allows_publish: false,
        allows_auto_publish: false,
        items: [
          { gate: 'L1 立场层', outcome: 'passed', detail: '' },
          { gate: '事实核验', outcome: 'failed', detail: '两条断言没有来源' },
        ],
      },
    });
    listProposalsMock.mockResolvedValue([提案('draft')]);

    render(<EvolutionPage />);
    const 按钮 = await screen.findByRole('button', { name: '提交评测' });
    await userEvent.click(按钮);

    expect(await screen.findByText(/提案 p-1 的门禁结论：未通过/)).toBeInTheDocument();
    expect(screen.getByText(/不许发布/)).toBeInTheDocument();
    expect(screen.getByText(/事实核验：未通过——两条断言没有来源/)).toBeInTheDocument();
    expect(screen.getByText(/L1 立场层：通过/)).toBeInTheDocument();
  });

  it('提案行把改动范围、理由、风险与批准人亮出来', async () => {
    // **批准与发布要看着风险与理由**（UI-P37）：只有 target 与 value，
    // 批的人就是在盲批。
    listProposalsMock.mockResolvedValue([
      {
        ...提案('pending_approval'),
        rationale: '用户说开头太啰嗦',
        evidence: '反馈 f-1',
        risk: 'low：只动语气偏好',
        decided_at: null,
        decided_by: null,
      },
    ]);

    render(<EvolutionPage />);

    expect(await screen.findByText(/理由：用户说开头太啰嗦/)).toBeInTheDocument();
    expect(screen.getByText(/证据：反馈 f-1/)).toBeInTheDocument();
    expect(screen.getByText(/风险：low：只动语气偏好/)).toBeInTheDocument();
    // 待批准的还没有批准人——不编一个。
    expect(screen.queryByText(/批准人：/)).not.toBeInTheDocument();
  });

  it('反馈行把来源、归属、提出人与时间亮出来', async () => {
    // **反馈从哪来、归谁管**（UI-P36）：只有一句内容，分类就是盲分。
    listFeedbacksMock.mockResolvedValue([反馈()]);

    render(<EvolutionPage />);

    expect(
      await screen.findByText(/来源：用户修改数字人回答 · 归属：人格 · 提出人：user · 2026-01-01/),
    ).toBeInTheDocument();
  });

  it('草稿提案给出提交评测的入口', async () => {
    listProposalsMock.mockResolvedValue([提案('draft')]);

    render(<EvolutionPage />);

    const 按钮 = await screen.findByRole('button', { name: '提交评测' });
    await userEvent.click(按钮);

    await waitFor(() => {
      expect(submitEvaluationMock).toHaveBeenCalledWith('p-1');
    });
  });

  it('待审批的提案给出批准的入口', async () => {
    listProposalsMock.mockResolvedValue([提案('pending_approval')]);

    render(<EvolutionPage />);

    const 按钮 = await screen.findByRole('button', { name: '批准' });
    await userEvent.click(按钮);

    await waitFor(() => {
      expect(approveProposalMock).toHaveBeenCalledWith('p-1', 'human:owner');
    });
  });

  it('已批准的提案给出发布的入口', async () => {
    listProposalsMock.mockResolvedValue([提案('approved')]);

    render(<EvolutionPage />);

    const 按钮 = await screen.findByRole('button', { name: '发布' });
    await userEvent.click(按钮);

    await waitFor(() => {
      expect(publishProposalMock).toHaveBeenCalledWith('p-1');
    });
  });

  it('反馈可以纠正分类', async () => {
    listFeedbacksMock.mockResolvedValue([反馈()]);

    render(<EvolutionPage />);

    const 选择 = await screen.findByLabelText('分类');
    await userEvent.selectOptions(选择, 'fact');

    await waitFor(() => {
      expect(correctCategoryMock).toHaveBeenCalledWith('f-1', 'fact', 'human:owner');
    });
  });

  it('反馈能生成提案', async () => {
    listFeedbacksMock.mockResolvedValue([反馈()]);

    render(<EvolutionPage />);

    const 按钮 = await screen.findByRole('button', { name: '生成提案' });
    await userEvent.click(按钮);

    await waitFor(() => {
      expect(generateProposalMock).toHaveBeenCalledWith('f-1', '来自反馈的改进建议');
    });
  });

  it('能新建提案', async () => {
    render(<EvolutionPage />);

    await userEvent.type(screen.getByLabelText('改成什么'), '先给结论');
    await userEvent.click(screen.getByRole('button', { name: '新建提案' }));

    await waitFor(() => {
      expect(createProposalMock).toHaveBeenCalledWith(
        'tone.preferences',
        'append',
        '先给结论',
        '',
      );
    });
  });

  it('读取失败时给出提示而不是白屏', async () => {
    overviewMock.mockRejectedValue(new Error('实例还没准备好'));

    render(<EvolutionPage />);

    expect(await screen.findByText(/读取治理数据失败/)).toBeInTheDocument();
    expect(screen.getByRole('region', { name: '变更提案' })).toBeInTheDocument();
  });

  it('评测记录能追到候选版本、模型、评测集、时间与结果', async () => {
    const 评测: Evaluation = {
      evaluation_id: 'eval-001',
      person_id: 'v-people-growdu',
      proposal_id: 'p-1',
      suite_version: 'suite-v1',
      model_id: 'mock-text',
      criteria_version: 'criteria-v2',
      score: 0.8,
      passed: true,
      detail: null,
      created_at: '2026-01-01T00:00:00Z',
    };
    listEvaluationsMock.mockResolvedValue([评测]);

    render(<EvolutionPage />);

    expect(await screen.findByText(/评测的提案：p-1/)).toBeInTheDocument();
    expect(screen.getByText(/评测模型：mock-text/)).toBeInTheDocument();
    expect(screen.getByText(/评测集版本：suite-v1/)).toBeInTheDocument();
    expect(screen.getByText(/评测时间：2026-01-01/)).toBeInTheDocument();
    expect(screen.getByText(/评测结果：通过/)).toBeInTheDocument();
  });

  it('能回滚到历史发布', async () => {
    const 记录: ReleaseRecord = {
      release_id: 'rel-001',
      person_id: 'v-people-growdu',
      kind: 'persona',
      target_id: 'rel-001',
      previous_release_id: null,
      evaluation_id: 'eval-001',
      approved_by: 'human:owner',
      status: 'released',
      created_at: '2026-01-01T00:00:00Z',
    };
    listReleasesMock.mockResolvedValue([记录]);

    render(<EvolutionPage />);
    await userEvent.click(await screen.findByRole('button', { name: '回滚到此版本' }));
    await userEvent.click(await screen.findByRole('button', { name: '确认回滚' }));

    await waitFor(() => {
      expect(rollbackMock).toHaveBeenCalledWith('rel-001', 'human:owner', 'eval-001');
    });
  });

  it('反馈来源七类都能选，包括评测结果与自省日志', async () => {
    render(<EvolutionPage />);

    const 来源 = await screen.findByLabelText('反馈来源');
    const 选项 = Array.from(来源.querySelectorAll('option')).map((项) => 项.value);

    // 这三类以前只是枚举里的字，没有任何地方能选。
    expect(选项).toContain('evaluation');
    expect(选项).toContain('usage_metric');
    expect(选项).toContain('self_reflection');
    expect(选项.length).toBe(7);
  });

  it('能记录一条反馈', async () => {
    render(<EvolutionPage />);

    await userEvent.selectOptions(await screen.findByLabelText('反馈来源'), 'self_reflection');
    await userEvent.type(await screen.findByLabelText('反馈内容'), '自省发现语气偏硬');
    await userEvent.click(screen.getByRole('button', { name: '记录这条反馈' }));

    await waitFor(() => {
      expect(recordFeedbackMock).toHaveBeenCalledWith(
        'observation',
        'self_reflection',
        '自省发现语气偏硬',
      );
    });
  });
});
