import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import contract from '../../contract/events.json';

/**
 * 事件订阅。
 *
 * 依据 `docs/kernel.md` §9.2：长任务不能依赖一次 Command 同步返回结果，
 * 命令立刻返回，过程靠事件说。
 *
 * **事件只负责通知**（`docs/kernel.md` §2.6.3）：界面拿到事件去刷新，
 * 真正说了算的仍然是 SQLite 里的状态。所以消费事件要能容忍
 * 重复、漏掉与乱序——拿事件当提示，不当事实。
 */

/** 事件名（SSOT：`docs/kernel.md` §9.2）。 */
export type 事件名 = (typeof contract.events)[number];

/** 任务事件载荷。 */
export interface 任务事件载荷 {
  task_id: string;
  person_id: string;
  task_type: string;
  status: string;
  /** 步骤名（步骤事件用）。 */
  step?: string;
  /** 进度，0 到 1。 */
  progress?: number;
  /** 附带的说明：失败原因、等待的工具…… */
  message?: string;
}

/** 人格版本事件载荷。 */
export interface 人格事件载荷 {
  release_id: string;
  person_id: string;
  /** 评测是否通过（人格评测事件用）。 */
  passed?: boolean;
}

/** 只带标识的事件载荷。 */
export interface 标识事件载荷 {
  /** 事件对象的标识（反馈 / 提案 / 评测 / 发布的标识）。 */
  id: string;
  person_id: string;
}

/** 任务类事件名。 */
export const 任务事件名: 事件名[] = contract.events.filter((名字) => 名字.startsWith('task-'));

/**
 * 订阅一个事件。
 *
 * 返回取消订阅的函数：页面卸下时得退订，
 * 不然回调会一直挂在旧页面上。
 */
export async function 订阅事件<T = unknown>(
  名字: 事件名,
  回调: (载荷: T) => void,
): Promise<UnlistenFn> {
  return await listen<T>(名字, (事件) => 回调(事件.payload as T));
}

/**
 * 订阅全部任务事件。
 *
 * 一次订阅拿全部任务事件：界面上的任务卡片靠这个刷新。
 * 回调按事件名分别处理，别指望顺序——
 * 事件可能重复、也可能乱序（`docs/kernel.md` §9.2）。
 */
export async function 订阅任务事件(
  回调: (名字: 事件名, 载荷: 任务事件载荷) => void,
): Promise<UnlistenFn[]> {
  const 退订: UnlistenFn[] = [];
  for (const 名字 of 任务事件名) {
    退订.push(await 订阅事件<任务事件载荷>(名字, (载荷) => 回调(名字, 载荷)));
  }
  return 退订;
}

/** 订阅全部事件。 */
export async function 订阅全部事件(
  回调: (名字: 事件名, 载荷: unknown) => void,
): Promise<UnlistenFn[]> {
  const 退订: UnlistenFn[] = [];
  for (const 名字 of contract.events) {
    退订.push(await 订阅事件(名字, (载荷) => 回调(名字, 载荷)));
  }
  return 退订;
}

/** 一次订阅全部退订。 */
export async function 退订全部(退订列表: UnlistenFn[]): Promise<void> {
  for (const 退订 of 退订列表) {
    退订();
  }
}
