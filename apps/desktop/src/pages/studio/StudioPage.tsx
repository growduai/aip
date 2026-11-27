import { useCallback, useEffect, useState } from 'react';

import {
  createStudioTask,
  fetchArtifacts,
  fetchProvenance,
  runStudioTask,
  type StudioRun,
} from '../../services/studio';
import {
  cancelTask,
  deleteTask,
  fetchRecoveryPlans,
  fetchTaskDetail,
  fetchTasks,
  pauseTask,
  resumeTask,
  retryTask,
  type RecoveryPlan,
  type TaskDetail,
} from '../../services/task';
import { TASK_STATUS_LABELS, type Artifact, type Provenance, type Task } from '../../services/model';

/**
 * 能力卡片。
 *
 * 本地 mock 供应方只支持文本表达：图片、音频与视频属 P5，
 * 卡片上直接标出来，别让人点了才发现做不了。
 */
const CAPABILITIES: {
  id: string;
  label: string;
  hint: string;
  enabled: boolean;
}[] = [
  { id: 'article', label: '文章创作', hint: '技术文章 · 教程 · 报告', enabled: true },
  { id: 'script', label: '视频脚本', hint: '分镜 · 口播稿', enabled: false },
  { id: 'audio', label: '音频生成', hint: '播客 · 数字人声音', enabled: false },
  { id: 'image', label: '图像创作', hint: '封面 · 插图', enabled: false },
];

/**
 * 创作工坊页面。
 *
 * 布局依据 `ui.md` §4.6：上方能力卡片，中间创作任务，底部我的作品。
 * 任务管理按 §4.6.4：查看详情、暂停、继续、取消、重试、删除任务记录。
 */
export function StudioPage() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [artifacts, setArtifacts] = useState<Artifact[]>([]);
  const [capability, setCapability] = useState('article');
  const [input, setInput] = useState('');
  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState('');
  const [run, setRun] = useState<StudioRun | null>(null);
  const [detail, setDetail] = useState<TaskDetail | null>(null);
  const [provenance, setProvenance] = useState<Provenance | null>(null);
  const [plans, setPlans] = useState<RecoveryPlan[]>([]);

  const 刷新 = useCallback(async () => {
    setTasks(await fetchTasks());
    setArtifacts(await fetchArtifacts());
    setPlans(await fetchRecoveryPlans());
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

  async function 创建并运行() {
    const 要求 = input.trim();
    if (要求 === '' || running) {
      return;
    }
    setRunning(true);
    setNotice('');
    try {
      const task = await createStudioTask(capability, 要求);
      const 结局 = await runStudioTask(task.task_id);
      setRun(结局);
      setInput('');
      await 刷新();
      setDetail(await fetchTaskDetail(结局.task.task_id));
    } catch (错误) {
      setNotice(`创作失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    } finally {
      setRunning(false);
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

  async function 查看详情(taskId: string) {
    setNotice('');
    try {
      setDetail(await fetchTaskDetail(taskId));
    } catch (错误) {
      setNotice(`读取详情失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 查看溯源(artifactId: string) {
    setNotice('');
    try {
      setProvenance(await fetchProvenance(artifactId));
    } catch (错误) {
      setNotice(`读取溯源失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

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
                  disabled={!entry.enabled}
                  onClick={() => setCapability(entry.id)}
                >
                  <span className="studio-capability-title">{entry.label}</span>
                  <span className="studio-capability-hint">
                    {entry.enabled ? entry.hint : `${entry.hint}（P5 支持）`}
                  </span>
                </button>
              </li>
            ))}
          </ul>

          <div className="studio-create">
            <label htmlFor="studio-input">创作要求</label>
            <textarea
              id="studio-input"
              value={input}
              onChange={(event) => setInput(event.target.value)}
            />
            <button type="button" disabled={running} onClick={() => void 创建并运行()}>
              {running ? '创作中' : '创建并运行'}
            </button>
          </div>

          {notice !== '' ? <p className="studio-notice">{notice}</p> : null}

          {run ? (
            <div className="studio-output">
              <h3 className="studio-output-title">本次产出</h3>
              <p className="studio-output-content">{run.output}</p>
            </div>
          ) : null}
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
                      {plan.action.action === 'resume' ? (
                        <button
                          type="button"
                          onClick={() => void 操作(() => resumeTask(plan.task.task_id))}
                        >
                          继续执行
                        </button>
                      ) : null}
                      {plan.action.action === 'retry' ? (
                        <button
                          type="button"
                          onClick={() => void 操作(() => retryTask(plan.task.task_id))}
                        >
                          重试这一步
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
                  <button type="button" onClick={() => void 操作(() => deleteTask(task.task_id))}>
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
              <ul className="studio-detail-steps">
                {detail.steps.map((step) => (
                  <li key={step.step_id}>
                    第 {step.seq + 1} 步 · {step.name}：{step.status}
                  </li>
                ))}
              </ul>
              <ul className="studio-detail-artifacts">
                {detail.artifacts.map((artifact) => (
                  <li key={artifact.artifact_id}>{artifact.path}</li>
                ))}
              </ul>
            </div>
          ) : null}
        </section>

        <section className="page-region" aria-label="我的作品">
          <h2 className="page-region-title">我的作品</h2>
          <ul className="studio-artifact-grid">
            {artifacts.map((artifact) => (
              <li key={artifact.artifact_id} className="studio-artifact">
                <button type="button" onClick={() => void 查看溯源(artifact.artifact_id)}>
                  {artifact.title ?? artifact.artifact_id}
                </button>
                <p className="studio-artifact-meta">
                  {artifact.modality} · {artifact.created_at}
                </p>
              </li>
            ))}
          </ul>

          {provenance ? (
            <div className="studio-provenance">
              <h3 className="studio-provenance-title">产物溯源</h3>
              <p className="studio-provenance-meta">
                供应方：{provenance.provider_id ?? '未记录'} · 模型：{provenance.model_id ?? '未记录'}
              </p>
              <p className="studio-provenance-meta">
                人格版本：{provenance.persona_release_id ?? '未记录'}
              </p>
              <p className="studio-provenance-meta">
                知识快照：{provenance.knowledge_snapshot_id ?? '未记录'}
              </p>
              <p className="studio-provenance-meta">
                提示模板：{provenance.prompt_template_version ?? '未记录'}
              </p>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}

/**
 * 把恢复决策翻译成一句人话。
 *
 * 恢复的依据是 SQLite 里的任务状态，决策按步骤幂等性给
 * （`kernel.md` §2.6.3）：下一步继续、重试这一步，
 * 或者这一步不能自动重跑、要人来处理。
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
  return '任务已经结束，不需要恢复';
}
