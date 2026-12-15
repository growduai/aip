import { useState } from 'react';

import { fetchIdentityDoctor, type IdentityDoctorReport } from '../../services/creation';

/**
 * 形象体检面板。
 *
 * **直接显示 `aim doctor` 的报告**——不自己另编一套体检口径。
 * 两套口径迟早会漂，漂了用户就不知道该信哪个。
 *
 * 缺多少就显示 doctor 说的多少：报告里写了「缺 1 处」就显示 1 处，
 * 不自己数一遍（自己数的那份迟早跟 doctor 对不上）。
 *
 * **同步报告一起显示**（`identity.bundle/1`，后端导出时同批写的）：
 * 同步的是哪一版人、哪些字段进了契约、省略了什么——
 * **没有这份报告就不许说「已同步」**（`docs/kernel.md` §2.9.1），
 * 后端没带报告时如实说「同步报告没写成」，不拿体检结论充数。
 */
export function IdentityDoctorPanel() {
  const [报告, set报告] = useState<IdentityDoctorReport | null>(null);
  const [正在体检, set正在体检] = useState(false);
  const [错误, set错误] = useState('');

  const 体检 = async () => {
    set正在体检(true);
    set错误('');
    try {
      set报告(await fetchIdentityDoctor());
    } catch (原因) {
      // **失败要说出来**：界面不能一片空白，像是什么都没发生。
      set错误(`体检失败：${原因 instanceof Error ? 原因.message : String(原因)}`);
    } finally {
      set正在体检(false);
    }
  };

  return (
    <section className="identity-doctor" aria-label="形象体检">
      <button type="button" onClick={() => void 体检()} disabled={正在体检}>
        体检形象
      </button>

      {正在体检 ? <p className="identity-doctor-note">正在体检…</p> : null}
      {错误 !== '' ? <p className="identity-doctor-error">{错误}</p> : null}

      {报告 !== null ? (
        <div className="identity-doctor-report">
          <p className="identity-doctor-state">
            {报告.ready ? '齐了' : `不齐（退出码 ${报告.exit_code}）`}
          </p>
          {报告.bundle !== undefined ? (
            <div className="identity-doctor-bundle">
              <p className="identity-doctor-sync">
                同步于人格 {报告.bundle.persona.release_id}（摘要{' '}
                {报告.bundle.bundle_digest.slice(0, 8)}）；进契约{' '}
                {报告.bundle.mapped.length} 项、省略 {报告.bundle.omitted.length}{' '}
                项、资产 {报告.bundle.assets.length} 份
              </p>
              {报告.bundle.omitted.length > 0 ? (
                <ul className="identity-doctor-omitted">
                  {报告.bundle.omitted.map((一项) => (
                    <li key={一项.field}>
                      {一项.field}：{一项.reason}
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : (
            <p className="identity-doctor-note">同步报告没写成——这次同步不能算完成</p>
          )}
          <ul className="identity-doctor-lines">
            {报告.lines.map((行, 序) => (
              <li key={序}>{行}</li>
            ))}
          </ul>
        </div>
      ) : null}
    </section>
  );
}
