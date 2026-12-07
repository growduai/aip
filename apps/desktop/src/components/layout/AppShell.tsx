import { useEffect, useState, type ReactNode } from 'react';
import { NavLink } from 'react-router-dom';

import { NAVIGATION } from '../../app/navigation';
import { ArtifactDrawerProvider } from '../../app/providers/ArtifactDrawerProvider';
import { fetchRestoreResult } from '../../services/backup';
import { ArtifactDrawer } from '../drawers/ArtifactDrawer';
import { SetupWizard } from '../setup/SetupWizard';
import { useInstanceInfo } from '../../hooks/useInstanceInfo';
import { TopBar } from './TopBar';

/**
 * 应用外壳：左侧一级导航 + 顶部导航栏 + 中央工作区 + 底部实例状态。
 *
 * 布局依据 `docs/ui.md` §2.1 与 §2.3。
 *
 * 作品抽屉是全局面板（`docs/ui.md` §5.6），所以 provider 放在外壳里：
 * 顶栏的入口与各页面的「我的作品」共用同一份抽屉状态。
 */
export function AppShell({ children }: { children: ReactNode }) {
  const instance = useInstanceInfo();
  const [恢复提示, set恢复提示] = useState('');

  // 恢复发生在启动时，结果要让人看见——尤其是缺文件的时候。
  useEffect(() => {
    let active = true;
    fetchRestoreResult()
      .then((结果) => {
        if (!active || 结果 === null) {
          return;
        }
        set恢复提示(
          结果.missing_files.length > 0
            ? `已从备份 ${结果.backup_id} 恢复，但有 ${结果.missing_files.length} 个文件没回来：${结果.missing_files.slice(0, 3).join('、')}`
            : `已从备份 ${结果.backup_id} 恢复`,
        );
      })
      .catch(() => {
        // 读不到恢复结果不是错：没恢复过而已。
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <ArtifactDrawerProvider>
      <div className="app-shell">
        <aside className="app-sidebar">
          <div className="app-brand">
            <span className="app-brand-mark" aria-hidden="true">
              V
            </span>
            <span className="app-brand-name">v-people</span>
          </div>

          <nav aria-label="一级导航">
            <ul className="app-nav">
              {NAVIGATION.map((item) => (
                <li key={item.pageId}>
                  <NavLink
                    to={item.path}
                    end={item.path === '/'}
                    className={({ isActive }) =>
                      isActive ? 'app-nav-link app-nav-link-active' : 'app-nav-link'
                    }
                  >
                    {item.label}
                  </NavLink>
                </li>
              ))}
            </ul>
          </nav>

          <div className="app-sidebar-footer" role="status" aria-label="实例状态">
            <span className="app-person-name">{instance.displayName}</span>
            <span className="app-person-status">{instance.statusLabel}</span>
          </div>
        </aside>

        <div className="app-workspace">
          {恢复提示 && (
            <p className="app-restore-notice" role="status" aria-label="恢复结果">
              {恢复提示}
            </p>
          )}
          <TopBar instance={instance} />
          <main className="app-main">
            <div className="app-page">{children}</div>
          </main>
        </div>

        <ArtifactDrawer />
      </div>

      {/* 首次启动向导：只在真正空白的实例上出现（`docs/design-alignment-v1.0.md` G-08）。 */}
      <SetupWizard onDone={instance.reload} />
    </ArtifactDrawerProvider>
  );
}
