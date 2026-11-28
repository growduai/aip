import { NavLink, useLocation } from 'react-router-dom';

import { NAVIGATION } from '../../app/navigation';
import { PAGE_LAYOUTS } from '../../app/pageLayouts';
import { useArtifactDrawer } from '../../app/providers/ArtifactDrawerProvider';
import type { InstanceView } from '../../hooks/useInstanceInfo';

/**
 * 顶部导航栏。
 *
 * 依据 `ui.md` §2.3：当前页面名称、页面描述或辅助信息、
 * 当前实例状态、全局设置入口、作品抽屉入口、备份入口、帮助入口。
 *
 * 备份与帮助后端还没有对应命令，这里做成禁用态并写明原因——
 * 摆一个点了没反应的按钮，不如让人一眼看出它还没接入。
 */
export function TopBar({ instance }: { instance: InstanceView }) {
  const location = useLocation();
  const { openDrawer } = useArtifactDrawer();

  const 当前页 = NAVIGATION.find((item) => item.path === location.pathname) ?? NAVIGATION[0];
  const 描述 = PAGE_LAYOUTS.find((item) => item.pageId === 当前页.pageId)?.description ?? '';

  return (
    <header className="app-topbar">
      <div className="app-topbar-heading">
        <span className="app-topbar-name">{当前页.label}</span>
        <span className="app-topbar-description">{描述}</span>
      </div>

      <div className="app-topbar-actions">
        <span className="app-topbar-instance" role="status" aria-label="顶栏实例状态">
          {instance.statusLabel}
        </span>
        <button type="button" onClick={() => openDrawer()}>
          作品
        </button>
        <NavLink to="/settings" className="app-topbar-link">
          全局设置
        </NavLink>
        <button type="button" disabled title="备份命令尚未接入">
          备份
        </button>
        <button type="button" disabled title="帮助入口尚未接入">
          帮助
        </button>
      </div>
    </header>
  );
}
