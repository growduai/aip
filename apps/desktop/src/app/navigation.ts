/**
 * 一级导航定义。
 *
 * 共 8 页，与 `ui.md` §2.2 的导航表一一对应。
 * 技能与作品不设独立页面（见 `ui.md` §2.2 的说明表）。
 */

export type PageId =
  | 'home'
  | 'chat'
  | 'persona'
  | 'knowledge'
  | 'memory'
  | 'studio'
  | 'evolution'
  | 'settings';

export interface NavigationItem {
  /** 路由路径。 */
  path: string;
  /** 中文标签。 */
  label: string;
  /** 页面标识。 */
  pageId: PageId;
  /** 页面主标题。 */
  title: string;
}

export const NAVIGATION: NavigationItem[] = [
  { path: '/', label: '首页', pageId: 'home', title: '工作台' },
  { path: '/chat', label: '对话', pageId: 'chat', title: '与数字人交流' },
  { path: '/persona', label: '人格', pageId: 'persona', title: '人格契约' },
  { path: '/knowledge', label: '知识', pageId: 'knowledge', title: '可溯源知识库' },
  { path: '/memory', label: '记忆', pageId: 'memory', title: '长期经验' },
  { path: '/studio', label: '创作工坊', pageId: 'studio', title: '多模态表达' },
  { path: '/evolution', label: '进化', pageId: 'evolution', title: '人格治理闭环' },
  { path: '/settings', label: '设置', pageId: 'settings', title: '实例与能力配置' },
];
