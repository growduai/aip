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

  it('带同步报告时显示同步了什么', async () => {
    // **报告是「已同步」的依据**：同步的是哪一版人、省略了什么，
    // 界面要如实转述——不自己编一套口径。
    体检mock.mockResolvedValue({
      exit_code: 1,
      ready: false,
      lines: ['缺 1 处。'],
      bundle: {
        schema: 'identity.bundle/1',
        bundle_digest: 'abcdef1234567890',
        aim_schema: 3,
        persona: { person_id: 'someone', release_id: 'release-9' },
        mapped: [{ field: 'voice.voice_id', from: 'assets(声音).voice_id' }],
        omitted: [{ field: 'look', reason: '契约里没有——可选，缺了成片会降级' }],
        assets: [
          {
            asset_id: 'voice-main',
            kind: 'voice',
            version: 2,
            checksum: 'sha256:…',
          },
        ],
        doctor: { exit_code: 1, ready: false },
      },
    });

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText(/同步于人格 release-9/)).toBeInTheDocument();
    expect(screen.getByText(/摘要 abcdef12/)).toBeInTheDocument();
    expect(screen.getByText(/省略 1/)).toBeInTheDocument();
    expect(screen.getByText(/look：契约里没有/)).toBeInTheDocument();
  });

  it('后端没写成报告时如实说不算同步完成', async () => {
    // **没有报告不能称为「已同步」**（§2.9.1）：界面不说体面的假话。
    体检mock.mockResolvedValue({
      exit_code: 0,
      ready: true,
      lines: ['齐了。'],
    });

    render(<IdentityDoctorPanel />);
    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(
      await screen.findByText(/同步报告没写成——这次同步不能算完成/),
    ).toBeInTheDocument();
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
