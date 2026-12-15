import { useCallback, useEffect, useState } from 'react';

import { fieldSpec } from '../../app/personaFields';
import { publishPersona, savePersonaDraft, 空契约 } from '../../services/persona';
import {
  completeSetup,
  fetchSetupStatus,
  renamePerson,
  type SetupStatus,
} from '../../services/setup';

/**
 * 首次启动向导。
 *
 * 依据 `docs/design-alignment-v1.0.md` G-08：首版向导可简化。
 *
 * 只在**真正空白的实例**上出现（判据在存储层：实例里有没有内容）。
 * 已经用过的实例再弹一次「欢迎使用」是骚扰，不是引导。
 *
 * 四步：这是什么 → 起个名 → 定人格 → 完成。每一步都只讲一件事。
 *
 * **为什么要有「定人格」这一步**：对话要先有生效的人格版本
 * （`PersonaRuntime::load_active` 没有就报「还没有生效的人格版本」），
 * 而人格页是后来才有的页面。首装时如果没人把人格建出来，第一次对话
 * 就进不去——死锁。向导承担首装，建完就发布，之后不再出现。
 */

/** 向导共几步。 */
const 步骤数 = 4;

/** 首装时人格的默认语言。 */
const 默认语言 = '中文';

/** 向导属性。 */
export interface SetupWizardProps {
  /** 向导走完时调用：让外壳刷新实例信息（名字变了）。 */
  onDone?: () => void;
}

/** 首次启动向导。 */
export function SetupWizard({ onDone }: SetupWizardProps) {
  const [状态, set状态] = useState<SetupStatus | null>(null);
  const [读不到, set读不到] = useState(false);
  const [步, set步] = useState(0);
  const [名字, set名字] = useState('');
  const [定位, set定位] = useState('');
  const [语言, set语言] = useState(默认语言);
  const [红线, set红线] = useState('');
  const [提示, set提示] = useState('');
  const [忙碌, set忙碌] = useState(false);

  useEffect(() => {
    let active = true;

    fetchSetupStatus()
      .then((读到) => {
        if (!active) {
          return;
        }
        if (读到.setup_completed) {
          // 不用走向导：什么都不用改，也就不用多渲染一次。
          return;
        }
        set状态(读到);
        if (读到.display_name) {
          set名字(读到.display_name);
        }
      })
      .catch(() => {
        if (!active) {
          return;
        }
        // 读不到状态就不走向导：向导是引导，不是关卡。
        // 浏览器预览模式本来就没有实例，不能因为读不到就把人挡在门外。
        set读不到(true);
      });

    return () => {
      active = false;
    };
  }, []);

  const 完成 = useCallback(async () => {
    set忙碌(true);
    set提示('');
    try {
      await renamePerson(名字.trim());
      // 建人格：没有生效的人格版本，第一次对话就进不去。
      const 契约 = 空契约(状态?.person_id ?? '');
      契约.identity.display_name = 名字.trim();
      契约.identity.positioning = 定位.trim();
      契约.identity.redlines = 红线
        .split('\n')
        .map((行) => 行.trim())
        .filter((行) => 行 !== '');
      契约.tone.language = 语言.trim();
      const 草稿 = await savePersonaDraft(契约);
      await publishPersona(草稿.release_id, 'human:owner', 'setup');
      await completeSetup();
      set状态((旧) => (旧 === null ? 旧 : { ...旧, setup_completed: true }));
      onDone?.();
    } catch (error: unknown) {
      set提示(error instanceof Error ? error.message : String(error));
    } finally {
      set忙碌(false);
    }
  }, [名字, 定位, 语言, 红线, 状态, onDone]);

  const 上一步 = useCallback(() => {
    set提示('');
    set步((当前) => Math.max(0, 当前 - 1));
  }, []);

  const 下一步 = useCallback(() => {
    set提示('');
    set步((当前) => Math.min(步骤数 - 1, 当前 + 1));
  }, []);

  // 还没读到状态：先不渲染，免得闪一下。
  if (状态 === null || 读不到) {
    return null;
  }
  // 已经走过（或本来就不需要）向导：不打扰。
  if (状态.setup_completed) {
    return null;
  }

  const 名字空 = 名字.trim() === '';
  // 人格没填全就不能往下走：发布要求角色定位与红线至少一条，
  // 与其让人点「开始使用」再吃一个后端报错，不如现在就说清。
  const 人格空 = 定位.trim() === '' || 语言.trim() === '' || 红线.trim() === '';

  return (
    <div
      className="setup-wizard"
      role="dialog"
      aria-modal="true"
      aria-labelledby="setup-wizard-title"
    >
      <div className="setup-wizard-panel">
        <p className="setup-wizard-progress">
          第 {步 + 1} 步 / 共 {步骤数} 步
        </p>

        {步 === 0 && (
          <>
            <h2 id="setup-wizard-title" className="setup-wizard-title">
              欢迎使用 v-people
            </h2>
            <p className="setup-wizard-lead">
              这是跑在这台机器上的数字人工作台：对话、人格、知识、记忆与创作都在本地。
            </p>
            <ul className="setup-wizard-list">
              <li>
                数据都在本机，目录是 <code>{状态.root}</code>
              </li>
              <li>知识核验的 L0 与 L1 是必开层；L2 语义核验默认关闭，开它要先在设置里确认。</li>
              <li>模型默认用本机 mock 供应方（不联网）；要接真实模型，去设置页的「模型配置」加供应方。</li>
            </ul>
          </>
        )}

        {步 === 1 && (
          <>
            <h2 id="setup-wizard-title" className="setup-wizard-title">
              给你的数字人起个名字
            </h2>
            <label className="setup-wizard-field" htmlFor="setup-wizard-name">
              数字人名称
            </label>
            <input
              id="setup-wizard-name"
              className="setup-wizard-input"
              value={名字}
              onChange={(事件) => set名字(事件.target.value)}
            />
            <p className="setup-wizard-hint">这个名字会出现在侧边栏与顶栏。</p>
          </>
        )}

        {步 === 2 && (
          <>
            <h2 id="setup-wizard-title" className="setup-wizard-title">
              给它定个调子
            </h2>
            <p className="setup-wizard-lead">
              这几项决定它是谁、怎么说话、什么不做。其余的以后在人格页补——
              这里只要够它开始工作。
            </p>

            <label className="setup-wizard-field" htmlFor="setup-wizard-positioning">
              {fieldSpec('identity', 'positioning').label}
            </label>
            <input
              id="setup-wizard-positioning"
              className="setup-wizard-input"
              value={定位}
              onChange={(事件) => set定位(事件.target.value)}
            />

            <label className="setup-wizard-field" htmlFor="setup-wizard-language">
              {fieldSpec('tone', 'language').label}
            </label>
            <input
              id="setup-wizard-language"
              className="setup-wizard-input"
              value={语言}
              onChange={(事件) => set语言(事件.target.value)}
            />

            <label className="setup-wizard-field" htmlFor="setup-wizard-redlines">
              {fieldSpec('identity', 'redlines').label}
            </label>
            <textarea
              id="setup-wizard-redlines"
              className="setup-wizard-input"
              rows={3}
              value={红线}
              onChange={(事件) => set红线(事件.target.value)}
            />
            <p className="setup-wizard-hint">
              一行一条，至少一条——没有边界的数字人不可信。
            </p>
          </>
        )}

        {步 === 3 && (
          <>
            <h2 id="setup-wizard-title" className="setup-wizard-title">
              准备就绪
            </h2>
            <p className="setup-wizard-lead">
              数字人叫「{名字.trim()}」，是{定位.trim()}，说{语言.trim()}；
              数据放在 {状态.root}。
            </p>
            <p className="setup-wizard-hint">
              点下面的「开始使用」后，这份人格会发布并生效，之后就能对话了。
              想改名、改人格、接真实模型、调隐私开关，都去设置页。
            </p>
          </>
        )}

        {提示 && (
          <p className="setup-wizard-notice" role="alert">
            {提示}
          </p>
        )}

        <div className="setup-wizard-actions">
          {步 > 0 && (
            <button type="button" className="setup-wizard-button" onClick={上一步}>
              上一步
            </button>
          )}
          {步 < 步骤数 - 1 && (
            <button
              type="button"
              className="setup-wizard-button setup-wizard-primary"
              onClick={下一步}
              disabled={(步 === 1 && 名字空) || (步 === 2 && 人格空)}
            >
              下一步
            </button>
          )}
          {步 === 步骤数 - 1 && (
            <button
              type="button"
              className="setup-wizard-button setup-wizard-primary"
              onClick={完成}
              disabled={忙碌 || 名字空 || 人格空}
            >
              开始使用
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
