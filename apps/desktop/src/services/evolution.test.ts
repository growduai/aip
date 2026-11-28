import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import contract from '../../contract/evolution.json';
import {
  approveProposal,
  checkDrift,
  correctCategory,
  createProposal,
  fetchOverview,
  generateProposal,
  listAuditEvents,
  listEvaluations,
  listFeedbacks,
  listProposals,
  listReleases,
  publishProposal,
  recordFeedback,
  rollbackRelease,
  submitAnswerFeedback,
  submitEvaluation,
} from './evolution';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe('人格进化服务', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('记录反馈调用契约里声明的命令', async () => {
    invokeMock.mockResolvedValue(null);

    await recordFeedback('answer_edited', 'answer_edit', '开头太啰嗦了', 'user');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.recordFeedback, {
      eventType: 'answer_edited',
      source: 'answer_edit',
      text: '开头太啰嗦了',
      actor: 'user',
    });
  });

  it('不填操作人时传空而不是省略', async () => {
    invokeMock.mockResolvedValue(null);

    await recordFeedback('answer_edited', 'answer_edit', '开头太啰嗦了');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.recordFeedback, {
      eventType: 'answer_edited',
      source: 'answer_edit',
      text: '开头太啰嗦了',
      actor: null,
    });
  });

  it('列出反馈不带分类时传空', async () => {
    invokeMock.mockResolvedValue([]);

    await listFeedbacks();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listFeedbacks, {
      categories: null,
    });

    await listFeedbacks(['tone']);

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listFeedbacks, {
      categories: ['tone'],
    });
  });

  it('纠正分类带着纠正人', async () => {
    invokeMock.mockResolvedValue(null);

    await correctCategory('f-1', 'fact', 'human:owner');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.correctCategory, {
      eventId: 'f-1',
      category: 'fact',
      actor: 'human:owner',
    });
  });

  it('生成提案与新建提案各走各的命令', async () => {
    invokeMock.mockResolvedValue(null);

    await generateProposal('f-1', '理由');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.generateProposal, {
      eventId: 'f-1',
      rationale: '理由',
    });

    await createProposal('tone.style', 'set', '严谨', '更严谨一些');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.createProposal, {
      target: 'tone.style',
      operation: 'set',
      value: '严谨',
      rationale: '更严谨一些',
      evidence: null,
    });
  });

  it('列出提案不带状态时传空', async () => {
    invokeMock.mockResolvedValue([]);

    await listProposals();

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listProposals, {
      statuses: null,
    });
  });

  it('评测、审批与发布各走各的命令', async () => {
    invokeMock.mockResolvedValue(null);

    await submitEvaluation('p-1');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.submitEvaluation, {
      proposalId: 'p-1',
    });

    await approveProposal('p-1', 'human:owner');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.approveProposal, {
      proposalId: 'p-1',
      approver: 'human:owner',
    });

    await publishProposal('p-1');
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.publishProposal, {
      proposalId: 'p-1',
    });
  });

  it('评测、发布、漂移、审计与概览都调用契约里声明的命令', async () => {
    invokeMock.mockResolvedValue([]);

    await listEvaluations();
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listEvaluations);

    await listReleases();
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listReleases);

    await listAuditEvents();
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.listAuditEvents);

    await checkDrift();
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.checkDrift);

    await fetchOverview();
    expect(invokeMock).toHaveBeenCalledWith(contract.commands.overview);
  });

  it('回滚带着目标版本、审批人与评测记录', async () => {
    invokeMock.mockResolvedValue(null);

    await rollbackRelease('rel-001', 'human:owner', 'eval-002');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.rollbackRelease, {
      targetReleaseId: 'rel-001',
      approvedBy: 'human:owner',
      evaluationId: 'eval-002',
    });
  });

  it('对回复提交反馈时带着会话与消息', async () => {
    invokeMock.mockResolvedValue(null);

    await submitAnswerFeedback('c-1', 'm-2', 'answer_rating', '有帮助', 'user');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.submitAnswerFeedback, {
      conversationId: 'c-1',
      messageId: 'm-2',
      source: 'answer_rating',
      text: '有帮助',
      actor: 'user',
    });
  });

  it('对回复提交反馈时不填操作人时传空', async () => {
    invokeMock.mockResolvedValue(null);

    await submitAnswerFeedback('c-1', 'm-2', 'answer_edit', '改写后的回答');

    expect(invokeMock).toHaveBeenCalledWith(contract.commands.submitAnswerFeedback, {
      conversationId: 'c-1',
      messageId: 'm-2',
      source: 'answer_edit',
      text: '改写后的回答',
      actor: null,
    });
  });

  it('契约里的命令名互不重复', () => {
    const names = Object.values(contract.commands);
    expect(new Set(names).size).toBe(names.length);
  });

  it('契约里的枚举与权威定义一致', () => {
    expect(contract.feedbackCategories).toHaveLength(9);
    expect(contract.feedbackSources).toHaveLength(7);
    expect(contract.feedbackOwners).toHaveLength(5);
    expect(contract.proposalStatuses).toHaveLength(6);
    expect(contract.proposalOperations).toEqual(['set', 'append', 'remove']);
    expect(contract.driftTiers).toEqual(['normal', 'watch', 'out_of_bounds']);
  });
});
