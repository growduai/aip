import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { fetchIdentityDoctor } from '../../services/creation';
import { IdentityDoctorPanel } from './IdentityDoctorPanel';

vi.mock('../../services/creation', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/creation')>();
  return { ...actual, fetchIdentityDoctor: vi.fn() };
});

const 体检mock = vi.mocked(fetchIdentityDoctor);

beforeEach(() => {
  vi.clearAllMocks();
});

describe('形象体检面板', () => {
  it('把 doctor 的报告原样显示出来', async () => {
    体检mock.mockResolvedValue({
      exit_code: 1,
      ready: false,
      lines: ['  --  mascot：不在', '缺 1 处。'],
    });

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    await waitFor(() => {
      // **原样显示**：doctor 那行前面有两个空格，显示时就得还是两个空格。
      expect(
        screen.getByText((_内容, 节点) => 节点?.textContent === '  --  mascot：不在'),
      ).toBeInTheDocument();
    });
    expect(screen.getByText('缺 1 处。')).toBeInTheDocument();
  });

  it('不齐的时候把退出码说清楚', async () => {
    体检mock.mockResolvedValue({
      exit_code: 1,
      ready: false,
      lines: ['缺 1 处。'],
    });

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText(/退出码 1/)).toBeInTheDocument();
  });

  it('齐了就说齐了', async () => {
    体检mock.mockResolvedValue({
      exit_code: 0,
      ready: true,
      lines: ['齐了。'],
    });

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText('齐了')).toBeInTheDocument();
  });

  it('体检的时候说正在体检', async () => {
    // **报告没到手之前不装作体检过了**：界面得说正在体检。
    let 放行: (值: { exit_code: number; ready: boolean; lines: string[] }) => void = () => {};
    体检mock.mockReturnValue(
      new Promise((解决) => {
        放行 = 解决;
      }),
    );

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText('正在体检…')).toBeInTheDocument();

    放行({ exit_code: 0, ready: true, lines: [] });
    await waitFor(() => {
      expect(screen.queryByText('正在体检…')).toBeNull();
    });
  });

  it('体检失败要把原因说出来', async () => {
    体检mock.mockRejectedValue(new Error('没找到 aim'));

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText(/没找到 aim/)).toBeInTheDocument();
  });

  it('没体检之前不显示报告', () => {
    体检mock.mockResolvedValue({ exit_code: 0, ready: true, lines: [] });

    render(<IdentityDoctorPanel />);

    expect(screen.queryByText('齐了')).toBeNull();
    expect(体检mock).not.toHaveBeenCalled();
  });
});
