/**
 * 人格字段规格。
 *
 * 字段清单与标签来自 `ui.md` §4.3.3，变更等级来自 `kernel.md` §2.1.2。
 * 页面上每个编辑项都要标出它属于哪一级——等级决定了它能不能自动改。
 */

/** 人格变更等级。 */
export type ChangeLevel = 'L0' | 'L1' | 'L2' | 'L3' | 'L4';

/** 变更等级标签。 */
export const CHANGE_LEVEL_LABELS: Record<ChangeLevel, string> = {
  L0: 'L0 · 禁止自动修改',
  L1: 'L1 · 必须人工审批',
  L2: 'L2 · 低风险可自动发布',
  L3: 'L3 · 低风险可自动发布',
  L4: 'L4 · 直接配置',
};

/** 人格资产类别。 */
export type AssetKind = 'identity' | 'tone' | 'stance' | 'taste';

/** 字段的编辑形态。 */
export type FieldKind = 'text' | 'text_list' | 'map';

/** 单个字段的规格。 */
export interface PersonaFieldSpec {
  /** 契约里的字段名。 */
  name: string;
  /** 中文标签。 */
  label: string;
  /** 该字段的变更等级。 */
  level: ChangeLevel;
  /** 编辑形态。 */
  kind: FieldKind;
}

/** 一类资产的规格。 */
export interface AssetSpec {
  kind: AssetKind;
  /** 页签上的标签。 */
  label: string;
  /** 该类资产的字段。 */
  fields: PersonaFieldSpec[];
}

/** 四类资产的字段规格。顺序与页签顺序一致。 */
export const ASSET_SPECS: AssetSpec[] = [
  {
    kind: 'identity',
    label: '身份',
    fields: [
      { name: 'display_name', label: '名称', level: 'L0', kind: 'text' },
      { name: 'positioning', label: '角色定位', level: 'L0', kind: 'text' },
      { name: 'background', label: '身份与背景', level: 'L0', kind: 'text' },
      { name: 'audience', label: '受众', level: 'L0', kind: 'text_list' },
      { name: 'redlines', label: '核心边界（红线）', level: 'L0', kind: 'text_list' },
    ],
  },
  {
    kind: 'tone',
    label: '语气',
    fields: [
      { name: 'language', label: '语言', level: 'L3', kind: 'text' },
      { name: 'style', label: '表达风格', level: 'L3', kind: 'text_list' },
      { name: 'preferences', label: '语言习惯偏好', level: 'L3', kind: 'text_list' },
      { name: 'forbidden_phrases', label: '禁用表达', level: 'L3', kind: 'text_list' },
      { name: 'vocabulary', label: '常用词汇', level: 'L3', kind: 'map' },
      { name: 'output_format', label: '默认输出格式', level: 'L3', kind: 'text' },
    ],
  },
  {
    kind: 'stance',
    label: '立场',
    fields: [
      { name: 'traits', label: '性格特征', level: 'L2', kind: 'text_list' },
      { name: 'temperament', label: '情绪倾向', level: 'L2', kind: 'text_list' },
      { name: 'values', label: '核心价值观', level: 'L1', kind: 'text_list' },
      { name: 'principles', label: '行为原则', level: 'L1', kind: 'text_list' },
      { name: 'decision_rules', label: '判断规则', level: 'L1', kind: 'text_list' },
      { name: 'allowed_behaviors', label: '允许行为', level: 'L1', kind: 'text_list' },
      { name: 'forbidden_behaviors', label: '禁止行为', level: 'L1', kind: 'text_list' },
      { name: 'uncertainty_policy', label: '不确定性处理原则', level: 'L1', kind: 'text' },
      { name: 'safety_constraints', label: '安全约束', level: 'L1', kind: 'text_list' },
    ],
  },
  {
    kind: 'taste',
    label: '审美',
    fields: [
      { name: 'topics', label: '选题领域', level: 'L2', kind: 'text_list' },
      { name: 'formats', label: '内容形式', level: 'L2', kind: 'text_list' },
      { name: 'aesthetic', label: '审美偏好', level: 'L2', kind: 'text_list' },
      { name: 'preferred_models', label: '偏好模型', level: 'L4', kind: 'text_list' },
      { name: 'preferred_tools', label: '偏好工具', level: 'L4', kind: 'text_list' },
      { name: 'modality_preferences', label: '模态偏好', level: 'L4', kind: 'map' },
    ],
  },
];

/** 某一类资产的字段规格。 */
export function fieldsOf(kind: AssetKind): PersonaFieldSpec[] {
  return ASSET_SPECS.find((spec) => spec.kind === kind)?.fields ?? [];
}
