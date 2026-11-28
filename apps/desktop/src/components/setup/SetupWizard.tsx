import { useCallback, useEffect, useState } from 'react';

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
 * 三步：这是什么 → 起个名 → 完成。每一步都只讲一件���。
 */

/** 向导共几步。 */
const 步骤数 = 3;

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
      await completeSetup();
      set状态((旧) => (旧 === null ? 旧 : { ...旧, setup_completed: true }));
      onDone?.();
    } catch (error: unknown) {
      set提示(error instanceof Error ? error.message : String(error));
    } finally {
      set忙碌(false);
    }
  }, [名字, onDone]);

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
              <li>目前只接了本机 mock 供应方，真实模型还没接上。</li>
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
              准备就绪
            </h2>
            <p className="setup-wizard-lead">
              数字人叫「{名字.trim()}」，数据放在 {状态.root}。
            </p>
            <p className="setup-wizard-hint">
              之后想改名、接真实模型、调隐私开关，都去设置页。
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
              disabled={步 === 1 && 名字空}
            >
              下一步
            </button>
          )}
          {步 === 步骤数 - 1 && (
            <button
              type="button"
              className="setup-wizard-button setup-wizard-primary"
              onClick={完成}
              disabled={忙碌 || 名字空}
            >
              开始使用
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
