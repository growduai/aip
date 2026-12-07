import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from 'react';

import type { Artifact } from '../../services/model';

/**
 * 作品抽屉的状态。
 *
 * 抽屉是全局面板（`docs/ui.md` §5.6）：顶栏有入口，
 * 创作工坊的「我的作品」也能直接跳进来。
 * 两处要共用同一份状态，所以放在 provider 里。
 */
export interface ArtifactDrawerValue {
  /** 抽屉开着没有。 */
  open: boolean;
  /** 正在看的作品。没选中就是网格视图。 */
  artifact: Artifact | null;
  /** 打开抽屉；给了作品就直接进预览。 */
  openDrawer: (artifact?: Artifact) => void;
  /** 关上抽屉。 */
  closeDrawer: () => void;
}

const ArtifactDrawerContext = createContext<ArtifactDrawerValue | null>(null);

/** 作品抽屉的状态提供者。 */
export function ArtifactDrawerProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [artifact, setArtifact] = useState<Artifact | null>(null);

  const openDrawer = useCallback((下一个?: Artifact) => {
    setArtifact(下一个 ?? null);
    setOpen(true);
  }, []);

  const closeDrawer = useCallback(() => {
    setOpen(false);
  }, []);

  const value = useMemo(
    () => ({ open, artifact, openDrawer, closeDrawer }),
    [open, artifact, openDrawer, closeDrawer],
  );

  return (
    <ArtifactDrawerContext.Provider value={value}>{children}</ArtifactDrawerContext.Provider>
  );
}

/**
 * 取作品抽屉的状态。
 *
 * 没有 provider 就是用错了地方——抽屉是全局的，
 * 不能让某个页面自己造一个。
 */
export function useArtifactDrawer(): ArtifactDrawerValue {
  const value = useContext(ArtifactDrawerContext);
  if (value === null) {
    throw new Error('作品抽屉要在 ArtifactDrawerProvider 里使用');
  }
  return value;
}
