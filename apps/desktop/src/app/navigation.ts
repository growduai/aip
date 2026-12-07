/**
 * 一级导航定义。
 *
 * 共 8 页，与 `docs/ui.md` §2.2 的导航表一一对应。
 *
 * **主界面是枢纽**：派活、提问、批提案都从那里发生。
 * 会话视图是主界面的完整展开；其余六页是**详情页**——保留表单，
 * 精确编辑在那里做。主界面解决「该去哪一页」，不代替「怎么改数据」。
 *
 * 技能与作品不设独立页面（见 `docs/ui.md` §2.2 的说明表）。
 */

export type PageId =
  | 'main'
  | 'chat'
  | 'persona'
  | 'knowledge'
  | 'memory'
  | 'studio'
  | 'evolution'
  | 'settings';

/**
 * 页面角色。
 *
 * 与 `docs/ui.md` §2.2 导航表的「角色」列逐字一致——契约测试会比对。
 */
export type PageRole = '主界面' | '会话视图' | '详情页';

export interface NavigationItem {
  /** 路由路径。 */
  path: string;
  /** 中文标签。 */
  label: string;
  /** 页面标识。 */
  pageId: PageId;
  /** 页面主标题。 */
  title: string;
  /** 页面角色。 */
  role: PageRole;
}

export const NAVIGATION: NavigationItem[] = [
  { path: '/', label: '主界面', pageId: 'main', title: '工作台', role: '主界面' },
  { path: '/chat', label: '对话', pageId: 'chat', title: '与数字人交流', role: '会话视图' },
  { path: '/persona', label: '人格', pageId: 'persona', title: '人格契约', role: '详情页' },
  { path: '/knowledge', label: '知识', pageId: 'knowledge', title: '可溯源知识库', role: '详情页' },
  { path: '/memory', label: '记忆', pageId: 'memory', title: '长期经验', role: '详情页' },
  { path: '/studio', label: '创作工坊', pageId: 'studio', title: '多模态表达', role: '详情页' },
  { path: '/evolution', label: '进化', pageId: 'evolution', title: '人格治理闭环', role: '详情页' },
  { path: '/settings', label: '设置', pageId: 'settings', title: '实例与能力配置', role: '详情页' },
];
