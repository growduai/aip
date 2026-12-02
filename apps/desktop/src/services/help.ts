import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/help.json';

/**
 * 用户手册。
 *
 * 手册随应用打包（`tauri.conf.json` 的 `bundle.resources`），
 * 界面上顶栏的「帮助」入口读的就是它。
 */
export interface UserGuide {
  /** 手册标题。 */
  title: string;
  /** 手册正文（Markdown）。 */
  markdown: string;
  /** 正文来自哪儿：资源目录里的文件，还是内嵌副本。 */
  source: string;
}

/** 读用户手册。 */
export async function fetchUserGuide(): Promise<UserGuide> {
  return await invoke<UserGuide>(contract.commands.readUserGuide);
}
