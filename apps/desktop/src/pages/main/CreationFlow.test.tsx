import { StrictMode } from 'react';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { rerunCreationStep } from '../../services/creation';
import { fetchTaskDetail } from '../../services/task';
import { CreationFlow } from './CreationFlow';

vi.mock('../../services/task', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../services/task')>()),
  fetchTaskDetail: vi.fn(),
}));

vi.mock('../../services/creation', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../services/creation')>()),
  rerunCreationStep: vi.fn(),
  fetchIdentityDoctor: vi.fn(),
}));

const detailMock = vi.mocked(fetchTaskDetail);
const rerunMock = vi.mocked(rerunCreationStep);

/** 一份任务详情。 */
function 详情(步骤: unknown[], 状态 = 'running') {
  return {
    task: { task_id: 't1', status: 状态 },
    steps: 步骤,
    context: null,
    artifacts: [],
  } as never;
}

/** 等一会儿（真定时器——轮询间隔由组件自己定）。 */
async function 等(毫秒: number) {
  // 包在 act 里：等的时候轮询还在改状态，不包会刷 act 警告。
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 毫秒));
  });
}

describe('创作流时间线', () => {
  beforeEach(() => {
    detailMock.mockReset();
    rerunMock.mockReset();
    rerunMock.mockResolvedValue(undefined);
  });

  it('把三步画出来', async () => {
    detailMock.mockResolvedValue(
      详情([
        { seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write', output: '{"doc":"docs/a/b.md"}' },
        { seq: 1, name: '图文编译', status: 'running', tool: 'aid.compile' },
        { seq: 2, name: '成片', status: 'pending', tool: 'aiv.render' },
      ]),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
    expect(screen.getByText('图文编译')).toBeInTheDocument();
    expect(screen.getByText('成片')).toBeInTheDocument();
  });

  it('未配置音色时说实话', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          {
            seq: 2,
            name: '成片',
            status: 'failed',
            tool: 'aiv.render',
            error: '未启用（未配置音色）',
          },
        ],
        'failed',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText(/未配置音色/)).toBeInTheDocument();
  });

  it('重跑之后同一个步骤只画最新的一行', async () => {
    // 重跑是**追加新的步骤行**（应用层的 `重跑步骤`）：
    // 同一个任务里于是有两行「成片」，`seq` 大的那行是这次的。
    detailMock.mockResolvedValue(
      详情([
        { seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write' },
        { seq: 1, name: '图文编译', status: 'completed', tool: 'aid.compile' },
        { seq: 2, name: '成片', status: 'failed', tool: 'aiv.render', error: '第一次没做成' },
        { seq: 4, name: '成片', status: 'completed', tool: 'aiv.render' },
      ], 'completed'),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
    expect(screen.getAllByText('成片')).toHaveLength(1);
    expect(screen.queryByText('第一次没做成')).toBeNull();
  });

  it('完成的步骤显示登记的产物路径，不甩整行 JSON', async () => {
    detailMock.mockResolvedValue({
      task: { task_id: 't1', status: 'running' },
      steps: [
        {
          seq: 0,
          name: '写母稿',
          status: 'completed',
          tool: 'draft.write',
          // 步骤的输出是单行 JSON：整行甩给用户看等于没整理。
          output: '{"doc":"docs/随笔/逻辑解码.md","路径":"/data/works/docs/随笔/逻辑解码.md"}',
        },
      ],
      context: null,
      artifacts: [
        {
          artifact_id: 'art-1',
          person_id: 'p-1',
          task_id: 't1',
          modality: 'text',
          // 登记产物时标题就是步骤名（后端 `登产物` 写的）。
          title: '写母稿',
          path: '/data/works/docs/随笔/逻辑解码.md',
          sha256: null,
          size_bytes: 12,
          mime_type: 'text/markdown',
          content_ir_id: null,
          created_at: '2026-12-05T00:00:00Z',
          updated_at: '2026-12-05T00:00:00Z',
        },
      ],
    } as never);

    render(<CreationFlow taskId="t1" />);
    expect(
      await screen.findByText(/\/data\/works\/docs\/随笔\/逻辑解码\.md/),
    ).toBeInTheDocument();
    expect(document.body.textContent).not.toContain('"doc"');
  });

  it('拉不到进度要说出来，并且不清空已经拿到的步骤', async () => {
    detailMock
      .mockResolvedValueOnce(详情([{ seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write' }]))
      .mockRejectedValue(new Error('数据库锁着'));

    render(<CreationFlow taskId="t1" 间隔毫秒={20} />);
    expect(await screen.findByText('写母稿')).toBeInTheDocument();

    // 拉不到要说出来——界面不能看着像没反应。
    expect(await screen.findByText('读不到进度')).toBeInTheDocument();
    // 但已经拿到的步骤不许被清掉：宁可显示旧的，别把界面清白。
    expect(screen.getByText('写母稿')).toBeInTheDocument();
  });

  it('连着拉不到五次就停轮询，并给一个重试', async () => {
    detailMock.mockRejectedValue(new Error('数据库锁着'));

    render(<CreationFlow taskId="t1" 间隔毫秒={20} />);
    expect(await screen.findByText('读不到进度，已停止轮询')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '重试' })).toBeInTheDocument();

    // 停了就是停了：次数不再增长。
    const 次数 = detailMock.mock.calls.length;
    await 等(150);
    expect(detailMock.mock.calls.length).toBe(次数);
  });

  it('点了重试就重新开始轮询', async () => {
    detailMock.mockRejectedValue(new Error('数据库锁着'));

    render(<CreationFlow taskId="t1" 间隔毫秒={20} />);
    await screen.findByText('读不到进度，已停止轮询');
    const 次数 = detailMock.mock.calls.length;

    await userEvent.click(screen.getByRole('button', { name: '重试' }));

    await waitFor(() => expect(detailMock.mock.calls.length).toBeGreaterThan(次数));
  });

  it('任务到终态就不再轮询', async () => {
    detailMock.mockResolvedValue(
      详情([{ seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write' }], 'completed'),
    );

    render(<CreationFlow taskId="t1" 间隔毫秒={20} />);
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
    await 等(80);

    const 次数 = detailMock.mock.calls.length;
    await 等(120);
    expect(detailMock.mock.calls.length).toBe(次数);
  });

  it('StrictMode 下只跑一个轮询', async () => {
    detailMock.mockResolvedValue(
      详情([{ seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write' }]),
    );

    // StrictMode 会把 effect 跑两遍：清理函数没清干净就会有两个轮询。
    render(
      <StrictMode>
        <CreationFlow taskId="t1" 间隔毫秒={50} />
      </StrictMode>,
    );
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
    await waitFor(() => expect(detailMock.mock.calls.length).toBeGreaterThanOrEqual(2));

    const 基准 = detailMock.mock.calls.length;
    await 等(260);
    const 增长 = detailMock.mock.calls.length - 基准;

    // 一个轮询：260ms / 50ms ≈ 5 次。两个轮询同时跑就是 10 次。
    expect(增长).toBeGreaterThanOrEqual(3);
    expect(增长).toBeLessThanOrEqual(7);
  });

  it('失败的那一步能重跑，重跑要的是流水线里的第几步', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          { seq: 0, name: '写母稿', status: 'completed', tool: 'draft.write' },
          { seq: 1, name: '图文编译', status: 'completed', tool: 'aid.compile' },
          { seq: 2, name: '成片', status: 'failed', tool: 'aiv.render', error: '未启用（未配置音色）' },
          // 重跑追加的那一行：行号接着往下排，画的是这一行。
          { seq: 3, name: '成片', status: 'failed', tool: 'aiv.render', error: '还是没做成' },
        ],
        'failed',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    await userEvent.click(await screen.findByRole('button', { name: '重跑这一步' }));

    // **步序是流水线里的第几步**（0 写母稿、1 图文编译、2 成片），
    // 不是 `task_steps` 里的行号——重跑会追加新行，行号接着往下排，
    // 拿行号去重跑，后端会当成「没有第几步」。
    await waitFor(() => expect(rerunMock).toHaveBeenCalledWith('t1', 2));
  });

  it('重跑过的那一步要看出是第几次', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          { seq: 0, attempt: 1, name: '写母稿', status: 'completed', tool: 'draft.write' },
          // 重跑追加的那一行：尝试号是 2。
          { seq: 3, attempt: 2, name: '写母稿', status: 'completed', tool: 'draft.write' },
        ],
        'completed',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
    // **同名只画一行，但要说得清是第几次**：用户看到的是这一次的结果。
    expect(screen.getByText('第 2 次')).toBeInTheDocument();
  });

  it('依赖说得清上游是谁', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          { seq: 0, attempt: 1, name: '写母稿', status: 'completed', tool: 'draft.write' },
          // **依赖是显式的**：界面上要说得清这一步的上游是谁
          // （`docs/kernel.md` §2.6.2）。
          {
            seq: 1,
            attempt: 1,
            name: '图文编译',
            status: 'running',
            tool: 'aid.compile',
            depends_on: ['写母稿'],
          },
        ],
        'running',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('图文编译')).toBeInTheDocument();
    // **只有有上游的那一步标依赖**：没有上游的不显示「依赖」。
    expect(screen.getAllByText('依赖 写母稿')).toHaveLength(1);
  });

  it('已失效的步骤说实话：上一版不算数', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          { seq: 0, attempt: 1, name: '写母稿', status: 'completed', tool: 'draft.write' },
          // 输入换过了，图文编译上一版的结果不算数。
          { seq: 1, attempt: 1, name: '图文编译', status: 'invalidated', tool: 'aid.compile' },
        ],
        'running',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('图文编译')).toBeInTheDocument();
    expect(screen.getByText('已失效')).toBeInTheDocument();
    expect(screen.getByText('输入换过了，上一版不算数')).toBeInTheDocument();
    // **已失效的那一步也能重跑**：上一版不算数，重跑它才作数。
    expect(screen.getByRole('button', { name: '重跑这一步' })).toBeInTheDocument();
    // **按钮上写清楚会波及到哪**：重跑这一步，依赖它的那几步也跟着跑。
    expect(
      screen.getByTitle('重跑这一步，以及依赖它的那些步骤'),
    ).toBeInTheDocument();
  });

  it('画的是最新一次尝试，不是上一版', async () => {
    detailMock.mockResolvedValue(
      详情(
        [
          { seq: 2, attempt: 1, name: '成片', status: 'failed', tool: 'aiv.render', error: '第一次没做成' },
          { seq: 5, attempt: 2, name: '成片', status: 'completed', tool: 'aiv.render' },
        ],
        'completed',
      ),
    );

    render(<CreationFlow taskId="t1" />);
    expect(await screen.findByText('成片')).toBeInTheDocument();
    expect(screen.queryByText('第一次没做成')).toBeNull();
    expect(screen.getByText('已完成')).toBeInTheDocument();
    expect(screen.getByText('第 2 次')).toBeInTheDocument();
  });
});
