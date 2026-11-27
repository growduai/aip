import { useEffect, useMemo, useState, type FormEvent } from 'react';

import {
  confirmMemory,
  expireMemory,
  fetchMemories,
  fetchMemoryConflicts,
  proposeMemory,
  rejectMemory,
  resolveMemoryConflict,
  type MemoryConflict,
  type MemoryItem,
  type MemoryType,
} from '../../services/memory';

/** 记忆类型标签（`ui.md` §4.5.3）。 */
const TYPE_LABELS: Record<MemoryType, string> = {
  preference: '用户偏好',
  experience: '经验',
  project: '项目背景',
  context: '长期上下文',
  interaction: '交互经验',
  reflection: '自省记录',
};

/** 记忆状态标签（`ui.md` §3.4）。 */
const STATUS_LABELS: Record<string, string> = {
  candidate: '待确认',
  confirmed: '已确认',
  superseded: '已被合并',
  expired: '已失效',
};

/** 分类导航。 */
const TYPES: MemoryType[] = [
  'preference',
  'experience',
  'project',
  'context',
  'interaction',
  'reflection',
];

/** 冲突种类标签。 */
const CONFLICT_LABELS: Record<string, string> = {
  polarity: '语气相反',
  value: '取值不同',
};

/** 一对冲突的稳定标识：用来记住「本次会话已忽略」。 */
function 冲突键(conflict: MemoryConflict): string {
  return `${conflict.left.memory_id}-${conflict.right.memory_id}`;
}

/**
 * 记忆页面。
 *
 * 布局依据 `ui.md` §4.5：左边长期记忆列表，右边记忆治理。
 * 待确认的候选带「确认」与「拒绝」——自动提取的记忆不经人工确认
 * 不会进入长期记忆（`kernel.md` §2.2.5）。
 */
export function MemoryPage() {
  const [items, setItems] = useState<MemoryItem[]>([]);
  const [conflicts, setConflicts] = useState<MemoryConflict[]>([]);
  const [已忽略, set已忽略] = useState<string[]>([]);
  const [filter, setFilter] = useState<'all' | MemoryType | 'candidate'>('all');
  const [content, setContent] = useState('');
  const [type, setType] = useState<MemoryType>('preference');
  const [notice, setNotice] = useState('');

  useEffect(() => {
    void fetchMemories()
      .then(setItems)
      .catch(() => setItems([]));
    void fetchMemoryConflicts()
      .then(setConflicts)
      .catch(() => setConflicts([]));
  }, []);

  const visible = useMemo(() => {
    if (filter === 'all') {
      return items;
    }
    if (filter === 'candidate') {
      return items.filter((item) => item.status === 'candidate');
    }
    return items.filter((item) => item.type === filter);
  }, [items, filter]);

  const 待处理冲突 = useMemo(
    () => conflicts.filter((conflict) => !已忽略.includes(冲突键(conflict))),
    [conflicts, 已忽略],
  );

  async function 刷新() {
    setItems(await fetchMemories());
    setConflicts(await fetchMemoryConflicts());
  }

  async function 裁决冲突(保留: MemoryItem, 处置: MemoryItem) {
    try {
      await resolveMemoryConflict(保留.memory_id, 处置.memory_id);
      await 刷新();
      setNotice(`已保留「${保留.content}」，另一条已处置`);
    } catch (错误) {
      setNotice(`裁决失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /** 标记为不是冲突：本次会话里不再提示。 */
  function 忽略冲突(conflict: MemoryConflict) {
    set已忽略((当前) => [...当前, 冲突键(conflict)]);
    setNotice('已标记为不是冲突，本次会话不再提示');
  }

  async function 确认(memoryId: string) {
    await confirmMemory(memoryId);
    await 刷新();
    setNotice('已确认，记忆进入长期记忆');
  }

  async function 拒绝(memoryId: string) {
    await rejectMemory(memoryId);
    await 刷新();
    setNotice('已拒绝该候选');
  }

  async function 失效(memoryId: string) {
    await expireMemory(memoryId);
    await 刷新();
    setNotice('已标记失效');
  }

  async function 新增(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (content.trim() === '') {
      setNotice('记忆内容不能为空');
      return;
    }
    await proposeMemory({
      type,
      content: content.trim(),
      triage: 'experience',
      source_kind: 'manual',
    });
    setContent('');
    await 刷新();
    setNotice('候选已生成，等待人工确认');
  }

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">长期经验</h1>
        <p className="page-description">管理长期经验记忆，并配置保留与遗忘策略。</p>
      </header>

      <div className="page-layout page-layout-memory">
        <section className="page-region" aria-label="记忆列表">
          <h2 className="page-region-title">长期记忆</h2>
          <div className="memory-filters">
            <button
              type="button"
              aria-pressed={filter === 'all'}
              onClick={() => setFilter('all')}
            >
              全部
            </button>
            <button
              type="button"
              aria-pressed={filter === 'candidate'}
              onClick={() => setFilter('candidate')}
            >
              待确认
            </button>
            {TYPES.map((entry) => (
              <button
                key={entry}
                type="button"
                aria-pressed={filter === entry}
                onClick={() => setFilter(entry)}
              >
                {TYPE_LABELS[entry]}
              </button>
            ))}
          </div>

          {notice !== '' ? <p className="memory-notice">{notice}</p> : null}

          <ul className="memory-list">
            {visible.map((item) => (
              <li key={item.memory_id} className="memory-item">
                <h3 className="memory-item-title">{TYPE_LABELS[item.type]}</h3>
                <p className="memory-item-content">{item.content}</p>
                <p className="memory-item-tags">
                  <span className="memory-tag">
                    状态：{STATUS_LABELS[item.status] ?? item.status}
                  </span>
                  {item.confirmed_by === null ? null : (
                    <span className="memory-tag">确认人：{item.confirmed_by}</span>
                  )}
                </p>
                <div className="memory-item-actions">
                  {item.status === 'candidate' ? (
                    <>
                      <button type="button" onClick={() => void 确认(item.memory_id)}>
                        确认
                      </button>
                      <button type="button" onClick={() => void 拒绝(item.memory_id)}>
                        拒绝
                      </button>
                    </>
                  ) : (
                    <button type="button" onClick={() => void 失效(item.memory_id)}>
                      标记失效
                    </button>
                  )}
                </div>
              </li>
            ))}
          </ul>
        </section>

        <section className="page-region" aria-label="治理设置">
          <h2 className="page-region-title">治理设置</h2>

          <section className="memory-conflicts">
            <h3 className="memory-conflicts-title">冲突候选</h3>
            {待处理冲突.length === 0 ? (
              <p className="memory-hint">暂未发现互相矛盾的记忆。</p>
            ) : (
              <ul className="memory-conflict-list">
                {待处理冲突.map((conflict) => (
                  <li
                    key={冲突键(conflict)}
                    className="memory-conflict"
                  >
                    <p className="memory-conflict-kind">
                      {CONFLICT_LABELS[conflict.kind] ?? conflict.kind} · {conflict.note}
                    </p>
                    <div className="memory-conflict-sides">
                      <div className="memory-conflict-side">
                        <p className="memory-item-content">{conflict.left.content}</p>
                        <button
                          type="button"
                          onClick={() => void 裁决冲突(conflict.left, conflict.right)}
                        >
                          保留这条
                        </button>
                      </div>
                      <div className="memory-conflict-side">
                        <p className="memory-item-content">{conflict.right.content}</p>
                        <button
                          type="button"
                          onClick={() => void 裁决冲突(conflict.right, conflict.left)}
                        >
                          保留这条
                        </button>
                      </div>
                    </div>
                    <button
                      type="button"
                      className="memory-conflict-dismiss"
                      onClick={() => 忽略冲突(conflict)}
                    >
                      不是冲突
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <form className="memory-form" onSubmit={新增}>
            <label htmlFor="memory-form-type">类型</label>
            <select
              id="memory-form-type"
              value={type}
              onChange={(event) => setType(event.target.value as MemoryType)}
            >
              {TYPES.map((entry) => (
                <option key={entry} value={entry}>
                  {TYPE_LABELS[entry]}
                </option>
              ))}
            </select>
            <label htmlFor="memory-form-content">内容</label>
            <textarea
              id="memory-form-content"
              value={content}
              onChange={(event) => setContent(event.target.value)}
            />
            <button type="submit">新增记忆</button>
          </form>
          <p className="memory-hint">
            自动提取的记忆只会成为候选；未经人工确认不会进入长期记忆。
          </p>
        </section>
      </div>
    </div>
  );
}
