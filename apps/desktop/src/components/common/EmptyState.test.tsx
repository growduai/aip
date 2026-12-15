import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import { EmptyState } from './EmptyState';

describe('空状态', () => {
  it('说清为什么空与下一步做什么', () => {
    render(
      <EmptyState 标题="还没有知识条目" 说明="用下面的表单导入第一份知识" />,
    );

    expect(screen.getByText('还没有知识条目')).toBeInTheDocument();
    expect(screen.getByText('用下面的表单导入第一份知识')).toBeInTheDocument();
    // 没给动作就不该有按钮：指路文案与按钮混着出现，读屏器会念两遍去处。
    expect(screen.queryByRole('button')).not.toBeInTheDocument();
  });

  it('就地能做的动作给按钮，点了交回页面', async () => {
    const on动作 = vi.fn();
    render(
      <EmptyState
        标题="没有符合筛选的作品"
        说明="类型或时间筛得太严了"
        动作文案="清掉筛选"
        on动作={on动作}
      />,
    );

    await userEvent.click(screen.getByRole('button', { name: '清掉筛选' }));
    expect(on动作).toHaveBeenCalledTimes(1);
  });
});
