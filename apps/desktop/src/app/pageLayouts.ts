import type { PageId } from './navigation';

/**
 * 页面布局定义。
 *
 * `layout` 是 `docs/ui.md` §2.3 中央工作区表格里的原文，逐字照录；
 * `regions` 是该布局在工作区里的实际区域，作为无障碍名称渲染。
 */
export interface PageLayout {
  pageId: PageId;
  /** `docs/ui.md` §2.3 的布局描述。 */
  layout: string;
  /** 页面上的一句话说明。 */
  description: string;
  /** 工作区区域。 */
  regions: string[];
}

export const PAGE_LAYOUTS: PageLayout[] = [
  {
    pageId: 'main',
    layout: '左栏 + 对话流 + 详情面板',
    description: '给它派活、提问、看它这次用了什么；其余页面随时可展开改。',
    regions: ['左栏', '对话流', '详情面板'],
  },
  {
    pageId: 'chat',
    layout: '主聊天区 + 上下文面板',
    description: '与数字人对话，并查看本次会话实际使用的上下文。',
    regions: ['主聊天区', '上下文面板'],
  },
  {
    pageId: 'persona',
    layout: '编辑区 + 人格预览',
    description: '定义与维护人格契约，字段变更按 L0–L4 分级。',
    regions: ['编辑区', '人格预览'],
  },
  {
    pageId: 'knowledge',
    layout: '分类导航 + 知识列表',
    description: '导入与管理知识条目，核验状态与溯源路径可见。',
    regions: ['分类导航', '知识列表'],
  },
  {
    pageId: 'memory',
    layout: '记忆列表 + 治理设置',
    description: '管理长期经验记忆，并配置保留与遗忘策略。',
    regions: ['记忆列表', '治理设置'],
  },
  {
    pageId: 'studio',
    layout: '能力卡片 + 任务列表 + 我的作品',
    description: '通过能力卡片发起多模态创作任务，查看任务与作品。',
    regions: ['能力卡片', '任务列表', '我的作品'],
  },
  {
    pageId: 'evolution',
    layout: '评测概览 + 漂移检查 + 变更提案 + 反馈 + 评测记录 + 发布记录',
    description: '查看人格评测、漂移检查结果、变更提案、反馈与发布记录。',
    // **六块都是页面上真渲染的区域**（`aria-label` 与这里逐字对上）：
    // 以前只声明前三块，后三块不在任何契约与测试覆盖里。
    regions: ['评测概览', '漂移检查', '变更提案', '反馈', '评测记录', '发布记录'],
  },
  {
    pageId: 'settings',
    layout: '分组配置表单',
    description: '配置实例、模型能力与隐私策略。',
    regions: ['实例配置', '模型与能力配置', '隐私配置'],
  },
];
