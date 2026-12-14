import { useCallback, useEffect, useState } from 'react';

import { useArtifactDrawer } from '../../app/providers/ArtifactDrawerProvider';
import { 格式化版本列表 } from '../../app/executionVersions';
import { 渲染正文 } from '../../app/markdown';
import {
  createStudioTask,
  expressMultimodal,
  fetchArtifacts,
  listIdentityAssets,
  runStudioTask,
  saveVoiceAsset,
  type MultimodalRun,
  type StudioRun,
} from '../../services/studio';
import { fetchPersonaVersions, type PersonaVersion } from '../../services/persona';
import { fetchKnowledgeItems } from '../../services/knowledge';
import { listModelProfiles } from '../../services/settings';
import { useTaskEvents } from '../../hooks/useTaskEvents';
import { ConfirmDialog } from '../../components/common/ConfirmDialog';
import {
  cancelTask,
  deleteTask,
  fetchRecoveryPlans,
  fetchTaskDetail,
  fetchTasks,
  分步骤,
  依赖说明,
  尝试号,
  pauseTask,
  recoverTask,
  resumeTask,
  retryTask,
  type RecoveryPlan,
  type TaskDetail,
} from '../../services/task';
import {
  STEP_STATUS_LABELS,
  TASK_STATUS_LABELS,
  type Artifact,
  type IdentityAsset,
  type MemoryKind,
  type ModelProfile,
  type Modality,
  type Task,
  type TaskExecutionOptions,
} from '../../services/model';

/**
 * 能力卡片。
 *
 * 每张卡片是一种创作形式，绑定了这次默认要产出的模态。
 * P5 之后四种都真的能出活，不再标「待支持」。
 */
const CAPABILITIES: {
  id: string;
  label: string;
  hint: string;
  modalities: Modality[];
}[] = [
  { id: 'article', label: '文章创作', hint: '技术文章 · 教程 · 报告', modalities: ['text'] },
  { id: 'script', label: '视频脚本', hint: '分镜 · 口播稿', modalities: ['text', 'video'] },
  { id: 'audio', label: '音频生成', hint: '播客 · 数字人声音', modalities: ['text', 'audio'] },
  { id: 'image', label: '图像创作', hint: '封面 · 插图', modalities: ['text', 'image'] },
];

/** 可以勾选的表达模态。 */
const MODALITY_OPTIONS: { value: Modality; label: string }[] = [
  { value: 'text', label: '文本' },
  { value: 'image', label: '图像' },
  { value: 'audio', label: '音频' },
  { value: 'video', label: '视频' },
];

/** 记忆类型选项：六类，与领域层一一对应。 */
const 记忆类型选项: { value: MemoryKind; label: string }[] = [
  { value: 'preference', label: '偏好' },
  { value: 'experience', label: '经验' },
  { value: 'project', label: '项目背景' },
  { value: 'context', label: '长期上下文' },
  { value: 'interaction', label: '交互经验' },
  { value: 'reflection', label: '自省记录' },
];

/** 模态标签。 */
const MODALITY_LABELS: Record<Modality, string> = {
  text: '文本',
  image: '图像',
  audio: '音频',
  video: '视频',
  document: '文档',
};

/** 作品时间筛选。 */
type TimeFilter = 'all' | '7d' | '30d';

/** 作品时间筛选的可选项。 */
const TIME_OPTIONS: { value: TimeFilter; label: string }[] = [
  { value: 'all', label: '全部时间' },
  { value: '7d', label: '最近 7 天' },
  { value: '30d', label: '最近 30 天' },
];

/**
 * 创作工坊页面。
 *
 * 布局依据 `docs/ui.md` §4.6：上方能力卡片，中间创作任务，底部我的作品。
 * 任务管理按 §4.6.4：查看详情、暂停、继续、取消、重试、删除任务记录。
 *
 * 产出有两条路：
 *
 * - 只勾了文本模态 → 走创作任务流（可暂停、重试、恢复）。
 * - 勾了文本以外的模态 → 走多模态表达，一次产出多种模态，
 *   它们共享同一份内容中间层（`docs/kernel.md` §13.6）。
 */
export function StudioPage() {
  const { openDrawer } = useArtifactDrawer();
  const [tasks, setTasks] = useState<Task[]>([]);
  const [artifacts, setArtifacts] = useState<Artifact[]>([]);
  const [assets, setAssets] = useState<IdentityAsset[]>([]);
  // 声音参数（音色标识 / 音调 / 语速 / 情绪）。
  //
  // **存在组件里，不另设一份状态**：输入框的值就是当前这一版的值，
  // 存完再读回来覆盖——界面显示的永远是最新的那一版。
  const [voiceId, setVoiceId] = useState('');
  const [pitch, setPitch] = useState('');
  const [speed, setSpeed] = useState('');
  const [emotion, setEmotion] = useState('');
  const [savingVoice, setSavingVoice] = useState(false);
  const [capability, setCapability] = useState('article');
  const [modalities, setModalities] = useState<Modality[]>(['text']);
  const [scopes, setScopes] = useState('');
  const [input, setInput] = useState('');
  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState('');
  // **删除不可逆，先确认**（docs/ui.md §5.1）：任务记录删了，
  // 它的输出与溯源在列表里就没了——先说清删的是哪一条。
  const [待删任务, set待删任务] = useState<Task | null>(null);
  const [run, setRun] = useState<StudioRun | null>(null);
  const [multimodal, setMultimodal] = useState<MultimodalRun | null>(null);
  const [detail, setDetail] = useState<TaskDetail | null>(null);
  const [plans, setPlans] = useState<RecoveryPlan[]>([]);
  const [modalityFilter, setModalityFilter] = useState<Modality | 'all'>('all');
  const [timeFilter, setTimeFilter] = useState<TimeFilter>('all');
  // 执行上下文（`docs/ui.md` §4.6.3）：用户能看见并调整的那几项。
  const [versions, setVersions] = useState<PersonaVersion[]>([]);
  const [knowledgeTypes, setKnowledgeTypes] = useState<string[]>([]);
  const [profiles, setProfiles] = useState<ModelProfile[]>([]);
  const [personaVersion, setPersonaVersion] = useState('');
  const [knowledgeScope, setKnowledgeScope] = useState<string[]>([]);
  const [memoryScope, setMemoryScope] = useState<MemoryKind[]>([]);
  const [modelProfile, setModelProfile] = useState('');

  const 刷新 = useCallback(async () => {
    setTasks(await fetchTasks());
    setArtifacts(await fetchArtifacts());
    setPlans(await fetchRecoveryPlans());

    // 执行上下文的可选项：人格版本、知识分类、模型档案。
    setVersions(await fetchPersonaVersions());
    const 条目 = await fetchKnowledgeItems();
    setKnowledgeTypes([...new Set(条目.map((项) => 项.type))].sort());
    setProfiles(await listModelProfiles());
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        await 刷新();
      } catch (错误) {
        setNotice(`读取失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    })();
  }, [刷新]);

  // 任务在后台跑的时候，进程靠事件说（`docs/kernel.md` §9.2）。
  // 事件只说明「有动静了」，所以收到事件就重新读一遍列表——
  // 拿事件里的字段当事实会读到过期状态。
  const 收到任务事件 = useCallback(() => {
    void 刷新();
  }, [刷新]);
  useTaskEvents(收到任务事件);

  // 身份资产单独读：它是授权说明，读不到不该把整页拖垮。
  useEffect(() => {
    void (async () => {
      try {
        const 读到的 = await listIdentityAssets();
        setAssets(读到的);
        // 表单填上**最新那一版**的声音参数：清单里存着全部版本，
        // 界面要显示的是现在生效的那一版，不是随便哪一版。
        const 最新的 = 读到的
          .filter((asset) => asset.kind === 'voice')
          .sort((a, b) => b.version - a.version)[0];
        const 参数 = 最新的?.params;
        if (参数 && 参数.kind === 'voice') {
          setVoiceId(参数.voice_id);
          setPitch(参数.pitch === null ? '' : String(参数.pitch));
          setSpeed(参数.speed === null ? '' : String(参数.speed));
          setEmotion(参数.emotion ?? '');
        }
      } catch {
        setAssets([]);
      }
    })();
  }, []);

  /** 切换创作形式时，模态跟着回到这张卡的默认组合。 */
  function 选能力(id: string) {
    const card = CAPABILITIES.find((entry) => entry.id === id);
    setCapability(id);
    setModalities(card ? [...card.modalities] : ['text']);
  }

  /** 勾选或取消一个模态。 */
  function 切换模态(模态: Modality) {
    setModalities((当前) =>
      当前.includes(模态) ? 当前.filter((项) => 项 !== 模态) : [...当前, 模态],
    );
  }

  /** 只勾了文本模态就走创作任务流。 */
  const 仅文本 = modalities.length === 1 && modalities[0] === 'text';

  async function 创建并运行() {
    const 要求 = input.trim();
    if (要求 === '' || running) {
      return;
    }
    setRunning(true);
    setNotice('');
    try {
      const 选项: TaskExecutionOptions = {
        persona_release_id: personaVersion === '' ? null : personaVersion,
        knowledge_scope: knowledgeScope,
        memory_scope: memoryScope,
        model_profile_id: modelProfile === '' ? null : modelProfile,
      };

      if (仅文本) {
        const task = await createStudioTask(capability, 要求, 选项);
        const 结局 = await runStudioTask(task.task_id);
        setRun(结局);
        setMultimodal(null);
        setDetail(await fetchTaskDetail(结局.task.task_id));
      } else {
        const 结局 = await expressMultimodal(要求, modalities, 解析范围(scopes));
        setMultimodal(结局);
        setRun(null);
      }
      setInput('');
      await 刷新();
    } catch (错误) {
      setNotice(`创作失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    } finally {
      setRunning(false);
    }
  }

  /**
   * 保存声音资产。
   *
   * **存的是新一版**：版本号 +1、校验和重算，旧版本留在清单里。
   * 存完用**后端存进去的那份**把输入框填回来——界面显示的必须是
   * 真存进去的，不是本地那份输入（`docs/kernel.md` §2.11）。
   */
  async function 保存声音() {
    setNotice('');
    const 音调值 = 解析数字(pitch);
    const 语速值 = 解析数字(speed);
    // **填了却读不出数字，当面说**：当成没填保存出去，
    // 存出来的跟用户想的不一样。
    if (Number.isNaN(音调值) || Number.isNaN(语速值)) {
      setNotice('音调与语速得是数字（留空表示不调）');
      return;
    }
    setSavingVoice(true);
    try {
      const 存好的 = await saveVoiceAsset({
        voice_id: voiceId.trim(),
        pitch: 音调值,
        speed: 语速值,
        emotion: emotion.trim() === '' ? null : emotion.trim(),
      });
      setNotice(`声音已保存（第 ${存好的.version} 版）`);
      const 参数 = 存好的.params;
      if (参数.kind === 'voice') {
        setVoiceId(参数.voice_id);
        setPitch(参数.pitch === null ? '' : String(参数.pitch));
        setSpeed(参数.speed === null ? '' : String(参数.speed));
        setEmotion(参数.emotion ?? '');
      }
      setAssets(await listIdentityAssets());
    } catch (错误) {
      // 范围超了之类的错由后端给，原样带出来——
      // 前端不自己判范围，免得两处口径对不上。
      setNotice(`保存失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    } finally {
      setSavingVoice(false);
    }
  }

  async function 操作(action: () => Promise<unknown>) {
    setNotice('');
    try {
      await action();
      await 刷新();
    } catch (错误) {
      setNotice(`操作失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /** 对话框里点了「删除」才走这里；失败时 操作 已把原因写进提示条。 */
  async function 确认删除任务() {
    const 任务 = 待删任务;
    set待删任务(null);
    if (!任务) {
      return;
    }
    await 操作(() => deleteTask(任务.task_id));
    setNotice('任务记录已删除');
  }

  /**
   * 恢复一个任务并接着跑。
   *
   * 恢复不是简单地改状态：得按任务步骤的幂等性决定是继续、重试，
   * 还是这一步得人来处理（`docs/kernel.md` §2.6.3）。所以走后台的
   * 恢复命令，不自己拍板。
   */
  async function 恢复(taskId: string) {
    setNotice('');
    try {
      const 结果 = await recoverTask(taskId);
      if (结果.action === 'external_unknown') {
        // 对外提交不是「要人拍板」而是「要先核实」：请求可能已经
        // 发出去了，重发之前先去外面的系统看一眼。
        setNotice(`这次对外提交结果不确定：${结果.reason ?? '原因未说明'}`);
      } else if (结果.needs_human) {
        setNotice(`这一步需要人工处理：${结果.reason ?? '原因未说明'}`);
      } else if (结果.action === 'finished') {
        setNotice('这个任务已经结束了，不需要恢复');
      } else {
        setNotice('已恢复并接着跑完');
      }
      await 刷新();
    } catch (错误) {
      setNotice(`恢复失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 查看详情(taskId: string) {
    setNotice('');
    try {
      setDetail(await fetchTaskDetail(taskId));
    } catch (错误) {
      setNotice(`读取详情失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  const 作品 = artifacts.filter(
    (artifact) =>
      (modalityFilter === 'all' || artifact.modality === modalityFilter) &&
      在时间范围内(artifact.created_at, timeFilter),
  );

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">多模态表达</h1>
        <p className="page-description">发起创作任务，查看任务进度与产出的作品。</p>
      </header>

      <div className="page-layout page-layout-studio">
        <section className="page-region" aria-label="能力卡片">
          <h2 className="page-region-title">能力卡片</h2>
          <ul className="studio-capabilities">
            {CAPABILITIES.map((entry) => (
              <li key={entry.id}>
                <button
                  type="button"
                  className="studio-capability"
                  aria-pressed={capability === entry.id}
                  onClick={() => 选能力(entry.id)}
                >
                  <span className="studio-capability-title">{entry.label}</span>
                  <span className="studio-capability-hint">{entry.hint}</span>
                </button>
              </li>
            ))}
          </ul>

          <fieldset className="studio-modalities">
            <legend>表达模态</legend>
            {MODALITY_OPTIONS.map((option) => (
              <label key={option.value}>
                <input
                  type="checkbox"
                  checked={modalities.includes(option.value)}
                  onChange={() => 切换模态(option.value)}
                />
                {option.label}
              </label>
            ))}
          </fieldset>

          <div className="studio-execution-context">
            <h3 className="settings-subtitle">执行上下文</h3>
            <p className="studio-note">
              这一次的执行上下文由你定：人格版本、知识范围、记忆范围与模型档案。
            </p>

            <label htmlFor="studio-persona-version">人格版本</label>
            <select
              id="studio-persona-version"
              value={personaVersion}
              onChange={(event) => setPersonaVersion(event.target.value)}
            >
              <option value="">当前生效版本</option>
              {versions.map((版本) => (
                <option key={版本.release_id} value={版本.release_id}>
                  {版本.release_id}
                </option>
              ))}
            </select>

            <fieldset className="studio-context-scope">
              <legend>知识范围</legend>
              {knowledgeTypes.length === 0 ? (
                <p className="studio-note">还没有知识条目，先去知识页导入。</p>
              ) : null}
              {knowledgeTypes.map((分类) => (
                <label key={分类}>
                  <input
                    type="checkbox"
                    checked={knowledgeScope.includes(分类)}
                    onChange={() =>
                      setKnowledgeScope((当前) =>
                        当前.includes(分类)
                          ? 当前.filter((项) => 项 !== 分类)
                          : [...当前, 分类],
                      )
                    }
                  />
                  知识范围：{分类}
                </label>
              ))}
            </fieldset>

            <fieldset className="studio-context-scope">
              <legend>记忆范围</legend>
              {记忆类型选项.map((类型) => (
                <label key={类型.value}>
                  <input
                    type="checkbox"
                    checked={memoryScope.includes(类型.value)}
                    onChange={() =>
                      setMemoryScope((当前) =>
                        当前.includes(类型.value)
                          ? 当前.filter((项) => 项 !== 类型.value)
                          : [...当前, 类型.value],
                      )
                    }
                  />
                  记忆范围：{类型.label}
                </label>
              ))}
            </fieldset>

            <label htmlFor="studio-model-profile">模型档案</label>
            <select
              id="studio-model-profile"
              value={modelProfile}
              onChange={(event) => setModelProfile(event.target.value)}
            >
              <option value="">供应方默认模型</option>
              {profiles.map((档案) => (
                <option key={档案.model_profile_id} value={档案.model_profile_id}>
                  {档案.model_id}
                </option>
              ))}
            </select>
          </div>

          <div className="studio-create">
            <label htmlFor="studio-input">创作要求</label>
            <textarea
              id="studio-input"
              value={input}
              onChange={(event) => setInput(event.target.value)}
            />
            <label htmlFor="studio-scopes">使用范围</label>
            <input
              id="studio-scopes"
              value={scopes}
              placeholder="逗号分隔，如 internal"
              onChange={(event) => setScopes(event.target.value)}
            />
            <button type="button" disabled={running} onClick={() => void 创建并运行()}>
              {running ? '创作中' : 仅文本 ? '创建并运行' : '一次生成多种模态'}
            </button>
          </div>

          {notice !== '' ? <p className="studio-notice">{notice}</p> : null}
          {待删任务 ? (
            <ConfirmDialog
              标题="删除任务记录"
              确认文案="删除"
              on取消={() => set待删任务(null)}
              on确认={() => void 确认删除任务()}
              说明={
                <>
                  将删除任务「{待删任务.task_id}」的记录。列表与详情里
                  就再也看不到它了，<strong>删了找不回</strong>
                  （任务期间落盘的产物文件不受影响）。
                </>
              }
            />
          ) : null}

          {run ? (
            <div className="studio-output">
              <h3 className="studio-output-title">本次产出</h3>
              {/* 产出是稿子：母稿是 Markdown 写的，按 Markdown 摊开。 */}
              <div className="studio-output-content studio-output-markdown">
                {渲染正文(run.output)}
              </div>
            </div>
          ) : null}

          {multimodal ? (
            <div className="studio-output">
              <h3 className="studio-output-title">多模态产出</h3>
              <p className="studio-output-meta">内容中间层：{multimodal.content_ir_id}</p>
              <ul className="studio-multimodal-list">
                {multimodal.artifacts.map((artifact) => (
                  <li key={artifact.artifact_id}>
                    {artifact.modality} · {artifact.title ?? artifact.artifact_id}
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          <div className="studio-voice">
            <h3 className="studio-assets-title">声音</h3>
            <p className="studio-note">
              音色标识、音调、语速与情绪都在这儿改。存一次就是新的一版，
              旧版还留着——产物记着自己用的是哪一版。
            </p>
            <div className="studio-voice-form">
              <label htmlFor="studio-voice-id">音色标识</label>
              <input
                id="studio-voice-id"
                value={voiceId}
                placeholder="引擎认的音色标识"
                onChange={(event) => setVoiceId(event.target.value)}
              />
              <label htmlFor="studio-voice-pitch">音调</label>
              <input
                id="studio-voice-pitch"
                value={pitch}
                placeholder="-12～12，留空不调"
                onChange={(event) => setPitch(event.target.value)}
              />
              <label htmlFor="studio-voice-speed">语速</label>
              <input
                id="studio-voice-speed"
                value={speed}
                placeholder="0.5～2.0，留空不调"
                onChange={(event) => setSpeed(event.target.value)}
              />
              <label htmlFor="studio-voice-emotion">情绪</label>
              <input
                id="studio-voice-emotion"
                value={emotion}
                placeholder="开心、平静……留空不指定"
                onChange={(event) => setEmotion(event.target.value)}
              />
            </div>
            <button type="button" disabled={savingVoice} onClick={() => void 保存声音()}>
              {savingVoice ? '保存中' : '保存声音'}
            </button>
          </div>

          <div className="studio-assets">
            <h3 className="studio-assets-title">身份资产</h3>
            <ul className="studio-assets-list">
              {assets.map((asset) => (
                <li key={`${asset.asset_id}-${asset.version}`}>
                  <p className="studio-asset-name">{asset.asset_id}</p>
                  <p className="studio-asset-meta">
                    归属：{asset.license.owner} · 授权截止：
                    {asset.license.valid_until ?? '长期有效'}
                  </p>
                  <p className="studio-asset-meta">
                    可用模态：{asset.license.allowed_modalities.join('、')}
                  </p>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section className="page-region" aria-label="任务列表">
          <h2 className="page-region-title">创作任务</h2>

          {plans.length > 0 ? (
            <div className="studio-recovery">
              <h3 className="studio-recovery-title">待恢复任务</h3>
              <ul className="studio-recovery-list">
                {plans.map((plan) => (
                  <li key={plan.task.task_id} className="studio-recovery-item">
                    <p className="studio-recovery-name">
                      {plan.task.input ?? plan.task.task_id}
                    </p>
                    <p className="studio-recovery-action">{恢复说明(plan)}</p>
                    <div className="studio-task-actions">
                      {plan.action.action === 'resume' ||
                      plan.action.action === 'retry' ? (
                        <button
                          type="button"
                          onClick={() => void 恢复(plan.task.task_id)}
                        >
                          恢复并接着跑
                        </button>
                      ) : null}
                      <button
                        type="button"
                        onClick={() => void 操作(() => cancelTask(plan.task.task_id))}
                      >
                        取消任务
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          <ul className="studio-task-list">
            {tasks.map((task) => (
              <li key={task.task_id} className="studio-task">
                <h3 className="studio-task-title">{task.input ?? task.task_type}</h3>
                <p className="studio-task-meta">
                  类型：{task.task_type} · 创建时间：{task.created_at}
                </p>
                <p className="studio-task-status">
                  状态：{TASK_STATUS_LABELS[task.status] ?? task.status}
                </p>
                <div className="studio-task-actions">
                  <button type="button" onClick={() => void 查看详情(task.task_id)}>
                    详情
                  </button>
                  <button type="button" onClick={() => void 操作(() => pauseTask(task.task_id))}>
                    暂停
                  </button>
                  <button type="button" onClick={() => void 操作(() => resumeTask(task.task_id))}>
                    继续
                  </button>
                  <button type="button" onClick={() => void 操作(() => cancelTask(task.task_id))}>
                    取消
                  </button>
                  <button type="button" onClick={() => void 操作(() => retryTask(task.task_id))}>
                    重试
                  </button>
                  <button type="button" onClick={() => set待删任务(task)}>
                    删除
                  </button>
                </div>
              </li>
            ))}
          </ul>

          {detail ? (
            <div className="studio-detail">
              <h3 className="studio-detail-title">任务详情</h3>
              <p className="studio-detail-meta">
                模型：{detail.context ? `${detail.context.provider_id} / ${detail.context.model_id}` : '未冻结'}
              </p>
              <p className="studio-detail-meta">
                人格版本：{detail.context?.persona_release_id ?? '未冻结'}
              </p>
              <p className="studio-detail-meta">
                技能版本：
                {格式化版本列表(
                  detail.context?.skill_versions ?? [],
                  (项) => 项.skill_id,
                )}
              </p>
              <p className="studio-detail-meta">
                工具版本：
                {格式化版本列表(
                  detail.context?.tool_versions ?? [],
                  (项) => 项.tool_id,
                )}
              </p>
              {/* **计划版本、计划摘要与输入摘要**：这条任务跑的是哪一版计划、
                  哪份输入——事后得答得上来（`docs/kernel.md` §2.6.2、§7.3.1）。 */}
              <p className="studio-detail-meta">
                计划版本：{计划版本文案(detail.context?.plan_version)}
              </p>
              <p className="studio-detail-meta">
                计划摘要：{摘要文案(detail.context?.plan_digest)}
              </p>
              <p className="studio-detail-meta">
                输入摘要：{摘要文案(detail.context?.input_digest)}
              </p>
              <ul className="studio-detail-steps">
                {/* **每一步只画最新的一次尝试**：重跑是追加行，
                    同名的好几行里旧的那些是上一次的事实
                    （`docs/kernel.md` §2.6.2）。 */}
                {分步骤(detail.steps).map((组) => {
                  // **产物认步骤行，不认步骤名**：产物记的来源步骤是
                  // 具体那一行的标识（`source_step_id`，kernel §7.5.1）——
                  // 重跑之后同名的步骤有好几行，按名字配就把几代的
                  // 产物都算到最新一次头上。
                  const 步产物 = detail.artifacts.filter(
                    (artifact) => artifact.source_step_id === 组.行.step_id,
                  );
                  return (
                    <li key={组.行.step_id}>
                      第 {组.步序 + 1} 步 · {组.行.name}：
                      {STEP_STATUS_LABELS[组.行.status]}
                      {尝试号(组.行) > 1 ? `（第 ${尝试号(组.行)} 次尝试）` : ''}
                      {/* **有上游的才标**：没依赖的不显示「依赖」——
                          界面上说的每句话都要有后台依据（`docs/kernel.md` §2.6.2）。 */}
                      {依赖说明(组.行) === '' ? '' : `（${依赖说明(组.行)}）`}
                      {步产物.length > 0 ? (
                        <span className="studio-step-artifacts">
                          {' '}
                          产出：
                          {步产物.map((artifact) => (
                            <button
                              key={artifact.artifact_id}
                              type="button"
                              className="studio-step-artifact"
                              onClick={() => openDrawer(artifact)}
                            >
                              {artifact.title ?? artifact.artifact_id}
                            </button>
                          ))}
                        </span>
                      ) : null}
                    </li>
                  );
                })}
              </ul>
              <ul className="studio-detail-artifacts">
                {detail.artifacts.map((artifact) => (
                  <li key={artifact.artifact_id}>
                    <button type="button" onClick={() => openDrawer(artifact)}>
                      {artifact.path}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
        </section>

        <section className="page-region" aria-label="我的作品">
          <div className="studio-region-header">
            <h2 className="page-region-title">我的作品</h2>
            <button type="button" onClick={() => openDrawer()}>
              查看全部
            </button>
          </div>

          <div className="studio-filters">
            <label htmlFor="studio-filter-modality">模态筛选</label>
            <select
              id="studio-filter-modality"
              value={modalityFilter}
              onChange={(event) => setModalityFilter(event.target.value as Modality | 'all')}
            >
              <option value="all">全部模态</option>
              {MODALITY_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>

            <label htmlFor="studio-filter-time">时间筛选</label>
            <select
              id="studio-filter-time"
              value={timeFilter}
              onChange={(event) => setTimeFilter(event.target.value as TimeFilter)}
            >
              {TIME_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>

          <ul className="studio-artifact-grid">
            {作品.map((artifact) => (
              <li key={artifact.artifact_id} className="studio-artifact">
                <button type="button" onClick={() => openDrawer(artifact)}>
                  <span className="studio-artifact-cover" aria-hidden="true">
                    {MODALITY_LABELS[artifact.modality] ?? artifact.modality}
                  </span>
                  <span className="studio-artifact-title">
                    {artifact.title ?? artifact.artifact_id}
                  </span>
                </button>
                <p className="studio-artifact-meta">
                  {artifact.modality} · {artifact.created_at}
                </p>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}

/**
 * 把恢复决策翻译成一句人话。
 *
 * 恢复的依据是 SQLite 里的任务状态，决策按步骤幂等性给
 * （`docs/kernel.md` §2.6.3）：下一步继续、重试这一步，
 * 或者这一步不能自动重跑、要人来处理；对外提交过的要先去
 * 外面的系统核实，别直接重发（`docs/kernel.md` §2.9.1）。
 */
function 恢复说明(plan: RecoveryPlan): string {
  const action = plan.action;
  if (action.action === 'resume') {
    return `从第 ${action.next_step + 1} 步继续`;
  }
  if (action.action === 'retry') {
    return `重试第 ${action.step_seq + 1} 步`;
  }
  if (action.action === 'needs_human') {
    return `第 ${action.step_seq + 1} 步需要人工处理：${action.reason}`;
  }
  if (action.action === 'external_unknown') {
    return `第 ${action.step_seq + 1} 步的对外提交结果不确定，先去核实：${action.reason}`;
  }
  return '任务已经结束，不需要恢复';
}

/**
 * 计划版本的话。
 *
 * **没有就照实说没有**：老任务的快照里没有计划版本，
 * 显示成「第 0 版」是句假话。
 */
function 计划版本文案(版本: number | undefined): string {
  if (版本 === undefined || 版本 === null || 版本 <= 0) {
    return '没有记录';
  }
  return `第 ${版本} 版`;
}

/**
 * 摘要的话。
 *
 * **摘要太长不看**：界面上给头 12 位，够认是哪一份。
 */
function 摘要文案(摘要: string | undefined): string {
  if (摘要 === undefined || 摘要 === null || 摘要 === '') {
    return '没有记录';
  }
  return 摘要.slice(0, 12);
}

/**
 * 解析使用范围：逗号分隔，英文逗号与中文逗号都认。
 *
 * 范围要传给授权检查——禁止范围就是拿它前缀匹配的。
 */
function 解析范围(原文: string): string[] {
  return 原文
    .split(/[,，]/)
    .map((项) => 项.trim())
    .filter((项) => 项 !== '');
}

/**
 * 解析一个可空的数字输入。
 *
 * 空 = 不填 = `null`（用引擎的默认）。
 *
 * **读不出数字就报出来，不当没填**：填了「abc」却当成没填，
 * 保存出来的东西跟用户想的不一样。范围不在这里判——
 * 那是领域层的事，前端自己判一遍就多一处口径
 * （`docs/kernel.md` §2.11）。
 */
function 解析数字(原文: string): number | null {
  const 文本 = 原文.trim();
  if (文本 === '') {
    return null;
  }
  const 数 = Number(文本);
  return Number.isNaN(数) ? Number.NaN : 数;
}

/**
 * 这个产物在不在选中的时间范围内。
 *
 * 时间读不出来时保留它：读不出不等于不在范围内，
 * 悄悄藏起来更让人以为作品丢了。
 */
function 在时间范围内(创建时刻: string, 筛选: TimeFilter): boolean {
  if (筛选 === 'all') {
    return true;
  }
  const 时刻 = Date.parse(创建时刻);
  if (Number.isNaN(时刻)) {
    return true;
  }
  const 天数 = 筛选 === '7d' ? 7 : 30;
  return Date.now() - 时刻 <= 天数 * 24 * 3600 * 1000;
}
