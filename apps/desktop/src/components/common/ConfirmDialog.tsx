import type { ReactNode } from 'react';

type 确认对话框属性 = {
  /** 说什么操作：一句话，界面上以 alertdialog 的名字念出来。 */
  标题: string;
  /** 操作对象与后果：删的是哪一条、删了找不回、恢复会覆盖什么。 */
  说明: ReactNode;
  /** 确认键上的字。缺省「确认」；危险动作写成动词（「删除」「恢复」）。 */
  确认文案?: string;
  /** 确认之后干什么。点了确认键才执行——组件本身不发任何请求。 */
  on确认: () => void;
  /** 取消（点取消键或点遮罩）。什么都不做是合法选择。 */
  on取消: () => void;
};

/**
 * 不可逆操作的确认对话框（docs/ui.md §5.1：不可逆操作一律先确认）。
 *
 * **说清对象与后果再让人点头**：只弹一句「确认？」的框是把责任推给
 * 手速——用户得知道删的是哪一条、恢复会覆盖什么，才谈得上确认。
 * 确认键是危险色，取消键是普通键：错过确认键的代价应该比错过取消键小。
 *
 * **组件本身不发请求**：调 `on确认` 之后干什么、成功失败怎么反馈，
 * 是调用它的页面自己的账——本组件只负责「问一句」。
 */
export function ConfirmDialog({
  标题,
  说明,
  确认文案 = '确认',
  on确认,
  on取消,
}: 确认对话框属性) {
  return (
    <>
      <div className="drawer-backdrop" onClick={on取消} />
      <div className="confirm-dialog" role="alertdialog" aria-label={标题}>
        <h3 className="confirm-dialog-title">{标题}</h3>
        <div className="confirm-dialog-body">{说明}</div>
        <div className="confirm-dialog-actions">
          <button type="button" onClick={on取消}>
            取消
          </button>
          <button type="button" className="confirm-dialog-danger" onClick={on确认}>
            {确认文案}
          </button>
        </div>
      </div>
    </>
  );
}
