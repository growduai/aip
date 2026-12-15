/**
 * 空状态：列表什么都没有时，说清「为什么空」与「下一步做什么」
 * （`docs/ui.md` §5.4）。
 *
 * 只摆事实与去处，不替用户做决定：能就地给的动作才挂按钮，
 * 给不了的把去处在说明里写明——「还没有 X」不给去处，用户只能自己猜。
 */
export function EmptyState({
  标题,
  说明,
  动作文案,
  on动作,
}: {
  /** 什么东西没有了，一句话。 */
  标题: string;
  /** 为什么空、下一步去哪——写具体动作，不写「请稍候」。 */
  说明?: string;
  /** 就地能做的动作才给；给了文案就得给 on动作。 */
  动作文案?: string;
  on动作?: () => void;
}) {
  return (
    <div className="empty-state">
      <p className="empty-state-title">{标题}</p>
      {说明 !== undefined ? <p className="empty-state-note">{说明}</p> : null}
      {动作文案 !== undefined && on动作 !== undefined ? (
        <button type="button" className="empty-state-action" onClick={on动作}>
          {动作文案}
        </button>
      ) : null}
    </div>
  );
}
