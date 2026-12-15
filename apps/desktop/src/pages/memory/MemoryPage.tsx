import { useEffect, useMemo, useState, type FormEvent } from 'react';

import { fetchConversations, type Conversation } from '../../services/chat';
import { EmptyState } from '../../components/common/EmptyState';
import {
  confirmMemory,
  expireMemory,
  extractMemoryCandidates,
  fetchMemories,
  fetchMemoryConflicts,
  fetchMemorySources,
  mergeMemory,
  proposeMemory,
  rejectMemory,
  resolveMemoryConflict,
  reviseMemory,
  type ExtractedMemoryCandidate,
  type MemoryConflict,
  type MemoryItem,
  type MemorySource,
  type MemoryType,
} from '../../services/memory';

/** 记忆类型标签（`docs/ui.md` §4.5.3）。 */
const TYPE_LABELS: Record<MemoryType, string> = {
  preference: '用户偏好',
  experience: '经验',
  project: '项目背景',
  context: '长期上下文',
  interaction: '交互经验',
  reflection: '自省记录',
};

/** 记忆状态标签（`docs/ui.md` §3.4）。 */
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
 * 布局依据 `docs/ui.md` §4.5：左边长期记忆列表，右边记忆治理。
 * 待确认的候选带「确认」与「拒绝」——自动提取的记忆不经人工确认
 * 不会进入长期记忆（`docs/kernel.md` §2.2.5）。
 */
export function MemoryPage() {
  const [items, setItems] = useState<MemoryItem[]>([]);
  const [conflicts, setConflicts] = useState<MemoryConflict[]>([]);
  const [已忽略, set已忽略] = useState<string[]>([]);
  const [filter, setFilter] = useState<'all' | MemoryType | 'candidate'>('all');
  const [content, setContent] = useState('');
  const [type, setType] = useState<MemoryType>('preference');
  const [notice, setNotice] = useState('');
  /** 正在看来源的记忆：null = 一个都没看。 */
  const [看来源的, set看来源的] = useState<string | null>(null);
  /** 每个记忆的来源。 */
  const [来源缓存, set来源缓存] = useState<Record<string, MemorySource[]>>({});
  /** 正在修改的记忆：null = 没在改。 */
  const [修改中的, set修改中的] = useState<string | null>(null);
  /** 修改框里的新内容。 */
  const [新内容, set新内容] = useState('');
  /** 正在合并的记忆：null = 没在合并。 */
  const [合并中的, set合并中的] = useState<string | null>(null);
  /** 合并的目标记忆。 */
  const [合并目标, set合并目标] = useState('');
  /** 会话列表：从会话里提取候选要先选一段会话。 */
  const [会话列表, set会话列表] = useState<Conversation[]>([]);
  /** 选中的会话标识。 */
  const [选中的会话, set选中的会话] = useState('');
  /** 刚提取出来的候选：确认或拒绝之前摆在这里。 */
  const [提取出的候选, set提取出的候选] = useState<ExtractedMemoryCandidate[]>([]);

  useEffect(() => {
    void fetchMemories()
      .then(setItems)
      .catch(() => setItems([]));
    void fetchMemoryConflicts()
      .then(setConflicts)
      .catch(() => setConflicts([]));
    void fetchConversations()
      .then(set会话列表)
      .catch(() => set会话列表([]));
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
    set提取出的候选((当前) => 当前.filter((候选) => 候选.memory_id !== memoryId));
    await 刷新();
    setNotice('已确认，记忆进入长期记忆');
  }

  async function 拒绝(memoryId: string) {
    await rejectMemory(memoryId);
    set提取出的候选((当前) => 当前.filter((候选) => 候选.memory_id !== memoryId));
    await 刷新();
    setNotice('已拒绝该候选');
  }

  /**
   * 从选中的会话里提取记忆候选。
   *
   * 提取只产出候选：确认之前它们不在长期记忆里
   * （`docs/kernel.md` §2.2.5）。
   */
  async function 提取候选() {
    if (选中的会话 === '') {
      setNotice('先选一段会话');
      return;
    }
    try {
      const 候选 = await extractMemoryCandidates(选中的会话);
      set提取出的候选(候选);
      await 刷新();
      setNotice(
        候选.length === 0
          ? '这段会话里没认出潜在记忆'
          : `提取出 ${候选.length} 条候选，确认后才进长期记忆`,
      );
    } catch (错误) {
      setNotice(`提取失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 失效(memoryId: string) {
    await expireMemory(memoryId);
    await 刷新();
    setNotice('已标记失效');
  }

  /** 看某条记忆的来源。来源要读库，没人点的时候不查。 */
  async function 看来源(memoryId: string) {
    if (看来源的 === memoryId) {
      set看来源的(null);
      return;
    }
    set看来源的(memoryId);
    try {
      const 来源 = await fetchMemorySources(memoryId);
      set来源缓存((当前) => ({ ...当前, [memoryId]: 来源 }));
    } catch (错误) {
      setNotice(`读取来源失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /** 开始修改一条记忆。 */
  function 开始修改(item: MemoryItem) {
    set修改中的(item.memory_id);
    set新内容(item.content);
  }

  /** 保存修改后的内容。 */
  async function 保存修改(memoryId: string) {
    const 改后 = 新内容.trim();
    if (改后 === '') {
      setNotice('内容不能改成空的');
      return;
    }
    await reviseMemory(memoryId, 改后);
    set修改中的(null);
    await 刷新();
    setNotice('已修改');
  }

  /** 把一条记忆合并到另一条：旧的标成被取代。 */
  async function 确认合并() {
    if (合并中的 === null || 合并目标 === '') {
      setNotice('先选要合并到哪一条');
      return;
    }
    await mergeMemory(合并中的, 合并目标);
    set合并中的(null);
    set合并目标('');
    await 刷新();
    setNotice('已合并：旧的那条标成被取代');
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

          {visible.length === 0 ? (
            items.length === 0 ? (
              // 候选得人工点头才进长期记忆：空着不是坏了，是还没人确认过。
              <EmptyState
                标题="还没有长期记忆"
                说明="对话里确认过的候选、右栏提取的候选，确认后就进来"
              />
            ) : (
              // 有记忆但这一类筛空了：待确认没有候选、或这一类没有记忆。
              <EmptyState
                标题="这一类还没有记忆"
                说明="换个分类看看"
                动作文案="回到全部"
                on动作={() => setFilter('all')}
              />
            )
          ) : (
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
                    <>
                      <button type="button" onClick={() => void 失效(item.memory_id)}>
                        标记失效
                      </button>
                      <button type="button" onClick={() => 开始修改(item)}>
                        修改
                      </button>
                    </>
                  )}
                  <button type="button" onClick={() => void 看来源(item.memory_id)}>
                    看来源
                  </button>
                  {item.status === 'superseded' ? null : (
                    <button
                      type="button"
                      onClick={() => {
                        set合并中的(item.memory_id);
                        set合并目标('');
                      }}
                    >
                      合并到另一条
                    </button>
                  )}
                </div>
                {修改中的 === item.memory_id ? (
                  <div className="memory-editor">
                    <label htmlFor={`memory-edit-${item.memory_id}`}>修改后的内容</label>
                    <textarea
                      id={`memory-edit-${item.memory_id}`}
                      value={新内容}
                      onChange={(event) => set新内容(event.target.value)}
                    />
                    <button type="button" onClick={() => void 保存修改(item.memory_id)}>
                      保存修改
                    </button>
                  </div>
                ) : null}
                {看来源的 === item.memory_id ? (
                  <ul className="memory-sources">
                    {(来源缓存[item.memory_id] ?? []).map((来源) => (
                      <li key={来源.source_id}>
                        {来源.kind}
                        {来源.reference === null ? '' : ` · ${来源.reference}`}
                        {来源.occurred_at === null ? '' : ` · ${来源.occurred_at}`}
                      </li>
                    ))}
                    {(来源缓存[item.memory_id] ?? []).length === 0 ? (
                      <li>这条记忆没有记来源。</li>
                    ) : null}
                  </ul>
                ) : null}
                {合并中的 === item.memory_id ? (
                  <div className="memory-merge">
                    <label htmlFor={`memory-merge-${item.memory_id}`}>合并到</label>
                    <select
                      id={`memory-merge-${item.memory_id}`}
                      value={合并目标}
                      onChange={(event) => set合并目标(event.target.value)}
                    >
                      <option value="">选一条</option>
                      {items
                        .filter((另一条) => 另一条.memory_id !== item.memory_id)
                        .map((另一条) => (
                          <option key={另一条.memory_id} value={另一条.memory_id}>
                            {另一条.content}
                          </option>
                        ))}
                    </select>
                    <button type="button" onClick={() => void 确认合并()}>
                      确认合并
                    </button>
                  </div>
                ) : null}
              </li>
            ))}
          </ul>
          )}
        </section>

        <section className="page-region" aria-label="治理设置">
          <h2 className="page-region-title">治理设置</h2>

          <section className="memory-conflicts">
            <h3 className="memory-conflicts-title">从会话提取候选</h3>
            <p className="memory-hint">
              自动提取只产出候选；确认之后才进长期记忆。
            </p>
            <div className="memory-merge">
              <label htmlFor="memory-extract-conversation">会话</label>
              <select
                id="memory-extract-conversation"
                value={选中的会话}
                onChange={(event) => set选中的会话(event.target.value)}
              >
                <option value="">选一段会话</option>
                {会话列表.map((会话) => (
                  <option key={会话.conversation_id} value={会话.conversation_id}>
                    {会话.title ?? 会话.conversation_id}
                  </option>
                ))}
              </select>
              <button type="button" onClick={() => void 提取候选()}>
                提取候选
              </button>
            </div>
            {提取出的候选.length === 0 ? null : (
              <ul className="memory-conflict-list">
                {提取出的候选.map((候选) => (
                  <li key={候选.memory_id} className="memory-conflict">
                    <p className="memory-conflict-kind">
                      {TYPE_LABELS[候选.type]} · 规则 {候选.rule} · 来源消息{' '}
                      {候选.source_message_id}
                      {候选.confidence === null
                        ? ''
                        : ` · 置信度 ${候选.confidence.toFixed(2)}`}
                    </p>
                    <p className="memory-item-content">{候选.content}</p>
                    <div className="memory-item-actions">
                      <button type="button" onClick={() => void 确认(候选.memory_id)}>
                        确认入长期记忆
                      </button>
                      <button type="button" onClick={() => void 拒绝(候选.memory_id)}>
                        丢弃这条
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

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
