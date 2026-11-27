import type { ReactNode } from 'react';
import { NavLink } from 'react-router-dom';

import { NAVIGATION } from '../../app/navigation';
import { useInstanceInfo } from '../../hooks/useInstanceInfo';

/**
 * 应用外壳：左侧一级导航 + 中央工作区 + 底部实例状态。
 *
 * 布局依据 `ui.md` §2.1 与 §2.3。
 */
export function AppShell({ children }: { children: ReactNode }) {
  const instance = useInstanceInfo();

  return (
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

      <main className="app-main">
        <div className="app-page">{children}</div>
      </main>
    </div>
  );
}
