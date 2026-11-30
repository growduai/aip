import { useCallback, useEffect, useState } from 'react';

import {
  approveProposal,
  checkDrift,
  correctCategory,
  createProposal,
  fetchOverview,
  generateProposal,
  listFeedbacks,
  listProposals,
  publishProposal,
  publishSkillProposal,
  submitEvaluation,
  type ChangeProposal,
  type DriftReport,
  type FeedbackCategory,
  type FeedbackEvent,
  type GovernanceOverview,
  type ProposalOperation,
  type ProposalStatus,
} from '../../services/evolution';

/** 提案状态标签（`ui.md` §4.7.2）。 */
const STATUS_LABELS: Record<ProposalStatus, string> = {
  draft: '草稿',
  pending_approval: '待评测',
  approved: '已批准',
  rejected: '已驳回',
  published: '已发布',
  rolled_back: '已回滚',
};

/** 反馈分类标签（`ui.md` §4.7.4）。 */
const CATEGORY_LABELS: Record<FeedbackCategory, string> = {
  fact: '事实',
  technical: '技术',
  retrieval: '检索',
  tone: '语气',
  stance: '立场',
  taste: '审美',
  structural: '结构',
  compliance: '合规',
  session_preference: '会话临时',
};

/** 变更方式标签。 */
const OPERATION_LABELS: Record<ProposalOperation, string> = {
  set: '整体替换',
  append: '追加一项',
  remove: '去掉一项',
};

/** 漂移档位标签（`ui.md` §4.7.6）。 */
const TIER_LABELS: Record<DriftReport['tier'], string> = {
  normal: '正常',
  watch: '关注',
  out_of_bounds: '越界',
};

/** 可以新建提案的字段。 */
const TARGETS = [
  'tone.preferences',
  'tone.style',
  'tone.forbidden_phrases',
  'identity.audience',
  'stance.values',
  'stance.principles',
  'taste.aesthetic',
];

/**
 * 人格进化页面。
 *
 * 布局依据 `ui.md` §4.7.2：评测概览、漂移检查与变更提案三个区域，
 * 反馈单列一块——反馈是提案的来源，纠正分类也在这里
 * （`ui.md` §4.7.4）。
 */
export function EvolutionPage() {
  const [overview, setOverview] = useState<GovernanceOverview | null>(null);
  const [proposals, setProposals] = useState<ChangeProposal[]>([]);
  const [feedbacks, setFeedbacks] = useState<FeedbackEvent[]>([]);
  const [drift, setDrift] = useState<DriftReport | null>(null);
  const [message, setMessage] = useState('');
  const [approver, setApprover] = useState('human:owner');
  const [target, setTarget] = useState(TARGETS[0]);
  const [operation, setOperation] = useState<ProposalOperation>('append');
  const [value, setValue] = useState('');
  const [rationale, setRationale] = useState('');

  const 载入 = useCallback(async () => {
    try {
      const [概览, 提案列表, 反馈列表, 漂移结论] = await Promise.all([
        fetchOverview(),
        listProposals(),
        listFeedbacks(),
        checkDrift(),
      ]);
      setOverview(概览);
      setProposals(提案列表);
      setFeedbacks(反馈列表);
      setDrift(漂移结论);
    } catch (error: unknown) {
      setMessage(`读取治理数据失败：${error instanceof Error ? error.message : String(error)}`);
    }
  }, []);

  useEffect(() => {
    void 载入();
  }, [载入]);

  const 做 = async (动作: () => Promise<unknown>, 成功: string) => {
    try {
      await 动作();
      setMessage(成功);
      await 载入();
    } catch (error: unknown) {
      setMessage(`操作失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  const 提交评测 = (proposalId: string) =>
    void 做(
      () => submitEvaluation(proposalId),
      '已提交评测，门禁结论见下。',
    );

  const 审批 = (proposalId: string) =>
    void 做(() => approveProposal(proposalId, approver), '已批准。');

  // 技能提案与人格提案走**不同的发布路**：人格那套评的是人格四资产，
  // 技能这套评的是工作流本身。
  const 发布 = (proposalId: string, scope: string) =>
    void 做(
      () =>
        scope === 'skill'
          ? publishSkillProposal(proposalId)
          : publishProposal(proposalId),
      '已发布新版本。',
    );

  const 生成提案 = (eventId: string) =>
    void 做(() => generateProposal(eventId, '来自反馈的改进建议'), '已从反馈生成提案。');

  const 纠正分类 = (eventId: string, category: FeedbackCategory) =>
    void 做(
      () => correctCategory(eventId, category, approver),
      '分类已纠正。',
    );

  const 新建提案 = () =>
    void 做(
      () => createProposal(target, operation, value, rationale),
      '提案已建立。',
    );

  const 通过率 = overview?.evaluation_pass_rate ?? null;

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">人格治理闭环</h1>
        <p className="page-description">查看人格评测、漂移检查结果与变更提案。</p>
      </header>

      {message !== '' ? <p className="evolution-notice">{message}</p> : null}

      <div className="page-layout page-layout-evolution">
        <section className="page-region" aria-label="评测概览">
          <h2 className="page-region-title">人格质量趋势</h2>
          <p className="evolution-metric">
            评测通过率：
            {通过率 === null ? '暂无评测' : `${Math.round(通过率 * 100)}%`}
          </p>
          <p className="evolution-metric">
            当前发布状态：{overview?.current_release ?? '尚未发布'}
          </p>
          <p className="evolution-metric">
            待评测提案 {overview?.pending_evaluation_proposals ?? 0} 条 ·
            待审批提案 {overview?.pending_approval_proposals ?? 0} 条
          </p>
          <ul className="evolution-trend">
            {(overview?.evaluation_trend ?? []).map((值, 下标) => (
              <li
                key={`${下标}-${值}`}
                className="evolution-trend-item"
                data-passed={值 >= 1 ? 'yes' : 'no'}
                aria-label={`第 ${下标 + 1} 次评测${值 >= 1 ? '通过' : '未通过'}`}
              />
            ))}
          </ul>
        </section>

        <section className="page-region" aria-label="漂移检查">
          <h2 className="page-region-title">漂移检查</h2>
          {drift === null ? (
            <p className="evolution-metric">暂无漂移结论</p>
          ) : (
            <>
              <p className="evolution-tier" data-tier={drift.tier}>
                档位：{TIER_LABELS[drift.tier]}
              </p>
              {drift.blocks_auto_publish ? (
                <p className="evolution-metric">越界会阻断自动发布。</p>
              ) : null}
              <ul className="evolution-drift-details">
                {drift.details.map((说明) => (
                  <li key={说明}>{说明}</li>
                ))}
              </ul>
            </>
          )}
        </section>

        <section className="page-region" aria-label="变更提案">
          <h2 className="page-region-title">变更提案</h2>
          <ul className="evolution-proposals">
            {proposals.map((proposal) => (
              <li key={proposal.proposal_id} className="evolution-proposal">
                <p className="evolution-proposal-title">{proposal.target}</p>
                <p className="evolution-proposal-value">{proposal.value ?? ''}</p>
                <p className="evolution-proposal-status">
                  状态：{STATUS_LABELS[proposal.status]}
                </p>
                <div className="evolution-proposal-actions">
                  {proposal.status === 'draft' ? (
                    <button
                      type="button"
                      onClick={() => 提交评测(proposal.proposal_id)}
                    >
                      提交评测
                    </button>
                  ) : null}
                  {proposal.status === 'pending_approval' ? (
                    <button type="button" onClick={() => 审批(proposal.proposal_id)}>
                      批准
                    </button>
                  ) : null}
                  {proposal.status === 'approved' ? (
                    <button type="button" onClick={() => 发布(proposal.proposal_id, proposal.scope)}>
                      发布
                    </button>
                  ) : null}
                </div>
              </li>
            ))}
          </ul>

          <div className="evolution-new-proposal">
            <h3 className="evolution-form-title">新建提案</h3>
            <label className="evolution-form-row">
              改哪一项
              <select value={target} onChange={(event) => setTarget(event.target.value)}>
                {TARGETS.map((item) => (
                  <option key={item} value={item}>
                    {item}
                  </option>
                ))}
              </select>
            </label>
            <label className="evolution-form-row">
              怎么改
              <select
                value={operation}
                onChange={(event) => setOperation(event.target.value as ProposalOperation)}
              >
                {Object.entries(OPERATION_LABELS).map(([key, label]) => (
                  <option key={key} value={key}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="evolution-form-row">
              改成什么
              <input value={value} onChange={(event) => setValue(event.target.value)} />
            </label>
            <label className="evolution-form-row">
              为什么改
              <input value={rationale} onChange={(event) => setRationale(event.target.value)} />
            </label>
            <label className="evolution-form-row">
              审批人
              <input value={approver} onChange={(event) => setApprover(event.target.value)} />
            </label>
            <button type="button" onClick={新建提案}>
              新建提案
            </button>
          </div>
        </section>

        <section className="page-region evolution-feedback" aria-label="反馈">
          <h2 className="page-region-title">反馈</h2>
          <ul className="evolution-feedbacks">
            {feedbacks.map((feedback) => (
              <li key={feedback.event_id} className="evolution-feedback-item">
                <p className="evolution-feedback-text">{feedback.edits ?? ''}</p>
                <label className="evolution-form-row">
                  分类
                  <select
                    value={feedback.category}
                    onChange={(event) =>
                      纠正分类(
                        feedback.event_id,
                        event.target.value as FeedbackCategory,
                      )
                    }
                  >
                    {Object.entries(CATEGORY_LABELS).map(([key, label]) => (
                      <option key={key} value={key}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                <button type="button" onClick={() => 生成提案(feedback.event_id)}>
                  生成提案
                </button>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}
