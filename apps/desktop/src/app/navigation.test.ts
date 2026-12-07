import { describe, expect, it } from 'vitest';

import { parseUiNavigationTable, readUiDoc } from '../test-support/uiDoc';
import { NAVIGATION } from './navigation';

describe('一级导航', () => {
  it('恰好八页', () => {
    expect(NAVIGATION).toHaveLength(8);
  });

  it('路径与页面标识互不重复', () => {
    const paths = NAVIGATION.map((item) => item.path);
    const pageIds = NAVIGATION.map((item) => item.pageId);

    expect(new Set(paths).size).toBe(paths.length);
    expect(new Set(pageIds).size).toBe(pageIds.length);
  });

  it('主界面路径为根，其余为一级子路径', () => {
    expect(NAVIGATION[0].path).toBe('/');
    for (const item of NAVIGATION.slice(1)) {
      expect(item.path, `${item.pageId} 的路径必须是 /xxx 形式`).toMatch(/^\/[a-z]+$/);
    }
  });

  it('与 docs/ui.md §2.2 的导航表逐行一致', () => {
    const rows = parseUiNavigationTable(readUiDoc());

    expect(rows).toHaveLength(8);
    expect(
      NAVIGATION.map((item) => ({ label: item.label, pageId: item.pageId, role: item.role })),
    ).toEqual(rows);
  });

  it('技能与作品不占用一级导航位', () => {
    // docs/ui.md §2.2：技能落在创作工坊能力卡片与设置页，作品落在创作工坊与全局抽屉。
    const doc = readUiDoc();
    expect(doc).toContain('技能 Skills');
    expect(doc).toContain('作品 Artifacts');

    const pageIds = NAVIGATION.map((item) => item.pageId);
    expect(pageIds).not.toContain('skills');
    expect(pageIds).not.toContain('artifacts');
  });

  it('每页都有非空标题', () => {
    for (const item of NAVIGATION) {
      expect(item.title.trim(), `${item.pageId} 缺少标题`).not.toBe('');
    }
  });
});
