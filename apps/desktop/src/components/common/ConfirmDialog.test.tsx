import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import { ConfirmDialog } from './ConfirmDialog';

describe('确认对话框', () => {
  it('说清对象与后果，取消不触发确认', async () => {
    const on确认 = vi.fn();
    const on取消 = vi.fn();
    render(
      <ConfirmDialog
        标题="删除知识条目"
        确认文案="删除"
        on确认={on确认}
        on取消={on取消}
        说明={
          <>
            将删除「旧笔记」。<strong>删了找不回</strong>。
          </>
        }
      />,
    );

    // **alertdialog 语义**：读屏器把它当对话框念，名字是操作本身。
    const 对话框 = screen.getByRole('alertdialog', { name: '删除知识条目' });
    expect(within(对话框).getByText(/删了找不回/)).toBeInTheDocument();
    expect(within(对话框).getByRole('button', { name: '删除' })).toBeInTheDocument();

    await userEvent.click(within(对话框).getByRole('button', { name: '取消' }));
    expect(on取消).toHaveBeenCalledTimes(1);
    expect(on确认).not.toHaveBeenCalled();
  });

  it('点确认才把动作交回页面', async () => {
    const on确认 = vi.fn();
    const on取消 = vi.fn();
    render(
      <ConfirmDialog
        标题="恢复备份"
        确认文案="恢复"
        on确认={on确认}
        on取消={on取消}
        说明="覆盖当前数据，重启后生效。"
      />,
    );

    await userEvent.click(screen.getByRole('button', { name: '恢复' }));
    expect(on确认).toHaveBeenCalledTimes(1);
    expect(on取消).not.toHaveBeenCalled();
  });

  it('点遮罩等于取消——误触有退路', async () => {
    const on确认 = vi.fn();
    const on取消 = vi.fn();
    render(
      <ConfirmDialog 标题="删除任务记录" on确认={on确认} on取消={on取消} 说明="删了找不回。" />,
    );

    const 遮罩 = document.querySelector('.drawer-backdrop');
    expect(遮罩).not.toBeNull();
    await userEvent.click(遮罩 as Element);

    expect(on取消).toHaveBeenCalledTimes(1);
    expect(on确认).not.toHaveBeenCalled();
  });
});
