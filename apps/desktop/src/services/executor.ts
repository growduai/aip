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
