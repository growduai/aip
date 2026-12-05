import { TASK_STATUS_LABELS, type TaskHit } from '../../services/model';

/**
 * 命中列表：这个技能或这个工具出现在哪些任务里。
 *
 * **两处来源分开说**：执行上下文里登记过（计划用它）与某一步真的调过它
 * （真的调了它）不是一回事。混成一句「用过」，就是把「计划过」
 * 说成「做过」——界面上的话得跟库里的事实对上。
 *
 * **查不到就说查不到**：出了错显示错误，不拿空列表冒充「没有」。
 */
export function TaskHitList({
  命中,
  错误,
  空话,
}: {
  /** 命中列表。null = 还在查。 */
  命中: TaskHit[] | null;
  /** 查询出错时的说明；空串表示没出错。 */
  错误: string;
  /** 一个都没有时显示的话。 */
  空话: string;
}) {
  if (错误 !== '') {
    return <p className="task-hit-meta">查不到：{错误}</p>;
  }
  if (命中 === null) {
    return <p className="task-hit-meta">正在查…</p>;
  }
  if (命中.length === 0) {
    return <p className="task-hit-meta">{空话}</p>;
  }
  return (
    <ul className="task-hit-list">
      {命中.map((项) => (
        <li key={项.task.task_id} className="task-hit-item">
          <p className="task-hit-title">
            {项.task.task_type} · {TASK_STATUS_LABELS[项.task.status]}
          </p>
          <p className="task-hit-meta">
            {项.task.created_at.slice(0, 10)} ·{' '}
            {项.version === undefined ? '用的版本没登记' : `用的第 ${项.version} 版`}
            {项.executed ? ' · 某一步真的调过它' : ''}
          </p>
        </li>
      ))}
    </ul>
  );
}
