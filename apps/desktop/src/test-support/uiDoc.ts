import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/**
 * 读取 `docs/ui.md`（界面 SSOT）的测试辅助。
 *
 * 前端的导航与布局不是自由发挥的结果，它们必须与 `docs/ui.md` 逐字对齐。
 * 这些辅助把 `docs/ui.md` 的 Markdown 表格解析成结构化数据，
 * 供契约测试比对；解析失败一律抛错，不静默跳过。
 */

/** 定位仓库根目录：同时含有 `docs/kernel.md` 与 `docs/ui.md` 的目录。 */
function findRepoRoot(start: string): string {
  let dir = start;
  for (;;) {
    if (existsSync(join(dir, 'docs/kernel.md')) && existsSync(join(dir, 'docs/ui.md'))) {
      return dir;
    }
    const parent = dirname(dir);
    if (parent === dir) {
      throw new Error(`从 ${start} 向上未找到含 docs/kernel.md 与 docs/ui.md 的仓库根目录`);
    }
    dir = parent;
  }
}

/** 仓库根目录。 */
export const REPO_ROOT = findRepoRoot(process.cwd());

/** 读取 `docs/ui.md` 全文。 */
export function readUiDoc(): string {
  return readFileSync(join(REPO_ROOT, 'docs/ui.md'), 'utf-8');
}

/** 取出某个二级章节的正文，不含下一章。 */
function sectionOf(doc: string, heading: string): string {
  const start = doc.indexOf(heading);
  if (start < 0) {
    throw new Error(`docs/ui.md 缺少章节「${heading}」`);
  }
  const rest = doc.slice(start + heading.length);
  const next = rest.indexOf('\n## ');
  return next < 0 ? rest : rest.slice(0, next);
}

/** 解析 Markdown 表格的单元格。 */
function cellsOf(line: string): string[] {
  return line
    .split('|')
    .slice(1, -1)
    .map((cell) => cell.trim());
}

/** 在章节中定位表头行，返回其下标；找不到抛错。 */
function headerIndexOf(lines: string[], header: string): number {
  const index = lines.findIndex((line) => line.startsWith(header));
  if (index < 0) {
    throw new Error(`docs/ui.md 缺少以「${header}」开头的表格`);
  }
  return index;
}

/** 读取表头之后的数据行，遇到非表格行即停止。 */
function dataRowsOf(lines: string[], headerIndex: number): string[][] {
  const rows: string[][] = [];
  for (const line of lines.slice(headerIndex + 2)) {
    if (!line.startsWith('|')) {
      break;
    }
    rows.push(cellsOf(line));
  }
  return rows;
}

/** `docs/ui.md` §2.2 一级导航表：菜单名、页面标识与角色。 */
export interface UiNavigationRow {
  label: string;
  pageId: string;
  /** 页面角色：主界面 / 会话视图 / 详情页。 */
  role: string;
}

/** 解析 §2.2 的导航表。 */
export function parseUiNavigationTable(doc: string): UiNavigationRow[] {
  const lines = sectionOf(doc, '## 2.2 一级导航').split('\n');
  const headerIndex = headerIndexOf(lines, '| 菜单 ');
  return dataRowsOf(lines, headerIndex).map((cells) => ({
    label: cells[0],
    pageId: cells[1],
    role: cells[2] ?? '',
  }));
}

/** 解析 §2.3 的页面布局表：菜单名到布局描述的映射。 */
export function parseUiLayoutTable(doc: string): Map<string, string> {
  const lines = sectionOf(doc, '## 2.3 页面布局规范').split('\n');
  const headerIndex = headerIndexOf(lines, '| 页面 ');
  const table = new Map<string, string>();
  for (const cells of dataRowsOf(lines, headerIndex)) {
    table.set(cells[0], cells[1]);
  }
  return table;
}
