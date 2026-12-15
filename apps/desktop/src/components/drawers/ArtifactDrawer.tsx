import { useCallback, useEffect, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';

import { useArtifactDrawer } from '../../app/providers/ArtifactDrawerProvider';
import { 渲染正文 } from '../../app/markdown';
import { EmptyState } from '../common/EmptyState';
import {
  exportArtifact,
  fetchArtifacts,
  fetchProvenance,
  readArtifactContent,
} from '../../services/studio';
import { submitArtifactFeedback } from '../../services/evolution';
import {
  approveAction,
  listApprovals,
  publishToWechat,
  type ApprovalRecord,
  微信草稿通道,
} from '../../services/executor';
import type {
  Artifact,
  ArtifactContent,
  Modality,
  Provenance,
} from '../../services/model';

/**
 * 作品抽屉：覆盖在当前页面之上的右侧面板。
 *
 * 依据 `docs/ui.md` §5.6：
 *
 * - 最近作品网格，按「博客 / 图文 / 视频 / 其他」分组，支持按类型与时间筛选。
 * - 点击作品进入预览：正文 / 播放 / 导出；有父产物的把来源链摊开，能点回上一环。
 * - 展开「溯源」面板：人格版本、知识条目、模型、引擎、身份契约、模板版本、评测结果。
 * - 关闭抽屉不丢失当前页面状态——抽屉是覆盖层，页面一直挂着。
 */

/** 类型筛选的可选项。 */
const TYPE_OPTIONS: { value: Modality | 'all'; label: string }[] = [
  { value: 'all', label: '全部类型' },
  { value: 'text', label: '文章' },
  { value: 'audio', label: '音频' },
  { value: 'image', label: '图像' },
  { value: 'video', label: '视频' },
];

/** 时间筛选的可选项。 */
const TIME_OPTIONS: { value: 'all' | '7d' | '30d'; label: string }[] = [
  { value: 'all', label: '全部时间' },
  { value: '7d', label: '最近 7 天' },
  { value: '30d', label: '最近 30 天' },
];

/**
 * 组的顺序：跟着创作流走——母稿在前、成片在后。
 *
 * 空组不渲染，所以组名只在有东西时出现在界面上。
 */
const 组序: 作品组名[] = ['博客', '图文', '视频', '其他'];

/** 作品抽屉。 */
export function ArtifactDrawer() {
  const { open, artifact: 当前, openDrawer, closeDrawer } = useArtifactDrawer();
  const [artifacts, setArtifacts] = useState<Artifact[]>([]);
  const [内容, set内容] = useState<ArtifactContent | null>(null);
  const [溯源数据, set溯源数据] = useState<Provenance | null>(null);
  const [导出路径, set导出路径] = useState('');
  const [类型筛选, set类型筛选] = useState<Modality | 'all'>('all');
  const [时间筛选, set时间筛选] = useState<'all' | '7d' | '30d'>('all');
  const [notice, setNotice] = useState('');
  const [编辑中, set编辑中] = useState(false);
  /** 正在确认发布到公众号。确认之前不发。 */
  const [确认发布中, set确认发布中] = useState(false);
  // **批准留痕的查询**（docs/ui.md §发布到渠道）：当前作品在发布通道上的
  // 批准记录——谁批的、什么时候批的、用掉没有。
  const [批准记录, set批准记录] = useState<ApprovalRecord[]>([]);
  const [编辑内容, set编辑内容] = useState('');
  const [反馈已生成, set反馈已生成] = useState(false);

  // 打开的时候读一次作品列表：抽屉里的东西是「最近作品」，不是全量档案。
  useEffect(() => {
    if (!open) {
      return;
    }
    let 有效 = true;
    void (async () => {
      try {
        const 列表 = await fetchArtifacts();
        if (有效) {
          setArtifacts(列表);
        }
      } catch (错误) {
        if (有效) {
          setArtifacts([]);
          setNotice(`读取作品失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
        }
      }
    })();
    return () => {
      有效 = false;
    };
  }, [open]);

  // 选中作品时读它的内容与溯源。
  useEffect(() => {
    if (当前 === null) {
      set内容(null);
      set溯源数据(null);
      set导出路径('');
      return;
    }
    let 有效 = true;
    void (async () => {
      try {
        const 正文 = await readArtifactContent(当前.artifact_id);
        const 溯源 = await fetchProvenance(当前.artifact_id);
        // **批准记录一起取**：只读的查询，失败不算打开失败——
        // 记录看不了要如实显示，但不能把整个抽屉带崩。
        let 记录: ApprovalRecord[] = [];
        try {
          记录 = await listApprovals(微信草稿通道, 当前.artifact_id);
        } catch {
          记录 = [];
        }
        if (有效) {
          set内容(正文);
          set溯源数据(溯源);
          set批准记录(记录);
        }
      } catch (错误) {
        if (有效) {
          set内容(null);
          set溯源数据(null);
          setNotice(`读取作品失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
        }
      }
    })();
    return () => {
      有效 = false;
    };
  }, [当前]);

  const 导出 = useCallback(
    async (artifactId: string) => {
      setNotice('');
      try {
        set导出路径(await exportArtifact(artifactId));
      } catch (错误) {
        setNotice(`导出失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    },
    [],
  );

  async function 提交反馈(artifactId: string) {
    if (编辑内容.trim() === '') {
      setNotice('编辑内容不能为空');
      return;
    }
    setNotice('');
    try {
      await submitArtifactFeedback(artifactId, 编辑内容.trim());
      set反馈已生成(true);
      set编辑中(false);
      set编辑内容('');
    } catch (错误) {
      setNotice(`提交反馈失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 发到微信公众号的草稿箱。
   *
   * **先确认再发**：往外面的系统写东西是有副作用的动作，
   * 人得点头（`docs/kernel.md` §2.9.1）。批准是一次性的——发过这一篇，
   * 不等于以后都能发。
   */
  async function 发到公众号(artifactId: string) {
    setNotice('');
    try {
      await approveAction(微信草稿通道, artifactId, 'human:owner');
      set确认发布中(false);
      setNotice(await publishToWechat(artifactId));
      // **批准刚被用掉**：留痕的账刷新一遍，界面上看得到「已用掉」。
      set批准记录(await listApprovals(微信草稿通道, artifactId));
    } catch (错误) {
      setNotice(`发到公众号失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  if (!open) {
    return null;
  }

  const 作品 = artifacts.filter(
    (artifact) =>
      (类型筛选 === 'all' || artifact.modality === 类型筛选) &&
      在时间范围内(artifact.created_at, 时间筛选),
  );
  // 分组在筛选之后：筛掉的先进不了组。
  const 按组分 = new Map<作品组名, Artifact[]>();
  for (const 件 of 作品) {
    const 组 = 作品组(件);
    const 组内 = 按组分.get(组);
    if (组内 === undefined) {
      按组分.set(组, [件]);
    } else {
      组内.push(件);
    }
  }

  return (
    <>
      <div className="drawer-backdrop" onClick={closeDrawer} />
      <aside className="artifact-drawer" role="dialog" aria-label="作品抽屉">
        <header className="drawer-header">
          <h2 className="drawer-title">作品</h2>
          <button type="button" className="drawer-close" onClick={closeDrawer}>
            关闭抽屉
          </button>
        </header>

        <div className="drawer-filters">
          <label htmlFor="drawer-filter-type">类型筛选</label>
          <select
            id="drawer-filter-type"
            value={类型筛选}
            onChange={(event) => set类型筛选(event.target.value as Modality | 'all')}
          >
            {TYPE_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>

          <label htmlFor="drawer-filter-time">时间筛选</label>
          <select
            id="drawer-filter-time"
            value={时间筛选}
            onChange={(event) => set时间筛选(event.target.value as 'all' | '7d' | '30d')}
          >
            {TIME_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </div>

        {notice !== '' ? <p className="drawer-notice">{notice}</p> : null}

        {作品.length === 0 ? (
          artifacts.length === 0 ? (
            // 连一件作品都没有：指到产作品的地方，而不是让人对空抽屉发呆。
            <EmptyState
              标题="还没有作品"
              说明="在创作工坊跑一次创作，产物会出现在这里"
            />
          ) : (
            // 有作品但筛完了：给一键回到全部，不用挨个把下拉调回去。
            <EmptyState
              标题="没有符合筛选的作品"
              说明="类型或时间筛得太严了"
              动作文案="清掉筛选"
              on动作={() => {
                set类型筛选('all');
                set时间筛选('all');
              }}
            />
          )
        ) : (
          组序.map((组名) => {
          const 组内 = 按组分.get(组名);
          if (组内 === undefined || 组内.length === 0) {
            return null;
          }
          return (
            <section key={组名} className="drawer-artifact-group" aria-label={组名}>
              <h3 className="drawer-group-title">{组名}</h3>
              <ul className="drawer-artifact-grid">
                {组内.map((artifact) => {
                  const 父名 = 父产物名(artifact, artifacts);
                  return (
                    <li key={artifact.artifact_id}>
                      <button
                        type="button"
                        aria-pressed={当前?.artifact_id === artifact.artifact_id}
                        onClick={() => openDrawer(artifact)}
                      >
                        {artifact.title ?? artifact.artifact_id}
                      </button>
                      {/* **有父产物才标**：从哪件来的写在条目旁边，
                          不用点进预览就知道它是编译出来的
                          （`docs/kernel.md` §7.5.1）。 */}
                      {父名 !== '' ? (
                        <span className="drawer-item-parent">← {父名}</span>
                      ) : null}
                    </li>
                  );
                })}
              </ul>
            </section>
          );
        })
        )}
        {当前 ? (
          <div className="drawer-preview">
            <h3 className="drawer-preview-title">{当前.title ?? 当前.artifact_id}</h3>
            <p className="drawer-preview-meta">模态：{当前.modality}</p>
            {/* **重跑出来的是新的一件**：旧的那件还在，只是路径挪到了
                版本目录。这里说清它是第几次尝试出来的
                （`docs/kernel.md` §7.5）。 */}
            {当前.version > 1 ? (
              <p className="drawer-preview-meta">第 {当前.version} 次尝试产出的</p>
            ) : null}
            <p className="drawer-preview-meta">
              大小：{当前.size_bytes ?? 0} 字节 · 路径：{当前.path}
            </p>

            {(() => {
              const 链 = 父产物链(当前, artifacts);
              if (链.length === 0) {
                // 记录里有父产物、列表里却找不到：把记的标识原样说出来，
                // 不装作没有来源（`docs/kernel.md` §7.5.1「来源步骤与父产物」）。
                return 当前.parent_artifact_id ? (
                  <p className="drawer-preview-meta">来源：{当前.parent_artifact_id}</p>
                ) : null;
              }
              return (
                <p className="drawer-preview-meta drawer-chain">
                  <span>来源：</span>
                  {链.map((件) => (
                    <button
                      key={件.artifact_id}
                      type="button"
                      className="drawer-chain-node"
                      onClick={() => openDrawer(件)}
                    >
                      {件.title ?? 件.artifact_id}
                    </button>
                  ))}
                  <span className="drawer-chain-end">
                    {当前.title ?? 当前.artifact_id}
                  </span>
                </p>
              );
            })()}

            {内容?.text ? (
              // 正文是稿子：母稿是 Markdown 写的，按 Markdown 摊开
              // （`docs/ui.md` §5.6「正文 / 播放 / 导出」）。
              // **只认 Markdown 那一类**：JSON 之类的正文原样摊平，
              // 当成 Markdown 排会把结构显示乱了。
              内容.mime_type === 'text/markdown' ? (
                <div className="drawer-content drawer-content-markdown">
                  {渲染正文(内容.text)}
                </div>
              ) : (
                <pre className="drawer-content">{内容.text}</pre>
              )
            ) : null}

            {内容?.data_base64 ? (
              当前.modality === 'audio' ? (
                <audio
                  className="drawer-player"
                  controls
                  aria-label="音频预览"
                  src={`data:${内容.mime_type};base64,${内容.data_base64}`}
                />
              ) : 当前.modality === 'image' ? (
                <img
                  className="drawer-cover"
                  alt="图片预览"
                  src={`data:${内容.mime_type};base64,${内容.data_base64}`}
                />
              ) : null
            ) : null}

            {当前.modality === 'video' && 当前.path !== '' ? (
              // **视频走的是文件路径**：文件背书的视频没有 base64，
              // 塞进上面那条链里就永远进不去。路径用 Tauri 的 asset
              // 协议转一下，scope 覆盖数据目录（`tauri.conf.json`）。
              // **没有真路径就不渲染播放器**——拿假 URL 糊弄用户最糟。
              <video
                className="drawer-player"
                controls
                aria-label="视频预览"
                src={convertFileSrc(当前.path)}
              />
            ) : null}

            <div className="drawer-actions">
              <button type="button" onClick={() => void 导出(当前.artifact_id)}>
                导出
              </button>
              <button
                type="button"
                onClick={() => {
                  set反馈已生成(false);
                  set编辑中(!编辑中);
                }}
              >
                编辑作品
              </button>
              <button type="button" onClick={() => set确认发布中(true)}>
                发到公众号
              </button>
            </div>

            <div className="drawer-approvals">
              <h4 className="drawer-approvals-title">批准记录</h4>
              {批准记录.length === 0 ? (
                <p className="drawer-approvals-empty">这篇还没有批准记录——发到公众号要人点头，点过才会有一条。</p>
              ) : (
                <ul className="drawer-approvals-list">
                  {批准记录.map((一条) => (
                    <li key={一条.approval_id} className="drawer-approvals-item">
                      {一条.approved_by} · {一条.approved_at.slice(0, 16).replace('T', ' ')}
                      {一条.consumed ? ' · 已用掉（发布发生）' : ' · 还没用掉'}
                    </li>
                  ))}
                </ul>
              )}
            </div>

            {确认发布中 ? (
              <div className="drawer-publish">
                <p className="drawer-publish-note">
                  这会把《{当前.title ?? '未命名'}》写进微信公众号的草稿箱——
                  **草稿还在草稿箱里，发不发由你在公众号后台决定**。
                </p>
                <button
                  type="button"
                  onClick={() => void 发到公众号(当前.artifact_id)}
                >
                  确认发到草稿箱
                </button>
                <button type="button" onClick={() => set确认发布中(false)}>
                  算了
                </button>
              </div>
            ) : null}

            {编辑中 ? (
              <div className="drawer-edit">
                <label htmlFor="drawer-edit-content">编辑内容</label>
                <textarea
                  id="drawer-edit-content"
                  value={编辑内容}
                  onChange={(event) => set编辑内容(event.target.value)}
                />
                <button type="button" onClick={() => void 提交反馈(当前.artifact_id)}>
                  保存并生成反馈
                </button>
              </div>
            ) : null}

            {反馈已生成 ? (
              <p className="drawer-feedback-done">反馈已生成，原作品没有被改写。</p>
            ) : null}
            {导出路径 !== '' ? <p className="drawer-export">已导出到：{导出路径}</p> : null}

            {溯源数据 ? (
              <div className="drawer-provenance">
                <h4 className="drawer-provenance-title">溯源</h4>
                <p className="drawer-provenance-meta">
                  人格版本：{溯源数据.persona_release_id ?? '未记录'}
                </p>
                <p className="drawer-provenance-meta">
                  知识快照：{溯源数据.knowledge_snapshot_id ?? '未记录'}
                </p>
                <p className="drawer-provenance-meta">
                  知识条目：{知识条目(溯源数据)}
                </p>
                <p className="drawer-provenance-meta">
                  模型：{溯源数据.provider_id ?? '未记录'} / {溯源数据.model_id ?? '未记录'}
                </p>
                {/* **引擎记的是实际跑的那一版**：引擎仓在平台外面，
                    用户随时可能换版本——事后要说清「这条片子是哪一版
                    引擎做的」，只能靠执行当时读到的提交号
                    （`docs/kernel.md` §7.5）。 */}
                <p className="drawer-provenance-meta">
                  引擎：
                  {溯源数据.engine_id
                    ? `${溯源数据.engine_id} @ ${短摘要(溯源数据.engine_version)}`
                    : '无（平台自己做的）'}
                </p>
                <p className="drawer-provenance-meta">
                  身份契约：{短摘要(溯源数据.identity_contract_version)}
                </p>
                <p className="drawer-provenance-meta">
                  模板版本：{溯源数据.prompt_template_version ?? '未记录'}
                </p>
                <p className="drawer-provenance-meta">
                  评测结果：{溯源数据.evaluation_id ?? '未评测'}
                </p>
              </div>
            ) : null}
          </div>
        ) : null}
      </aside>
    </>
  );
}

/** 把知识条目列出来。 */
function 知识条目(溯源: Provenance): string {
  if (溯源.claim_refs.length === 0) {
    return '无';
  }
  return 溯源.claim_refs.map((条目) => 条目.knowledge_id).join('、');
}

/** 作品分组的组名。 */
type 作品组名 = '博客' | '图文' | '视频' | '其他';

/**
 * 这件作品落在哪一组。
 *
 * **按创作流的阶段分，不是按模态分**：母稿与图文都是文字，
 * 模态分不开它们——「有父产物的文字稿」只有图文编译这一条路
 * （多模态表达不设父产物，`vp-expression-runtime` 的登记处没有这一步），
 * 所以父产物就是分界线（`docs/kernel.md` §7.5.1）。
 *
 * 用真值判断不用 `!== null`：后端对空值是**整个键不出现**
 * （`skip_serializing_if`），反序列化出来是 `undefined`。
 */
function 作品组(artifact: Artifact): 作品组名 {
  if (artifact.modality === 'video') {
    return '视频';
  }
  if (artifact.modality === 'text') {
    return artifact.parent_artifact_id ? '图文' : '博客';
  }
  return '其他';
}

/** 条目旁边要标的父产物名；没有父产物（或列表里找不到）返回空串。 */
function 父产物名(artifact: Artifact, 全部: Artifact[]): string {
  if (!artifact.parent_artifact_id) {
    return '';
  }
  const 父 = 全部.find((件) => 件.artifact_id === artifact.parent_artifact_id);
  return 父 ? (父.title ?? 父.artifact_id) : '';
}

/**
 * 从这件产物往回数的父产物链（不含它自己，根在前）。
 *
 * **链上的每一环都得在列表里**：记录里指着的父产物找不到时，
 * 链就停在那儿——少说一环比编一个名字强。
 */
function 父产物链(artifact: Artifact, 全部: Artifact[]): Artifact[] {
  const 按标识 = new Map(全部.map((件) => [件.artifact_id, 件]));
  const 链: Artifact[] = [];
  let 上 = artifact.parent_artifact_id ? 按标识.get(artifact.parent_artifact_id) : undefined;
  const 见过 = new Set<string>([artifact.artifact_id]);
  while (上 && !见过.has(上.artifact_id)) {
    // **防环**：数据要是出了环，往前数就出不去了——见过的不再进链。
    见过.add(上.artifact_id);
    链.unshift(上);
    上 = 上.parent_artifact_id ? 按标识.get(上.parent_artifact_id) : undefined;
  }
  return 链;
}

/**
 * 摘要的话。
 *
 * **摘要太长不看**：界面上给头 12 位，够认是哪一份
 * （与创作工坊详情页的「摘要文案」同一口径）。
 */
function 短摘要(值: string | null): string {
  if (值 === null || 值 === '') {
    return '未记录';
  }
  return 值.slice(0, 12);
}

/**
 * 这个产物在不在选中的时间范围内。
 *
 * 时间读不出来时保留它：读不出不等于不在范围内。
 */
function 在时间范围内(创建时刻: string, 筛选: 'all' | '7d' | '30d'): boolean {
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
