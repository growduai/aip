#!/usr/bin/env python3
"""守卫脚本自己的测试。

**为什么要有这个文件**：守卫是 6800 行 Python，是仓库里最复杂的单个文件，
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
    "kernel.md",
    "ui.md",
    "v-people-single-machine-architecture-v1.2.md",
    "v-people-architecture-v1.0.md",
    "docs/design-alignment-v1.0.md",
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


if __name__ == "__main__":
    unittest.main(verbosity=2)
