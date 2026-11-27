import { AppShell } from '../components/layout/AppShell';
import { AppRoutes } from './router';

/**
 * 应用根组件。
 *
 * 路由容器由调用方提供：桌面端（`main.tsx`）用 `HashRouter`，
 * 测试用 `MemoryRouter`，组件本身不关心。
 */
export function App() {
  return (
    <AppShell>
      <AppRoutes />
    </AppShell>
  );
}
