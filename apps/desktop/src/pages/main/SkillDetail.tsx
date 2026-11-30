import type { SkillVersion } from '../../services/model';
import type { SkillView } from '../../services/skill';

/**
 * 技能详情。
 *
 * 「它会什么」这条主线要立住，就得让人看得见这个技能的**契约**：
 * 收什么、给什么、要什么权限、分几步、走过哪些版本。
 *
 * 契约空着就说空着——「还没有约定」比一个空框子诚实。
 */
export function SkillDetail({
  技能,
  版本列表,
  正在用,
  onUse,
}: {
  技能: SkillView;
  版本列表: SkillVersion[];
  /** 这个技能是不是当前的「就它了」。 */
  正在用: boolean;
  /** 选用这个技能。 */
  onUse: () => void;
}) {
  return (
    <>
      <h3 className="page-region-subtitle">技能详情</h3>
      <p className="main-detail-name">{技能.display_name}</p>
      {正在用 ? (
        <p className="main-detail-meta">当前技能：接下来的活儿用它</p>
      ) : (
        <button type="button" className="main-use-skill" onClick={onUse}>
          用这个技能做下面的活儿
        </button>
      )}
      {技能.description !== '' ? (
        <p className="main-detail-desc">{技能.description}</p>
      ) : null}

      <dl className="main-detail">
        <dt>状态</dt>
        <dd>
          {技能.enabled ? '启用中' : '停用——在设置页的技能管理里启用后才会被挑中'}
        </dd>

        <dt>输入契约</dt>
        <dd>{技能.input_schema ?? '还没有约定'}</dd>

        <dt>输出契约</dt>
        <dd>{技能.output_schema ?? '还没有约定'}</dd>

        <dt>权限</dt>
        <dd>{技能.permissions ?? '无'}</dd>

        <dt>服务</dt>
        <dd>{技能.task_types.length > 0 ? 技能.task_types.join('、') : '还没定'}</dd>
      </dl>

      <h3 className="page-region-subtitle">版本历史</h3>
      {版本列表.length === 0 ? (
        <p className="main-empty">还没有版本。</p>
      ) : (
        <ul className="main-version-list">
          {版本列表.map((版本) => (
            <li key={版本.skill_version_id}>
              <p className="main-version-title">
                {版本.version} · {版本.created_at.slice(0, 10)}
              </p>
              {版本.workflow === null ? (
                <p className="main-empty">这一版没有工作流。</p>
              ) : (
                <工作流视图 workflow={版本.workflow} />
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/**
 * 工作流的步骤视图：这一步叫什么、调什么工具。
 *
 * 读不懂就当没有工作流——一段坏 JSON 不该让整个面板空掉。
 */
function 工作流视图({ workflow }: { workflow: string }) {
  const 步骤 = 解析步骤(workflow);
  if (步骤.length === 0) {
    return <p className="main-empty">这一版的工作流读不懂。</p>;
  }
  return (
    <ol className="main-workflow">
      {步骤.map((步, 序) => (
        <li key={序}>
          {步.name} <span className="main-workflow-tool">{步.tool}</span>
        </li>
      ))}
    </ol>
  );
}

/** 解析工作流，取出每一步的名字与工具。 */
function 解析步骤(workflow: string): { name: string; tool: string }[] {
  try {
    const 值: unknown = JSON.parse(workflow);
    const 步们 = (值 as { steps?: unknown })?.steps;
    if (!Array.isArray(步们)) {
      return [];
    }
    return 步们.map((步) => {
      const 一步 = 步 as { name?: unknown; tool?: unknown };
      return {
        name: typeof 一步?.name === 'string' ? 一步.name : '',
        tool: typeof 一步?.tool === 'string' ? 一步.tool : '',
      };
    });
  } catch {
    return [];
  }
}
