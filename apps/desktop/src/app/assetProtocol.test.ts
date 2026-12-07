import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * asset 协议的配置守卫。
 *
 * **视频预览靠它**：播放器要的是 `asset://` 地址，协议没开就是
 * 放不出来——而界面上一片空白还不报错，最难查。
 *
 * scope 得覆盖产物目录：产物落在 `data/assets/` 与 `data/works/`
 * 下面（`docs/kernel.md` §11 的实例目录）。
 */

interface 桌面配置 {
  app: {
    security: {
      assetProtocol?: { enable: boolean; scope: string[] };
    };
  };
}

function 配置(): 桌面配置 {
  // **用工作目录拼路径**：测试跑在 `apps/desktop` 下面，
  // 配置文件在旁边的 `src-tauri/` 里。
  const 路径 = resolve(process.cwd(), 'src-tauri/tauri.conf.json');
  return JSON.parse(readFileSync(路径, 'utf8')) as 桌面配置;
}

describe('asset 协议的配置', () => {
  it('是开着的', () => {
    expect(配置().app.security.assetProtocol?.enable).toBe(true);
  });

  it('scope 覆盖产物目录', () => {
    const scope = 配置().app.security.assetProtocol?.scope ?? [];

    expect(scope).toContain('$APPDATA/**');
    expect(scope).toContain('$APPDATA/data/assets/**');
    expect(scope).toContain('$APPDATA/data/works/**');
  });
});
