import { useState } from 'react';
import { NavLink, useLocation } from 'react-router-dom';

import { NAVIGATION } from '../../app/navigation';
import { PAGE_LAYOUTS } from '../../app/pageLayouts';
import { useArtifactDrawer } from '../../app/providers/ArtifactDrawerProvider';
import { createBackup } from '../../services/backup';
import type { InstanceView } from '../../hooks/useInstanceInfo';
import { UserGuidePanel } from '../help/UserGuidePanel';

/**
 * 顶部导航栏。
 *
 * 依据 `docs/ui.md` §2.3：当前页面名称、页面描述或辅助信息、
 * 当前实例状态、全局设置入口、作品抽屉入口、备份入口、帮助入口。
 *
 * 备份入口做的是**一键备份**：建一份当前实例的备份
 * （`docs/v-people-single-machine-architecture-v1.2.md` §10.1「提供 UI 一键备份」）。
 * 更细的恢复操作在设置页。
 *
 * 帮助入口打开**随应用打包的用户手册**（`docs/user-guide.md`）——
 * 手册不依赖仓库也不依赖网络，装到哪台机器上都读得到同一份。
 */
export function TopBar({ instance }: { instance: InstanceView }) {
  const location = useLocation();
  const { openDrawer } = useArtifactDrawer();
  const [提示, set提示] = useState('');
  const [帮助开着, set帮助开着] = useState(false);

  const 当前页 = NAVIGATION.find((item) => item.path === location.pathname) ?? NAVIGATION[0];
  const 描述 = PAGE_LAYOUTS.find((item) => item.pageId === 当前页.pageId)?.description ?? '';

  const 建备份 = async () => {
    try {
      const 备份 = await createBackup();
      set提示(`备份已创建：${备份.backup_id}`);
    } catch (error: unknown) {
      set提示(`备份失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  return (
    <>
      <header className="app-topbar">
        <div className="app-topbar-heading">
          <span className="app-topbar-name">{当前页.label}</span>
          <span className="app-topbar-description">{描述}</span>
        </div>

        <div className="app-topbar-actions">
          <span className="app-topbar-instance" role="status" aria-label="顶栏实例状态">
            {instance.statusLabel}
          </span>
          {提示 && (
            <span className="app-topbar-notice" role="status" aria-label="顶栏提示">
              {提示}
            </span>
          )}
          <button type="button" onClick={() => openDrawer()}>
            作品
          </button>
          <NavLink to="/settings" className="app-topbar-link">
            全局设置
          </NavLink>
          <button type="button" onClick={() => void 建备份()} title="一键备份当前实例">
            备份
          </button>
          <button
            type="button"
            onClick={() => set帮助开着(true)}
            title="打开随应用打包的用户手册"
          >
            帮助
          </button>
        </div>
      </header>

      {/* 手册面板是覆盖层，不是顶栏的一部分——所以放在 header 外面。 */}
      <UserGuidePanel open={帮助开着} onClose={() => set帮助开着(false)} />
    </>
  );
}
