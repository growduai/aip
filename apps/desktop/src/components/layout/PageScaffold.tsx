import { NAVIGATION, type PageId } from '../../app/navigation';
import { PAGE_LAYOUTS } from '../../app/pageLayouts';

/**
 * 页面骨架。
 *
 * 标题取自导航定义，说明与区域取自页面布局定义，
 * 保证八个页面的结构一致，且与 `docs/ui.md` §2.2、§2.3 同源。
 */
export function PageScaffold({ pageId }: { pageId: PageId }) {
  const nav = NAVIGATION.find((item) => item.pageId === pageId);
  const layout = PAGE_LAYOUTS.find((item) => item.pageId === pageId);

  if (!nav || !layout) {
    throw new Error(`页面 ${pageId} 缺少导航项或布局定义`);
  }

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">{nav.title}</h1>
        <p className="page-description">{layout.description}</p>
      </header>

      <div className={`page-layout page-layout-${layout.pageId}`}>
        {layout.regions.map((region) => (
          <section key={region} className="page-region" aria-label={region}>
            <h2 className="page-region-title">{region}</h2>
            <p className="page-placeholder">P0 骨架：该区域待后续里程碑实现。</p>
          </section>
        ))}
      </div>
    </div>
  );
}
