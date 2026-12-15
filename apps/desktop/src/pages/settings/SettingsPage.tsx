import { useCallback, useEffect, useState } from 'react';

import {
  checkLocalModel,
  fetchLocalModelEndpoint,
  getCapabilityConfig,
  listInstancePaths,
  listLocalModels,
  listModelProfiles,
  listProviderConfigs,
  saveLocalModelEndpoint,
  saveModelProfile,
  saveProviderConfig,
  selectLocalModel,
  setCapabilitySwitch,
  type InstancePaths,
} from '../../services/settings';
import { listSkills, listSkillVersions, toggleSkill, type SkillView } from '../../services/skill';
import { fetchTasksByTool } from '../../services/task';
import type { TaskHit } from '../../services/model';
import { ConfirmDialog } from '../../components/common/ConfirmDialog';
import {
  deleteUserTool,
  listTools,
  listToolVersions,
  listUserTools,
  registerUserTool,
  setToolQuota,
  toggleTool,
  toolQuotaUsage,
  type Tool,
  type ToolQuotaUsage,
  type UserTool,
} from '../../services/tool';
import {
  checkEngine,
  getEngineConfig,
  getEngineStatus,
  saveEngineConfig,
  type EngineCheckReport,
  type EngineConfig,
  type EngineStatus,
} from '../../services/engine';
import { TaskHitList } from '../../components/panels/TaskHitList';
import { 解析工作流步骤 } from '../../app/skillWorkflow';
import {
  createBackup,
  exportInstance,
  importInstance,
  listBackups,
  restoreBackup,
  type BackupInfo,
} from '../../services/backup';
import {
  clearLogs,
  exportDiagnostics,
  getDiagnostics,
  listLogs,
  type DiagnosticReport,
  type LogEntry,
} from '../../services/diagnostics';
import type {
  CapabilityConfig,
  ModelProfile,
  ProviderConfig,
  ProviderKind,
  SkillVersion,
  ToolVersion,
  本地模型状态,
} from '../../services/model';

/**
 * 设置页。
 *
 * 依据 `docs/ui.md` §4.8：实例与能力配置。
 * 页面分成三块（`pageLayouts.ts` 里的区域）：
 * 实例配置、模型与能力配置、隐私配置。
 *
 * **L2 语义核验默认关闭**，开它要先确认——默认开启会在用户
 * 不知情时把本地资料发往远程，并产生不可预期的调用费用
 * （`docs/kernel.md` §2.7.4）。L0 与 L1 是必开层，界面上直接不给开关。
 */

/** 能力名：知识核验。 */
const 能力_知识核验 = 'knowledge_verification';

/** 能力名：隐私。 */
const 能力_隐私 = 'privacy';

/** 核验分层开关：语义核验（必开层 L0、L1 后端不给关）。 */
const 开关_L2 = 'l2_semantic';

/** 隐私开关。 */
const 开关_允许远程调用 = 'allow_remote_calls';
const 开关_允许发送知识片段 = 'allow_knowledge_chunks';
const 开关_允许发送记忆上下文 = 'allow_memory_context';
const 开关_敏感过滤 = 'sensitive_filter';

/** 供应方种类。 */
const 种类选项: { value: ProviderKind; label: string }[] = [
  { value: 'llm', label: '文本大模型' },
  { value: 'embedding', label: '向量嵌入' },
  { value: 'asr', label: '语音转写' },
  { value: 'tts', label: '语音合成' },
  { value: 'image', label: '图像生成' },
  { value: 'video', label: '视频生成' },
];

/**
 * 某个开关的默认值。
 *
 * 敏感信息过滤默认开：它是保护性的。
 * 其余一律默认关——本机优先，用户不点头就不往外发。
 */
function 开关默认值(键: string): boolean {
  return 键 === 开关_敏感过滤;
}

/** 读一个开关：配了就按配的走，没配看默认值。 */
function 读开关(配置: CapabilityConfig | null, 键: string): boolean {
  if (配置 === null) {
    return 开关默认值(键);
  }
  const 值 = 配置.config[键];
  if (值 === undefined) {
    return 开关默认值(键);
  }
  return 值 === 'true';
}

/** 设置页。 */
export function SettingsPage() {
  const [providers, setProviders] = useState<ProviderConfig[]>([]);
  const [profiles, setProfiles] = useState<ModelProfile[]>([]);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [核验配置, set核验配置] = useState<CapabilityConfig | null>(null);
  const [隐私配置, set隐私配置] = useState<CapabilityConfig | null>(null);
  const [paths, setPaths] = useState<InstancePaths | null>(null);
  const [skills, setSkills] = useState<SkillView[]>([]);
  const [tools, setTools] = useState<Tool[]>([]);
  /** 展开了版本历史的技能：null = 一个都没展开。 */
  const [展开的技能, set展开的技能] = useState<string | null>(null);
  /** 每个技能的版本历史，按技能分开存。 */
  const [版本缓存, set版本缓存] = useState<Record<string, SkillVersion[]>>({});
  /** 展开了版本历史的工具：null = 一个都没展开。 */
  const [展开的工具, set展开的工具] = useState<string | null>(null);
  /** 每个工具的版本历史，按工具分开存。 */
  const [工具版本缓存, set工具版本缓存] = useState<Record<string, ToolVersion[]>>({});
  /** 展开了任务记录的工具：null = 一个都没展开。 */
  const [展开任务的工具, set展开任务的工具] = useState<string | null>(null);
  /** 每个工具跑过哪些任务，按工具分开存。 */
  const [工具任务缓存, set工具任务缓存] = useState<Record<string, TaskHit[]>>({});
  /** 查工具任务时的错误：查不到就说查不到，不显示空列表充数。 */
  const [工具任务错误, set工具任务错误] = useState<Record<string, string>>({});
  /**
   * 每个工具的配额余量。
   *
   * **数字是后端从审计表数出来的**：不是界面上记的——
   * 界面上记的数会跟真实调用次数漂（`docs/kernel.md` §9.1）。
   */
  const [配额余量缓存, set配额余量缓存] = useState<Record<string, ToolQuotaUsage>>({});
  /**
   * 正在填的配额表单，按工具分开存。
   *
   * **单独一份，不跟着刷新走**：刷新是为了更新读回来的数据，
   * 而用户正在填的表单不能被刷新冲掉。
   */
  const [配额表单, set配额表单] = useState<Record<string, { 限额: string; 窗口秒: string }>>({});
  /** 用户自己加的那些工具。 */
  const [用户工具, set用户工具] = useState<UserTool[]>([]);
  /**
   * 正在填的用户工具表单。
   *
   * **单独一份，不跟着刷新走**：刷新是为了更新读回来的数据，
   * 而用户正在填的表单不能被刷新冲掉（跟配额表单一个道理）。
   */
  const [用户工具表单, set用户工具表单] = useState({
    标识: '',
    显示名: '',
    说明: '',
    方法: 'GET',
    地址: '',
    时限秒: '20',
    密钥引用: '',
  });
  const [notice, setNotice] = useState('');
  const [待确认L2, set待确认L2] = useState(false);
  // **不可逆操作先确认**（docs/ui.md §5.1）：删除工具、恢复备份与导入实例包
  // 都不是能「点错了再点回来」的动作，先弹框说清对象与后果。
  const [待删工具, set待删工具] = useState<UserTool | null>(null);
  const [待恢复备份, set待恢复备份] = useState<string | null>(null);
  const [待导入包, set待导入包] = useState<string | null>(null);
  /** 导出实例后包的位置：界面上要把「去哪拿」说给人听。 */
  const [导出包路径, set导出包路径] = useState('');
  /** 迁移输入框里正在填的包路径——跟引擎路径一个填法。 */
  const [导入包路径, set导入包路径] = useState('');
  /** 导入成功的包：把「这是哪一时点的包」说给人听。 */
  const [已导入包, set已导入包] = useState<BackupInfo | null>(null);
  /** 诊断包要不要带上最近日志：默认不带——不点头就不往外多给东西。 */
  const [诊断带日志, set诊断带日志] = useState(false);
  /** 诊断包导出后的位置：界面上要把「去哪拿」说给人听。 */
  const [诊断包路径, set诊断包路径] = useState('');
  /** 清日志的确认框挂载位。 */
  const [待清日志, set待清日志] = useState(false);

  /**
   * 引擎配置的表单值。
   *
   * **单独一份，不跟着刷新走**：刷新是为了更新读回来的数据，
   * 而用户正在填的表单不能被刷新冲掉（跟「新供应方」那些字段一个道理）。
   */
  const [引擎表单, set引擎表单] = useState<EngineConfig>({
    aim: '',
    aid: '',
    aiv: '',
    python: '',
  });
  /** 当前生效的引擎路径状态。 */
  const [引擎状态, set引擎状态] = useState<EngineStatus | null>(null);
  /** 体检结果：没点过就是空。 */
  const [引擎体检, set引擎体检] = useState<EngineCheckReport | null>(null);

  /**
   * 本地模型地址的表单值。
   *
   * **单独一份，不跟着刷新走**：刷新是为了更新读回来的数据，
   * 而用户正在填的地址不能被刷新冲掉（跟引擎表单一个道理）。
   */
  const [本地地址, set本地地址] = useState('');
  /**
   * 本机服务上的模型清单。
   *
   * **后端真的发请求读出来的**：发不出去就报错，
   * 不会拿一个空数组冒充「服务上就这些模型」（`docs/kernel.md` §9.1）。
   */
  const [本地模型清单, set本地模型清单] = useState<string[]>([]);
  /** 本地模型的状态：探活的结果。没点过就是空。 */
  const [本地状态, set本地状态] = useState<本地模型状态 | null>(null);

  const [新供应方标识, set新供应方标识] = useState('');
  const [新供应方显示名, set新供应方显示名] = useState('');
  const [新供应方种类, set新供应方种类] = useState<ProviderKind>('llm');
  const [新供应方地址, set新供应方地址] = useState('');
  const [新供应方密钥引用, set新供应方密钥引用] = useState('');

  const [新模型标识, set新模型标识] = useState('');
  const [新模型供应方, set新模型供应方] = useState('');
  const [新模型温度, set新模型温度] = useState('');
  const [新模型上下文, set新模型上下文] = useState('');
  const [新模型超时, set新模型超时] = useState('');

  const 刷新 = useCallback(async () => {
    setProviders(await listProviderConfigs());
    setProfiles(await listModelProfiles());
    setPaths(await listInstancePaths());
    set核验配置(await getCapabilityConfig(能力_知识核验));
    set隐私配置(await getCapabilityConfig(能力_隐私));
    setSkills(await listSkills(false));
    const 工具列表 = await listTools();
    setTools(工具列表);
    await 刷新配额余量(工具列表);
    set用户工具(await listUserTools());
    setBackups(await listBackups());
    setReport(await getDiagnostics());
    setLogs(await listLogs(50));
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        await 刷新();
      } catch (错误) {
        setNotice(`读取失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
      try {
        await 加载引擎();
      } catch (错误) {
        setNotice(`读取引擎配置失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
      try {
        await 加载本地地址();
      } catch (错误) {
        setNotice(`读取本地模型地址失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    })();
  }, [刷新]);

  /**
   * 读引擎配置与生效状态。
   *
   * **配置填进表单，状态单放**：表单是用户正在改的，
   * 状态是后台算出来的「现在用的是哪一个」——两回事。
   */
  async function 加载引擎() {
    set引擎表单(await getEngineConfig());
    set引擎状态(await getEngineStatus());
  }

  /**
   * 读每个工具的配额余量。
   *
   * **数不出来就不显示**：宁可少说一句，也不拿一个猜的数填上去
   * （`docs/kernel.md` §9.1）。
   */
  async function 刷新配额余量(工具列表: Tool[]) {
    const 余量: Record<string, ToolQuotaUsage> = {};
    for (const 工具 of 工具列表) {
      try {
        余量[工具.tool_id] = await toolQuotaUsage(工具.tool_id);
      } catch {
        // 读不出来就不给这个工具显示余量——空着比编一个强。
      }
    }
    set配额余量缓存(余量);
  }

  /** 存引擎配置，再把生效状态刷新一遍。 */
  async function 保存引擎配置() {
    setNotice('');
    try {
      await saveEngineConfig(引擎表单);
      setNotice('引擎配置已保存');
      set引擎状态(await getEngineStatus());
    } catch (错误) {
      setNotice(`保存失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 体检。
   *
   * **这一条是真的去跑**：探针、目录、版本都要有实际执行的结果。
   * 跑不出来就说跑不出来，不许拿静态结论充数。
   */
  async function 体检引擎() {
    setNotice('');
    try {
      set引擎体检(await checkEngine());
    } catch (错误) {
      setNotice(`体检跑不起来：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 读本地模型地址。
   *
   * **单独加载，不跟着刷新走**：刷新是为了更新读回来的数据，
   * 而用户正在填的地址不能被刷新冲掉（跟引擎表单一个道理）。
   */
  async function 加载本地地址() {
    set本地地址(await fetchLocalModelEndpoint());
  }

  /**
   * 存本地模型地址。
   *
   * **只存地址**：本机推理服务默认没有密钥，这一栏没有密钥可填
   * （`docs/kernel.md` §5.4）。
   */
  async function 保存本地地址() {
    await 执行(() => saveLocalModelEndpoint(本地地址.trim()), '本地模型地址已保存');
  }

  /**
   * 读本机服务上的模型清单。
   *
   * **后端是真的发请求**：发不出去就报错，
   * 不拿一个空清单冒充「服务上就这些模型」（`docs/kernel.md` §9.1）。
   */
  async function 读本地模型清单() {
    setNotice('');
    try {
      set本地模型清单(await listLocalModels());
    } catch (错误) {
      set本地模型清单([]);
      setNotice(`读不到模型清单：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 本地模型的状态检查。
   *
   * **真的去连一下**：连上了说连上了，连不上说连不上。
   */
  async function 检查本地模型() {
    setNotice('');
    try {
      set本地状态(await checkLocalModel());
    } catch (错误) {
      set本地状态(null);
      setNotice(`状态检查跑不起来：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  /**
   * 选用本机服务上的一个模型。
   *
   * **存成模型档案**：本地供应方要知道跑哪个模型，
   * 靠的就是这份档案——没存档案它就不启用（`docs/kernel.md` §11.2）。
   *
   * **档案由后端建**：这里只报「选了哪个模型」。
   */
  async function 选用本地模型(模型: string) {
    await 执行(() => selectLocalModel(模型), `已选用模型 ${模型}`);
  }

  async function 执行(action: () => Promise<unknown>, 成功提示?: string) {
    setNotice('');
    try {
      const 结果 = await action();
      if (成功提示 !== undefined) {
        setNotice(成功提示);
      } else if (typeof 结果 === 'string') {
        // 动作自己带回的说明（比如「重启后生效」）比通用提示有用。
        setNotice(结果);
      }
      await 刷新();
    } catch (错误) {
      setNotice(`操作失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 保存供应方() {
    if (新供应方标识.trim() === '' || 新供应方显示名.trim() === '') {
      setNotice('供应方标识与显示名都要填');
      return;
    }
    const provider: ProviderConfig = {
      provider_id: 新供应方标识.trim(),
      display_name: 新供应方显示名.trim(),
      kind: 新供应方种类,
      endpoint: 新供应方地址.trim() === '' ? null : 新供应方地址.trim(),
      // 密钥只存钥匙串的引用：明文密钥不进这里（`docs/kernel.md` §6.1）。
      api_key_ref: 新供应方密钥引用.trim() === '' ? null : 新供应方密钥引用.trim(),
      enabled: true,
      config: {},
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    await 执行(() => saveProviderConfig(provider), '供应方已保存');
    set新供应方标识('');
    set新供应方显示名('');
    set新供应方地址('');
    set新供应方密钥引用('');
  }

  async function 保存模型档案() {
    if (新模型标识.trim() === '' || 新模型供应方 === '') {
      setNotice('模型标识与供应方都要填');
      return;
    }
    const profile: ModelProfile = {
      model_profile_id: `mp-${Date.now()}`,
      provider_id: 新模型供应方,
      model_id: 新模型标识.trim(),
      model_version: null,
      temperature: 新模型温度.trim() === '' ? null : Number(新模型温度),
      context_window: 新模型上下文.trim() === '' ? null : Number(新模型上下文),
      timeout_ms: 新模型超时.trim() === '' ? null : Number(新模型超时),
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    await 执行(() => saveModelProfile(profile), '模型档案已保存');
    set新模型标识('');
    set新模型温度('');
    set新模型上下文('');
    set新模型超时('');
  }

  async function 建备份() {
    await 执行(() => createBackup(), '备份已创建');
  }

  async function 恢复备份(备份标识: string) {
    await 执行(() => restoreBackup(备份标识));
  }

  /**
   * 导出实例：后端建一份完整备份并把包拷进导出目录。
   *
   * 导出的路径不用通用提示——「去哪拿文件」要原样显示出来。
   */
  async function 导出实例() {
    set导出包路径('');
    await 执行(async () => {
      const 导出 = await exportInstance();
      set导出包路径(导出.exported_path);
      return `已导出实例包，同批建了备份 ${导出.backup.backup_id}`;
    });
  }

  /**
   * 导入实例包：路径来自确认对话框锁定的那一份。
   *
   * 包的时刻与 schema 从返回的清单来，界面拼着说——
   * 「重启后生效」与「会覆盖当前数据」在对话框里已经说过，这里报结果。
   */
  async function 导入实例包(包路径: string) {
    set已导入包(null);
    await 执行(async () => {
      const 包 = await importInstance(包路径);
      set已导入包(包);
      return `包 ${包.backup_id} 已校验并就位，重启应用后生效。`;
    });
  }

  /**
   * 导出诊断包：脱敏在装配时做完，这里只管把「去哪拿」显示出来。
   */
  async function 导出诊断包() {
    set诊断包路径('');
    await 执行(async () => {
      const 路径 = await exportDiagnostics(诊断带日志);
      set诊断包路径(路径);
      return '诊断包已生成';
    });
  }

  /** 清空日志：先确认（docs/ui.md §5.1），删了就没了。 */
  async function 清日志() {
    await 执行(async () => {
      await clearLogs();
      setLogs([]);
      return '日志已清空';
    });
  }

  async function 切换隐私开关(键: string, 值: boolean) {
    await 执行(() => setCapabilitySwitch(能力_隐私, undefined, 键, 值));
  }

  /**
   * 保存配额。
   *
   * **限额与窗口一起填**：只填一个说不清「多久调几次」——
   * 自己猜一个默认值不是用户的意思。
   */
  async function 保存配额(toolId: string) {
    const 表单 = 配额表单[toolId];
    const 限额文本 = 表单?.限额 ?? 限额初值(工具按标识(tools, toolId));
    const 窗口文本 = 表单?.窗口秒 ?? 窗口初值(工具按标识(tools, toolId));
    const 限额 = 限额文本.trim() === '' ? null : Number(限额文本);
    const 窗口秒 = 窗口文本.trim() === '' ? null : Number(窗口文本);

    if ((限额 === null) !== (窗口秒 === null)) {
      setNotice('配额要连限额与窗口一起填：只填一个说不清「多久调几次」');
      return;
    }
    if (限额 !== null && (!Number.isInteger(限额) || 限额 <= 0)) {
      setNotice('配额限额要是正整数');
      return;
    }
    if (窗口秒 !== null && (!Number.isInteger(窗口秒) || 窗口秒 <= 0)) {
      setNotice('配额窗口要是正整数秒');
      return;
    }
    await 执行(() => setToolQuota(toolId, 限额, 窗口秒), '配额已保存');
  }

  /**
   * 保存一个用户自定义工具。
   *
   * **密钥填引用**：填的是「哪个环境变量」，不是密钥本身——
   * 密钥进数据库就等于把它抄了一份到别处（`docs/kernel.md` §5.4）。
   */
  async function 保存用户工具() {
    const 标识 = 用户工具表单.标识.trim();
    const 显示名 = 用户工具表单.显示名.trim();
    const 地址 = 用户工具表单.地址.trim();
    const 时限 = Number(用户工具表单.时限秒.trim());
    const 密钥引用 = 用户工具表单.密钥引用.trim();

    if (标识 === '') {
      setNotice('要给这个工具一个标识：技能的工作流按它引用');
      return;
    }
    if (显示名 === '') {
      setNotice('要给这个工具一个显示名');
      return;
    }
    if (!地址.startsWith('http://') && !地址.startsWith('https://')) {
      setNotice('地址要填 http(s) 开头的那一串');
      return;
    }
    if (!Number.isInteger(时限) || 时限 <= 0 || 时限 > 30) {
      setNotice('时限要是 1 到 30 秒之间的整数');
      return;
    }
    // 密钥只认引用：看着像密钥的一律拒了。
    if (密钥引用 !== '' && !密钥引用.startsWith('env:')) {
      setNotice('密钥要填引用（env:变量名），不是密钥本身');
      return;
    }

    await 执行(
      async () => {
        await registerUserTool(
          标识,
          显示名,
          用户工具表单.说明.trim(),
          用户工具表单.方法,
          地址,
          时限,
          密钥引用 === '' ? null : 密钥引用,
        );
        set用户工具(await listUserTools());
        set用户工具表单({
          标识: '',
          显示名: '',
          说明: '',
          方法: 'GET',
          地址: '',
          时限秒: '20',
          密钥引用: '',
        });
      },
      '用户工具已保存',
    );
  }

  /** 删掉一个用户自定义工具。 */
  async function 删除用户工具(toolId: string) {
    await 执行(
      async () => {
        await deleteUserTool(toolId);
        set用户工具(await listUserTools());
      },
      '用户工具已删除',
    );
  }

  async function 确认开启L2() {
    set待确认L2(false);
    await 执行(() => setCapabilitySwitch(能力_知识核验, undefined, 开关_L2, true), '语义核验已开启');
  }

  /**
   * 展开（或收起）某个技能的版本历史。
   *
   * 没人点的时候不查——版本历史要读库。
   */
  async function 展开版本(skillId: string) {
    if (展开的技能 === skillId) {
      set展开的技能(null);
      return;
    }
    set展开的技能(skillId);
    await 执行(async () => {
      const 版本 = await listSkillVersions(skillId);
      set版本缓存((当前) => ({ ...当前, [skillId]: 版本 }));
    });
  }

  /** 某个技能的版本历史；没读过就是空。 */
  function 版本历史(skillId: string): SkillVersion[] {
    return 版本缓存[skillId] ?? [];
  }

  /**
   * 展开（或收起）某个工具的版本历史。
   *
   * 与技能版本一个路数：没人点的时候不查。
   */
  async function 展开工具版本(toolId: string) {
    if (展开的工具 === toolId) {
      set展开的工具(null);
      return;
    }
    set展开的工具(toolId);
    await 执行(async () => {
      const 版本 = await listToolVersions(toolId);
      set工具版本缓存((当前) => ({ ...当前, [toolId]: 版本 }));
    });
  }

  /** 某个工具的版本历史；没读过就是空。 */
  function 工具版本历史(toolId: string): ToolVersion[] {
    return 工具版本缓存[toolId] ?? [];
  }

  /**
   * 展开（或收起）某个工具跑过哪些任务。
   *
   * **查不出来就说查不出来**：出错时记下错误，不拿空列表冒充
   * 「没有任务用过它」（`AGENTS.md` §9.1）。
   */
  async function 展开工具任务(toolId: string) {
    if (展开任务的工具 === toolId) {
      set展开任务的工具(null);
      return;
    }
    set展开任务的工具(toolId);
    try {
      const 命中 = await fetchTasksByTool(toolId);
      set工具任务缓存((当前) => ({ ...当前, [toolId]: 命中 }));
      set工具任务错误((当前) => ({ ...当前, [toolId]: '' }));
    } catch (错误) {
      set工具任务错误((当前) => ({
        ...当前,
        [toolId]: 错误 instanceof Error ? 错误.message : String(错误),
      }));
    }
  }

  const 本机供应方 = providers.filter((项) => 项.config.local === 'true');
  const 语音供应方 = providers.filter((项) => 项.kind === 'tts');

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">实例与能力配置</h1>
        <p className="page-description">配置实例、模型能力与隐私策略。</p>
      </header>

      <div className="page-layout page-layout-settings">
        <section className="page-region" aria-label="实例配置">
          <h2 className="page-region-title">实例配置</h2>

          <h3 className="settings-subtitle">诊断</h3>
          <ul className="settings-diagnostic-list">
            <li>
              <span>应用版本</span>
              <span>{report?.app_version ?? '—'}</span>
            </li>
            <li>
              <span>schema 版本</span>
              <span>
                {report === null
                  ? '—'
                  : `${report.schema_version} / ${report.latest_schema_version}`}
              </span>
            </li>
            <li>
              <span>业务表</span>
              <span>{report?.table_count ?? '—'} 张</span>
            </li>
            <li>
              <span>资产文件</span>
              <span>
                {report === null ? '—' : `${report.asset_files} 个 · ${report.asset_bytes} 字节`}
              </span>
            </li>
            <li>
              <span>模型供应方</span>
              <span>{report?.provider_id ?? '—'}</span>
            </li>
          </ul>
          <h4 className="settings-subtitle">最近日志</h4>
          <ul className="settings-log-list">
            {logs.map((条目, 序) => (
              <li key={`${条目.at}-${序}`}>
                <span className="settings-log-level">{条目.level}</span>
                <span className="settings-log-message">{条目.message}</span>
                <span className="settings-log-time">{条目.at}</span>
              </li>
            ))}
          </ul>
          {logs.length === 0 ? <p className="settings-note">还没有日志。</p> : null}
          <p className="settings-note">
            日志按天轮转：单文件 5 MB，最多留 30 份，更旧的自动删。
          </p>
          <button type="button" onClick={() => set待清日志(true)}>
            清空日志
          </button>

          <h3 className="settings-subtitle">诊断包</h3>
          <p className="settings-note">
            生成一份可以发给支持的人的包：应用与 schema 版本、操作系统、引擎仓的钉住提交、
            脱敏后的配置结构（只带开关与供应方种类，<strong>不带接口地址与密钥</strong>）、
            最近任务的标识与状态。
          </p>
          <label>
            <input
              type="checkbox"
              checked={诊断带日志}
              onChange={(事件) => set诊断带日志(事件.target.checked)}
            />
            带上最近 200 条日志
          </label>
          <button type="button" onClick={() => void 导出诊断包()}>
            生成诊断包
          </button>
          {诊断包路径 !== '' ? (
            <p className="settings-note">已导出到：{诊断包路径}</p>
          ) : null}

          <h3 className="settings-subtitle">数据管理</h3>
          <dl className="settings-paths">
            <dt>实例目录</dt>
            <dd>{paths?.root ?? '读取中'}</dd>
            <dt>数据库</dt>
            <dd>{paths?.database ?? '读取中'}</dd>
            <dt>文件资产</dt>
            <dd>{paths?.assets ?? '读取中'}</dd>
            <dt>模型文件</dt>
            <dd>{paths?.models ?? '读取中'}</dd>
            <dt>日志</dt>
            <dd>{paths?.logs ?? '读取中'}</dd>
            <dt>备份</dt>
            <dd>{paths?.backups ?? '读取中'}</dd>
            <dt>导出</dt>
            <dd>{paths?.exports ?? '读取中'}</dd>
          </dl>

          <h3 className="settings-subtitle">备份恢复</h3>
          <p className="settings-note">
            备份含数据库的一致快照、资产与配置。恢复要重启应用后才生效——
            应用开着数据库的时候把它换掉，连接会拿着旧文件继续跑。
          </p>
          <ul className="settings-backup-list">
            {backups.map((备份) => (
              <li key={备份.backup_id}>
                <p className="settings-backup-name">{备份.backup_id}</p>
                <p className="settings-backup-meta">
                  {备份.created_at} · 数据库 {备份.database_bytes} 字节 · 资产与配置{' '}
                  {备份.asset_bytes} 字节
                </p>
                <button type="button" onClick={() => set待恢复备份(备份.backup_id)}>
                  恢复这份备份
                </button>
              </li>
            ))}
          </ul>
          {backups.length === 0 ? <p className="settings-note">还没有备份。</p> : null}
          <button type="button" onClick={() => void 建备份()}>
            创建备份
          </button>

          <h3 className="settings-subtitle">导出与迁移</h3>
          <p className="settings-note">
            导出把整份实例打包成一个 zip（数据库、资产、配置、作品目录），落进导出目录，
            同批也建一份备份。<strong>密钥不跟着包走</strong>——模型供应方的密钥在系统钥匙串里。
          </p>
          <button type="button" onClick={() => void 导出实例()}>
            导出实例
          </button>
          {导出包路径 !== '' ? (
            <p className="settings-note">已导出到：{导出包路径}</p>
          ) : null}

          <p className="settings-note">
            迁移到另一台机器：把导出的包拷过去，在这台机器上填包的路径导入。
            导入前会校验包的格式、校验和与 schema 兼容性，过了才就位；
            <strong>重启应用后生效，当前数据会被包里的覆盖</strong>。
          </p>
          <div className="settings-form">
            <label htmlFor="instance-package-path">实例包路径</label>
            <input
              id="instance-package-path"
              value={导入包路径}
              onChange={(事件) => set导入包路径(事件.target.value)}
              placeholder="/path/to/vpeople-backup.zip"
            />
          </div>
          <button
            type="button"
            disabled={导入包路径.trim() === ''}
            onClick={() => set待导入包(导入包路径.trim())}
          >
            导入这个包
          </button>
          {已导入包 ? (
            <p className="settings-note">
              包 {已导入包.backup_id}（{已导入包.created_at}，schema v{已导入包.schema_version}
              ）已校验并就位，重启应用后生效。
            </p>
          ) : null}
        </section>

        <section className="page-region" aria-label="模型与能力配置">
          <h2 className="page-region-title">模型与能力配置</h2>

          <h3 className="settings-subtitle">模型配置</h3>
          <ul className="settings-provider-list">
            {providers.map((provider) => (
              <li key={provider.provider_id} className="settings-provider">
                <p className="settings-provider-name">
                  {provider.display_name}
                  <span className="settings-provider-kind">
                    {种类选项.find((项) => 项.value === provider.kind)?.label ?? provider.kind}
                  </span>
                </p>
                <p className="settings-provider-meta">
                  地址：{provider.endpoint ?? '未填'} · 密钥引用：{provider.api_key_ref ?? '未填'}
                </p>
              </li>
            ))}
          </ul>

          <div className="settings-form">
            <label htmlFor="settings-provider-id">供应方标识</label>
            <input
              id="settings-provider-id"
              value={新供应方标识}
              onChange={(event) => set新供应方标识(event.target.value)}
            />
            <label htmlFor="settings-provider-name">供应方显示名</label>
            <input
              id="settings-provider-name"
              value={新供应方显示名}
              onChange={(event) => set新供应方显示名(event.target.value)}
            />
            <label htmlFor="settings-provider-kind">服务种类</label>
            <select
              id="settings-provider-kind"
              value={新供应方种类}
              onChange={(event) => set新供应方种类(event.target.value as ProviderKind)}
            >
              {种类选项.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
            <label htmlFor="settings-provider-endpoint">接口地址</label>
            <input
              id="settings-provider-endpoint"
              value={新供应方地址}
              onChange={(event) => set新供应方地址(event.target.value)}
            />
            <label htmlFor="settings-provider-key">密钥引用</label>
            <input
              id="settings-provider-key"
              value={新供应方密钥引用}
              placeholder="钥匙串里的引用，不是密钥本身"
              onChange={(event) => set新供应方密钥引用(event.target.value)}
            />
            <button type="button" onClick={() => void 保存供应方()}>
              保存供应方
            </button>
          </div>

          <h3 className="settings-subtitle">模型档案</h3>
          <ul className="settings-profile-list">
            {profiles.map((profile) => (
              <li key={profile.model_profile_id}>
                {profile.model_id} · 供应方 {profile.provider_id} · 温度{' '}
                {profile.temperature ?? '默认'} · 上下文{' '}
                {profile.context_window ?? '默认'}
              </li>
            ))}
          </ul>

          <div className="settings-form">
            <label htmlFor="settings-profile-model">模型标识</label>
            <input
              id="settings-profile-model"
              value={新模型标识}
              onChange={(event) => set新模型标识(event.target.value)}
            />
            <label htmlFor="settings-profile-provider">供应方</label>
            <select
              id="settings-profile-provider"
              value={新模型供应方}
              onChange={(event) => set新模型供应方(event.target.value)}
            >
              <option value="">请选择</option>
              {providers.map((provider) => (
                <option key={provider.provider_id} value={provider.provider_id}>
                  {provider.display_name}
                </option>
              ))}
            </select>
            <label htmlFor="settings-profile-temperature">温度</label>
            <input
              id="settings-profile-temperature"
              value={新模型温度}
              onChange={(event) => set新模型温度(event.target.value)}
            />
            <label htmlFor="settings-profile-context">上下文窗口</label>
            <input
              id="settings-profile-context"
              value={新模型上下文}
              onChange={(event) => set新模型上下文(event.target.value)}
            />
            <label htmlFor="settings-profile-timeout">超时（毫秒）</label>
            <input
              id="settings-profile-timeout"
              value={新模型超时}
              onChange={(event) => set新模型超时(event.target.value)}
            />
            <button type="button" onClick={() => void 保存模型档案()}>
              保存模型档案
            </button>
          </div>

          <h3 className="settings-subtitle">本地模型</h3>
          <p className="settings-note">
            本机推理服务（Ollama / vLLM / LM Studio）走 OpenAI 兼容协议：
            地址填到 <code>/v1</code> 那一层，比如 <code>http://127.0.0.1:11434/v1</code>。
            <strong>本机服务默认没有密钥</strong>，所以这里不填密钥。
          </p>
          <div className="settings-form">
            <label htmlFor="settings-local-endpoint">本地模型地址</label>
            <input
              id="settings-local-endpoint"
              value={本地地址}
              onChange={(event) => set本地地址(event.target.value)}
            />
            <button type="button" onClick={() => void 保存本地地址()}>
              保存地址
            </button>
            <button type="button" onClick={() => void 读本地模型清单()}>
              读模型列表
            </button>
            <button type="button" onClick={() => void 检查本地模型()}>
              状态检查
            </button>
          </div>
          {本地状态 !== null && (
            <p className="settings-note">
              {本地状态.reachable
                ? `连上了：${本地状态.endpoint}（${本地状态.detail}）`
                : `连不上：${本地状态.endpoint} —— ${本地状态.detail}`}
            </p>
          )}
          {本地模型清单.length > 0 && (
            <ul className="settings-profile-list">
              {本地模型清单.map((模型) => (
                <li key={模型}>
                  {模型}{' '}
                  <button type="button" onClick={() => void 选用本地模型(模型)}>
                    用它
                  </button>
                </li>
              ))}
            </ul>
          )}
          <p className="settings-note">
            模型列表与状态检查<strong>是真的发请求</strong>：
            发不出去就报连不上，不会拿一个空列表冒充「服务上就这些模型」。
            选了模型之后本地供应方才启用——本机跑得快，也不用密钥。
          </p>
          <ul className="settings-profile-list">
            {本机供应方.map((provider) => (
              <li key={provider.provider_id}>
                {provider.display_name} · {provider.endpoint ?? '未填地址'}
              </li>
            ))}
          </ul>

          <h3 className="settings-subtitle">语音配置</h3>
          <ul className="settings-profile-list">
            {语音供应方.map((provider) => (
              <li key={provider.provider_id}>
                {provider.display_name} · {provider.endpoint ?? '未填地址'}
              </li>
            ))}
          </ul>
          <p className="settings-note">
            音色、语速与音调归表达资产管（<code>docs/kernel.md</code> §2.11），
            <strong>改它们的地方在创作工坊页的「声音」那一栏</strong>
            ——这儿管的是供应方与模型档案，不是这些参数。
          </p>

          <h3 className="settings-subtitle">引擎</h3>
          <p className="settings-note">
            「数字创作人」这条流水线要三个引擎仓（aim / aid / aiv）。
            <strong>它们不在安装包里</strong>，要另外装——这里填它们在本机的路径。
          </p>
          <div className="settings-form">
            <label htmlFor="engine-aim">aim 仓（形象契约与素材）</label>
            <input
              id="engine-aim"
              value={引擎表单.aim}
              onChange={(event) =>
                set引擎表单((当前) => ({ ...当前, aim: event.target.value }))
              }
            />
            <label htmlFor="engine-aid">aid 仓（图文编译）</label>
            <input
              id="engine-aid"
              value={引擎表单.aid}
              onChange={(event) =>
                set引擎表单((当前) => ({ ...当前, aid: event.target.value }))
              }
            />
            <label htmlFor="engine-aiv">aiv 仓（出片流水线）</label>
            <input
              id="engine-aiv"
              value={引擎表单.aiv}
              onChange={(event) =>
                set引擎表单((当前) => ({ ...当前, aiv: event.target.value }))
              }
            />
            <label htmlFor="engine-python">解释器（3.7 以上）</label>
            <input
              id="engine-python"
              value={引擎表单.python}
              onChange={(event) =>
                set引擎表单((当前) => ({ ...当前, python: event.target.value }))
              }
            />
            <button type="button" onClick={() => void 保存引擎配置()}>
              保存引擎配置
            </button>
            <button type="button" onClick={() => void 体检引擎()}>
              体检
            </button>
          </div>
          {引擎状态 !== null ? (
            <ul className="settings-profile-list">
              {(
                [
                  ['aim', 引擎状态.aim],
                  ['aid', 引擎状态.aid],
                  ['aiv', 引擎状态.aiv],
                  ['解释器', 引擎状态.python],
                ] as const
              ).map(([名称, 路径]) => (
                <li key={名称}>
                  {名称}：{路径.生效 === '' ? '未配' : 路径.生效}（{路径.来自}）
                  {/* **三档都看得见**（ui.md §4.8.2）：生效值是「现在用哪个」，
                      界面与环境的值是「分别配了什么」——只给生效值，
                      用户看不出自己填的和环境变量谁在起作用。 */}
                  {路径.界面 !== '' || 路径.环境 !== '' ? (
                    <span className="settings-engine-source">
                      {路径.界面 !== '' ? `界面配置：${路径.界面}` : null}
                      {路径.界面 !== '' && 路径.环境 !== '' ? '；' : null}
                      {路径.环境 !== '' ? `环境变量：${路径.环境}` : null}
                    </span>
                  ) : null}
                </li>
              ))}
            </ul>
          ) : null}
          {引擎体检 !== null ? (
            <ul className="settings-profile-list">
              {引擎体检.项.map((项) => (
                <li key={项.项}>
                  {项.项}：{项.结论} —— {项.详情}
                </li>
              ))}
            </ul>
          ) : null}

          <h3 className="settings-subtitle">技能管理</h3>
          <ul className="settings-skill-list">
            {skills.map((skill) => (
              <li key={skill.skill_id} className="settings-skill">
                <p className="settings-skill-name">
                  {skill.display_name}
                  {skill.enabled ? null : <span className="settings-skill-off">已停用</span>}
                </p>
                <p className="settings-skill-meta">{skill.description}</p>
                <p className="settings-skill-meta">
                  服务任务类型：{skill.task_types.length > 0 ? skill.task_types.join('、') : '未声明'}
                </p>
                <p className="settings-skill-meta">
                  同类任务里，最近动过的技能先用——刚启用的会立刻接管。
                </p>
                <p className="settings-skill-meta">
                  输入契约：{skill.input_schema ?? '还没有约定'}
                </p>
                <p className="settings-skill-meta">
                  输出契约：{skill.output_schema ?? '还没有约定'}
                </p>
                <p className="settings-skill-meta">
                  版本：{skill.versions.length > 0 ? skill.versions.join('、') : '无'}
                  {skill.permissions === null ? '' : ` · 权限：${skill.permissions}`}
                </p>
                <button
                  type="button"
                  onClick={() => void 展开版本(skill.skill_id)}
                >
                  {展开的技能 === skill.skill_id ? '收起版本历史' : '看版本历史'}
                </button>
                {展开的技能 === skill.skill_id ? (
                  <ul className="settings-skill-versions">
                    {版本历史(skill.skill_id).map((一版) => (
                      <li key={一版.skill_version_id}>
                        <p className="settings-skill-meta">
                          {一版.version} · {一版.created_at}
                        </p>
                        <ul className="settings-skill-steps">
                          {解析工作流步骤(一版.workflow).map((一步, 序号) => (
                            <li key={`${一版.skill_version_id}-${序号}`}>
                              第 {序号 + 1} 步 · {一步.name}
                              {一步.tool === '' ? '' : ` · ${一步.tool}`}
                            </li>
                          ))}
                        </ul>
                      </li>
                    ))}
                    {版本历史(skill.skill_id).length === 0 ? (
                      <li className="settings-skill-meta">还没有版本历史。</li>
                    ) : null}
                  </ul>
                ) : null}
                <button
                  type="button"
                  onClick={() =>
                    void 执行(() => toggleSkill(skill.skill_id, !skill.enabled))
                  }
                >
                  {skill.enabled ? '停用' : '启用'}
                </button>
              </li>
            ))}
          </ul>
          {skills.length === 0 ? (
            <p className="settings-note">
              还没有注册技能：技能要先落库并写好工作流，才谈得上被挑中。
            </p>
          ) : null}

          <h3 className="settings-subtitle">工具</h3>
          <ul className="settings-skill-list">
            {tools.map((tool) => (
              <li key={tool.tool_id} className="settings-skill">
                <p className="settings-skill-name">
                  {tool.display_name}
                  {tool.enabled ? null : <span className="settings-skill-off">已停用</span>}
                </p>
                <p className="settings-skill-meta">{tool.description}</p>
                <p className="settings-skill-meta">
                  标识：{tool.tool_id} · 权限：{tool.permissions}
                </p>
                {是执行通道(tool) ? (
                  <p className="settings-skill-out">执行通道 · 会走出本机</p>
                ) : null}
                {是执行通道(tool) ? (
                  <div className="settings-quota">
                    <p className="settings-skill-meta">
                      配额：{配额说明(tool, 配额余量缓存[tool.tool_id])}
                    </p>
                    <label className="settings-skill-meta">
                      窗口内最多调
                      <input
                        type="number"
                        min={1}
                        value={配额表单[tool.tool_id]?.限额 ?? 限额初值(tool)}
                        onChange={(事件) =>
                          set配额表单((当前) => ({
                            ...当前,
                            [tool.tool_id]: {
                              限额: 事件.target.value,
                              窗口秒:
                                当前[tool.tool_id]?.窗口秒 ?? 窗口初值(tool),
                            },
                          }))
                        }
                      />
                    </label>
                    <label className="settings-skill-meta">
                      窗口（秒）
                      <input
                        type="number"
                        min={1}
                        value={配额表单[tool.tool_id]?.窗口秒 ?? 窗口初值(tool)}
                        onChange={(事件) =>
                          set配额表单((当前) => ({
                            ...当前,
                            [tool.tool_id]: {
                              限额: 当前[tool.tool_id]?.限额 ?? 限额初值(tool),
                              窗口秒: 事件.target.value,
                            },
                          }))
                        }
                      />
                    </label>
                    <button
                      type="button"
                      onClick={() => void 保存配额(tool.tool_id)}
                    >
                      保存配额
                    </button>
                    <p className="settings-skill-meta">
                      两个都留空 = 不限。限额的次数从审计表数出来——
                      成功失败都算，因为额度花出去的是一次机会。
                    </p>
                  </div>
                ) : null}
                <p className="settings-skill-meta">
                  版本：{tool.versions.length > 0 ? tool.versions.join('、') : '无'}
                </p>
                <button
                  type="button"
                  onClick={() => void 展开工具版本(tool.tool_id)}
                >
                  {展开的工具 === tool.tool_id ? '收起版本历史' : '看版本历史'}
                </button>
                {展开的工具 === tool.tool_id ? (
                  <ul className="settings-skill-versions">
                    {工具版本历史(tool.tool_id).map((一版) => (
                      <li key={一版.tool_version_id}>
                        <p className="settings-skill-meta">
                          {一版.version} · {一版.created_at}
                        </p>
                      </li>
                    ))}
                    {工具版本历史(tool.tool_id).length === 0 ? (
                      <li className="settings-skill-meta">还没有版本历史。</li>
                    ) : null}
                  </ul>
                ) : null}
                <button
                  type="button"
                  onClick={() => void 展开工具任务(tool.tool_id)}
                >
                  {展开任务的工具 === tool.tool_id ? '收起任务记录' : '看用过它的任务'}
                </button>
                {展开任务的工具 === tool.tool_id ? (
                  <TaskHitList
                    命中={工具任务缓存[tool.tool_id] ?? null}
                    错误={工具任务错误[tool.tool_id] ?? ''}
                    空话="没有任务用过这个工具。"
                  />
                ) : null}
                <button
                  type="button"
                  onClick={() => void 执行(() => toggleTool(tool.tool_id, !tool.enabled))}
                >
                  {tool.enabled ? '停用' : '启用'}
                </button>
              </li>
            ))}
          </ul>
          {tools.length === 0 ? (
            <p className="settings-note">
              注册表里还没有工具。内置工具会在首次启动时种下。
            </p>
          ) : null}

          <h3 className="settings-subtitle">用户自定义工具</h3>
          <p className="settings-note">
            自己加一个工具：它就是一个 HTTP 工具（方法 + 地址 + 超时）。
            它走出这个进程，一样要过权限、配额、人工确认、超时、审计五道闸。
          </p>
          <div className="settings-quota">
            <label className="settings-skill-meta">
              标识
              <input
                type="text"
                value={用户工具表单.标识}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 标识: 事件.target.value }))
                }
              />
            </label>
            <label className="settings-skill-meta">
              显示名
              <input
                type="text"
                value={用户工具表单.显示名}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 显示名: 事件.target.value }))
                }
              />
            </label>
            <label className="settings-skill-meta">
              说明
              <input
                type="text"
                value={用户工具表单.说明}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 说明: 事件.target.value }))
                }
              />
            </label>
            <label className="settings-skill-meta">
              方法
              <select
                value={用户工具表单.方法}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 方法: 事件.target.value }))
                }
              >
                <option value="GET">GET（只读）</option>
                <option value="POST">POST（写）</option>
                <option value="PUT">PUT（写）</option>
                <option value="PATCH">PATCH（写）</option>
                <option value="DELETE">DELETE（写）</option>
              </select>
            </label>
            <label className="settings-skill-meta">
              地址
              <input
                type="text"
                value={用户工具表单.地址}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 地址: 事件.target.value }))
                }
              />
            </label>
            <label className="settings-skill-meta">
              时限（秒）
              <input
                type="number"
                min={1}
                max={30}
                value={用户工具表单.时限秒}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 时限秒: 事件.target.value }))
                }
              />
            </label>
            <label className="settings-skill-meta">
              密钥引用（env:变量名）
              <input
                type="text"
                placeholder="env:MY_API_TOKEN"
                value={用户工具表单.密钥引用}
                onChange={(事件) =>
                  set用户工具表单((当前) => ({ ...当前, 密钥引用: 事件.target.value }))
                }
              />
            </label>
            <button type="button" onClick={() => void 保存用户工具()}>
              保存用户工具
            </button>
            <p className="settings-skill-meta">
              密钥只填引用（env:变量名）：密钥本身从环境变量读，
              不进数据库、不进界面。写方法（POST 等）有外部副作用，
              要有人点头才能跑——而点头的界面还没有，所以现在只有 GET
              能真跑起来。
            </p>
          </div>
          <ul className="settings-skill-list">
            {用户工具.map((工具) => (
              <li key={工具.tool_id} className="settings-skill">
                <p className="settings-skill-name">
                  {工具.display_name}
                  {工具.read_only ? null : (
                    <span className="settings-skill-off">写方法 · 要人点头</span>
                  )}
                </p>
                <p className="settings-skill-meta">{工具.description}</p>
                <p className="settings-skill-meta">
                  标识：{工具.tool_id} · {工具.method} {工具.url} · 时限{' '}
                  {工具.timeout_seconds} 秒
                </p>
                <p className="settings-skill-meta">
                  密钥引用：{工具.secret_ref ?? '无'}
                </p>
                <button
                  type="button"
                  onClick={() => set待删工具(工具)}
                >
                  删除
                </button>
              </li>
            ))}
          </ul>
          {用户工具.length === 0 ? (
            <p className="settings-note">
              还没有用户自定义工具。上面填一个就能存。
            </p>
          ) : null}

          <h3 className="settings-subtitle">知识核验设置</h3>
          <ul className="settings-switches">
            <li>
              <label>
                <input type="checkbox" checked disabled readOnly />
                L0 确定性核验
              </label>
              <span className="settings-switch-hint">恒开，不可关闭</span>
            </li>
            <li>
              <label>
                <input type="checkbox" checked disabled readOnly />
                L1 结构核验
              </label>
              <span className="settings-switch-hint">恒开，不可关闭</span>
            </li>
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={读开关(核验配置, 开关_L2)}
                  onChange={() => set待确认L2(true)}
                />
                L2 语义核验
              </label>
              <span className="settings-switch-hint">
                默认关闭；开启前要说清发送范围与费用
              </span>
            </li>
            <li>
              <span className="settings-switch-hint">
                L3 人工复核是触发式的：L2 分歧、分层抽样、高敏感条目与人工指定时触发
              </span>
            </li>
          </ul>

          {待确认L2 ? (
            <div className="settings-confirm" role="alertdialog" aria-label="确认开启语义核验">
              <p className="settings-confirm-title">即将开启语义核验。</p>
              <p className="settings-confirm-body">每次核验将发送：</p>
              <ul className="settings-confirm-list">
                <li>当前待核验条目</li>
                <li>该条目对应的原文片段</li>
              </ul>
              <p className="settings-confirm-body">不会发送：</p>
              <ul className="settings-confirm-list">
                <li>整个知识库</li>
                <li>其他条目</li>
                <li>历史对话与记忆</li>
              </ul>
              <p className="settings-confirm-body">
                若使用远程模型，将产生按次调用费用。
              </p>
              <div className="settings-confirm-actions">
                <button type="button" onClick={() => set待确认L2(false)}>
                  取消
                </button>
                <button type="button" onClick={() => void 确认开启L2()}>
                  确认开启
                </button>
              </div>
            </div>
          ) : null}

          {notice !== '' ? <p className="settings-notice">{notice}</p> : null}
          {待删工具 ? (
            <ConfirmDialog
              标题="删除用户自定义工具"
              确认文案="删除"
              on取消={() => set待删工具(null)}
              on确认={() => {
                const 工具 = 待删工具;
                set待删工具(null);
                if (工具) {
                  void 删除用户工具(工具.tool_id);
                }
              }}
              说明={
                <>
                  将删除工具「{待删工具.display_name}」的注册信息。之后权限闸不再认它，
                  平台也调不到它了，<strong>删了找不回</strong>（要再用得重新注册）。
                </>
              }
            />
          ) : null}
          {待恢复备份 ? (
            <ConfirmDialog
              标题="恢复备份"
              确认文案="恢复"
              on取消={() => set待恢复备份(null)}
              on确认={() => {
                const 标识 = 待恢复备份;
                set待恢复备份(null);
                if (标识) {
                  void 恢复备份(标识);
                }
              }}
              说明={
                <>
                  将把数据目录换回备份「{待恢复备份}」那一时点的样子——
                  <strong>现在库里的数据会被覆盖</strong>。
                  恢复要重启应用后才生效。
                </>
              }
            />
          ) : null}
          {待清日志 ? (
            <ConfirmDialog
              标题="清空日志"
              确认文案="清空"
              on取消={() => set待清日志(false)}
              on确认={() => {
                set待清日志(false);
                void 清日志();
              }}
              说明={
                <>
                  将删掉日志目录里的全部日志文件——<strong>删了找不回</strong>。
                  出了事要留证据的话，先「生成诊断包」再清。
                </>
              }
            />
          ) : null}
          {待导入包 ? (
            <ConfirmDialog
              标题="导入实例包"
              确认文案="导入"
              on取消={() => set待导入包(null)}
              on确认={() => {
                const 路径 = 待导入包;
                set待导入包(null);
                if (路径) {
                  void 导入实例包(路径);
                }
              }}
              说明={
                <>
                  将把实例换成包「{待导入包}」里的样子——
                  <strong>重启后现在库里的数据会被包里的覆盖</strong>。
                  导入前会先校验包，校验不过不会动现在的数据。
                </>
              }
            />
          ) : null}
        </section>

        <section className="page-region" aria-label="隐私配置">
          <h2 className="page-region-title">隐私配置</h2>

          <ul className="settings-switches">
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={读开关(隐私配置, 开关_允许远程调用)}
                  onChange={(event) => void 切换隐私开关(开关_允许远程调用, event.target.checked)}
                />
                允许远程模型调用
              </label>
              <span className="settings-switch-hint">
                关着就不往外发；本机优先（<code>docs/kernel.md</code> §11.2）
              </span>
            </li>
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={读开关(隐私配置, 开关_允许发送知识片段)}
                  onChange={(event) =>
                    void 切换隐私开关(开关_允许发送知识片段, event.target.checked)
                  }
                />
                允许发送知识片段
              </label>
              <span className="settings-switch-hint">关着就只发标题与摘要，不发原文片段</span>
            </li>
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={读开关(隐私配置, 开关_允许发送记忆上下文)}
                  onChange={(event) =>
                    void 切换隐私开关(开关_允许发送记忆上下文, event.target.checked)
                  }
                />
                允许发送记忆上下文
              </label>
              <span className="settings-switch-hint">关着就不把长期记忆带进上下文</span>
            </li>
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={读开关(隐私配置, 开关_敏感过滤)}
                  onChange={(event) => void 切换隐私开关(开关_敏感过滤, event.target.checked)}
                />
                敏感信息过滤
              </label>
              <span className="settings-switch-hint">默认开着；关掉之前想清楚</span>
            </li>
          </ul>

          <h3 className="settings-subtitle">API Key 管理</h3>
          <p className="settings-note">
            密钥不进数据库，只存系统钥匙串里的引用；这一层尚未接入钥匙串。
          </p>
        </section>
      </div>
    </div>
  );
}

/**
 * 内置的执行通道（`docs/kernel.md` §2.9.1：浏览网页 + 三条创作通道）。
 *
 * **按 id 认，不按权限猜**：写母稿与图文编译是 `write` 权限——
 * 它们不「读外面的网页」，但同样是通道（技能工作流点名的工具，
 * 一样过五道闸），只认 `execute` 的话它们在界面上就不存在了。
 */
const 内置通道 = new Set(['browse_web_page', 'draft.write', 'aid.compile', 'aiv.render']);

/**
 * 这个工具是不是执行通道。
 *
 * 执行通道会**走出这个进程**去拿外面的东西（`docs/kernel.md` §2.9.1）——
 * 用户得一眼看出它和只读本地知识库不是一回事。
 * 内置的四条按 id 认；用户自定义的照旧按权限（`execute`）认。
 */
function 是执行通道(tool: Pick<Tool, 'tool_id' | 'permissions'>): boolean {
  return 内置通道.has(tool.tool_id) || tool.permissions.includes('execute');
}

/** 按标识找工具；找不到就是没有。 */
function 工具按标识(tools: Tool[], toolId: string): Tool | undefined {
  return tools.find((工具) => 工具.tool_id === toolId);
}

/** 限额输入框的初值：没配就是空。 */
function 限额初值(工具: Tool | undefined): string {
  return 工具?.quota_limit === null || 工具?.quota_limit === undefined
    ? ''
    : String(工具.quota_limit);
}

/** 窗口输入框的初值：没配就是空。 */
function 窗口初值(工具: Tool | undefined): string {
  return 工具?.quota_window_seconds === null || 工具?.quota_window_seconds === undefined
    ? ''
    : String(工具.quota_window_seconds);
}

/**
 * 配额说明：把后端给的数字说出来。
 *
 * **数不出来就不说数字**：没有余量数据就只说配了什么，
 * 不拿一个猜的「还剩 N 次」填上去（`docs/kernel.md` §9.1）。
 */
function 配额说明(工具: Tool, 余量: ToolQuotaUsage | undefined): string {
  if (工具.quota_limit === null || 工具.quota_window_seconds === null) {
    return '不限';
  }
  const 配好的 = `${工具.quota_window_seconds} 秒内最多 ${工具.quota_limit} 次`;
  if (余量 === undefined) {
    return 配好的;
  }
  const 剩 = 余量.remaining === null ? '—' : String(余量.remaining);
  return `${配好的} · 已发起 ${余量.used} 次 · 还剩 ${剩} 次`;
}
