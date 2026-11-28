import { useCallback, useEffect, useState } from 'react';

import { fetchInstanceInfo, type InstanceInfo } from '../services/instance';

/** 实例连接状态。 */
export type InstanceState = 'loading' | 'ready' | 'unavailable' | 'error';

/** 外壳展示用的实例视图。 */
export interface InstanceView {
  state: InstanceState;
  displayName: string;
  statusLabel: string;
  info: InstanceInfo | null;
  /** 重新读一次实例信息（改名之后要刷新）。 */
  reload: () => void;
}

/**
 * 订阅当前实例信息。
 *
 * 四种状态如实映射：加载中、已就绪、未连接桌面端、实例异常。
 */
export function useInstanceInfo(): InstanceView {
  const [view, setView] = useState<Omit<InstanceView, 'reload'>>({
    state: 'loading',
    displayName: '加载中',
    statusLabel: '正在读取实例信息',
    info: null,
  });
  const [序号, set序号] = useState(0);

  useEffect(() => {
    let active = true;

    fetchInstanceInfo()
      .then((info) => {
        if (!active) {
          return;
        }
        if (info === null) {
          setView({
            state: 'unavailable',
            displayName: '未连接',
            statusLabel: '浏览器预览模式',
            info: null,
          });
          return;
        }
        setView({
          state: 'ready',
          displayName: info.displayName,
          statusLabel: '运行中',
          info,
        });
      })
      .catch((error: unknown) => {
        if (!active) {
          return;
        }
        setView({
          state: 'error',
          displayName: '实例异常',
          statusLabel: error instanceof Error ? error.message : String(error),
          info: null,
        });
      });

    return () => {
      active = false;
    };
  }, [序号]);

  const reload = useCallback(() => {
    set序号((当前) => 当前 + 1);
  }, []);

  return { ...view, reload };
}
