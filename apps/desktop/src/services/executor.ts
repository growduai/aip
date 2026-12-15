import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/executor.json';

/**
 * 执行器：对动作的批准与执行。
 *
 * **批准是一次性的**（`docs/kernel.md` §2.9.1）：批准「发这一篇」不等于
 * 「批准以后都发」——用过的批准不能复用。
 */

/** 批准一个对外动作。返回批准标识。 */
export async function approveAction(
  channelId: string,
  subjectId: string,
  approvedBy: string,
): Promise<string> {
  return await invoke<string>(contract.commands.approve, {
    channelId,
    subjectId,
    approvedBy,
  });
}

/** 把一件产物发进微信公众号的草稿箱。 */
export async function publishToWechat(artifactId: string): Promise<string> {
  return await invoke<string>(contract.commands.publishToWechat, { artifactId });
}

/** 微信公众号草稿箱通道的名字。 */
export const 微信草稿通道 = contract.channels.wechatDraft;

/** 一条批准记录：批准留痕的查询结果（`docs/ui.md` §发布到渠道）。 */
export interface ApprovalRecord {
  approval_id: string;
  channel_id: string;
  subject_id: string;
  approved_by: string;
  approved_at: string;
  /** 用掉没有——发布发生后批准被消耗。 */
  consumed: boolean;
}

/** 列一件事的批准记录：谁批的、什么时候批的、用掉没有。 */
export async function listApprovals(
  channelId: string,
  subjectId: string,
): Promise<ApprovalRecord[]> {
  return await invoke<ApprovalRecord[]>(contract.commands.listApprovals, {
    channelId,
    subjectId,
  });
}
