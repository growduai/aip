import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';

import { GlobalInput } from '../../components/layout/GlobalInput';
import { IdentityDoctorPanel } from '../../components/panels/IdentityDoctorPanel';
import { 格式化版本列表 } from '../../app/executionVersions';
import { 渲染正文 } from '../../app/markdown';
import { fetchConversations, type Conversation } from '../../services/chat';
import { rerunCreationStep, startCreation } from '../../services/creation';
import { proposeSkillFromTask } from '../../services/evolution';
import { getHomeOverview, type HomeOverview } from '../../services/home';
import { fetchInstanceInfo } from '../../services/instance';
import { fetchMemories } from '../../services/memory';
import { fetchPersona, type PersonaDetail } from '../../services/persona';
import { listSkillVersions, listSkills, type SkillView } from '../../services/skill';
import { fetchTasks, fetchTasksBySkill } from '../../services/task';
import type { Task, TaskHit, TaskStatus } from '../../services/model';
import type { SkillVersion } from '../../services/model';
import { MessageFeedback } from '../chat/MessageFeedback';
import { CreationFlow } from './CreationFlow';
import { SkillDetail } from './SkillDetail';
import { useChat } from '../chat/useChat';

/**
 * 「进行中的任务」指哪些状态。
 *
 * 没跑完的都算：跑着的、等着工具的、待审核的、暂停的。
 * 跑完的、失败的、取消的、驳回的、归档的都不算——
 * 那些是历史，不是「进行中」。列全了等于没分类。
 */
const 进行中状态: TaskStatus[] = [
  'created',
  'validating',
  'pending',
  'running',
  'waiting_tool',
  'reviewing',
  'paused',
];

/**
 * 主界面。
 *
 * 依据 `docs/ui.md` §2.1 与
 * `docs/superpowers/specs/2026-11-30-ui-stage-a-prime-landing.md`：
 * 主界面是枢纽——派活、提问、批提案都从这里发生。
 *
 * 三块：
 *
 * - **左栏**：「它会什么」（技能）与「历史」（会话、进行中的任务、最近活动）
 * - **对话流**：消息、创作流时间线与全局唯一输入框
 *   （输入框有两种去处：派活／聊天，默认聊天）
 * - **详情面板**：「它是谁」（只读快照 + 「去编辑」）、关键数据与「本次」
 *
 * **详情页保留表单**：主界面解决「该去哪一页」，不解决「怎么改数据」。
 * 改数据仍在详情页里改——那是精确编辑，比让模型把自然语言转译成字段值
 * 靠谱得多。想直接说也行（「把立场改得更谨慎」），但那是补充，不是唯一入口。
 */
export function MainPage() {
  /** 当前技能：接下来的活儿用它。null = 不指定，按任务类型挑。 */
  const [当前技能, set当前技能] = useState<string | null>(null);
  const chat = useChat(当前技能);
  const [技能, set技能] = useState<SkillView[]>([]);
  const [会话列表, set会话列表] = useState<Conversation[]>([]);
  const [任务列表, set任务列表] = useState<Task[]>([]);
  const [人格, set人格] = useState<PersonaDetail | null>(null);
  const [概览, set概览] = useState<HomeOverview | null>(null);
  const [记忆条数, set记忆条数] = useState(0);
  const [运行状态, set运行状态] = useState('读取中');
  const [提示, set提示] = useState('');
  const [沉淀提示, set沉淀提示] = useState('');
  /** 选中的技能：null 表示没选，右栏显示「它是谁」。 */
  const [选中技能, set选中技能] = useState<string | null>(null);
  const [版本列表, set版本列表] = useState<SkillVersion[]>([]);
  /** 这个技能跑过哪些任务：null = 还在查。 */
  const [技能任务, set技能任务] = useState<TaskHit[] | null>(null);
  /** 查技能任务时的错误：查不到就说查不到，不显示空列表充数。 */
  const [技能任务错误, set技能任务错误] = useState('');
  /**
   * 输入框的两种去处：派活，还是聊天。
   *
   * **默认是聊天**：今天的提交就是聊天，既有行为一个字不改；
   * 派活是新增的一条路，不是把旧的那条换掉。
   */
  const [输入模式, set输入模式] = useState<'派活' | '聊天'>('聊天');
  /** 当前这次创作的任务标识：null = 没在创作。 */
  const [创作任务标识, set创作任务标识] = useState<string | null>(null);

  useEffect(() => {
    let active = true;

    void (async () => {
      // 一项读不到不该把整块面板变成空的：哪项读得到就显示哪项，
      // 读不到的记下来说一声。
      const [技能结果, 会话结果, 任务结果, 人格结果, 概览结果, 记忆结果, 实例结果] =
        await Promise.allSettled([
          // 全部列出来：停用的（刚沉淀的）也得看得见。
          listSkills(false),
          fetchConversations(),
          // 只拉进行中的：这一栏叫「进行中的任务」，列全量就名不副实。
          fetchTasks(进行中状态),
          fetchPersona(),
          getHomeOverview(),
          fetchMemories(),
          fetchInstanceInfo(),
        ]);
      if (!active) {
        return;
      }

      const 读不到: string[] = [];
      if (技能结果.status === 'fulfilled') set技能(技能结果.value);
      else 读不到.push('技能');
      if (会话结果.status === 'fulfilled') set会话列表(会话结果.value);
      else 读不到.push('会话');
      if (任务结果.status === 'fulfilled') set任务列表(任务结果.value);
      else 读不到.push('任务');
      if (人格结果.status === 'fulfilled') set人格(人格结果.value);
      else 读不到.push('人格');
      if (概览结果.status === 'fulfilled') set概览(概览结果.value);
      else 读不到.push('概览');
      if (记忆结果.status === 'fulfilled') set记忆条数(记忆结果.value.length);
      else 读不到.push('记忆');
      if (实例结果.status === 'fulfilled') {
        set运行状态(实例结果.value === null ? '未连接桌面端' : '运行中');
      } else {
        set运行状态(实例结果.reason instanceof Error ? 实例结果.reason.message : '读不到');
      }

      if (读不到.length > 0) {
        set提示(`读不到：${读不到.join('、')}`);
      }
    })();

    return () => {
      active = false;
    };
  }, []);

  // 选中技能才去读它的版本历史——没人点的时候不查。
  useEffect(() => {
    if (选中技能 === null) {
      set版本列表([]);
      return;
    }
    let active = true;
    void (async () => {
      try {
        const 版本 = await listSkillVersions(选中技能);
        if (active) {
          set版本列表(版本);
        }
      } catch (错误) {
        if (active) {
          set提示(`读取技能版本失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
        }
      }
    })();
    return () => {
      active = false;
    };
  }, [选中技能]);

  // 选中技能才去查它跑过哪些任务——没人点的时候不查。
  useEffect(() => {
    if (选中技能 === null) {
      set技能任务(null);
      set技能任务错误('');
      return;
    }
    let active = true;
    void (async () => {
      try {
        const 命中 = await fetchTasksBySkill(选中技能);
        if (active) {
          set技能任务(命中);
          set技能任务错误('');
        }
      } catch (错误) {
        if (active) {
          set技能任务(null);
          set技能任务错误(错误 instanceof Error ? 错误.message : String(错误));
        }
      }
    })();
    return () => {
      active = false;
    };
  }, [选中技能]);

  const 上下文 = chat.detail?.context ?? null;

  /**
   * 把这次的做法沉淀成技能。
   *
   * **不自动入库**：这一步只生成一条提案，要去进化页批准、发布。
   */
  const 固化为技能 = async (taskId: string) => {
    if (taskId === '') {
      return;
    }
    set沉淀提示('');
    try {
      const 提案 = await proposeSkillFromTask(taskId);
      set沉淀提示(`已生成提案 ${提案.proposal_id}，去进化页批准后才算数。`);
    } catch (错误) {
      set沉淀提示(
        `生成提案失败：${错误 instanceof Error ? 错误.message : String(错误)}`,
      );
    }
  };
  const 名字 = 概览?.display_name ?? 人格?.contract.identity.display_name ?? '';

  /**
   * 派活：起一个创作任务。
   *
   * **失败要说出来**：界面不能看着像没反应。
   */
  const 派活 = async (文本参数: string) => {
    const 文本 = 文本参数.trim();
    if (文本 === '') {
      return;
    }
    try {
      set创作任务标识(await startCreation(文本));
      chat.setInput('');
    } catch (错误) {
      set提示(`派活失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  };

  /**
   * 重跑某一步。
   *
   * `seq` 是这条流水线里的第几步（0 写母稿、1 图文编译、2 成片）。
   */
  const 重跑某步 = (seq: number) => {
    if (创作任务标识 === null) {
      return;
    }
    void rerunCreationStep(创作任务标识, seq).catch((错误: unknown) => {
      set提示(`重跑失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    });
  };

  return (
    <div className="page page-main">
      <header className="page-header">
        <h1 className="page-title">工作台</h1>
        <p className="page-description">
          给它派活、提问、看它这次用了什么；人格、知识、记忆随时可展开改。
        </p>
      </header>

      <div className="page-layout page-layout-main">
        <section className="page-region" aria-label="左栏">
          <h2 className="page-region-title">左栏</h2>

          <h3 className="page-region-subtitle">它会什么</h3>
          {技能.length === 0 ? (
            <p className="main-empty">还没有技能。</p>
          ) : (
            <ul className="main-skill-list">
              {技能.map((一项) => (
                <li key={一项.skill_id}>
                  <button
                    type="button"
                    aria-pressed={选中技能 === 一项.skill_id}
                    onClick={() =>
                      set选中技能(选中技能 === 一项.skill_id ? null : 一项.skill_id)
                    }
                  >
                    <span className="main-skill-name">{一项.display_name}</span>
                    <span className="main-skill-version">{一项.versions[0] ?? 'v1'}</span>
                    {一项.enabled ? null : (
                      <span className="main-skill-state">停用</span>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          )}

          <h3 className="page-region-subtitle">历史</h3>
          <ul className="main-history-list">
            {会话列表.map((会话) => (
              <li key={会话.conversation_id}>
                <button
                  type="button"
                  aria-pressed={chat.current === 会话.conversation_id}
                  onClick={() => void chat.切换会话(会话.conversation_id)}
                >
                  {会话.title ?? '未命名会话'}
                </button>
              </li>
            ))}
          </ul>
          {任务列表.length > 0 ? (
            <>
              <h4 className="page-region-subtitle">进行中的任务</h4>
              <ul className="main-history-list">
                {任务列表.map((任务) => (
                  <li key={任务.task_id}>{任务.task_type}</li>
                ))}
              </ul>
            </>
          ) : null}
          {(概览?.activities ?? []).length > 0 ? (
            <>
              <h4 className="page-region-subtitle">最近活动</h4>
              <ul className="main-history-list">
                {(概览?.activities ?? []).slice(0, 5).map((活动) => (
                  <li key={`${活动.kind}-${活动.title}-${活动.happened_at}`}>
                    {活动.title}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
        </section>

        <section className="page-region" aria-label="对话流">
          <h2 className="page-region-title">对话流</h2>

          {提示 !== '' ? <p className="chat-notice">{提示}</p> : null}
          {chat.notice !== '' ? <p className="chat-notice">{chat.notice}</p> : null}

          <ul className="chat-messages">
            {chat.messages.map((消息) => (
              <li key={消息.message_id} className={`chat-message chat-message-${消息.role}`}>
                <p className="chat-message-role">{消息.role === 'user' ? '我' : '数字人'}</p>
                {消息.role === 'assistant' ? (
                  // **回复按 Markdown 渲染**：与对话页同一套受控子集
                  // （ui.md §4.2.3）——主界面是同一个会话，没道理两副面孔。
                  <div className="chat-message-content chat-message-markdown">
                    {渲染正文(消息.content)}
                  </div>
                ) : (
                  <p className="chat-message-content">{消息.content}</p>
                )}
                {消息.citations.length > 0 ? (
                  <p className="chat-message-citations">
                    引用：{消息.citations.map((claim) => claim.knowledge_id).join('、')}
                  </p>
                ) : null}
                {消息.role === 'assistant' && chat.current !== null ? (
                  <MessageFeedback message={消息} conversationId={chat.current} />
                ) : null}
              </li>
            ))}
          </ul>

          {创作任务标识 !== null ? (
            <CreationFlow taskId={创作任务标识} onRerun={重跑某步} />
          ) : null}

          {当前技能 !== null ? (
            <p className="main-current-skill">
              当前技能：{技能.find((一项) => 一项.skill_id === 当前技能)?.display_name ?? 当前技能}
              <button type="button" onClick={() => set当前技能(null)}>
                不指定
              </button>
            </p>
          ) : null}

          <div className="main-input-modes" role="group" aria-label="输入框的去处">
            <button
              type="button"
              aria-pressed={输入模式 === '派活'}
              onClick={() => set输入模式('派活')}
            >
              派活
            </button>
            <button
              type="button"
              aria-pressed={输入模式 === '聊天'}
              onClick={() => set输入模式('聊天')}
            >
              聊天
            </button>
          </div>

          <GlobalInput
            id="main-input"
            label="派个活，或说句话"
            placeholder="让它读一个仓库、写一篇文章，或者只是问一句"
            value={chat.input}
            onChange={chat.setInput}
            onSubmit={(event) => {
              // **同一个输入框有两种去处**：派活，还是聊天。
              if (输入模式 === '派活') {
                event.preventDefault();
                void 派活(chat.input);
                return;
              }
              void chat.发送(event);
            }}
            sending={chat.sending}
          />
        </section>

        <section className="page-region" aria-label="详情面板">
          <h2 className="page-region-title">详情面板</h2>

          {选中技能 !== null ? (
            <SkillDetail
              技能={技能.find((一项) => 一项.skill_id === 选中技能) ?? 技能[0]}
              版本列表={版本列表}
              任务命中={技能任务}
              任务错误={技能任务错误}
              正在用={当前技能 === 选中技能}
              onUse={() => set当前技能(选中技能)}
            />
          ) : (
            <>
          <h3 className="page-region-subtitle">它是谁</h3>
          <dl className="main-detail">
            <dt>名字</dt>
            <dd>{名字 === '' ? '还没有数字人' : 名字}</dd>

            <dt>定位</dt>
            <dd>{概览?.positioning === '' ? '还没有定位' : 概览?.positioning ?? '—'}</dd>

            <dt>运行状态</dt>
            <dd>{运行状态}</dd>

            <dt>人格</dt>
            <dd>
              {人格?.contract.identity.display_name ?? '还没有人格'}
              <Link to="/persona">去编辑</Link>
            </dd>

            <dt>知识</dt>
            <dd>
              {概览?.knowledge_count ?? 0} 条
              <Link to="/knowledge">去编辑</Link>
            </dd>

            <dt>记忆</dt>
            <dd>
              {记忆条数} 条
              <Link to="/memory">去编辑</Link>
            </dd>

            <dt>技能</dt>
            <dd>
              {技能.length} 个
              <Link to="/settings">去编辑</Link>
            </dd>
          </dl>

          <h3 className="page-region-subtitle">形象体检</h3>
          <IdentityDoctorPanel />

          <h3 className="page-region-subtitle">关键数据</h3>
          <dl className="main-detail">
            <dt>对话次数</dt>
            <dd>{概览?.conversation_count ?? '—'}</dd>

            <dt>知识条目数量</dt>
            <dd>{概览?.knowledge_count ?? 0} 条</dd>

            <dt>创作产物</dt>
            <dd>{概览?.artifact_count ?? '—'}</dd>

            <dt>成长评分</dt>
            <dd>{成长评分(概览)}</dd>
          </dl>

          {(概览?.growth_trend ?? []).length > 0 ? (
            <ul className="main-growth-trend" aria-label="成长趋势">
              {(概览?.growth_trend ?? []).map((值, 下标) => (
                <li
                  key={`${下标}-${值}`}
                  className="main-growth-trend-item"
                  data-passed={值 >= 1 ? 'yes' : 'no'}
                  aria-label={`第 ${下标 + 1} 次评测${值 >= 1 ? '通过' : '未通过'}`}
                />
              ))}
            </ul>
          ) : null}

          <h3 className="page-region-subtitle">本次</h3>
          <dl className="main-detail">
            <dt>模型</dt>
            <dd>
              {上下文
                ? `${上下文.provider_id} / ${上下文.model_id}${
                    上下文.model_version ? ` / ${上下文.model_version}` : ''
                  }`
                : '尚未发起对话'}
            </dd>

            <dt>人格版本</dt>
            <dd>{上下文?.persona_release_id ?? '尚未发起对话'}</dd>

            <dt>技能版本</dt>
            <dd>
              {上下文
                ? 格式化版本列表(上下文.skill_versions, (项) => 项.skill_id)
                : '尚未发起对话'}
            </dd>

            <dt>工具版本</dt>
            <dd>
              {上下文
                ? 格式化版本列表(上下文.tool_versions, (项) => 项.tool_id)
                : '尚未发起对话'}
            </dd>

            <dt>引用知识</dt>
            <dd>
              {chat.引用.length > 0
                ? chat.引用.map((claim) => claim.knowledge_id).join('、')
                : '本次回答没有引用'}
            </dd>
          </dl>

          {上下文 ? (
            <>
              <h3 className="page-region-subtitle">这次学会的</h3>
              <p className="main-hint">
                这一次的做法可以沉淀成技能。沉淀要人点头——先出一条提案，
                去进化页批准。
              </p>
              <button
                type="button"
                className="main-learn-button"
                onClick={() => void 固化为技能(chat.detail?.task.task_id ?? '')}
              >
                固化为技能
              </button>
              {沉淀提示 !== '' ? <p className="main-hint">{沉淀提示}</p> : null}
            </>
          ) : null}
            </>
          )}
        </section>
      </div>
    </div>
  );
}

/**
 * 成长评分的显示。
 *
 * 成长评分 = 评测的**门禁通过率**（`docs/ui.md` §4.1.3、§4.7.5），
 * 跟进化页的「评测通过率」是同一个数。
 *
 * 没评测过就说没评过分，不拿零分充数——零分看着像「很差」，
 * 其实只是「还没测」。
 */
function 成长评分(概览: HomeOverview | null): string {
  if (概览 === null) {
    return '—';
  }
  if (概览.growth_score === null) {
    return '还没评过分';
  }
  return `${Math.round(概览.growth_score * 100)}%`;
}
