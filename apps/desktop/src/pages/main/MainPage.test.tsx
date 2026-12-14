import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  createConversation,
  fetchConversations,
  fetchMessages,
  sendMessage,
} from '../../services/chat';
import { fetchIdentityDoctor, rerunCreationStep, startCreation } from '../../services/creation';
import { proposeSkillFromTask } from '../../services/evolution';
import { getHomeOverview } from '../../services/home';
import { fetchInstanceInfo } from '../../services/instance';
import { fetchMemories } from '../../services/memory';
import { fetchPersona } from '../../services/persona';
import { listSkillVersions, listSkills } from '../../services/skill';
import { fetchTaskDetail, fetchTasks, fetchTasksBySkill } from '../../services/task';
import { MainPage } from './MainPage';

vi.mock('../../services/chat', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/chat')>();
  return {
    ...actual,
    createConversation: vi.fn(),
    fetchConversations: vi.fn(),
    fetchMessages: vi.fn(),
    sendMessage: vi.fn(),
  };
});

vi.mock('../../services/creation', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/creation')>();
  // **三个都得 mock**：留着真函数的话，它一被调到就会去调 Tauri 的
  // `invoke`（jsdom 里没有 `window.__TAURI_INTERNALS__`），测试直接炸。
  return {
    ...actual,
    startCreation: vi.fn(),
    fetchIdentityDoctor: vi.fn(),
    rerunCreationStep: vi.fn(),
  };
});

vi.mock('../../services/evolution', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/evolution')>();
  return { ...actual, proposeSkillFromTask: vi.fn() };
});

vi.mock('../../services/home', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/home')>();
  return { ...actual, getHomeOverview: vi.fn() };
});

vi.mock('../../services/instance', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/instance')>();
  return { ...actual, fetchInstanceInfo: vi.fn() };
});

vi.mock('../../services/memory', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/memory')>();
  return { ...actual, fetchMemories: vi.fn() };
});

vi.mock('../../services/persona', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/persona')>();
  return { ...actual, fetchPersona: vi.fn() };
});

vi.mock('../../services/skill', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/skill')>();
  return { ...actual, listSkills: vi.fn(), listSkillVersions: vi.fn() };
});

vi.mock('../../services/task', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../services/task')>();
  return {
    ...actual,
    fetchTasks: vi.fn(),
    fetchTaskDetail: vi.fn(),
    fetchTasksBySkill: vi.fn(),
  };
});

const conversationsMock = vi.mocked(fetchConversations);
const createMock = vi.mocked(createConversation);
const messagesMock = vi.mocked(fetchMessages);
const sendMock = vi.mocked(sendMessage);
const skillsMock = vi.mocked(listSkills);
const tasksMock = vi.mocked(fetchTasks);
const detailMock = vi.mocked(fetchTaskDetail);
const personaMock = vi.mocked(fetchPersona);
const memoriesMock = vi.mocked(fetchMemories);
const overviewMock = vi.mocked(getHomeOverview);
const instanceMock = vi.mocked(fetchInstanceInfo);
const proposeMock = vi.mocked(proposeSkillFromTask);
const versionsMock = vi.mocked(listSkillVersions);
const bySkillMock = vi.mocked(fetchTasksBySkill);
const startMock = vi.mocked(startCreation);
const rerunMock = vi.mocked(rerunCreationStep);
const doctorMock = vi.mocked(fetchIdentityDoctor);

/** 一段会话。 */
const 会话 = {
  conversation_id: 'c-1',
  person_id: 'v-people-1',
  title: '上一段会话',
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
};

/** 一个跑完的任务。 */
const 任务 = {
  person_id: 'v-people-1',
  task_id: 't-1',
  task_type: 'chat',
  status: 'completed' as const,
  input: '问题',
  current_step: 1,
  error: null,
  retry_count: 0,
  created_at: '2026-11-30T00:00:00Z',
  started_at: null,
  finished_at: null,
};

function 渲染主界面() {
  return render(
    <MemoryRouter>
      <MainPage />
    </MemoryRouter>,
  );
}

describe('主界面', () => {
  beforeEach(() => {
    conversationsMock.mockReset();
    createMock.mockReset();
    messagesMock.mockReset();
    sendMock.mockReset();
    skillsMock.mockReset();
    tasksMock.mockReset();
    detailMock.mockReset();
    personaMock.mockReset();
    memoriesMock.mockReset();
    overviewMock.mockReset();
    instanceMock.mockReset();
    proposeMock.mockReset();
    versionsMock.mockReset();
    bySkillMock.mockReset();
    startMock.mockReset();
    rerunMock.mockReset();
    doctorMock.mockReset();

    startMock.mockResolvedValue('t-creat-1');
    rerunMock.mockResolvedValue(undefined);
    doctorMock.mockResolvedValue({ exit_code: 1, ready: false, lines: ['缺 1 处。'] });

    conversationsMock.mockResolvedValue([会话]);
    createMock.mockResolvedValue(会话);
    messagesMock.mockResolvedValue([]);
    skillsMock.mockResolvedValue([
      {
        skill_id: 's-1',
        display_name: '知识问答',
        description: '答问题',
        input_schema: null,
        output_schema: null,
        permissions: null,
        enabled: true,
        versions: ['v1'],
        task_types: [],
      },
    ]);
    tasksMock.mockResolvedValue([]);
    personaMock.mockResolvedValue(null);
    memoriesMock.mockResolvedValue([]);
    overviewMock.mockResolvedValue({
      person_id: 'v-people-1',
      display_name: 'Growdu',
      positioning: '技术型数字人',
      conversation_count: 7,
      knowledge_count: 12,
      artifact_count: 3,
      growth_score: null,
      growth_trend: [],
      activities: [],
    });
    instanceMock.mockResolvedValue(null);
    versionsMock.mockResolvedValue([
      {
        skill_version_id: 's-1-v1.0.0',
        skill_id: 's-1',
        version: '1.0.0',
        workflow: JSON.stringify({
          task_types: ['chat'],
          steps: [
            { name: '检索知识', tool: 'knowledge.search', input: '{request}' },
            { name: '生成回答', tool: 'expression.generate', input: '{request}' },
          ],
        }),
        enabled: true,
        created_at: '2026-11-30T00:00:00Z',
      },
    ]);
    bySkillMock.mockResolvedValue([]);
    detailMock.mockResolvedValue({
      task: 任务,
      steps: [],
      context: {
        task_id: 't-1',
        persona_release_id: 'r-3',
        knowledge_snapshot_id: 'k-snap-1',
        memory_selection: [],
        skill_versions: [],
        prompt_template_version: 'pt-1',
        provider_id: 'minimax',
        model_id: 'MiniMax-M3.1-Flash',
        model_version: null,
        model_parameters: {},
        tool_versions: [],
        privacy_policy_version: 'pp-1',
        content_ir_id: null,
        created_at: '2026-11-30T00:00:00Z',
      },
      artifacts: [],
    });
  });

  it('左栏列出它会什么与历史', async () => {
    渲染主界面();

    expect(await screen.findByText('知识问答')).toBeInTheDocument();
    expect(await screen.findByText('上一段会话')).toBeInTheDocument();
  });

  it('详情面板每一项都有去编辑入口', async () => {
    渲染主界面();

    await screen.findByText('知识问答');

    const 去编辑 = await screen.findAllByText('去编辑');
    // 人格、知识、记忆、技能——四项。
    expect(去编辑.length).toBe(4);
    const 链接 = 去编辑.map((节点) => 节点.getAttribute('href'));
    // 技能的管理入口在设置页，不在创作工坊——工坊页里根本没有技能。
    expect(链接).toEqual(['/persona', '/knowledge', '/memory', '/settings']);
  });

  it('技能的去编辑落到设置页', async () => {
    渲染主界面();

    await screen.findByText('知识问答');

    // `<dl>` 里 dt 与 dd 是兄弟，不是嵌套。
    const 技能行 = screen.getByText('技能').nextElementSibling;
    expect(技能行).not.toBeNull();
    expect(技能行?.querySelector('a')?.getAttribute('href')).toBe('/settings');
  });

  it('左栏只拉进行中的任务', async () => {
    渲染主界面();

    await waitFor(() => expect(tasksMock).toHaveBeenCalled());
    const 状态 = tasksMock.mock.calls[0][0] as string[] | undefined;
    expect(状态).toBeDefined();
    // 进行中：没跑完的那些。已完成的、已取消的不算。
    expect(状态).toContain('running');
    expect(状态).toContain('paused');
    expect(状态).not.toContain('completed');
    expect(状态).not.toContain('cancelled');
    expect(状态).not.toContain('failed');
  });

  it('成长评分是评测的通过率并带着趋势', async () => {
    overviewMock.mockResolvedValue({
      person_id: 'v-people-1',
      display_name: 'Growdu',
      positioning: '技术型数字人',
      conversation_count: 7,
      knowledge_count: 12,
      artifact_count: 3,
      growth_score: 0.5,
      growth_trend: [0, 1],
      activities: [],
    });
    渲染主界面();

    expect(await screen.findByText('50%')).toBeInTheDocument();
    // 趋势：两次评测，一次没通过一次通过。
    const 趋势 = await screen.findByRole('list', { name: '成长趋势' });
    expect(趋势.children).toHaveLength(2);
  });

  it('详情面板显示它是谁与关键数据', async () => {
    渲染主界面();

    expect(await screen.findByText('Growdu')).toBeInTheDocument();
    expect(screen.getByText('技术型数字人')).toBeInTheDocument();
    // 知识条目数在「它是谁」与「关键数据」两处都要看得见（`docs/ui.md` §4.1.3）。
    expect(screen.getAllByText('12 条')).toHaveLength(2);
    expect(screen.getByText('7')).toBeInTheDocument();
    expect(screen.getByText('还没评过分')).toBeInTheDocument();
  });

  it('详情面板里能体检形象，报告原样显示', async () => {
    渲染主界面();

    // 面板在详情面板这个区域里——**不新增区域**（`docs/ui.md` §2.1 的区域数不变）。
    expect(screen.getByRole('region', { name: '详情面板' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '体检形象' })).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: '体检形象' }));

    expect(await screen.findByText('缺 1 处。')).toBeInTheDocument();
    expect(screen.getByText(/退出码 1/)).toBeInTheDocument();
  });

  it('发过消息后详情面板显示本次用的模型', async () => {
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    // 还没说话时，「本次」是空的——它说的是这一次执行用了什么。
    expect((await screen.findAllByText('尚未发起对话')).length).toBeGreaterThan(0);

    const 输入框 = screen.getByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    expect(await screen.findByText(/minimax \/ MiniMax-M3.1-Flash/)).toBeInTheDocument();
    expect(screen.getByText('r-3')).toBeInTheDocument();
  });

  it('本次显示这次用了哪个技能版本与哪个工具版本', async () => {
    bySkillMock.mockResolvedValue([]);
    detailMock.mockResolvedValue({
      task: 任务,
      steps: [],
      context: {
        task_id: 't-1',
        persona_release_id: 'r-3',
        knowledge_snapshot_id: 'k-snap-1',
        memory_selection: [],
        skill_versions: [{ skill_id: 'knowledge-qa', version: '1.1.0' }],
        prompt_template_version: 'pt-1',
        provider_id: 'minimax',
        model_id: 'MiniMax-M3.1-Flash',
        model_version: null,
        model_parameters: {},
        tool_versions: [{ tool_id: 'knowledge.search', version: '1.0.0' }],
        privacy_policy_version: 'pp-1',
        content_ir_id: null,
        created_at: '2026-11-30T00:00:00Z',
      },
      artifacts: [],
    });
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    const 输入框 = await screen.findByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    // 执行上下文里记着用了哪一版，界面上要看得见。
    // `<dl>` 里标签与值是两个元素，所以查值本身。
    expect(await screen.findByText('knowledge-qa 1.1.0')).toBeInTheDocument();
    expect(screen.getByText('knowledge.search 1.0.0')).toBeInTheDocument();
  });

  it('只有一个输入框', async () => {
    渲染主界面();

    await screen.findByText('知识问答');

    expect(screen.getAllByRole('textbox')).toHaveLength(1);
    expect(screen.getByLabelText('派个活，或说句话')).toBeInTheDocument();
  });

  it('在输入框说话会发出去', async () => {
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    const 输入框 = await screen.findByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await waitFor(() => expect(sendMock).toHaveBeenCalledWith('c-1', '读一遍这个仓库', undefined));
  });

  it('点技能能在详情面板看到契约与版本历史', async () => {
    渲染主界面();

    const 技能按钮 = await screen.findByRole('button', { name: /知识问答/ });
    await userEvent.click(技能按钮);

    expect(await screen.findByText('输入契约')).toBeInTheDocument();
    expect(screen.getByText('输出契约')).toBeInTheDocument();
    expect(screen.getByText('权限')).toBeInTheDocument();
    expect(screen.getByText('版本历史')).toBeInTheDocument();
    // 版本历史里要看得见这一步调了哪个工具。
    expect(screen.getByText(/检索知识/)).toBeInTheDocument();
    expect(screen.getByText(/knowledge.search/)).toBeInTheDocument();
  });

  it('技能详情里列出用它跑过的任务', async () => {
    bySkillMock.mockResolvedValue([
      {
        task: { ...任务, task_id: 't-9', task_type: 'studio' },
        version: '1.2.0',
        executed: false,
      },
    ]);
    渲染主界面();

    const 技能按钮 = await screen.findByRole('button', { name: /知识问答/ });
    await userEvent.click(技能按钮);

    expect(await screen.findByText('用它跑过的任务')).toBeInTheDocument();
    expect(await screen.findByText(/studio · 已完成/)).toBeInTheDocument();
    expect(screen.getByText(/用的第 1.2.0 版/)).toBeInTheDocument();
    expect(bySkillMock).toHaveBeenCalledWith('s-1');
  });

  it('没有任务登记过这个技能时照实说', async () => {
    bySkillMock.mockResolvedValue([]);
    渲染主界面();

    const 技能按钮 = await screen.findByRole('button', { name: /知识问答/ });
    await userEvent.click(技能按钮);

    expect(await screen.findByText('没有任务登记过这个技能。')).toBeInTheDocument();
  });

  it('查技能的任务查不到时说出错，不拿空列表充数', async () => {
    bySkillMock.mockRejectedValue(new Error('数据库锁着'));
    渲染主界面();

    const 技能按钮 = await screen.findByRole('button', { name: /知识问答/ });
    await userEvent.click(技能按钮);

    expect(await screen.findByText(/查不到：数据库锁着/)).toBeInTheDocument();
  });

  it('选中技能后详情面板不再显示它是谁', async () => {
    渲染主界面();

    const 技能按钮 = await screen.findByRole('button', { name: /知识问答/ });
    await userEvent.click(技能按钮);

    expect(await screen.findByText('输入契约')).toBeInTheDocument();
    expect(screen.queryByText('关键数据')).toBeNull();
  });

  it('停用的技能标出来', async () => {
    skillsMock.mockResolvedValue([
      {
        skill_id: 's-1',
        display_name: '知识问答',
        description: '答问题',
        input_schema: null,
        output_schema: null,
        permissions: null,
        enabled: false,
        versions: ['v1'],
        task_types: [],
      },
    ]);
    渲染主界面();

    // 刚沉淀出来的技能是停用的——它不该静默接管正常对话。
    expect(await screen.findByText('停用')).toBeInTheDocument();
  });

  it('能把这次的做法固化成技能提案', async () => {
    proposeMock.mockResolvedValue({
      proposal_id: 'p-1',
      person_id: 'v-people-1',
      scope: 'skill',
      target: 'skill.chat',
      operation: 'set',
      value: '{"task_types":["chat"],"steps":[]}',
      evidence: 't-1',
      rationale: null,
      risk: 'low',
      evaluation_id: null,
      status: 'pending_approval',
      created_at: '2026-11-30T00:00:00Z',
      decided_at: null,
      decided_by: null,
    } as never);
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    const 输入框 = await screen.findByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    const 按钮 = await screen.findByRole('button', { name: '固化为技能' });
    await userEvent.click(按钮);

    await waitFor(() => expect(proposeMock).toHaveBeenCalledWith('t-1'));
    expect(await screen.findByText(/已生成提案/)).toBeInTheDocument();
  });

  it('某一项读不到时其余照常显示', async () => {
    skillsMock.mockRejectedValue(new Error('技能表读不了'));
    渲染主界面();

    expect(await screen.findByText(/读不到：技能/)).toBeInTheDocument();
    expect(await screen.findByText('Growdu')).toBeInTheDocument();
  });

  it('点「用这个技能」后发消息会带上这个技能', async () => {
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    // 先选中技能，再选用它。
    await userEvent.click(await screen.findByRole('button', { name: /知识问答/ }));
    await userEvent.click(await screen.findByRole('button', { name: '用这个技能做下面的活儿' }));

    expect(
      await screen.findByText('当前技能：接下来的活儿用它'),
    ).toBeInTheDocument();
    expect(screen.getByText(/当前技能：知识问答/)).toBeInTheDocument();

    const 输入框 = screen.getByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await waitFor(() => expect(sendMock).toHaveBeenCalled());
    expect(
      sendMock.mock.calls.some((调用) => 调用[2] === 's-1'),
      '发消息要带上选中的技能',
    );
  });

  it('可以取消选用', async () => {
    渲染主界面();

    await userEvent.click(await screen.findByRole('button', { name: /知识问答/ }));
    await userEvent.click(await screen.findByRole('button', { name: '用这个技能做下面的活儿' }));
    expect(screen.getByText(/当前技能：知识问答/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: '不指定' }));
    await waitFor(() => expect(screen.queryByText(/当前技能：知识问答/)).toBeNull());
  });

  it('输入框也能派活', async () => {
    detailMock.mockResolvedValue({
      task: { ...任务, task_id: 't-creat-1', task_type: 'creation', status: 'running' },
      steps: [
        {
          step_id: 't-creat-1-s0',
          task_id: 't-creat-1',
          seq: 0,
          name: '写母稿',
          status: 'completed',
          tool: 'draft.write',
          idempotency_key: null,
          payload: null,
          output: null,
          error: null,
          started_at: null,
          finished_at: null,
        },
      ],
      context: null,
      artifacts: [],
    } as never);
    渲染主界面();

    await screen.findByText('知识问答');

    // 切到「派活」再提交。
    await userEvent.click(screen.getByRole('button', { name: '派活' }));
    const 输入框 = screen.getByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '写一篇讲逻辑解码的文章');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await waitFor(() =>
      expect(startMock).toHaveBeenCalledWith('写一篇讲逻辑解码的文章'),
    );
    // 派出去以后，界面上要看得见这个任务的创作流。
    expect(await screen.findByText('写母稿')).toBeInTheDocument();
  });

  it('默认还是聊天：不切模式就说话，走的是发消息', async () => {
    sendMock.mockResolvedValue({ task: 任务, steps: [], context: null, artifacts: [] } as never);
    渲染主界面();

    const 输入框 = await screen.findByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '读一遍这个仓库');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await waitFor(() => expect(sendMock).toHaveBeenCalled());
    // **派活是新增的一条路，不是把旧的那条换掉**。
    expect(startMock).not.toHaveBeenCalled();
  });

  it('派活失败要说出来', async () => {
    startMock.mockRejectedValue(new Error('这个人还没有生效的人格版本'));
    渲染主界面();

    await screen.findByText('知识问答');

    await userEvent.click(screen.getByRole('button', { name: '派活' }));
    const 输入框 = screen.getByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '写一篇讲逻辑解码的文章');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    // **不许静默**：界面不能看着像没反应。
    expect(await screen.findByText(/派活失败：这个人还没有生效的人格版本/)).toBeInTheDocument();
  });

  it('时间线上失败的那一步能重跑', async () => {
    detailMock.mockResolvedValue({
      task: { ...任务, task_id: 't-creat-1', task_type: 'creation', status: 'failed' },
      steps: [
        {
          step_id: 't-creat-1-s2',
          task_id: 't-creat-1',
          seq: 2,
          name: '成片',
          status: 'failed',
          tool: 'aiv.render',
          idempotency_key: null,
          payload: null,
          output: null,
          error: '未启用（未配置音色）',
          started_at: null,
          finished_at: null,
        },
      ],
      context: null,
      artifacts: [],
    } as never);
    渲染主界面();

    await screen.findByText('知识问答');

    await userEvent.click(screen.getByRole('button', { name: '派活' }));
    const 输入框 = screen.getByLabelText('派个活，或说句话');
    await userEvent.type(输入框, '写一篇讲逻辑解码的文章');
    await userEvent.click(screen.getByRole('button', { name: '发送' }));

    await userEvent.click(await screen.findByRole('button', { name: '重跑这一步' }));

    // 重跑要的是这条流水线里的第几步：成片是第三步，序从 0 起是 2。
    await waitFor(() => expect(rerunMock).toHaveBeenCalledWith('t-creat-1', 2));
  });

  it('数字人的回复按 Markdown 渲染，我发的原样', async () => {
    messagesMock.mockResolvedValue([
      {
        message_id: 'm-1',
        conversation_id: 'c-1',
        role: 'assistant',
        content: '## 逻辑解码\n\n正文一段',
        citations: [],
        task_id: null,
        seq: 1,
        created_at: '2026-01-01T00:00:00Z',
      },
      {
        message_id: 'm-2',
        conversation_id: 'c-1',
        role: 'user',
        content: '**问一下**',
        citations: [],
        task_id: null,
        seq: 2,
        created_at: '2026-01-01T00:01:00Z',
      },
    ]);

    渲染主界面();

    // **回复按 Markdown 渲染**：与对话页同一套受控子集。
    expect(
      await screen.findByRole('heading', { level: 2, name: '逻辑解码' }),
    ).toBeInTheDocument();
    // **我发的原样**：纯文本，星号不变成加粗。
    expect(await screen.findByText('**问一下**')).toBeInTheDocument();
  });

  it('最近活动显示数字人创建与记忆写入', async () => {
    overviewMock.mockResolvedValue({
      person_id: 'v-people-1',
      display_name: 'Growdu',
      positioning: '技术型数字人',
      conversation_count: 7,
      knowledge_count: 12,
      artifact_count: 3,
      growth_score: null,
      growth_trend: [],
      activities: [
        { kind: 'memory', title: '记忆已写入', happened_at: '2026-01-02T00:00:00Z' },
        { kind: 'persona', title: '数字人已创建', happened_at: '2026-01-01T00:00:00Z' },
      ],
    });

    渲染主界面();

    expect(await screen.findByText('记忆已写入')).toBeInTheDocument();
    expect(screen.getByText('数字人已创建')).toBeInTheDocument();
  });
});
