import { createElement } from 'react';
import { Route, Routes } from 'react-router-dom';

import { NAVIGATION } from './navigation';
import { PAGE_COMPONENTS } from './pageRegistry';

/**
 * 八个页面的路由。
 *
 * 路由表由 `navigation.ts` 驱动：导航项与路由一一对应，
 * 不存在「加了导航没加路由」或「加了路由没加导航」的漂移空间。
 */
export function AppRoutes() {
  return (
    <Routes>
      {NAVIGATION.map((item) => (
        <Route
          key={item.pageId}
          path={item.path}
          element={createElement(PAGE_COMPONENTS[item.pageId])}
        />
      ))}
      <Route path="*" element={createElement(PAGE_COMPONENTS.main)} />
    </Routes>
  );
}
