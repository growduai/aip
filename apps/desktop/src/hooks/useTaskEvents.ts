import { useEffect } from 'react';
import type { UnlistenFn } from '@tauri-apps/api/event';

import {
  订阅任务事件,
  type 任务事件载荷,
  type 事件名,
} from '../services/events';

/**
 * 订阅任务的进程事件。
 *
 * 依据 `docs/kernel.md` §9.2：长任务不能依赖一次 Command 同步返回结果，
 * 过程靠事件说。任务在后台跑的时候，界面靠这些事件刷新。
 *
 * **事件只负责通知**（`docs/kernel.md` §2.6.3）：拿到事件只说明「有动静了」，
 * 真正说了算的仍然是 SQLite 里的状态——所以回调里要重新读，
 * 别拿事件里的字段当事实。
 *
 * 回调要稳定（用 `useCallback` 包一下）：变了就重新订阅，
 * 事件会在订阅与退订的间隙里丢掉。
 */
export function useTaskEvents(
  回调: (名字: 事件名, 载荷: 任务事件载荷) => void,
): void {
  useEffect(() => {
    let 活着 = true;
    let 退订: UnlistenFn[] = [];

    void 订阅任务事件((名字, 载荷) => {
      if (活着) {
        回调(名字, 载荷);
      }
    })
      .then((列表) => {
        // 退订已经发生了：刚订阅上的这几个得马上退掉，
        // 不然回调会一直挂在旧页面上。
        if (活着) {
          退订 = 列表;
        } else {
          列表.forEach((退) => 退());
        }
      })
      .catch(() => {
        // 订阅不上就不订阅：界面少了个提示，不该把整页拖垮。
      });

    return () => {
      活着 = false;
      退订.forEach((退) => 退());
    };
  }, [回调]);
}
