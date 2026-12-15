#!/usr/bin/env python3
"""守卫脚本自己的测试。

**为什么要有这个文件**：守卫是 8000 行 Python，是仓库里最复杂的单个文件，
它自己却零测试。它一旦有 bug，就变成「永远通过」的假守卫——
本仓库刚吃过一次亏：2026-12-05 合并流水线加固分支时，README 里留下了一行
冲突标记，1120 项守卫全绿，一点都没报。

所以这里测的不是「文档对不对」，而是**守卫自己**：造一个假的仓库，
看它该红的时候红不红。

只用标准库 `unittest`：CI 的 docs job 已经装了 Python 3.12，
不必为了测试再加依赖。

跑法：

    python3 tools/test_check_docs_consistency.py
    python3 -m unittest discover -s tools -p 'test_*.py'
"""

from __future__ import annotations

import contextlib
import importlib.util
import inspect
import io
import sys
import tempfile
import unittest
from pathlib import Path

守卫路径 = Path(__file__).with_name("check-docs-consistency.py")
仓库根 = 守卫路径.parent.parent

# 守卫要读的文档（跟守卫自己的 `main()` 里那份清单一致）。
文档清单 = [
    "docs/kernel.md",
    "docs/ui.md",
    "docs/v-people-single-machine-architecture-v1.2.md",
    "docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md",
    "README.md",
    "docs/ui-debugging-guide.md",
]


def 载入守卫():
    """按路径把守卫模块载进来。

    文件名带连字符，`import` 不了，只能按路径加载。
    """
    规格 = importlib.util.spec_from_file_location("守卫模块", 守卫路径)
    模块 = importlib.util.module_from_spec(规格)
    规格.loader.exec_module(模块)
    return 模块


def 读真仓库钉住的仓(守卫) -> dict[str, tuple[str, str]]:
    """真仓库里代码钉住的「仓 → (地址, 提交号)」。

    **注入点从真文件里读，不在用例里抄一份**：抄一份的话，重钉引擎仓以后
    注入点就找不到了——那些用例会红在「测试跟仓库脱节了」，
    而不是红在「判据抓得住缺陷」。解析用守卫自己的 `取_钉住的仓`，
    不另写一个解析器：两个解析器迟早会各读各的。
    """
    内容 = (仓库根 / "crates/vp-application/src/services/engine.rs").read_text(encoding="utf-8")
    return 守卫.取_钉住的仓(内容)


class 守卫夹具(unittest.TestCase):
    """造一个假的仓库，跑守卫里的某一个检查。"""

    def setUp(self) -> None:
        self.守卫 = 载入守卫()
        self.临时 = tempfile.TemporaryDirectory()
        self.根 = Path(self.临时.name)

    def tearDown(self) -> None:
        self.临时.cleanup()

    def 造仓库(self, 文件: dict[str, str]) -> Path:
        """造一个只有指定文件的假仓库。"""
        for 相对, 内容 in 文件.items():
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text(内容, encoding="utf-8")
        return self.根

    @staticmethod
    def 静音(动作) -> tuple[object, str]:
        """跑一段会打印的东西，把它打印收下来。

        返回 (返回值, 打印出来的文字)。

        守卫是「靠打印说话」的：不看打印就不知道它判了什么。
        测试里要断言的就是那段文字，所以把它收进字符串而不是丢掉。
        """
        缓冲 = io.StringIO()
        with contextlib.redirect_stdout(缓冲):
            结果 = 动作()
        return 结果, 缓冲.getvalue()

    def 跑检查(self, 函数名: str) -> tuple["守卫模块.Report", str]:
        """跑一个检查函数，返回它的报告与打印出来的内容。

        守卫里的检查函数签名有三样：`root`、`files`、`rep`。
        少哪样就按签名补哪个——补错了会直接报 TypeError，
        这比静默跳过好。

        打印内容一并收下来：**哪个文件出的问题，只写在打印里**
        （`Report.failures` 只存判据标签），使用者看到的就是那段文字。
        """
        报告 = self.守卫.Report()
        函数 = getattr(self.守卫, 函数名)
        参数名 = list(inspect.signature(函数).parameters)

        文件: dict[str, str] = {}
        for 名 in 文档清单:
            路径 = self.根 / 名
            if 路径.exists():
                文件[名] = 路径.read_text(encoding="utf-8")

        实参 = []
        for 名 in 参数名:
            if 名 == "root":
                实参.append(self.根)
            elif 名 == "files":
                实参.append(文件)
            else:
                实参.append(报告)

        缓冲 = io.StringIO()
        with contextlib.redirect_stdout(缓冲):
            函数(*实参)
        return 报告, 缓冲.getvalue()


class 冲突标记检查(守卫夹具):
    """第 84 组判据：仓库不许有残留的合并冲突标记。

    这组判据是 2026-12-05 那次漏删标记的产物，
    当初只有人肉注入验过一次——这里把它钉死。
    """

    头 = "<" * 7
    尾 = ">" * 7
    基 = "|" * 7
    分隔 = "=" * 7

    def test_只有冲突头标记会红(self) -> None:
        """2026-12-05 的真缺陷：内容全对，标记没删。"""
        self.造仓库({"README.md": f"{self.头} HEAD\n内容\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures, "只有头标记时守卫必须报红")
        self.assertIn("README.md", 输出, "报红时要说清是哪个文件")

    def test_完整冲突块会红(self) -> None:
        self.造仓库({"a.rs": f"{self.头} HEAD\n甲\n{self.分隔}\n乙\n{self.尾} feature/x\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures, "完整冲突块必须报红")

    def test_冲突基标记会红(self) -> None:
        """diff3 风格的基标记（`|||||||`）也是冲突。"""
        self.造仓库({"a.rs": f"{self.基} 共同祖先\n内容\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures, "冲突基标记必须报红")

    def test_非Markdown里的孤立等号会红(self) -> None:
        self.造仓库({"a.rs": f"{self.分隔}\n内容\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures, "解到一半留下的等号必须报红")

    def test_Markdown里隔了空行的孤立等号会红(self) -> None:
        """setext 下划线必须**紧挨着**标题文字。

        中间隔了空行，就不是下划线了，是残渣。
        """
        self.造仓库({"a.md": f"# 标题\n\n{self.分隔}\n\n正文\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures, "隔了空行的等号不是 setext，必须报红")

    def test_Markdown的setext下划线放行(self) -> None:
        """`标题` 紧挨着 `=======` 是合法的 setext 下划线，不能误伤。"""
        self.造仓库({"a.md": f"# 标题\n{self.分隔}\n\n正文\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertEqual([], 报告.failures, "setext 下划线是合法的，不该报红")

    def test_干净仓库放行(self) -> None:
        self.造仓库({"README.md": "正常内容\n", "a.rs": "fn 正常() {}\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertEqual([], 报告.failures)
        self.assertEqual(1, 报告.checks, "这一组判据只该查一条")

    def test_仓库里的每份文档都算(self) -> None:
        """不是只查 README——任何文件里的标记都得抓。"""
        self.造仓库({"docs/user-guide.md": f"{self.头} HEAD\n内容\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertTrue(报告.failures)
        self.assertIn("docs/user-guide.md", 输出, "报红时要说清是哪个文件")

    def test_二进制与无关后缀不管(self) -> None:
        """扫的是文本文件；`.png` 这种不该被读进来。"""
        self.造仓库({"logo.png": f"{self.头} HEAD\n"})
        报告, 输出 = self.跑检查("check_no_conflict_markers")
        self.assertEqual([], 报告.failures)


class CI接线检查(守卫夹具):
    """第 86 组判据：守卫的测试得真的在 CI 里跑。

    这一组查的是「有没有人跑它」，跟第 85 组的「测试在不在」是两件事。
    两者都绿才说明这道防线真的立着。
    """

    完整流水线 = (
        "jobs:\n"
        "  docs:\n"
        "    steps:\n"
        "      - name: 守卫脚本自己的测试\n"
        "        run: |\n"
        "          python -m unittest discover -s tools -p 'test_*.py' -v 2>&1 "
        "| tee guard-tests.log\n"
        "      - name: 上传测试日志\n"
        "        with:\n"
        "          path: |\n"
        "            docs-guard.log\n"
        "            guard-tests.log\n"
    )

    def 造CI(self, 流水线: str, 文档: str | None = "守卫脚本自己的测试：python -m unittest discover") -> None:
        文件 = {".github/workflows/ci.yml": 流水线}
        if 文档 is not None:
            文件["docs/ci.md"] = 文档
        self.造仓库(文件)

    def test_完整接线放行(self) -> None:
        self.造CI(self.完整流水线)
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertEqual([], 报告.failures, "接线完整时不该报红")

    def test_删掉命令会红(self) -> None:
        """命令删了，注释还留着——全文搜会被注释骗过。"""
        流水线 = self.完整流水线.replace(
            "          python -m unittest discover -s tools -p 'test_*.py' -v 2>&1 "
            "| tee guard-tests.log\n",
            "",
        )
        流水线 = "# 守卫也跑 unittest discover，别删\n" + 流水线
        self.造CI(流水线)
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertTrue(报告.failures, "命令删了守卫必须报红")

    def test_删掉tee会红(self) -> None:
        """命令还在，但不 tee——跑了没留日志，等于没跑。"""
        流水线 = self.完整流水线.replace(
            " 2>&1 | tee guard-tests.log", ""
        )
        self.造CI(流水线)
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertTrue(报告.failures, "不 tee 日志守卫必须报红")

    def test_删掉上传项会红(self) -> None:
        """日志跑出来了但没上传——事后没人看得见。"""
        流水线 = self.完整流水线.replace("            guard-tests.log\n", "")
        self.造CI(流水线)
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertTrue(报告.failures, "日志没上传守卫必须报红")

    def test_文档没写这道检查会红(self) -> None:
        """文档不写，下一个人会以为它不存在。"""
        self.造CI(self.完整流水线, 文档="文档里只字未提")
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertTrue(报告.failures, "文档缺这道检查的说明，守卫必须报红")

    def test_文档只在警告里提到命令不算(self) -> None:
        """警告里那串命令不能顶替真正的说明。

        这是写这条判据时真踩到的坑：文档里「找不到用例时报的是
        Ran 0 tests」那段警告也含 `unittest discover`，
        只搜命令的话，把真正的说明删掉守卫照样绿。
        """
        文档 = "unittest discover 找不到用例时报的是 Ran 0 tests\n"
        self.造CI(self.完整流水线, 文档=文档)
        报告, 输出 = self.跑检查("check_guard_tests_run_in_ci")
        self.assertTrue(报告.failures, "只靠警告里那句命令顶替，守卫必须报红")


class 替换字符检查(守卫夹具):
    """第 22 组判据：源码里不许有替换字符。

    这是「守卫能抓得住缺陷」的一个最小样本——它只需要一个文件。
    """

    def test_有替换字符会红(self) -> None:
        self.造仓库({"a.ts": f"const 坏 = '{chr(0xFFFD)}';\n"})
        报告, 输出 = self.跑检查("check_source_encoding")
        self.assertTrue(报告.failures, "源码里的替换字符必须报红")

    def test_干净源码放行(self) -> None:
        self.造仓库({"a.ts": "const 好 = '好';\n"})
        报告, 输出 = self.跑检查("check_source_encoding")
        self.assertEqual([], 报告.failures)

    def test_引擎仓里的替换字符放行(self) -> None:
        """`3rd/` 是引擎仓的 checkout，不是本仓源码。

        别人的仓里有坏字符，本仓的守卫不该替它变红——
        红了只会让人去本仓源码里找一段并不存在的乱码。
        """
        self.造仓库({"3rd/aiv/x.py": f"坏 = '{chr(0xFFFD)}'\n"})
        报告, 输出 = self.跑检查("check_source_encoding")
        self.assertEqual([], 报告.failures, f"引擎仓里的替换字符不该让本仓变红：{输出}")


class kernel与运行时对齐(守卫夹具):
    """第 112 组判据：kernel.md 的两处说法得跟运行时对得上。

    两处都是「规范写了、实现没有」：变更说明字段不存在；知识入库的顺序
    规范写成「索引构建 → 知识入库」且没有核验，实现却是「入库 → 核验 → 建索引」。
    """

    规范 = (
        "**关于版本元数据：** `Version`、`CreatedAt`、`PublishedAt` **不属于第五类资产**，"
        "由 `persona_releases` 与 `persona_release_items` 承载（见 §6.1 A 组）。"
        "`ChangeDescription` **目前没有落处**。\n\n"
        "**四类资产独立版本化：** 每类资产有自己的版本号序列。\n\n"
        "### 2.7.1 知识处理流程\n\n"
        "知识入库（候选态）\n   |\n   v\n核验（逐层）\n   |\n   v\n索引构建\n\n"
        "### 2.7.2 知识数据要求\n"
    )
    发布版本 = "pub struct PersonaRelease {\n    pub release_id: String,\n}\n"
    运行时 = (
        "        self.repo.save_item(&item)?;\n"
        "        item.transition_to(KnowledgeLifecycle::Validating)?;\n"
        "        self.search.rebuild_index(&request.person_id)?;\n"
    )

    def 造这一组(
        self,
        规范: str | None = None,
        发布版本: str | None = None,
        运行时: str | None = None,
    ) -> None:
        self.造仓库(
            {
                "docs/kernel.md": self.规范 if 规范 is None else 规范,
                "crates/vp-domain/src/persona/release.rs": (
                    self.发布版本 if 发布版本 is None else 发布版本
                ),
                "crates/vp-knowledge-runtime/src/runtime.rs": (
                    self.运行时 if 运行时 is None else 运行时
                ),
            }
        )

    def test_两边对得上时放行(self) -> None:
        self.造这一组()
        报告, 输出 = self.跑检查("check_kernel_runtime_alignment_contract")
        self.assertEqual([], 报告.failures, f"规范与实现一致时不该报红：{输出}")

    def test_规范说变更说明由persona_releases承载会红(self) -> None:
        """实现里没有这个字段，规范不能再说它由那张表承载。"""
        self.造这一组(
            规范=self.规范.replace(
                "`ChangeDescription` **目前没有落处**",
                "`ChangeDescription` **不属于第五类资产**，由 `persona_releases` 承载",
            )
        )
        报告, _ = self.跑检查("check_kernel_runtime_alignment_contract")
        self.assertIn("规范: 不再声称变更说明由 persona_releases 承载", 报告.failures)

    def test_字段真加上了规范没跟会红(self) -> None:
        """字段实现了，规范就得改回去写明它由谁承载。"""
        self.造这一组(
            发布版本="pub struct PersonaRelease {\n    pub release_id: String,\n    pub change_description: Option<String>,\n}\n"
        )
        报告, _ = self.跑检查("check_kernel_runtime_alignment_contract")
        self.assertIn(
            "规范: 字段已实现，kernel.md 要写明它由 persona_releases 承载",
            报告.failures,
        )

    def test_规范把入库顺序写反会红(self) -> None:
        self.造这一组(
            规范=self.规范.replace(
                "知识入库（候选态）\n   |\n   v\n核验（逐层）\n   |\n   v\n索引构建",
                "索引构建\n   |\n   v\n核验（逐层）\n   |\n   v\n知识入库",
            )
        )
        报告, _ = self.跑检查("check_kernel_runtime_alignment_contract")
        self.assertIn("规范: §2.7.1 的顺序是入库 → 核验 → 建索引", 报告.failures)

    def test_代码把索引建在核验之前会红(self) -> None:
        self.造这一组(
            运行时=(
                "        self.search.rebuild_index(&request.person_id)?;\n"
                "        self.repo.save_item(&item)?;\n"
                "        item.transition_to(KnowledgeLifecycle::Validating)?;\n"
            )
        )
        报告, _ = self.跑检查("check_kernel_runtime_alignment_contract")
        self.assertIn("代码: 导入是候选态入库 → 核验 → 建索引", 报告.failures)


class 截块辅助(守卫夹具):
    """守卫的两个截块辅助函数。

    它们是为了治「同名成员骗过全文搜索」那个坑存在的——
    守卫里有多条判据靠它们定位，辅助本身错了，判据就跟着错。
    """

    def test_取接口块只截那一个(self) -> None:
        文本 = (
            "export interface PersonaVersion {\n"
            "  previous_release_id: string;\n"
            "}\n"
            "export interface PersonaDetail {\n"
            "  previous_release_id: string;\n"
            "}\n"
        )
        块 = self.守卫.取接口块(文本, "PersonaDetail")
        self.assertIn("PersonaDetail", 块)
        self.assertNotIn("PersonaVersion", 块, "截块截串了：同名成员不在这一块里")

    def test_取接口块找不到时返回空(self) -> None:
        self.assertEqual("", self.守卫.取接口块("没有接口\n", "PersonaDetail"))

    def test_小节正文截取(self) -> None:
        文本 = "## 前面\n内容一\n## 目标\n内容二\n## 后面\n内容三\n"
        截 = self.守卫.section_body(文本, "## 目标", "## 后面")
        self.assertIn("内容二", 截)
        self.assertNotIn("内容三", 截)
        self.assertNotIn("内容一", 截)


class 报告计数(守卫夹具):
    """`Report` 自己是别的判据的地基——它数错，所有判据的数都不可信。"""

    def test_通过与失败分别计数(self) -> None:
        报告 = self.守卫.Report()
        self.静音(lambda: 报告.check(True, "好的"))
        self.静音(lambda: 报告.check(False, "坏的", "原因"))
        self.assertEqual(2, 报告.checks)
        self.assertEqual(["坏的"], 报告.failures)

    def test_摘要返回码(self) -> None:
        报告 = self.守卫.Report()
        self.静音(lambda: 报告.check(True, "好的"))
        退出码, _ = self.静音(报告.summary)
        self.assertEqual(0, 退出码, "全过时退出码是 0")
        self.静音(lambda: 报告.check(False, "坏的"))
        退出码, _ = self.静音(报告.summary)
        self.assertEqual(1, 退出码, "有失败时退出码是 1")


class 反查契约检查(守卫夹具):
    """第 87 组判据：按技能/工具反查任务，八段都得在。

    这一组横跨规范、端口、存储、命令、壳、契约、前端、界面。
    任何一段悄悄断掉，界面上的话就跟库里的事实对不上——
    所以每一段都有对应的一条判据，也都得有对应的用例。

    这里测的是**判据本身**：造一个完整的假仓库（该绿），
    再一段一段地弄坏（该红）。
    """

    def 造完整仓库(self) -> dict[str, str]:
        """造一个八段齐全的假仓库。"""
        return {
            "docs/kernel.md": (
                "# 领域规范\n\n"
                "## 7.6 按技能/工具反查任务\n\n"
                "- 按技能查：执行上下文登记过它就算。\n"
                "- 按工具查：登记过，或者 task_steps.tool 里真调过。\n"
                "- JSON 列在 Rust 侧用 serde 解析。\n\n"
                "# 8. 别的\n"
            ),
            "docs/ui.md": (
                "# 界面规范\n\n"
                "### 详情面板·技能详情\n\n"
                "有一块「用它跑过的任务」。\n\n"
                "### 左栏·历史\n\n"
                "历史列表。\n\n"
                "### 工具\n\n"
                "有一块「看用过它的任务」。\n\n"
                "### 用户自定义工具\n\n"
                "用户自己的工具。\n"
            ),
            "crates/vp-domain/src/ports.rs": (
                "pub trait TaskRepository {\n"
                "    fn list_tasks_by_skill(\n"
                "        &self,\n"
                "        person_id: &str,\n"
                "        skill_id: &str,\n"
                "    ) -> Result<Vec<任务命中>, RepositoryError>;\n"
                "    fn list_tasks_by_tool(\n"
                "        &self,\n"
                "        person_id: &str,\n"
                "        tool_id: &str,\n"
                "    ) -> Result<Vec<任务命中>, RepositoryError>;\n"
                "}\n"
            ),
            "crates/vp-storage/src/repository/task.rs": (
                "impl SqliteTaskRepository {\n"
                "    fn 上下文登记(&self, person_id: &str) -> Result<HashMap<String, String>, Error> {\n"
                "        let sql = \"SELECT c.task_id, c.skill_versions, c.tool_versions\"\n"
                "                 FROM task_contexts c\n"
                "                 WHERE t.person_id = ?1\";\n"
                "        let v = from_json(\"[]\")?;\n"
                "        Ok(HashMap::new())\n"
                "    }\n"
                "    fn 调过该工具的任务(&self, person_id: &str, tool_id: &str) -> Result<HashSet<String>, Error> {\n"
                "        let sql = \"SELECT s.task_id FROM task_steps s\"\n"
                "                 WHERE t.person_id = ?1 AND s.tool = ?2\";\n"
                "        Ok(HashSet::new())\n"
                "    }\n"
                "}\n\n"
                "impl TaskRepository for SqliteTaskRepository {\n"
                "    fn list_tasks_by_skill(&self, person_id: &str, skill_id: &str) -> Result<Vec<任务命中>, Error> {\n"
                "        let 上下文们 = self.上下文登记(person_id)?;\n"
                "        let 命中 = 上下文们.iter().find(|项| 项 == skill_id);\n"
                "        Ok(vec![])\n"
                "    }\n"
                "    fn list_tasks_by_tool(&self, person_id: &str, tool_id: &str) -> Result<Vec<任务命中>, Error> {\n"
                "        let 上下文们 = self.上下文登记(person_id)?;\n"
                "        let 真调过 = self.调过该工具的任务(person_id, tool_id)?;\n"
                "        let 命中 = 上下文们.iter().find(|项| 项 == tool_id);\n"
                "        Ok(vec![])\n"
                "    }\n"
                "}\n"
            ),
            "crates/vp-application/src/commands/task.rs": (
                "impl 任务命令 {\n"
                "    pub fn 按技能查任务(&self, skill_id: String) -> Result<Vec<任务命中>, String> {\n"
                "        Ok(vec![])\n"
                "    }\n"
                "    pub fn 按工具查任务(&self, tool_id: String) -> Result<Vec<任务命中>, String> {\n"
                "        Ok(vec![])\n"
                "    }\n"
                "}\n"
            ),
            "apps/desktop/src-tauri/src/task.rs": (
                "pub fn list_tasks_by_skill(state: State<AppState>, skill_id: String) -> Result<Vec<任务命中>, String> {\n"
                "    todo!()\n"
                "}\n"
                "pub fn list_tasks_by_skill_of(state: &AppState, skill_id: String) -> Result<Vec<任务命中>, String> {\n"
                "    todo!()\n"
                "}\n"
                "pub fn list_tasks_by_tool(state: State<AppState>, tool_id: String) -> Result<Vec<任务命中>, String> {\n"
                "    todo!()\n"
                "}\n"
                "pub fn list_tasks_by_tool_of(state: &AppState, tool_id: String) -> Result<Vec<任务命中>, String> {\n"
                "    todo!()\n"
                "}\n"
            ),
            "apps/desktop/src-tauri/src/lib.rs": (
                "generate_handler![\n"
                "    task::list_tasks_by_skill,\n"
                "    task::list_tasks_by_tool,\n"
                "]\n"
            ),
            "apps/desktop/contract/task.json": (
                '{\n  "commands": {\n'
                '    "bySkill": "list_tasks_by_skill",\n'
                '    "byTool": "list_tasks_by_tool"\n'
                "  }\n}\n"
            ),
            "apps/desktop/src/services/task.ts": (
                "export async function fetchTasksBySkill(skillId: string) {\n"
                "  return invoke(contract.commands.bySkill, { skillId });\n"
                "}\n"
                "export async function fetchTasksByTool(toolId: string) {\n"
                "  return invoke(contract.commands.byTool, { toolId });\n"
                "}\n"
            ),
            "apps/desktop/src/pages/main/SkillDetail.tsx": (
                "export function SkillDetail() {\n"
                "  return <h3>用它跑过的任务</h3>\n"
                "    <TaskHitList 命中={命中} />;\n"
                "}\n"
            ),
            "apps/desktop/src/pages/settings/SettingsPage.tsx": (
                "export function SettingsPage() {\n"
                "  const 查 = () => fetchTasksByTool(tool.tool_id);\n"
                "  return <button>看用过它的任务</button>;\n"
                "}\n"
            ),
            "docs/user-guide.md": (
                "# 用户手册\n\n"
                "## 3.2.1 看一个技能跑过哪些任务\n\n"
                "技能详情里有「用它跑过的任务」，工具那块有「看用过它的任务」。\n"
            ),
            "crates/vp-storage/tests/task_repository.rs": (
                "#[test]\nfn 按技能能查到跑过它的任务() {}\n"
                "#[test]\nfn 按工具能查到登记过与真调过的任务() {}\n"
            ),
            "crates/vp-application/tests/task_service.rs": (
                "#[test]\nfn 按技能能查到跑过它的任务() {}\n"
                "#[test]\nfn 命令层按技能查任务给出命中与版本() {}\n"
            ),
            "apps/desktop/src/services/task.test.ts": (
                "it('按技能查', () => fetchTasksBySkill('s'));\n"
                "it('按工具查', () => fetchTasksByTool('t'));\n"
            ),
            "apps/desktop/src-tauri/tests/task_commands.rs": (
                "#[test]\nfn 按技能能查到这个技能跑过的任务() {}\n"
                "#[test]\nfn 按工具能查到登记过与真调过的任务() {}\n"
                "const REGISTERED_COMMANDS: &[&str] = &[\"list_tasks_by_skill\", \"list_tasks_by_tool\"];\n"
            ),
        }

    def 跑反查(self, 文件: dict[str, str]) -> tuple["守卫模块.Report", str]:
        """造仓库、跑第 87 组判据。"""
        self.造仓库(文件)
        return self.跑检查("check_task_lookup_contract")

    def test_八段齐全时放行(self) -> None:
        报告, 输出 = self.跑反查(self.造完整仓库())
        self.assertEqual([], 报告.failures, "八段齐全时不该报红")

    def test_端口少了按工具查会红(self) -> None:
        文件 = self.造完整仓库()
        文件["crates/vp-domain/src/ports.rs"] = (
            文件["crates/vp-domain/src/ports.rs"].replace(
                "    fn list_tasks_by_tool(\n"
                "        &self,\n"
                "        person_id: &str,\n"
                "        tool_id: &str,\n"
                "    ) -> Result<Vec<任务命中>, RepositoryError>;\n",
                "",
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "端口少一个方法，守卫必须报红")

    def test_存储层不比技能标识会红(self) -> None:
        """光把上下文读出来不算反查——得真的比技能标识。"""
        文件 = self.造完整仓库()
        文件["crates/vp-storage/src/repository/task.rs"] = (
            文件["crates/vp-storage/src/repository/task.rs"].replace(
                "项 == skill_id", "true"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "不比标识的假反查，守卫必须报红")

    def test_存储层不看步骤会红(self) -> None:
        """工具的第二个来源没了，「真的调过」就永远查不出来。"""
        文件 = self.造完整仓库()
        文件["crates/vp-storage/src/repository/task.rs"] = (
            文件["crates/vp-storage/src/repository/task.rs"].replace(
                "self.调过该工具的任务(person_id, tool_id)?",
                "HashSet::new()",
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "少了第二个来源，守卫必须报红")

    def test_命令层少了按工具查会红(self) -> None:
        文件 = self.造完整仓库()
        文件["crates/vp-application/src/commands/task.rs"] = (
            文件["crates/vp-application/src/commands/task.rs"].replace(
                "pub fn 按工具查任务", "pub fn 按工具查任务没了"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "命令层少了命令，守卫必须报红")

    def test_壳没注册会红(self) -> None:
        """命令在、注册没了——前端调了没人接。"""
        文件 = self.造完整仓库()
        文件["apps/desktop/src-tauri/src/lib.rs"] = (
            文件["apps/desktop/src-tauri/src/lib.rs"].replace(
                "    task::list_tasks_by_tool,\n", ""
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "没注册的命令，守卫必须报红")

    def test_契约里的命令名对不上会红(self) -> None:
        文件 = self.造完整仓库()
        文件["apps/desktop/contract/task.json"] = (
            文件["apps/desktop/contract/task.json"].replace(
                '"byTool": "list_tasks_by_tool"', '"byTool": "listTasksByTool"'
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "契约与壳对不上，守卫必须报红")

    def test_前端不调那个命令会红(self) -> None:
        """契约里有键、前端没调——这条命令就没有调用点。"""
        文件 = self.造完整仓库()
        文件["apps/desktop/src/services/task.ts"] = (
            文件["apps/desktop/src/services/task.ts"].replace(
                "contract.commands.byTool", "'list_tasks_by_tool'"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "前端不调契约里的命令，守卫必须报红")

    def test_界面不渲染命中列表会红(self) -> None:
        文件 = self.造完整仓库()
        文件["apps/desktop/src/pages/main/SkillDetail.tsx"] = (
            文件["apps/desktop/src/pages/main/SkillDetail.tsx"].replace(
                "用它跑过的任务", "用过它的事"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "界面上没有这一块，守卫必须报红")

    def test_手册没写会红(self) -> None:
        文件 = self.造完整仓库()
        del 文件["docs/user-guide.md"]
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "手册没写，守卫必须报红")

    def test_后端用例被删会红(self) -> None:
        文件 = self.造完整仓库()
        文件["crates/vp-storage/tests/task_repository.rs"] = (
            文件["crates/vp-storage/tests/task_repository.rs"].replace(
                "按技能能查到跑过它的任务", "按技能反查"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "用例被删了，守卫必须报红")

    def test_桌面壳的用例清单没跟上会红(self) -> None:
        """契约里加了命令，壳的用例清单没跟上——它会报红。"""
        文件 = self.造完整仓库()
        文件["apps/desktop/src-tauri/tests/task_commands.rs"] = (
            文件["apps/desktop/src-tauri/tests/task_commands.rs"].replace(
                "list_tasks_by_skill", "list_tasks"
            )
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "壳的用例清单没跟上，守卫必须报红")

    def test_旧口径那句回来会红(self) -> None:
        """口径改了，正文里的旧句子也得跟着改。"""
        文件 = self.造完整仓库()
        文件["docs/ui.md"] = 文件["docs/ui.md"].replace(
            "### 详情面板·技能详情",
            "执行上下文刻意不做这种索引，本轮不假装有。\n\n### 详情面板·技能详情",
        )
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "旧口径回来了，守卫必须报红")

    def test_规范里少了步骤这个来源会红(self) -> None:
        文件 = self.造完整仓库()
        文件["docs/kernel.md"] = 文件["docs/kernel.md"].replace("task_steps.tool", "步骤")
        报告, 输出 = self.跑反查(文件)
        self.assertTrue(报告.failures, "规范少写一个来源，守卫必须报红")


class 人格版本契约检查(守卫夹具):
    """第 88 组判据：四类资产独立版本化。

    这一组横跨规范、领域、仓储、应用层与界面——任一段没落地，
    「每类资产独立版本化」就只是句空话。所以这里既测「齐了放行」，
    也测「缺一段就红」。
    """

    需要文件 = [
        "docs/kernel.md",
        "docs/ui.md",
        "README.md",
        "migrations/001_initial.sql",
        "crates/vp-domain/src/persona/contract.rs",
        "crates/vp-domain/src/persona/release.rs",
        "crates/vp-domain/src/ports.rs",
        "crates/vp-storage/src/repository/persona.rs",
        "crates/vp-application/src/services/persona.rs",
        "crates/vp-application/src/commands/persona.rs",
        "apps/desktop/src/services/persona.ts",
        "apps/desktop/src/pages/persona/PersonaPage.tsx",
    ]

    def 造真仓库(self) -> None:
        """拿真仓库当夹具：复制这一组判据要读的那些文件。

        **为什么用真仓库而不是手写**：手写的夹具只保证「对守卫友好」——
        守卫若在真代码上判错了，红的也是夹具不是真代码，测出来的是
        「我写的夹具齐不齐」，不是「守卫灵不灵」。
        """
        for 相对 in self.需要文件:
            源 = 仓库根 / 相对
            目标 = self.根 / 相对
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_text(源.read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换, 1), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_persona_asset_version_contract")

    def test_真仓库跑这一组必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"这一组判据在本仓上必须全绿：{输出}")

    def test_规范里那句话删了会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "**四类资产独立版本化：**",
            "**四类资产统一版本化：**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再要求独立版本化，守卫必须报红")

    def test_资产表唯一键不是逐类的会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "migrations/001_initial.sql",
            "UNIQUE (person_id, asset_kind, version)",
            "UNIQUE (person_id, version)",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "唯一键退回全局版本号，守卫必须报红")

    def test_仓储端口还是整份契约一个版本号会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-domain/src/ports.rs",
            "fn save_asset(",
            "fn save_assets(",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "端口退回整份契约一个版本号，守卫必须报红")

    def test_存储层取全局最高版本会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-storage/src/repository/persona.rs",
            "WHERE person_id = ?1 AND asset_kind = ?2",
            "WHERE person_id = ?1",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "存储层取全局最高版本，守卫必须报红")

    def test_应用层退回全局单一版本号会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-application/src/services/persona.rs",
            "fn next_asset_versions(",
            "fn next_asset_version(\n        &self,\n    ) -> Result<AssetVersions, PersonaError> {\n        unimplemented!()\n    }\n\n    fn next_asset_versions(",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "应用层留着全局单一版本号，守卫必须报红")

    def test_页签上看不见版本号会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/persona/PersonaPage.tsx",
            "detail?.asset_versions?.[spec.kind] ?? '—'",
            "'—'",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "页签上不显示各自版本号，守卫必须报红")

    def test_当前人格版本拿草稿顶替会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/persona/PersonaPage.tsx",
            "detail?.active_release_id ?? '尚未发布'",
            "detail?.release_id ?? '尚未发布'",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "拿草稿顶替生效版本，守卫必须报红")

    def test_前端详情少了逐类版本号字段会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/services/persona.ts",
            "  asset_versions: AssetVersions;\n",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "前端详情没有逐类版本号，守卫必须报红")

    def test_注释里的同名串骗不过去(self) -> None:
        """把真函数改名、在注释里补一句原名，守卫必须照样报红。

        这是 `AGENTS.md` §5.2 记的坑：注释里写一句
        「fn latest_asset_version(」就能骗过全文搜索，
        判据落不到真正的代码上就等于没有判据。
        """
        self.造真仓库()
        self.改文件(
            "crates/vp-storage/src/repository/persona.rs",
            "fn latest_asset_version(",
            "fn 最高版本(",
        )
        路径 = self.根 / "crates/vp-storage/src/repository/persona.rs"
        内容 = 路径.read_text(encoding="utf-8")
        路径.write_text(
            "// 这里以前是 fn latest_asset_version(\n" + 内容,
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "注释里的同名串骗过了守卫")


class 稿子看得见(守卫夹具):
    """第 89 组判据：回复与作品正文按 Markdown 看得见。

    这一组横跨规范、渲染器、三个界面与后端登记产物——
    任一段没落地，稿子就还是一团原样的字。
    """

    需要文件 = [
        "docs/ui.md",
        "README.md",
        "docs/user-guide.md",
        "apps/desktop/src/app/markdown.tsx",
        "apps/desktop/src/pages/chat/ChatPage.tsx",
        "apps/desktop/src/pages/main/MainPage.tsx",
        "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
        "apps/desktop/src/pages/studio/StudioPage.tsx",
        "crates/vp-application/src/services/creation.rs",
    ]

    def 造真仓库(self) -> None:
        """拿真仓库当夹具：复制这一组判据要读的那些文件。

        **为什么用真仓库而不是手写**：手写的夹具只保证「对守卫友好」——
        守卫若在真代码上判错了，红的也是夹具不是真代码。
        """
        for 相对 in self.需要文件:
            源 = 仓库根 / 相对
            目标 = self.根 / 相对
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_text(源.read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换, 1), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_markdown_body_contract")

    def test_真仓库跑这一组必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"这一组判据在本仓上必须全绿：{输出}")

    def test_规范里那句话删了会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "**只对数字人的回复生效**：",
            "**对所有消息都生效**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再说只渲染回复，守卫必须报红")

    def test_README_不讲稿子看得见会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "README.md",
            "**稿子看得见**：",
            "**稿子看不见**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "README 不讲稿子看得见，守卫必须报红")

    def test_抽屉不再说正文要看得见会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "**正文要看得见**：",
            "**正文随缘**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再要求摊开正文，守卫必须报红")

    def test_规范不再说产出按_Markdown_显示会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "**产出按 Markdown 显示**：",
            "**产出原样显示**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再要求产出按 Markdown 显示，守卫必须报红")

    def test_规范不再说_HTML_只是文字会红(self) -> None:
        # 回复是模型写的，不是可信页面——HTML 变成标签就是漏洞。
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "**正文里的 HTML 只是文字**：",
            "**正文里的 HTML 照样渲染**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再要求 HTML 只当文字，守卫必须报红")

    def test_规范不再说只对_Markdown_摊会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "**只有 Markdown 那一类按 Markdown 摊**：",
            "**什么类型都按 Markdown 摊**：",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再区分正文类型，守卫必须报红")

    def test_手册不讲按_Markdown_排会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/user-guide.md",
            "**数字人的回复按 Markdown 排**",
            "**数字人的回复原样显示**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "手册没讲按 Markdown 排，守卫必须报红")

    def test_手册不讲产出按_Markdown_排会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/user-guide.md",
            "**产出按 Markdown 排**",
            "**产出原样显示**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "手册没讲产出按 Markdown 排，守卫必须报红")

    def test_回复不按_Markdown_渲染会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/chat/ChatPage.tsx",
            "{渲染正文(message.content)}",
            "{message.content}",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "回复不按 Markdown 渲染，守卫必须报红")

    def test_用户的话也按_Markdown_渲染会红(self) -> None:
        # 用户的话是人的话，不是稿子：`**` 就是两个星号。
        self.造真仓库()
        路径 = self.根 / "apps/desktop/src/pages/chat/ChatPage.tsx"
        内容 = 路径.read_text(encoding="utf-8")
        路径.write_text(
            内容.replace(
                '<p className="chat-message-content">{message.content}</p>',
                '<div className="chat-message-content">{渲染正文(message.content)}</div>',
                1,
            ),
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "用户的话也走了 Markdown，守卫必须报红")

    def test_主界面回复不按_Markdown_渲染会红(self) -> None:
        """主界面与对话页共用一套会话，回复没道理两副面孔。"""
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/main/MainPage.tsx",
            "渲染正文(消息.content)",
            "消息.content",
        )
        报告, _ = self.跑这一组()
        self.assertTrue(报告.failures, "主界面的回复不渲染，守卫必须报红")

    def test_主界面用户的话也按_Markdown_渲染会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/main/MainPage.tsx",
            '<p className="chat-message-content">{消息.content}</p>',
            '<div className="chat-message-content">{渲染正文(消息.content)}</div>',
        )
        报告, _ = self.跑这一组()
        self.assertTrue(报告.failures, "主界面用户的话也走了 Markdown，守卫必须报红")

    def test_抽屉不按_Markdown_渲染正文会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
            "{渲染正文(内容.text)}",
            "{内容.text}",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "抽屉不按 Markdown 渲染正文，守卫必须报红")

    def test_抽屉对_JSON_也按_Markdown_排会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
            "内容.mime_type === 'text/markdown'",
            "true",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "JSON 正文也按 Markdown 排，守卫必须报红")

    def test_工坊的产出不按_Markdown_渲染会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/studio/StudioPage.tsx",
            "{渲染正文(run.output)}",
            "{run.output}",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "工坊的产出不按 Markdown 渲染，守卫必须报红")

    def test_登记产物时不记类型会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-application/src/services/creation.rs",
            "产物.mime_type = Some(产物类型(&清单.路径));",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "产物不记类型，守卫必须报红")

    def test_注释里的同名串骗不过去(self) -> None:
        """把真调用改成别的、在注释里补一句原名，守卫必须照样报红。

        这是 `AGENTS.md` §5.2 记的坑：注释里写一句
        「{渲染正文(message.content)}」就能骗过全文搜索。
        """
        self.造真仓库()
        路径 = self.根 / "apps/desktop/src/pages/chat/ChatPage.tsx"
        内容 = 路径.read_text(encoding="utf-8")
        内容 = 内容.replace(
            "{渲染正文(message.content)}",
            "{message.content}",
            1,
        )
        路径.write_text(
            "// 这里以前是 {渲染正文(message.content)}\n" + 内容,
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "注释里的同名串骗过了守卫")


class 表数断言(守卫夹具):
    """第 11 组里那条「代码里写死的表数断言」。

    **为什么单独立一组**：加了表，用例里写死的表数就过期了。
    可这类断言大多在桌面壳的用例里，而本机编不过桌面壳
    （缺 glib-2.0 与 webkit2gtk-4.1）——本机 `cargo test` 看不见，
    只有 CI 上炸。2026-12-06 真炸过一次：
    桌面壳的诊断用例还写着 35 张，CI 的 Rust 测试红了。
    """

    def 造仓库(self, 表数: int) -> None:
        """拿真仓库的迁移与规范当底，只把用例文件换成造的。

        **为什么不全手写**：第 11 组还判「SQL 建表数量」与
        「SQL 表清单与 docs/kernel.md §6.1 逐名一致」——手写的假迁移配手写的
        假 docs/kernel.md，两边对得上也只是自说自话。真仓库的迁移与规范
        才能保证这条判据的其余部分真的是绿的，红的只剩注入的那一处。
        """
        for 相对 in ("docs/kernel.md",):
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text(
                (仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8"
            )
        迁移目录 = self.根 / "migrations"
        迁移目录.mkdir(parents=True, exist_ok=True)
        for 源 in sorted((仓库根 / "migrations").glob("*.sql")):
            (迁移目录 / 源.name).write_text(
                源.read_text(encoding="utf-8"), encoding="utf-8"
            )
        self.造仓库文件(
            {
                "crates/vp-storage/tests/x.rs": (
                    f'assert_eq!(user_tables(&conn).len(), {表数}, "迁移后应当恰好 {表数} 张用户表");\n'
                ),
                "apps/desktop/src-tauri/tests/y.rs": (
                    f'assert_eq!(报告.table_count, {表数}, "业务表 {表数} 张");\n'
                ),
            }
        )

    def 造仓库文件(self, 文件: dict[str, str]) -> Path:
        for 相对, 内容 in 文件.items():
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text(内容, encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_sql_schema")

    def test_表数对得上时必须绿(self) -> None:
        self.造仓库(36)
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"表数一致时不该报红：{输出}")

    def test_桌面壳的表数断言过期会红(self) -> None:
        # 真事故：桌面壳用例里写死的表数没跟着加表改。
        self.造仓库(36)
        路径 = self.根 / "apps/desktop/src-tauri/tests/y.rs"
        路径.write_text(
            'assert_eq!(报告.table_count, 35, "业务表 35 张");\n', encoding="utf-8"
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "桌面壳的表数断言过期，守卫必须报红")
        self.assertIn("src-tauri", 输出, "报红时要说清是哪个文件")

    def test_存储层的表数断言过期会红(self) -> None:
        self.造仓库(36)
        路径 = self.根 / "crates/vp-storage/tests/x.rs"
        路径.write_text(
            'assert_eq!(user_tables(&conn).len(), 35, "恰好 35 张用户表");\n',
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "存储层的表数断言过期，守卫必须报红")


class 核验明细落库(守卫夹具):
    """第 90 组判据：核验逐层明细落库，界面显示得出来。

    这一组横跨规范、迁移、领域、存储与界面——
    任一段没落地，「为什么这条没过」就还是答不上来。
    """

    需要文件 = [
        "docs/kernel.md",
        "docs/ui.md",
        "docs/user-guide.md",
        "migrations/010_verification_layer_records.sql",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "crates/vp-domain/src/knowledge/verification.rs",
        "crates/vp-domain/src/knowledge/item.rs",
        "crates/vp-storage/src/repository/knowledge.rs",
        "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
        "apps/desktop/src/services/knowledge.ts",
    ]

    def 造真仓库(self) -> None:
        """拿真仓库当夹具：复制这一组判据要读的那些文件。

        **为什么用真仓库而不是手写**：手写的夹具只保证「对守卫友好」——
        守卫若在真代码上判错了，红的也是夹具不是真代码。
        """
        for 相对 in self.需要文件:
            源 = 仓库根 / 相对
            目标 = self.根 / 相对
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_text(源.read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换, 1), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_verification_detail_contract")

    def 改全部(self, 相对: str, 原文: str, 替换: str) -> None:
        """把所有出现都换掉。

        **为什么不用只换第一次**：`AGENTS.md` §5.2 记的坑——
        只换首次出现时，后面的还在，判据照样绿。注入缺陷要真注入。
        """
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换), encoding="utf-8")

    def test_真仓库跑这一组必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"这一组判据在本仓上必须全绿：{输出}")

    def test_规范不再说没跑过的层没有核验人会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "**没跑过的层没有核验人。**",
            "**没跑过的层也算核验人。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再说没跑过的层没有核验人，守卫必须报红")

    def test_规范不再说摘要与明细不许矛盾会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "**摘要与明细不许互相矛盾。**",
            "**摘要与明细各说各的。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再说摘要与明细不许矛盾，守卫必须报红")

    def test_规范里那张表名删了会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "`verification_layer_records`",
            "`verification_records`",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范里不再提那张表，守卫必须报红")

    def test_迁移文件不在了会红(self) -> None:
        self.造真仓库()
        (self.根 / "migrations/010_verification_layer_records.sql").unlink()
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "迁移文件没了，守卫必须报红")

    def test_迁移没登记会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-storage/src/sqlite/migrate.rs",
            "010_verification_layer_records.sql",
            "999_never_registered.sql",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "迁移写了不登记等于没建表，守卫必须报红")

    def test_领域不存明细会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-domain/src/knowledge/item.rs",
            "self.verification_details = outcome.layers.clone();",
            "self.verification_details = Vec::new();",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "领域不存明细，守卫必须报红")

    def test_裁决不改摘要会红(self) -> None:
        # 只改状态不改摘要，库里会留下「状态通过、摘要 L3:pending」。
        self.造真仓库()
        self.改文件(
            "crates/vp-domain/src/knowledge/item.rs",
            "self.verification_layers = Some(self.新摘要(结论));",
            "self.verification_layers = None;",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "裁决不改摘要，守卫必须报红")

    def test_记录里没有核验人会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-domain/src/knowledge/verification.rs",
            "pub verifier: Option<Verifier>",
            "pub verifier: Option<String>",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "记录里没有核验人字段，守卫必须报红")

    def test_仓储不写明细会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-storage/src/repository/knowledge.rs",
            "INSERT INTO verification_layer_records",
            "INSERT INTO somewhere_else",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "仓储不落明细，守卫必须报红")

    def test_界面不显示明细会红(self) -> None:
        self.造真仓库()
        self.改全部(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "item.verification_details",
            "item.verification_layers",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "界面不显示明细，守卫必须报红")

    def test_界面只读明细却不显示说明会红(self) -> None:
        # 明细读了却不渲染说明——用户看到的还是一句「通过」，
        # 跟以前没区别。这种「半落地」也要红。
        self.造真仓库()
        self.改全部(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "一层.note",
            "一层.title",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "界面不显示每层的说明，守卫必须报红")

    def test_手册不讲没核过会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/user-guide.md",
            "**没跑过的层显示「没核过」**",
            "**没跑过的层显示「通过」**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "手册不讲「没核过」，守卫必须报红")


class 语义核验路径(守卫夹具):
    """第 91 组判据：L2 语义核验这条路要真的跑得起来。

    这一组横跨规范、领域、运行时、应用层、壳与界面——
    任一段没落地，L2 就只是一句「可选」。

    **判据能反向验红才算数**：下面每一条都往真仓库里注入一个缺陷，
    看守卫报不报红。改回去那一条（真仓库原样）又必须绿。
    """

    需要文件 = [
        "docs/kernel.md",
        "docs/ui.md",
        "crates/vp-domain/src/knowledge/semantic.rs",
        "crates/vp-knowledge-runtime/src/runtime.rs",
        "crates/vp-provider/src/nature.rs",
        "crates/vp-application/src/services/knowledge_judge.rs",
        "crates/vp-application/src/services/knowledge.rs",
        "crates/vp-application/src/commands/knowledge.rs",
        "apps/desktop/src-tauri/src/lib.rs",
        "apps/desktop/src-tauri/src/knowledge.rs",
        "apps/desktop/src/services/knowledge.ts",
        "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
    ]

    def 造真仓库(self) -> None:
        """拿真仓库当夹具：复制这一组判据要读的那些文件。"""
        for 相对 in self.需要文件:
            源 = 仓库根 / 相对
            目标 = self.根 / 相对
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_text(源.read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换, 1), encoding="utf-8")

    def 改全部(self, 相对: str, 原文: str, 替换: str) -> None:
        """把所有出现都换掉。

        **为什么不能只换第一次**：同一个字段在两个 DTO 里各有一份，
        只换首次出现时，后面的还在，判据照样绿。注入缺陷要真注入。
        """
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_semantic_verification_contract")

    def test_真仓库跑这一组必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"这一组判据在本仓上必须全绿：{输出}")

    def test_规范不再说L2怎么跑会红(self) -> None:
        self.造真仓库()
        self.改文件("docs/kernel.md", "**L2 怎么跑起来：**", "**L2 的事以后再说：**")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不写 L2 怎么跑，守卫必须报红")

    def test_规范不再说跳过与未启用是两回事会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "**「跳过」与「未启用」不是一回事。**",
            "**「跳过」就是「未启用」。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范把跳过说成未启用，守卫必须报红")

    def test_规范不再说模型没跑成不算通过会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/kernel.md",
            "**模型这一趟没成，不等于通过。**",
            "**模型这一趟没成，也算通过。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范说没跑成也算通过，守卫必须报红")

    def test_领域没有判别器端口会红(self) -> None:
        self.造真仓库()
        (self.根 / "crates/vp-domain/src/knowledge/semantic.rs").unlink()
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "领域层没有端口，守卫必须报红")

    def test_判别请求多带了别的东西会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-domain/src/knowledge/semantic.rs",
            "    pub 来源正文: String,",
            "    pub 来源正文: String,\n    pub 整个知识库: String,",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "判别请求多带了一样东西，守卫必须报红")

    def test_运行时不调判别器会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-knowledge-runtime/src/runtime.rs",
            "判别器.判别(&请求)",
            "/* 不调了 */",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "运行时不调判别器，守卫必须报红")

    def test_运行时只在注释里写调判别器会红(self) -> None:
        """注释里写一句「以前在这儿调过」骗不过判据。"""
        self.造真仓库()
        self.改文件(
            "crates/vp-knowledge-runtime/src/runtime.rs",
            "                    Ok(结论) => 语义核验结论::判定(结论),",
            "                    Ok(结论) => 语义核验结论::判定(结论), // 判别器.判别(&请求)",
        )
        self.改文件(
            "crates/vp-knowledge-runtime/src/runtime.rs",
            "                match 判别器.判别(&请求) {",
            "                match 假装调一下() {",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "判别器只在注释里出现，守卫必须报红")

    def test_去掉L0L1那道闸会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-knowledge-runtime/src/runtime.rs",
            "if !deterministic.全部通过() || !structural.全部通过() {",
            "if false {",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "L2 不再等 L0、L1，守卫必须报红")

    def test_不读L2开关会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-application/src/services/knowledge.rs",
            "None => self.开关(CAPABILITY_KNOWLEDGE_VERIFICATION, SWITCH_L2_SEMANTIC)?,",
            "None => false,",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "没人读 L2 开关，守卫必须报红")

    def test_少读一个隐私开关会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-application/src/services/knowledge.rs",
            "&& self.开关(CAPABILITY_PRIVACY, SWITCH_ALLOW_KNOWLEDGE_CHUNKS)?)",
            "&& self.开关(CAPABILITY_PRIVACY, SWITCH_ALLOW_REMOTE_CALLS)?)",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "少读一个隐私开关，守卫必须报红")

    def test_占位模型不当核验依据会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "crates/vp-application/src/services/knowledge.rs",
            "判别器情况::占位 => Ok(语义核验安排::跳过(",
            "判别器情况::占位 => Ok(语义核验安排::判定(",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "占位模型被当成核验依据，守卫必须报红")

    def test_壳不挂判别器会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src-tauri/src/knowledge.rs",
            "    .with_semantic_judge(&*state.judge)\n",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "壳不挂判别器，守卫必须报红")

    def test_壳不挂配置仓储会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src-tauri/src/knowledge.rs",
            "    .with_settings(&*仓储.settings)\n",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "壳不挂配置仓储，开关没人读，守卫必须报红")

    def test_命令DTO少字段会红(self) -> None:
        self.造真仓库()
        self.改全部(
            "crates/vp-application/src/commands/knowledge.rs",
            "    pub enable_semantic_verification: Option<bool>,",
            "    pub enable_semantic_verification: Option<String>,",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "DTO 字段类型不对，守卫必须报红")

    def test_界面没有勾选项会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "本次导入启用语义核验",
            "本次导入",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "界面没有勾选项，守卫必须报红")

    def test_界面不把选择传给后端会红(self) -> None:
        self.造真仓库()
        self.改全部(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "enable_semantic_verification: 语义核验 ?? null",
            "enable_semantic_verification: null",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "界面不把这一批的选择传给后端，守卫必须报红")

    def test_勾选框不跟全局开关会红(self) -> None:
        self.造真仓库()
        self.改全部(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "getCapabilityConfig",
            "listCapabilityConfigs",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "勾选框不跟全局开关走，守卫必须报红")


class 目标平台(守卫夹具):
    """第 92 组判据：目标平台是 Windows 与 Linux。

    **为什么要有这一组**：目标平台改过一次——原先定的是 macOS，
    改掉的理由是 macOS 的安装包要签名与公证，证书放不进仓库。
    这种改动一旦只改一处，交付就自相矛盾：清单里写着两个平台，
    手册里教人从 macOS 装，CI 里只打 Linux 的包。

    这组判据盯的是**口径一致**：规范、清单、手册、CI 说的是同一件事。
    注入的每个缺陷都是「只改一处」——那正是这类改动最容易漏的地方。
    """

    def 造仓库(self) -> Path:
        """拿真仓库的文档当底。

        **为什么用真文档**：这组判据横跨七份文档，手写的假文档配
        假判据，两边对得上也只是自说自话。真文档才能保证注入的
        那一处之外，其余判据真的是绿的。
        """
        for 相对 in (
            "docs/kernel.md",
            "docs/ui.md",
            "docs/v-people-single-machine-architecture-v1.2.md",
            "README.md",
            "AGENTS.md",
            "docs/user-guide.md",
            "docs/ui-debugging-guide.md",
            "docs/ci.md",
            ".github/workflows/ci.yml",
        ):
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_platform_target_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟文档脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_清单里留着macOS那条会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/v-people-single-machine-architecture-v1.2.md",
            "- [x] Linux 桌面安装包（deb）",
            "- [x] Linux 桌面安装包（deb）\n- [ ] macOS 桌面安装包（首发平台）",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "清单里还留着 macOS，守卫必须报红")
        self.assertIn("macOS", 输出, "报红时要说清是哪个平台")

    def test_清单少一个平台会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/v-people-single-machine-architecture-v1.2.md",
            "- [x] Windows 桌面安装包（NSIS）\n",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "清单少了一个平台，守卫必须报红")

    def test_ui_md写回macOS优先会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/ui.md",
            "| 目标平台 | Windows 与 Linux（macOS 不在交付范围） |",
            "| 目标平台 | macOS 优先，兼容 Windows、Linux |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "docs/ui.md 的目标平台改回去了，守卫必须报红")
        self.assertIn("目标平台", 输出, "报红时要说清是目标平台那行")

    def test_手册的平台行漏掉Linux会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/user-guide.md",
            "| 平台 | Windows、Linux（macOS 不在交付范围） |",
            "| 平台 | Windows（macOS 不在交付范围） |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "手册的平台行漏了 Linux，守卫必须报红")

    def test_手册的数据目录缺Linux路径会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/user-guide.md",
            "| 数据 | Windows `%APPDATA%\\cn.growduai.vpeople`；Linux `~/.local/share/cn.growduai.vpeople` |",
            "| 数据 | Windows `%APPDATA%\\cn.growduai.vpeople` |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "手册的数据目录缺了 Linux 路径，守卫必须报红")

    def test_README验收表少一行会红(self) -> None:
        self.造仓库()
        路径 = self.根 / "README.md"
        内容 = 路径.read_text(encoding="utf-8")
        路径.write_text(
            内容.replace("| Windows 桌面安装包（NSIS） |", "| 别的行 |"),
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "README 验收表少了一行，守卫必须报红")


    def test_流水线没有Windows_runner会红(self) -> None:
        self.造仓库()
        self.改(
            ".github/workflows/ci.yml",
            "    runs-on: windows-latest",
            "    runs-on: ubuntu-latest",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "Windows runner 没了，守卫必须报红")
        self.assertIn("Windows", 输出, "报红时要说清是 Windows 那道")

    def test_打包命令只有deb会红(self) -> None:
        self.造仓库()
        self.改(
            ".github/workflows/ci.yml",
            "npm run desktop:build -- --ci --bundles nsis",
            "npm run desktop:build -- --ci --bundles deb",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "Windows 的打包命令写成 deb 了，守卫必须报红")

    def test_产物没上传会红(self) -> None:
        self.造仓库()
        self.改(
            ".github/workflows/ci.yml",
            "          name: desktop-bundle-windows",
            "          name: windows-bundle",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "产物没上传，守卫必须报红")

    def test_没打出来也算成功会红(self) -> None:
        self.造仓库()
        路径 = self.根 / ".github" / "workflows" / "ci.yml"
        内容 = 路径.read_text(encoding="utf-8")
        # 只改 Windows 那一份的：Linux 那份本来就该留着 error。
        起 = 内容.find("  release-windows:")
        止 = 内容.find("  # 把本次运行各项检查的结论")
        块 = 内容[起:止]
        路径.write_text(
            内容[:起] + 块.replace("if-no-files-found: error", "if-no-files-found: warn") + 内容[止:],
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "「没打出来也算成功」，守卫必须报红")

class 跨仓契约(守卫夹具):
    """第 93 组判据：平台与三个引擎仓的缝要对上**真的引擎**。

    **为什么要有这一组**：跨仓的缝是文件与 CLI。引擎挪了入口、
    改了退出码，仓里的假通道与假引擎仓一律照旧绿——平台这边毫无反应，
    等用户装完应用才发现那条流水线跑不通。

    这组判据盯的是**三处说的是同一个号**：代码里的常量、
    `docs/kernel.md` 的表、流水线里 `git checkout` 的那个号。
    三处不一致，就有一处拿着没核对过的号当标准。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ci.md",
        ".github/workflows/ci.yml",
        "crates/vp-application/src/services/engine.rs",
        "crates/vp-application/tests/engine_contract.rs",
        # **平台真正调引擎入口的那几处**：用例跑的是平台的通道，
        # 平台那几处不调对入口，用例照样绿——用户那条路却断了。
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
        # **aid 与 aim 的能力目录**：体检读引擎自己声明的目录、
        # 按 id 挑平台在用的——命令从引擎的目录取，不自己拼。
        "crates/vp-application/src/services/engine_capabilities.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范、代码与流水线，
        手写的假文件配假判据，两边对得上也只是自说自话。
        真文件才能保证注入的那一处之外，其余判据真的是绿的。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_engine_contract_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里没有跨仓契约这一节会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "### 2.12.6 跨仓契约：缝要对着真的引擎核", "### 2.12.6 别的标题")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范里没有这一节，守卫必须报红")

    def test_规范里少写一条用例会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "| `aiv能从骨架派生出口播稿` |",
            "| 别的用例 |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "少一条用例就有一条缝没人核，守卫必须报红")

    def test_能力探针的用例从规范里删掉会红(self) -> None:
        # **规范与用例成对**：§2.12.6 少了名字，测试文件里那条就成了没人点的名。
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "| `aid的能力探针认平台真调的脚本` |",
            "| 别的用例 |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "能力探针的用例名没了，守卫必须报红")

    def test_能力探针的用例不走平台函数会红(self) -> None:
        # **手搓 argv 看不住缝**：平台把命令拼错了，用例照样绿。
        # 用例按 id 从引擎目录里挑能力（`按标识挑`），不走它就不看住「同源」。
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "按标识挑",
            "按标识_占位",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(
            any("用例走的是平台自己的 按标识挑" in f for f in 报告.failures),
            f"用例不走平台函数要红：{报告.failures}",
        )

    def test_能力目录的函数挪没了会红(self) -> None:
        # **CLI 形状只有一处**：目录读取的函数改名了，判据得红。
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine_capabilities.rs",
            "pub fn 读引擎能力目录",
            "pub fn 试读引擎能力目录",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(
            any("里定义了 pub fn 读引擎能力目录" in f for f in 报告.failures),
            f"形状函数没了要红：{报告.failures}",
        )

    def test_源码里自己写死引擎入口会红(self) -> None:
        # **这是这条判据守的缺陷本身**：有人图省事把引擎脚本的路径
        # 写死在平台源码里——引擎挪了实现位置，体检说「能力在」，
        # 创作流还是起不来。（源码=`#[cfg(test)]` 之前那截；
        # 测试样例照引擎的真输出抄，引用引擎声明的路径是证据，不算写死。）
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine_capabilities.rs",
            'pub const 形象统一入口: &str = "aim";',
            'pub const 形象统一入口: &str = "aim"; // scripts/doctor.py',
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(
            any("源码里没有再写 doctor.py" in f for f in 报告.failures),
            f"源码里写死引擎入口要红：{报告.failures}",
        )

    def test_规范里没写不许跳过会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "`VP_ENGINE_CONTRACT=必须`", "随便什么")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "没写「流水线里不许跳过」，守卫必须报红")

    def test_用例文件里少一条用例会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn aiv能从骨架派生出口播稿()",
            "fn 别的用例()",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "代码里没有那条用例，守卫必须报红")

    def test_用例不调真引擎会红(self) -> None:
        """拿替身冒充真引擎——缝断了也不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "doctor.py",
            "假的体检脚本.py",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "用例不调真引擎，守卫必须报红")

    def test_少钉一个仓会红(self) -> None:
        self.造仓库()
        地址, 号 = 读真仓库钉住的仓(self.守卫)["aid"]
        self.改(
            "crates/vp-application/src/services/engine.rs",
            f'        "{地址}",\n' f'        "{号}",\n',
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "少钉一个仓，守卫必须报红")

    def test_规范里的号与代码不一致会红(self) -> None:
        self.造仓库()
        地址, 号 = 读真仓库钉住的仓(self.守卫)["aid"]
        self.改(
            "docs/kernel.md",
            f"| aid | `{地址}` | `{号}` |",
            f"| aid | `{地址}` | `0000000000000000000000000000000000000000` |",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范与代码说的不是同一个号，守卫必须报红")

    def test_流水线拉的号与代码不一致会红(self) -> None:
        self.造仓库()
        号 = 读真仓库钉住的仓(self.守卫)["aid"][1]
        self.改(
            ".github/workflows/ci.yml",
            f"git -C aid checkout --quiet {号}",
            "git -C aid checkout --quiet 1111111111111111111111111111111111111111",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "流水线拉的不是核对过的那一版，守卫必须报红")

    def test_流水线里允许跳过会红(self) -> None:
        self.造仓库()
        self.改(".github/workflows/ci.yml", "VP_ENGINE_CONTRACT: 必须", "VP_ENGINE_CONTRACT: 随便")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "流水线里允许跳过，守卫必须报红")

    def test_流水线里少设一个变量会红(self) -> None:
        self.造仓库()
        self.改(
            ".github/workflows/ci.yml",
            "          VP_AIM_DIR: ${{ runner.temp }}/engines/aim\n",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "不设变量，用例在流水线里就是跳过，守卫必须报红")

    def test_流水线里没有这个任务会红(self) -> None:
        self.造仓库()
        self.改(".github/workflows/ci.yml", "  engine-contract:", "  别的任务:")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "没有这个任务，守卫必须报红")

    def test_说明文档不写这个任务会红(self) -> None:
        self.造仓库()
        self.改("docs/ci.md", "engine-contract", "别的任务")
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "说明文档没跟上，守卫必须报红")

    # —— aiv 的 CLI 形状只有一处 ——
    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_规范里少写那条人格体检用例会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "| `aiv能体检平台派生的口播稿` |",
            "| 别的用例 |",
        )
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了「aiv能体检平台派生的口播稿」这条用例", 报告)

    def test_代码里少那条人格体检用例会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn aiv能体检平台派生的口播稿()",
            "fn 别的用例()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「aiv能体检平台派生的口播稿」这条用例", 报告)

    def test_用例手搓aiv的请求会红(self) -> None:
        """手搓请求 JSON 的话，通道把信封形状拼错了用例照样绿。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：换名不换串是假注入（§5.2 的坑）。
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "派生请求",
            "手搓请求",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 派生请求", 报告)

    def test_用例自己找流水线会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "aiv流水线",
            "手搓流水线目录",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 aiv流水线", 报告)

    def test_用例自己拼环境变量会红(self) -> None:
        """环境变量少一条，aiv 悄悄读错——缝断在通道里测不出来。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "aiv环境",
            "手搓环境变量",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 aiv环境", 报告)

    def test_平台那几处少一个请求函数会红(self) -> None:
        """信封的请求形状要有唯一出处——散着拼迟早拼出两套。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "pub fn 派生请求(",
            "pub fn 没了派生请求(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 派生请求",
            报告,
        )

    def test_参数函数里不是真入口会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "pyv.cli",
            "pyvXcli",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 里有 aiv 的真实入口",
            报告,
        )

    def test_通道手搓信封请求会红(self) -> None:
        """通道走了信封，请求还手搓——用例核的是那些函数，核不到通道。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：换名不换串的话判据照样绿——假注入。
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "self.跑信封(&派生请求(",
            "self.另起一套信封调用(&手搓的请求(",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 成片通道调的是 派生请求", 报告)
        self.断言红("代码: 成片通道调的是 跑信封", 报告)

    def test_通道手搓体检请求会红(self) -> None:
        """人格体检那份请求也一样：形状函数在，通道不用就等于没有。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "self.跑信封(&人格体检请求(",
            "self.跑信封(&手搓的体检请求(",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 成片通道调的是 人格体检请求", 报告)

    def test_规范里不说形状只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "aiv流水线", "那个流水线")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 aiv流水线", 报告)

    def test_用例手搓aid的编译参数会红(self) -> None:
        """手搓 argv 的话，通道把参数拼错了这个用例照样绿。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "编译参数",
            "手搓编译参",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 编译参数", 报告)

    def test_平台那几处少一个aid参数函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "pub fn 编译参数(",
            "pub fn 没了编译参数(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aid.rs 里定义了 pub fn 编译参数",
            报告,
        )

    def test_aid的参数函数里没有真入口会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "build-content-units.py",
            "build-content-unit.py",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aid.rs 里真的有引擎的 build-content-units.py",
            报告,
        )

    def test_图文编译通道手搓信封请求会红(self) -> None:
        """通道走了信封（§2.12.7），请求的形状还手搓——用例核不到通道。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：换名不换串的话，"手搓校验请求(&母稿树)"
        # 仍含 "校验请求(&母稿树)"，判据照样绿——那是假注入。
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "校验请求(&母稿树)",
            "手搓的请求(&母稿树)",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 图文编译通道调的是 校验请求", 报告)

    def test_图文编译通道手搓跑信封的调用会红(self) -> None:
        """跑信封这一步也一样：形状函数在，通道不用就等于没有。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "跑信封(&self.引擎.解释器",
            "另起一套信封调用(&self.引擎.解释器",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 图文编译通道调的是 跑信封", 报告)

    def test_规范里不说aid的形状会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "编译参数", "编译参")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 编译参数", 报告)

    def test_规范里少写那条参数探针会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "| `aiv的每条子命令都认平台给的参数` |",
            "| 别的用例 |",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "规范: §2.12.6 写了「aiv的每条子命令都认平台给的参数」这条用例",
            报告,
        )

    def test_代码里少那条参数探针会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn aiv的每条子命令都认平台给的参数()",
            "fn 别的用例()",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: 用例文件里有「aiv的每条子命令都认平台给的参数」这条用例",
            报告,
        )

    def test_用例不问真引擎的help会红(self) -> None:
        """不问真引擎，参数名对不对就没人核。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "--help",
            "--问一句",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例里问真引擎 --help", 报告)

    def test_用例手搓对齐参数会红(self) -> None:
        """对齐/渲染/合成那几步平台自己拼参数，用例就核不到了。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "对齐参数",
            "手搓对齐参",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 对齐参数", 报告)

    def test_规范里不说入口路径只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "体检脚本", "体检入口")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 体检脚本", 报告)

    def test_体检不探信封的应答会红(self) -> None:
        """图文通道走信封，体检不探应答——缝断在信封上没人看见。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：只换个名字但保留
        # "信封空转体检项(" 的话，判据照样绿——那是假注入。
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "信封空转体检项(",
            "信封空转占位(",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 体检把信封空转探针推进报告", 报告)

    def test_体检不核run声明会红(self) -> None:
        """目录说了不收（或没说），体检照样绿灯——看着能用其实不能。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine_capabilities.rs",
            "要信封: bool",
            "核信封占位: bool",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/engine_capabilities.rs 里定义了 信封空转体检项 与 要信封",
            报告,
        )

    def test_体检里再写一遍入口路径会红(self) -> None:
        """体检里再写一遍：引擎挪了入口，体检就与真正调它的那条路对不上。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "let 入口 = match 键 {",
            'let _字面量 = "scripts/doctor.py";\n        let 入口 = match 键 {',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/engine.rs 里没有再写 scripts/doctor.py",
            报告,
        )

    def test_体检不用平台那几处算入口会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "体检脚本",
            "手搓脚本",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/engine.rs 用的是 体检脚本",
            报告,
        )

    def test_平台少一个入口函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "pub fn 体检脚本(",
            "pub fn 没了体检脚本(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 里定义了 pub fn 体检脚本",
            报告,
        )

    def test_用例手搓闸门参数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "校验参数",
            "手搓校验参",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例走的是平台自己的 校验参数", 报告)


    def test_平台少一个aim信封请求函数会红(self) -> None:
        """aim 的信封形状也得有唯一出处。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "pub fn 体检请求(",
            "pub fn 没了体检请求(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 里定义了 体检请求",
            报告,
        )

    def test_体检手搓信封请求会红(self) -> None:
        """体检走了信封（§2.12.7），请求的形状还手搓——用例核不到导出器。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：换名不换串的话，"手搓的请求(&契约路径)"
        # 仍含 "体检请求(&契约路径)"，判据照样绿——那是假注入。
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "体检请求(&契约路径)",
            "手搓的请求(&契约路径)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 的体检调的是 体检请求",
            报告,
        )

    def test_体检手搓跑信封的调用会红(self) -> None:
        """跑体检信封这一步也一样：形状函数在，导出器不用就等于没有。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "跑体检信封(解释器",
            "另起一套信封调用(解释器",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 的体检调的是 跑体检信封",
            报告,
        )

    def test_体检不探aim信封的应答会红(self) -> None:
        """身份体检走信封，体检不探 aim 的应答——缝断在信封上没人看见。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            '"aim 运行信封"',
            '"aim 信封占位"',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 体检把 aim 的信封空转探针推进报告", 报告)

    def test_体检不探aiv信封的应答会红(self) -> None:
        """出片的只读检查收了信封，体检不探 aiv 的应答——同样没人看见。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            '"aiv 运行信封"',
            '"aiv 信封占位"',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 体检把 aiv 的信封空转探针推进报告", 报告)

    def test_规范里少写那条退出码用例会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "`aid的闸门用契约层那套退出码`",
            "`别的用例`",
        )
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了「aid的闸门用契约层那套退出码」这条用例", 报告)

    def test_代码里少那条退出码用例会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn aid的闸门用契约层那套退出码()",
            "fn 没了闸门退出码用例()",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: 用例文件里有「aid的闸门用契约层那套退出码」这条用例",
            报告,
        )


class 作品目录布局(守卫夹具):
    """第 95 组判据：作品目录的布局只有一处。

    **为什么要有这一组**：`model.json` 曾在好几处各算一遍——
    导出器写它、aiv 的 `AIM_MODEL` 指它、创作服务读它、成片通道读它。
    哪一处单独改了，平台与引擎就按两套文件干活，
    而那样多半是**悄悄读错**：不报错，只是读到旧的那份，
    直到成片出来的东西不对才有人发现。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/layout.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/draft.rs",
        # **实例数据根那一层**：`data/assets` 不是作品目录，
        # 判据得知道这两层不是一回事——它归 `知识资产目录` 管。
        "crates/vp-application/src/commands/knowledge.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        真文件才能保证注入的那一处之外，其余判据真的是绿的。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_work_layout_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 追加(self, 相对: str, 尾巴: str) -> None:
        路径 = self.根 / 相对
        路径.write_text(路径.read_text(encoding="utf-8") + 尾巴, encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说布局只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "作品目录的布局只有一处", "布局要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「作品目录的布局只有一处」", 报告)

    def test_规范里少写一个布局函数会红(self) -> None:
        """规范没点名那几个函数，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "身份契约路径", "身份契约位置")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 身份契约路径", 报告)

    def test_布局文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/layout.rs",
            "pub fn 素材路径",
            "pub fn 素材目录",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/layout.rs 里定义了 素材路径",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        """模块没注册就是死代码——那几个函数没人调得到。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod layout;",
            "pub mod 布局;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 layout 模块",
            报告,
        )

    def test_生产代码里又自己拼会红(self) -> None:
        """这正是要防的那一种：第二处出处。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "use super::layout::{版本目录, 身份契约路径};",
            'use super::layout::{版本目录, 身份契约路径};\n    let _手拼 = 作品目录.join("model.json");',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己拼作品目录那几个名字", 报告)

    def test_测试模块里写死不报红(self) -> None:
        """测试里写死路径是**故意的**——那是在核对布局本身。"""
        self.造仓库()
        self.追加(
            "crates/vp-application/src/services/creation.rs",
            '\n#[cfg(test)]\nmod 补的测试 {\n    fn 核对() {\n        let _ = std::path::Path::new("x").join("model.json");\n    }\n}\n',
        )
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"测试模块里的写法不该报红：{输出}")

    def test_实例数据根那一层不算违规(self) -> None:
        """`data/assets` 是另一层——它归 `知识资产目录` 管。"""
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"实例数据根那一层不该报红：{输出}")

    def test_调用点不用布局函数会红(self) -> None:
        """定义了不用等于没有：那一处改成自己拼，缝就断在那儿。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "身份契约路径(作品目录)",
            "身份契约路径改(作品目录)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation.rs 用的是 身份契约路径",
            报告,
        )



class 退出码口径(守卫夹具):
    """第 96 组判据：退出码口径各有一份，平台按各自那份说话。

    **为什么要有这一组**：同一个「2」在几个引擎里是几件事——
    aid 的「2」是「东西还没准备好」，aim 的「2」是「契约读不了」。
    把码原样甩给用户，用户只知道「2」，既不知道是哪一种，
    也不知道该不该重试。

    **混了口径更糟**：把「内容不合格」说成「命令写错了」，
    用户照着去查命令，会白查。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/exit_code.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/mod.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        真文件才能保证注入的那一处之外，其余判据真的是绿的。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_exit_code_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说退出码口径会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "退出码口径各有一份", "退出码要说清楚")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「退出码口径各有一份」", 报告)

    def test_规范里少写一份口径会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "有硬约束违规", "内容不合格")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 有硬约束违规", 报告)

    def test_口径文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/exit_code.rs",
            "pub fn aiv检查含义",
            "pub fn 没了aiv检查含义",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/exit_code.rs 里定义了 aiv检查含义",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod exit_code;",
            "pub mod 退出码;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 exit_code 模块",
            报告,
        )

    def test_通道用错口径会红(self) -> None:
        """用错一份比不用更糟：把「内容不合格」说成「命令写错了」。"""
        self.造仓库()
        # **走信封之后口径随调用给**（跑信封的第二个参数）——
        # 把 persona check 的口径换成契约层那份，钉子当场红。
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "self.跑信封(&人格体检请求(&期.档位目录()), aiv检查含义)",
            "self.跑信封(&人格体检请求(&期.档位目录()), 契约层含义)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 用的是 self.跑信封(&人格体检请求(&期.档位目录()), aiv检查含义)",
            报告,
        )

    def test_失败说明不传口径会红(self) -> None:
        """口径没传进来，那一步的报错就只剩一个数字。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "失败说明(&跑, 契约层含义)",
            "失败说明(&跑)",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 失败说明的每一处调用都带了口径", 报告)

    def test_失败说明只报数字会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/mod.rs",
            "含义(结果.退出码)",
            "结果.退出码",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/mod.rs 的失败说明里带上了含义",
            报告,
        )


class 母稿树形状(守卫夹具):
    """第 97 组判据：母稿树的形状只有一处。

    **为什么要有这一组**：分类页叫什么、分类链的键叫什么、
    哪些名字是保留名——都是 aid 的规则（`rules/docs-tree.json`）。
    撞上保留名的稿子 aid **一声不吭地跳过**：稿子写出来了，
    页面上没有。那是最难查的一种问题——人只会去怀疑编译器。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/docs_tree.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/draft.rs",
        "crates/vp-application/src/services/channels/aid.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_docs_tree_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 追加(self, 相对: str, 尾巴: str) -> None:
        路径 = self.根 / 相对
        路径.write_text(路径.read_text(encoding="utf-8") + 尾巴, encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说形状只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "母稿树的形状只有一处", "母稿树要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「母稿树的形状只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "查撞名", "撞名检查")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 查撞名", 报告)

    def test_形状文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/docs_tree.rs",
            "pub fn 会被跳过",
            "pub fn 会跳过",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/docs_tree.rs 里定义了 会被跳过",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        """模块没注册就是死代码——那几个函数没人调得到。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod docs_tree;",
            "pub mod 形状;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 docs_tree 模块",
            报告,
        )

    def test_生产代码里又自己写死会红(self) -> None:
        """这正是要防的那一种：第二处出处。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            'const 模型标识: &str = "draft-writer";',
            'const 模型标识: &str = "draft-writer";\n    let _写死 = "_index.md";',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死母稿树那几个名字", 报告)

    def test_测试模块里写死不报红(self) -> None:
        """测试里写死那些名字是**故意的**——那是在核对形状本身。"""
        self.造仓库()
        self.追加(
            "crates/vp-application/src/services/channels/draft.rs",
            '\n#[cfg(test)]\nmod 补的测试 {\n    fn 核对() {\n        let _ = "_index.md";\n    }\n}\n',
        )
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"测试模块里的写法不该报红：{输出}")

    def test_规则文件路径写错会红(self) -> None:
        """规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/docs_tree.rs",
            '"docs-tree.json"',
            '"别的.json"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/docs_tree.rs 里指着 "docs-tree.json"',
            报告,
        )

    def test_调用点不用形状函数会红(self) -> None:
        """定义了不用等于没有：那一处改成自己写死，缝就断在那儿。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "查撞名(",
            "自己查(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 用的是 查撞名(",
            报告,
        )


class 母稿字段口径(守卫夹具):
    """第 98 组判据：母稿的字段口径只有一处。

    **为什么要有这一组**：分类页要哪些字段、文章要哪些字段、
    分类页的标题要等于分类链里的第几项——都是 aid 的闸门判据
    （`rules/tree-rules.json`）。写死一份，aid 改了判据，
    平台这边还在按旧的写：闸门报的是「内容不合格」，
    用户会去改稿子，想不到是平台按着旧规则写的。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/tree_rules.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/draft.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_tree_rules_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 追加(self, 相对: str, 尾巴: str) -> None:
        路径 = self.根 / 相对
        路径.write_text(路径.read_text(encoding="utf-8") + 尾巴, encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说字段口径只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "母稿的字段口径只有一处", "母稿的字段口径要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「母稿的字段口径只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "核对两份规则", "对一下规则")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 核对两份规则", 报告)

    def test_判据文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/tree_rules.rs",
            "pub fn 读判据",
            "pub fn 取判据",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/tree_rules.rs 里定义了 读判据",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        """模块没注册就是死代码——那几个函数没人调得到。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod tree_rules;",
            "pub mod 判据;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 tree_rules 模块",
            报告,
        )

    def test_生产代码里又自己写死会红(self) -> None:
        """这正是要防的那一种：第二处出处。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            'const 模型标识: &str = "draft-writer";',
            'const 模型标识: &str = "draft-writer";\n    const 写死的列: &str = "categories";',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死分类链里那一列的键名", 报告)

    def test_写盘那一处写死了键名会红(self) -> None:
        """写 front matter 的只有那一处——它写死了就是又一份判据。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "判据.链里的名()",
            '"categories"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 里没有写死分类链里那一列的键名",
            报告,
        )

    def test_测试模块里写死不报红(self) -> None:
        """测试里写死那个键名是**故意的**——那是在核对判据本身。"""
        self.造仓库()
        self.追加(
            "crates/vp-application/src/services/channels/draft.rs",
            '\n#[cfg(test)]\nmod 补的测试 {\n    fn 核对() {\n        let _ = "categories";\n    }\n}\n',
        )
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"测试模块里的写法不该报红：{输出}")

    def test_判据文件路径写错会红(self) -> None:
        """判据文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/tree_rules.rs",
            '"tree-rules.json"',
            '"别的.json"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/tree_rules.rs 里指着 "tree-rules.json"',
            报告,
        )

    def test_调用点不用判据会红(self) -> None:
        """定义了不用等于没有：那一处改成自己写死，缝就断在那儿。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "读判据(",
            "自己读(",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 用的是 读判据(",
            报告,
        )


class 守卫自己有测试(守卫夹具):
    """第 85 组判据：守卫脚本自己有测试。

    **这组新盯的两条是「文档里说的数」**：`docs/ci.md` 那节
    「已知不足」写着守卫有多少组判据、自己有多少条用例。
    **数字是给人估工作量用的**——对不上，文档就落后了，
    而过时的那句话没人会去核。
    """

    文件清单 = (
        "tools/check-docs-consistency.py",
        "tools/test_check_docs_consistency.py",
        "docs/ci.md",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据数的就是守卫自己与它的测试文件，
        手写的假文件数出来的组数与条数都是假的。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_guard_has_own_tests")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 改文档里那个数(self, 相对: str, 模式: str) -> None:
        """把文档里那个数改成别的（±1）。

        **为什么要现算而不是写死**：写死的话，守卫每多一组判据、
        每多一条用例，这个测试文件自己就得跟着改——**它自己也要改，
        于是它也把自己数进那个数里**，改到最后是数自己数自己。
        现算：先从文档里把当前那个数读出来，再把它改掉。
        """
        import re

        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        匹配 = re.search(模式, 内容)
        self.assertIsNotNone(匹配, f"{相对} 里找不到 {模式}——测试跟仓库脱节了")
        旧数 = int(匹配.group(1))
        新数 = 旧数 + 1 if 旧数 % 2 == 0 else 旧数 - 1
        路径.write_text(
            内容[: 匹配.start(1)] + str(新数) + 内容[匹配.end(1) :],
            encoding="utf-8",
        )

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_文档里的组数对不上会红(self) -> None:
        self.造仓库()
        self.改文档里那个数("docs/ci.md", r"守卫有\s*(\d+)\s*组判据")
        报告, _ = self.跑这一组()
        self.断言红("文档: docs/ci.md 说的守卫组数与守卫自己的一样", 报告)

    def test_文档里的用例条数对不上会红(self) -> None:
        self.造仓库()
        self.改文档里那个数("docs/ci.md", r"守卫自己的用例有\s*(\d+)\s*条")
        报告, _ = self.跑这一组()
        self.断言红("文档: docs/ci.md 说的守卫用例条数与守卫自己的一样", 报告)


class 解释器只有一份(守卫夹具):
    """第 94 组判据：解释器只有一份解析结果。

    **为什么要有这一组**：解释器以前有两处读法——体检按
    「界面配置 → 环境变量 → 缺省」解析，创作流自己再读一遍
    `VP_PYTHON`。用户在设置页里配的解释器**创作流根本不看**：
    体检说「通过」，创作流去跑另一个解释器，起不来。

    注入的每个缺陷都是「只改一处」：把某一处改回自己找解释器，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "docs/user-guide.md",
        "crates/vp-application/src/services/channels/mod.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
        "crates/vp-application/src/services/engine.rs",
        "apps/desktop/src-tauri/src/creation.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范、代码、壳与手册，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_interpreter_single_source_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说只有一份会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "解析结果只有一份", "解析结果怎么说都行")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.1 写明解析结果只有一份", 报告)

    def test_规范里不说第三档按平台会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "Windows 上那个固定路径不存在", "固定路径哪台机器都有")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.1 写明第三档按平台（Windows 上从 PATH 里探）", 报告)

    def test_规范里不说没配要指路会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "没配解释器就报错并指路", "没配解释器就算了")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.1 写明没配解释器要报错并指路", 报告)

    def test_执行器那节不说只有一份会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "解释器只有一份解析结果", "解释器随便怎么读")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.9.1 写明解释器只有一份解析结果", 报告)

    def test_通道自己再读一次环境变量会红(self) -> None:
        """**这正是原来的毛病**：创作流自己再读一遍 `VP_PYTHON`。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/mod.rs",
            "pub fn 缺档候选() -> Vec<String> {",
            'pub fn 缺档候选() -> Vec<String> {\n        let _ = std::env::var("VP_PYTHON");',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/mod.rs 的生产代码里没有再读 VP_PYTHON",
            报告,
        )

    def test_导出器自己再读一次环境变量会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "    pub fn 带解释器(mut self, 解释器: impl Into<String>) -> Self {",
            '    pub fn 带解释器(mut self, 解释器: impl Into<String>) -> Self {\n        let _ = std::env::var("VP_PYTHON");',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 的生产代码里没有再读 VP_PYTHON",
            报告,
        )

    def test_引擎路径不带解释器会红(self) -> None:
        self.造仓库()
        self.改("crates/vp-application/src/services/channels/mod.rs", "pub 解释器: String,", "pub 别的: String,")
        报告, _ = self.跑这一组()
        self.断言红("代码: 引擎路径带着解析出来的解释器", 报告)

    def test_缺档探针没了会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/mod.rs",
            "pub fn 缺档解释器() -> String {",
            "pub fn 缺档_没了() -> String {",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 缺档（第三档）的候选与探针在通道这一层", 报告)

    def test_候选表不分平台会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/mod.rs",
            'cfg!(target_os = "windows")',
            "true",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 缺档候选按平台给", 报告)

    def test_图文通道自己找解释器会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            "&self.引擎.解释器",
            '&"python3".to_string()',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 图文编译通道用的是引擎路径里那个解释器", 报告)

    def test_成片通道自己找解释器会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "&self.引擎.解释器",
            '&"python3".to_string()',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 成片通道用的是引擎路径里那个解释器", 报告)

    def test_导出器里多一份缺省会红(self) -> None:
        """**两个缺省就是两处读法**：体检与创作会跑不同的解释器。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "    /// 跑 aim 脚本的解释器。",
            "    /// 体检解释器：跑 aim 脚本的解释器。",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 导出器里没有第二个缺省解释器常量", 报告)

    def test_导出器体检不用传进来的解释器会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "let 解释器 = self.解释器.trim();",
            'let 解释器 = "python3".to_string();',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 导出器体检用的是传进来的那个解释器", 报告)

    def test_解析入口只解析三个仓会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "pub fn 解析引擎(状态: &引擎状态) -> Result<引擎路径, String> {",
            "pub fn 解析_没了(状态: &引擎状态) -> Result<引擎路径, String> {",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 解析入口把三个仓与解释器一起解析出来", 报告)

    def test_解析不走第三档会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "let 缺省值 = 缺档解释器();",
            'let 缺省值 = "python3".to_string();',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 解析走第三档（按平台）且没配解释器要报错", 报告)

    def test_壳不传解释器会红(self) -> None:
        # **注入点跟着代码走**：壳那次为读同步报告把变量改叫
        # `作品目录`（报告路径要从它拼）——锚点换新名字，别留旧的。
        self.造仓库()
        self.改(
            "apps/desktop/src-tauri/src/creation.rs",
            "身份导出器::new(作品目录.clone(), aim仓).带解释器(解释器)",
            "身份导出器::new(作品目录.clone(), aim仓)",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 桌面壳把解释器传给身份导出器", 报告)

    def test_手册不说同一个解释器会红(self) -> None:
        self.造仓库()
        self.改("docs/user-guide.md", "同一个解释器", "两个解释器")
        报告, _ = self.跑这一组()
        self.断言红("手册: 用户手册写明体检与创作跑的是同一个解释器", 报告)

    def test_界面不说同一个解释器会红(self) -> None:
        self.造仓库()
        self.改("docs/ui.md", "同一个解释器", "各用各的")
        报告, _ = self.跑这一组()
        self.断言红("界面: docs/ui.md 写明这里配的解释器就是创作流用的那一个", 报告)


class 元测试(unittest.TestCase):
    """最后一道：守卫在本仓上必须真的绿。

    **这道最重要。** 前面那些测的是「守卫能不能抓」，这道测的是
    「守卫在本仓上会不会误报」——两件事缺一不可。
    只测前者，会造出一个「什么都报红」的守卫；
    只测后者，会造出一个「什么都不报」的守卫。
    """

    def test_本仓跑守卫必须全绿(self) -> None:
        守卫 = 载入守卫()
        根 = 仓库根
        报告 = 守卫.Report()
        缓冲 = io.StringIO()
        with contextlib.redirect_stdout(缓冲):
            守卫.check_no_conflict_markers(根, 报告)
        self.assertEqual([], 报告.failures, "本仓不许有残留的冲突标记")

    def test_守卫文件自己不含坏字符(self) -> None:
        内容 = 守卫路径.read_text(encoding="utf-8")
        self.assertNotIn(chr(0xFFFD), 内容, "守卫脚本里有替换字符")

    def test_这个测试文件自己不含冲突标记(self) -> None:
        """测试文件里要造冲突样本，就得保证它自己不会被守卫判红。"""
        内容 = Path(__file__).read_text(encoding="utf-8")
        for 标记 in ("<" * 7, ">" * 7, "|" * 7):
            for 行 in 内容.splitlines():
                self.assertFalse(
                    行.startswith(标记),
                    "测试文件里有以冲突标记开头的行，守卫会把它判红",
                )



class 微信限额(守卫夹具):
    """第 99 组判据：发到微信的限额只有一处。

    **为什么要有这一组**：微信的标题、正文、摘要各有多长——
    aid 把它声明成了数据（`platforms/wechat/capability.toml` 的
    `[limits]` 段），平台原先在通道里把摘要上限写死，
    标题与正文根本没查。微信改了上限，平台这边毫无察觉：
    文章发出去，微信回一个用户看不懂的错码。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/channels/wechat.rs",
        "crates/vp-application/src/services/channels/mod.rs",
        "crates/vp-executor-runtime/src/wechat.rs",
        "crates/vp-application/src/commands/executor.rs",
        "apps/desktop/src-tauri/src/executor.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_wechat_limits_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说限额只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "发到微信的限额只有一处", "发到微信的限额要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「发到微信的限额只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "按限额核", "核一遍")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 按限额核", 报告)

    def test_读取文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/wechat.rs",
            "pub fn 读限额",
            "pub fn 取限额",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/wechat.rs 里定义了 读限额",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/mod.rs",
            "pub mod wechat;",
            "pub mod 微信;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/mod.rs 里注册了 wechat 模块",
            报告,
        )

    def test_能力文件路径写错会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/wechat.rs",
            '"capability.toml"',
            '"capability.yml"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/channels/wechat.rs 里指着 "capability.toml"',
            报告,
        )

    def test_生产代码里又写死一个数会红(self) -> None:
        """平台自己写死一份上限 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-executor-runtime/src/wechat.rs",
            "pub struct 微信限额 {",
            "pub const 摘要上限: usize = 120;\n\npub struct 微信限额 {",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死微信的限额", 报告)

    def test_先取令牌再核会红(self) -> None:
        """超限的文章压根不该走到微信那儿去。"""
        self.造仓库()
        路径 = self.根 / "crates/vp-executor-runtime/src/wechat.rs"
        内容 = 路径.read_text(encoding="utf-8")
        核 = """        let 文章 = 按限额核(&文章, &self.配置.限额).map_err(|理由| 通道错误::Failed {
            name: 微信公众号工具名.to_string(),
            reason: 理由,
        })?;

"""
        self.assertIn(核, 内容, "注入点不在通道里——测试跟仓库脱节了")
        路径.write_text(内容.replace(核, ""), encoding="utf-8")
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-executor-runtime/src/wechat.rs 里先按限额核再取令牌",
            报告,
        )

    def test_省略号不算在上限里会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-executor-runtime/src/wechat.rs",
            "take(上限 - 1)",
            "take(上限)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-executor-runtime/src/wechat.rs 里裁摘要时省略号算在上限里",
            报告,
        )

    def test_调用点不用读限额会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/commands/executor.rs",
            "读限额(&self.aid仓)",
            "读限额2(&self.aid仓)",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/commands/executor.rs 用的是读限额", 报告)

    def test_桌面层不解析aid仓会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src-tauri/src/executor.rs",
            '解析单仓(&状态, "aid")',
            '解析单仓(&状态, "aiv")',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: apps/desktop/src-tauri/src/executor.rs 解析出 aid 仓的路径",
            报告,
        )


class 母稿字段上限(守卫夹具):
    """第 100 组判据：母稿的字段上限只有一处。

    **为什么要有这一组**：标题与描述各能有多长，是 aid 的内容契约
    （`rules/content-contract.json`）。平台原先在写母稿通道里写死那两个数，
    aid 改了上限，平台这边还在按旧的写——闸门报的是「内容不合格」，
    用户会去改稿子，想不到是平台按着旧上限写的。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/content_contract.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/draft.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_content_contract_limits_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说上限只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "母稿的字段上限只有一处", "母稿的字段上限要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「母稿的字段上限只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "读上限", "取上限")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 读上限", 报告)

    def test_读取文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/content_contract.rs",
            "pub fn 读上限",
            "pub fn 取上限",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/content_contract.rs 里定义了 读上限",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod content_contract;",
            "pub mod 内容契约;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 content_contract 模块",
            报告,
        )

    def test_规则文件路径写错会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/content_contract.rs",
            '"content-contract.json"',
            '"content-contract.yml"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/content_contract.rs 里指着 "content-contract.json"',
            报告,
        )

    def test_生产代码里又写死一个数会红(self) -> None:
        """平台自己写死一份上限 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            'const 模型标识: &str = "draft-writer";',
            'const 模型标识: &str = "draft-writer";\nconst 名字上限: usize = 80;',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死母稿的字段上限", 报告)

    def test_调用点不用读上限会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "读上限(&self.aid仓)",
            "读上限2(&self.aid仓)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 用的是 读上限(",
            报告,
        )

    def test_提示里的上限不接读来的数会红(self) -> None:
        """叫模型按旧上限写标题，跟平台按旧上限核，是同一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "母稿格式提示(&形状, &上限",
            "母稿格式提示(&形状",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 把上限交给格式提示",
            报告,
        )


class 期目录产物名(守卫夹具):
    """第 101 组判据：期目录的产物名只有一处。

    **为什么要有这一组**：期目录里那些文件叫什么（口播稿、视觉契约、
    配音、分镜、骨架），是 aiv 的期目录形状
    （`rules/episode-shape.json`）。平台原先在成片通道与骨架写出处
    各写死那几个名字，aiv 改了名字，平台这边还在按旧的找——
    片子出不来（或者更糟：找着另一个文件），而用户只看到一句
    「成片失败」，想不到是平台按着旧名字找的。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/episode_shape.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/skeleton_writer.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_episode_shape_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说产物名只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "期目录的产物名只有一处", "期目录的产物名要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「期目录的产物名只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "读期目录形状", "取期目录形状")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 读期目录形状", 报告)

    def test_读取文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/episode_shape.rs",
            "pub fn 读期目录形状",
            "pub fn 取期目录形状",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/episode_shape.rs 里定义了 读期目录形状",
            报告,
        )

    def test_必需键那行没了会红(self) -> None:
        """平台得说清自己要哪一批键——否则只能按半张表找。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/episode_shape.rs",
            "pub const 必需键",
            "pub const 别的键",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/episode_shape.rs 里写明了必需键",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod episode_shape;",
            "pub mod 期目录形状;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 episode_shape 模块",
            报告,
        )

    def test_规则文件路径写错会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/episode_shape.rs",
            '"episode-shape.json"',
            '"episode-shape.yml"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/episode_shape.rs 里指着 "episode-shape.json"',
            报告,
        )

    def test_生产代码里又写死一个名字会红(self) -> None:
        """平台自己写死一份名字 = 又造一个漂移源。

        **名字走常量之后**：注入改成「绕开常量直接写字面量」——
        通道、体检的目录核对与契约用例按同一份常量说话，
        谁绕开它谁红。
        """
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "取产物(口播稿产物名)",
            '取产物("口播稿")',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/services/channels/aiv.rs 用的是 取产物(口播稿产物名)", 报告)

    def test_调用点不用读期目录形状会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "读期目录形状(&self.引擎.aiv)",
            "读期目录形状2(&self.引擎.aiv)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 用的是 读期目录形状(",
            报告,
        )

    def test_骨架写盘自己写死名字会红(self) -> None:
        """骨架叫什么由 aiv 的形状表给——写死就是又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "骨架名: &str",
            "骨架名: &路径",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/skeleton_writer.rs 收的是给定的骨架名",
            报告,
        )


class 模型形状版本(守卫夹具):
    """第 102 组判据：model.json 的形状版本只有一处。

    **为什么要有这一组**：`model.json` 里的 `schema` 是契约的版本号，
    而这个号**一直在涨**——aim 那边 2 加了 `look_spec` 与
    `brand.backgrounds`，3 加了 `brand.colors`。平台原先在领域层写死
    一个号，aim 涨了版本，平台这边还在按旧的写：写出去的契约 aim 读不了，
    报错落在 aim 那一头（「比本仓认识的旧」），**根因却在平台这一头**。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/model_schema.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
        "crates/vp-domain/src/creation/identity.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_model_schema_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说形状版本只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "model.json 的形状版本只有一处", "model.json 的版本号要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「model.json 的形状版本只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "读模型形状", "取模型形状")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 读模型形状", 报告)

    def test_读取文件缺一个函数会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/model_schema.rs",
            "pub fn 读模型形状",
            "pub fn 取模型形状",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/model_schema.rs 里定义了 读模型形状",
            报告,
        )

    def test_模块没注册会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod model_schema;",
            "pub mod 模型形状;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 model_schema 模块",
            报告,
        )

    def test_规则文件路径写错会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/model_schema.rs",
            '"model-schema.json"',
            '"model-schema.yml"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/model_schema.rs 里指着 "model-schema.json"',
            报告,
        )

    def test_导出器不读规则会红(self) -> None:
        """读出来的号没用上——版本号的出处只有一处，但这一处没走那儿。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "读模型形状(&self.aim仓)",
            "读模型形状2(&self.aim仓)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 用的是 读模型形状(",
            报告,
        )

    def test_写进契约的号是自己写死的会红(self) -> None:
        """平台自己记一个号 = 两边各写死一个号，谁都不觉得自己该改。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "落盘.schema = 形状.版本;",
            "落盘.schema = 3;",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死要写进 model.json 的版本号", 报告)

    def test_两边对不上不报会红(self) -> None:
        """不核那一下，平台就会写出一份 aim 读不了的契约。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "if 形状.版本 != 身份契约版本 {",
            "if false {",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/identity_export.rs 拿平台自己那版与 aim 声明的那版对",
            报告,
        )

    def test_领域层不说跟哪一份对会红(self) -> None:
        """领域层那一份得说清它跟哪一份对——否则两边各记一个号。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/identity.rs",
            "rules/model-schema.json",
            "某个地方.json",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/identity.rs 指着 rules/model-schema.json",
            报告,
        )

    def test_用例不在会红(self) -> None:
        """规范里写的用例在代码里没有——文档说了不算。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn 契约的形状版本照aim声明的来()",
            "fn 契约的形状版本照aim声明的来2()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「契约的形状版本照aim声明的来」这条用例", 报告)

    def test_用例不读真规则会红(self) -> None:
        """用例里没有那个路径，说明它跑的不是真 aim。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "rules/model-schema.json",
            "model-schema.json",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例真的读 aim 仓里的形状规则文件", 报告)


class 档位词汇(守卫夹具):
    """第 103 组判据：档位的词汇只有一处。

    **为什么要有这一组**：档位名是期坐标的第四层，平台把它当
    `--tier` 递给 aiv。平台在领域层写死了一个档位名
    （`vp_domain::creation::episode` 的 `第一版档位`）——
    那是**平台第一版要做哪一档**（平台的事实），
    可**一共有哪几档、叫什么**是 **aiv 的事实**：
    aiv 在 `rules/episode-shape.json` 的 `tiers` 里声明。
    aiv 改了档位词汇，平台还在递旧名——aiv 报「档位不认识」
    （用法错，退出码 1），**报错落在 aiv 那一头**，
    用户只会去折腾 aiv，而真正要改的是平台。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/episode_shape.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-domain/src/creation/episode.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_tier_vocabulary_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说档位词汇只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "档位的词汇只有一处", "档位的词汇要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「档位的词汇只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "核档位", "核档")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 核档位", 报告)

    def test_读取文件缺核档位会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/episode_shape.rs",
            "pub fn 核档位",
            "pub fn 核档",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/episode_shape.rs 里写着 pub fn 核档位",
            报告,
        )

    def test_读的不是tiers会红(self) -> None:
        """键名也是缝的一部分——引擎改了键名，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/episode_shape.rs",
            '"tiers"',
            '"档位"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/episode_shape.rs 里指着 "tiers"',
            报告,
        )

    def test_别处又写死一个档位名会红(self) -> None:
        """平台自己抄一份档位名 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "        // 六之二、**核档位**",
            "        const 档位: &str = \"full\";\n        // 六之二、**核档位**",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死档位名", 报告)

    def test_通道不核档位会红(self) -> None:
        """不核那一下，平台就会把旧档位名递过去，报错落在 aiv 那一头。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "核档位(&形状, &期.档位)",
            "核档位2(&形状, &期.档位)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 里核了档位",
            报告,
        )

    def test_领域层不说跟哪一份对会红(self) -> None:
        """领域层那一份得说清它跟哪一份对——否则两边各记一个号。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/episode.rs",
            "rules/episode-shape.json",
            "某个地方.json",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/episode.rs 指着 rules/episode-shape.json",
            报告,
        )

    def test_领域层没有那一档会红(self) -> None:
        """平台第一版要做哪一档得有个出处——它是平台的事实。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/episode.rs",
            "pub const 第一版档位",
            "pub const 别的档位",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/episode.rs 里写着平台第一版要做哪一档",
            报告,
        )

    def test_用例不在会红(self) -> None:
        """规范里写的用例在代码里没有——文档说了不算。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn 档位词汇照aiv声明的来()",
            "fn 档位词汇照aiv声明的来2()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「档位词汇照aiv声明的来」这条用例", 报告)

    def test_用例不跟aiv对拍会红(self) -> None:
        """用例里没有这一句，说明它跑的不是真 aiv。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "shape.TIERS",
            "shape.TIER_NAMES",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例真的跟 aiv 自己的档位词汇对拍", 报告)



class 骨架形状(守卫夹具):
    """第 104 组判据：骨架的形状只有一处。

    **为什么要有这一组**：母稿骨架里的角色（`role`）与画面种类
    （`visual.kind`）是**共享的词汇**——写骨架的人（平台的模型）与
    读骨架的人（aiv 的 `pyv`）得认同一批。aiv 认哪几个是
    **aiv 的事实**（aiv 在 `rules/skeleton-shape.json` 里声明），
    平台认哪几个是**平台的事实**（领域层那两份枚举）。

    aiv 改了角色，平台这边还在按旧的写提示词——模型照着旧清单
    产出 aiv 不认的 `role`，那一段在「按 role 裁剪」的口径下
    从**三档里同时消失**，而页面上看不出少了东西。
    **静默降级**：片子看着出得来，只是少了一段。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/skeleton_shape.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/skeleton_writer.rs",
        "crates/vp-domain/src/creation/skeleton.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_skeleton_shape_vocabulary_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说骨架形状只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "骨架的形状只有一处", "骨架的形状要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「骨架的形状只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "核骨架形状", "核")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 核骨架形状", 报告)

    def test_读取文件缺读骨架形状会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            "pub fn 读骨架形状",
            "pub fn 读形状",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里写着 pub fn 读骨架形状",
            报告,
        )

    def test_读的不是roles会红(self) -> None:
        """键名也是缝的一部分——引擎改了键名，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            '"roles"',
            '"角色"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/skeleton_shape.rs 里指着 "roles"',
            报告,
        )

    def test_模块没注册会红(self) -> None:
        """模块没注册就是死代码——读骨架形状的那个函数没人调得到。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod skeleton_shape;",
            "// pub mod skeleton_shape;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 skeleton_shape 模块",
            报告,
        )

    def test_别处又写死一个角色名会红(self) -> None:
        """平台自己抄一份角色名 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "    pub fn 系统提示(母稿相对路径: &str, 形状: &骨架形状) -> String {",
            "    pub fn 系统提示(母稿相对路径: &str, 形状: &骨架形状) -> String {\n"
            "        const 角色名: &str = \"hook\";",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死角色名与画面种类名", 报告)

    def test_提示词不从单一出处生成会红(self) -> None:
        """清单自己抄一份就有两份——改一处忘一处。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "角色::全部",
            "另抄的角色清单",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/skeleton_writer.rs 里用的是 角色::全部",
            报告,
        )

    def test_通道不核骨架形状会红(self) -> None:
        """不核那一下，平台就会把旧角色名派出去，报错落在 aiv 那一头。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "核骨架形状(&骨架形状)",
            "核骨架形状2(&骨架形状)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/aiv.rs 里核了骨架形状",
            报告,
        )

    def test_领域层不说明处会红(self) -> None:
        """领域层那一份得说清它跟哪一份对——否则两边各记一套。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/skeleton.rs",
            "rules/skeleton-shape.json",
            "某个地方.json",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/skeleton.rs 指着 rules/skeleton-shape.json",
            报告,
        )

    def test_领域层没有那份清单会红(self) -> None:
        """领域层得有一份完整的清单——应用层那条对拍要拿它比。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/skeleton.rs",
            "pub const 全部: [角色; 5]",
            "pub const 全部: [角色; 4]",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/skeleton.rs 里写着 pub const 全部: [角色; 5]",
            报告,
        )

    def test_用例不在会红(self) -> None:
        """规范里写的用例在代码里没有——文档说了不算。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn 骨架的形状照aiv声明的来()",
            "fn 骨架的形状照aiv声明的来2()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「骨架的形状照aiv声明的来」这条用例", 报告)

    def test_用例不跟aiv对拍会红(self) -> None:
        """用例里没有这一句，说明它跑的不是真 aiv。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "skeleton_shape.ROLES",
            "skeleton_shape.ROLE_NAMES",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例真的跟 aiv 自己的骨架词汇对拍", 报告)


class 字幕宽度上限(守卫夹具):
    """第 105 组判据：字幕的宽度上限只有一处。

    **为什么要有这一组**：母稿骨架的字幕**单行**能有多宽，
    是渲染那侧（aiv）的排版规矩——aiv 的 `pyv/timeline.py` 校验、
    `pyv/subtitle.py` 切行，用的是同一个数。
    平台以前在领域层写死一份（`vp_domain::creation::skeleton` 的
    `字幕宽度上限`），于是**同一个数有三份**：aiv 两份、平台一份。

    三份各改各的——平台照着旧的数写提示词，模型就写出排不下的字幕，
    要到**渲染那一步**才炸，**而那时配音的钱已经花了**。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/skeleton_shape.rs",
        "crates/vp-application/src/services/creation/skeleton_writer.rs",
        "crates/vp-domain/src/creation/skeleton.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_subtitle_width_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说字幕宽度上限只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "字幕的宽度上限只有一处", "字幕的宽度上限要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「字幕的宽度上限只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "subtitle_max_width", "字幕上限")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 subtitle_max_width", 报告)

    def test_读的不是那个键会红(self) -> None:
        """键名也是缝的一部分——引擎改了键名，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            '"subtitle_max_width"',
            '"subtitle_max_width_v2"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里读的是 subtitle_max_width",
            报告,
        )

    def test_读来的上限没地方放会红(self) -> None:
        """读来的那个数得有个地方放——不然读它干什么。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            "    pub 字幕宽度上限: f64,",
            "    字幕宽度上限: f64,",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里有一份读来的字幕宽度上限",
            报告,
        )

    def test_规则文件缺键不报错会红(self) -> None:
        """缺上限就是没有上限：什么都放行，字幕排不下要到渲染那一步才炸。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            "{} 缺键：{键}（规则文件坏了要立刻知道，不能按半张表派活）",
            "{} 没这个键：{键}（规则文件坏了要立刻知道，不能按半张表派活）",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里说了「缺键」",
            报告,
        )

    def test_不是数也放过会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            "{} 的 {键} 不是一个数",
            "{} 的 {键} 不是个数",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里说了「不是一个数」",
            报告,
        )

    def test_不是正数也放过会红(self) -> None:
        """零与负数等于「没有这条限制」——限制没了，超宽的字幕就放过去了。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/skeleton_shape.rs",
            "{} 的 {键} 不是一个正数",
            "{} 的 {键} 不是个正数",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/skeleton_shape.rs 里说了「不是一个正数」",
            报告,
        )

    def test_生产代码里又写死一个上限会红(self) -> None:
        """平台自己抄一份 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "    pub fn 体检(&self, 骨架: &骨架, 形状: &骨架形状) -> Result<(), 骨架生成错误> {",
            "    pub fn 体检(&self, 骨架: &骨架, 形状: &骨架形状) -> Result<(), 骨架生成错误> {\n"
            "        const 字幕宽度上限: f64 = 14.0;",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死字幕的宽度上限", 报告)

    def test_领域层又写死上限会红(self) -> None:
        """那个数是 aiv 的事实——领域层写死一份就是第二份上限。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/skeleton.rs",
            "    pub fn 体检(&self, 字幕宽度上限: f64) -> Result<(), 骨架错误> {",
            "    /// 平台自己写死的那一份。\n"
            "    pub const 字幕宽度上限: f64 = 14.0;\n"
            "    pub fn 体检(&self, 字幕宽度上限: f64) -> Result<(), 骨架错误> {",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/skeleton.rs 里没有写死字幕的宽度上限",
            报告,
        )

    def test_领域层不收那个参数会红(self) -> None:
        """领域层不许读文件——上限得由调用方从 aiv 的规则文件读来传进来。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/skeleton.rs",
            "pub fn 体检(&self, 字幕宽度上限: f64)",
            "pub fn 体检(&self)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/skeleton.rs 的体检把上限当参数收",
            报告,
        )

    def test_领域层不说明处会红(self) -> None:
        """领域层得说清那个数是哪一份的——否则两边各记一套。"""
        self.造仓库()
        self.改(
            "crates/vp-domain/src/creation/skeleton.rs",
            "字幕单行的宽度上限不是这一层的事",
            "字幕单行的宽度上限是这一层的事",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-domain/src/creation/skeleton.rs 说清了那个数是哪一份的",
            报告,
        )

    def test_提示词不接读来的上限会红(self) -> None:
        """提示词里的上限写死一份，模型就照着旧上限写，字幕排不下。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "骨架.体检(形状.字幕宽度上限)?;",
            "骨架.体检(14.0)?;",
        )
        self.改(
            "crates/vp-application/src/services/creation/skeleton_writer.rs",
            "整数文本(形状.字幕宽度上限)",
            "整数文本(14.0)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/creation/skeleton_writer.rs 里用的是读来的那个上限",
            报告,
        )

    def test_用例不在会红(self) -> None:
        """规范里写的用例在代码里没有——文档说了不算。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn 字幕的宽度上限照aiv声明的来()",
            "fn 字幕的宽度上限照aiv声明的来2()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「字幕的宽度上限照aiv声明的来」这条用例", 报告)

    def test_用例不跟aiv对拍会红(self) -> None:
        """用例里没有这一句，说明它跑的不是真 aiv。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "MAX_SUBTITLE_LINE",
            "MAX_SUBTITLE_WIDTH",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例真的跟 aiv 自己的行宽上限对拍", 报告)


class 术语词表(守卫夹具):
    """第 106 组判据：术语的词表只有一处。

    **为什么要有这一组**：标题、分类名与正文里的用词，是 aid 的
    **作者的术语纪律**（「要么用有公认定义的术语，要么用通用描述，不造词」），
    它住在 aid 仓的 `rules/terminology.json`——**别的仓读规则只认
    这一个目录**（aid 的 `rules/README.md` 就是这么说的）。
    平台原先根本不读它：稿子写出来了、发上去了，
    **没人说得清是哪儿不对**——aid 那边只报一句「内容不合格」，
    用户会去改稿子，想不到是平台按着旧词表写的。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/terminology.rs",
        "crates/vp-application/src/services/mod.rs",
        "crates/vp-application/src/services/channels/draft.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范与代码，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_terminology_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说术语词表只有一处会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "术语的词表只有一处", "术语的词表要统一")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md §2.12.6 写了「术语的词表只有一处」", 报告)

    def test_规范里少写一处出处会红(self) -> None:
        """规范没点名那几处出处，守卫盯的就不是同一件事。"""
        self.造仓库()
        self.改("docs/kernel.md", "rules/terminology.json", "别的规则文件")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.6 写了 rules/terminology.json", 报告)

    def test_模块没注册会红(self) -> None:
        """模块没注册就是死代码——那两个函数没人调得到。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/mod.rs",
            "pub mod terminology;",
            "pub mod terminology_v2;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/mod.rs 里注册了 terminology 模块",
            报告,
        )

    def test_读的不是那个文件会红(self) -> None:
        """规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/terminology.rs",
            '"terminology.json"',
            '"terminology-v2.json"',
        )
        报告, _ = self.跑这一组()
        self.断言红(
            '代码: crates/vp-application/src/services/terminology.rs 里指着 "terminology.json"',
            报告,
        )

    def test_规则文件缺表不报错会红(self) -> None:
        """缺表就是半张词表：按半张词表写出去的稿子，用户查不出是哪儿不对。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/terminology.rs",
            "{} 缺表：{}（规则文件坏了要立刻知道，不能按半张词表写稿）",
            "{} 没这些表：{}（规则文件坏了要立刻知道，不能按半张词表写稿）",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/terminology.rs 里说了「缺表：」",
            报告,
        )

    def test_不是字符串也放过会红(self) -> None:
        """值不是字符串，那条替换说明就没了——报错里说不清怎么改。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/terminology.rs",
            "{} 的 {表} 里「{词}」的说明不是字符串",
            "{} 的 {表} 里「{词}」的说明不是文本",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/terminology.rs 里说了「说明不是字符串」",
            报告,
        )

    def test_生产代码里又写死一个禁词会红(self) -> None:
        """平台自己抄一份 = 又造一个漂移源。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "        let 词表 = 读词表(&self.aid仓).map_err(|错| 通道错误::Failed {",
            "        let 词表 = 读词表(&self.aid仓).map_err(|错| 通道错误::Failed {\n"
            '        let 禁 = "揭秘";',
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 生产代码里没有再自己写死那些词", 报告)

    def test_通道不核用词会红(self) -> None:
        """带禁词的稿子写出去就是一篇标题党的稿子。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "核用词(&词表, &分类, &标题, &描述, &正文)?;",
            "核用词(&词表, &分类, &标题, &描述, \"\")?;",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 在写盘前核了那四个字段",
            报告,
        )

    def test_提示词不接读来的词表会红(self) -> None:
        """提示里那个词表写死一份，模型就照着旧词表写标题。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/draft.rs",
            "母稿格式提示(&形状, &上限, &词表)",
            "母稿格式提示(&形状, &上限, &空词表)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/channels/draft.rs 把词表交给格式提示",
            报告,
        )

    def test_用例不在会红(self) -> None:
        """规范里写的用例在代码里没有——文档说了不算。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn 平台写出来的稿子合aid声明的词表()",
            "fn 平台写出来的稿子合aid声明的词表2()",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例文件里有「平台写出来的稿子合aid声明的词表」这条用例", 报告)

    def test_用例不跟aid对拍会红(self) -> None:
        """用例里没有这一句，说明它跑的不是真 aid。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "terminology.json",
            "terminology-v2.json",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 用例真的跟 aid 的术语词表对拍", 报告)


class 身份契约导出接线(守卫夹具):
    """第 79 组判据：身份契约的导出接线。

    **为什么要有这一组**：「硬缺项先查」是这一轮新加的口径——硬缺项是
    平台自己的事实，aim 仓没配时也得先说清缺哪几项。规范里不写、或者
    代码里把顺序写反了，判据都得抓得住。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "crates/vp-application/src/services/creation/identity_export.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/asset.rs",
        "apps/desktop/src-tauri/src/creation.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范、导出器、通道、壳与资产服务，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_identity_export_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说硬缺项先查会红(self) -> None:
        """口径只活在代码里的话，过两天就有人把顺序改回去。"""
        self.造仓库()
        self.改("docs/kernel.md", "硬缺项先查", "硬缺项当场查")
        报告, _ = self.跑这一组()
        self.assertIn("规范: §2.9.1 写明硬缺项先查", 报告.failures)

    def test_代码里先读形状再查硬缺项会红(self) -> None:
        """把硬缺项那一块挪到读形状之后——顺序反了，没配 aim 仓的用户
        就只会看到「读不到形状规则」，跑去折腾 aim。"""
        self.造仓库()
        路径 = self.根 / "crates/vp-application/src/services/creation/identity_export.rs"
        内容 = 路径.read_text(encoding="utf-8")
        起 = 内容.find("        let 硬缺 = 契约.硬缺项();")
        self.assertGreater(起, 0, "注入点不在——测试跟仓库脱节了")
        收 = 内容.find("return Err(导出错误::契约读不了(清单));", 起)
        self.assertGreater(收, 起, "注入点不完整——测试跟仓库脱节了")
        尾 = 内容.find("\n        }\n", 收) + len("\n        }\n")
        块 = 内容[起:尾]
        剩下 = 内容[:起] + 内容[尾:]
        插到 = 剩下.find("        // 落盘的那份是")
        self.assertGreater(插到, 0, "落盘那一段的标记变了——测试跟仓库脱节了")
        路径.write_text(剩下[:插到] + 块 + "\n" + 剩下[插到:], encoding="utf-8")
        报告, _ = self.跑这一组()
        self.assertIn("代码: 导出时先查硬缺项再读 aim 的形状规则", 报告.failures)

    def test_授权闸被拆掉会红(self) -> None:
        """授权失效的资产不进契约（aim-design §5）——闸被拆掉判据要红。

        注入点在 `合资产`：把过闸那行的「允许」换掉——表达式运行时那三条
        适配器都挂着同一份「允许」，创作链路拆了闸，配音就在拿
        授权没顶着的错误声音出活。注入串别保留判据串（子串教训）。
        """
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "一项.license.允许(模态, 现在, 本机创作)",
            "一项.license.没查(模态, 现在, 本机创作)",
        )
        报告, _ = self.跑这一组()
        self.assertIn("代码: 合资产先过域模型的授权闸", 报告.failures)

    def test_导出不写报告会红(self) -> None:
        """没有报告不能称为「身份已同步」（§2.9.1）——
        把写报告那两行摘掉，判据要红。

        **注入串别包含判据串**（§5.2 的子串教训）：换名不换串是假注入，
        「不生成报告」里照样有「生成报告」，判据照样绿。
        """
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "        let 报告 = 生成报告(",
            "        let 报告 = 占位(",
        )
        报告, _ = self.跑这一组()
        self.assertIn("代码: 导出身份同批写表现包报告", 报告.failures)

    def test_体检不把结论补进报告会红(self) -> None:
        """「同步过、体检齐不齐」是一份账——各写各的迟早漂。

        **两处调用一起摘**：doctor 的码 0 与 1 各补一次账，
        只摘一处另一处还顶着，判据照样绿（又是子串/多处的教训）。
        """
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "补doctor结论(&self.作品目录,",
            "占位结论(&self.作品目录,",
        )
        报告, _ = self.跑这一组()
        self.assertIn("代码: 体检把 doctor 结论补进报告", 报告.failures)

    def test_报告的schema退回字面量会红(self) -> None:
        """schema 是常量——散两处，报告升版时旧解析器读新文件
        就是似是而非。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            'pub const 表现包版本: &str = "identity.bundle/1"',
            'pub const 表现包版本: &str = "identity.bundle/2"',
        )
        报告, _ = self.跑这一组()
        self.assertIn("代码: 报告的 schema 是常量", 报告.failures)


class 仓在链上的位置(守卫夹具):
    """第 107 组判据：本仓在链上的位置只有一处。

    **为什么要有这一组**：本仓与三个引擎仓的关系有两半。
    一半是**位置**（本仓在母稿层，三个引擎仓在下游，缝只有文件与 CLI），
    这一半原来只活在引擎仓自己的 `REPOS.md` 里——**本仓这边没有一处**。
    另一半是**地址与提交号**：地址只存在于流水线配置里，
    手册只说「引擎不在安装包里，要另外装」，**没说到哪儿拿**。

    注入的每个缺陷都是「只改一处」——那正是这类契约最容易漏的地方。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/engine.rs",
        ".github/workflows/ci.yml",
        "docs/user-guide.md",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据横跨规范、代码、流水线与手册，
        手写的假文件配假判据，两边对得上也只是自说自话。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_repo_position_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里不说本仓在链上的位置会红(self) -> None:
        """位置只写在引擎仓的 REPOS.md 里，本仓这边就没人知道。"""
        self.造仓库()
        self.改("docs/kernel.md", "本仓在链上的位置", "本仓与引擎的关系")
        报告, _ = self.跑这一组()
        self.断言红("规范: §1.5 写了「本仓在链上的位置」", 报告)

    def test_规范里不说红只有一个方向会红(self) -> None:
        """本仓改了缝上的东西，引擎那边不会红——这一条得写明。"""
        self.造仓库()
        self.改("docs/kernel.md", "红只有一个方向", "红的方向")
        报告, _ = self.跑这一组()
        self.断言红("规范: §1.5 写了「红只有一个方向」", 报告)

    def test_规范里不指引擎那一侧的出处会红(self) -> None:
        """引擎那一侧怎么说话有它自己的出处，本仓不复制那份图。"""
        self.造仓库()
        self.改("docs/kernel.md", "REPOS.md", "别的文档")
        报告, _ = self.跑这一组()
        self.断言红("规范: §1.5 写了「REPOS.md」", 报告)

    def test_规范里不说引擎那边的母稿层会红(self) -> None:
        """引擎那边也有一个母稿层（aik），本仓不用它——不说清就有人拿错图。"""
        self.造仓库()
        self.改("docs/kernel.md", "`aik` 仓", "另一个仓")
        报告, _ = self.跑这一组()
        self.断言红("规范: §1.5 写了「`aik` 仓」", 报告)

    def test_规范里不写地址与提交号是一对会红(self) -> None:
        """换地址就是换了仓——只换一半，体检就核在不相干的东西上。"""
        self.造仓库()
        self.改("docs/kernel.md", "地址与提交号是一对", "地址和号")
        报告, _ = self.跑这一组()
        self.断言红("规范: §2.12.3 写了「地址与提交号是一对」", 报告)

    def test_规范表里的地址跟代码不一致会红(self) -> None:
        """规范与代码说的不是同一个地址，就有一处拉错了仓。"""
        self.造仓库()
        地址 = 读真仓库钉住的仓(self.守卫)["aim"][0]
        self.改(
            "docs/kernel.md",
            地址,
            地址.replace("aim.git", "aim-old.git"),
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "规范: §2.12.3 的表里 aim 的地址与号与代码一致",
            报告,
        )

    def test_代码里那个常量没地址会红(self) -> None:
        """常量里没有地址，体检就报不出「去哪儿拿那一版」。"""
        self.造仓库()
        地址 = 读真仓库钉住的仓(self.守卫)["aim"][0]
        self.改(
            "crates/vp-application/src/services/engine.rs",
            f'"{地址}",',
            "",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: 钉住的正好是三个引擎仓", 报告)

    def test_体检不报地址会红(self) -> None:
        """只给一个提交号，用户满世界找那个仓也不知道是哪一个。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "版本对不上的话(&本地, 期望, 地址)",
            "版本对不上的话(&本地, 期望)",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: crates/vp-application/src/services/engine.rs 的体检把地址带进那句话",
            报告,
        )

    def test_流水线拉的地址不对会红(self) -> None:
        """拉的不是钉住的那个仓，契约就核在别的仓上。"""
        self.造仓库()
        地址 = 读真仓库钉住的仓(self.守卫)["aim"][0]
        self.改(
            ".github/workflows/ci.yml",
            f"git clone --quiet {地址} aim",
            f"git clone --quiet {地址.replace('aim.git', 'aim-old.git')} aim",
        )
        报告, _ = self.跑这一组()
        self.断言红("CI: 流水线克隆的是钉住的那个地址（aim）", 报告)

    def test_手册里不写地址会红(self) -> None:
        """手册说「要另外装」却不说到哪儿拿，用户只会以为自己没找对地方。"""
        self.造仓库()
        self.改(
            "docs/user-guide.md",
            读真仓库钉住的仓(self.守卫)["aim"][0],
            "见平台文档",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: 用户手册写了 aim 的地址", 报告)


class 章节引用命中(守卫夹具):
    """第 8 组判据：跨文档的章节引用都指得到。

    **为什么要有这一组**：文档之间靠「见 kernel.md §2.6.1」串起来。
    引用的章节被改了名或删了，引用它的人扑空——而正文看着还是通的，
    没人会去核那个 § 号还对不对。

    **这一组曾经是空转的**：文档搬到 `docs/` 下之后，守卫按裸文件名
    （`kernel.md`）去以路径为键的字典里查，查不到就**当这条引用没问题**。
    判据还在跑，判的东西没了。

    注入的每个缺陷都是「引用指到一个不存在的章节」。
    """

    def 造假仓库(self) -> Path:
        """造一份能互相引用的假仓库。"""
        文件 = {
            "docs/kernel.md": (
                "# 领域规范\n\n## 2.6.1 任务状态机\n\n十二个状态。\n\n"
                "# 9. 别的\n\n## 9.1 有一节\n\n有这一节。\n"
            ),
            "docs/ui.md": "# 界面规范\n\n见 `docs/kernel.md` §2.6.1\n",
            "docs/v-people-single-machine-architecture-v1.2.md": (
                "# 单机约束\n\n见 `docs/kernel.md` §2.6.1\n"
            ),
            "docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md": (
                "# 裁定记录\n\n见 `docs/kernel.md` §2.6.1\n"
            ),
            "README.md": "# 读我\n\n见 `docs/kernel.md` §2.6.1\n",
            "docs/ui-debugging-guide.md": "# 调试手册\n\n见 `docs/kernel.md` §2.6.1\n",
        }
        return self.造仓库(文件)

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_cross_document")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_引用都指得到时必须绿(self) -> None:
        """这一组只看「章节引用」那几条判据。

        **为什么不看整份报告**：`check_cross_document` 一次跑十几组判据，
        假仓库缺枚举、缺表清单，别组照样红——那是别的组的事，
        跟这一组没关系。这里只盯自己那几条。
        """
        self.造假仓库()
        报告, 输出 = self.跑这一组()
        红的 = [f for f in 报告.failures if "章节引用均命中" in f]
        self.assertEqual([], 红的, f"引用都指得到时不该报红：{输出}")

    def test_引到不存在的章节会红(self) -> None:
        """章节被改了名或删了，引用它的人扑空。"""
        self.造假仓库()
        self.改("docs/ui.md", "§2.6.1", "§9.9.9")
        报告, _ = self.跑这一组()
        self.断言红("docs/ui.md: 章节引用均命中", 报告)

    def test_界面规范里的引用断了会红(self) -> None:
        """另一份文档里的引用同样得命中有章节的那一份。"""
        self.造假仓库()
        self.改("docs/v-people-single-machine-architecture-v1.2.md", "§2.6.1", "§9.9.9")
        报告, _ = self.跑这一组()
        self.断言红(
            "docs/v-people-single-machine-architecture-v1.2.md: 章节引用均命中", 报告
        )

    def test_读我里的引用断了会红(self) -> None:
        """README 也是入口文档，它的引用断了别人照样扑空。"""
        self.造假仓库()
        self.改("README.md", "§2.6.1", "§9.9.9")
        报告, _ = self.跑这一组()
        self.断言红("README.md: 章节引用均命中", 报告)


class 旧稿删干净(守卫夹具):
    """第 10 组判据：旧稿 V1.0 删干净了，而且没人再链它。

    **为什么要有这一组**：`v-people-architecture-v1.0.md` 整体作废，
    只留历史参考价值。它留着，就得靠横幅提醒别人别看它——
    而横幅是软的，有人不看。2026-12-07 删掉了它。

    删掉之后有两处会烂：文件被人从别处拷回来，
    或者文档里还留着指向它的链接（点进去是 404）。

    注入的每个缺陷都是「以为删干净了，其实没删干净」。
    """

    文件清单 = ("README.md",)

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_legacy_gone")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_删干净了必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"删干净时不该报红：{输出}")

    def test_旧稿还在仓库里会红(self) -> None:
        """旧稿被拷回来了——有人照着过期结论干活。"""
        self.造仓库()
        (self.根 / "v-people-architecture-v1.0.md").write_text(
            "# 旧架构\n", encoding="utf-8"
        )
        报告, _ = self.跑这一组()
        self.断言红("旧稿: 文件真的不在仓库里", 报告)

    def test_旧稿躲在_docs_下会红(self) -> None:
        """搬到 docs/ 下不等于删掉——读的人照样分不出它是不是 SSOT。"""
        self.造仓库()
        (self.根 / "docs").mkdir(parents=True, exist_ok=True)
        (self.根 / "docs" / "v-people-architecture-v1.0.md").write_text(
            "# 旧架构\n", encoding="utf-8"
        )
        报告, _ = self.跑这一组()
        self.断言红("旧稿: 文件真的不在仓库里", 报告)

    def test_还有文档链着旧稿会红(self) -> None:
        """链过去是 404——按它找依据的人扑空。"""
        self.造仓库()
        (self.根 / "README.md").write_text(
            "# README\n\n见 [旧稿](v-people-architecture-v1.0.md) §4.2\n",
            encoding="utf-8",
        )
        报告, _ = self.跑这一组()
        self.断言红("旧稿: 没有任何文档还链着它", 报告)

    def test_非_docs_下的文档链着旧稿也会红(self) -> None:
        """指着它的多半是历史留痕稿，那些稿子不在守卫读的清单里。"""
        self.造仓库()
        (self.根 / "docs").mkdir(parents=True, exist_ok=True)
        (self.根 / "docs" / "旧留痕.md").write_text(
            "# 留痕\n\n见 [旧稿](v-people-architecture-v1.0.md)\n",
            encoding="utf-8",
        )
        报告, _ = self.跑这一组()
        self.断言红("旧稿: 没有任何文档还链着它", 报告)


class 根目录布局(守卫夹具):
    """第 108 组判据：根目录只留入口文档。

    **为什么要有这一组**：根目录是别人打开仓库第一眼看到的地方。
    规范、架构稿、裁定记录混在根目录里，读的人得自己分辨哪份是 SSOT、
    哪份是历史稿——分错了就照着过期的那份干活。

    **注入的每个缺陷都是「看起来还在原地」**：文件搬走了，
    路径没跟着改，于是守卫读空气、入口文档指向扑空的地址——
    这正是搬家最容易漏的地方。
    """

    文件清单 = (
        "README.md",
        "AGENTS.md",
        "CLAUDE.md",
        "docs/kernel.md",
        "docs/ui.md",
        "docs/v-people-single-machine-architecture-v1.2.md",
        "docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底。

        **为什么用真文件**：这组判据盯的是「文件在不在、路径对不对」，
        手写的假文件只能验出「假文件按假判据对得上」，验不出真问题。

        **为什么整棵 `docs/` 都搬过来**：这组判据里有「相对链接都指得到」，
        链接的目标多半在 `docs/` 深处（`docs/ci.md`、`docs/contributing.md`）。
        只搬那几份，被链接的那些文件不在，链接就成了断的——
        **那不是缺陷，是假仓库没搬全**。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        for 源 in (仓库根 / "docs").rglob("*"):
            if not 源.is_file():
                continue
            目标 = self.根 / 源.relative_to(仓库根)
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_bytes(源.read_bytes())
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_repo_root_layout_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_根目录多一份文档会红(self) -> None:
        """根目录多一份规范，读的人就得自己分辨哪份是 SSOT。"""
        self.造仓库()
        (self.根 / "架构说明.md").write_text("# 架构说明\n", encoding="utf-8")
        报告, _ = self.跑这一组()
        self.断言红("根目录: 只留 README.md、AGENTS.md、CLAUDE.md 三个入口", 报告)

    def test_根目录多一张图会红(self) -> None:
        """视觉稿跟着 docs/ui.md 走，散在根目录的那张没人知道对应哪一版。"""
        self.造仓库()
        (self.根 / "image.png").write_bytes(b"\x89PNG\r\n\x1a\n")
        报告, _ = self.跑这一组()
        self.断言红("根目录: 没有散落的图片", 报告)

    def test_旧稿还在根目录会红(self) -> None:
        """旧稿留在根目录，就有人照着过期的那份干活。"""
        self.造仓库()
        (self.根 / "kernel.md").write_text("# 旧版领域规范\n", encoding="utf-8")
        报告, _ = self.跑这一组()
        self.断言红("根目录: 没有 kernel.md", 报告)

    def test_领域规范不在_docs_下会红(self) -> None:
        """规范搬走了却没落到 docs/ 下，守卫自己就在读空气。"""
        self.造仓库()
        (self.根 / "docs" / "kernel.md").unlink()
        报告, _ = self.跑这一组()
        self.断言红("docs/ 下有 docs/kernel.md（领域 SSOT）", 报告)

    def test_守卫的常量指回根目录会红(self) -> None:
        """守卫的清单还指着搬走前的路径，它检查的是空处。"""
        self.造仓库()
        self.守卫.KERNEL = "kernel.md"
        报告, _ = self.跑这一组()
        self.断言红("守卫: KERNEL 指向 docs/ 下的路径", 报告)

    def test_守卫的常量指向不存在的文件会红(self) -> None:
        """常量写对了前缀却指向一份没有的文件，守卫也在读空气。"""
        self.造仓库()
        self.守卫.KERNEL = "docs/没有这份规范.md"
        报告, _ = self.跑这一组()
        self.断言红("守卫: KERNEL 指的那个文件真的在", 报告)

    def test_入口文档的表格说旧路径会红(self) -> None:
        """README 的文档表说旧路径，按它找文件的人会扑空。"""
        self.造仓库()
        self.改("README.md", "docs/ui.md", "ui.md")
        报告, _ = self.跑这一组()
        self.断言红("文档: README.md 的文档表指向 docs/ui.md", 报告)

    def test_助手说明的表格说旧路径会红(self) -> None:
        """AGENTS.md 是助手读的第一份，它说旧路径就等于把助手带偏。"""
        self.造仓库()
        self.改("AGENTS.md", "docs/ui.md", "ui.md")
        报告, _ = self.跑这一组()
        self.断言红("文档: AGENTS.md 的文档表指向 docs/ui.md", 报告)

    def test_相对链接断了会红(self) -> None:
        """搬家改的是相对路径，链接不会自己跟着挪——点过去是 404。"""
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "](superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md)",
            "](docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md)",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: 相对链接都指得到", 报告)

    def test_链接按所在目录解析(self) -> None:
        """`docs/kernel.md` 里的 `](superpowers/specs/2026-11-27-…V1.0.md)`
        指的是 `docs/superpowers/specs/2026-11-27-…V1.0.md`——按仓库根算
        就会把它判成断的。

        **为什么单列一条**：这条判据算错了方向，就会把**好**链接判成断的，
        然后有人为了让守卫变绿，去把好链接改成坏链接。
        """
        self.造仓库()
        (self.根 / "docs" / "kernel.md").write_text(
            "# 领域规范\n\n见 [裁定](superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md)\n",
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertNotIn(
            "文档: 相对链接都指得到", 报告.failures, f"好链接被判成断的：{输出}"
        )



class 阶段路线只有一处(守卫夹具):
    """第 109 组判据：实施路线只有一处。

    **为什么要有这一组**：P0–P6 的阶段表曾经同时活在三处——
    `docs/kernel.md` §13、`docs/v-people-single-machine-architecture-v1.2.md` §12
    与 `docs/ui.md` §10。三份说法各自漂移，读的人得自己挑一份信；
    而文档一旦有分歧，通常没人去核，任选一份照着干。

    **旧稿抄回来时通常连标题一起抄**，所以除了盯「有没有第二份阶段表」，
    还得盯「被并掉的那几个章节名不许复活」。

    注入的每个缺陷都是「以为只有一份，其实有两份」或者「以为只有一份，
    其实一份都没有」。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "docs/v-people-single-machine-architecture-v1.2.md",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的规范当底。

        **为什么用真文件**：这组判据盯的是「阶段表在不在、只有不在」，
        手写的假文件只能验出「假文件按假判据对得上」。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_single_roadmap_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范里没有实施路线会红(self) -> None:
        """阶段表连一份都没有，实施顺序就没人说得清。"""
        self.造仓库()
        self.改("docs/kernel.md", "# 13. 实施路线", "# 13. 阶段安排")
        报告, _ = self.跑这一组()
        self.断言红("规范: docs/kernel.md 有「实施路线」一节", 报告)

    def test_阶段表缺一段会红(self) -> None:
        """少一段，阶段表就说不全实施顺序。"""
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "## 13.4 P3：Agent Runtime + Task Runtime + Expression Runtime",
            "## 13.4 第三阶段：Agent Runtime",
        )
        报告, _ = self.跑这一组()
        self.断言红("规范: 阶段表里有 P3 那一节", 报告)

    def test_产品约束里又抄了一份阶段表会红(self) -> None:
        """第二份阶段表漂移了，读的人得自己挑一份信——多数人不会挑。"""
        self.造仓库()
        self.改(
            "docs/v-people-single-machine-architecture-v1.2.md",
            "## 12. V1.0 最终交付清单",
            "### P1：Persona Runtime\n\n## 12. V1.0 最终交付清单",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: v1.2 里没有第二份阶段表", 报告)

    def test_界面规范里又抄了一份阶段表会红(self) -> None:
        """界面稿里也有一份阶段表——页面优先级和系统级阶段混在一起会打架。"""
        self.造仓库()
        self.改(
            "docs/ui.md",
            "# 10. 设计边界与非目标",
            "### P2：Knowledge Runtime\n\n# 10. 设计边界与非目标",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: ui 里没有第二份阶段表", 报告)

    def test_旧节名复活会红(self) -> None:
        """旧稿被抄回来时通常连标题一起抄——标题复活就是第二份的信号。"""
        self.造仓库()
        self.改(
            "docs/v-people-single-machine-architecture-v1.2.md",
            "## 12. V1.0 最终交付清单",
            "## 分阶段实施与验收\n\n## 12. V1.0 最终交付清单",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: v1.2 里没有「分阶段实施与验收」这一节", 报告)


class 不按里程碑记账(守卫夹具):
    """第 110 组判据：README 按能力域组织，不按里程碑记账。

    **为什么要有这一组**：README 曾经一节挂一个里程碑
    （`## 人格（P1 已实现）`），开头还挂一份 P0–P6 的清单。
    读的人要问的是「这个软件能干什么」，却被迫先读一份进度流水账；
    而里程碑一改，全节标题都得跟着改，架构本身一点没变。

    **删掉里程碑清单，状态不能跟着丢**：所以判据要求有一张按能力域的状态表。

    注入的每个缺陷都是「把记账的那套又搬回来」或者「删记账时把状态也删了」。
    """

    文件清单 = ("README.md",)

    def 造仓库(self) -> Path:
        路径 = self.根 / "README.md"
        路径.write_text((仓库根 / "README.md").read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_no_milestone_ledger_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_节标题挂里程碑会红(self) -> None:
        """节标题该说这一节讲什么，不说进度——进度一变，标题就得全改一遍。"""
        self.造仓库()
        self.改("README.md", "## 人格\n", "## 人格（P1 已实现）\n")
        报告, _ = self.跑这一组()
        self.断言红("README: 标题里不挂里程碑", 报告)

    def test_开头挂阶段清单会红(self) -> None:
        """README 是架构说明，不是进度流水账。"""
        self.造仓库()
        self.改("README.md", "## 这是什么\n", "## 这是什么\n\n- P0：领域模型\n")
        报告, _ = self.跑这一组()
        self.断言红("README: 开头没有阶段清单", 报告)

    def test_状态表整块删掉会红(self) -> None:
        """删掉里程碑清单时把状态也一起删了——状态没了，README 就说不出做到哪儿了。

        **顺带验一件容易搞错的事**：验收表里也有 `| 人格 |` 开头的行，
        全文找会把验收表那一行当成状态行。这条判据要红，
        说明它找的确实是状态表那一格，不是验收表。
        """
        self.造仓库()
        路径 = self.根 / "README.md"
        内容 = 路径.read_text(encoding="utf-8")
        起 = 内容.index("### 能力与实现状态")
        止 = 内容.index("### 文档")
        路径.write_text(内容[:起] + 内容[止:], encoding="utf-8")
        报告, _ = self.跑这一组()
        self.断言红("README: 状态表里「人格」标成已实现", 报告)

    def test_状态表少一格会红(self) -> None:
        """某个能力域从状态表里消失了，读的人就不知道它做到哪儿了。"""
        self.造仓库()
        self.改(
            "README.md",
            "| 多模态表达 | `vp-expression-runtime` | 已实现 |\n",
            "",
        )
        报告, _ = self.跑这一组()
        self.断言红("README: 状态表里「多模态表达」标成已实现", 报告)

    def test_状态表说未实现会红(self) -> None:
        """状态表本身得说「已实现」——它不是说这儿就等于没写状态。"""
        self.造仓库()
        self.改(
            "README.md",
            "| 多模态表达 | `vp-expression-runtime` | 已实现 |",
            "| 多模态表达 | `vp-expression-runtime` | 未实现 |",
        )
        报告, _ = self.跑这一组()
        self.断言红("README: 状态表里「多模态表达」标成已实现", 报告)

    def test_缺一整个能力域会红(self) -> None:
        """六个能力域得都在——少一个，README 就少讲一块。"""
        self.造仓库()
        路径 = self.根 / "README.md"
        内容 = 路径.read_text(encoding="utf-8")
        起 = 内容.index("## 能力接线")
        止 = 内容.index("## 已知边界与欠账")
        路径.write_text(内容[:起] + 内容[止:], encoding="utf-8")
        报告, _ = self.跑这一组()
        self.断言红("README: 有「能力接线」一节", 报告)


class 交叉引用有上限(守卫夹具):
    """第 111 组判据：跨文档的章节引用有上限。

    **为什么要有这一组**：文档之间互相指来指去，最后没有一份能独立读完——
    读的人得在几份文档之间来回跳，才拼得出一个结论。
    每加一个 `见 docs/xxx.md §y.z` 都要重新想一遍：
    这句话非得指出去，还是本节自己说清更好？

    **上限是硬数字**：超了就是又多了一处要跳的地方。

    **裁定记录不在表里**：那份文档记的就是「当时谁怎么说」，
    指着旧稿的章节是它的职责，不是它的毛病。

    注入的每个缺陷都是「又多指了一处」或者「少了一份文档，引用数无从算起」。
    """

    文件清单 = (
        "README.md",
        "AGENTS.md",
        "docs/kernel.md",
        "docs/ui.md",
        "docs/v-people-single-machine-architecture-v1.2.md",
        "docs/contributing.md",
        "docs/user-guide.md",
        "docs/ci.md",
        "docs/ui-debugging-guide.md",
    )

    def 造仓库(self) -> Path:
        """把这九份文档都搬过来。

        **为什么得搬全**：判据按份算上限，缺一份就报「文件不在」——
        那是假仓库没搬全，不是真缺陷。
        """
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_cross_reference_budget_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_README多指一处会红(self) -> None:
        """README 只能指一处——它是入口，入口一多就没人能从它读完。"""
        self.造仓库()
        self.改(
            "README.md",
            "## 这是什么\n",
            "## 这是什么\n\n细节见 docs/kernel.md §2.1。\n",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: README.md 的跨文档章节引用不超过 1 处", 报告)

    def test_规范里多指一处会红(self) -> None:
        """领域 SSOT 也有上限——SSOT 自己指来指去，就不是 SSOT 了。"""
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "# 1. 架构总览\n",
            "# 1. 架构总览\n\n另见 docs/ui.md §2.1 与 docs/ui.md §2.2。\n",
        )
        报告, _ = self.跑这一组()
        self.断言红("文档: docs/kernel.md 的跨文档章节引用不超过 6 处", 报告)

    def test_少一份文档会红(self) -> None:
        """文件不在，这一份的上限就无从算起——不能当成零处放过。"""
        self.造仓库()
        (self.根 / "docs" / "ci.md").unlink()
        报告, _ = self.跑这一组()
        self.断言红("文档: docs/ci.md 在", 报告)

    def test_裁定记录不在上限里(self) -> None:
        """裁定记录指着旧稿的章节是它的职责，不该被这条判据卡住。"""
        self.造仓库()
        路径 = self.根 / "docs" / "superpowers" / "specs" / "2026-11-27-设计对齐与canonical定义V1.0.md"
        路径.parent.mkdir(parents=True, exist_ok=True)
        路径.write_text(
            "# 裁定记录\n\n见 docs/kernel.md §2.1、§2.2、§2.3、§2.4、§2.5。\n",
            encoding="utf-8",
        )
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"裁定记录不该被上限卡住：{输出}")



class 产物登记不留假成功(守卫夹具):
    """第 113 组判据：核过才登记，登记时记来源步骤、父产物与实际引擎版本。

    **为什么要有这一组**：原来登记产物是「通道报一个路径，平台照着存」——
    路径是通道说的，文件在不在没人核。引擎说「成了」，平台就记一条指向
    空处的产物，界面上那件作品点开是空的。判据盯的是「核」这一步别被
    悄悄挪到登记之后，也别被删掉。
    """

    文件清单 = (
        "docs/kernel.md",
        "migrations/011_artifact_lineage.sql",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "crates/vp-domain/src/artifact/mod.rs",
        "crates/vp-storage/src/repository/artifact.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_artifact_registration_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范没写核不过就失败会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "核不过这一步就算失败", "核不过就再说")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §7.5.1 写明通道说成了不算数、核不过这一步就失败", 报告.failures)

    def test_代码先登记后核会红(self) -> None:
        # **先登记后核等于没核**：核不过的时候那件产物已经在库里了。
        self.造仓库()
        路径 = self.根 / "crates/vp-application/src/services/creation.rs"
        内容 = 路径.read_text(encoding="utf-8")
        核 = "核产物(步序, 步, &结果.output, 作品目录)"
        登 = "let 产物 = 登记产物("
        self.assertIn(核, 内容)
        self.assertIn(登, 内容)
        路径.write_text(内容.replace(核, "清单占位(步序)").replace(登, "let _ = 清单占位(步序); " + 登), encoding="utf-8")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 跑一步里先核产物再登记", 报告.failures)

    def test_迁移少加一列会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/011_artifact_lineage.sql",
            "ALTER TABLE provenance ADD COLUMN engine_version TEXT;",
            "-- 少加了一列",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("迁移: 011 加了 engine_version 列", 报告.failures)

    def test_通道不报引擎版本会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aid.rs",
            '"引擎版本": 读提交号(&self.引擎.aid),',
            '"引擎版本": None,',
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: aid 通道报出实际跑的引擎与提交号", 报告.failures)


class 执行上下文冻结(守卫夹具):
    """第 114 组判据：执行上下文写一次、内容不同拒绝、改写要理由。

    **为什么要有这一组**：`save_context` 以前是整份 upsert。恢复执行时
    人格可能已经发了新版、模型可能已经换了，再写一次就把快照覆盖成
    「最后那次跑的时候环境是什么样」。判据盯的是它别退回整份覆盖，
    也盯住引擎提交与身份包摘要真的冻结进去了。
    """

    文件清单 = (
        "docs/kernel.md",
        "migrations/012_context_freeze.sql",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "crates/vp-domain/src/task/context.rs",
        "crates/vp-domain/src/ports.rs",
        "crates/vp-storage/src/repository/task.rs",
        "crates/vp-storage/src/repository/owned.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-agent-runtime/src/runtime.rs",
        "crates/vp-storage/tests/task_repository.rs",
        "crates/vp-application/tests/creation_flow.rs",
        "crates/vp-agent-runtime/tests/agent_runtime.rs",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_context_freeze_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉内容不同就拒绝会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "内容不同就拒绝", "内容不同再说")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §7.3.1 写了「内容不同就拒绝」", 报告.failures)

    def test_快照结构删掉改写理由会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "rewrite_reason           ← 显式改写过才有的理由；没改写过就没有", "-- 少写了一列")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §7.3 的快照结构写了 rewrite_reason", 报告.failures)

    def test_迁移少加一列会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/012_context_freeze.sql",
            "ALTER TABLE task_contexts ADD COLUMN identity_bundle_digest TEXT;",
            "-- 少加了一列",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("迁移: 012 给 task_contexts 加了 identity_bundle_digest 列", 报告.failures)

    def test_保存退回整份覆盖会红(self) -> None:
        # **整份覆盖等于没冻结**：恢复执行时把旧环境换成新环境，快照白存。
        self.造仓库()
        路径 = self.根 / "crates/vp-domain/src/ports.rs"
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn("已经冻结", 内容)
        路径.write_text(内容.replace("已经冻结", "曾经冻结"), encoding="utf-8")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: save_context 先问库里有没有，内容不同就拒绝", 报告.failures)

    def test_重跑漏冻会红(self) -> None:
        # 重跑那条路漏了冻，重跑就会按新环境跑、却仍挂着旧快照。
        self.造仓库()
        路径 = self.根 / "crates/vp-application/src/services/creation.rs"
        内容 = 路径.read_text(encoding="utf-8")
        调用 = "if let Err(错) = self.冻快照(person_id, 任务标识, &上下文, &人格) {"
        self.assertEqual(2, 内容.count(调用), "注入点应当是新建与重跑两处")
        路径.write_text(内容.replace(调用, "// 漏掉冻快照", 1), encoding="utf-8")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 新建与重跑两条路都在启动时冻快照", 报告.failures)

    def test_恢复不按快照人格版本跑会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-agent-runtime/src/runtime.rs",
            "&旧.persona_release_id,",
            "&request.persona_release_id.clone().unwrap_or_default(),",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 恢复任务沿用库里的快照与它记的人格版本", 报告.failures)

class 外部副作用(守卫夹具):
    """第 115 组判据：批准在动作发出之前就用掉，结果未知不许报失败。

    **为什么要有这一组**：批准原来是在执行**成功之后**才标用掉的。
    超时、进程被杀、回信没收到这些「结果未知」的情况下批准就留着，
    恢复扫描一重试又发一遍。判据盯的就是顺序别退回「成功才用掉」，
    以及微信通道把「建草稿这笔失败」报成「未知」而不是「失败」。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "crates/vp-application/src/services/executor.rs",
        "crates/vp-application/src/commands/executor.rs",
        "crates/vp-executor-runtime/src/wechat.rs",
        "crates/vp-executor-runtime/tests/wechat_draft.rs",
        "crates/vp-application/tests/executor_gates.rs",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_side_effect_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉先标用掉会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "先标用掉，再执行", "执行完了再说")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: 批准那节写了「先标用掉，再执行」", 报告.failures)

    def test_规范退回没有要确认的通道会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "**目前唯一需要确认的是 `wechat.draft`**",
            "**现在的通道没有需要确认的**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: §2.9.1 不再说「现在的通道没有需要确认的」", 报告.failures
        )

    def test_界面删掉先看草稿箱会红(self) -> None:
        self.造仓库()
        self.改("docs/ui.md", "这次发布结果不确定", "发布出错")
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: docs/ui.md 写了结果不确定时「先看草稿箱，别直接重发」",
            报告.failures,
        )

    def test_执行器退回成功才用掉会红(self) -> None:
        # 把「用掉」挪到执行之后——结果未知时批准会留着，恢复一重试又发一遍。
        self.造仓库()
        路径 = self.根 / "crates/vp-application/src/services/executor.rs"
        内容 = 路径.read_text(encoding="utf-8")
        用掉块 = (
            "            if let (Some(标识), Some(仓储)) = (批准标识, self.批准仓储) {\n"
            "                if 仓储.consume_approval(&标识, chrono::Utc::now()).is_err() {\n"
            "                    return Err(执行器错误::ApprovalUnconsumable {\n"
            "                        name: self.通道.取().名称().to_string(),\n"
            "                    });\n"
            "                }\n"
            "            }\n"
        )
        self.assertIn(用掉块, 内容, "注入点不在执行器里——测试跟仓库脱节了")
        执行 = "            let 输出 = self.通道.取().执行(input).map_err(执行器错误::from)?;\n"
        self.assertIn(执行, 内容)
        内容 = 内容.replace(用掉块, "", 1).replace(执行, 执行 + 用掉块, 1)
        路径.write_text(内容, encoding="utf-8")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 执行器先把批准用掉，再调通道执行", 报告.failures)

    def test_用不掉也放行会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/executor.rs",
            "if 仓储.consume_approval(&标识, chrono::Utc::now()).is_err() {",
            "if 仓储.consume_approval(&标识, chrono::Utc::now()).is_ok() {",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 用不掉批准就整笔失败，不放行", 报告.failures
        )

    def test_指不出哪条批准也放行会红(self) -> None:
        # 没有批准仓储也放行——发出去以后说不清这条批准用过没有。
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/executor.rs",
            "let Some(仓储) = self.批准仓储 else",
            "let 仓储 = self.批准仓储.unwrap()",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 指不出是哪条批准就不发（缺仓储或查不到都拦）",
            报告.failures,
        )

    def test_微信把未知报成失败会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-executor-runtime/src/wechat.rs",
            '"status": "unknown"',
            '"status": "failed"',
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 建草稿这笔失败报「未知」，不报「失败」", 报告.failures)

    def test_测试删掉失败也用掉会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/executor_gates.rs",
            "fn 通道执行失败也已经把批准用掉了(",
            "fn 通道执行失败批准留着(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "测试: 执行器用例有「通道执行失败也已经把批准用掉了」", 报告.failures
        )


class 重跑语义(守卫夹具):
    """第 117 组判据：一次执行一次尝试、输入换过了后面的结果就不算了、产物不许被静默覆盖。

    **为什么要有这一组**：重跑最容易出的事是**旧账当新账**——
    输入换过了，后面的结果却还摆在那儿；旧产物的路径被改写成新内容，
    记录与文件说的不是同一件事。这些都不报错，只是悄悄说假话：
    用户看到「已完成」，其实那一版已经不算数了。

    注入的每个缺陷都是「只改一处」：把某一处改回旧的做法，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "crates/vp-domain/src/task/step.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-application/src/services/layout.rs",
        "crates/vp-application/tests/creation_flow.rs",
        "crates/vp-storage/src/repository/artifact.rs",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "crates/vp-storage/tests/artifact_repository.rs",
        "crates/vp-task-runtime/src/recovery.rs",
        "crates/vp-task-runtime/tests/task_recovery.rs",
        "apps/desktop/src/services/model.ts",
        "apps/desktop/src/services/task.ts",
        "migrations/013_rerun_attempt.sql",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_rerun_attempt_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新, 1), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉一次执行一次尝试会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "**一次执行一次尝试。**", "**按顺序执行。**")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「一次执行一次尝试」", 报告.failures)

    def test_规范删掉只认没失效的行会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "**只认没失效的行。**", "**看最新那一行。**")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「只认没失效的行」", 报告.failures)

    def test_规范删掉恢复那条口径会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "**已失效的行不算做过。**",
            "**失效的行也算做过。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: §2.6.3 说已失效的行不算做过、要人工处理", 报告.failures
        )

    def test_规范删掉产物不许被静默覆盖会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "### 7.5.2 产物不许被静默覆盖",
            "### 7.5.2 产物登记",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: docs/kernel.md 有 §7.5.2 产物不许被静默覆盖", 报告.failures)

    def test_界面删掉已失效这一态会红(self) -> None:
        self.造仓库()
        self.改("docs/ui.md", "| `invalidated` | 已失效 |", "| `invalidated` | 无效 |")
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: docs/ui.md §3.4 的步骤状态表有 invalidated → 已失效", 报告.failures
        )

    def test_迁移删掉attempt列会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/013_rerun_attempt.sql",
            "ALTER TABLE task_steps ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1;",
            "-- 这次没加列",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("数据: 迁移给 task_steps 加了 attempt 列", 报告.failures)

    def test_迁移改成加表会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/013_rerun_attempt.sql",
            "ALTER TABLE task_steps ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1;",
            "CREATE TABLE task_attempts (task_id TEXT);",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("数据: 迁移只加列，不加表", 报告.failures)

    def test_存储改成静默覆盖会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-storage/src/repository/artifact.rs",
            "RepositoryError::产物冲突(",
            "RepositoryError::其他(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 产物登记遇到不一样的摘要会拒绝（不静默覆盖）", 报告.failures
        )

    def test_应用层不作废后继行会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "行.invalidate()",
            "行.start()",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 重跑把后继做完的行标成已失效", 报告.failures)

    def test_应用层不归档旧产物会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "self.归档产物文件(&产物)",
            "let _ = &产物;",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 重跑先把旧产物归档（文件被改写前先挪走）", 报告.failures)

    def test_恢复不看失效的行会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-task-runtime/src/recovery.rs",
            "filter(|行| 行.是当前事实())",
            "filter(|_| true)",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 恢复决策只看没失效的行", 报告.failures)

    def test_前端删掉invalidated会红(self) -> None:
        self.造仓库()
        self.改("apps/desktop/src/services/model.ts", "'invalidated'", "'void'")
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 步骤状态类型里有 invalidated", 报告.failures)

    def test_前端删掉已失效的标签会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/services/model.ts",
            "invalidated: '已失效'",
            "invalidated: '无效'",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 已失效的标签是「已失效」", 报告.failures)

    def test_前端不按尝试号取最新会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/services/task.ts",
            "export function 分步骤(",
            "export function 不用分步骤(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 同名的步骤行按尝试号取最新（重跑追加行）", 报告.failures)

    def test_测试删掉归档那条会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/creation_flow.rs",
            "fn 重跑会把旧产物归档到版本目录(",
            "fn 重跑把旧产物归档到版本目录(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("测试: 创作流用例有「重跑会把旧产物归档到版本目录」", 报告.failures)


class 计划与依赖(守卫夹具):
    """第 118 组判据：依赖是显式的、计划有版本与摘要、输入摘要冻进快照。

    **为什么要有这一组**：「排在后面」与「依赖前面」是两件事。
    拿位置当依赖，重跑一步就会作废不该作废的那几步——
    用户的稿子凭空变成「不算数」，而且没人说得清为什么。

    注入的每个缺陷都是「只改一处」：把某一处改回旧的做法，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "crates/vp-domain/src/task/step.rs",
        "crates/vp-domain/src/task/plan.rs",
        "crates/vp-domain/src/task/context.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-application/tests/creation_flow.rs",
        "crates/vp-storage/src/repository/task.rs",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "crates/vp-storage/tests/task_repository.rs",
        "apps/desktop/src/services/model.ts",
        "apps/desktop/src/services/task.ts",
        "apps/desktop/src/pages/studio/StudioPage.tsx",
        "apps/desktop/src/pages/main/CreationFlow.tsx",
        "migrations/014_plan_dependencies.sql",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_plan_dependency_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新, 1), encoding="utf-8")

    def 改全部(self, 相对: str, 旧: str, 新: str) -> None:
        """把文件里所有出现都改掉。"""
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉依赖是显式的会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "**依赖是显式的。**", "**按顺序执行。**")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「依赖是显式的」", 报告.failures)

    def test_规范删掉传递闭包会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "传递闭包", "一层")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「传递闭包」", 报告.failures)

    def test_规范删掉计划版本会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "plan_version", "计划版本")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「plan_version」", 报告.failures)

    def test_规范删掉快照里的输入摘要会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "├── input_digest             ← 启动那一刻那份输入的摘要",
            "",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §7.3 的快照字段表有 input_digest", 报告.failures)

    def test_规范删掉数据组里的依赖列会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "depends_on              ← 这一步依赖哪几步上游（见 §2.6.2）",
            "依赖                    ← 这一步依赖哪几步上游（见 §2.6.2）",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §6.1 D 组写了 task_steps.depends_on", 报告.failures)

    def test_界面删掉标出依赖会红(self) -> None:
        self.造仓库()
        self.改全部("docs/ui.md", "标出依赖", "不标依赖")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: docs/ui.md 说了界面上要标出依赖", 报告.failures)

    def test_界面删掉计划版本会红(self) -> None:
        self.造仓库()
        self.改("docs/ui.md", "计划版本、计划摘要与输入摘要", "上下文、摘要与输入")
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: docs/ui.md 说了界面上要显示计划版本", 报告.failures
        )

    def test_界面删掉计划摘要会红(self) -> None:
        self.造仓库()
        # **判据是全文搜**：ui.md 里「计划摘要」不止一处（任务详情那节
        # 与计划审批小节各有一处），只换一处判据照样绿——注入得全换。
        self.改全部("docs/ui.md", "计划摘要", "计划概要")
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: docs/ui.md 说了界面上要显示计划摘要", 报告.failures
        )

    def test_规范删掉重跑范围按依赖算会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "**重跑哪些步骤也按依赖图算。**",
            "**重跑哪些步骤按顺序算。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: §2.6.2 写了重跑哪些步骤也按依赖图算", 报告.failures
        )

    def test_规范删掉上游不重跑会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "上游不重跑", "上游也重跑")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 说清了上游不重跑", 报告.failures)

    def test_领域删掉上游闭包会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/plan.rs",
            "pub fn 上游闭包(",
            "pub fn 算上游(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 领域层有上游闭包（上游的算法只有一处）", 报告.failures
        )

    def test_领域删掉计划摘要会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/plan.rs",
            "pub fn 计划摘要(",
            "pub fn 算摘要(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 领域层有计划摘要（摘要的算法只有一处）", 报告.failures
        )

    def test_应用层自己拼计划摘要会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "plan_digest: 计划.digest,",
            "plan_digest: vp_common::文本摘要(\"自己拼的\"),",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 计划摘要由一处算（别处不许自己拼）", 报告.failures)

    def test_应用层重跑范围改成按位置会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "let 后继 = 后继闭包(&依赖表(), 起点.名字);",
            "let 后继 = 三步[步序..].iter().map(|步| 步.名字.to_string()).collect();",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 重跑范围按依赖图算（不是按位置）", 报告.failures)

    def test_应用层按位置取步骤会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "for 名 in 要重跑 {",
            "for 名 in 三步[步序..].iter().map(|步| 步.名字) {",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 重跑不再按位置取步骤", 报告.failures)

    def test_前端不显示计划摘要会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/pages/studio/StudioPage.tsx",
            "计划摘要：{摘要文案(detail.context?.plan_digest)}",
            "{摘要文案(detail.context?.plan_digest)}",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 任务详情显示「计划摘要：」", 报告.failures)

    def test_界面不说重跑会波及到哪会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/ui.md",
            "**「重跑这一步」会连依赖它的那几步一起重跑**",
            "**「重跑这一步」只重跑这一步**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "规范: docs/ui.md 说了重跑会连依赖它的步骤一起重跑", 报告.failures
        )

    def test_前端重跑按钮不说波及到哪会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/pages/main/CreationFlow.tsx",
            'title="重跑这一步，以及依赖它的那些步骤"',
            'title="重跑这一步"',
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 重跑按钮写清会波及到哪", 报告.failures)

    def test_用例删掉摘要钉住会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "fn 计划摘要钉住了(",
            "fn 计划摘要不钉了(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("测试: 创作服务用例有「计划摘要钉住了」", 报告.failures)

    def test_领域用例删掉上游闭包会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/plan.rs",
            "fn 上游闭包往回走(",
            "fn 上游闭包不往回走(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("测试: 领域用例有「上游闭包往回走」", 报告.failures)

    def test_领域删掉依赖列会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/step.rs",
            "pub depends_on: Vec<String>",
            "pub depends_on_x: Vec<String>",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 步骤行带依赖", 报告.failures)

    def test_领域删掉后继闭包会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/plan.rs",
            "pub fn 后继闭包(",
            "pub fn 算后继(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 领域层有依赖表与后继闭包（依赖的算法只有一处）", 报告.failures
        )

    def test_迁移删掉依赖列会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/014_plan_dependencies.sql",
            "ALTER TABLE task_steps ADD COLUMN depends_on TEXT NOT NULL DEFAULT '[]';",
            "-- 这次没加列",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "数据: 迁移有「ALTER TABLE task_steps ADD COLUMN depends_on」", 报告.failures
        )

    def test_迁移改成加表会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/014_plan_dependencies.sql",
            "ALTER TABLE task_steps ADD COLUMN depends_on TEXT NOT NULL DEFAULT '[]';",
            "CREATE TABLE step_dependencies (task_id TEXT);",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("数据: 迁移只加列，不加表", 报告.failures)

    def test_存储不写依赖会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-storage/src/repository/task.rs",
            "to_json(&step.depends_on)?,",
            "None,",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 步骤行写入依赖", 报告.failures)

    def test_应用层不按依赖算后继会红(self) -> None:
        self.造仓库()
        # **作废后继的那一处**：把依赖图换成「就是它自己」。
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "let 后继 = 后继闭包(&依赖表(), 起点);",
            "let 后继 = vec![起点.to_string()];",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 重跑按依赖图算后继（不是按位置）", 报告.failures)

    def test_应用层不冻输入摘要会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "input_digest: vp_common::文本摘要(&上下文.user_request),",
            "input_digest: String::new(),",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 输入摘要是算出来的，不是空字符串", 报告.failures)

    def test_前端删掉依赖列会红(self) -> None:
        self.造仓库()
        self.改("apps/desktop/src/services/model.ts", "depends_on?: string[]", "依赖?: string[]")
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 步骤行带依赖", 报告.failures)

    def test_前端删掉依赖说明会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/services/task.ts",
            "export function 依赖说明(",
            "export function 不说依赖(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("前端: 依赖说明只有一处写（别处不许自己拼）", 报告.failures)

    def test_测试删掉依赖那条会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/creation_flow.rs",
            "fn 步骤行记着依赖(",
            "fn 步骤行没记依赖(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("测试: 创作流用例有「步骤行记着依赖」", 报告.failures)

    def test_测试删掉重跑范围那条会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/tests/creation_flow.rs",
            "fn 重跑的范围是这一步加上依赖它的那些步(",
            "fn 重跑的范围是位置(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "测试: 创作流用例有「重跑的范围是这一步加上依赖它的那些步」", 报告.failures
        )

    def test_存储测试改名会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-storage/tests/task_repository.rs",
            "fn 步骤的依赖会被保存(",
            "fn 步骤的依赖不保存(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("测试: 任务仓储用例有「步骤的依赖会被保存」", 报告.failures)


class 计划审批(守卫夹具):
    """第 125 组判据：批准了才跑、批的是哪一版、改了就作废。

    **为什么要有这一组**：审批要是只记「批过了」，计划一改，
    旧的那笔批盖着的其实是另一份计划——「批准」两个字就成了
    不用看内容的通行证。判据钉住「批的是哪一版」这件事本身。

    注入的每个缺陷都是「只改一处」：把某一处改回旧的做法，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "docs/ui-debt.md",
        "crates/vp-domain/src/task/plan.rs",
        "crates/vp-domain/src/task/status.rs",
        "crates/vp-application/src/services/plan.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-application/src/commands/creation.rs",
        "crates/vp-storage/src/repository/task.rs",
        "crates/vp-storage/src/sqlite/migrate.rs",
        "migrations/015_plan_approval.sql",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_plan_approval_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新, 1), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉批的是哪一版会红(self) -> None:
        self.造仓库()
        # 这句话在 §2.6.4 里出现两处（概述与审批记录那段），只换一处，
        # 全文搜的判据照样绿——注入就得两处都换。
        self.改(
            "docs/kernel.md",
            "**批准记的是「批的是哪一版」。**",
            "**批准记的是「批过了」。**",
        )
        self.改(
            "docs/kernel.md",
            "「这笔计划批没批、批的是哪一版」",
            "「这笔计划批没批、批过了」",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.4 写了「批的是哪一版」", 报告.failures)

    def test_规范删掉旧批准作废会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "**计划改了，旧批准作废。**",
            "**计划改了，批准继续有效。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.4 写了「旧批准作废」", 报告.failures)

    def test_规范删掉整节会红(self) -> None:
        self.造仓库()
        self.改("docs/kernel.md", "### 2.6.4 计划先给人看，批准了才跑", "### 2.6.4 已废除")
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: docs/kernel.md 有 §2.6.4 计划审批那一节", 报告.failures)

    def test_核批准改回信缓存会红(self) -> None:
        # **这是真踩过的坑**：拿字段上的缓存对缓存，
        # 改了对外标记的旧批准还能蒙混过关。
        self.造仓库()
        self.改(
            "crates/vp-domain/src/task/plan.rs",
            "&& self.plan_digest == 计划摘要(计划)",
            "&& self.plan_digest == 计划.digest",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 核批准当场重算摘要（不信缓存）", 报告.failures)

    def test_策略批准不留痕会红(self) -> None:
        self.造仓库()
        self.改("crates/vp-application/src/services/creation.rs", "pub const 策略批准人", "const 策略批准人")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 按策略自动批的留痕（批准人=产品策略）", 报告.failures)

    def test_驳回不落终态会红(self) -> None:
        self.造仓库()
        # 注入点取「判据 + 转移」这一段连续文本：只换第一次出现的
        # `TaskStatus::Rejected` 会先砸在 import 行上，判据照样绿。
        self.改(
            "crates/vp-application/src/services/plan.rs",
            "if 任务.status != TaskStatus::Rejected {\n"
            "            任务\n"
            "                .transition_to(TaskStatus::Rejected)",
            "if 任务.status != TaskStatus::Cancelled {\n"
            "            任务\n"
            "                .transition_to(TaskStatus::Cancelled)",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 驳回把任务落 rejected（终态）", 报告.failures)

    def test_迁移改成加表会红(self) -> None:
        self.造仓库()
        self.改(
            "migrations/015_plan_approval.sql",
            "ALTER TABLE tasks ADD COLUMN plan_approval",
            "CREATE TABLE plan_approvals (id TEXT PRIMARY KEY);",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("数据: 迁移给 tasks 加 plan_approval 列", 报告.failures)

    def test_界面没登记欠债会红(self) -> None:
        self.造仓库()
        self.改("docs/ui-debt.md", "| UI-D21 |", "| UI-D99 |")
        报告, 输出 = self.跑这一组()
        self.assertIn("欠债: 计划审批的界面没接的部分登记在 ui-debt（UI-D21）", 报告.failures)

    def test_命令层删掉预览计划会红(self) -> None:
        self.造仓库()
        self.改("crates/vp-application/src/commands/creation.rs", "pub fn 预览计划(", "pub fn 看计划(")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 命令层有 pub fn 预览计划", 报告.failures)


class 并行分支(守卫夹具):
    """第 126 组判据：调度按依赖图、互不依赖同时跑、恢复看全部分支。

    **为什么要有这一组**：「可以并行」先写进了规范（作废范围那段），
    执行循环要是还按列表顺序跑，那句话就不是执行的事实。
    判据钉住三件事：调度只认行上的依赖（就绪判定只有一处）、
    一波真的同时跑（每步线程各用自己那套仓储）、
    恢复决策看全部没做完的分支。

    注入的每个缺陷都是「只改一处」：把某一处改回旧的做法，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """

    文件清单 = (
        "docs/kernel.md",
        "docs/ui.md",
        "docs/superpowers/specs/2026-12-07-创作能力扩展-契约盘点.md",
        "crates/vp-domain/src/task/plan.rs",
        "crates/vp-executor-runtime/src/channel.rs",
        "crates/vp-application/src/services/creation.rs",
        "crates/vp-task-runtime/src/recovery.rs",
        "crates/vp-task-runtime/tests/task_recovery.rs",
        "apps/desktop/src-tauri/src/creation.rs",
    )

    def 造仓库(self) -> Path:
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_parallel_branch_contract")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        # **全量替换**：壳里同一句构造出现两处、注释里也有同名串——
        # 只换一处，判据照样绿，注入就白做了。
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_规范删掉调度条款会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "**调度按依赖图，不按位置。**",
            "**按列表顺序挨个跑。**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.2 写了「调度按依赖图，不按位置」", 报告.failures)

    def test_规范删掉恢复的多分支条款会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/kernel.md",
            "并行分支下「当前那一步」不止一个",
            "并行分支下当前那一步还是只有一个",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("规范: §2.6.3 写了并行分支下的恢复决策看全部当前行", 报告.failures)

    def test_界面改回轮次说法会红(self) -> None:
        # **并行调度下没有「轮到」**：没跑是因为上游没齐。
        self.造仓库()
        self.改(
            "docs/ui.md",
            "| `pending` | 待执行 | 上游没跑完，还不能跑 |",
            "| `pending` | 待执行 | 还没轮到 |",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("界面: docs/ui.md 步骤状态的 pending 说的是上游，不是轮次", 报告.failures)
        self.assertIn("界面: docs/ui.md 不再说「还没轮到」", 报告.failures)

    def test_就绪判定挪出领域层会红(self) -> None:
        # **算法只有一处**：调度器自己再数一遍位置，「可以并行」就名存实亡。
        self.造仓库()
        self.改("crates/vp-domain/src/task/plan.rs", "pub fn 就绪步骤(", "fn 就绪步骤(")
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 领域层有 就绪步骤 与 验证依赖（调度与验证只有一处）", 报告.failures)

    def test_通道trait去掉线程界会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-executor-runtime/src/channel.rs",
            "pub trait 执行通道: Send + Sync",
            "pub trait 执行通道",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 通道 trait 带 Send + Sync（每步线程各借一份）", 报告.failures)

    def test_通道组改回Box会红(self) -> None:
        # **Box 借不进第二个线程**：并行分支同用一条通道时就得抢所有权。
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "pub 母稿: Arc<dyn 执行通道>",
            "pub 母稿: Box<dyn 执行通道>",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 通道组是 Arc 不是 Box（一份声明几处共享）", 报告.failures)

    def test_输入改回按位置拼会红(self) -> None:
        # **这是这次改造的要害**：输入按「前面所有输出拼一段」的话，
        # 互不相关的分支就在互相喂输出。
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "上游闭包(&依赖, 就结名)",
            "上游闭包(&依赖, \"占位\")",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 调度只认行上的依赖，输入按上游闭包取", 报告.failures)

    def test_调度器改回串行会红(self) -> None:
        self.造仓库()
        # 全文件只有调度器这一处 thread::scope——后台线程用的是 spawn。
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "std::thread::scope",
            "串行占位",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 互不依赖的一波同时跑，每步线程各造一套仓储", 报告.failures)

    def test_壳的通道改回Box会红(self) -> None:
        # **壳本机编不了**：构造形状对不对得上，靠守卫盯着。
        self.造仓库()
        self.改(
            "apps/desktop/src-tauri/src/creation.rs",
            "Arc::new(写母稿通道::new(",
            "Box::new(写母稿通道::new(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 桌面壳的通道构造用 Arc（与通道组的字段对上）", 报告.failures)

    def test_被挡说明删掉会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation.rs",
            "的上游失败了",
            "的上游没跑成",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 被挡住的步骤说清是谁挡的", 报告.failures)

    def test_恢复决策改回先判幂等键会红(self) -> None:
        # **顺序就是语义**：带「外部提交」键的步骤先判键就落进 Retry 被重发了。
        self.造仓库()
        self.改(
            "crates/vp-task-runtime/src/recovery.rs",
            "是对外提交()",
            "是外部提交()",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn(
            "代码: 恢复决策里对外提交先于普通幂等键判",
            报告.failures,
        )

    def test_恢复的多分支用例删掉会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-task-runtime/tests/task_recovery.rs",
            "fn 并行分支停在执行中没键的照样要人工处理(",
            "fn 已删除(",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("代码: 恢复的多分支用例钉着（旧判据只看锚行会漏）", 报告.failures)

    def test_台账没记这两片会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/superpowers/specs/2026-12-07-创作能力扩展-契约盘点.md",
            "**增量 6 已落地**",
            "**增量 6 计划中**",
        )
        报告, 输出 = self.跑这一组()
        self.assertIn("台账: 契约盘点的增量 6 记着计划闸与并行分支", 报告.failures)


class 不可逆先确认(守卫夹具):
    """第 127 组判据：不可逆操作一律先确认，对话框说清对象与后果。

    **为什么要有这一组**：删除知识、删除工具、删除任务、恢复备份
    都是点一下就成事、成事之后找不回的动作。确认框被摘掉一处，
    那个操作就回到「误触即成事」——没人会去翻规范对照着看。
    """

    文件清单 = (
        "docs/ui.md",
        "apps/desktop/src/components/common/ConfirmDialog.tsx",
        "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
        "apps/desktop/src/pages/settings/SettingsPage.tsx",
        "apps/desktop/src/pages/studio/StudioPage.tsx",
        "apps/desktop/src/pages/settings/SettingsPage.test.tsx",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底：这组判据横跨规范与三处页面，
        手写假文件配假判据是自说自话。"""
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_irreversible_confirm_contract")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红。

        **不只看「有红的」**：别的判据跟着红也算过，
        但那样就不知道这一条判据自己还管不管用。
        """
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_页面摘掉确认对话框会红(self) -> None:
        """挂载被摘掉，那个操作就回到点一下直接执行。"""
        self.造仓库()
        # **注入要摘掉钉住的子串**：换名不换串是假注入。
        self.改(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "<ConfirmDialog",
            "<占位对话框",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: apps/desktop/src/pages/knowledge/KnowledgePage.tsx 挂了确认对话框（知识条目删除）",
            报告,
        )

    def test_规范里不说先确认会红(self) -> None:
        self.造仓库()
        self.改("docs/ui.md", "不可逆操作一律**先确认**", "不可逆操作可以直接执行")
        报告, _ = self.跑这一组()
        self.断言红("规范: ui.md §5.1 写明不可逆操作一律先确认", 报告)

    def test_用例名被摘掉会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/pages/settings/SettingsPage.test.tsx",
            "恢复备份前先确认",
            "恢复备份不确认",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "用例: SettingsPage.test.tsx 有用例钉住「恢复备份前先确认」",
            报告,
        )


class 能力目录契约(守卫夹具):
    """第 128 组判据：能力目录的完整契约（引擎声明、体检核对）。

    **为什么要有这一组**：契约四格（输入/产物/幂等/审批）是引擎的账，
    体检拿它对着平台的通道核对缝。这条核对要是被摘掉——期望表
    没人读、体检不接、通道绕开常量写字面量——引擎改了名字平台
    什么都不红，通道拼的请求会被引擎用法错打回来、取产物取到空气，
    而用户只看到一句「编译失败」。
    """

    文件清单 = (
        "docs/kernel.md",
        "crates/vp-application/src/services/engine_capabilities.rs",
        "crates/vp-application/src/services/engine.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
        "crates/vp-application/tests/engine_contract.rs",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底：这组判据横跨规范、体检与通道，
        手写假文件配假判据是自说自话。"""
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_capability_catalog_contract")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红（别的判据跟着红也算数，
        但要知道这一条自己还管不管用）。"""
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_期望契约在的时候必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_期望契约的结构被摘掉会红(self) -> None:
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine_capabilities.rs",
            "pub struct 能力契约",
            "pub struct 能力期望",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub struct 能力契约", 报告)

    def test_体检不接期望契约会红(self) -> None:
        """期望表造出来了没人读，就是一张没人核的表。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine.rs",
            "super::engine_capabilities::图文目录缝,",
            "super::engine_capabilities::没人读的缝,",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/services/engine.rs 体检接的是 图文目录缝", 报告)

    def test_缝的常量被改名会红(self) -> None:
        """缝的词汇没有常量，通道与体检各写一份字面量，
        引擎改了名字只有一处红——常量的**定义**不在，判据当场红。

        （调用形状「取产物(常量名)」归第 101 组管，那边有自己的红测试。）
        """
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/channels/aiv.rs",
            "pub const 口播稿产物名",
            "pub const 口播稿名字",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 口播稿产物名", 报告)

    def test_请求不走常量会红(self) -> None:
        """体检请求里的输入名退回字面量 = 请求与目录核对两套词汇。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/creation/identity_export.rs",
            "pub const 身份契约输入名",
            "pub const 身份契约名字",
        )
        报告, _ = self.跑这一组()
        self.断言红("代码: crates/vp-application/src/services/creation/identity_export.rs 有 pub const 身份契约输入名", 报告)

    def test_契约用例被摘掉会红(self) -> None:
        """不对真引擎核，体检的核对只是对着假数据自说自话。"""
        self.造仓库()
        self.改(
            "crates/vp-application/tests/engine_contract.rs",
            "fn aiv的运行目录对得上成片的缝(",
            "fn aiv的运行目录旧版(",
        )
        报告, _ = self.跑这一组()
        self.断言红("用例: engine_contract.rs 有「aiv的运行目录对得上成片的缝」", 报告)

    def test_体检的红测试被摘掉会红(self) -> None:
        """判据要能反向验红：红测试不在，抓不抓得住缺陷没人知道。"""
        self.造仓库()
        self.改(
            "crates/vp-application/src/services/engine_capabilities.rs",
            "fn aiv运行目录的声明漂了体检就红(",
            "fn aiv运行目录的声明漂了旧版(",
        )
        报告, _ = self.跑这一组()
        self.断言红("用例: engine_capabilities.rs 有「aiv运行目录的声明漂了体检就红」", 报告)


class 列表空状态(守卫夹具):
    """第 129 组判据：列表的空状态——真空指路、筛空一键回全部。

    **为什么要有这一组**：空列表不说话，用户只能对着空白猜
    「是我筛错了还是本来就没有」。空状态组件被摘掉一处，
    那个列表就回到空白一片——没人会去翻规范对照着看。
    """

    文件清单 = (
        "docs/ui.md",
        "apps/desktop/src/components/common/EmptyState.tsx",
        "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
        "apps/desktop/src/pages/memory/MemoryPage.tsx",
        "apps/desktop/src/pages/evolution/EvolutionPage.tsx",
        "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
        "apps/desktop/src/pages/chat/ChatPage.tsx",
        "apps/desktop/src/pages/knowledge/KnowledgePage.test.tsx",
    )

    def 造仓库(self) -> Path:
        """拿真仓库的文件当底：这组判据横跨规范与五处页面，
        手写假文件配假判据是自说自话。"""
        for 相对 in self.文件清单:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")
        return self.根

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_empty_state_contract")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红（别的判据跟着红也算数，
        但要知道这一条自己还管不管用）。"""
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def 改(self, 相对: str, 旧: str, 新: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(旧, 新), encoding="utf-8")

    def test_口径一致时必须绿(self) -> None:
        self.造仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_摘掉一处挂载会红(self) -> None:
        """知识列表钉了三处，摘掉一处（分类筛空那态）就该红——
        按处钉不按文件钉，剩下的挂载骗不过判据。"""
        self.造仓库()
        self.改(
            "apps/desktop/src/pages/knowledge/KnowledgePage.tsx",
            "<EmptyState",
            "<占位空状态",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: apps/desktop/src/pages/knowledge/KnowledgePage.tsx 挂了空状态"
            "（知识列表三态，至少 3 处）",
            报告,
        )

    def test_规范不说共享组件会红(self) -> None:
        self.造仓库()
        self.改(
            "docs/ui.md",
            "列表的空状态走共享组件 `EmptyState`",
            "列表的空状态各页面自己摆",
        )
        报告, _ = self.跑这一组()
        self.断言红("规范: ui.md §5.4 写明空状态走共享 EmptyState 组件", 报告)

    def test_组件文件没了会红(self) -> None:
        self.造仓库()
        (self.根 / "apps/desktop/src/components/common/EmptyState.tsx").unlink()
        报告, _ = self.跑这一组()
        self.断言红(
            "代码: 存在 apps/desktop/src/components/common/EmptyState.tsx 并导出 EmptyState",
            报告,
        )

    def test_用例被摘掉会红(self) -> None:
        self.造仓库()
        self.改(
            "apps/desktop/src/pages/knowledge/KnowledgePage.test.tsx",
            "空库显示空状态",
            "空库随它空着",
        )
        报告, _ = self.跑这一组()
        self.断言红(
            "用例: KnowledgePage.test.tsx 钉住空库与筛空两条空状态用例",
            报告,
        )


class 主界面不说假话(守卫夹具):
    """第 44 组判据：主界面不说假话（成长评分走通过率、最近活动含两类）。

    这一组的判据横跨首页服务、桌面治理与主界面——
    活动的类别清单是规范与后端的契约，一边改了另一边不知道就少一块真相。
    """

    需要文件 = [
        "docs/ui.md",
        "apps/desktop/src/pages/main/MainPage.tsx",
        "apps/desktop/src-tauri/src/governance.rs",
        "crates/vp-application/src/services/governance.rs",
        "crates/vp-application/src/services/home.rs",
    ]

    def 造真仓库(self) -> None:
        for 相对 in self.需要文件:
            路径 = self.根 / 相对
            路径.parent.mkdir(parents=True, exist_ok=True)
            路径.write_text((仓库根 / 相对).read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"注入点不在 {相对} 里——测试跟仓库脱节了")
        路径.write_text(内容.replace(原文, 替换), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_main_truth_contract")

    def test_口径一致时必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_首页活动缺数字人创建会红(self) -> None:
        """承诺的活动类别少一类，工作台就少一块真相。"""
        self.造真仓库()
        # **判据是合取**：标题与确认态过滤都在才算数，
        # 注入要两处都摘——只摘一处是假注入。
        self.改文件(
            "crates/vp-application/src/services/home.rs",
            "数字人已创建",
            "占位文案",
        )
        self.改文件(
            "crates/vp-application/src/services/home.rs",
            "MemoryStatus::Confirmed",
            "占位状态",
        )
        报告, _ = self.跑这一组()
        self.assertTrue(
            报告.failures, "活动的类别清单缺了数字人创建，守卫必须报红"
        )


class 产物关系接进界面(守卫夹具):
    """第 129 组判据：分组、父产物链、引擎溯源、来源步骤配对。

    这一组以前是「数据层已落、界面断在契约」：存储层早就有
    父产物、来源步骤、引擎三对列，前端类型与界面一个字段都不接。
    判据把「接上了」钉住，防止哪天又退回去。
    """

    需要文件 = [
        "docs/ui.md",
        "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
        "apps/desktop/src/services/model.ts",
        "apps/desktop/src/pages/studio/StudioPage.tsx",
    ]

    def 造真仓库(self) -> None:
        """拿真仓库当夹具：复制这一组判据要读的那些文件。"""
        for 相对 in self.需要文件:
            源 = 仓库根 / 相对
            目标 = self.根 / 相对
            目标.parent.mkdir(parents=True, exist_ok=True)
            目标.write_text(源.read_text(encoding="utf-8"), encoding="utf-8")

    def 改文件(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        self.assertIn(原文, 内容, f"夹具没对上：{相对} 里找不到 {原文!r}")
        路径.write_text(内容.replace(原文, 替换, 1), encoding="utf-8")

    def 跑这一组(self) -> tuple["守卫模块.Report", str]:
        return self.跑检查("check_artifact_lineage_contract")

    def test_真仓库跑这一组必须绿(self) -> None:
        self.造真仓库()
        报告, 输出 = self.跑这一组()
        self.assertEqual([], 报告.failures, f"这一组判据在本仓上必须全绿：{输出}")

    def test_分组推导摘掉会红(self) -> None:
        self.造真仓库()
        # **合取判据要两处都摘**：只摘一处是假注入。
        self.改文件(
            "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
            "function 作品组(",
            "function 分组占位(",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "分组推导被摘掉，守卫必须报红")

    def test_平台自产装作有引擎会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/components/drawers/ArtifactDrawer.tsx",
            "无（平台自己做的）",
            "引擎：未知",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "平台自产装作有引擎，守卫必须报红")

    def test_前端类型摘掉引擎字段会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "apps/desktop/src/services/model.ts",
            "engine_id: string | null",
            "engine_id?: string",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "溯源类型缺引擎字段，守卫必须报红")

    def test_产物改回按步骤名配对会红(self) -> None:
        self.造真仓库()
        # **重跑之后同名的步骤有好几行**：按名字配会把几代的产物算混。
        self.改文件(
            "apps/desktop/src/pages/studio/StudioPage.tsx",
            "artifact.source_step_id === 组.行.step_id",
            "artifact.title === 组.行.name",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "产物按步骤名配对，守卫必须报红")

    def test_规范不再说分组会红(self) -> None:
        self.造真仓库()
        self.改文件(
            "docs/ui.md",
            "博客 / 图文 / 视频",
            "混在一-grid 里",
        )
        报告, 输出 = self.跑这一组()
        self.assertTrue(报告.failures, "规范不再要求分组，守卫必须报红")


class 备份包契约(守卫夹具):
    """第 28 组判据：备份包格式、恢复校验与实例导出/导入。

    **为什么要有这一组**：迁移的载体就是备份包——包里少了作品目录，
    迁出去的就是半个实例；外来包的条目名不核，一个包就能往实例目录
    外面写文件。规范说了、代码没挂，等于没做，所以代码也要钉。
    """

    备份代码 = (
        '''const 校验和路径: &str = "checksums.sha256";
const 作品前缀: &str = "works/";
fn export_instance(root: &Path, conn: &Connection) -> Result<InstanceExport, BackupError> { }
fn import_package(root: &Path, 包路径: &Path) -> Result<BackupInfo, BackupError> { }
fn 检查条目名(压缩包: &mut ZipArchive<Cursor<Vec<u8>>>) -> Result<(), BackupError> { }
fn 核对校验和(压缩包: &mut ZipArchive<Cursor<Vec<u8>>>, 文本: &str) -> Result<(), BackupError> { }
fn 检查文件引用完整性(root: &Path) -> Result<Vec<String>, BackupError> { }
'''
    )

    def 造齐(self) -> None:
        """造一个能让第 28 组全绿的最小仓库。"""
        self.造仓库({
            "crates/vp-storage/src/backup.rs": self.备份代码,
            "apps/desktop/src-tauri/src/backup.rs": (
                "pub fn export_instance(state: State<'_, AppState>) { }\n"
                "pub fn import_instance(state: State<'_, AppState>, package_path: String) { }\n"
            ),
            "apps/desktop/src-tauri/src/lib.rs": (
                "backup::create_backup,\n"
                "backup::export_instance,\n"
                "backup::import_instance,\n"
            ),
            "apps/desktop/contract/backup.json": (
                '{"commands": {"exportInstance": "export_instance", '
                '"importInstance": "import_instance"}}\n'
            ),
            "docs/ui.md": "支持导出实例与导入实例包。\n",
            "docs/ui-debt.md": "# 欠债清单\n（导出与迁移已还清）\n",
            "docs/user-guide.md": "导出实例，然后迁移到另一台机器。\n",
            "docs/ui-debugging-guide.md": (
                "备份包 vpeople-backup.zip 里有 checksums.sha256 与 manifest.json。\n"
            ),
            "README.md": "备份是 zip，带校验和。\n",
        })

    def 改(self, 相对: str, 原文: str, 替换: str) -> None:
        """把假仓库里某个文件的子串换掉。"""
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        路径.write_text(内容.replace(原文, 替换), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        """断言**这一条**判据报红——不只看「有红的」。"""
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造齐()
        报告, 输出 = self.跑检查("check_backup_package_contract")
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_作品目录不进包会红(self) -> None:
        self.造齐()
        self.改(
            "crates/vp-storage/src/backup.rs",
            'const 作品前缀: &str = "works/";',
            'const 作品前缀: &str = "";  // 不打了',
        )
        报告, _ = self.跑检查("check_backup_package_contract")
        self.断言红("代码: 作品目录（works/）进备份包——不带作品的迁移只是半个实例", 报告)

    def test_条目名检查被摘掉会红(self) -> None:
        self.造齐()
        self.改("crates/vp-storage/src/backup.rs", "fn 检查条目名", "fn 占位检查")
        报告, _ = self.跑检查("check_backup_package_contract")
        self.断言红("代码: 摊包前核条目名——外来包的路径不可信", 报告)

    def test_壳没登记导入命令会红(self) -> None:
        self.造齐()
        self.改(
            "apps/desktop/src-tauri/src/lib.rs",
            "backup::import_instance,",
            "backup::占位,",
        )
        报告, _ = self.跑检查("check_backup_package_contract")
        self.断言红("壳: 导入实例包命令登记进调用清单", 报告)

    def test_欠债清单还挂着会红(self) -> None:
        self.造齐()
        self.改(
            "docs/ui-debt.md",
            "（导出与迁移已还清）",
            "| UI-D20 | 备份恢复 | 迁移实例 | 还没有 |",
        )
        报告, _ = self.跑检查("check_backup_package_contract")
        self.断言红("欠债: UI-D19/D20（导出/迁移实例）已还清", 报告)


class 诊断包契约(守卫夹具):
    """第 130 组判据：诊断包的脱敏、可选日志与命令接通。

    **为什么要有这一组**：诊断包是要发给外人看的——脱敏不说清、
    日志默认就带上，都是把用户的东西多给了出去。类型上没有的
    字段才真的带不出去，所以连域层类型一起钉。
    """

    def 造齐(self) -> None:
        self.造仓库({
            "crates/vp-storage/src/diagnostics.rs": (
                "pub const 单文件上限: u64 = 5 * 1024 * 1024;\n"
                "pub const 保留份数: usize = 30;\n"
                "pub fn 清空日志(root: &Path) -> Result<(), StorageError> { }\n"
                "fn 最近任务摘要(conn: &Connection, limit: usize) { }\n"
                "fn 截断(文本: &str, 上限: usize) -> String { }\n"
                "pub fn 导出诊断包(root: &Path, 包: &DiagnosticBundle) { }\n"
            ),
            "crates/vp-domain/src/instance.rs": (
                "pub struct DiagnosticProvider { /// 供应方的脱敏摘要——不带地址与密钥 }\n"
            ),
            "apps/desktop/src-tauri/src/diagnostics.rs": (
                "pub fn export_diagnostics(state: State<'_, AppState>, include_logs: bool) { }\n"
                "pub fn clear_logs(state: State<'_, AppState>) { }\n"
            ),
            "apps/desktop/src-tauri/src/lib.rs": (
                "diagnostics::export_diagnostics,\n"
                "diagnostics::clear_logs,\n"
            ),
            "apps/desktop/contract/diagnostics.json": (
                '{"commands": {"exportDiagnostics": "export_diagnostics", '
                '"clearLogs": "clear_logs"}}\n'
            ),
            "docs/ui.md": (
                "「清空日志」先确认。生成诊断包：配置结构**不带接口地址与密钥**，"
                "日志按天轮转：单文件 5 MB，最多留 30 份。\n"
            ),
            "docs/user-guide.md": "**诊断包**：生成后发给支持的人，排除接口地址、密钥与源资料。\n",
            "README.md": "出了事先看诊断。\n",
        })

    def 改(self, 相对: str, 原文: str, 替换: str) -> None:
        路径 = self.根 / 相对
        内容 = 路径.read_text(encoding="utf-8")
        路径.write_text(内容.replace(原文, 替换), encoding="utf-8")

    def 断言红(self, 判据: str, 报告: "守卫模块.Report") -> None:
        self.assertIn(判据, 报告.failures, f"这一条判据没报红：{报告.failures}")

    def test_口径一致时必须绿(self) -> None:
        self.造齐()
        报告, 输出 = self.跑检查("check_diagnostic_bundle_contract")
        self.assertEqual([], 报告.failures, f"口径一致时不该报红：{输出}")

    def test_壳没登记清空日志会红(self) -> None:
        self.造齐()
        self.改("apps/desktop/src-tauri/src/lib.rs", "diagnostics::clear_logs,", "diagnostics::占位,")
        报告, _ = self.跑检查("check_diagnostic_bundle_contract")
        self.断言红("壳: 清空日志命令登记进调用清单", 报告)

    def test_规范不说脱敏口径会红(self) -> None:
        self.造齐()
        self.改("docs/ui.md", "不带接口地址与密钥", "配置结构一应俱全")
        报告, _ = self.跑检查("check_diagnostic_bundle_contract")
        self.断言红("规范: ui.md 写明诊断包不带接口地址与密钥", 报告)

    def test_日志轮转常量改了文档不改会红(self) -> None:
        self.造齐()
        # 常量改成 10 份，文档还写 30 份——文档抄的是常量，这里就该红。
        self.改("crates/vp-storage/src/diagnostics.rs", "pub const 保留份数: usize = 30", "pub const 保留份数: usize = 10")
        self.改("docs/ui.md", "最多留 30 份", "最多留 30 份（常量已经改了）")
        报告, _ = self.跑检查("check_diagnostic_bundle_contract")
        self.断言红("代码: 日志保留份数常量在（30 份）", 报告)

    def test_任务错误不截断会红(self) -> None:
        self.造齐()
        self.改("crates/vp-storage/src/diagnostics.rs", "fn 截断", "fn 占位")
        报告, _ = self.跑检查("check_diagnostic_bundle_contract")
        self.断言红("代码: 任务错误截断——中间产物的长篇大论不进诊断包", 报告)


if __name__ == "__main__":
    unittest.main(verbosity=2)


