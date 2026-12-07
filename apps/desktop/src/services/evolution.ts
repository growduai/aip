import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/evolution.json';

/**
 * 人格进化的前端契约。
 *
 * 字段名与后端序列化结果逐字对应——两边不能各写一套。
 * 枚举值取自 `contract/evolution.json`，与 `docs/kernel.md` §2.4.1、§2.4.2
 * 的定义一致。
 */

/** 反馈分类：归谁管。 */
export type FeedbackCategory =
  | 'fact'
  | 'technical'
  | 'retrieval'
  | 'tone'
  | 'stance'
  | 'taste'
  | 'structural'
  | 'compliance'
  | 'session_preference';

/** 反馈来源：从哪来。 */
export type FeedbackSource =
  | 'answer_edit'
  | 'answer_rating'
  | 'artifact_edit'
  | 'user_suggestion'
  | 'evaluation'
  | 'usage_metric'
  | 'self_reflection';

/** 反馈归属。 */
export type FeedbackOwner = 'knowledge' | 'persona' | 'skill_template' | 'governance' | 'session';

/** 提案状态。 */
export type ProposalStatus =
  | 'draft'
  | 'pending_approval'
  | 'approved'
  | 'rejected'
  | 'published'
  | 'rolled_back';

/** 变更方式。 */
export type ProposalOperation = 'set' | 'append' | 'remove';

/** 漂移档位。 */
export type DriftTier = 'normal' | 'watch' | 'out_of_bounds';

/** 门禁结论。 */
export type GateOutcome = 'passed' | 'failed' | 'not_applicable';

/** 一条反馈事件。 */
export interface FeedbackEvent {
  event_id: string;
  person_id: string;
  event_type: string;
  category: FeedbackCategory;
  source: FeedbackSource;
  owner: FeedbackOwner;
  edits: string | null;
  actor: string | null;
  occurred_at: string;
}

/** 一条变更提案。 */
export interface ChangeProposal {
  proposal_id: string;
  person_id: string;
  scope: string;
  target: string;
  operation: ProposalOperation;
  value: string | null;
  evidence: string | null;
  rationale: string | null;
  risk: string;
  evaluation_id: string | null;
  status: ProposalStatus;
  created_at: string;
  decided_at: string | null;
  decided_by: string | null;
}

/** 一次评测记录。 */
export interface Evaluation {
  evaluation_id: string;
  person_id: string;
  proposal_id: string | null;
  suite_version: string;
  model_id: string | null;
  criteria_version: string | null;
  score: number | null;
  passed: boolean;
  detail: string | null;
  created_at: string;
}

/** 一条发布记录。 */
export interface ReleaseRecord {
  release_id: string;
  person_id: string;
  kind: string;
  target_id: string;
  previous_release_id: string | null;
  evaluation_id: string | null;
  approved_by: string | null;
  status: string;
  created_at: string;
}

/** 一条审计记录。 */
export interface AuditEvent {
  audit_id: string;
  person_id: string | null;
  action: string;
  target: string | null;
  detail: string | null;
  actor: string | null;
  occurred_at: string;
}

/** 漂移检查结果。 */
export interface DriftReport {
  tier: DriftTier;
  details: string[];
  blocks_auto_publish: boolean;
  identity_changed: boolean;
  redline_weakened: boolean;
  stance_weakened: boolean;
}

/** 一项发布门禁的结论。 */
export interface GateItem {
  gate: string;
  outcome: GateOutcome;
  detail: string;
}

/** 发布门禁的结论。 */
export interface GateReport {
  outcome: GateOutcome;
  allows_publish: boolean;
  allows_auto_publish: boolean;
  items: GateItem[];
}

/** 一次评测的结论。 */
export interface EvaluationOutcome {
  evaluation: Evaluation;
  gate: GateReport;
  candidate: unknown;
  drift: DriftReport;
}

/** 一次发布的结论。 */
export interface ReleaseOutcome {
  record: ReleaseRecord;
  release: { release_id: string; person_id: string; status: string };
  gate: GateReport;
}

/** 人格进化页的概览。 */
export interface GovernanceOverview {
  current_release: string | null;
  evaluation_pass_rate: number | null;
  evaluation_trend: number[];
  drift_tier: DriftTier | null;
  drift_details: string[];
  pending_evaluation_proposals: number;
  pending_approval_proposals: number;
}

/** 记录一条反馈。 */
export async function recordFeedback(
  eventType: string,
  source: FeedbackSource,
  text: string,
  actor?: string,
): Promise<FeedbackEvent> {
  return await invoke<FeedbackEvent>(contract.commands.recordFeedback, {
    eventType,
    source,
    text,
    actor: actor ?? null,
  });
}

/** 对一条数字人回复提交反馈。 */
export async function submitAnswerFeedback(
  conversationId: string,
  messageId: string,
  source: FeedbackSource,
  text: string,
  actor?: string,
): Promise<FeedbackEvent> {
  return await invoke<FeedbackEvent>(contract.commands.submitAnswerFeedback, {
    conversationId,
    messageId,
    source,
    text,
    actor: actor ?? null,
  });
}

/**
 * 对一个作品提交编辑，产生一条反馈事件。
 *
 * 依据 `docs/ui.md` §5.6：作品抽屉支持「编辑并生成反馈」。
 * 编辑不改写原作品——改写后的内容作为反馈证据留着。
 */
export async function submitArtifactFeedback(
  artifactId: string,
  text: string,
  actor?: string,
): Promise<FeedbackEvent> {
  return await invoke<FeedbackEvent>(contract.commands.submitArtifactFeedback, {
    artifactId,
    text,
    actor: actor ?? null,
  });
}

/** 列出反馈。不给分类就列全部。 */
export async function listFeedbacks(
  categories?: FeedbackCategory[],
): Promise<FeedbackEvent[]> {
  return await invoke<FeedbackEvent[]>(contract.commands.listFeedbacks, {
    categories: categories ?? null,
  });
}

/** 人工纠正反馈分类。 */
export async function correctCategory(
  eventId: string,
  category: FeedbackCategory,
  actor: string,
): Promise<FeedbackEvent> {
  return await invoke<FeedbackEvent>(contract.commands.correctCategory, {
    eventId,
    category,
    actor,
  });
}

/** 从一条反馈生成变更提案。 */
export async function generateProposal(
  eventId: string,
  rationale: string,
): Promise<ChangeProposal> {
  return await invoke<ChangeProposal>(contract.commands.generateProposal, {
    eventId,
    rationale,
  });
}

/** 人工新建一条变更提案。 */
export async function createProposal(
  target: string,
  operation: ProposalOperation,
  value: string,
  rationale: string,
  evidence?: string,
): Promise<ChangeProposal> {
  return await invoke<ChangeProposal>(contract.commands.createProposal, {
    target,
    operation,
    value,
    rationale,
    evidence: evidence ?? null,
  });
}

/** 列出变更提案。不给状态就列全部。 */
export async function listProposals(statuses?: ProposalStatus[]): Promise<ChangeProposal[]> {
  return await invoke<ChangeProposal[]>(contract.commands.listProposals, {
    statuses: statuses ?? null,
  });
}

/** 提交评测：构建候选、跑评测、判门禁。 */
export async function submitEvaluation(proposalId: string): Promise<EvaluationOutcome> {
  return await invoke<EvaluationOutcome>(contract.commands.submitEvaluation, { proposalId });
}

/** 审批提案。 */
export async function approveProposal(
  proposalId: string,
  approver: string,
): Promise<ChangeProposal> {
  return await invoke<ChangeProposal>(contract.commands.approveProposal, {
    proposalId,
    approver,
  });
}

/** 发布提案。 */
export async function publishProposal(proposalId: string): Promise<ReleaseOutcome> {
  return await invoke<ReleaseOutcome>(contract.commands.publishProposal, { proposalId });
}

/** 技能发布的结论。 */
export interface SkillReleaseOutcome {
  record: ReleaseRecord;
  skill_id: string;
  skill_version_id: string;
  version: string;
}

/**
 * 从一次任务提出「这套做法可以沉淀成技能」的提案。
 *
 * 沉淀不自动入库：提案要人去进化页批准。
 */
export async function proposeSkillFromTask(taskId: string): Promise<ChangeProposal> {
  return await invoke<ChangeProposal>(contract.commands.proposeSkillFromTask, { taskId });
}

/** 发布一条技能提案。走的是技能那条路，不走人格那条。 */
export async function publishSkillProposal(
  proposalId: string,
): Promise<SkillReleaseOutcome> {
  return await invoke<SkillReleaseOutcome>(contract.commands.publishSkillProposal, {
    proposalId,
  });
}

/** 列出评测记录。 */
export async function listEvaluations(): Promise<Evaluation[]> {
  return await invoke<Evaluation[]>(contract.commands.listEvaluations);
}

/** 列出发布记录。 */
export async function listReleases(): Promise<ReleaseRecord[]> {
  return await invoke<ReleaseRecord[]>(contract.commands.listReleases);
}

/** 回滚到历史版本。 */
export async function rollbackRelease(
  targetReleaseId: string,
  approvedBy: string,
  evaluationId: string,
): Promise<{ release_id: string }> {
  return await invoke<{ release_id: string }>(contract.commands.rollbackRelease, {
    targetReleaseId,
    approvedBy,
    evaluationId,
  });
}

/** 当前生效版本相对锚点的漂移。 */
export async function checkDrift(): Promise<DriftReport> {
  return await invoke<DriftReport>(contract.commands.checkDrift);
}

/** 列出审计事件。 */
export async function listAuditEvents(): Promise<AuditEvent[]> {
  return await invoke<AuditEvent[]>(contract.commands.listAuditEvents);
}

/** 人格进化页的概览。 */
export async function fetchOverview(): Promise<GovernanceOverview> {
  return await invoke<GovernanceOverview>(contract.commands.overview);
}
