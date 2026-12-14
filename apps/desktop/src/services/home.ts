import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/home.json';

/**
 * 首页概览。
 *
 * 依据 `docs/ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
 * 最近活动与常用功能入口。
 */

/** 最近活动里的一条。 */
export interface HomeActivity {
  /** 活动类别：`persona` / `knowledge` / `conversation` / `artifact` / `memory`。 */
  kind: 'persona' | 'knowledge' | 'conversation' | 'artifact' | 'memory';
  /** 这一条是什么。 */
  title: string;
  /** 什么时候发生的。 */
  happened_at: string;
}

/** 首页概览。 */
export interface HomeOverview {
  person_id: string;
  display_name: string;
  positioning: string;
  conversation_count: number;
  knowledge_count: number;
  artifact_count: number;
  /** 成长评分：评测的门禁通过率；没评测过就是空。 */
  growth_score: number | null;
  /** 成长趋势：逐次评测的通过与否（1 = 通过），按从旧到新排。 */
  growth_trend: number[];
  activities: HomeActivity[];
}

/** 读出首页概览。 */
export async function getHomeOverview(): Promise<HomeOverview> {
  return await invoke<HomeOverview>(contract.commands.getHomeOverview);
}
