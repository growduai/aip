import { useEffect, useMemo, useState, type ChangeEvent } from 'react';

import {
  ASSET_SPECS,
  CHANGE_LEVEL_LABELS,
  assetLabel,
  fieldsOf,
  type AssetKind,
  type FieldKind,
} from '../../app/personaFields';
import {
  comparePersonaVersions,
  fetchPersona,
  fetchPersonaVersions,
  publishPersona,
  rollbackPersona,
  savePersonaDraft,
  type FieldChange,
  type PersonaContract,
  type PersonaDetail,
  type PersonaVersion,
  type ReleaseStatus,
  type AssetVersions,
} from '../../services/persona';

/** 人格版本状态标签（`docs/ui.md` §3.4）。 */
const STATUS_LABELS: Record<ReleaseStatus, string> = {
  draft: '草稿',
  released: '已发布',
  archived: '已归档',
};

/** 契约对象按字段名读写。 */
type AssetRecord = Record<string, unknown>;

function readField(contract: PersonaContract, kind: AssetKind, name: string): unknown {
  return (contract[kind] as unknown as AssetRecord)[name];
}

function writeField(
  contract: PersonaContract,
  kind: AssetKind,
  name: string,
  value: unknown,
): void {
  (contract[kind] as unknown as AssetRecord)[name] = value;
}

function toLines(value: unknown): string {
  return Array.isArray(value) ? value.join('\n') : '';
}

function fromLines(text: string): string[] {
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');
}

function toEntries(value: unknown): string {
  if (!value || typeof value !== 'object') {
    return '';
  }
  return Object.entries(value as Record<string, string>)
    .map(([key, item]) => `${key}: ${item}`)
    .join('\n');
}

function fromEntries(text: string): Record<string, string> {
  const entries: Record<string, string> = {};
  for (const line of text.split('\n')) {
    const trimmed = line.trim();
    if (trimmed === '') {
      continue;
    }
    const separator = trimmed.indexOf(':');
    if (separator <= 0) {
      continue;
    }
    entries[trimmed.slice(0, separator).trim()] = trimmed.slice(separator + 1).trim();
  }
  return entries;
}

/**
 * 保存草稿之后说清楚哪几类资产升了版本。
 *
 * 四类资产独立版本化：改语气只升语气那一版，其余三类版本号不动。
 * 这里说的每个版本号都取自后端返回的发布版本条目——不是本地算的，
 * 免得界面上的数字与库里对不上。
 */
function 保存后的说法(saved: PersonaVersion, 之前: Partial<AssetVersions>): string {
  const 升版的 = saved.items.filter(
    (item) => (之前[item.asset_kind] ?? 0) < item.asset_version,
  );
  if (升版的.length === 0) {
    return '草稿已保存：内容没有变化，四类资产的版本号都没动，当前发布版本未受影响';
  }
  const 升版清单 = 升版的
    .map((item) => `${assetLabel(item.asset_kind)}升到 v${item.asset_version}`)
    .join('、');
  const 未动的 = saved.items.length - 升版的.length;
  return `草稿已保存：${升版清单}；其余${未动的}类资产的版本号没动，当前发布版本未受影响`;
}

/**
 * 人格页面。
 *
 * 布局依据 `docs/ui.md` §4.3：左边人格定义（四类资产页签），右边人格预览；
 * 版本记录在两栏之下——`docs/ui.md` §4.3.4 要求页面能查看历史版本、
 * 比较差异与回滚。
 */
export function PersonaPage() {
  const [detail, setDetail] = useState<PersonaDetail | null>(null);
  const [versions, setVersions] = useState<PersonaVersion[]>([]);
  const [draft, setDraft] = useState<PersonaContract | null>(null);
  const [activeKind, setActiveKind] = useState<AssetKind>('identity');
  const [message, setMessage] = useState('');
  const [approver, setApprover] = useState('');
  const [evaluationId, setEvaluationId] = useState('');
  const [changes, setChanges] = useState<FieldChange[]>([]);

  useEffect(() => {
    let active = true;

    Promise.all([fetchPersona(), fetchPersonaVersions()])
      .then(([loaded, loadedVersions]) => {
        if (!active) {
          return;
        }
        setDetail(loaded);
        setVersions(loadedVersions);
        setDraft(loaded ? loaded.contract : null);
      })
      .catch((error: unknown) => {
        if (!active) {
          return;
        }
        setMessage(`读取人格失败：${error instanceof Error ? error.message : String(error)}`);
      });

    return () => {
      active = false;
    };
  }, []);

  const activeSpec = useMemo(
    () => ASSET_SPECS.find((spec) => spec.kind === activeKind) ?? ASSET_SPECS[0],
    [activeKind],
  );

  const updateField = (kind: AssetKind, name: string, value: unknown) => {
    setDraft((current) => {
      if (!current) {
        return current;
      }
      const next: PersonaContract = {
        ...current,
        identity: { ...current.identity },
        tone: { ...current.tone },
        stance: { ...current.stance },
        taste: { ...current.taste },
      };
      writeField(next, kind, name, value);
      return next;
    });
  };

  const refresh = async () => {
    const [loaded, loadedVersions] = await Promise.all([fetchPersona(), fetchPersonaVersions()]);
    setDetail(loaded);
    setVersions(loadedVersions);
    setDraft(loaded ? loaded.contract : null);
  };

  const saveDraft = async () => {
    if (!draft) {
      return;
    }
    try {
      const 之前 = detail?.asset_versions ?? {};
      const saved = await savePersonaDraft(draft);
      setMessage(保存后的说法(saved, 之前));
      await refresh();
    } catch (error: unknown) {
      setMessage(`保存草稿失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  const publish = async () => {
    if (!draft) {
      return;
    }
    const draftVersion = versions.find((version) => version.status === 'draft');
    if (!draftVersion) {
      setMessage('请先保存草稿');
      return;
    }
    if (approver.trim() === '' || evaluationId.trim() === '') {
      setMessage('发布必须记录审批人与评测记录');
      return;
    }
    try {
      await publishPersona(draftVersion.release_id, approver.trim(), evaluationId.trim());
      setMessage('新版本已发布并成为当前生效版本');
      await refresh();
    } catch (error: unknown) {
      setMessage(`发布失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  const rollback = async (targetReleaseId: string) => {
    if (approver.trim() === '' || evaluationId.trim() === '') {
      setMessage('回滚必须记录审批人与评测记录');
      return;
    }
    try {
      await rollbackPersona(targetReleaseId, approver.trim(), evaluationId.trim());
      setMessage(`已回滚到 ${targetReleaseId}`);
      await refresh();
    } catch (error: unknown) {
      setMessage(`回滚失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  const compareWithActive = async (releaseId: string) => {
    // 拿生效版本比，不是拿草稿比——草稿还没发布。
    if (!detail?.active_release_id) {
      setMessage('还没有生效版本，无法比较');
      return;
    }
    try {
      setChanges(await comparePersonaVersions(detail.active_release_id, releaseId));
    } catch (error: unknown) {
      setMessage(`比较失败：${error instanceof Error ? error.message : String(error)}`);
    }
  };

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">人格契约</h1>
        <p className="page-description">
          人格不是简单的系统提示词，而是一套结构化、可版本化的人格契约。
        </p>
      </header>

      <div className="page-layout page-layout-persona">
        <section className="page-region" aria-label="编辑区">
          <div className="persona-tabs" role="tablist" aria-label="人格资产">
            {ASSET_SPECS.map((spec) => (
              <button
                key={spec.kind}
                type="button"
                role="tab"
                aria-selected={spec.kind === activeKind}
                className={
                  spec.kind === activeKind ? 'persona-tab persona-tab-active' : 'persona-tab'
                }
                onClick={() => setActiveKind(spec.kind)}
              >
                {spec.label}
                {/* 每类资产独立版本化：版本号挨着资产类别显示，
                    「语气 v3」一眼能看出语气改到第几版。 */}
                <span className="persona-tab-version"> v{detail?.asset_versions?.[spec.kind] ?? '—'}</span>
              </button>
            ))}
          </div>

          <div className="persona-fields" role="tabpanel" aria-label={`${activeSpec.label}资产`}>
            {fieldsOf(activeKind).map((field) => {
              const value = draft ? readField(draft, activeKind, field.name) : undefined;
              const common = {
                'aria-label': field.label,
                className: 'persona-input',
                value: field.kind === 'map' ? toEntries(value) : field.kind === 'text_list' ? toLines(value) : String(value ?? ''),
                onChange: (
                  event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>,
                ) => {
                  const next =
                    field.kind === 'map'
                      ? fromEntries(event.target.value)
                      : field.kind === 'text_list'
                        ? fromLines(event.target.value)
                        : event.target.value;
                  updateField(activeKind, field.name, next);
                },
              };

              return (
                <div className="persona-field" key={field.name}>
                  <div className="persona-field-head">
                    <span className="persona-field-label">{field.label}</span>
                    <span className="persona-field-level" data-level={field.level}>
                      {CHANGE_LEVEL_LABELS[field.level]}
                    </span>
                  </div>
                  {field.kind === 'text' ? (
                    <input type="text" {...common} />
                  ) : (
                    <textarea rows={3} {...common} />
                  )}
                </div>
              );
            })}
          </div>
        </section>

        <section className="page-region" aria-label="人格预览">
          <h2 className="page-region-title">数字人形象</h2>
          <p className="persona-preview-name">
            {draft?.identity.display_name || '尚未定义'}
          </p>

          <h2 className="page-region-title">当前人格版本</h2>
          <p className="persona-preview-version">{detail?.active_release_id ?? '尚未发布'}</p>

          {detail?.status === 'draft' && (
            <>
              <h2 className="page-region-title">正在编辑的草稿</h2>
              <p className="persona-preview-version">{detail.release_id}</p>
            </>
          )}

          <h2 className="page-region-title">回滚目标</h2>
          <p className="persona-preview-version">
            {detail?.previous_release_id ?? '没有上一版'}
          </p>

          <h2 className="page-region-title">发布记录</h2>
          <label className="persona-field-label" htmlFor="approver">
            审批人
          </label>
          <input
            id="approver"
            className="persona-input"
            value={approver}
            onChange={(event) => setApprover(event.target.value)}
          />
          <label className="persona-field-label" htmlFor="evaluation">
            评测记录
          </label>
          <input
            id="evaluation"
            className="persona-input"
            value={evaluationId}
            onChange={(event) => setEvaluationId(event.target.value)}
          />

          <div className="persona-actions">
            <button type="button" className="persona-button" onClick={saveDraft}>
              保存草稿
            </button>
            <button type="button" className="persona-button persona-button-primary" onClick={publish}>
              发布新版本
            </button>
          </div>

          {message !== '' && <p className="persona-message">{message}</p>}
        </section>
      </div>

      <section className="page-region persona-versions" aria-label="版本记录">
        <h2 className="page-region-title">版本记录</h2>
        <ul className="persona-version-list">
          {versions.map((version) => (
            <li key={version.release_id} className="persona-version">
              <span className="persona-version-id">{version.release_id}</span>
              <span className="persona-version-status">{STATUS_LABELS[version.status]}</span>
              <span className="persona-version-time">
                {version.published_at ?? '未发布'}
              </span>
              <span className="persona-version-meta">
                审批人：{version.approved_by ?? '未记录'}
              </span>
              <span className="persona-version-meta">
                评测记录：{version.evaluation_id ?? '未记录'}
              </span>
              {/* 这一版引用的四类资产各自的版本号。 */}
              <span className="persona-version-meta">
                资产版本：
                {version.items.length === 0
                  ? '未记录'
                  : version.items
                      .map((item) => `${assetLabel(item.asset_kind)} v${item.asset_version}`)
                      .join('、')}
              </span>
              <button
                type="button"
                className="persona-button"
                onClick={() => compareWithActive(version.release_id)}
              >
                与当前版本比较
              </button>
              {version.status === 'released' && (
                <button
                  type="button"
                  className="persona-button"
                  onClick={() => rollback(version.release_id)}
                >
                  回滚到此版本
                </button>
              )}
            </li>
          ))}
        </ul>

        {changes.length > 0 && (
          <div className="persona-diff" aria-label="版本差异">
            <h3 className="persona-diff-title">与当前生效版本的差异</h3>
            <ul>
              {changes.map((change) => (
                <li key={change.field}>
                  <span className="persona-diff-field">{change.field}</span>
                  <span className="persona-diff-left">{change.left}</span>
                  <span className="persona-diff-right">{change.right}</span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>
    </div>
  );
}

/** 字段编辑形态，供类型检查使用。 */
export type { FieldKind };
