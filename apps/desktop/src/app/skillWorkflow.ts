/**
 * 技能工作流的解析。
 *
 * **只有这一处**：主界面的技能详情与设置页的技能管理都要看工作流，
 * 各写一份解析，两边迟早对不上——一边显示步骤一边不显示，
 * 用户会以为版本有问题。
 *
 * 读不懂就当没有工作流：一段坏 JSON 不该让整块面板空掉
 * （`docs/ui.md` §4.1.3）。
 */

/** 工作流里的一步。 */
export interface 工作流步骤 {
  /** 这一步叫什么。 */
  name: string;
  /** 这一步调什么工具。空串表示没写。 */
  tool: string;
}

/**
 * 解析工作流，取出每一步的名字与工具。
 *
 * `workflow` 是存下来的 JSON 文本；为空或读不懂都返回空列表。
 */
export function 解析工作流步骤(workflow: string | null): 工作流步骤[] {
  if (workflow === null || workflow.trim() === '') {
    return [];
  }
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
