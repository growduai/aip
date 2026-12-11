import { useEffect, useMemo, useRef, useState } from 'react';

import { rerunCreationStep } from '../../services/creation';
import { STEP_STATUS_LABELS, type Artifact, type TaskStep } from '../../services/model';
import { 分步骤, 依赖说明, 尝试号, fetchTaskDetail, type TaskDetail } from '../../services/task';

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

  const 步骤们 = useMemo(
    () => 分步骤(详情?.steps ?? []).map((组) => ({ 步: 组.行, 步序: 组.步序 })),
    [详情],
  );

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
            const 次数 = 尝试号(步);
            const 依赖 = 依赖说明(步);
            return (
              <li key={步.name} className="creation-flow-step">
                <span className="creation-flow-step-name">{步.name}</span>
                {/* **重跑过的那一步要看出是第几次**：同名的好几行，
                    界面上只画最新的那一行，得说清它是第几次跑出来的。 */}
                {次数 > 1 ? (
                  <span className="creation-flow-step-attempt">第 {次数} 次</span>
                ) : null}
                <span className="creation-flow-step-status">
                  {STEP_STATUS_LABELS[步.status]}
                </span>
                {/* **依赖是显式的**：说得清这一步的上游是谁，
                    才知道换输入会波及到哪（`docs/kernel.md` §2.6.2）。 */}
                {依赖 === '' ? null : (
                  <span className="creation-flow-step-depends">{依赖}</span>
                )}
                {步.status === 'invalidated' ? (
                  <span className="creation-flow-step-error">
                    输入换过了，上一版不算数
                  </span>
                ) : null}
                {步.error !== null && 步.error !== '' ? (
                  <span className="creation-flow-step-error">{步.error}</span>
                ) : null}
                {路径 === null ? null : (
                  <span className="creation-flow-artifact">产物：{路径}</span>
                )}
                {步.status === 'failed' || 步.status === 'invalidated' ? (
                  <button
                    type="button"
                    className="creation-flow-rerun"
                    // **按钮上写清楚会波及到哪**：重跑这一步，
                    // 依赖它的那几步也跟着重跑——它们的输入换过了
                    // （`docs/kernel.md` §2.6.2）。不写清楚，
                    // 用户以为只跑一步，回头发现后面几版的结果都不算了。
                    title="重跑这一步，以及依赖它的那些步骤"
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
