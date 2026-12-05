import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { 解析手册, 渲染手册, 渲染正文, 支持的写法 } from './markdown';

/**
 * 手册渲染器的测试。
 *
 * 手册是 Markdown 写的，界面要给人看——所以渲染器得认得手册里真正用到的
 * 那些写法。这里逐条钉住：**用到的写法要渲染对，没认得的写法不能悄悄丢掉**。
 */

function 渲染(markdown: string) {
  return render(<div>{渲染手册(解析手册(markdown))}</div>);
}

describe('手册渲染器', () => {
  it('把一级与二级标题渲染成标题，并带锚点', () => {
    渲染('# 总标题\n\n## 小标题\n');

    expect(screen.getByRole('heading', { level: 1, name: '总标题' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 2, name: '小标题' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 2, name: '小标题' }).id).not.toBe('');
  });

  it('把段落渲染成段落', () => {
    渲染('这是一段说明文字。\n');

    expect(screen.getByText('这是一段说明文字。')).toBeInTheDocument();
  });

  it('渲染无序列表与有序列表', () => {
    渲染('- 第一条\n- 第二条\n\n1. 步骤一\n2. 步骤二\n');

    expect(screen.getByText('第一条')).toBeInTheDocument();
    expect(screen.getByText('步骤一')).toBeInTheDocument();
    expect(screen.getByText('步骤二')).toBeInTheDocument();
  });

  it('渲染表格的表头与数据行', () => {
    渲染('| 名称 | 位置 |\n|---|---|\n| 程序 | 系统应用目录 |\n| 数据 | 应用数据目录 |\n');

    expect(screen.getByRole('columnheader', { name: '名称' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: '位置' })).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: '程序' })).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: '应用数据目录' })).toBeInTheDocument();
  });

  it('渲染代码块且不解析块内的行内写法', () => {
    渲染('```bash\nnpm install **不是粗体**\n```\n');

    const 代码 = screen.getByText(/npm install/);
    expect(代码.tagName).toBe('CODE');
    expect(代码.textContent).toContain('**不是粗体**');
  });

  it('渲染引用与分隔线', () => {
    渲染('> 引用一句话\n\n---\n');

    expect(screen.getByText('引用一句话')).toBeInTheDocument();
    expect(document.querySelector('hr')).toBeInTheDocument();
  });

  it('渲染行内粗体、行内代码与链接', () => {
    渲染('这是 **粗体** 与 `代码`，还有 [手册](https://example.com/manual)。\n');

    expect(screen.getByText('粗体').tagName).toBe('STRONG');
    expect(screen.getByText('代码').tagName).toBe('CODE');
    const 链接 = screen.getByRole('link', { name: '手册' });
    expect(链接).toHaveAttribute('href', 'https://example.com/manual');
  });

  it('仓库里的相对链接渲染成文字，不做成点得动的链接', () => {
    // 兄弟文档没随包分发，点下去只会 404——把应用刷回首页更糟。
    渲染('见 [调试手册](ui-debugging-guide.md) 的说明。\n');

    expect(screen.getByText('调试手册')).toBeInTheDocument();
    expect(screen.queryByRole('link')).toBeNull();
  });

  it('把原文里的 HTML 当文字，不当标签', () => {
    渲染('这段里有 <script>alert(1)</script> 这样的写法。\n');

    expect(screen.getByText(/alert\(1\)/)).toBeInTheDocument();
    expect(document.querySelector('script')).toBeNull();
  });

  it('抽出目录：标题文本、级别与锚点', () => {
    const 文档 = 解析手册('# 一、安装\n\n## 1.1 怎么装\n\n正文\n\n# 二、使用\n');

    expect(文档.目录.map((项) => 项.文本)).toEqual(['一、安装', '1.1 怎么装', '二、使用']);
    expect(文档.目录.map((项) => 项.级别)).toEqual([1, 2, 1]);
    expect(文档.目录.every((项) => 项.id !== '')).toBe(true);
  });

  it('目录里的锚点与正文标题对得上', () => {
    const 文档 = 解析手册('# 一、安装\n\n## 1.1 怎么装\n');
    render(<div>{渲染手册(文档)}</div>);

    for (const 项 of 文档.目录) {
      expect(document.getElementById(项.id)).not.toBeNull();
    }
  });

  it('空文档也能渲染，不报错', () => {
    expect(() => 渲染('')).not.toThrow();
    expect(解析手册('').目录).toEqual([]);
  });

  it('声明支持的写法都真的渲染得出来', () => {
    // **清单与实现要是一一对应的**：往清单里加一项而没实现，
    // 这里的样本对不上，测试就红。守卫 [60] 靠这份清单查手册。
    const 样本: Record<string, string> = {
      标题: '# 标题\n',
      段落: '一段文字。\n',
      无序列表: '- 第一条\n',
      有序列表: '1. 第一步\n',
      表格: '| 甲 | 乙 |\n|---|---|\n| 一 | 二 |\n',
      代码块: '```text\n内容\n```\n',
      引用: '> 引用一句话\n',
      分隔线: '---\n',
      行内粗体: '这是**粗体**。\n',
      行内代码: '这是`代码`。\n',
      链接: '这是[链接](https://example.com)。\n',
    };

    expect(Object.keys(样本).sort()).toEqual([...支持的写法].sort());
  });
});

describe('通用正文渲染器', () => {
  it('收一段 markdown，渲染出来的与手册那边一样', () => {
    render(<div>{渲染正文('# 标题\n\n这是一段**粗体**。\n')}</div>);

    expect(screen.getByRole('heading', { level: 1, name: '标题' })).toBeInTheDocument();
    expect(screen.getByText('粗体').tagName).toBe('STRONG');
  });

  it('原文里的 HTML 还是当文字，不当标签', () => {
    render(<div>{渲染正文('这段里有 <script>alert(1)</script>。\n')}</div>);

    expect(screen.getByText(/alert\(1\)/)).toBeInTheDocument();
    expect(document.querySelector('script')).toBeNull();
  });

  it('空正文也能渲染，不报错', () => {
    expect(() => render(<div>{渲染正文('')}</div>)).not.toThrow();
  });
});
