import { useEffect, useMemo, useState, type FormEvent } from 'react';

import {
  deleteKnowledge,
  fetchKnowledgeItems,
  importKnowledge,
  importKnowledgeFile,
  reviewKnowledge,
  reindexKnowledge,
  searchKnowledge,
  type KnowledgeItem,
  type SearchHit,
} from '../../services/knowledge';
import { getCapabilityConfig } from '../../services/settings';
import { ConfirmDialog } from '../../components/common/ConfirmDialog';
import { EmptyState } from '../../components/common/EmptyState';

/** 能力名：知识核验（`docs/ui.md` §4.8）。 */
const 能力_知识核验 = 'knowledge_verification';

/** 核验分层开关：语义核验（L0、L1 恒开，界面上不给开关）。 */
const 开关_L2 = 'l2_semantic';

/** 生命周期标签（`docs/ui.md` §3.4）。 */
const LIFECYCLE_LABELS: Record<string, string> = {
  candidate: '待核验',
  validating: '核验中',
  active: '生效中',
  rejected: '已驳回',
  superseded: '已被替代',
  expired: '已过期',
  archived: '已归档',
};

/** 核验状态标签（`docs/ui.md` §3.4）。 */
const VERIFICATION_LABELS: Record<string, string> = {
  unverified: '未核验',
  passed: '核验通过',
  flagged: '待人工复核',
  rejected: '核验未通过',
};

/** 核验分层的名字（`docs/ui.md` §4.4.3）。 */
const LAYER_LABELS: Record<string, string> = {
  L0: 'L0 确定性核验',
  L1: 'L1 结构核验',
  L2: 'L2 语义核验',
  L3: 'L3 人工复核',
};

/**
 * 单层结论的说法。
 *
 * `skip` 说「未启用」而不是「通过」：没启用语义核验的条目，
 * 把 L2 显示成通过，等于把没做的核验说成做了。
 */
const OUTCOME_LABELS: Record<string, string> = {
  pass: '通过',
  fail: '未通过',
  skip: '未启用',
  pending: '待核验',
  'n/a': '不适用',
};

/**
 * 一层的结论怎么写。
 *
 * **「未启用」与「已跳过」不是一回事**：启用了却没跑
 * （用户禁止发往远程、本机没配真实模型）要说「已跳过」，
 * 把一次没跑成说成一次没开，界面上就看不出发生了什么
 * （`docs/kernel.md` §2.7.4）。
 */
function 层结论(一层: { outcome: string; note: string | null }): string {
  if (一层.outcome === 'skip' && !(一层.note ?? '').includes('未启用')) {
    return '已跳过';
  }
  return OUTCOME_LABELS[一层.outcome] ?? 一层.outcome;
}

/**
 * 语义核验这一层有没有话要说。
 *
 * **没跑成也要说**：用户要求了语义核验却没跑成，
 * 导入完成的提示里得带上原因，不能只说「导入完成」
 * （`AGENTS.md` §9.1）。
 *
 * **没启用就没什么好说的**：那只是复述默认状态，
 * 每一次导入都跟一遍「语义核验未启用」是噪音。
 */
function 语义核验说明(核验: { layers: { layer: string; outcome: string; note: string | null }[] }): string {
  const 一层 = 核验.layers.find((记录) => 记录.layer === 'L2');
  if (一层 === undefined || 一层.note === null) {
    return '';
  }
  if (一层.outcome === 'pass') {
    return '';
  }
  if (一层.note.includes('未启用')) {
    return '';
  }
  return 一层.note;
}

/**
 * 把核验摘要串拆成逐层结论。
 *
 * 库里存的是摘要串（`docs/kernel.md` §2.7.5 的
 * `verification_layers`，形如 `L0:pass,L1:pass,L2:skip,L3:n/a`），
 * 它答的是「结论是什么」。
 *
 * 拆不出层的时候宁可少说，不猜：格式认不出来就原样显示，
 * 让用户看见存的是什么。
 */
function 逐层结论(摘要串: string | null): { 层: string; 结论: string }[] {
  if (摘要串 === null || 摘要串.trim() === '') {
    return [];
  }
  const 结果: { 层: string; 结论: string }[] = [];
  for (const 一段 of 摘要串.split(',')) {
    const [层, 结论] = 一段.split(':');
    if (层 === undefined || 结论 === undefined) {
      return [];
    }
    结果.push({
      层: LAYER_LABELS[层] ?? 层,
      结论: OUTCOME_LABELS[结论] ?? 结论,
    });
  }
  return 结果;
}

/**
 * 核验人怎么显示。
 *
 * **没人核过的层显示「没核过」**：那一层要么没跑，要么没跑完——
 * 说成「系统核验」是把没做的事说成做了。
 */
function 核验人说法(verifier: string | null): string {
  if (verifier === null || verifier.trim() === '') {
    return '没核过';
  }
  if (verifier.startsWith('human:')) {
    return `人工复核（${verifier.slice('human:'.length)}）`;
  }
  if (verifier === 'human') {
    return '人工复核';
  }
  if (verifier === 'model') {
    return '模型';
  }
  if (verifier === 'deterministic') {
    return '确定性判据';
  }
  return verifier;
}

/** 分类导航（`docs/ui.md` §4.4.2）。 */
const CATEGORIES: { id: string; label: string; type?: string }[] = [
  { id: 'all', label: '全部知识' },
  { id: 'technical', label: '技术文档', type: '技术笔记' },
  { id: 'project', label: '项目资料', type: '项目资料' },
  { id: 'experience', label: '个人经验', type: '个人经验' },
  { id: 'other', label: '其他' },
];

/** 待复核分组（`docs/ui.md` §4.4.3）。 */
const REVIEW_GROUP = 'pending-review';

function 摘要(text: string, length = 60): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  return flat.length > length ? `${flat.slice(0, length)}…` : flat;
}

/** 把浏览器读到的文件转成 base64。 */
async function 读取为Base64(file: File): Promise<string> {
  return await new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const 结果 = String(reader.result ?? '');
      const 逗号 = 结果.indexOf(',');
      resolve(逗号 >= 0 ? 结果.slice(逗号 + 1) : 结果);
    };
    reader.onerror = () => reject(new Error('读取文件失败'));
    reader.readAsDataURL(file);
  });
}

/**
 * 知识页面。
 *
 * 布局依据 `docs/ui.md` §4.4：左边分类导航，右边搜索与知识条目列表。
 * 核验是分层的，条目上直接显示生命周期与核验状态标签，
 * 展开后能看到逐层结论；未启用语义核验时置信度显示「未核验」，
 * 不显示成数字（`docs/ui.md` §4.4.3）。
 */
export function KnowledgePage() {
  const [items, setItems] = useState<KnowledgeItem[]>([]);
  const [category, setCategory] = useState('all');
  const [searchText, setSearchText] = useState('');
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [type, setType] = useState('技术笔记');
  const [sourceUri, setSourceUri] = useState('');
  const [content, setContent] = useState('');
  const [待导入文件, set待导入文件] = useState<File | null>(null);
  const [文件类型, set文件类型] = useState('技术笔记');
  const [notice, setNotice] = useState('');
  // **删除不可逆，先确认**（docs/ui.md §5.1）：点「删除」先把整条记下来，
  // 对话框说清删的是哪一条、找不回，确认键才真删。
  const [待删条目, set待删条目] = useState<KnowledgeItem | null>(null);
  /**
   * 语义核验这一批要不要做。
   *
   * **`undefined` 是「跟着全局开关走」**：用户没动过勾选框时，
   * 后端按设置里的开关决定；动了才是这一批的显式选择
   * （`docs/ui.md` §4.8：单独勾选项与全局默认开关解耦）。
   */
  const [语义核验, set语义核验] = useState<boolean | undefined>(undefined);
  /** 设置里的全局开关：勾选框的初始状态。 */
  const [语义默认, set语义默认] = useState(false);

  useEffect(() => {
    void fetchKnowledgeItems()
      .then(setItems)
      .catch(() => setItems([]));
  }, []);

  useEffect(() => {
    void getCapabilityConfig(能力_知识核验)
      .then((配置) => set语义默认(配置.config[开关_L2] === 'true'))
      // 读不到就当关着：读不到配置不等于用户同意了。
      .catch(() => set语义默认(false));
  }, []);

  const visible = useMemo(() => {
    if (category === REVIEW_GROUP) {
      return items.filter((item) => item.verification_status === 'flagged');
    }
    const current = CATEGORIES.find((entry) => entry.id === category);
    if (!current?.type) {
      return items;
    }
    return items.filter((item) => item.type === current.type);
  }, [items, category]);

  async function 搜索(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = searchText.trim();
    if (text === '') {
      setHits(null);
      return;
    }
    const found = await searchKnowledge(text, 20);
    setHits(found);
  }

  async function 导入(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (title.trim() === '' || content.trim() === '' || sourceUri.trim() === '') {
      setNotice('标题、来源与内容都要填');
      return;
    }
    const outcome = await importKnowledge({
      title: title.trim(),
      type,
      content,
      source_uri: sourceUri.trim(),
      enable_semantic_verification: 语义核验 ?? null,
    });
    setItems(await fetchKnowledgeItems());
    setNotice(
      [
        outcome.verification.decision === 'activate'
          ? '导入完成，条目已生效'
          : '导入完成，条目需要进一步核验',
        语义核验说明(outcome.verification),
        outcome.vector_warning ?? '',
      ]
        .filter(Boolean)
        .join('；'),
    );
    setTitle('');
    setContent('');
    setSourceUri('');
  }

  async function 导入文件(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (待导入文件 === null) {
      setNotice('先选一个文件');
      return;
    }
    try {
      const content_base64 = await 读取为Base64(待导入文件);
      const outcome = await importKnowledgeFile({
        file_name: 待导入文件.name,
        content_base64,
        type: 文件类型,
        enable_semantic_verification: 语义核验 ?? null,
      });
      setItems(await fetchKnowledgeItems());
      setNotice(
        [
          outcome.verification.decision === 'activate'
            ? '文件导入完成，条目已生效'
            : '文件导入完成，条目需要进一步核验',
          语义核验说明(outcome.verification),
          outcome.vector_warning ?? '',
        ]
          .filter(Boolean)
          .join('；'),
      );
      set待导入文件(null);
    } catch (错误) {
      setNotice(`文件导入失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 裁决(knowledgeId: string, approved: boolean) {
    await reviewKnowledge(knowledgeId, approved);
    setItems(await fetchKnowledgeItems());
  }

  /** 对话框里点了「删除」才走到这里；取消在组件里就地结束。 */
  async function 确认删除条目() {
    const 条目 = 待删条目;
    set待删条目(null);
    if (!条目) {
      return;
    }
    setNotice('');
    try {
      await deleteKnowledge(条目.knowledge_id);
      setItems(await fetchKnowledgeItems());
      setNotice('知识条目已删除');
    } catch (错误) {
      setNotice(`操作失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 重建索引与向量。
   *
   * **这是全量重建**：所有知识条目的索引与向量都重来一遍。
   * 索引坏了、向量没建上的时候用它；不是单条重处理。
   */
  async function 重新处理() {
    try {
      await reindexKnowledge();
      setNotice('已重建全部知识条目的索引与向量');
      setItems(await fetchKnowledgeItems());
    } catch (错误) {
      setNotice(
        `重建失败：${错误 instanceof Error ? 错误.message : String(错误)}`,
      );
    }
  }

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">可溯源知识库</h1>
        <p className="page-description">导入与管理知识条目，核验状态与溯源路径可见。</p>
      </header>

      <div className="page-layout page-layout-knowledge">
        <section className="page-region" aria-label="分类导航">
          <h2 className="page-region-title">分类导航</h2>
          <ul className="knowledge-categories">
            {CATEGORIES.map((entry) => (
              <li key={entry.id}>
                <button
                  type="button"
                  className="knowledge-category"
                  aria-pressed={category === entry.id}
                  onClick={() => {
                    setCategory(entry.id);
                    setHits(null);
                  }}
                >
                  {entry.label}
                </button>
              </li>
            ))}
            <li>
              <button
                type="button"
                className="knowledge-category"
                aria-pressed={category === REVIEW_GROUP}
                onClick={() => {
                  setCategory(REVIEW_GROUP);
                  setHits(null);
                }}
              >
                待复核
              </button>
            </li>
          </ul>
        </section>

        <section className="page-region" aria-label="知识列表">
          <h2 className="page-region-title">知识列表</h2>

          <form className="knowledge-search" onSubmit={搜索}>
            <label htmlFor="knowledge-search-input">搜索知识</label>
            <input
              id="knowledge-search-input"
              value={searchText}
              onChange={(event) => setSearchText(event.target.value)}
            />
            <button type="submit">搜索</button>
          </form>

          {notice !== '' ? <p className="knowledge-notice">{notice}</p> : null}
          {待删条目 ? (
            <ConfirmDialog
              标题="删除知识条目"
              确认文案="删除"
              on取消={() => set待删条目(null)}
              on确认={() => void 确认删除条目()}
              说明={
                <>
                  将删除「{待删条目.title}」。这条知识与它的检索索引一起消失，
                  <strong>删了找不回</strong>。
                </>
              }
            />
          ) : null}

          {hits ? (
            hits.length === 0 ? (
              // 搜索没搜到不等于库空：把「换个说法」和「回到全部」都给出来，
              // 用户不用自己想「是不是我搜错了词」。
              <EmptyState
                标题="没有匹配的条目"
                说明="换个说法再搜，或回到全部的列表"
                动作文案="回到全部"
                on动作={() => setHits(null)}
              />
            ) : (
              <ul className="knowledge-list">
                {hits.map((hit) => (
                  <li key={hit.chunk_id} className="knowledge-item">
                    <h3 className="knowledge-item-title">{hit.title}</h3>
                    <p className="knowledge-item-source">来源：{hit.source_uri}</p>
                    <p className="knowledge-item-summary">{摘要(hit.content)}</p>
                  </li>
                ))}
              </ul>
            )
          ) : visible.length === 0 ? (
            items.length === 0 ? (
              <EmptyState
                标题="还没有知识条目"
                说明="从下面的表单粘贴一段，或导入一份文件——导入后会在这里列出"
              />
            ) : (
              // 库里有条目但这一类筛空了：是分类选择的事，不是没东西。
              <EmptyState
                标题="这一类还没有条目"
                说明="换个分类，或回到全部知识"
                动作文案="回到全部知识"
                on动作={() => setCategory('all')}
              />
            )
          ) : (
            <ul className="knowledge-list">
              {visible.map((item) => (
                <li key={item.knowledge_id} className="knowledge-item">
                  <h3 className="knowledge-item-title">{item.title}</h3>
                  <p className="knowledge-item-meta">
                    分类：{item.type} · 来源：{item.source_uri}
                  </p>
                  <p className="knowledge-item-summary">{摘要(item.content)}</p>
                  <p className="knowledge-item-tags">
                    <span className="knowledge-tag">
                      状态：{LIFECYCLE_LABELS[item.lifecycle] ?? item.lifecycle}
                    </span>
                    <span className="knowledge-tag">
                      核验：
                      {VERIFICATION_LABELS[item.verification_status] ??
                        item.verification_status}
                    </span>
                    <span className="knowledge-tag">
                      置信度：
                      {item.confidence === null ? '未核验' : item.confidence.toFixed(2)}
                    </span>
                  </p>
                  <div className="knowledge-item-actions">
                    <button
                      type="button"
                      onClick={() =>
                        setExpanded(expanded === item.knowledge_id ? null : item.knowledge_id)
                      }
                    >
                      核验记录
                    </button>
                    {item.verification_status === 'flagged' ? (
                      <>
                        <button type="button" onClick={() => void 裁决(item.knowledge_id, true)}>
                          通过
                        </button>
                        <button type="button" onClick={() => void 裁决(item.knowledge_id, false)}>
                          驳回
                        </button>
                      </>
                    ) : null}
                    <button type="button" onClick={() => set待删条目(item)}>
                      删除
                    </button>
                  </div>
                  {expanded === item.knowledge_id ? (
                    <div className="knowledge-verification">
                      {item.verification_details.length > 0 ? (
                        // 有明细就显示明细：判据逐条结果、谁核的、什么时候核的
                        // 都在这儿（`docs/kernel.md` §2.7.5）。
                        <ul className="knowledge-verification-layers">
                          {item.verification_details.map((一层) => (
                            <li key={一层.layer}>
                              {LAYER_LABELS[一层.layer] ?? 一层.layer}：
                              {层结论(一层)}
                              {一层.note === null ? null : `——${一层.note}`}
                              {一层.verified_at === null ? null : (
                                <span className="knowledge-verification-meta">
                                  （{核验人说法(一层.verifier)}，
                                  {一层.verified_at}）
                                </span>
                              )}
                            </li>
                          ))}
                        </ul>
                      ) : 逐层结论(item.verification_layers).length > 0 ? (
                        // 没有明细的老条目只显示摘要：结论还在，依据已经查不到了
                        <ul className="knowledge-verification-layers">
                          {逐层结论(item.verification_layers).map((一层) => (
                            <li key={一层.层}>{一层.层}：{一层.结论}</li>
                          ))}
                        </ul>
                      ) : (
                        <p>尚未核验</p>
                      )}
                      {item.verifier === null ? null : (
                        <p>核验人：{核验人说法(item.verifier)}</p>
                      )}
                      {item.verified_at === null ? null : (
                        <p>核验时间：{item.verified_at}</p>
                      )}
                    </div>
                  ) : null}
                </li>
              ))}
            </ul>
          )}

          <form className="knowledge-import" onSubmit={导入}>
            <h3 className="knowledge-import-title">导入知识</h3>
            <label htmlFor="knowledge-import-title">标题</label>
            <input
              id="knowledge-import-title"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
            />
            <label htmlFor="knowledge-import-type">分类</label>
            <input
              id="knowledge-import-type"
              value={type}
              onChange={(event) => setType(event.target.value)}
            />
            <label htmlFor="knowledge-import-source">来源</label>
            <input
              id="knowledge-import-source"
              value={sourceUri}
              onChange={(event) => setSourceUri(event.target.value)}
            />
            <label htmlFor="knowledge-import-content">内容</label>
            <textarea
              id="knowledge-import-content"
              value={content}
              onChange={(event) => setContent(event.target.value)}
            />
            <label className="knowledge-import-semantic" htmlFor="knowledge-import-semantic">
              <input
                id="knowledge-import-semantic"
                type="checkbox"
                checked={语义核验 ?? 语义默认}
                onChange={(event) => set语义核验(event.target.checked)}
              />
              本次导入启用语义核验
            </label>
            <p className="knowledge-hint">
              启用后会把这一条资料与它的来源正文发给所选模型做保真判别，
              不会发送整个知识库；用远程模型时按次计费，导入也会多等一会儿。
              默认跟着设置里的开关走。
            </p>
            <button type="submit">导入</button>
          </form>

          <form className="knowledge-import" onSubmit={导入文件}>
            <h3 className="knowledge-import-title">从文件导入</h3>
            <label htmlFor="knowledge-import-file">选择文件</label>
            <input
              id="knowledge-import-file"
              type="file"
              accept=".md,.markdown,.txt,.pdf,.docx"
              onChange={(event) => set待导入文件(event.target.files?.[0] ?? null)}
            />
            <label htmlFor="knowledge-import-file-type">文件分类</label>
            <input
              id="knowledge-import-file-type"
              value={文件类型}
              onChange={(event) => set文件类型(event.target.value)}
            />
            <label className="knowledge-import-semantic" htmlFor="knowledge-import-file-semantic">
              <input
                id="knowledge-import-file-semantic"
                type="checkbox"
                checked={语义核验 ?? 语义默认}
                onChange={(event) => set语义核验(event.target.checked)}
              />
              本次文件导入启用语义核验
            </label>
            <p className="knowledge-hint">
              启用后会把这一份文件与它解析出来的正文发给所选模型做保真判别，
              不会发送整个知识库；用远程模型时按次计费，导入也会多等一会儿。
              默认跟着设置里的开关走。
            </p>
            <button type="submit">导入文件</button>
          </form>

          <div className="knowledge-reindex">
            <h3 className="knowledge-import-title">重新处理</h3>
            <p className="knowledge-hint">
              重建索引与向量：索引坏了、向量没建上的时候用。
              <strong>这是全量重建，不是单条重处理</strong>
              ——所有知识条目都会重来一遍。
            </p>
            <button type="button" onClick={() => void 重新处理()}>
              重新处理
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
