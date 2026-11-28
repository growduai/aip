import { useEffect, useState } from 'react';
import { NavLink } from 'react-router-dom';

import { getHomeOverview, type HomeActivity, type HomeOverview } from '../../services/home';
import { fetchInstanceInfo } from '../../services/instance';

/**
 * 首页工作台。
 *
 * 依据 `ui.md` §4.1：展示数字人身份、运行状态、关键数据、
 * 最近活动与常用功能入口。
 *
 * 这一页是**读**视图：看见的数都是库里真有的数，
 * 没评测过就不显示成长评分，不拿零分充数。
 */
export function HomePage() {
  const [overview, setOverview] = useState<HomeOverview | null>(null);
  const [instanceState, setInstanceState] = useState('读取中');
  const [notice, setNotice] = useState('');

  useEffect(() => {
    void (async () => {
      try {
        setOverview(await getHomeOverview());
      } catch (错误) {
        setNotice(`读取失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    })();
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const 实例 = await fetchInstanceInfo();
        setInstanceState(实例 === null ? '未连接桌面端' : '运行中');
      } catch (错误) {
        setInstanceState(错误 instanceof Error ? 错误.message : String(错误));
      }
    })();
  }, []);

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">工作台</h1>
        <p className="page-description">数字人工作台：当前状态、待办与快捷入口。</p>
      </header>

      <div className="page-layout page-layout-home">
        <section className="page-region" aria-label="当前数字人">
          <h2 className="page-region-title">当前数字人</h2>

          <div className="home-identity">
            <p className="home-identity-name">
              {overview?.display_name === '' ? '还没有数字人' : overview?.display_name}
            </p>
            <p className="home-identity-positioning">
              {overview?.positioning === '' ? '还没有定位' : overview?.positioning}
            </p>
            <p className="home-identity-state" role="status" aria-label="运行状态">
              运行状态：{instanceState}
            </p>
          </div>

          <ul className="home-metrics">
            <li className="home-metric">
              <span className="home-metric-value">{overview?.conversation_count ?? '—'}</span>
              <span className="home-metric-label">对话次数</span>
            </li>
            <li className="home-metric">
              <span className="home-metric-value">{overview?.knowledge_count ?? '—'}</span>
              <span className="home-metric-label">知识条目</span>
            </li>
            <li className="home-metric">
              <span className="home-metric-value">{overview?.artifact_count ?? '—'}</span>
              <span className="home-metric-label">创作产物</span>
            </li>
            <li className="home-metric">
              <span className="home-metric-value">{成长评分(overview)}</span>
              <span className="home-metric-label">成长评分</span>
            </li>
          </ul>

          <h3 className="home-subtitle">最近活动</h3>
          <ul className="home-activities">
            {(overview?.activities ?? []).map((活动) => (
              <li key={`${活动.kind}-${活动.title}-${活动.happened_at}`} className="home-activity">
                <span className="home-activity-kind">{活动类别名(活动.kind)}</span>
                <span className="home-activity-title">{活动.title}</span>
                <span className="home-activity-time">{活动.happened_at}</span>
              </li>
            ))}
          </ul>
          {overview !== null && overview.activities.length === 0 ? (
            <p className="home-empty">还没有活动记录。</p>
          ) : null}

          {notice !== '' ? <p className="home-notice">{notice}</p> : null}
        </section>

        <section className="page-region" aria-label="快捷入口">
          <h2 className="page-region-title">快捷入口</h2>
          <ul className="home-shortcuts">
            <li>
              <NavLink to="/chat">开始对话</NavLink>
            </li>
            <li>
              <NavLink to="/studio">创作内容</NavLink>
            </li>
            <li>
              <NavLink to="/knowledge">管理知识</NavLink>
            </li>
            <li>
              <NavLink to="/evolution">查看成长</NavLink>
            </li>
          </ul>
        </section>
      </div>
    </div>
  );
}

/**
 * 成长评分的显示。
 *
 * 没评测过就说没评过分，不拿零分充数——零分看着像「很差」，
 * 其实只是「还没测」。
 */
function 成长评分(overview: HomeOverview | null): string {
  if (overview === null) {
    return '—';
  }
  if (overview.growth_score === null) {
    return '还没评过分';
  }
  return `${Math.round(overview.growth_score * 100)}%`;
}

/** 活动类别的中文名。 */
function 活动类别名(kind: HomeActivity['kind']): string {
  switch (kind) {
    case 'persona':
      return '人格更新';
    case 'knowledge':
      return '知识导入';
    case 'conversation':
      return '对话记录';
    case 'artifact':
      return '创作产物';
  }
}
