import { cleanup, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';

import { NAVIGATION } from './navigation';
import { PAGE_LAYOUTS } from './pageLayouts';
import { PAGE_COMPONENTS } from './pageRegistry';
import { ArtifactDrawerProvider } from './providers/ArtifactDrawerProvider';
import { parseUiLayoutTable, readUiDoc } from '../test-support/uiDoc';

describe('页面布局', () => {
  it('覆盖全部八个页面', () => {
    const layoutIds = PAGE_LAYOUTS.map((item) => item.pageId).sort();
    const navIds = NAVIGATION.map((item) => item.pageId).sort();

    expect(layoutIds).toEqual(navIds);
  });

  it('布局描述与 docs/ui.md §2.3 逐字一致', () => {
    const doc = parseUiLayoutTable(readUiDoc());

    for (const layout of PAGE_LAYOUTS) {
      const nav = NAVIGATION.find((item) => item.pageId === layout.pageId);
      expect(nav, `导航里没有页面 ${layout.pageId}`).toBeDefined();

      expect(
        doc.get(nav!.label),
        `docs/ui.md §2.3 缺少「${nav!.label}」的布局描述`,
      ).toBe(layout.layout);
    }
  });

  it('每个页面都注册了组件', () => {
    for (const item of NAVIGATION) {
      expect(PAGE_COMPONENTS[item.pageId], `页面 ${item.pageId} 没有组件`).toBeTypeOf('function');
    }
  });

  it('文档枚举的区域都在页面上真实渲染', () => {
    const doc = parseUiLayoutTable(readUiDoc());

    for (const layout of PAGE_LAYOUTS) {
      const nav = NAVIGATION.find((item) => item.pageId === layout.pageId)!;
      const PageComponent = PAGE_COMPONENTS[layout.pageId];

      render(
        <MemoryRouter>
          <ArtifactDrawerProvider>
            <PageComponent />
          </ArtifactDrawerProvider>
        </MemoryRouter>,
      );
      for (const region of layout.regions) {
        expect(
          screen.getByRole('region', { name: region }),
          `页面 ${nav.label} 缺少区域「${region}」`,
        ).toBeInTheDocument();
      }

      // docs/ui.md 用 “ + ” 枚举的区域，必须逐个出现在页面上。
      // 未用 “ + ” 枚举的单元格（如「双列卡片布局」「分组配置表单」）是布局描述而非区域名。
      const documented = doc.get(nav.label) ?? '';
      if (documented.includes(' + ')) {
        for (const part of documented.split(' + ').map((item) => item.trim())) {
          expect(
            screen.getByRole('region', { name: part }),
            `docs/ui.md §2.3 要求页面 ${nav.label} 提供区域「${part}」`,
          ).toBeInTheDocument();
        }
      }

      // 逐页断言，渲染之间清理 DOM，避免区域名跨页串味。
      cleanup();
    }
  });
});
