import { useEffect, useMemo, useState } from 'react';

import { 解析手册, 渲染手册 } from '../../app/markdown';
import { fetchUserGuide, type UserGuide } from '../../services/help';

/**
 * 用户手册面板：覆盖在当前页面之上的宽面板。
 *
 * 手册**随应用打包**（`tauri.conf.json` 的 `bundle.resources`），
 * 所以这份面板不依赖仓库也不依赖网络——装到哪台机器上，
 * 点开「帮助」看到的就是同一份手册。
 *
 * 左边是目录，右边是正文。目录项指的是正文标题的锚点，
 * 点一下就跳到那一节。
 */
export function UserGuidePanel({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [手册, set手册] = useState<UserGuide | null>(null);
  const [错误, set错误] = useState('');
  const [加载中, set加载中] = useState(false);

  // 打开的时候读一次手册：手册不长，但也不必在应用启动时就读。
  useEffect(() => {
    if (!open) {
      return;
    }
    let 有效 = true;
    set加载中(true);
    void (async () => {
      try {
        const 内容 = await fetchUserGuide();
        if (有效) {
          set手册(内容);
          set错误('');
        }
      } catch (问题: unknown) {
        if (有效) {
          set手册(null);
          set错误(`读用户手册失败：${问题 instanceof Error ? 问题.message : String(问题)}`);
        }
      } finally {
        if (有效) {
          set加载中(false);
        }
      }
    })();
    return () => {
      有效 = false;
    };
  }, [open]);

  const 文档 = useMemo(() => (手册 === null ? null : 解析手册(手册.markdown)), [手册]);

  if (!open) {
    return null;
  }

  return (
    <>
      <div className="drawer-backdrop" onClick={onClose} />
      <aside className="user-guide" role="dialog" aria-label="用户手册">
        <header className="drawer-header">
          <h2 className="drawer-title">{手册?.title ?? '用户手册'}</h2>
          <button type="button" className="drawer-close" onClick={onClose}>
            关闭手册
          </button>
        </header>

        {加载中 ? <p className="drawer-notice">正在读用户手册……</p> : null}
        {错误 !== '' ? <p className="drawer-notice">{错误}</p> : null}

        {文档 !== null ? (
          <div className="user-guide-body">
            <nav className="user-guide-toc" aria-label="手册目录">
              <ul>
                {文档.目录.map((项) => (
                  <li
                    key={项.id}
                    className={`user-guide-toc-item user-guide-toc-level-${项.级别}`}
                  >
                    <a href={`#${项.id}`}>{项.文本}</a>
                  </li>
                ))}
              </ul>
            </nav>

            <div className="user-guide-content">
              {渲染手册(文档)}
              <p className="user-guide-source">正文来源：{手册?.source}</p>
            </div>
          </div>
        ) : null}
      </aside>
    </>
  );
}
