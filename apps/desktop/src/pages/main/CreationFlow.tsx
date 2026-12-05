import { useEffect, useMemo, useRef, useState } from 'react';

import { rerunCreationStep } from '../../services/creation';
import type { Artifact, TaskStep } from '../../services/model';
import { fetchTaskDetail, type TaskDetail } from '../../services/task';

/**
 * 创作流时间线。
 *
 * 三步（写母稿 → 图文编译 → 成片）画在**对话流区域里**——
 * 不加导航页、不加区域，主界面的区域数不变。
 *
 * **轮询，不推送**：后端的后台线程跑完一步就落一行，
 * 界面每 800ms 拉一次任务详情，够快，也不占着一条长连接。
 */

/** 轮询间隔（毫秒）。 */
const 轮询毫秒 = 800;

/** 连着拉不到几次就停轮询。 */
const 连败上限 = 5;

/** 任务到这些状态就不再轮询了。 */
const 终态 = ['completed', 'failed', 'cancelled'];

/** 一行步骤：展示哪一行，以及它在流水线里的次序。 */
interface 步骤视图 {
  /** 展示的那一行：同名的行里 `seq` 最大的那行。 */
  步: TaskStep;
  /** 这一步在流水线里的次序（0 起）——重跑要的是它。 */
  步序: number;
}

/**
 * 把步骤行按名字分组。
 *
 * **重跑是追加行**：同一个任务里于是有两行「成片」——旧的那行是上一次的
 * 事实，新的那行才是这次的。画之前先按名字分组，每组只留 `seq` 最大的
 * 那行，不然用户看到两个「成片」，不知道哪个是这次的。
 *
 * **次序取这一组最早的那行的行号**：第一次跑时三步的行号就是 0、1、2，
 * 正好是流水线里的次序；重跑追加的行往后排，不影响它。
 */
function 分组(步们: TaskStep[]): 步骤视图[] {
  const 表 = new Map<string, { 行: TaskStep; 最早: number }>();
  for (const 步 of 步们) {
    const 旧 = 表.get(步.name);
    if (旧 === undefined) {
      表.set(步.name, { 行: 步, 最早: 步.seq });
      continue;
    }
    if (步.seq < 旧.最早) {
      旧.最早 = 步.seq;
    }
    if (步.seq > 旧.行.seq) {
      旧.行 = 步;
    }
  }
  return [...表.values()]
    .sort((一, 二) => 一.最早 - 二.最早)
    .map(({ 行, 最早 }) => ({ 步: 行, 步序: 最早 }));
}

/**
 * 这一步的产物路径。
 *
 * **路径取自产物表，不从步骤输出里猜键**：每一步的产物键不一样
 * （写母稿给「路径」、图文编译给「units」、成片给「片子」），
 * 那是后端的知识，后端登记产物时已经解过一遍输出、把真在磁盘上的
 * 位置写进了产物表。前端再抄一份键，两边必然漂。
 *
 * **产物标题就是步骤名**：登记产物时后端就是这么写的（`登产物`）。
 */
function 产物路径(步: TaskStep, 产物们: Artifact[]): string | null {
  const 登记 = 产物们.find((产物) => 产物.title === 步.name);
  return 登记?.path ?? null;
}

/**
 * 创作流时间线。
 *
 * `间隔毫秒` 是给测试用的：轮询的快慢不该由用例去等真时钟。
 */
export function CreationFlow({
  taskId,
  onRerun,
  间隔毫秒 = 轮询毫秒,
}: {
  taskId: string;
  onRerun?: (seq: number) => void;
  间隔毫秒?: number;
}) {
  const [详情, set详情] = useState<TaskDetail | null>(null);
  /** 这一次拉不到进度（还在轮询）。 */
  const [读不到, set读不到] = useState(false);
  /** 连着拉不到太多次：不轮询了，等人点重试。 */
  const [停了, set停了] = useState(false);
  /** 任务到终态了：不轮询了。 */
  const [到终态了, set到终态了] = useState(false);
  /** 重跑之后加一次，轮询重新开始。 */
  const [轮次, set轮次] = useState(0);
  /** 重跑命令的错。 */
  const [重跑错, set重跑错] = useState('');
  /** 连着失败了几次（只作计数，不触发渲染）。 */
  const 连败 = useRef(0);

  useEffect(() => {
    if (停了 || 到终态了) {
      return;
    }
    // 组件卸了以后不再改状态——StrictMode 会把 effect 跑两遍，
    // 第一遍留下的那个 promise 也得作废。
    let 活着 = true;

    const 拉一次 = async () => {
      try {
        const 明细 = await fetchTaskDetail(taskId);
        if (!活着) {
          return;
        }
        连败.current = 0;
        set读不到(false);
        set详情(明细);
        if (终态.includes(明细.task.status)) {
          set到终态了(true);
        }
      } catch {
        if (!活着) {
          return;
        }
        连败.current += 1;
        // **拉不到要说出来**：后端还在启动、数据库锁着、网络断了都会失败，
        // 界面不能看着像没反应。
        set读不到(true);
        if (连败.current >= 连败上限) {
          // 连着拉不到这么多次就别再撞了——留一句人话，再给个重试。
          set停了(true);
        }
      }
    };

    void 拉一次();
    const 计时器 = window.setInterval(() => {
      void 拉一次();
    }, 间隔毫秒);

    return () => {
      活着 = false;
      // **必须清掉计时器**：不清就会有两个轮询同时跑，
      // 拉两遍任务详情，还可能把状态写回一个已经卸掉的界面。
      window.clearInterval(计时器);
    };
  }, [taskId, 停了, 到终态了, 轮次, 间隔毫秒]);

  const 步骤们 = useMemo(() => 分组(详情?.steps ?? []), [详情]);

  /** 重跑这一步。 */
  const 重跑这一步 = (步序: number) => {
    set重跑错('');
    // 重跑之后任务又跑起来了：把轮询重新开起来，
    // 不然界面停在这儿，用户看着像没反应。
    set到终态了(false);
    set停了(false);
    set读不到(false);
    连败.current = 0;
    set轮次((数) => 数 + 1);

    if (onRerun !== undefined) {
      // 父页面自己发命令（主界面把重跑接到自己的提示上）。
      onRerun(步序);
      return;
    }
    // 没给回调就自己发：这个组件不该只能当摆设用。
    void rerunCreationStep(taskId, 步序).catch((错误: unknown) => {
      set重跑错(错误 instanceof Error ? 错误.message : String(错误));
    });
  };

  /** 重新开始轮询。 */
  const 重试 = () => {
    连败.current = 0;
    set读不到(false);
    set停了(false);
    set轮次((数) => 数 + 1);
  };

  return (
    <section className="creation-flow" aria-label="创作流">
      <h3 className="page-region-subtitle">创作流</h3>

      {步骤们.length === 0 ? null : (
        <ol className="creation-flow-steps">
          {步骤们.map(({ 步, 步序 }) => {
            const 路径 = 步.status === 'completed' ? 产物路径(步, 详情?.artifacts ?? []) : null;
            return (
              <li key={步.name} className="creation-flow-step">
                <span className="creation-flow-step-name">{步.name}</span>
                <span className="creation-flow-step-status">{步.status}</span>
                {步.error !== null && 步.error !== '' ? (
                  <span className="creation-flow-step-error">{步.error}</span>
                ) : null}
                {路径 === null ? null : (
                  <span className="creation-flow-artifact">产物：{路径}</span>
                )}
                {步.status === 'failed' ? (
                  <button
                    type="button"
                    className="creation-flow-rerun"
                    onClick={() => 重跑这一步(步序)}
                  >
                    重跑这一步
                  </button>
                ) : null}
              </li>
            );
          })}
        </ol>
      )}

      {读不到 ? (
        <p className="creation-flow-notice">
          {停了 ? '读不到进度，已停止轮询' : '读不到进度'}
        </p>
      ) : null}

      {停了 ? (
        <button type="button" className="creation-flow-retry" onClick={重试}>
          重试
        </button>
      ) : null}

      {重跑错 !== '' ? <p className="creation-flow-notice">{重跑错}</p> : null}
    </section>
  );
}
