import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { 解析手册, 渲染手册 } from './markdown';

/**
 * 真实用户手册的渲染自检。
 *
 * 守卫 [60] 查的是「手册没用渲染器认不出的写法」——那管的是**写法**。
 * 这里管的是**内容**：仓库里那本手册（与应用打包的是同一份）
 * 渲染出来，标题一个不少、章节都在、表格还在。
 * 渲染器改坏了，这里先红。
 *
 * 手册从仓库根读：`apps/desktop` 往上两级就是仓库根。
 */
const 手册正文 = readFileSync(resolve(process.cwd(), '../../docs/user-guide.md'), 'utf8');

describe('真实用户手册的渲染', () => {
  it('手册里的每个标题都进了目录', () => {
    // **代码块里的 `# 注释` 不是标题**（§1.1 那段 bash 就有）。
    // 提取源标题时得跳过围栏代码块，否则会把注释算成标题。
    const 源标题: string[] = [];
    let 在代码块里 = false;
    for (const 行 of 手册正文.split('\n')) {
      if (行.trim().startsWith('```')) {
        在代码块里 = !在代码块里;
        continue;
      }
      if (在代码块里) {
        continue;
      }
      const 匹配 = /^#{1,6}\s+(.*)$/.exec(行.trim());
      if (匹配 !== null) {
        源标题.push(匹配[1].trim());
      }
    }

    const 文档 = 解析手册(手册正文);

    expect(源标题.length).toBeGreaterThan(20);
    expect(文档.目录.map((项) => 项.文本)).toEqual(源标题);
  });

  it('七个章节都在目录里', () => {
    const 文档 = 解析手册(手册正文);
    const 标题 = 文档.目录.map((项) => 项.文本);

    for (const 章 of [
      '1. 安装',
      '2. 配置',
      '3. 使用',
      '4. 隐私',
      '5. 备份、恢复与迁移',
      '6. 故障排查',
      '7. 当前已知限制',
    ]) {
      expect(标题).toContain(章);
    }
  });

  it('正文渲染出来，标题、表格、代码块都在', () => {
    render(<div>{渲染手册(解析手册(手册正文))}</div>);

    expect(screen.getByRole('heading', { level: 1, name: '1. 安装' })).toBeInTheDocument();
    expect(screen.getAllByRole('table').length).toBeGreaterThan(5);
    expect(document.querySelectorAll('pre').length).toBeGreaterThan(3);
  });
});
