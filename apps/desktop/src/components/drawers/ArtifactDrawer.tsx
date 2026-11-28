import { useCallback, useEffect, useState } from 'react';

import { useArtifactDrawer } from '../../app/providers/ArtifactDrawerProvider';
import {
  exportArtifact,
  fetchArtifacts,
  fetchProvenance,
  readArtifactContent,
} from '../../services/studio';
import type {
  Artifact,
  ArtifactContent,
  Modality,
  Provenance,
} from '../../services/model';

/**
 * 作品抽屉：覆盖在当前页面之上的右侧面板。
 *
 * 依据 `ui.md` §5.6：
 *
 * - 最近作品网格，支持按类型与时间筛选。
 * - 点击作品进入预览：正文 / 播放 / 导出。
 * - 展开「溯源」面板：人格版本、知识条目、模型、模板版本、评测结果。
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
        if (有效) {
          set内容(正文);
          set溯源数据(溯源);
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

  if (!open) {
    return null;
  }

  const 作品 = artifacts.filter(
    (artifact) =>
      (类型筛选 === 'all' || artifact.modality === 类型筛选) &&
      在时间范围内(artifact.created_at, 时间筛选),
  );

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

        <ul className="drawer-artifact-grid">
          {作品.map((artifact) => (
            <li key={artifact.artifact_id}>
              <button
                type="button"
                aria-pressed={当前?.artifact_id === artifact.artifact_id}
                onClick={() => openDrawer(artifact)}
              >
                {artifact.title ?? artifact.artifact_id}
              </button>
            </li>
          ))}
        </ul>

        {当前 ? (
          <div className="drawer-preview">
            <h3 className="drawer-preview-title">{当前.title ?? 当前.artifact_id}</h3>
            <p className="drawer-preview-meta">模态：{当前.modality}</p>
            <p className="drawer-preview-meta">
              大小：{当前.size_bytes ?? 0} 字节 · 路径：{当前.path}
            </p>

            {内容?.text ? <pre className="drawer-content">{内容.text}</pre> : null}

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

            <div className="drawer-actions">
              <button type="button" onClick={() => void 导出(当前.artifact_id)}>
                导出
              </button>
            </div>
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
