import { Fragment, type ReactNode } from 'react';

/**
 * Markdown 渲染器。
 *
 * 手册是 Markdown 写的，界面要给人看。这里渲染的是**受控的一个子集**：
 * 标题、段落、列表、表格、代码块、引用、分隔线，以及行内的粗体、
 * 行内代码与链接。子集之外的东西不会渲染——
 * `tools/check-docs-consistency.py` 的守卫 [60] 会查手册里用到的写法
 * 都在这份清单里，所以手册不会写着写着用上了渲染器认不出的写法。
 *
 * **不用 `dangerouslySetInnerHTML`**：正文进的是 React 节点，
 * 原文里的 HTML 只是文字，不会变成标签。
 * 这一条对手册与数字人的回答一样要紧——**回答是模型写的，
 * 不是可信页面**：正文里的 `<script>` 只能是文字。
 *
 * **不只给手册用**：对话回复与作品正文都是 Markdown 写的
 * （`docs/ui.md` §4.2.3、§5.6），走同一套受控子集，界面上的排版才一致。
 * 认不出来的写法原样当文字留着，不悄悄丢掉。
 */

/** 目录里的一项。 */
export interface 目录项 {
  /** 锚点：正文标题上的 id。 */
  id: string;
  /** 标题文字。 */
  文本: string;
  /** 标题级别：1 是章，2 是节。 */
  级别: number;
}

/**
 * 渲染器支持的写法。
 *
 * **这份清单是契约**：`tools/check-docs-consistency.py` 的守卫 [60]
 * 按它查用户手册——手册里用上了清单以外的写法，守卫就红。
 * 反过来，往清单里加一项而没真实现，前端的单元测试会红
 * （每个写法都有一个渲染样本）。
 */
export const 支持的写法 = [
  '标题',
  '段落',
  '无序列表',
  '有序列表',
  '表格',
  '代码块',
  '引用',
  '分隔线',
  '行内粗体',
  '行内代码',
  '链接',
] as const;

/** 表格里一列的对齐方式。 */
export type 对齐方式 = '左' | '中' | '右';

/** 手册里的一个块。 */
export type 块 =
  | { 类型: '标题'; 级别: number; 文本: string; id: string }
  | { 类型: '段落'; 行: string[] }
  | { 类型: '列表'; 有序: boolean; 条目: string[][] }
  | { 类型: '代码块'; 语言: string; 代码: string }
  | { 类型: '表格'; 表头: string[]; 对齐: 对齐方式[]; 行: string[][] }
  | { 类型: '引用'; 行: string[] }
  | { 类型: '分隔线' };

/** 解析出来的手册。 */
export interface 手册文档 {
  /** 目录：按出现顺序排的标题。 */
  目录: 目录项[];
  /** 正文块。 */
  块: 块[];
}

/** 行内写法：粗体、行内代码、链接。 */
const 行内正则 = /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/g;

/**
 * 解析手册正文。
 *
 * 只认受控子集里的写法：认不出来的**原样当文字留着**，
 * 不悄悄丢掉——手册是给人看的，丢内容比不漂亮更糟。
 */
export function 解析手册(markdown: string): 手册文档 {
  const 行 = markdown.split('\n');
  const 块列表: 块[] = [];
  const 目录: 目录项[] = [];
  const 已用标识 = new Map<string, number>();
  let 段落行: string[] = [];
  let 下标 = 0;

  const 收段落 = () => {
    if (段落行.length > 0) {
      块列表.push({ 类型: '段落', 行: 段落行 });
      段落行 = [];
    }
  };

  while (下标 < 行.length) {
    const 当前 = 行[下标];
    const 文本 = 当前.trim();

    if (文本 === '') {
      收段落();
      下标 += 1;
      continue;
    }

    // 代码块：围栏里的内容原样留着，不解析行内写法。
    if (文本.startsWith('```')) {
      收段落();
      const 语言 = 文本.slice(3).trim();
      const 代码行: string[] = [];
      下标 += 1;
      while (下标 < 行.length && !行[下标].trim().startsWith('```')) {
        代码行.push(行[下标]);
        下标 += 1;
      }
      下标 += 1;
      块列表.push({ 类型: '代码块', 语言, 代码: 代码行.join('\n') });
      continue;
    }

    // 标题：手册的目录就靠它。
    const 标题匹配 = /^(#{1,6})\s+(.*)$/.exec(文本);
    if (标题匹配 !== null) {
      收段落();
      const 级别 = 标题匹配[1].length;
      const 标题文本 = 标题匹配[2].trim();
      const id = 唯一标识(标题文本, 已用标识);
      块列表.push({ 类型: '标题', 级别, 文本: 标题文本, id });
      目录.push({ id, 文本: 标题文本, 级别 });
      下标 += 1;
      continue;
    }

    // 分隔线：得排在列表前面认——`---` 也是列表符号。
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(文本)) {
      收段落();
      块列表.push({ 类型: '分隔线' });
      下标 += 1;
      continue;
    }

    // 引用。
    if (文本.startsWith('>')) {
      收段落();
      const 引用行: string[] = [];
      while (下标 < 行.length && 行[下标].trim().startsWith('>')) {
        引用行.push(行[下标].trim().replace(/^>\s?/, ''));
        下标 += 1;
      }
      块列表.push({ 类型: '引用', 行: 引用行 });
      continue;
    }

    // 表格：表头行 + 分隔行 + 数据行。
    if (文本.startsWith('|') && 下标 + 1 < 行.length && 是表格分隔行(行[下标 + 1].trim())) {
      收段落();
      const 表头 = 拆单元格(文本);
      const 对齐 = 拆对齐(行[下标 + 1].trim());
      下标 += 2;
      const 数据行: string[][] = [];
      while (下标 < 行.length && 行[下标].trim().startsWith('|')) {
        数据行.push(拆单元格(行[下标].trim()));
        下标 += 1;
      }
      块列表.push({ 类型: '表格', 表头, 对齐, 行: 数据行 });
      continue;
    }

    // 列表：无序与有序分开认，混了就断开。
    const 列表匹配 = /^([-*+]|\d+[.)])\s+(.*)$/.exec(文本);
    if (列表匹配 !== null) {
      收段落();
      const 有序 = /\d/.test(列表匹配[1]);
      const 条目: string[][] = [];
      while (下标 < 行.length) {
        const 条目匹配 = /^([-*+]|\d+[.)])\s+(.*)$/.exec(行[下标].trim());
        if (条目匹配 === null || /\d/.test(条目匹配[1]) !== 有序) {
          break;
        }
        条目.push([条目匹配[2]]);
        下标 += 1;
      }
      块列表.push({ 类型: '列表', 有序, 条目 });
      continue;
    }

    // 段落：连续的行算一段。
    段落行.push(文本);
    下标 += 1;
  }
  收段落();

  return { 目录, 块: 块列表 };
}

/** 渲染手册正文。 */
export function 渲染手册(文档: 手册文档): ReactNode {
  return (
    <div className="md-body">
      {文档.块.map((块, 序) => (
        <Fragment key={序}>{渲染块(块, 序)}</Fragment>
      ))}
    </div>
  );
}

/**
 * 渲染一段 Markdown 正文。
 *
 * **手册之外的 Markdown 也走这条路**：作品正文、说明文字这些
 * 都是 Markdown 写的，让它们跟手册用同一套受控子集，界面上的
 * 排版就一致了——认不出来的写法原样当文字留着，不会悄悄丢掉。
 */
export function 渲染正文(markdown: string): ReactNode {
  return 渲染手册(解析手册(markdown));
}

/** 渲染一个块。 */
function 渲染块(当前: 块, 序: number): ReactNode {
  switch (当前.类型) {
    case '标题': {
      const 标签 = `h${当前.级别}` as 'h1' | 'h2' | 'h3' | 'h4' | 'h5' | 'h6';
      const 标题 = (
        <标签 id={当前.id} className={`md-heading md-heading-${当前.级别}`}>
          {渲染行内(当前.文本, `标题-${序}`)}
        </标签>
      );
      return 标题;
    }
    case '段落':
      return (
        <p className="md-paragraph">{渲染行内(当前.行.join('\n'), `段落-${序}`)}</p>
      );
    case '列表': {
      const 条目 = 当前.条目.map((行, 条序) => (
        <li key={条序} className="md-list-item">
          {渲染行内(行.join('\n'), `条目-${序}-${条序}`)}
        </li>
      ));
      return 当前.有序 ? (
        <ol className="md-list md-list-ordered">{条目}</ol>
      ) : (
        <ul className="md-list md-list-unordered">{条目}</ul>
      );
    }
    case '代码块':
      return (
        <pre className="md-code">
          <code className={当前.语言 === '' ? undefined : `language-${当前.语言}`}>
            {当前.代码}
          </code>
        </pre>
      );
    case '表格':
      return (
        <table className="md-table">
          <thead>
            <tr>
              {当前.表头.map((格, 列序) => (
                <th key={列序} style={{ textAlign: 对齐样式(当前.对齐[列序]) }}>
                  {渲染行内(格, `表头-${序}-${列序}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {当前.行.map((行, 行序) => (
              <tr key={行序}>
                {行.map((格, 列序) => (
                  <td key={列序} style={{ textAlign: 对齐样式(当前.对齐[列序]) }}>
                    {渲染行内(格, `单元格-${序}-${行序}-${列序}`)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
    case '引用':
      return (
        <blockquote className="md-quote">
          <p>{渲染行内(当前.行.join('\n'), `引用-${序}`)}</p>
        </blockquote>
      );
    case '分隔线':
      return <hr className="md-divider" />;
  }
}

/** 渲染一行里的粗体、行内代码与链接。 */
function 渲染行内(文本: string, 键前缀: string): ReactNode[] {
  const 结果: ReactNode[] = [];
  let 上次 = 0;
  let 序 = 0;

  for (const 匹配 of 文本.matchAll(行内正则)) {
    const 起点 = 匹配.index ?? 0;
    if (起点 > 上次) {
      结果.push(文本.slice(上次, 起点));
    }
    const 片段 = 匹配[0];
    const 键 = `${键前缀}-${序}`;
    if (片段.startsWith('**')) {
      结果.push(<strong key={键}>{片段.slice(2, -2)}</strong>);
    } else if (片段.startsWith('`')) {
      结果.push(<code key={键}>{片段.slice(1, -1)}</code>);
    } else {
      const 链接匹配 = /^\[([^\]]+)\]\(([^)\s]+)\)$/.exec(片段);
      const 文字 = 链接匹配?.[1] ?? 片段;
      const 目标 = 链接匹配?.[2] ?? '';
      // **仓库里的相对链接在应用里点不动**：手册随包分发，
      // 兄弟文档（开发调试手册、贡献手册）没跟着进包，
      // 点下去只会 404，把应用刷回首页。
      // 这种链接渲染成文字——至少说得清它指向哪个文件。
      if (!/^(https?:|mailto:)/i.test(目标)) {
        结果.push(<span key={键} className="md-link-text">{文字}</span>);
      } else {
        结果.push(
          <a key={键} href={目标} target="_blank" rel="noreferrer">
            {文字}
          </a>,
        );
      }
    }
    上次 = 起点 + 片段.length;
    序 += 1;
  }

  if (上次 < 文本.length) {
    结果.push(文本.slice(上次));
  }
  return 结果;
}

/** 拆表格行：去掉首尾的竖线，按竖线分格。 */
function 拆单元格(行: string): string[] {
  const 去头 = 行.startsWith('|') ? 行.slice(1) : 行;
  const 去尾 = 去头.endsWith('|') ? 去头.slice(0, -1) : 去头;
  return 去尾.split('|').map((格) => 格.trim());
}

/** 这一行是不是表格的分隔行（`|---|---|`）。 */
function 是表格分隔行(行: string): boolean {
  if (!行.startsWith('|')) {
    return false;
  }
  const 格 = 拆单元格(行);
  return 格.length > 0 && 格.every((一格) => /^:?-+:?$/.test(一格.replace(/\s/g, '')));
}

/** 把表格对齐翻成 CSS 的写法。 */
function 对齐样式(对齐: 对齐方式 | undefined): 'left' | 'center' | 'right' {
  if (对齐 === '中') {
    return 'center';
  }
  if (对齐 === '右') {
    return 'right';
  }
  return 'left';
}

/** 拆表格分隔行里的对齐方式。 */
function 拆对齐(行: string): 对齐方式[] {
  return 拆单元格(行).map((格) => {
    const 干净的 = 格.replace(/\s/g, '');
    if (干净的.startsWith(':') && 干净的.endsWith(':')) {
      return '中';
    }
    if (干净的.endsWith(':')) {
      return '右';
    }
    return '左';
  });
}

/**
 * 给标题造一个锚点。
 *
 * 同一个标题出现两次要能分开，所以重复的加序号。
 */
function 唯一标识(文本: string, 已用: Map<string, number>): string {
  const 基础 =
    文本
      .trim()
      .replace(/[^\p{L}\p{N}]+/gu, '-')
      .replace(/^-+|-+$/g, '') || '章节';
  const 次数 = 已用.get(基础) ?? 0;
  已用.set(基础, 次数 + 1);
  return 次数 === 0 ? 基础 : `${基础}-${次数 + 1}`;
}
