#!/usr/bin/env python3
"""v-people 文档一致性校验。

文档仓库没有单元测试，但设计文档之间存在大量**跨文档契约**：
同一个枚举在 docs/kernel.md 和 docs/ui.md 里必须同名同义，同一张表清单在两处必须逐名对齐，
章节交叉引用必须指向真实存在的章节。这些都是可以机器校验的，因此本脚本就是本仓库的测试。

用法:
    python3 tools/check-docs-consistency.py            # 自洽性检查（任何时候都应通过）
    python3 tools/check-docs-consistency.py --cross    # 追加跨文档契约检查
    python3 tools/check-docs-consistency.py --files DIR # 指定文档目录（默认仓库根）

退出码: 0 = 全部通过; 1 = 存在失败项。
"""

from __future__ import annotations

import argparse
import json
import os
import posixpath
import re
import sys
from pathlib import Path

# ---------------------------------------------------------------- 文档清单

KERNEL = "docs/kernel.md"
UI = "docs/ui.md"
SINGLE = "docs/v-people-single-machine-architecture-v1.2.md"
ALIGN = "docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md"
README = "README.md"
GUIDE = "docs/ui-debugging-guide.md"

# ---------------------------------------------------------------- 契约常量
# 这些值是 SSOT。任何一份文档里的同一枚举必须与此完全一致。

TASK_STATES = [
    "created", "validating", "pending", "running", "waiting_tool", "reviewing",
    "paused", "completed", "failed", "cancelled", "rejected", "archived",
]
# 文档里的类数用中文数字写（「九类」），守卫要认得。
汉字数字 = {
    "一": "1", "二": "2", "三": "3", "四": "4", "五": "5",
    "六": "6", "七": "7", "八": "8", "九": "9", "十": "10",
}
FEEDBACK_CATEGORIES = [
    "fact", "technical", "retrieval", "tone", "stance", "taste",
    "structural", "compliance",
]
EVALUATION_SETS = [
    "persona_style", "persona_identity", "persona_stance", "redline",
    "factuality", "provenance", "multimodal", "regression",
]
KNOWLEDGE_LIFECYCLE = [
    "candidate", "validating", "active", "rejected", "superseded",
    "expired", "archived",
]
VERIFICATION_STATUSES = ["unverified", "passed", "flagged", "rejected"]
MEMORY_TYPES = [
    "preference", "experience", "project", "context", "interaction", "reflection",
]
PERSONA_ASSETS = ["identity", "tone", "stance", "taste"]
EXPECTED_TABLE_COUNT = 36
EXPECTED_NAV_PAGES = 8
# 注册用户工具的入参字段：前端发的键与后端结构体的字段逐字一致。
# 顺序也重要——两边对不上，界面上的东西就进不去后端。
用户工具入参字段 = [
    "tool_id", "display_name", "description", "method",
    "url", "timeout_seconds", "secret_ref",
]


class Report:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.checks = 0

    def check(self, ok: bool, label: str, detail: str = "") -> bool:
        self.checks += 1
        if ok:
            print(f"  PASS  {label}")
        else:
            print(f"  FAIL  {label}" + (f"  -- {detail}" if detail else ""))
            self.failures.append(label)
        return ok

    def summary(self) -> int:
        print()
        if self.failures:
            print(f"FAILED: {len(self.failures)}/{self.checks} 项未通过")
            for f in self.failures:
                print(f"  - {f}")
            return 1
        print(f"OK: {self.checks} 项检查全部通过")
        return 0


def load(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def section_body(text: str, start: str, end: str) -> str:
    """截取 start 标题之后、end 标题之前的内容。"""
    if start not in text:
        return ""
    tail = text.split(start, 1)[1]
    return tail.split(end, 1)[0] if end in tail else tail


def 首个代码位置(text: str, 片段: str) -> int:
    """找出片段第一次「真的在代码里」出现的位置；找不到返回 -1。

    **为什么不能直接全文搜**：注释里写一句「这里原来是
    `fn save_asset(`」就能骗过全文搜索——判据落不到真正的代码上，
    就等于没有判据（`AGENTS.md` §5.2 记的坑）。所以先按行扫，
    跳过注释行（`//`、`///`、`*`、`/*` 开头的行）。
    """
    偏移 = 0
    for 行 in text.splitlines(keepends=True):
        条 = 行.strip()
        是注释 = 条.startswith("//") or 条.startswith("*") or 条.startswith("/*")
        if not 是注释 and 片段 in 行:
            return 偏移
        偏移 += len(行)
    return -1


def 代码出现次数(text: str, 片段: str) -> int:
    """数一数片段在「真的代码里」出现了几次。

    **为什么不用 `text.count`**：注释里写一句
    `// 以前是 渲染正文(message.content)` 就能把次数算多——
    次数判据被注释骗过，就等于没有这条判据
    （`AGENTS.md` §5.2 记的坑）。所以按行扫，只数非注释行。
    """
    次数 = 0
    for 行 in text.splitlines():
        条 = 行.strip()
        是注释 = 条.startswith("//") or 条.startswith("*") or 条.startswith("/*")
        if not 是注释:
            次数 += 行.count(片段)
    return 次数


def 取接口块(text: str, 名字: str) -> str:
    """截取某个 interface 的声明块（含首尾大括号）。

    为什么要单独截：**同名成员会骗过全文搜索**。比如
    `PersonaVersion` 与 `PersonaDetail` 都有 `previous_release_id`，
    删掉后者一个，全文搜照样命中前者——守卫永远绿着，
    实际却已经不管用了。
    """
    起点 = 首个代码位置(text, f"export interface {名字} {{")
    if 起点 < 0:
        return ""
    终点 = text.find("\n}", 起点)
    return text[起点 : 终点 + 2] if 终点 > 起点 else ""


def 取函数块(text: str, 签名片段: str) -> str:
    """截取某个函数体（含首尾大括号）。

    为什么单独截：**全文搜会骗人**。函数名在注释里出现一次，
    判据就绿了；同一个词在另一个函数里出现，也一样骗人。
    这里认的是「这一段代码里的那一句」——注释行不算。

    字符串里的大括号会数错——判据盯的那几段代码里没有。
    """
    起点 = 首个代码位置(text, 签名片段)
    if 起点 < 0:
        return ""
    大括号 = text.find("{", 起点)
    if 大括号 < 0:
        return ""
    深度 = 0
    for 序 in range(大括号, len(text)):
        if text[序] == "{":
            深度 += 1
        elif text[序] == "}":
            深度 -= 1
            if 深度 == 0:
                return text[起点 : 序 + 1]
    return text[起点:]


def 取trait块(text: str, 名字: str) -> str:
    """截取某个 Rust trait 的声明块（含首尾大括号）。"""
    起点 = 首个代码位置(text, f"pub trait {名字} {{")
    if 起点 < 0:
        return ""
    终点 = text.find("\n}", 起点)
    return text[起点 : 终点 + 2] if 终点 > 起点 else ""


def 去掉注释(行: str) -> str:
    """剥掉一行里的注释：行尾 `//` 与行内 `/* */`。

    **为什么要认真剥**：判据最怕被注释骗过。
    「match 假装调一下() { // 判别器.判别(&请求)」这种行尾注释，
    只跳过整行注释是拦不住的。

    **字符串里的 `//` 不算注释**：`file:///notes` 这种路径到处都有，
    把它当注释剥掉，后面的代码就凭空消失了。
    所以先扫一遍引号状态。
    """
    输出: list[str] = []
    在字符串 = False
    转义 = False
    序 = 0
    while 序 < len(行):
        字 = 行[序]
        if 转义:
            输出.append(字)
            转义 = False
            序 += 1
            continue
        if 字 == "\\":
            输出.append(字)
            转义 = True
            序 += 1
            continue
        if 字 == '"':
            在字符串 = not 在字符串
            输出.append(字)
            序 += 1
            continue
        if not 在字符串:
            if 行[序 : 序 + 2] == "//":
                break
            if 行[序 : 序 + 2] == "/*":
                止 = 行.find("*/", 序 + 2)
                if 止 < 0:
                    break
                输出.append(" ")
                序 = 止 + 2
                continue
        输出.append(字)
        序 += 1
    return "".join(输出)


def 块里有代码(块: str, 片段: str) -> bool:
    """截出来的块里有没有「真的在代码里」的片段。

    **注释不算**：整行注释与行尾注释都不算。
    取函数块把整段函数体都截了回来，函数体里的一句注释
    照样会被 `片段 in 块` 命中——判据被注释骗过就等于没有判据
    （`AGENTS.md` §5.2 记的坑）。
    """
    for 行 in 块.splitlines():
        条 = 去掉注释(行).strip()
        if not 条 or 条.startswith("*"):
            continue
        if 片段 in 条:
            return True
    return False


def 生产部分(text: str) -> str:
    """只留生产代码——把末尾的测试模块整块去掉。

    **为什么要去掉**：测试里**故意**写死 `model.json` 这类路径，
    那是测试的职责（拿它核对布局本身）。判据盯的是**生产代码**里
    还有没有第二处出处——测试模块不算。

    **怎么切**：Rust 里测试模块惯例放在文件末尾，形式是
    `#[cfg(test)]` 紧跟着 `mod 某某 {`。所以找**第一个**这样
    配对的标记行，它之后的都是测试。

    **为什么不按 `#[cfg(test)]` 直接切**：那个标记也可能出现在
    注释里（`creation.rs` 的文档注释就提了一嘴），
    或者挂在 `mod 某某;` 那种声明上（`test_support`）——
    那两种都不是测试模块的起点，照着切会把生产代码也切掉。
    """
    行 = text.split("\n")
    for i, 本行 in enumerate(行):
        if 本行.strip() != "#[cfg(test)]":
            continue
        for j in range(i + 1, min(i + 4, len(行))):
            下一 = 行[j].strip()
            if not 下一 or 下一.startswith("//"):
                continue
            # `mod 某某 {` 是内联的测试模块；`mod 某某;` 是声明，不是。
            if re.match(r"^(pub(\([^)]*\))?\s+)?mod\s+[^\s{;]+[^{]*\{", 下一):
                return "\n".join(行[:i])
            break
    return text


# ---------------------------------------------------------------- 自洽性

def check_self_consistency(files: dict[str, str], rep: Report) -> None:
    print("\n[1] 编码与结构")
    for name, text in files.items():
        rep.check("\ufffd" not in text, f"{name}: 无 U+FFFD 替换字符")
        mojibake = [
            (i + 1, c)
            for i, line in enumerate(text.split("\n"))
            for c in line
            if 0x80 <= ord(c) < 0xA0
        ]
        rep.check(
            not mojibake,
            f"{name}: 无 Latin-1 双重编码",
            f"{len(mojibake)} 处: {mojibake[:3]}",
        )

    print("\n[2] Markdown 结构")
    for name, text in files.items():
        lines = text.split("\n")
        fences = sum(1 for line in lines if line.strip().startswith("```"))
        rep.check(fences % 2 == 0, f"{name}: 代码围栏配对", f"{fences} 个围栏")

        bad: list[int] = []
        i = 0
        while i < len(lines):
            if (
                lines[i].startswith("|")
                and i + 1 < len(lines)
                and re.match(r"^\|[\s:\-|]+\|$", lines[i + 1])
            ):
                width = lines[i].count("|")
                j = i + 2
                while j < len(lines) and lines[j].startswith("|"):
                    if lines[j].count("|") != width:
                        bad.append(j + 1)
                    j += 1
                i = j
            else:
                i += 1
        rep.check(not bad, f"{name}: 表格列数一致", f"行 {bad[:5]}")

    print("\n[3] 内部链接与锚点")
    for name, text in files.items():
        anchors = set()
        for m in re.finditer(r"^#{1,6}\s+(.+)$", text, re.M):
            slug = m.group(1).strip().lower()
            slug = re.sub(r"[^\w\s\-一-鿿]", "", slug)
            slug = re.sub(r"\s+", "-", slug)
            anchors.add(slug)
        broken = [
            m.group(0)
            for m in re.finditer(r"\]\(#([^)]+)\)", text)
            if m.group(1).lower() not in anchors
        ]
        rep.check(not broken, f"{name}: 内部锚点有效", f"{broken[:5]}")

        external = [
            m.group(0)
            for m in re.finditer(r"\]\((?!https?://|#)([^)]+\.md)\)", text)
            if not (Path(name).parent / m.group(1)).exists()
            and not (Path.cwd() / m.group(1)).exists()
        ]
        rep.check(not external, f"{name}: 相对链接目标存在", f"{external[:5]}")


# ---------------------------------------------------------------- 跨文档契约

def check_cross_document(files: dict[str, str], rep: Report) -> None:
    print("\n[4] 枚举跨文档一致（kernel ↔ ui）")
    for label, items in [
        ("任务状态", TASK_STATES),
        ("反馈分类", FEEDBACK_CATEGORIES),
        ("评测集", EVALUATION_SETS),
        ("知识生命周期", KNOWLEDGE_LIFECYCLE),
        ("知识核验状态", VERIFICATION_STATUSES),
        ("记忆类型", MEMORY_TYPES),
    ]:
        for name in (KERNEL, UI):
            missing = [i for i in items if i not in files.get(name, "")]
            rep.check(
                not missing,
                f"{name}: {label} {len(items)} 项齐全",
                f"缺 {missing}",
            )

    print("\n[4b] 反馈分类计数与表一致")
    # 反馈分类的表里有几行，正文就该说几类：正文写「八类」而表列九行，
    # 实现按表做，文档与实现就对不上了。这里用字面量守，不从代码里取。
    期望 = str(len(FEEDBACK_CATEGORIES) + 1)
    for name in (KERNEL, UI):
        text = files.get(name, "")
        rep.check(
            "session_preference" in text,
            f"{name}: 反馈分类含会话临时类",
            "缺 session_preference",
        )
    for name in (KERNEL, UI, SINGLE):
        text = files.get(name, "")
        异数 = []
        for line in text.splitlines():
            if "反馈" not in line and "分类" not in line:
                continue
            for n in re.findall(r"([0-9一二三四五六七八九十]+)类", line):
                if 汉字数字.get(n, n) != 期望:
                    异数.append(f"{n}类：{line.strip()[:40]}")
        rep.check(
            not 异数,
            f"{name}: 反馈分类计数 = {期望}",
            "; ".join(异数),
        )

    print("\n[5] 人格四资产")
    for name in (KERNEL, UI, SINGLE):
        text = files.get(name, "")
        missing = [a for a in PERSONA_ASSETS if a not in text.lower()]
        rep.check(not missing, f"{name}: 四资产齐全", f"缺 {missing}")

    print("\n[6] 数据表清单")
    kernel_body = section_body(files[KERNEL], "## 6.1 核心实体", "## 6.2 核心实体关系")
    kernel_tables = re.findall(r"^\| ([a-z_]{4,}) \|", kernel_body, re.M)
    group_hdr = re.findall(r"### ([A-F])\. .+?（(\d+) 张）", kernel_body)
    actual_by_group = {}
    for letter, _ in group_hdr:
        seg = kernel_body.split(f"### {letter}. ")[1].split("### ")[0]
        actual_by_group[letter] = len(re.findall(r"^\| [a-z_]{4,} \|", seg, re.M))
    mismatch = [
        f"{letter}: 声明{cnt} 实际{actual_by_group.get(letter)}"
        for letter, cnt in group_hdr
        if actual_by_group.get(letter) != int(cnt)
    ]
    rep.check(not mismatch, "kernel: 分组声明计数与实际一致", "; ".join(mismatch))
    rep.check(
        len(kernel_tables) == EXPECTED_TABLE_COUNT,
        f"kernel: 表总数 = {EXPECTED_TABLE_COUNT}",
        f"实际 {len(kernel_tables)}",
    )

    single_body = section_body(files[SINGLE], "### 6.2 核心表", "### 6.3 核心表关系")
    single_tables = re.findall(r"`([a-z_]{4,})`", single_body)
    rep.check(
        set(single_tables) == set(kernel_tables),
        "single-machine: 表清单与 kernel 逐名一致",
        f"差集 {set(single_tables) ^ set(kernel_tables)}",
    )

    print("\n[7] 导航页数")
    rep.check(
        f"共 **{EXPECTED_NAV_PAGES} 个页面**" in files[UI],
        f"ui: 声明 {EXPECTED_NAV_PAGES} 个页面",
    )
    rep.check(
        f"一级导航（{EXPECTED_NAV_PAGES} 页）" in files[SINGLE],
        f"single-machine: 声明 {EXPECTED_NAV_PAGES} 页导航",
    )

    print("\n[7b] 任务状态机声明计数与枚举长度一致")
    n = len(TASK_STATES)
    kernel_state_sec = section_body(files[KERNEL], "### 2.6.1 任务状态机", "### 2.6.2")
    declared = re.search(r"状态枚举（(\d+) 个", kernel_state_sec)
    rep.check(
        declared is not None and int(declared.group(1)) == n,
        f"kernel: 状态枚举声明 = {n}",
        f"声明 {declared.group(1) if declared else '未找到'}",
    )
    # 只匹配「任务状态机」语境，不误伤知识生命周期等其它「N 态」表述
    task_state_patterns = [
        r"(\d+) 态(?:单一)?状态机",
        r"状态机：(\d+) 态",
        r"状态枚举以[^。]*?的 (\d+) 个状态",
        r"(\d+) 个枚举为准",
    ]
    for name, text in files.items():
        found: set[int] = set()
        for pat in task_state_patterns:
            found |= {int(x) for x in re.findall(pat, text)}
        bad_counts = sorted(c for c in found if c != n)
        rep.check(
            not bad_counts,
            f"{name}: 任务状态计数表述均为 {n}",
            f"出现 {bad_counts}",
        )

    print("\n[8] 跨文档章节引用")
    # **为什么按裸文件名查表**：正文里写的是 `docs/kernel.md` §2.6.1，
    # 抽出来的是 `kernel.md`。字典的键是路径，所以得有一张裸名 → 路径的对照表。
    章节目标 = {
        "kernel.md": KERNEL,
        "ui.md": UI,
        "v-people-single-machine-architecture-v1.2.md": SINGLE,
    }
    for name, text in files.items():
        broken = []
        for m in re.finditer(
            r"(kernel\.md|ui\.md|v-people-single-machine-architecture-v1\.2\.md)`? §([0-9]+(?:\.[0-9]+)*)",
            text,
        ):
            target = files.get(章节目标.get(m.group(1), ""))
            if target and not re.search(
                r"^#{1,4} " + re.escape(m.group(2)) + r"[ .]", target, re.M
            ):
                broken.append(m.group(0))
        rep.check(not broken, f"{name}: 章节引用均命中", f"{sorted(set(broken))[:5]}")

    print("\n[9] 失效引用清理")
    stale = [
        (name, line.strip())
        for name, text in files.items()
        for line in text.split("\n")
        if "single-machine-architecture-v1.1.md" in line
    ]
    rep.check(not stale, "无旧文件名引用", f"{stale[:3]}")



def check_legacy_gone(root: Path, files: dict[str, str], rep: Report) -> None:
    """旧稿 V1.0 删干净了，而且没人再链它。

    **为什么要有这一组**：`v-people-architecture-v1.0.md` 整体作废，
    只留历史参考价值。它留着，就得靠横幅提醒别人别看它——
    而横幅是软的，有人不看。2026-12-07 删掉了它。

    删掉之后有两处会烂：
    - **文件还在**：有人从旧分支拉回来，或从别处拷一份进来。
    - **还有链接指着它**：文档里那句「见 `v-people-architecture-v1.0.md` §4.2」
      点进去是 404——按它找依据的人扑空。

    **为什么盯全仓而不只是那六份文档**：指着它的多半是
    `docs/superpowers/specs/` 下的历史留痕稿，
    它们不在守卫读的清单里。
    """
    print("\n[10] 旧稿删干净了")

    旧名 = "v-people-architecture-v1.0.md"
    还在 = sorted(
        p.relative_to(root).as_posix()
        for p in root.rglob(旧名)
        if ".git" not in p.parts and "target" not in p.parts
    )
    rep.check(
        not 还在,
        "旧稿: 文件真的不在仓库里",
        f"还在：{还在}——它整体作废了，留着就有人照着过期结论干活",
    )

    链接式 = re.compile(r"\]\(([^)]*)\)")
    断链 = []
    for p in sorted(root.glob("*.md")) + sorted(root.glob("docs/**/*.md")):
        try:
            文本 = p.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for m in 链接式.finditer(文本):
            目标 = m.group(1)
            if not 目标 or 目标.startswith(("http://", "https://", "mailto:", "#")):
                continue
            if 旧名 in 目标.split("#")[0]:
                断链.append(f"{p.relative_to(root).as_posix()}: {目标}")
    rep.check(
        not 断链,
        "旧稿: 没有任何文档还链着它",
        f"{断链[:5]}——链过去是 404，按它找依据的人扑空",
    )


def check_sql_schema(root: Path, files: dict[str, str], rep: Report) -> None:
    """SQL schema 与 docs/kernel.md §6.1 的表清单必须逐名一致。"""
    print("\n[11] SQL schema 与 docs/kernel.md 表清单一致")
    migrations_dir = root / "migrations"
    if not migrations_dir.is_dir():
        rep.check(False, "migrations/ 目录存在")
        return

    sql_tables: set[str] = set()
    for sql_file in sorted(migrations_dir.glob("*.sql")):
        text = sql_file.read_text(encoding="utf-8")
        # 捕获任意标识符（含非 ASCII），避免用中文表名绕过检查。
        sql_tables |= set(
            re.findall(r"CREATE TABLE\s+(?:IF NOT EXISTS\s+)?([^\s(]+)", text, re.IGNORECASE)
        )

    kernel = files[KERNEL]
    section = section_body(kernel, "## 6.1 核心实体", "## 6.2 核心实体关系")
    doc_tables = set(re.findall(r"^\| ([a-z_]{4,}) \|", section, re.M))

    rep.check(
        len(sql_tables) == EXPECTED_TABLE_COUNT,
        f"SQL 建表数量 = {EXPECTED_TABLE_COUNT}",
        f"实际 {len(sql_tables)}: {sorted(sql_tables)}",
    )
    missing = doc_tables - sql_tables
    extra = sql_tables - doc_tables
    rep.check(
        not missing and not extra,
        "SQL 表清单与 docs/kernel.md §6.1 逐名一致",
        f"缺 {sorted(missing)}；多 {sorted(extra)}",
    )

    # 迁移文件中的版本号必须连续且从 1 开始。
    versions = sorted(
        int(m.group(1))
        for m in (
            re.match(r"^(\d+)_", f.name) for f in migrations_dir.glob("*.sql")
        )
        if m
    )
    rep.check(
        versions == list(range(1, len(versions) + 1)),
        "迁移版本号连续且从 1 开始",
        f"实际 {versions}",
    )

    # ---- 代码里写死的表数断言 ----
    #
    # **为什么守卫要管用例里的字面量**：加了表，用例里的 `assert_eq!(…,
    # 35, "业务表 35 张")` 就过期了。可这类断言大多在桌面壳的用例里，
    # 而本机编不过桌面壳（缺 glib-2.0 与 webkit2gtk-4.1）——
    # 本机跑 `cargo test` 看不见它们，只有 CI 上炸。
    # 守卫能在本机把这种事揪出来，就别等 CI。
    过期断言: list[str] = []
    for 源文件 in sorted(root.glob("crates/**/*.rs")) + sorted(
        root.glob("apps/desktop/src-tauri/**/*.rs")
    ):
        try:
            文本 = 源文件.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        相对 = 源文件.relative_to(root).as_posix()
        for 一条 in re.findall(r"assert_eq!\([^;]*?\);", 文本, re.S):
            if not any(词 in 一条 for 词 in ("张表", "table_count", "user_tables")):
                continue
            数字 = re.findall(r"[,(\s](\d+)[,\s]", 一条)
            for 数 in 数字:
                if int(数) != EXPECTED_TABLE_COUNT:
                    条目 = f"{相对}: {数}（应为 {EXPECTED_TABLE_COUNT}）"
                    if 条目 not in 过期断言:
                        过期断言.append(条目)
    rep.check(
        not 过期断言,
        f"代码里写死的表数断言 = {EXPECTED_TABLE_COUNT}",
        "；".join(过期断言[:8]),
    )


def check_multimodal_contract(files: dict[str, str], rep: Report) -> None:
    """P5 多模态契约：内容中间层的结构与身份资产的授权必须在文档里写清。

    这两条是 P5 新增的跨文档契约：实现按字段名走，文档也得有同一套说法。
    守卫用字面量守，不从代码里取——生产代码一改，守卫跟着改就永远是绿的。
    """
    print("\n[12] P5 多模态契约（内容中间层与身份资产）")
    kernel = files.get(KERNEL, "")

    ir_fields = ["ir_id", "title", "summary", "sections", "conclusion", "claims"]
    missing_ir = [f for f in ir_fields if f not in kernel]
    rep.check(
        not missing_ir,
        f"kernel: Content IR 结构字段齐全（{len(ir_fields)} 项）",
        f"缺 {missing_ir}",
    )
    rep.check(
        "## 2.10 Content IR 的引入时机" in kernel,
        "kernel: 有 Content IR 的引入时机一节",
    )
    rep.check(
        "## 2.11 声音与视觉身份资产" in kernel,
        "kernel: 有声音与视觉身份资产一节",
    )

    asset_fields = ["asset_id", "version", "checksum", "license"]
    missing_asset = [f for f in asset_fields if f not in kernel]
    rep.check(
        not missing_asset,
        f"kernel: 身份资产字段齐全（{len(asset_fields)} 项）",
        f"缺 {missing_asset}",
    )

    # 授权的三条拦截必须在文档里写明：这是 P5 的硬要求，不是实现细节。
    for phrase in ["已过期", "可用模态", "禁止范围"]:
        rep.check(
            phrase in kernel,
            f"kernel: 授权拦截写明「{phrase}」",
        )

    # IR 与身份资产都不新增表：表清单仍是 36 张，SQL 里也不该多出这两张表。
    for name in (KERNEL, SINGLE):
        text = files.get(name, "")
        rep.check(
            "content_irs" not in text and "expression_assets" not in text,
            f"{name}: 内容中间层与身份资产不新增表",
            "文档里出现了新表名",
        )


def check_multimodal_ui_contract(files: dict[str, str], rep: Report) -> None:
    """P5 界面契约：顶栏与作品抽屉的要素必须在 docs/ui.md 里写全。

    这两条是 P5 新增的界面契约：实现按 docs/ui.md 走，文档也得有同一套说法。
    守卫用字面量守，不从代码里取——生产代码一改，守卫跟着改就永远是绿的。
    """
    print("\n[13] P5 界面契约（顶栏与作品抽屉）")
    ui = files.get(UI, "")
    readme = files.get(README, "")

    # docs/ui.md §2.3 顶栏七项，缺一项界面上就少一处入口。
    topbar_items = [
        "当前页面名称",
        "页面描述或辅助信息",
        "当前实例状态",
        "全局设置入口",
        "作品抽屉入口",
        "备份入口",
        "帮助入口",
    ]
    missing_topbar = [item for item in topbar_items if item not in ui]
    rep.check(
        not missing_topbar,
        f"docs/ui.md: 顶栏要素齐全（{len(topbar_items)} 项）",
        f"缺 {missing_topbar}",
    )

    # 作品抽屉在 §5.6，不在 §5.5（§5.5 是错误状态）。
    rep.check(
        "## 5.6 作品抽屉" in ui,
        "docs/ui.md: 有作品抽屉一节",
    )
    rep.check(
        "作品抽屉入口**（见 §5.6）" in ui,
        "docs/ui.md: 顶栏的作品抽屉入口指向 §5.6",
        "交叉引用指错了地方",
    )

    # 抽屉的五项能力。
    drawer_items = [
        "按类型（文章 / 音频 / 图像 / 视频）和时间筛选",
        "点击作品进入预览：正文 / 播放 / 导出",
        "展开「溯源」面板",
        "关闭抽屉不丢失当前页面状态",
    ]
    missing_drawer = [item for item in drawer_items if item not in ui]
    rep.check(
        not missing_drawer,
        f"docs/ui.md: 作品抽屉要素齐全（{len(drawer_items)} 项）",
        f"缺 {missing_drawer}",
    )

    # 创作工坊的「我的作品」要指到全局作品抽屉，且指向 §5.6 而不是 §5.5。
    rep.check(
        "点击进入全局作品抽屉（见 §5.6）" in ui,
        "docs/ui.md: 「我的作品」点击进入全局作品抽屉",
    )
    rep.check(
        "§5.5" not in ui,
        "docs/ui.md: 没有指向 §5.5 的引用",
        "§5.5 是错误状态，作品抽屉在 §5.6",
    )

    # README 得说清多模态表达做到哪儿了——但**不按里程碑记账**：
    # README 的组织方式是能力域，状态放在一张表里。
    rep.check(
        "## 多模态表达" in readme,
        "README: 有多模态表达一节",
    )
    行 = 状态行(readme, "多模态表达")
    rep.check(
        行 is not None and "已实现" in 行,
        "README: 状态表里多模态表达标成已实现",
        "README 是现状的权威描述——多模态做没做，这里得说清",
    )


def check_capability_wiring_contract(files: dict[str, str], rep: Report) -> None:
    """能力接线契约：设置页的模块与三张配置表必须在文档里写齐。

    这一组是 P6 前置补上的：配置表早就建了，文档里也得说清
    「配的是什么、管到哪儿去」。
    """
    print("\n[14] 能力接线契约（配置、技能与记忆）")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")
    readme = files.get(README, "")

    # docs/ui.md §4.8 的配置模块，缺一块界面上就少一块。
    settings_modules = [
        "模型配置",
        "本地模型",
        "语音配置",
        "技能管理",
        "工具",
        "知识核验设置",
        # 这一块在界面上叫「隐私配置」（`SettingsPage.tsx` 的
        # `aria-label="隐私配置"`），原来写成「隐私设置」与界面对不上。
        "隐私配置",
        "数据管理",
    ]
    # 认标题而不是认词：docs/ui.md 别的章节也会提到「技能管理」，
    # 只认小节标题才是「设置页真的有这一块」。
    missing = [name for name in settings_modules if f"### {name}" not in ui]
    rep.check(
        not missing,
        f"docs/ui.md: 设置页配置模块齐全（{len(settings_modules)} 项）",
        f"缺 {missing}",
    )

    # 三张配置表在 kernel 的表清单里。
    for table in ["provider_configs", "model_profiles", "capability_configs"]:
        rep.check(
            table in kernel,
            f"kernel: 表清单里有 {table}",
        )

    # 密钥不落库：这条是硬要求，文档里也得写明。
    rep.check(
        "密钥需安全存储" in kernel or "密钥" in kernel,
        "kernel: 写明密钥要安全存储",
    )

    # README 得说清接线做到哪儿了。
    rep.check(
        "## 能力接线" in readme,
        "README: 有能力接线章节",
    )
    行 = 状态行(readme, "能力接线")
    rep.check(
        行 is not None and "已实现" in 行,
        "README: 状态表里能力接线标成已实现",
        "接线做没做，README 得说清",
    )


def check_execution_options_contract(files: dict[str, str], rep: Report) -> None:
    """执行上下文契约：用户能调的四项与它们的口径必须在文档里写齐。

    依据 `docs/ui.md` §4.6.3：用户必须能看见并调整执行上下文。
    """
    print("\n[15] 执行上下文契约（用户可调的执行上下文）")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")
    readme = files.get(README, "")

    # 四个选项名要在 kernel 里写全。
    for name in [
        "persona_release_id",
        "knowledge_scope",
        "memory_scope",
        "model_profile_id",
    ]:
        rep.check(
            name in kernel,
            f"kernel: 执行上下文里有 {name}",
        )

    # 三条口径。
    for phrase in ["没选范围就是什么都不限", "选项跟着任务走", "模型档案必须属于实际在跑的那个供应方"]:
        rep.check(
            phrase in kernel,
            f"kernel: 执行上下文写明「{phrase}」",
        )

    # 界面侧的要求。
    rep.check(
        "用户必须能看见并调整执行上下文" in ui,
        "docs/ui.md: 要求用户能看见并调整执行上下文",
    )
    rep.check(
        "## 7.4 执行上下文的可选部分" in kernel,
        "kernel: 有执行上下文的可选部分一节",
    )
    rep.check(
        "执行上下文" in readme,
        "README: 写了执行上下文这件事",
    )


def check_home_contract(files: dict[str, str], rep: Report) -> None:
    """首页契约：工作台要展示的五样必须在 docs/ui.md 里写全。

    依据 `docs/ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
    最近活动与常用功能入口。
    """
    print("\n[16] 首页契约（工作台要展示什么）")
    ui = files.get(UI, "")
    readme = files.get(README, "")

    for phrase in [
        "展示数字人身份",
        "展示数字人运行状态",
        "展示关键数据",
        "展示最近活动",
        "提供常用功能入口",
    ]:
        rep.check(
            phrase in ui,
            f"docs/ui.md: 首页要求里有「{phrase}」",
        )

    rep.check(
        "# 4.1 主界面 Main" in ui,
        "docs/ui.md: 有主界面一节",
    )
    rep.check(
        "主界面工作台" in readme,
        "README: 写了主界面工作台",
    )


def check_p6_contract(files: dict[str, str], rep: Report) -> None:
    """P6 契约：产品化那几件东西要在 kernel 与手册里写全。

    依据 `docs/kernel.md` §13.7 与 `docs/v-people-single-machine-architecture-v1.2.md` §12。
    """
    print("\n[17] P6 契约（产品化的交付清单）")
    kernel = files.get(KERNEL, "")
    readme = files.get(README, "")

    for phrase in ["安装包签名", "备份恢复", "日志和诊断", "升级机制"]:
        rep.check(
            phrase in kernel,
            f"kernel: P6 交付里有「{phrase}」",
        )

    # 手册是用户文档：备份与诊断要在里面说得清怎么用。
    rep.check(
        "备份与恢复" in readme,
        "README: 讲了备份与恢复",
    )
    rep.check(
        "诊断" in readme,
        "README: 讲了诊断",
    )


def check_m7_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """M7 契约：单实例与首次启动向导要在 SSOT 与用户文档里写全。

    依据 `docs/kernel.md` §13.7 的 P6 交付、`docs/v-people-single-machine-architecture-v1.2.md`
    §5.2（实例锁）与 §13（交付清单），以及裁定记录（过程记录区 `docs/superpowers/specs/`）G-08。

    这一组检查还要把**文档与代码**钉在一起：文档里写的锁文件名，
    必须就是代码里真的那个——不然用户按手册去删文件会删错。
    """
    print("\n[18] M7 契约（单实例与首次启动向导）")
    kernel = files.get(KERNEL, "")
    single = files.get(SINGLE, "")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    # **按章节判定，不按全文包含判定。**
    # 全文包含会被别处的同名词骗过去：kernel 里到处写着「单机单实例」，
    # 只在 §13.7 里删掉「单实例」三个字，全文检查照样是绿的——那是假绿。
    p6_body = section_body(kernel, "## 13.7 P6：产品化", "\n## ")
    for phrase in ["单实例", "首次启动向导"]:
        rep.check(
            phrase in p6_body,
            f"kernel: P6 交付里有「{phrase}」",
            "要写在 §13.7 里，别靠别处的同名词过关",
        )

    rep.check(
        "- [x] 首次启动向导和单实例初始化" in single,
        "V1.2: 交付清单勾上了首次启动向导与单实例初始化",
    )

    readme_body = section_body(readme, "## 单实例与首次启动向导", "\n## ")
    for phrase in ["实例锁", "首次启动向导", "instance.lock"]:
        rep.check(
            phrase in readme_body,
            f"README: 专节里讲了「{phrase}」",
            "要写在「单实例与首次启动向导」一节里",
        )

    for phrase in ["instance.lock", "首次启动向导"]:
        rep.check(phrase in guide, f"手册: 讲了「{phrase}」")

    # 文档里写的锁文件名要和代码里的一致。
    代码路径 = root / "crates" / "vp-storage" / "src" / "instance_lock.rs"
    if 代码路径.exists():
        代码 = 代码路径.read_text(encoding="utf-8")
        rep.check(
            '"instance.lock"' in 代码,
            "代码: 锁文件名就是 instance.lock",
            "文档里写的文件名要跟代码一致",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/instance_lock.rs")


def check_upgrade_contract(files: dict[str, str], rep: Report) -> None:
    """P6 升级契约：迁移失败要有恢复路径，恢复前要查 schema 兼容性。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §10.2 第 2 步与
    §10.3 的五条要求。V1.2 是这条要求的**出处**：它不能被悄悄删掉。
    """
    print("\n[19] P6 升级契约（迁移失败要有恢复路径）")
    kernel = files.get(KERNEL, "")
    single = files.get(SINGLE, "")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    p6_body = section_body(kernel, "## 13.7 P6：产品化", "\n## ")
    rep.check("升级机制" in p6_body, "kernel: P6 交付里有「升级机制」")
    rep.check(
        "恢复路径" in p6_body,
        "kernel: P6 交付里写了迁移失败的「恢复路径」",
    )

    for phrase in [
        "迁移失败时保留原数据库并提供恢复路径",
        "检查应用与数据库 schema 兼容性",
    ]:
        rep.check(
            phrase in single,
            f"V1.2: 保留了「{phrase}」",
            "这是要求的出处，删了就没人知道该做什么",
        )

    rep.check(
        "schema" in readme and "兼容" in readme,
        "README: 讲了 schema 兼容性检查",
    )
    rep.check("迁移失败" in guide, "手册: 讲了迁移失败怎么办")


def check_topbar_contract(files: dict[str, str], rep: Report) -> None:
    """顶栏入口契约：备份能点，帮助能点。

    顶栏的备份命令在 P6 就接上了（M6 的 `create_backup`），
    帮助入口后来也把随包分发的用户手册接上了。
    文档里如果还写着「顶栏「备份」入口 | 禁用」或说帮助是禁用态，
    那就是**假话**——守卫要挡住这种过时描述。
    """
    print("\n[20] 顶栏入口契约（备份能点，帮助也能点）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check("一键备份" in readme, "README: 讲了顶栏的一键备份")
    rep.check("一键备份" in guide, "手册: 讲了顶栏的一键备份")
    rep.check(
        "顶栏「备份」入口 | 禁用" not in guide,
        "手册: 不再说顶栏备份入口是禁用的",
        "命令早就接上了，不能还说它禁用",
    )
    rep.check(
        "顶栏「帮助」入口 | **已实现**" in guide,
        "手册: 写明顶栏帮助入口已经能用",
        "帮助入口能打开随包分发的用户手册，不能还说它是禁用态",
    )


def 内置技能目录(root: Path) -> tuple[str, str]:
    """读出内置技能目录所在的代码。

    内置技能目录是**业务规则**，按分层住在命令层
    （`crates/vp-application/src/commands/skill.rs`），不在桌面壳里。
    桌面壳只是转接——它不重新声明一遍技能，免得两处目录对不上。
    """
    路径 = root / "crates" / "vp-application" / "src" / "commands" / "skill.rs"
    if not 路径.exists():
        return "", ""
    return str(路径.relative_to(root)), 路径.read_text(encoding="utf-8")


def check_builtin_skills_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """内置技能契约：新实例开箱就有能跑的技能。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 清单第 10 项
    「Agent Runtime 与至少两个可用 Skill」。

    清单项、光文档与代码要对得上：文档说有内置技能，代码里就得真种。
    """
    print("\n[21] 内置技能契约（新实例开箱就有技能）")
    single = files.get(SINGLE, "")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check(
        "- [x] Agent Runtime 与至少两个可用 Skill" in single,
        "V1.2: 交付清单勾上了「Agent Runtime 与至少两个可用 Skill」",
    )
    rep.check("内置技能" in readme, "README: 讲了内置技能")
    rep.check("内置技能" in guide, "手册: 讲了内置技能")

    目录路径, 目录 = 内置技能目录(root)
    if 目录:
        rep.check(True, "代码: 存在 crates/vp-application/src/commands/skill.rs")
        rep.check("种下内置技能" in 目录, "代码: 命令层会种下内置技能")
        for 标识 in ["knowledge-qa", "tech-article"]:
            rep.check(
                f'"{标识}"' in 目录,
                f"代码: 有内置技能 {标识}",
                "清单说「至少两个」，代码里至少要有这两个",
            )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/skill.rs")

    # 桌面壳仍然要接上「种下内置技能」——启动时得有人真的把它叫起来。
    桌面路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "skill.rs"
    if 桌面路径.exists():
        桌面 = 桌面路径.read_text(encoding="utf-8")
        rep.check("种下内置技能" in 桌面, "代码: 桌面壳会种下内置技能")
        rep.check(
            "vp_application::commands::skill" in 桌面,
            "代码: 桌面壳的技能命令走命令层",
            "命令层是业务规则的住处，桌面壳不重写一遍",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/skill.rs")


def check_source_encoding(root: Path, rep: Report) -> None:
    """源码里不能有替换字符。

    文档守卫只查 .md；前端与脚本里的中文写坏了它看不见——
    而界面上那句「每一步都只讲一件事」写坏了，就是用户看见的乱码。

    Rust 侧有意的乱码样本（知识运行时拿它测乱码识别）不在此列：
    那些是测试数据，不是坏字符。
    """
    print("\n[22] 源码编码（前端与脚本不能有替换字符）")
    后缀 = (".ts", ".tsx", ".py", ".json", ".css")
    # `3rd/` 是引擎仓（aim / aid / aiv）的本地 checkout，不是本仓源码：
    # 别人的仓里有替换字符，不该让本仓的守卫变红——真要查，去引擎仓自己查。
    跳过目录 = {"node_modules", "target", "dist", ".git", "__pycache__", "3rd"}

    坏: list[str] = []
    for 目录, 子目录, 文件 in os.walk(root):
        子目录[:] = [名字 for 名字 in 子目录 if 名字 not in 跳过目录]
        for 名 in 文件:
            路径 = Path(目录) / 名
            if 路径.suffix not in 后缀:
                continue
            try:
                文本 = 路径.read_text(encoding="utf-8")
            except (UnicodeDecodeError, OSError):
                continue
            if "\ufffd" in 文本:
                坏.append(str(路径.relative_to(root)))

    rep.check(not 坏, "源码: 没有替换字符", f"{坏[:5]}")


# V1.0 交付清单 → 每项在代码里的标记。
#
# 清单不是许愿池：勾上的项，代码里必须找得到对应的东西。
# 全靠人记，迟早会记错——所以每项都挂一个代码标记，守卫逐条查。
交付清单: list[tuple[str, list[tuple[str, str]]]] = [
    ("Windows 桌面安装包（NSIS）", [
        (".github/workflows/ci.yml", "--bundles nsis"),
        (".github/workflows/ci.yml", "desktop-bundle-windows"),
    ]),
    ("Linux 桌面安装包（deb）", [
        (".github/workflows/ci.yml", "--bundles deb"),
        (".github/workflows/ci.yml", "desktop-bundle-linux"),
    ]),
    ("v-people 桌面应用源代码和可构建工程", [
        ("apps/desktop/src-tauri/Cargo.toml", 'name = "v-people-desktop"'),
        ("apps/desktop/src-tauri/tauri.conf.json", '"productName"'),
    ]),
    ("首次启动向导和单实例初始化", [
        ("crates/vp-storage/src/instance_lock.rs", "pub fn acquire"),
        ("apps/desktop/src-tauri/src/setup.rs", "get_setup_status"),
    ]),
    ("SQLite schema 与 migration", [
        ("migrations/001_initial.sql", "CREATE TABLE app_meta"),
        ("crates/vp-storage/src/sqlite/migrate.rs", "pub fn apply_migrations"),
    ]),
    ("本地文件资产管理模块", [
        ("crates/vp-storage/src/repository/identity_asset.rs", "FileIdentityAssetRepository"),
        ("apps/desktop/src-tauri/src/lib.rs", "studio::export_artifact"),
    ]),
    ("Persona 编辑、版本发布和回滚", [
        ("apps/desktop/src-tauri/src/lib.rs", "persona::publish_persona"),
        ("apps/desktop/src-tauri/src/lib.rs", "persona::rollback_persona"),
    ]),
    ("Chat 与本地会话历史", [
        ("apps/desktop/src-tauri/src/lib.rs", "chat::send_message"),
        ("apps/desktop/src-tauri/src/lib.rs", "chat::list_messages"),
    ]),
    ("文档导入、知识检索和来源展示", [
        ("apps/desktop/src-tauri/src/lib.rs", "knowledge::import_knowledge_file"),
        ("apps/desktop/src-tauri/src/lib.rs", "knowledge::search_knowledge"),
    ]),
    ("长期记忆查看、确认、修订和删除", [
        ("apps/desktop/src-tauri/src/lib.rs", "memory::confirm_memory"),
        ("apps/desktop/src-tauri/src/lib.rs", "memory::revise_memory"),
        ("apps/desktop/src-tauri/src/lib.rs", "memory::expire_memory"),
    ]),
    ("Agent Runtime 与至少两个可用 Skill", [
        ("apps/desktop/src-tauri/src/skill.rs", "种下内置技能"),
    ]),
    ("任务列表、进度、取消、重试和恢复", [
        ("apps/desktop/src-tauri/src/lib.rs", "task::cancel_task"),
        ("apps/desktop/src-tauri/src/lib.rs", "task::retry_task"),
        ("apps/desktop/src-tauri/src/lib.rs", "task::recover_tasks"),
    ]),
    ("Artifact 管理和 Provenance", [
        ("apps/desktop/src-tauri/src/lib.rs", "studio::get_artifact_provenance"),
        ("apps/desktop/src-tauri/src/lib.rs", "studio::list_artifacts"),
    ]),
    ("Feedback Event 与 Change Proposal", [
        ("apps/desktop/src-tauri/src/lib.rs", "governance::record_governance_feedback"),
        ("apps/desktop/src-tauri/src/lib.rs", "governance::create_governance_proposal"),
    ]),
    ("基础评测和人工审批", [
        ("apps/desktop/src-tauri/src/lib.rs", "governance::submit_proposal_evaluation"),
        ("apps/desktop/src-tauri/src/lib.rs", "governance::approve_governance_proposal"),
    ]),
    ("Provider 配置和隐私控制", [
        ("apps/desktop/src-tauri/src/lib.rs", "settings::save_provider_config"),
        ("apps/desktop/src-tauri/src/lib.rs", "settings::set_capability_switch"),
    ]),
    ("完整备份、恢复和迁移", [
        ("crates/vp-storage/src/backup.rs", "pub fn stage_restore"),
        ("crates/vp-storage/src/sqlite/migrate.rs", "pub fn apply_migrations"),
    ]),
    ("自动化测试、安装说明和用户手册", [
        ("docs/ui-debugging-guide.md", "环境准备"),
        ("apps/desktop/package.json", '"test"'),
    ]),
]


def 读文件(路径: Path) -> str | None:
    """读一个文本文件；读不了就返回 None。"""
    try:
        return 路径.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def 验收行(readme: str, 项: str) -> str | None:
    """找 README 验收表里某一项那一行。"""
    for 行 in readme.split("\n"):
        if 行.startswith(f"| {项} |"):
            return 行
    return None


def 状态行(readme: str, 域: str) -> str | None:
    """找 README「能力与实现状态」那一节里某个能力域的行。

    **为什么要按节找，不按全文找**：验收表里也有 `| 名字 |` 开头的行，
    全文找会把验收表那一行当成状态行——两表说的不是一回事，
    一个说「这件交付交没交」，一个说「这个能力域做到哪儿了」。
    """
    if "### 能力与实现状态" not in readme:
        return None
    节 = readme.split("### 能力与实现状态", 1)[1]
    节 = re.split(r"\n#+ ", 节)[0]
    for 行 in 节.split("\n"):
        if 行.startswith(f"| {域} |"):
            return 行
    return None


def check_v1_delivery_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """V1.0 交付清单：勾上的每一项，代码里都要真有实现。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的清单。
    两头都要查：

    - 勾上了 → 代码里必须有对应的东西，README 验收表里也要有这一行
    - 没勾 → README 验收表里必须写明欠什么，不许悄悄漏掉
    """
    print("\n[23] V1.0 交付清单（勾上的项代码里要有实现）")
    single = files.get(SINGLE, "")
    readme = files.get(README, "")

    for 项, 标记 in 交付清单:
        已勾 = f"- [x] {项}" in single
        行 = 验收行(readme, 项)

        if 行 is None:
            rep.check(False, f"README: 验收表里有「{项}」这一行")
            continue

        if 已勾:
            rep.check("未完成" not in 行, f"README: 「{项}」标成已完成")
            for 路径, 片段 in 标记:
                内容 = 读文件(root / 路径)
                rep.check(
                    内容 is not None and 片段 in 内容,
                    f"代码: 「{项}」有 {片段}（{路径}）",
                    "清单勾上了，代码里却找不到",
                )
        else:
            rep.check("未完成" in 行, f"README: 「{项}」写明未完成")


def check_real_provider_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """真实供应方与向量检索：代码里真做了，文档里也写清了。

    依据 `docs/kernel.md` §2.7.6 的第二阶段（Embedding、向量检索、混合检索）
    与 §13.3 的模型供应方能力。

    两头都要查：代码里得有适配器与向量仓储，文档里得写清楚怎么接、
    以及本机默认的嵌入**不是语义向量**——不写清楚就成了夸大。
    """
    print("\n[24] 真实供应方与向量检索（代码里有、文档里写着）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    for phrase in ["MINIMAX_API_KEY", "RRF", "词袋"]:
        rep.check(phrase in readme, f"README: 写了「{phrase}」")
    rep.check(
        "MINIMAX_EMBEDDING_BASE_URL" in guide,
        "手册: 写了嵌入端点怎么接",
    )
    rep.check(
        "minimax_live" in guide,
        "手册: 写了怎么查连通性",
    )

    # 代码里真的要有这两个适配器。
    供应商 = root / "crates" / "vp-provider" / "src" / "minimax.rs"
    if 供应商.exists():
        内容 = 供应商.read_text(encoding="utf-8")
        rep.check(
            "pub struct MiniMaxProvider" in 内容,
            "代码: 有 MiniMax 对话适配器",
        )
        rep.check("/messages" in 内容, "代码: 对话走 Anthropic 形状的 /messages")
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/minimax.rs")

    嵌入 = root / "crates" / "vp-provider" / "src" / "embedding.rs"
    if 嵌入.exists():
        内容 = 嵌入.read_text(encoding="utf-8")
        rep.check(
            "pub struct MiniMaxEmbedding" in 内容,
            "代码: 有 MiniMax 嵌入适配器",
        )
        rep.check(
            "pub struct LocalEmbedding" in 内容,
            "代码: 有本机确定性嵌入兜底",
        )
        rep.check("texts" in 内容, "代码: 嵌入请求用 MiniMax 的 texts 形状")
        rep.check(
            "Option<Vec<Vec<f32>>>" in 内容,
            "代码: 嵌入出错时 vectors 为 null 也读得出来",
            "平台报错时 vectors 是 null，解析先失败就把原因盖住了",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/embedding.rs")

    # 向量仓储与混合检索。
    向量仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "embedding.rs"
    if 向量仓储.exists():
        内容 = 向量仓储.read_text(encoding="utf-8")
        rep.check(
            "fn search_by_vector" in 内容,
            "代码: 存储层能按向量检索",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/embedding.rs")

    # 应用层的知识检索必须走共用的混合检索。融合本身在 retrieval.rs 里，
    # knowledge.rs 委托过去——查它有没有委托，比查函数在哪更贴近契约。
    知识服务 = root / "crates" / "vp-application" / "src" / "services" / "knowledge.rs"
    if 知识服务.exists():
        内容 = 知识服务.read_text(encoding="utf-8")
        rep.check(
            "retrieval::混合检索" in 内容,
            "代码: 知识检索走共用的混合检索",
            "绕开混合检索就等于只用关键词那路",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/knowledge.rs")


def check_platform_provider_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """开放平台那一面：OpenAI 形状接上了，文档也写清了怎么接。

    MiniMax 有两个入口，形状不一样（`/chat/completions` 与 `/messages`）。
    形状选错会 404，所以代码里两种都要有，文档里也要说清哪个是哪个。
    """
    print("\n[25] 开放平台供应方（两种形状都在、文档说清怎么接）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    for phrase in ["开放平台", "OpenAI 形状", "MINIMAX_API_SHAPE"]:
        rep.check(phrase in readme, f"README: 写了「{phrase}」")
    rep.check(
        "api.minimax.io/v1" in guide,
        "手册: 写了开放平台的端点",
    )
    rep.check(
        "chat/completions" in guide and "/messages" in guide,
        "手册: 两种形状的路径都写了",
    )

    代码路径 = root / "crates" / "vp-provider" / "src" / "minimax.rs"
    if 代码路径.exists():
        内容 = 代码路径.read_text(encoding="utf-8")
        rep.check("pub enum 协议形状" in 内容, "代码: 供应方支持两种协议形状")
        rep.check(
            "协议形状::OpenAi" in 内容 and "协议形状::Anthropic" in 内容,
            "代码: 两种形状都实现了",
        )
        rep.check(
            "/chat/completions" in 内容,
            "代码: OpenAI 形状打 chat/completions",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/minimax.rs")

    # 壳里要真的按端点选形状。
    壳 = root / "apps" / "desktop" / "src-tauri" / "src" / "provider.rs"
    if 壳.exists():
        内容 = 壳.read_text(encoding="utf-8")
        rep.check("选形状" in 内容, "代码: 壳按端点选协议形状")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/provider.rs")


def check_credentials_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """凭据文件：桌面用户配一次就长期用，文件不进备份。

    两条硬要求：
    - 文档要写清文件在哪、格式长什么样、权限要 600
    - 文件**不能**放在实例目录里——备份会拷走实例的 `config/` 子目录，
      密钥不能跟着备份走
    """
    print("\n[26] 凭据文件（桌面用户配一次就长期用）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    for phrase in ["credentials.toml", "chmod 600"]:
        rep.check(phrase in guide, f"手册: 写了「{phrase}」")
    rep.check("凭据文件" in readme, "README: 讲了凭据文件")

    代码路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "credentials.rs"
    if 代码路径.exists():
        内容 = 代码路径.read_text(encoding="utf-8")
        rep.check(
            "pub api_key: Option<String>" in 内容,
            "代码: 凭据文件能读出 api_key",
        )
        rep.check("toml" in 内容, "代码: 凭据文件是 TOML")
        rep.check(
            "app_data_dir" not in 内容,
            "代码: 凭据文件不在实例目录里",
            "实例的 config/ 会被备份拷走，密钥不能跟着走",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/credentials.rs")


def check_provider_site_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """站点与 key 要对上：国内站与国际站的 key 不通用。

    两条实测结论写进文档，别让下一个人拿国内站的 key 打国际站、
    然后以为 key 坏了：

    - `invalid api key (2049)` → 站点错了（不是 key 坏了）
    - `insufficient_balance` → key 是好的，余额不足

    另加一条：活体验证工具必须与应用走同一条解析路（读凭据文件）。
    """
    print("\n[27] 站点与凭据（key 与站点要对上）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    for 站点 in ["api.minimaxi.com", "api.minimax.io"]:
        rep.check(站点 in readme, f"README: 写了「{站点}」")
    rep.check("invalid api key" in guide, "手册: 写了站点不对时的报错")
    rep.check("insufficient_balance" in guide, "手册: 写了余额不足时的报错")
    rep.check(
        "cargo run -p v-people-desktop --example minimax_live" in guide,
        "手册: 写了活体验证怎么跑",
    )

    # 活体验证工具在桌面壳里（它要读凭据文件）。
    工具 = root / "apps" / "desktop" / "src-tauri" / "examples" / "minimax_live.rs"
    if 工具.exists():
        内容 = 工具.read_text(encoding="utf-8")
        rep.check("读凭据" in 内容, "代码: 活体验证工具读凭据文件")
        rep.check(
            "解析供应方参数" in 内容,
            "代码: 活体验证与应用走同一条解析路",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/examples/minimax_live.rs")

    # 测试夹具必须强制用本地 mock：供应方的选择会读开发者本机的凭据文件，
    # 不覆盖的话测试会真去调远程接口——余额不足就红，余额够就飘。
    夹具 = root / "apps" / "desktop" / "src-tauri" / "tests" / "common" / "mod.rs"
    if 夹具.exists():
        内容 = 夹具.read_text(encoding="utf-8")
        rep.check("MockProvider" in 内容, "代码: 测试夹具用本地 mock")
        rep.check(
            "text_provider" in 内容,
            "代码: 测试夹具覆盖了选出来的供应方",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/tests/common/mod.rs")


def check_diagnostic_bundle_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """诊断包契约：§9.2 的那份账——脱敏、可选日志、壳真的注册了命令。

    盯四件事：
    - **包由用户显式生成，日志默认不带**——本机优先，不点头不往外多给。
    - **脱敏在装配层做完**：配置只带结构与开关，不带接口地址与密钥；
      域层类型自己就是担保（DiagnosticProvider 没有地址字段）。
    - **日志轮转口径对用户可见**：单文件上限与保留份数是常量，
      文档抄的是常量的值——常量改了这里就红，逼着文档一起改。
    - **壳与契约要把命令接通**：规范说了、命令没挂，等于没做。
    """
    print("\n[130] 诊断包契约（脱敏、可选日志、命令接通）")

    代码路径 = root / "crates" / "vp-storage" / "src" / "diagnostics.rs"
    if 代码路径.exists():
        内容 = 代码路径.read_text(encoding="utf-8")
        rep.check(
            "pub fn 导出诊断包" in 内容,
            "代码: 有导出诊断包（导出诊断包）",
        )
        rep.check(
            "pub fn 清空日志" in 内容,
            "代码: 有清空日志（清空日志）",
        )
        rep.check(
            "fn 最近任务摘要" in 内容,
            "代码: 有最近任务摘要——诊断包里给支持看的那份账",
        )
        rep.check(
            "fn 截断" in 内容,
            "代码: 任务错误截断——中间产物的长篇大论不进诊断包",
        )
        rep.check(
            "pub const 单文件上限: u64 = 5 * 1024 * 1024" in 内容,
            "代码: 日志单文件上限常量在（5 MB）",
            "文档抄的是这个值，常量改了文档要跟着改",
        )
        rep.check(
            "pub const 保留份数: usize = 30" in 内容,
            "代码: 日志保留份数常量在（30 份）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/diagnostics.rs")

    域路径 = root / "crates" / "vp-domain" / "src" / "instance.rs"
    if 域路径.exists():
        域内容 = 域路径.read_text(encoding="utf-8")
        rep.check(
            "pub struct DiagnosticProvider" in 域内容 and "不带地址与密钥" in 域内容,
            "域: 供应方摘要类型没有地址与密钥字段",
            "脱敏的担保在类型上：想带也带不进去",
        )
    else:
        rep.check(False, "域: 存在 crates/vp-domain/src/instance.rs")

    壳路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "diagnostics.rs"
    if 壳路径.exists():
        壳内容 = 壳路径.read_text(encoding="utf-8")
        rep.check(
            "pub fn export_diagnostics" in 壳内容,
            "壳: 注册了导出诊断包命令（export_diagnostics）",
        )
        rep.check(
            "pub fn clear_logs" in 壳内容,
            "壳: 注册了清空日志命令（clear_logs）",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/diagnostics.rs")

    登记路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 登记路径.exists():
        登记内容 = 登记路径.read_text(encoding="utf-8")
        rep.check(
            "diagnostics::export_diagnostics" in 登记内容,
            "壳: 导出诊断包命令登记进调用清单",
        )
        rep.check(
            "diagnostics::clear_logs" in 登记内容,
            "壳: 清空日志命令登记进调用清单",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/lib.rs")

    契约路径 = root / "apps" / "desktop" / "contract" / "diagnostics.json"
    if 契约路径.exists():
        契约 = 契约路径.read_text(encoding="utf-8")
        rep.check(
            '"exportDiagnostics"' in 契约 and '"clearLogs"' in 契约,
            "契约: 前端词汇表里有 exportDiagnostics / clearLogs",
        )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/diagnostics.json")

    界面 = files.get(UI, "")
    rep.check(
        "诊断包" in 界面 and "清空日志" in 界面,
        "规范: ui.md 写了诊断包与清空日志",
    )
    rep.check(
        "不带接口地址与密钥" in 界面,
        "规范: ui.md 写明诊断包不带接口地址与密钥",
        "脱敏口径不说清，用户不知道发出去的是什么",
    )
    rep.check(
        "5 MB" in 界面 and "30 份" in 界面,
        "规范: ui.md 写了日志轮转口径（单文件 5 MB、最多 30 份）",
    )

    手册路径 = root / "docs" / "user-guide.md"
    if 手册路径.exists():
        手册 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "诊断包" in 手册 and "排除" in 手册,
            "手册: 写了诊断包怎么生成、带什么、排除什么",
        )
    else:
        rep.check(False, "手册: 存在 docs/user-guide.md")


def check_backup_package_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """备份包格式：SSOT §10.1 要求的 zip + 校验和，缺一不可。

    还要盯住恢复流程的六步里我们最容易漏的两步：
    恢复前**校验**、恢复后**检查引用完整性**。

    实例导出/导入（迁移）与备份是同一种包，这里一并盯住：
    作品目录要进包（不带作品的迁移只是半个实例）、外来包的
    条目名要核（包从别的机器来，路径不可信）、壳要真的注册了
    导出/导入两个命令——规范说了、代码没挂，等于没做。
    """
    print("\n[28] 备份包格式与恢复校验")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    for 词 in ["checksums.sha256", "manifest.json"]:
        rep.check(词 in guide, f"手册: 写了「{词}」")
    rep.check(
        "vpeople-backup.zip" in guide,
        "手册: 写了备份包的结构（vpeople-backup.zip）",
    )
    rep.check("校验和" in readme or "zip" in readme, "README: 说了备份包的格式")

    代码路径 = root / "crates" / "vp-storage" / "src" / "backup.rs"
    if 代码路径.exists():
        内容 = 代码路径.read_text(encoding="utf-8")
        rep.check(
            'const 校验和路径: &str = "checksums.sha256"' in 内容,
            "代码: 备份包里写校验和清单",
        )
        rep.check(
            "fn 核对校验和" in 内容,
            "代码: 恢复前核对校验和",
        )
        rep.check(
            "fn 检查文件引用完整性" in 内容,
            "代码: 恢复后检查产物引用的文件",
        )
        rep.check(
            'const 作品前缀: &str = "works/"' in 内容,
            "代码: 作品目录（works/）进备份包——不带作品的迁移只是半个实例",
        )
        rep.check(
            "fn export_instance" in 内容,
            "代码: 有导出实例（export_instance）",
        )
        rep.check(
            "fn import_package" in 内容,
            "代码: 有导入实例包（import_package）",
        )
        rep.check(
            "fn 检查条目名" in 内容,
            "代码: 摊包前核条目名——外来包的路径不可信",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/backup.rs")

    壳路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "backup.rs"
    if 壳路径.exists():
        壳内容 = 壳路径.read_text(encoding="utf-8")
        rep.check(
            "pub fn export_instance" in 壳内容,
            "壳: 注册了导出实例命令（export_instance）",
        )
        rep.check(
            "pub fn import_instance" in 壳内容,
            "壳: 注册了导入实例包命令（import_instance）",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/backup.rs")

    登记路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 登记路径.exists():
        登记内容 = 登记路径.read_text(encoding="utf-8")
        rep.check(
            "backup::export_instance" in 登记内容,
            "壳: 导出实例命令登记进调用清单",
        )
        rep.check(
            "backup::import_instance" in 登记内容,
            "壳: 导入实例包命令登记进调用清单",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/lib.rs")

    契约路径 = root / "apps" / "desktop" / "contract" / "backup.json"
    if 契约路径.exists():
        契约 = 契约路径.read_text(encoding="utf-8")
        rep.check(
            '"exportInstance"' in 契约 and '"importInstance"' in 契约,
            "契约: 前端词汇表里有 exportInstance / importInstance",
        )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/backup.json")

    界面 = files.get(UI, "")
    rep.check(
        "导出实例" in 界面 and "导入实例包" in 界面,
        "规范: ui.md 写了导出实例与导入实例包",
    )
    # 欠债清单不在文档清单里：直接读盘。走 files 的话它永远是空串，
    # 这条判据就静默全绿了。
    欠债路径 = root / "docs" / "ui-debt.md"
    欠债 = 欠债路径.read_text(encoding="utf-8") if 欠债路径.exists() else ""
    rep.check(
        "UI-D19" not in 欠债 and "UI-D20" not in 欠债,
        "欠债: UI-D19/D20（导出/迁移实例）已还清",
        "欠债清单里还挂着，说明实现和清单对不上",
    )
    手册相对 = "docs/user-guide.md"
    手册路径 = root / 手册相对
    if 手册路径.exists():
        手册 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "导出实例" in 手册 and "迁移到另一台机器" in 手册,
            "手册: 写了导出实例与迁移路径",
        )
    else:
        rep.check(False, f"手册: 存在 {手册相对}")


def check_ops_hygiene_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """运维卫生：日志会轮转，实例目录只有本人能访问。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §11（目录权限）
    与 §12（本地结构化日志 + 日志轮转）。
    """
    print("\n[29] 运维卫生（日志轮转与目录权限）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check("日志会轮转" in readme, "README: 说了日志会轮转")
    rep.check("700" in readme, "README: 说了目录权限")
    rep.check("日志会轮转" in guide, "手册: 说了日志会轮转")
    rep.check("700" in guide, "手册: 说了目录权限")

    日志 = root / "crates" / "vp-storage" / "src" / "diagnostics.rs"
    if 日志.exists():
        内容 = 日志.read_text(encoding="utf-8")
        rep.check("pub const 单文件上限" in 内容, "代码: 日志有单文件大小上限")
        rep.check("pub const 保留份数" in 内容, "代码: 日志有保留份数上限")
        rep.check("fn 轮转" in 内容, "代码: 日志会轮转")
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/diagnostics.rs")

    初始化 = root / "crates" / "vp-storage" / "src" / "bootstrap.rs"
    if 初始化.exists():
        内容 = 初始化.read_text(encoding="utf-8")
        rep.check("fn 收紧权限" in 内容, "代码: 实例目录会收紧权限")
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/bootstrap.rs")


def check_keychain_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """密钥放钥匙串里：§11 的首选方案。

    钥匙串比普通文件稳妥——密钥不落在别人能读的文件里。
    """
    print("\n[30] 密钥存钥匙串（§11 的首选方案）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check("keychain:" in readme, "README: 写了钥匙串引用")
    rep.check("security add-generic-password" in guide, "手册: 写了怎么把密钥存进钥匙串")
    rep.check("keychain:minimax" in guide, "手册: 写了引用怎么写")

    代码路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "provider.rs"
    if 代码路径.exists():
        内容 = 代码路径.read_text(encoding="utf-8")
        rep.check("fn 钥匙串密钥" in 内容, "代码: 能从钥匙串读密钥")
        rep.check(
            "find-generic-password" in 内容,
            "代码: 用 security 命令行读钥匙串",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/provider.rs")


def check_vector_retrieval_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """向量检索：两路口径一致、对话里也生效、模型名与维度是实测出来的。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §2.7.6 第二阶段
    （Embedding、向量检索、混合检索）。
    """
    print("\n[31] 向量检索（两路口径一致、对话里也生效）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check("embo-01" in guide, "手册: 写了嵌入模型名 embo-01")
    rep.check("1536" in guide, "手册: 写了嵌入维度 1536")
    rep.check("embo-01" in readme, "README: 写了嵌入模型名")
    rep.check(
        "对话与创作里的检索也走向量" in readme,
        "README: 说了对话里也走向量那路",
    )

    检索 = root / "crates" / "vp-application" / "src" / "services" / "retrieval.rs"
    if 检索.exists():
        内容 = 检索.read_text(encoding="utf-8")
        rep.check("pub fn 混合检索" in 内容, "代码: 有共用的混合检索")
        rep.check("fn 融合(" in 内容, "代码: 应用层把两路结果融合")
        rep.check("RRF" in 内容 or "常数" in 内容, "代码: 用了 RRF 融合")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/retrieval.rs")

    # 对话里的检索工具必须走混合检索，不能直接查仓储。
    工具 = root / "crates" / "vp-application" / "src" / "services" / "tools.rs"
    if 工具.exists():
        内容 = 工具.read_text(encoding="utf-8")
        rep.check(
            "混合检索" in 内容,
            "代码: 对话里的知识检索走混合检索",
            "直接查仓储就绕过了向量那路",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tools.rs")

    # 向量那路要带过滤条件：两路口径必须一样。
    仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "embedding.rs"
    if 仓储.exists():
        内容 = 仓储.read_text(encoding="utf-8")
        rep.check(
            "knowledge_types" in 内容,
            "代码: 向量检索也按知识分类过滤",
        )
        rep.check(
            "verification_status" in 内容,
            "代码: 向量检索也按核验状态过滤",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/embedding.rs")


def check_rerank_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """重排：接进检索了、默认不开、坏了不致命。

    依据 `docs/kernel.md` §2.7.6 第二阶段的最后一项（Rerank）。

    盯三件事：
    - **MiniMax 没有重排端点**：文档得说清用的是对话模型，不能让人
      以为有个专门的精排接口
    - **默认不开**：重排要调模型，每次检索多一次调用
    - **坏了不致命**：重排器报错就退回融合后的顺序
    """
    print("\n[32] 重排（接进检索了、默认不开、坏了不致命）")
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")

    rep.check("MINIMAX_RERANK" in readme, "README: 写了怎么开重排")
    rep.check("MINIMAX_RERANK" in guide, "手册: 写了怎么开重排")
    rep.check(
        "没有重排端点" in guide,
        "手册: 说了 MiniMax 没有重排端点",
        "不说清楚就让人以为有个专门的精排接口",
    )

    # 适配器：接口 + 两个实现（远程与本机）。
    重排 = root / "crates" / "vp-provider" / "src" / "rerank.rs"
    if 重排.exists():
        内容 = 重排.read_text(encoding="utf-8")
        rep.check("pub trait RerankAdapter" in 内容, "代码: 有重排适配器接口")
        rep.check("pub struct MiniMaxRerank" in 内容, "代码: 有用对话模型重排的实现")
        rep.check("pub struct LocalRerank" in 内容, "代码: 有本机确定性重排的实现")
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/rerank.rs")

    # 应用层：召回池 + 重排 + 坏了不致命。
    检索 = root / "crates" / "vp-application" / "src" / "services" / "retrieval.rs"
    if 检索.exists():
        内容 = 检索.read_text(encoding="utf-8")
        rep.check("fn 重排(" in 内容, "代码: 应用层有重排这一步")
        rep.check("fn 召回池(" in 内容, "代码: 召回池比返回条数大")
        rep.check(
            "Err(_) => return 命中" in 内容,
            "代码: 重排坏了就退回原来的顺序",
            "精排失败不该把检索带坏",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/retrieval.rs")

    # 桌面壳：重排有开关，默认不选。
    壳 = root / "apps" / "desktop" / "src-tauri" / "src" / "provider.rs"
    if 壳.exists():
        内容 = 壳.read_text(encoding="utf-8")
        rep.check("pub fn 选重排器(" in 内容, "代码: 桌面壳会选重排器")
        rep.check("重排开关变量" in 内容, "代码: 重排有开关")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/provider.rs")


def check_setup_persona_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """首装路径：向导要能建人格并发布——否则第一次对话进不去。

    对话要先有生效的人格版本（`PersonaRuntime::load_active` 没有就报
    「还没有生效的人格版本」），而人格页是后来才有的页面。首装时没人
    把人格建出来，第一次对话就是个死锁。
    """
    print("\n[33] 首装路径（向导建人格并发布）")
    ui = files.get(UI, "")

    向导 = root / "apps" / "desktop" / "src" / "components" / "setup" / "SetupWizard.tsx"
    if 向导.exists():
        内容 = 向导.read_text(encoding="utf-8")
        rep.check("savePersonaDraft" in 内容, "代码: 向导会存人格草稿")
        rep.check("publishPersona" in 内容, "代码: 向导会发布人格版本")
        rep.check(
            "personaFields" in 内容,
            "代码: 向导的字段规格取自 personaFields",
            "另写一套标签必然与人格页那套漂移",
        )
    else:
        rep.check(False, "代码: 存在 SetupWizard.tsx")

    rep.check("## 4.9 首次启动向导" in ui, "docs/ui.md: 有首次启动向导一节")
    rep.check("发布人格版本" in ui, "docs/ui.md: 写了向导要发布人格版本")


def check_main_screen_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """主界面：枢纽、唯一输入框、详情页仍可编辑。

    依据 `docs/ui.md` §2.1–§2.3 与
    `docs/superpowers/specs/2026-11-30-ui-stage-a-prime-landing.md`。

    盯三件事：

    - **主界面是枢纽**：技能与历史在左栏，详情在右栏，中间是对话流
    - **唯一输入框**：全局只有一个输入口。两处各写一个就变成两个入口，
      用户又得判断该去哪说话
    - **详情页仍可编辑**：主界面解决「该去哪一页」，不代替「怎么改数据」
    """
    print("\n[34] 主界面（枢纽、唯一输入框、详情页仍可编辑）")
    ui = files.get(UI, "")

    rep.check("1 个主界面" in ui, "docs/ui.md: 写明了主界面")
    rep.check("6 个详情页" in ui, "docs/ui.md: 写明了详情页")

    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check('aria-label="左栏"' in 内容, "代码: 主界面有左栏")
        rep.check('aria-label="详情面板"' in 内容, "代码: 主界面有详情面板")
        rep.check("GlobalInput" in 内容, "代码: 主界面用的是全局唯一输入框")
        rep.check("去编辑" in 内容, "代码: 详情面板每一项都有「去编辑」")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    # 主界面的区域数：超过 5 个就又摊开了。
    布局 = root / "apps" / "desktop" / "src" / "app" / "pageLayouts.ts"
    if 布局.exists():
        内容 = 布局.read_text(encoding="utf-8")
        匹配 = re.search(r"pageId: 'main',.*?regions: \[([^\]]*)\]", 内容, re.S)
        区域数 = len(re.findall(r"'[^']+'", 匹配.group(1))) if 匹配 else 99
        rep.check(
            区域数 <= 5,
            f"代码: 主界面区域数不超过 5（实际 {区域数}）",
            "区域一多就又摊开了",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/app/pageLayouts.ts")

    # 唯一输入框：这个组件里只能有一个输入控件。
    输入框 = root / "apps" / "desktop" / "src" / "components" / "layout" / "GlobalInput.tsx"
    if 输入框.exists():
        内容 = 输入框.read_text(encoding="utf-8")
        rep.check(
            内容.count("<textarea") == 1,
            "代码: 全局输入框只有一个输入控件",
            "两处各写一个就变成两个入口",
        )
    else:
        rep.check(False, "代码: 存在 GlobalInput.tsx")

    # 详情页仍可编辑——主界面不代替「怎么改数据」。
    人格页 = root / "apps" / "desktop" / "src" / "pages" / "persona" / "PersonaPage.tsx"
    if 人格页.exists():
        内容 = 人格页.read_text(encoding="utf-8")
        rep.check(
            "<input" in 内容 or "<textarea" in 内容,
            "代码: 人格详情页仍可编辑",
            "详情页退成只读就等于砍掉了精确编辑",
        )
    else:
        rep.check(False, "代码: 存在 PersonaPage.tsx")


def check_skill_precipitation_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """沉淀链路：任务做完 → 技能提案 → 审批 → 技能版本。

    依据 `docs/kernel.md` §4.6 与 `docs/ui.md` §4.1.3、§4.7.4.1。

    盯三件事：

    - **步骤要记工具与模板**：记了工具才推得出工作流，记了模板才不会
      把这次的话固化成技能（那技能就只会做那一次的事）
    - **发布走技能那条路**：人格那套评测集测的是人格四资产，
      对工作流没有意义
    - **不自动入库**：沉淀是提案，要人批准
    """
    print("\n[35] 沉淀链路（任务 → 技能提案 → 审批 → 技能版本）")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")

    # 步骤要记工具与输入模板。
    步骤 = root / "crates" / "vp-domain" / "src" / "task" / "step.rs"
    if 步骤.exists():
        内容 = 步骤.read_text(encoding="utf-8")
        rep.check("pub tool: Option<String>" in 内容, "代码: 步骤记下调了哪个工具")
        rep.check(
            "pub input_template: Option<String>" in 内容,
            "代码: 步骤记下输入模板",
            "只记实际输入，沉淀出来的技能就只会做那一次的事",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/step.rs")

    迁移 = root / "migrations" / "004_task_step_tool.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        rep.check("ADD COLUMN tool" in 内容, "代码: 迁移给步骤加了 tool 列")
        rep.check(
            "ADD COLUMN input_template" in 内容,
            "代码: 迁移给步骤加了 input_template 列",
        )
    else:
        rep.check(False, "代码: 存在 migrations/004_task_step_tool.sql")

    # 应用层：提出与发布是两条不同的路。
    治理 = root / "crates" / "vp-application" / "src" / "services" / "governance.rs"
    if 治理.exists():
        内容 = 治理.read_text(encoding="utf-8")
        rep.check("pub fn 提出技能提案(" in 内容, "代码: 能从任务提出技能提案")
        rep.check("pub fn 发布技能提案(" in 内容, "代码: 技能提案有专门的发布路")
        rep.check("ReleaseKind::Skill" in 内容, "代码: 发布记录是 ReleaseKind::Skill")
        rep.check("WorkflowInvalid" in 内容, "代码: 工作流不合法就不许发布")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/governance.rs")

    # 工作流形状检查。
    工作流 = root / "crates" / "vp-governance-runtime" / "src" / "workflow.rs"
    if 工作流.exists():
        内容 = 工作流.read_text(encoding="utf-8")
        rep.check("pub fn 检查工作流" in 内容, "代码: 有工作流形状检查")
    else:
        rep.check(False, "代码: 存在 crates/vp-governance-runtime/src/workflow.rs")

    # 界面：主界面能发起，进化页能发布。
    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check("固化为技能" in 内容, "代码: 主界面有「固化为技能」入口")
        rep.check("proposeSkillFromTask" in 内容, "代码: 主界面调提出技能提案")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    进化页 = root / "apps" / "desktop" / "src" / "pages" / "evolution" / "EvolutionPage.tsx"
    if 进化页.exists():
        内容 = 进化页.read_text(encoding="utf-8")
        rep.check("publishSkillProposal" in 内容, "代码: 进化页按 scope 分派发布")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/evolution/EvolutionPage.tsx")

    # 文档：这条路径要写在规范里。
    rep.check("固化为技能" in ui, "docs/ui.md: 写了固化为技能")
    rep.check("scope = skill" in kernel, "docs/kernel.md: 写了技能提议这条路径")


def check_tool_catalog_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """内置工具目录：工作流里的工具得是真的存在。

    依据 `docs/kernel.md` §4.6 的技能发布检查。

    盯四件事：

    - **目录只有一处**：工具的名字取自目录，改名不会只改一半
    - **工作流检查会验工具存在**：调了个不存在的工具，不能发出去
    - **权限跟着工具走**：调了要写的工具，技能就是要写
    - **目录不会漂**：目录与实际注册的工具由一条测试守着
    """
    print("\n[36] 内置工具目录（工作流里的工具得存在）")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")

    目录 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 目录.exists():
        内容 = 目录.read_text(encoding="utf-8")
        rep.check("pub const 内置工具目录" in 内容, "代码: 有内置工具目录")
        rep.check("pub fn 查工具(" in 内容, "代码: 能查一个工具")
        rep.check(
            "pub const 知识检索工具名" in 内容 and "pub const 生成工具名" in 内容,
            "代码: 工具的名字在目录里各有一处",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    # 工具的实现要取目录里的名字，不能自己再写一遍。
    工具 = root / "crates" / "vp-application" / "src" / "services" / "tools.rs"
    if 工具.exists():
        内容 = 工具.read_text(encoding="utf-8")
        rep.check("知识检索工具名" in 内容, "代码: 检索工具用目录里的名字")
        rep.check("生成工具名" in 内容, "代码: 生成工具用目录里的名字")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tools.rs")

    # 工作流检查要验工具存在。
    工作流 = root / "crates" / "vp-governance-runtime" / "src" / "workflow.rs"
    if 工作流.exists():
        内容 = 工作流.read_text(encoding="utf-8")
        rep.check("已知工具" in 内容, "代码: 工作流检查拿得到已知工具清单")
        rep.check("不存在" in 内容, "代码: 工具不存在会报出来")
    else:
        rep.check(False, "代码: 存在 crates/vp-governance-runtime/src/workflow.rs")

    # 权限跟着工具走。
    治理 = root / "crates" / "vp-application" / "src" / "services" / "governance.rs"
    if 治理.exists():
        内容 = 治理.read_text(encoding="utf-8")
        rep.check("fn 工具权限(" in 内容, "代码: 技能权限从工作流的工具推出来")
        rep.check("内置工具名()" in 内容, "代码: 发布时按目录认工具")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/governance.rs")

    # 目录不许漂。
    rep.check(
        (root / "crates" / "vp-application" / "tests" / "tool_catalog.rs").exists(),
        "代码: 有目录漂移测试守着",
    )

    rep.check("内置工具目录" in kernel, "docs/kernel.md: 写了内置工具目录")
    rep.check("调用的工具存在" in ui, "docs/ui.md: 写了发布要验工具存在")


def check_skill_detail_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """技能详情：左栏点一下，右栏就说得清这个技能的契约与版本历史。

    依据 `docs/ui.md` §4.1.3。

    盯三件事：

    - **左栏的技能得点**：不能只能看见名字
    - **详情说清契约**：输入、输出、权限、服务什么、走过哪些版本
    - **版本历史里看得见工作流**：这一步调了哪个工具
    """
    print("\n[37] 技能详情（左栏点得动，契约看得见）")
    ui = files.get(UI, "")

    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check("选中技能" in 内容, "代码: 主界面记着选中的技能")
        rep.check("listSkillVersions" in 内容, "代码: 选中技能才去查版本历史")
        rep.check("SkillDetail" in 内容, "代码: 详情面板用的是技能详情")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    详情 = root / "apps" / "desktop" / "src" / "pages" / "main" / "SkillDetail.tsx"
    if 详情.exists():
        内容 = 详情.read_text(encoding="utf-8")
        for 要素 in ["输入契约", "输出契约", "权限", "版本历史"]:
            rep.check(要素 in 内容, f"代码: 技能详情里有「{要素}」")
        rep.check("tool" in 内容, "代码: 版本历史里看得见调了哪个工具")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/SkillDetail.tsx")

    rep.check("详情面板·技能详情" in ui, "docs/ui.md: 写了技能详情")
    rep.check("输入契约" in ui and "版本历史" in ui, "docs/ui.md: 写了契约与版本历史")


def check_skill_default_disabled_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """沉淀出来的技能默认停用——不然它会静默接管正常对话。

    依据 `docs/kernel.md` §4.6 与 `docs/ui.md` §4.1.3。

    盯两件事：

    - **沉淀的技能默认停用**：它是机器推出来的做法，还没被证明可靠
    - **停用的也要看得见**：人要知道刚才沉淀了什么
    """
    print("\n[38] 沉淀的技能默认停用（不抢正常对话）")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")

    治理 = root / "crates" / "vp-application" / "src" / "services" / "governance.rs"
    if 治理.exists():
        内容 = 治理.read_text(encoding="utf-8")
        rep.check(
            "技能.enabled = false" in 内容,
            "代码: 沉淀出来的技能默认停用",
            "它与内置技能服务同一类任务，启用就静默接管正常对话",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/governance.rs")

    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check(
            "listSkills(false)" in 内容,
            "代码: 主界面把停用的技能也列出来",
            "刚沉淀了什么，人得看得见",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    详情 = root / "apps" / "desktop" / "src" / "pages" / "main" / "SkillDetail.tsx"
    if 详情.exists():
        内容 = 详情.read_text(encoding="utf-8")
        rep.check("启用中" in 内容, "代码: 技能详情说得清启用还是停用")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/SkillDetail.tsx")

    rep.check("默认停用" in kernel, "docs/kernel.md: 写了沉淀的技能默认停用")
    rep.check("停用" in ui, "docs/ui.md: 写了停用的技能怎么显示")


def check_tool_registry_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """工具注册表：工具是数据，执行上下文记得住用了哪一版。

    依据 `docs/kernel.md` §4.6 与 §6.1。

    盯四件事：

    - **工具与工具版本有表**：表清单与 SQL 一致（[11] 查总数与逐名）
    - **内置工具会注册**：首次启动就种下，幂等
    - **停用是真的停用**：注册表里停用的工具不注册进运行时
    - **执行上下文记得住**：tool_versions 不再是空的
    """
    print("\n[39] 工具注册表（工具是数据，用了哪一版记得住）")
    kernel = files.get(KERNEL, "")

    # 迁移与表清单
    迁移 = root / "migrations" / "005_tools.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        rep.check("CREATE TABLE tools" in 内容, "代码: 有工具表")
        rep.check("CREATE TABLE tool_versions" in 内容, "代码: 有工具版本表")
    else:
        rep.check(False, "代码: 存在 migrations/005_tools.sql")

    # 领域与仓储
    领域 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 领域.exists():
        内容 = 领域.read_text(encoding="utf-8")
        rep.check("pub struct Tool {" in 内容, "代码: 有工具的领域模型")
        rep.check("pub struct ToolVersion {" in 内容, "代码: 有工具版本的领域模型")
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    端口 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口.exists():
        内容 = 端口.read_text(encoding="utf-8")
        rep.check("pub trait ToolRepository" in 内容, "代码: 有工具仓储端口")
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # 启动时注册内置工具
    装配 = root / "crates" / "vp-application" / "src" / "services" / "tool.rs"
    if 装配.exists():
        内容 = 装配.read_text(encoding="utf-8")
        rep.check("pub fn 种下内置工具" in 内容, "代码: 启动时注册内置工具")
        rep.check("内置工具目录" in 内容, "代码: 内置工具来自目录")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tool.rs")

    # 停用是真的停用
    环境 = root / "crates" / "vp-application" / "src" / "services" / "env.rs"
    if 环境.exists():
        内容 = 环境.read_text(encoding="utf-8")
        rep.check("pub fn 工具可用(" in 内容, "代码: 按注册表判断工具能不能用")
        rep.check("pub fn 工具版本(" in 内容, "代码: 算得出这次用了哪些工具版本")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/env.rs")

    # 执行上下文不再空着
    对话 = root / "crates" / "vp-application" / "src" / "services" / "chat.rs"
    if 对话.exists():
        内容 = 对话.read_text(encoding="utf-8")
        rep.check(
            "tool_versions: Vec::new()" not in 内容,
            "代码: 对话侧的执行上下文记下了工具版本",
            "空着就答不出「本次用了哪个工具的哪一版」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/chat.rs")

    rep.check("| tools |" in kernel, "docs/kernel.md: 表清单里有工具表")
    rep.check("| tool_versions |" in kernel, "docs/kernel.md: 表清单里有工具版本表")


def check_tool_settings_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """工具注册表在设置页看得见、也改得动。

    依据 `docs/ui.md` §4.8 的「工具」模块。

    注册表有了数据却没人看得见，等于没有——「最小权限」得让人
    能看见这个数字人能干什么、也能划掉不该干的。
    """
    print("\n[40] 工具注册表（设置页看得见、改得动）")
    ui = files.get(UI, "")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            'className="settings-subtitle">工具<' in 内容,
            "代码: 设置页有「工具」分组",
        )
        rep.check("listTools" in 内容, "代码: 设置页读工具注册表")
        rep.check("toggleTool" in 内容, "代码: 设置页能启停工具")
    else:
        rep.check(False, "代码: 存在 SettingsPage.tsx")

    服务 = root / "apps" / "desktop" / "src" / "services" / "tool.ts"
    if 服务.exists():
        内容 = 服务.read_text(encoding="utf-8")
        rep.check("export async function listTools(" in 内容, "代码: 有列工具的服务")
        rep.check("export async function toggleTool(" in 内容, "代码: 有启停工具的服务")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/tool.ts")

    契约 = root / "apps" / "desktop" / "contract" / "tool.json"
    if 契约.exists():
        内容 = 契约.read_text(encoding="utf-8")
        rep.check("list_tools" in 内容, "代码: 契约里有列工具的命令")
        rep.check("toggle_tool" in 内容, "代码: 契约里有启停工具的命令")
    else:
        rep.check(False, "代码: 存在 apps/desktop/contract/tool.json")

    桌面 = root / "apps" / "desktop" / "src-tauri" / "src" / "tool.rs"
    if 桌面.exists():
        内容 = 桌面.read_text(encoding="utf-8")
        rep.check("pub fn list_tools(" in 内容, "代码: 桌面有列工具的命令")
        rep.check("pub fn toggle_tool(" in 内容, "代码: 桌面有启停工具的命令")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/tool.rs")

    rep.check("### 工具" in ui, "docs/ui.md: §4.8 写了工具模块")


def check_skill_pick_rule_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """同类任务里最近动过的技能先用。

    启用了却挑不中，等于没启用——用户刚启用的那个沉淀技能，
    不该被更早创建的内置技能压住。

    依据 `docs/ui.md` §4.8 的「技能管理」。
    """
    print("\n[41] 挑技能的规则（最近动过的先用）")
    ui = files.get(UI, "")

    服务 = root / "crates" / "vp-application" / "src" / "services" / "skill.rs"
    if 服务.exists():
        内容 = 服务.read_text(encoding="utf-8")
        rep.check(
            "updated_at" in 内容,
            "代码: 挑技能按最近动过的选",
            "只按创建顺序挑的话，刚启用的技能挑不中",
        )
        rep.check(
            "最近动过" in 内容,
            "代码: 挑技能的规则写在代码里",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/skill.rs")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "最近动过的技能先用" in 内容,
            "代码: 设置页把这条规则说给用户听",
            "不知道规则，用户不知道自己启用的技能会不会被挑中",
        )
    else:
        rep.check(False, "代码: 存在 SettingsPage.tsx")

    rep.check("最近动过的技能先用" in ui, "docs/ui.md: 写了挑技能的规则")


def check_skill_choice_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """派活时能指定用哪个技能。

    技能是主线，但技能一直是被**挑**出来的：用户点了哪个技能，
    也得能用那个——不然「它会什么」这条线只剩看的份。

    依据 `docs/ui.md` §4.1.3 的「详情面板·技能详情」。
    """
    print("\n[42] 指定技能（点了哪个就用哪个）")
    ui = files.get(UI, "")

    服务 = root / "crates" / "vp-application" / "src" / "services" / "skill.rs"
    if 服务.exists():
        内容 = 服务.read_text(encoding="utf-8")
        rep.check(
            "pub fn 挑指定技能(" in 内容,
            "代码: 能挑一个指定的技能",
            "只会按任务类型挑的话，用户点了哪个技能也没用",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/skill.rs")

    对话 = root / "crates" / "vp-application" / "src" / "services" / "chat.rs"
    if 对话.exists():
        内容 = 对话.read_text(encoding="utf-8")
        rep.check("pub fn with_skill(" in 内容, "代码: 对话服务能接住指定的技能")
        rep.check("挑指定技能(" in 内容, "代码: 指定了就用他指定的")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/chat.rs")

    桌面 = root / "apps" / "desktop" / "src-tauri" / "src" / "chat.rs"
    if 桌面.exists():
        内容 = 桌面.read_text(encoding="utf-8")
        rep.check("skill_id: Option<String>" in 内容, "代码: 桌面命令带 skill_id")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/chat.rs")

    详情 = root / "apps" / "desktop" / "src" / "pages" / "main" / "SkillDetail.tsx"
    if 详情.exists():
        内容 = 详情.read_text(encoding="utf-8")
        rep.check("用这个技能做下面的活儿" in 内容, "代码: 技能详情里有选用入口")
    else:
        rep.check(False, "代码: 存在 SkillDetail.tsx")

    rep.check("用这个技能做下面的活儿" in ui, "docs/ui.md: 写了能指定技能")


def check_empowerment_loop_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """「越攒越多」这条链要有端到端测试。

    单点都测过了，整链没测过——链子上哪一环断了，只有走一遍才知道。

    依据 `docs/ui.md` §4.1.3 与 §4.7.4.1。
    """
    print("\n[43] 端到端测试（整条链走一遍）")

    端到端 = root / "apps" / "desktop" / "src-tauri" / "tests" / "empowerment_loop.rs"
    if 端到端.exists():
        内容 = 端到端.read_text(encoding="utf-8")
        rep.check(
            "propose_skill_from_task_of" in 内容,
            "代码: 端到端测试走完了沉淀这条链",
        )
        rep.check(
            "publish_skill_proposal_of" in 内容,
            "代码: 端到端测试走到了技能发布",
        )
        rep.check(
            "toggle_skill_of" in 内容,
            "代码: 端到端测试走到了启用",
        )
        rep.check(
            "send_message_with_skill_of" in 内容,
            "代码: 端到端测试走到了指定技能发送",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/tests/empowerment_loop.rs")


def check_main_truth_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """主界面不能说假话：入口要指对、列表要名副其实、评分要算对。

    依据 `docs/ui.md` §4.1.3、§4.1.4 与 §4.8。

    盯三件事：

    - **技能的去编辑落到设置页**：技能管理在设置页（§4.8），
      创作工坊里根本没有技能——指过去是死路
    - **「进行中的任务」只列进行中的**：把跑完的也算进去，这一栏就名不副实
    - **成长评分是门禁通过率**：不是最近一次评测的分数；而且算法只有一处，
      主界面与进化页得是同一个数
    """
    print("\n[44] 主界面不说假话（入口、列表、评分）")
    ui = files.get(UI, "")

    # —— 规范 ——
    rep.check(
        "跳到设置页的技能管理" in ui,
        "docs/ui.md: 「去编辑」指向技能管理，不指创作工坊",
        "技能管理在设置页；创作工坊里没有技能，指过去是死路",
    )
    # 成长评分是**全部**评测的门禁通过率：这里原来守的是「最近若干次评测的
    # 通过率与趋势」，而实现对整份评测列表求平均（`services/governance.rs` 的
    # `通过率与趋势`），存储层列评测也没有条数上限。文档按实现改写，判据跟着改——
    # 否则守的就是一句假话，而且会逼着文档把实现没有的口径写回去。
    rep.check(
        "全部评测记录的门禁通过率" in ui,
        "docs/ui.md: 成长评分写明是全部评测的门禁通过率",
        "实现对全部评测求平均，不是最近若干次",
    )
    rep.check(
        "成长趋势" in ui,
        "docs/ui.md: 写明成长趋势这一项",
    )
    rep.check(
        "最近若干次评测" not in ui,
        "docs/ui.md: 不再声称只看最近若干次评测",
        "实现没有这个口径——留着这句话就是文档在说假话",
    )

    # —— 主界面的实现 ——
    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check(
            '<Link to="/settings">去编辑</Link>' in 内容,
            "代码: 技能的去编辑落到设置页",
            "指到 /studio 是死路——工坊页里没有技能",
        )
        rep.check(
            '<Link to="/studio">去编辑</Link>' not in 内容,
            "代码: 没有把去编辑指到创作工坊",
        )

        # 「进行中的任务」这一栏得名副其实：状态集合要挑对。
        起点 = 内容.find("const 进行中状态")
        终点 = 内容.find("];", 起点) if 起点 >= 0 else -1
        集合 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        rep.check(
            "fetchTasks(进行中状态)" in 内容,
            "代码: 主界面按状态集合拉任务",
        )
        rep.check(
            "'running'" in 集合 and "'completed'" not in 集合,
            "代码: 拉的是进行中的任务，不含已完成的",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    # —— 成长评分的算法只有一处 ——
    应用治理 = (
        root / "crates" / "vp-application" / "src" / "services" / "governance.rs"
    )
    if 应用治理.exists():
        内容 = 应用治理.read_text(encoding="utf-8")
        rep.check(
            "pub fn 通过率与趋势" in 内容,
            "代码: 通过率与趋势在应用层，是唯一的算法",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/governance.rs")

    应用首页 = root / "crates" / "vp-application" / "src" / "services" / "home.rs"
    if 应用首页.exists():
        内容 = 应用首页.read_text(encoding="utf-8")
        rep.check(
            "通过率与趋势(&评测列表)" in 内容,
            "代码: 首页的成长评分走门禁通过率",
        )
        rep.check(
            "有分数的评测" not in 内容,
            "代码: 首页不再取最近一次评测的分数",
            "分数是这次打了多少分，通过率是有没有过——两件事",
        )
        # **创建数字人与确认过的记忆也是活动**（ui.md §4.1.1 最近活动）：
        # 事实来源分别是人表的创建时间与确认态的记忆——候选不上列表，
        # 没写入的东西不能看着像已经在了。
        rep.check(
            "数字人已创建" in 内容
            and "记忆已写入" in 内容
            and "MemoryStatus::Confirmed" in 内容,
            "代码: 首页的活动含数字人创建与确认过的记忆写入",
            "承诺过的活动类别少一类，工作台就少一块真相",
        )
        界面 = files.get(UI, "")
        rep.check(
            "数字人创建" in 界面 and "确认过的记忆写入" in 界面,
            "规范: ui.md 写明最近活动含数字人创建与记忆写入",
            "规范里的类别清单与后端给的对不上，界面就少一块真相",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/home.rs")

    桌面治理 = root / "apps" / "desktop" / "src-tauri" / "src" / "governance.rs"
    if 桌面治理.exists():
        内容 = 桌面治理.read_text(encoding="utf-8")
        rep.check(
            "fn 通过率与趋势" not in 内容,
            "代码: 桌面层不再私藏一份通过率算法",
            "两处各算一次，主界面与进化页会显示不同的数",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/governance.rs")


def check_rollback_target_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """回滚目标要显示上一生效版本，不是当前版本。

    依据 `docs/ui.md` §4.3.4 与 `docs/kernel.md` §7.3。

    「回滚目标」和「当前人格版本」是两个东西：前一个是回滚回去要落到
    哪一版，后者是现在这一版。显示成同一个值，等于「有明确回滚目标」
    这句话是空话。
    """
    print("\n[45] 回滚目标（上一生效版本，不是当前版本）")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")

    rep.check(
        "发布新版本时必须显示回滚目标" in ui,
        "docs/ui.md: 写了发布时要显示回滚目标",
    )
    rep.check(
        "previous_release_id" in kernel,
        "docs/kernel.md: 回滚目标由 previous_release_id 提供",
    )

    # 人格详情是前后端之间的词汇，定义在命令层（`docs/kernel.md` §9）。
    人格路径 = root / "crates" / "vp-application" / "src" / "commands" / "persona.rs"
    if 人格路径.exists():
        内容 = 人格路径.read_text(encoding="utf-8")
        rep.check(
            "pub previous_release_id: Option<String>" in 内容,
            "代码: 人格详情带着回滚目标",
        )
        rep.check(
            "previous_release_id.clone()" in 内容,
            "代码: 回滚目标取自发布记录本身",
            "不能拿当前版本顶替——那不是回滚目标",
        )
        # 回滚目标必须跟着**生效**版本走：页面上显示的可能是草稿，
        # 而草稿没有上一版（`previous_release_id` 只在发布时写）——
        # 拿草稿当来源，界面上就会把明明存在的回滚目标显示成「没有上一版」。
        块 = 取函数块(内容, "pub fn 读取当前人格(")
        rep.check(
            "active_release(person_id)" in 块,
            "代码: 生效版本与回滚目标取自生效的发布版本",
            "草稿不是生效版本——拿草稿当回滚目标的来源等于没有回滚目标",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/persona.rs")

    前端人格 = root / "apps" / "desktop" / "src" / "services" / "persona.ts"
    if 前端人格.exists():
        内容 = 前端人格.read_text(encoding="utf-8")
        # **只认 PersonaDetail 里的那个**：PersonaVersion 也有同名字段，
        # 拿全文搜会永远为真——删掉 PersonaDetail 的那一个，守卫照样绿。
        详情块 = 取接口块(内容, "PersonaDetail")
        rep.check(
            "previous_release_id: string | null" in 详情块,
            "代码: 前端的人格详情有回滚目标字段",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/persona.ts")

    人格页 = root / "apps" / "desktop" / "src" / "pages" / "persona" / "PersonaPage.tsx"
    if 人格页.exists():
        内容 = 人格页.read_text(encoding="utf-8")
        rep.check(
            "detail?.previous_release_id" in 内容,
            "代码: 回滚目标那一栏显示 previous_release_id",
        )
        起点 = 内容.find("回滚目标")
        终点 = 内容.find("</p>", 起点) if 起点 >= 0 else -1
        区块 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        rep.check(
            "detail?.release_id" not in 区块,
            "代码: 回滚目标那一栏不是当前版本",
            "两个标题显示同一个值，回滚目标就是空话",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/persona/PersonaPage.tsx")


def check_verification_layers_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """核验要逐层看，且没启用的层不能说成「通过」。

    依据 `docs/ui.md` §4.4.3 的「知识核验展示」。

    盯两件事：

    - **逐层展示**：界面给的是 `L0:pass,L1:pass,L2:skip,L3:n/a` 这样的
      英文摘要串，用户看不出哪一层做了什么
    - **没启用不说通过**：L2 没启用就是「未启用」，显示成「通过」等于
      把没做的核验说成做了
    """
    print("\n[46] 知识核验（逐层展示，没启用不说通过）")
    ui = files.get(UI, "")

    rep.check(
        "未启用时显示「未启用」，不显示为通过" in ui,
        "docs/ui.md: 写明 L2 未启用时显示「未启用」",
    )
    rep.check(
        "哪一层做了什么、结论是什么" in ui,
        "docs/ui.md: 写明核验要逐层展示",
    )

    知识页 = root / "apps" / "desktop" / "src" / "pages" / "knowledge" / "KnowledgePage.tsx"
    if 知识页.exists():
        内容 = 知识页.read_text(encoding="utf-8")
        rep.check(
            "knowledge-verification-layers" in 内容,
            "代码: 核验记录逐层列出来",
        )
        rep.check(
            "核验摘要：" not in 内容,
            "代码: 不再直接给人看英文摘要串",
        )
        rep.check(
            "skip: '未启用'" in 内容,
            "代码: 跳过的层说「未启用」",
            "没启用语义核验的条目不能说成通过了",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/knowledge/KnowledgePage.tsx")


def check_settings_skill_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """设置页的技能管理：契约看得见、版本进得去、指引不指错。

    依据 `docs/ui.md` §4.8 的「技能管理」。

    盯三件事：

    - **输入输出契约在设置页也要看得见**——后端一直填了，设置页不显示
    - **版本有入口**——只列一行版本号不算入口
    - **音色那段不说假话**——把人指向一个根本不显示这些参数的地方，
      比不说更坏
    """
    print("\n[47] 设置页的技能管理（契约、版本入口、实话）")
    ui = files.get(UI, "")

    rep.check(
        "- 输入输出契约。" in ui,
        "docs/ui.md: 技能管理承诺了输入输出契约",
    )
    rep.check(
        "- 版本入口。" in ui,
        "docs/ui.md: 技能管理承诺了版本入口",
    )

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "输入契约：{skill.input_schema" in 内容,
            "代码: 设置页显示技能的输入契约",
        )
        rep.check(
            "输出契约：{skill.output_schema" in 内容,
            "代码: 设置页显示技能的输出契约",
        )
        rep.check(
            "listSkillVersions(" in 内容,
            "代码: 设置页能读技能版本历史",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
        rep.check(
            "看版本历史" in 内容,
            "代码: 设置页有版本历史的入口",
        )
        rep.check(
            "在身份资产里管" not in 内容,
            "代码: 不再把音色参数指向一个不显示它们的地方",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    # 工作流的解析只有一处：主界面与设置页都要看，别各写一份。
    共用 = root / "apps" / "desktop" / "src" / "app" / "skillWorkflow.ts"
    if 共用.exists():
        内容 = 共用.read_text(encoding="utf-8")
        rep.check(
            "export function 解析工作流步骤" in 内容,
            "代码: 工作流解析是共用的一份",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/app/skillWorkflow.ts")

    技能详情 = root / "apps" / "desktop" / "src" / "pages" / "main" / "SkillDetail.tsx"
    if 技能详情.exists():
        内容 = 技能详情.read_text(encoding="utf-8")
        rep.check(
            "JSON.parse" not in 内容,
            "代码: 技能详情不再自己解析工作流",
            "两处各解析一次，两边迟早对不上",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/SkillDetail.tsx")


def check_tool_version_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """工具版本要上界面：存储层有，命令层与界面也得有。

    依据 `docs/ui.md` §4.8 的「工具」与 `docs/kernel.md` §6.1。

    工具版本这一路以前断在中间：表有、方法有、播种时也写了版本，
    但应用层没有查询服务、命令层没有命令、界面上一个字都没有——
    「这个工具现在有哪一版」根本看不见。
    """
    print("\n[48] 工具版本（从存储层上到界面）")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")

    rep.check(
        "### 工具" in ui,
        "docs/ui.md: §4.8 写了工具模块",
    )
    rep.check(
        "| tool_versions |" in kernel,
        "docs/kernel.md: 表清单里有工具版本表",
    )

    应用工具 = root / "crates" / "vp-application" / "src" / "services" / "tool.rs"
    if 应用工具.exists():
        内容 = 应用工具.read_text(encoding="utf-8")
        rep.check(
            "pub struct ToolService" in 内容,
            "代码: 应用层有工具服务",
        )
        rep.check(
            "pub fn 版本列表" in 内容,
            "代码: 应用层能查工具版本",
            "存储层有方法，但没人调，等于没有",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tool.rs")

    # 工具视图与命令住在命令层；桌面壳只做转接（`docs/kernel.md` §9）。
    工具路径 = root / "crates" / "vp-application" / "src" / "commands" / "tool.rs"
    if 工具路径.exists():
        内容 = 工具路径.read_text(encoding="utf-8")
        rep.check(
            "pub fn 版本列表(" in 内容,
            "代码: 命令层能列工具版本",
            "存储层有方法，但没人调，等于没有",
        )
        rep.check(
            "pub versions: Vec<String>" in 内容,
            "代码: 工具那一项带着版本号",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/tool.rs")

    桌面工具 = root / "apps" / "desktop" / "src-tauri" / "src" / "tool.rs"
    if 桌面工具.exists():
        内容 = 桌面工具.read_text(encoding="utf-8")
        rep.check(
            "pub fn list_tool_versions(" in 内容,
            "代码: 桌面有列工具版本的命令",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/tool.rs")

    契约 = root / "apps" / "desktop" / "contract" / "tool.json"
    if 契约.exists():
        内容 = 契约.read_text(encoding="utf-8")
        rep.check(
            "list_tool_versions" in 内容,
            "代码: 契约里有列工具版本的命令",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/contract/tool.json")

    前端工具 = root / "apps" / "desktop" / "src" / "services" / "tool.ts"
    if 前端工具.exists():
        内容 = 前端工具.read_text(encoding="utf-8")
        rep.check(
            "export async function listToolVersions(" in 内容,
            "代码: 前端有列工具版本的服务",
        )
        rep.check(
            "versions: string[]" in 内容,
            "代码: 前端的工具带着版本号",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/tool.ts")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "listToolVersions(" in 内容,
            "代码: 设置页能读工具版本历史",
        )
        rep.check(
            "工具版本历史(tool.tool_id)" in 内容,
            "代码: 设置页显示工具的版本历史",
            "认的是渲染调用点，不是函数名——定义了不渲染等于没有",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")


def check_execution_versions_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """执行上下文里记着的版本，界面上要看得见。

    依据 `docs/ui.md` §4.1.3、§4.6.3、§4.8 与 `docs/kernel.md` §7.3。

    **执行上下文里的技能/工具版本，后端一直在写、API 一直在返回、
    前端类型一直定义着——但没有任何一个 `.tsx` 渲染过它们。**
    只出现在测试夹具的空数组里。

    「执行记录」这一层有两截：「用了哪一版」与「它跑过哪些任务」。
    后一半是 2026-12-05 那一轮补上的——反查在 Rust 侧做，
    口径写在 `docs/kernel.md` §7.6，判据见 `check_task_lookup_contract`。
    """
    print("\n[49] 执行上下文（这次用了哪一版，看得见）")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")

    # —— 规范 ——
    rep.check(
        "这次用了这个技能的哪一版" in ui,
        "docs/ui.md: 写明技能的执行记录是「用了哪一版」",
    )
    rep.check(
        "这次用了这个工具的哪一版" in ui,
        "docs/ui.md: 写明工具的执行记录是「用了哪一版」",
    )
    rep.check(
        "「执行记录」有两层" in ui,
        "docs/ui.md: 说清执行记录有两层（用了哪一版 · 它跑过哪些任务）",
        "口径变了：反查已经做得到，别再写「只到哪一版为止」",
    )
    rep.check(
        "无法按「某历史任务用了哪个知识快照」做索引查询" in kernel,
        "docs/kernel.md: 执行上下文独立成表的理由还在",
    )

    # —— 界面 ——
    工坊页 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 工坊页.exists():
        内容 = 工坊页.read_text(encoding="utf-8")
        rep.check(
            "技能版本：" in 内容,
            "代码: 任务详情显示技能版本",
        )
        rep.check(
            "工具版本：" in 内容,
            "代码: 任务详情显示工具版本",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")

    主界面 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面.exists():
        内容 = 主界面.read_text(encoding="utf-8")
        rep.check(
            "<dt>技能版本</dt>" in 内容,
            "代码: 主界面的「本次」显示技能版本",
        )
        rep.check(
            "<dt>工具版本</dt>" in 内容,
            "代码: 主界面的「本次」显示工具版本",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/main/MainPage.tsx")

    # —— 格式只有一处 ——
    共用 = root / "apps" / "desktop" / "src" / "app" / "executionVersions.ts"
    if 共用.exists():
        内容 = 共用.read_text(encoding="utf-8")
        rep.check(
            "export function 格式化版本列表" in 内容,
            "代码: 版本引用的格式化是共用的一份",
        )
        rep.check(
            "return '没用到';" in 内容,
            "代码: 没用到的就说没用到",
            "认的是返回值，不是注释里那句同名词",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/app/executionVersions.ts")


def check_memory_governance_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """记忆的来源、修改、合并都要有入口。

    依据 `docs/ui.md` §4.5.4。

    这三样后端早就有了：`list_memory_sources` 记着每条记忆的来源，
    `revise_memory` 能改内容，`merge_memory` 能把一条标成被另一条取代。
    但界面上一个入口都没有——尤其 `merge_memory`，命令注册了、契约里
    写着，前端连 service 包装函数都没有，是条死命令。
    """
    print("\n[50] 记忆治理（来源、修改、合并有入口）")
    ui = files.get(UI, "")

    记忆治理节 = section_body(ui, "## 4.5.4 记忆治理", "# 4.6 ")
    rep.check(
        "- 来源。" in 记忆治理节,
        "docs/ui.md: 每条记忆要记来源",
        "认的是 §4.5.4 这一节，不是全文——全文到处都有「来源」两个字",
    )
    rep.check(
        "- 修改记忆。" in 记忆治理节,
        "docs/ui.md: 记忆要能修改",
    )
    rep.check(
        "- 合并记忆。" in 记忆治理节,
        "docs/ui.md: 记忆要能合并",
    )
    rep.check(
        "- 查看来源。" in 记忆治理节,
        "docs/ui.md: 记忆要能查看来源",
    )

    前端记忆 = root / "apps" / "desktop" / "src" / "services" / "memory.ts"
    if 前端记忆.exists():
        内容 = 前端记忆.read_text(encoding="utf-8")
        rep.check(
            "export async function fetchMemorySources(" in 内容,
            "代码: 前端有读记忆来源的服务",
        )
        rep.check(
            "export async function reviseMemory(" in 内容,
            "代码: 前端有修改记忆的服务",
        )
        rep.check(
            "export async function mergeMemory(" in 内容,
            "代码: 前端有合并记忆的服务",
            "merge_memory 是注册了的死命令——前端连包装函数都没有",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/memory.ts")

    记忆页 = root / "apps" / "desktop" / "src" / "pages" / "memory" / "MemoryPage.tsx"
    if 记忆页.exists():
        内容 = 记忆页.read_text(encoding="utf-8")
        rep.check(
            "看来源" in 内容,
            "代码: 记忆页有看来源的入口",
        )
        rep.check(
            "开始修改(" in 内容,
            "代码: 记忆页有修改的入口",
        )
        rep.check(
            "await mergeMemory(" in 内容,
            "代码: 记忆页真的调了合并",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
        rep.check(
            "await fetchMemorySources(" in 内容,
            "代码: 记忆页真的读了来源",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/memory/MemoryPage.tsx")


def check_evolution_governance_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """进化页：回滚、评测追踪、反馈来源都要在。

    依据 `docs/ui.md` §4.7.3、§4.7.4、§4.7.5。

    这几样后端都有：`rollback_governance_release` 能回滚、
    `list_governance_evaluations` 能列评测、
    `record_governance_feedback` 能写任意来源的反馈。
    但界面上：回滚只在人格页有、评测列表没人调、
    反馈来源里「人格评测结果」「平台内容反馈指标」「数字人自省日志」
    这三类只是枚举里的字，任何地方都选不到。
    """
    print("\n[51] 进化页（回滚、评测追踪、反馈来源）")
    ui = files.get(UI, "")

    反馈节 = section_body(ui, "## 4.7.4 反馈来源与反馈分类", "## 4.7.5 ")
    rep.check(
        "- 人格评测结果。" in 反馈节,
        "docs/ui.md: 反馈来源里有人格评测结果",
    )
    rep.check(
        "- 平台内容反馈指标。" in 反馈节,
        "docs/ui.md: 反馈来源里有平台内容反馈指标",
    )
    rep.check(
        "- 数字人自省日志。" in 反馈节,
        "docs/ui.md: 反馈来源里有数字人自省日志",
    )
    rep.check(
        "来源在反馈录入处选择" in 反馈节,
        "docs/ui.md: 来源在反馈录入处选择",
    )

    评测节 = section_body(ui, "## 4.7.5 ", "## 4.7.6 ")
    rep.check(
        "评测数据必须能够追踪到" in 评测节,
        "docs/ui.md: 评测数据要能追踪到",
    )

    进化页 = root / "apps" / "desktop" / "src" / "pages" / "evolution" / "EvolutionPage.tsx"
    if 进化页.exists():
        内容 = 进化页.read_text(encoding="utf-8")
        rep.check(
            "await rollbackRelease(" in 内容,
            "代码: 进化页真的调了回滚",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
        rep.check(
            "listEvaluations()" in 内容,
            "代码: 进化页真的列了评测",
        )
        rep.check(
            "await recordFeedback(" in 内容,
            "代码: 进化页真的写了反馈",
        )
        for 来源 in ("evaluation", "usage_metric", "self_reflection"):
            rep.check(
                f"{来源}:" in 内容,
                f"代码: 反馈来源里有「{来源}」",
            )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/evolution/EvolutionPage.tsx")


def check_remaining_wiring_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """剩下三处接线：重新处理、超时配置、版本变更记录。

    依据 `docs/ui.md` §4.3.4、§4.4.3、§4.8.2。

    三样后端都有：`reindex_knowledge` 能重建索引与向量、
    模型档案有 `timeout_ms` 字段、发布版本有 `approved_by` 与
    `evaluation_id`。界面上一个入口都没有。
    """
    print("\n[52] 剩下三处接线（重新处理、超时、版本变更记录）")
    ui = files.get(UI, "")

    知识节 = section_body(ui, "## 4.4.3 ", "## 4.5 ")
    rep.check(
        "- 重新处理（" in 知识节,
        "docs/ui.md: 知识详情承诺了重新处理",
        "认的是带说明的那条——光有「- 重新处理」四字不算说清了",
    )
    rep.check(
        "全量重建索引与向量" in 知识节,
        "docs/ui.md: 说清重新处理当前是全量重建",
        "实现是全量重建，规范不能写成单条重处理",
    )

    人格节 = section_body(ui, "## 4.3.4 人格版本管理", "## 4.3.5 ")
    rep.check(
        "- 查看版本变更记录。" in 人格节,
        "docs/ui.md: 人格版本管理承诺了查看版本变更记录",
    )

    设置节 = section_body(ui, "## 4.8.2 配置模块", "# 4.9")
    rep.check(
        "- 超时配置。" in 设置节,
        "docs/ui.md: 设置页承诺了超时配置",
    )

    知识页 = root / "apps" / "desktop" / "src" / "pages" / "knowledge" / "KnowledgePage.tsx"
    if 知识页.exists():
        内容 = 知识页.read_text(encoding="utf-8")
        rep.check(
            "await reindexKnowledge(" in 内容,
            "代码: 知识页真的调了重建索引",
        )
        rep.check(
            "全量重建" in 内容,
            "代码: 界面上说清是全量重建",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/knowledge/KnowledgePage.tsx")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "timeout_ms: 新模型超时" in 内容,
            "代码: 模型档案的超时不再是写死的 null",
        )
        rep.check(
            "timeout_ms: null," not in 内容,
            "代码: 不再把超时写死成空",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    人格页 = root / "apps" / "desktop" / "src" / "pages" / "persona" / "PersonaPage.tsx"
    if 人格页.exists():
        内容 = 人格页.read_text(encoding="utf-8")
        rep.check(
            "version.approved_by" in 内容,
            "代码: 版本记录带审批人",
        )
        rep.check(
            "version.evaluation_id" in 内容,
            "代码: 版本记录带评测记录",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/persona/PersonaPage.tsx")


def check_product_positioning_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """产品定位是判据，不能被悄悄删掉或改成别的说法。

    依据 `docs/kernel.md` §1.1。

    这条定位回答「该内置什么能力、交互为什么走自然语言、边界在哪」。
    没有它，下一个会话会重新推一遍「v-people 到底是什么」——而且很可能
    推成另一个答案：只记得「数字人」，忘了「对通用助手的优化与专精」。

    盯四件事：

    - **定位本身在**：优化与专精、自然语言为主、一个实例一个人
    - **三条推论在**：能力按意图暴露、通用性两个来源、深度不广度
    - **与产品定义不打架**：内置 ≠ 工具集合这条说清楚
    - **下一轮按它排**：落地文档里的顺序与定位一致
    """
    print("\n[53] 产品定位（判据，不能丢）")
    kernel = files.get(KERNEL, "")

    rep.check(
        "## 1.1 产品定位" in kernel,
        "docs/kernel.md: §1.1 写了产品定位",
    )
    rep.check(
        "优化与专精" in kernel,
        "docs/kernel.md: 写明是对通用助手的优化与专精",
    )
    rep.check(
        "自然语言为主" in kernel,
        "docs/kernel.md: 写明以自然语言交互为主",
    )
    rep.check(
        "单实例、单数字人" in kernel,
        "docs/kernel.md: 写明边界是单实例单数字人",
    )
    rep.check(
        "以「意图」为粒度" in kernel,
        "docs/kernel.md: 能力按意图暴露，不按 API 暴露",
    )
    rep.check(
        "通用性有两个来源" in kernel,
        "docs/kernel.md: 通用性两个来源都得成立",
    )
    rep.check(
        "专精的代价是深度不是广度" in kernel,
        "docs/kernel.md: 深度优先，不做多数字人协作",
    )
    rep.check(
        "**内置 ≠ 工具集合**" in kernel,
        "docs/kernel.md: 说清内置与工具集合的区别",
        "不写清就与 §1.2「不是工具集合」读起来打架",
    )

    落地 = root / "docs" / "superpowers" / "specs" / "2026-12-01-ui-backend-consistency-fixes.md"
    if 落地.exists():
        内容 = 落地.read_text(encoding="utf-8")
        rep.check(
            "## 6.1 下一轮顺序" in 内容,
            "落地文档: 写了按定位排的下一轮顺序",
        )
        起点 = 内容.find("## 6.1 下一轮顺序")
        终点 = 内容.find("## 6.2", 起点) if 起点 >= 0 else -1
        顺序节 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        行们 = [行 for 行 in 顺序节.splitlines() if 行.startswith("| ") and "---" not in 行]
        rep.check(
            "发布执行器" in 顺序节,
            "落地文档: 第一顺位是发布执行器",
            "自然语言要能对外干活，先有执行器",
        )
        rep.check(
            "工具配额与超时" in 顺序节,
            "落地文档: 第二顺位是工具配额与超时",
            "先有执行器，配额才有对象",
        )
        rep.check(
            "用户自定义工具" in 顺序节,
            "落地文档: 第三顺位是用户自定义工具",
        )
        rep.check(
            len(行们) >= 8,
            "落地文档: 下一轮顺序表列全了",
        )
        rep.check(
            "## 6.3 明确不做的" in 内容,
            "落地文档: 写了明确不做的部分",
        )
    else:
        rep.check(False, "代码: 存在 docs/superpowers/specs/2026-12-01-ui-backend-consistency-fixes.md")


def check_executor_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """执行器：对外做事的通道，四道闸不能少。

    依据 `docs/kernel.md` §2.9.1。

    盯四件事：

    - **规范里定义了执行器**：四道闸（权限、人工确认、超时、审计）都在
    - **通道抽象在**：不是把 HTTP 调用随手塞进某个工具里
    - **浏览网页是只读的**：动作 `read`，不触发人工确认
    - **crate 登记在 workspace 里**：不在 workspace 的 crate 编不出来
    """
    print("\n[54] 执行器（对外做事的通道与四道闸）")
    kernel = files.get(KERNEL, "")

    rep.check(
        "### 2.9.1 执行器" in kernel,
        "docs/kernel.md: §2.9.1 写了执行器",
    )
    for 闸 in ("权限", "人工确认", "超时", "审计"):
        rep.check(
            f"| {闸} |" in kernel,
            f"docs/kernel.md: 执行器有「{闸}」这一道闸",
        )
    rep.check(
        "审计永远要留" in kernel,
        "docs/kernel.md: 写明审计永远要留",
    )
    rep.check(
        "权限从注册表来" in kernel,
        "docs/kernel.md: 写明权限从注册表来",
        "两处各写一套权限声明，必然漂移",
    )

    crate = root / "crates" / "vp-executor-runtime"
    if crate.exists():
        rep.check(
            "pub trait 执行通道" in (crate / "src" / "channel.rs").read_text(encoding="utf-8"),
            "代码: 有执行通道的抽象",
        )
        内容 = (crate / "src" / "web.rs").read_text(encoding="utf-8")
        rep.check(
            "pub use vp_domain::skill::tool::浏览网页工具名;" in 内容,
            "代码: 浏览网页通道的名字只有一处",
            "定义在 vp_domain（注册表与内置目录都从那儿取），这里只是带出来",
        )
        rep.check(
            'fn 权限(&self) -> &[&str] {' in 内容 and '&["execute"]' in 内容,
            "代码: 通道声明浏览网页要执行权限",
            "走出这个进程去拿外面的东西是 execute，不是 read",
        )
        rep.check(
            "fn 需人工确认(&self) -> bool {" in 内容
            and "读网页不改变外面的世界" in 内容,
            "代码: 浏览网页不触发人工确认",
            "不改变外面世界的通道不该要人点头",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-executor-runtime")

    workspace = (root / "Cargo.toml").read_text(encoding="utf-8")
    # **只看 members 块**：依赖那行是 `path = "crates/vp-executor-runtime"`，
    # 全文搜会连它一起命中——成员没登记也照样绿。
    成员块 = section_body(workspace, "members = [", "]")
    rep.check(
        '"crates/vp-executor-runtime"' in 成员块,
        "代码: 执行器 crate 登记在 workspace 的 members 里",
    )


def check_executor_gates_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """四道闸得真的在跑：权限、确认、超时、审计。

    依据 `docs/kernel.md` §2.9.1。

    盯四件事：

    - **四道闸都在应用层串起来了**：不是只有接口没有实现
    - **审计成败都留**：没留痕的对外动作等于没发生过
    - **「能对外做事」单独授权**：浏览网页是 execute，不是 read
    - **确认闸没就绪就不放行**：有副作用的动作不能因为「还没做确认界面」
      就先放过去
    """
    print("\n[55] 执行器的四道闸（权限、确认、超时、审计）")
    kernel = files.get(KERNEL, "")

    rep.check(
        "确认闸就绪前，声明了「需人工确认」的通道一律跑不了" in kernel,
        "docs/kernel.md: 写明确认闸就绪前不放行",
        "不许把「还没做确认界面」当成「可以先放过去」",
    )
    rep.check(
        "「能对外做事」" in kernel,
        "docs/kernel.md: 写明对外做事要单独授权",
    )

    # 发布通道在注册表里（权限闸查它），但不在内置工具目录里
    # （技能的工作流引用它会被早失败拦下）。
    目录 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 目录.exists():
        内容 = 目录.read_text(encoding="utf-8")
        目录块 = 内容[内容.find("pub const 内置工具目录"):]
        rep.check(
            "微信公众号工具名" not in 目录块,
            "代码: 发布通道不在内置工具目录里",
            "技能的工作流引用它会被早失败拦下——发布是产物级动作",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    桌面执行器 = root / "apps" / "desktop" / "src-tauri" / "src" / "executor.rs"
    if 桌面执行器.exists():
        内容 = 桌面执行器.read_text(encoding="utf-8")
        rep.check(
            "pub fn 种下发布通道" in 内容,
            "代码: 启动时把发布通道种进注册表",
            "执行器的权限闸查的就是注册表——不在里面就发不了",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/executor.rs")

    执行器 = root / "crates" / "vp-application" / "src" / "services" / "executor.rs"
    if 执行器.exists():
        内容 = 执行器.read_text(encoding="utf-8")
        for 闸 in ("过权限闸", "过确认闸", "过时限闸", "记审计"):
            rep.check(
                f"fn {闸}" in 内容,
                f"代码: 执行器有「{闸}」",
            )
        rep.check(
            "self.记审计(&数字人, &主体, &结果);" in 内容,
            "代码: 审计在成败两条路上都走",
            "只记成功等于没记——出事查不到",
        )
        rep.check(
            "pub trait 确认闸" in 内容,
            "代码: 人工确认闸是真实的抽象",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/executor.rs")

    目录 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 目录.exists():
        内容 = 目录.read_text(encoding="utf-8")
        rep.check(
            'pub const 浏览网页工具名: &str = "web.fetch"' in 内容,
            "代码: 浏览网页通道的名字只有一处",
            "定义在 vp_domain（注册表与内置目录都从那儿取），这里只是带出来",
        )
        rep.check(
            '名称: 浏览网页工具名' in 内容,
            "代码: 浏览网页在内置工具目录里",
        )
        rep.check(
            '权限: &["execute"]' in 内容,
            "代码: 内置目录里浏览网页要执行权限",
            "走出这个进程去拿外面的东西是 execute，不是 read",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    目录路径, 内容 = 内置技能目录(root)
    if 内容:
        rep.check(
            '"web-brief"' in 内容,
            "代码: 有内置技能用得上浏览网页",
        )
        rep.check(
            '"tool": "web.fetch"' in 内容,
            "代码: 内置技能的工作流真的引用了浏览网页",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/skill.rs")


def check_executor_ui_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """执行通道在界面上要认得出来。

    依据 `docs/ui.md` §4.8 的「执行通道」。

    走出这个进程去拿外面的东西，和只读本地知识库不是一回事——
    用户得一眼看出来。这个标记不是装饰：它对应的是「这个动作会碰到
    外面的世界」这件事。
    """
    print("\n[56] 执行通道（界面上认得出来）")
    ui = files.get(UI, "")

    rep.check(
        "### 执行通道" in ui,
        "docs/ui.md: §4.8 写了执行通道",
    )
    rep.check(
        "执行通道要一眼认出来" in ui,
        "docs/ui.md: 写明执行通道要标出来",
    )
    # 内置通道有四条（`crates/vp-domain/src/skill/tool.rs` 的内置工具目录），
    # 公众号草稿箱是 `wechat.draft`，它只在注册表里、不在内置目录里。
    # 这里原来守的是「第一批是「浏览网页」与「公众号草稿箱」」——那句话与
    # `docs/kernel.md` §2.9.1 的四条内置通道对不上，文档按实现改写，判据跟着改：
    # 不写清楚就成了「什么都有」——那是假的。
    rep.check(
        "内置通道是四条" in ui,
        "docs/ui.md: 写明内置通道有几条",
        "不写清楚就成了「什么都有」——那是假的",
    )
    for 通道名 in ("`web.fetch`", "`draft.write`", "`aid.compile`", "`aiv.render`"):
        rep.check(
            通道名 in ui,
            f"docs/ui.md: 写明内置通道 {通道名}",
            "四条内置通道要逐条点名，漏一条就等于界面上少一条",
        )
    rep.check(
        "`wechat.draft`" in ui and "不在内置工具目录里" in ui,
        "docs/ui.md: 写明发布通道只在注册表里",
        "技能的工作流引用它会被早失败拦下——文档得说清这件事",
    )

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        内容 = 设置页.read_text(encoding="utf-8")
        # **内置通道按 id 认**（§2.9.1 的四条，其中两条是 write 权限）：
        # 只认 execute 的话，写母稿与图文编译在设置页上就不存在了。
        rep.check(
            "是执行通道(tool)" in 内容 and "内置通道.has(tool.tool_id)" in 内容,
            "代码: 设置页按 id 与权限认执行通道",
        )
        rep.check(
            "执行通道 · 会走出本机" in 内容,
            "代码: 执行通道有单独的标记",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")


def check_wechat_publish_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """公众号发布这条链：通道、批准、入口都要在。

    依据 `docs/kernel.md` §2.9.1 与 §6.1。

    盯四件事：

    - **通道存在**：有对外的公众号草稿通道，权限是 publish
    - **批准是有记录的**：批准落自己的表，一次性的
    - **批准是必需的**：执行器没有批准就不放行
    - **入口在界面上**：作品上有「发到公众号」，且**先确认再发**
    """
    print("\n[57] 公众号发布（通道、批准、入口）")
    kernel = files.get(KERNEL, "")

    表清单 = section_body(kernel, "## 6.1 核心实体", "## 6.2 核心实体关系")
    rep.check(
        "| executor_approvals |" in 表清单,
        "docs/kernel.md: 表清单里有执行批准表",
        "认的是 §6.1 的清单块——字段说明里也会提到表名",
    )
    rep.check(
        "**批准是一次性的**" in kernel,
        "docs/kernel.md: 写明批准是一次性的",
        "批准「发这一篇」不等于「批准以后都发」",
    )

    通道 = root / "crates" / "vp-executor-runtime" / "src" / "wechat.rs"
    if 通道.exists():
        内容 = 通道.read_text(encoding="utf-8")
        rep.check(
            '&["publish"]' in 内容,
            "代码: 公众号通道要的是发布权限",
        )
        rep.check(
            "fn 需人工确认(&self) -> bool {\n        // 写进草稿箱就是外部副作用——用户得点头。" in 内容,
            "代码: 公众号通道声明要人点头",
        )
        rep.check(
            "cgi-bin/draft/add" in 内容,
            "代码: 只用 draft/add 建草稿",
            "draft/update 会被 WAF 拦",
        )
        rep.check(
            "&secret={}" in 内容 and "appsecret=" not in 内容,
            "代码: 取 token 用 secret 参数",
            "用 appsecret 微信会报 41004；`secret={}` 也是 `appsecret={}` 的子串，得带 & 前缀",
        )
        rep.check(
            "access_token={}" in 内容,
            "代码: access_token 放 query",
            "放 body 微信会报 41001",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-executor-runtime/src/wechat.rs")

    # 发布通道在注册表里（权限闸查它），但不在内置工具目录里
    # （技能的工作流引用它会被早失败拦下）。
    目录 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 目录.exists():
        内容 = 目录.read_text(encoding="utf-8")
        目录块 = 内容[内容.find("pub const 内置工具目录"):]
        rep.check(
            "微信公众号工具名" not in 目录块,
            "代码: 发布通道不在内置工具目录里",
            "技能的工作流引用它会被早失败拦下——发布是产物级动作",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    桌面执行器 = root / "apps" / "desktop" / "src-tauri" / "src" / "executor.rs"
    if 桌面执行器.exists():
        内容 = 桌面执行器.read_text(encoding="utf-8")
        rep.check(
            "pub fn 种下发布通道" in 内容,
            "代码: 启动时把发布通道种进注册表",
            "执行器的权限闸查的就是注册表——不在里面就发不了",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/executor.rs")

    执行器 = root / "crates" / "vp-application" / "src" / "services" / "executor.rs"
    if 执行器.exists():
        内容 = 执行器.read_text(encoding="utf-8")
        rep.check(
            "pub struct 批准确认闸" in 内容,
            "代码: 有从批准表里找批准的闸",
        )
        rep.check(
            "consume_approval" in 内容,
            "代码: 批准会被用掉（一次性——先标用掉再执行）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/executor.rs")

    抽屉 = (
        root / "apps" / "desktop" / "src" / "components" / "drawers" / "ArtifactDrawer.tsx"
    )
    if 抽屉.exists():
        内容 = 抽屉.read_text(encoding="utf-8")
        rep.check(
            "发到公众号" in 内容,
            "代码: 作品上有发到公众号的入口",
        )
        rep.check(
            "确认发到草稿箱" in 内容,
            "代码: 发之前要点一下确认",
            "有副作用的动作不能一点就发",
        )
        rep.check(
            "await approveAction(" in 内容,
            "代码: 入口会先记批准",
        )
        # **留痕要能翻回去看**（ui.md §发布到渠道「批准要留痕」）：
        # 库里记了、界面上查不到，用户就没法核对「刚才那次发布是谁点的头」。
        rep.check(
            "listApprovals(" in 内容,
            "代码: 作品抽屉有批准记录的查询",
        )
        rep.check(
            "批准记录" in 内容 and "已用掉" in 内容,
            "代码: 抽屉把批准留痕亮出来（谁批的、用掉没有）",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/components/drawers/ArtifactDrawer.tsx")


def check_user_guide_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """用户手册得真的在，而且覆盖 V1.2 要求的六项。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §2 的交付物清单。

    **这一条是治「假承诺」的**：交付物清单里「用户文档」勾着「已完成」，
    仓库里却没有面向用户的文档——只有开发调试指南。清单勾的是完成度，
    不是「大概会有」。
    """
    print("\n[58] 用户手册（六项齐全才算数）")
    手册 = root / "docs" / "user-guide.md"
    if 手册.exists():
        内容 = 手册.read_text(encoding="utf-8")
        for 项 in ("安装", "配置", "使用", "隐私", "备份", "故障排查"):
            rep.check(
                re.search(rf"^# \d+\. {re.escape(项)}", 内容, re.M) is not None,
                f"用户手册: 有「{项}」这一节",
                f"V1.2 §2 要求用户文档覆盖「{项}」",
            )
        rep.check(
            "已知限制" in 内容,
            "用户手册: 写清了当前已知限制",
            "不说限制，用户会以为全是好的",
        )
        rep.check(
            "ui-debugging-guide.md" in 内容,
            "用户手册: 指得着开发调试指南",
        )
    else:
        rep.check(False, "代码: 存在 docs/user-guide.md")

    readme = files.get(README, "")
    rep.check(
        "docs/user-guide.md" in readme,
        "README: 指向用户手册",
    )
    single = files.get(SINGLE, "")
    rep.check(
        "docs/user-guide.md" in single,
        "single-machine: 交付物清单指向用户手册",
    )


def check_contributing_guide_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """贡献手册得在，而且规矩不能丢。

    依据本仓库的既有做法：`docs/kernel.md` §8.1 的分层约束、
    `tools/check-docs-consistency.py` 的守卫惯例，以及「一条提交要能在
    干净检出上独立跑通」这条自定的规矩。

    **盯的都是规矩本身**：手册一改，这些条目不能悄悄消失——
    规矩没了，守卫就会被人随便改到绿。
    """
    print("\n[59] 贡献手册（规矩不能丢）")
    手册 = root / "docs" / "contributing.md"
    if 手册.exists():
        内容 = 手册.read_text(encoding="utf-8")
        for 条目 in (
            "规范 + 守卫 + 实现",
            "判据要能反向验红",
            "每条提交必须自包含",
            "中文标识符",
            "注释写",
            "git commit -F",
            "clippy",
            "干净检出",
        ):
            rep.check(
                条目 in 内容,
                f"贡献手册: 写了「{条目}」",
                "规矩不能悄悄消失——没了就会被人随便改到绿",
            )
        rep.check(
            "docs/kernel.md" in 内容 and "docs/ui.md" in 内容,
            "贡献手册: 指得着 SSOT",
        )
    else:
        rep.check(False, "代码: 存在 docs/contributing.md")

    readme = files.get(README, "")
    rep.check(
        "docs/contributing.md" in readme,
        "README: 指向贡献手册",
    )


def 取按钮块(text: str, 名字: str) -> str:
    """截取包含某个文字的 `<button>...</button>` 块。

    为什么要专门截：**全文搜会骗人**。整个文件里只要有一处 `disabled`，
    全文搜就命中了——可那可能是「备份」按钮的，不是「帮助」按钮的。
    """
    for 匹配 in re.finditer(r"<button\b.*?</button>", text, re.S):
        if 名字 in 匹配.group(0):
            return 匹配.group(0)
    return ""


def 检测手册写法(内容: str) -> list[str]:
    """手册里用到的 Markdown 写法。

    渲染器只认受控子集；用上了子集外的写法，界面上会**被悄悄丢掉**——
    用户看到的就不是手册里写的东西。这里把用到的写法认出来，
    交给守卫去比对渲染器的清单。
    """
    用到: list[str] = []

    def 用(条件: bool, 写法: str) -> None:
        if 条件 and 写法 not in 用到:
            用到.append(写法)

    用(bool(re.search(r"^#{1,6}\s", 内容, re.M)), "标题")
    用(bool(re.search(r"^\s*[-*+]\s", 内容, re.M)), "无序列表")
    用(bool(re.search(r"^\s*\d+[.)]\s", 内容, re.M)), "有序列表")
    用(bool(re.search(r"^\|.*\|$", 内容, re.M)), "表格")
    用("```" in 内容, "代码块")
    用(bool(re.search(r"^>", 内容, re.M)), "引用")
    用(bool(re.search(r"^(-{3,}|\*{3,}|_{3,})$", 内容, re.M)), "分隔线")
    用(bool(re.search(r"\*\*[^*]+\*\*", 内容)), "行内粗体")
    用(bool(re.search(r"`[^`]+`", 内容)), "行内代码")
    用(bool(re.search(r"(?<!!)\[[^\]]+\]\([^)]+\)", 内容)), "链接")
    # —— 下面是渲染器**不支持**的写法，用上了就得红 ——
    用(bool(re.search(r"!\[[^\]]*\]\(", 内容)), "图片")
    用(bool(re.search(r"<[a-zA-Z/][^>]*>", 内容)), "内嵌 HTML")
    用(bool(re.search(r"^\s{2,}[-*+]\s", 内容, re.M)), "嵌套列表")
    用(bool(re.search(r"^\s*[-*+]\s+\[[ xX]\]", 内容, re.M)), "任务列表")
    用(bool(re.search(r"^\[[^\]]+\]:", 内容, re.M)), "引用式链接")
    用(bool(re.search(r"\[\^", 内容)), "脚注")
    return 用到


def check_user_guide_packaging_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """用户手册得随应用打包，顶栏「帮助」得真能点开它。

    依据 `docs/ui.md` §2.3 的「帮助入口」与 `docs/user-guide.md` 这份交付物。

    **盯的是「手册真的跟着应用走」**：打包配置里有它、后端有命令读它、
    前端有服务与面板、顶栏那个按钮不是禁用态。少一环，手册就还是
    「仓库里的一份文档」——装到用户机器上的应用里没有它。
    """
    print("\n[60] 用户手册随包分发（帮助入口能点开）")
    手册相对路径 = "docs/user-guide.md"
    手册路径 = root / 手册相对路径
    手册真身 = 手册路径.resolve()

    # —— 打包配置：手册进资源目录 ——
    配置路径 = root / "apps" / "desktop" / "src-tauri" / "tauri.conf.json"
    if 配置路径.exists():
        try:
            配置 = json.loads(配置路径.read_text(encoding="utf-8"))
        except json.JSONDecodeError as 错误:
            rep.check(False, "代码: tauri.conf.json 是合法 JSON", str(错误))
            配置 = {}
        资源 = (配置.get("bundle") or {}).get("resources")
        映射: dict[str, str] = {}
        if isinstance(资源, dict):
            映射 = {str(键): str(值) for 键, 值 in 资源.items()}
        elif isinstance(资源, list):
            映射 = {str(项): "" for 项 in 资源}
        命中 = False
        for 源, 目标 in 映射.items():
            解析后 = (配置路径.parent / 源).resolve()
            # **谁声称打包手册，谁就得指向真身**：看源或目标的文件名。
            # 只看源的话，配置指向一个不存在的文件时，
            # 报出来的会是笼统的「没把手册放进资源目录」，
            # 看不出真正的问题是「那个文件根本不在」。
            声称是手册 = (
                Path(目标).name == "user-guide.md" or Path(源).name == "user-guide.md"
            )
            if not 声称是手册:
                continue
            rep.check(
                解析后.exists(),
                "代码: 打包配置里的手册文件真的在",
                f"{源} 解析到 {解析后}，文件不在",
            )
            rep.check(
                解析后 == 手册真身,
                "代码: 打包配置指向的是仓库里那本手册",
                f"{源} 解析到 {解析后}",
            )
            if 解析后 == 手册真身:
                命中 = True
                rep.check(
                    目标 == "" or Path(目标).name == "user-guide.md",
                    "代码: 手册在资源目录里的文件名是 user-guide.md",
                    f"实际是 {目标}——后端按这个名字找文件",
                )
        rep.check(
            命中,
            "代码: 打包配置把用户手册放进资源目录",
            "没进资源目录，打出来的应用里就没有手册",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/tauri.conf.json")

    # —— 后端：命令读手册，且读的是同一本 ——
    # 读法是业务规则，住在命令层；桌面壳只负责把资源目录的位置告诉它。
    帮助源码 = root / "crates" / "vp-application" / "src" / "commands" / "help.rs"
    if 帮助源码.exists():
        内容 = 帮助源码.read_text(encoding="utf-8")
        内嵌 = re.search(r'include_str!\("([^"]+)"\)', 内容)
        rep.check(内嵌 is not None, "代码: 后端内嵌了手册正文")
        if 内嵌 is not None:
            解析后 = (帮助源码.parent / 内嵌.group(1)).resolve()
            rep.check(
                解析后 == 手册真身,
                "代码: 内嵌的手册就是 docs/user-guide.md",
                f"实际内嵌 {解析后}",
            )
        rep.check(
            'const 手册文件名: &str = "user-guide.md";' in 内容,
            "代码: 后端按打包后的文件名找手册",
            "文件名的约定要跟打包配置一致",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/help.rs")

    壳帮助 = root / "apps" / "desktop" / "src-tauri" / "src" / "help.rs"
    if 壳帮助.exists():
        内容 = 壳帮助.read_text(encoding="utf-8")
        rep.check(
            "pub fn read_user_guide_of(" in 内容,
            "代码: 后端有读手册的命令",
        )
        rep.check(
            "vp_application::commands::help" in 内容,
            "代码: 桌面壳读手册走命令层",
            "读法是业务规则，壳里不重写一遍",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/help.rs")

    # —— 命令得注册：定义了没注册就是死命令 ——
    壳源码 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 壳源码.exists():
        内容 = 壳源码.read_text(encoding="utf-8")
        注册块 = ""
        匹配 = re.search(r"invoke_handler\(tauri::generate_handler!\[(.*?)\]\)", 内容, re.S)
        if 匹配 is not None:
            注册块 = 匹配.group(1)
        rep.check(
            "help::read_user_guide" in 注册块,
            "代码: read_user_guide 在命令清单里",
            "定义了没注册，前端调不到",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/lib.rs")

    # —— 契约与前端服务 ——
    契约路径 = root / "apps" / "desktop" / "contract" / "help.json"
    if 契约路径.exists():
        try:
            契约 = json.loads(契约路径.read_text(encoding="utf-8"))
        except json.JSONDecodeError as 错误:
            rep.check(False, "代码: help.json 是合法 JSON", str(错误))
            契约 = {}
        rep.check(
            契约.get("commands", {}).get("readUserGuide") == "read_user_guide",
            "代码: 契约里写了 readUserGuide",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/contract/help.json")

    服务路径 = root / "apps" / "desktop" / "src" / "services" / "help.ts"
    if 服务路径.exists():
        内容 = 服务路径.read_text(encoding="utf-8")
        rep.check(
            "export async function fetchUserGuide(" in 内容,
            "代码: 前端有读手册的服务",
        )
        rep.check(
            "invoke<UserGuide>(contract.commands.readUserGuide)" in 内容,
            "代码: 前端服务真的调了契约里的命令",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/help.ts")

    # —— 界面：面板在、按钮能点、点了确实打开手册 ——
    面板路径 = root / "apps" / "desktop" / "src" / "components" / "help" / "UserGuidePanel.tsx"
    if 面板路径.exists():
        内容 = 面板路径.read_text(encoding="utf-8")
        rep.check(
            "fetchUserGuide(" in 内容,
            "代码: 手册面板真的去读手册",
        )
        rep.check(
            "dangerouslySetInnerHTML" not in 内容,
            "代码: 手册正文不直接当 HTML 插进去",
            "手册是 Markdown，转成 React 节点才安全",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/components/help/UserGuidePanel.tsx")

    顶栏路径 = root / "apps" / "desktop" / "src" / "components" / "layout" / "TopBar.tsx"
    if 顶栏路径.exists():
        内容 = 顶栏路径.read_text(encoding="utf-8")
        按钮 = 取按钮块(内容, "帮助")
        rep.check(按钮 != "", "代码: 顶栏有帮助按钮")
        if 按钮 != "":
            rep.check(
                "disabled" not in 按钮,
                "代码: 帮助按钮不是禁用态",
                "禁用态就等于没有入口",
            )
            rep.check("onClick" in 按钮, "代码: 帮助按钮点了有反应")
            打开 = re.search(r"set([A-Za-z一-鿿][\w一-鿿]*)\(true\)", 按钮)
            rep.check(
                打开 is not None,
                "代码: 帮助按钮点开的是面板状态",
                "按钮点了得有个状态变化，否则点了等于没点",
            )
            if 打开 is not None:
                rep.check(
                    f"open={{{打开.group(1)}}}" in 内容,
                    "代码: 帮助按钮打开的就是手册面板",
                    "按钮点开了别的东西，就不是手册入口",
                )
        rep.check(
            "<UserGuidePanel" in 内容,
            "代码: 顶栏渲染了手册面板",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/components/layout/TopBar.tsx")

    # —— 渲染器认不出的写法，手册不能用 ——
    渲染器路径 = root / "apps" / "desktop" / "src" / "app" / "markdown.tsx"
    if 渲染器路径.exists() and 手册路径.exists():
        渲染器 = 渲染器路径.read_text(encoding="utf-8")
        清单匹配 = re.search(r"export const 支持的写法 = \[(.*?)\]", 渲染器, re.S)
        清单 = re.findall(r"'([^']+)'", 清单匹配.group(1)) if 清单匹配 else []
        rep.check(len(清单) > 0, "代码: 渲染器声明了支持的写法清单")
        手册内容 = 手册路径.read_text(encoding="utf-8")
        for 写法 in 检测手册写法(手册内容):
            rep.check(
                写法 in 清单,
                f"手册: 「{写法}」在渲染器支持的清单里",
                "渲染器认不出的写法会被悄悄丢掉——用户看到的就不是手册",
            )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/app/markdown.tsx")

    # —— 文档别再说「手册没打包」「帮助是禁用态」——
    readme = files.get(README, "")
    guide = files.get(GUIDE, "")
    手册文本 = 手册路径.read_text(encoding="utf-8") if 手册路径.exists() else ""
    for 名称, 文本 in (("README", readme), ("调试手册", guide), ("用户手册", 手册文本)):
        rep.check(
            "用户手册还没打包进应用" not in 文本,
            f"{名称}: 不再说手册没打包进应用",
            "手册已经随包分发了，写着没打包就是假话",
        )
    rep.check(
        "顶栏的「帮助」入口仍是禁用态" not in readme,
        "README: 不再说帮助入口是禁用态",
    )
    rep.check(
        "顶栏「帮助」入口 | 禁用" not in guide,
        "调试手册: 不再说帮助入口是禁用的",
    )
    rep.check(
        "随应用打包" in 手册文本,
        "用户手册: 写明自己随应用打包",
    )


def 取函数体(文本: str, 标记: str) -> str:
    """截取某个函数体的文本（到下一个同缩进的函数为止）。

    为什么要单独截：**函数名出现在文件里不等于它在那个函数里**。
    比如「提取」这条路径里写了 `.confirm(`，八成是别处的确认逻辑
    被人误读成了自动写入。认的是函数体，不是全文。
    """
    起点 = 文本.find(标记)
    if 起点 < 0:
        return ""
    尾 = 文本[起点:]
    下一个 = 尾.find("\n    pub fn ")
    if 下一个 > 0:
        尾 = 尾[:下一个]
    return 尾


def 取顶层块(文本: str, 标记: str) -> str:
    """截取某个**顶层**项的文本（到下一个顶层项为止）。

    `取函数体` 只认四格缩进——那是 `impl` 里方法的缩进。
    顶层的 `pub fn` 用它截，截不准就会一路吞到文件末尾：
    后面函数的注释被算进来，检查也就跟着骗人
    （§5.2：全文搜会骗人，要精确定位就截块再查）。
    """
    起点 = 文本.find(标记)
    if 起点 < 0:
        return ""
    尾 = 文本[起点:]
    最短 = len(尾)
    for 前缀 in (
        "\npub fn ",
        "\nfn ",
        "\nimpl ",
        "\nstruct ",
        "\nenum ",
        "\nconst ",
        "\nstatic ",
        "\nuse ",
        "\nmod ",
        "\n#[",
    ):
        位置 = 尾.find(前缀, 1)
        if 位置 > 0:
            最短 = min(最短, 位置)
    return 尾[:最短]


def 取函数体按缩进(文本: str, 标记: str, 缩进: int) -> str:
    """截取某个函数的文本（到下一个**同缩进**的函数为止）。

    前端的函数写在组件里，缩进是两格——按两格截才截得准。
    """
    起点 = 文本.find(标记)
    if 起点 < 0:
        return ""
    尾 = 文本[起点:]
    前缀 = "\n" + " " * 缩进
    最短 = len(尾)
    for 词 in ("async function ", "function "):
        位置 = 尾.find(前缀 + 词, 1)
        if 位置 > 0:
            最短 = min(最短, 位置)
    return 尾[:最短]


def check_memory_extraction_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """记忆自动提取：规范、规则、运行时、命令与界面都要接上。

    依据 `docs/kernel.md` §2.2.5 与 §2.2.6。

    「自动提取允许、自动写入必须人工确认」这条承诺最容易变成假话：
    规范里画着「识别潜在记忆 → 生成候选」的流程图，代码里却只有
    用户手点的「生成记忆」按钮——系统自己一个候选也不产。

    守卫两头都抓：**只有规范没有实现**（假承诺）与
    **只有实现没有规范**（野路子）。规则名还要逐条对上，
    免得文档写一套、代码跑另一套。
    """
    print("\n[61] 记忆自动提取（规范 ↔ 规则 ↔ 接线）")

    kernel = files.get(KERNEL, "")
    提取节 = section_body(kernel, "### 2.2.6 记忆候选提取规则", "## 2.3 ")
    rep.check(
        提取节 != "",
        "docs/kernel.md: §2.2.6 写清自动提取的规则与边界",
        "规范里没有这一节，实现就没有对照的凭据",
    )

    # 规范里点名的规则，实现里必须逐条有。
    规则名 = [
        "显式记住",
        "偏好陈述",
        "长期要求",
        "项目背景",
        "工具上下文",
        "反复做法",
        "自述属性",
        "版本事实",
        "官方文档",
        "第三方陈述",
    ]
    for 名 in 规则名:
        rep.check(
            f"`{名}`" in 提取节,
            f"docs/kernel.md: §2.2.6 列出了规则 {名}",
            "规则表缺一条：实现里认的句式与文档对不上",
        )

    提取器 = root / "crates" / "vp-memory-runtime" / "src" / "extract.rs"
    if 提取器.exists():
        提取器内容 = 提取器.read_text(encoding="utf-8")
        for 名 in 规则名:
            rep.check(
                f'"{名}"' in 提取器内容,
                f"代码: 提取器里有规则 {名}",
                "规范里的规则在代码里找不到——文档与实现对不上",
            )
        rep.check(
            "外部事实" in 提取器内容,
            "代码: 提取器认得出外部事实",
            "§2.2.2 说记忆不承载可独立核验的外部事实",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-memory-runtime/src/extract.rs")

    运行时 = root / "crates" / "vp-memory-runtime" / "src" / "runtime.rs"
    if 运行时.exists():
        运行时内容 = 运行时.read_text(encoding="utf-8")
        提取函数 = 取函数体(运行时内容, "pub fn 从消息提取")
        rep.check(
            提取函数 != "",
            "代码: 记忆运行时有从消息提取的方法",
            "§4.4 写着记忆运行时负责记忆候选提取",
        )
        rep.check(
            ".confirm(" not in 提取函数,
            "代码: 提取只落候选，不自动确认",
            "提取路径里出现 confirm 就是自动写入了——§2.2.5 的红线",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-memory-runtime/src/runtime.rs")

    命令层 = root / "crates" / "vp-application" / "src" / "commands" / "memory_extract.rs"
    if 命令层.exists():
        命令层内容 = 命令层.read_text(encoding="utf-8")
        rep.check(
            "从会话提取" in 命令层内容,
            "代码: 命令层有从会话提取的入口",
        )
        rep.check(
            "confirm" not in 命令层内容,
            "代码: 提取命令不碰确认",
            "提取命令里出现 confirm 就是绕过人工确认",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/memory_extract.rs")

    壳 = root / "apps" / "desktop" / "src-tauri" / "src" / "memory.rs"
    if 壳.exists():
        壳内容 = 壳.read_text(encoding="utf-8")
        rep.check(
            "pub fn extract_memory_candidates(" in 壳内容,
            "代码: 桌面壳有提取候选的命令",
        )
        rep.check(
            "pub fn extract_memory_candidates_of(" in 壳内容,
            "代码: 桌面壳有提取候选的测试入口",
            "壳里的命令按惯例要带一个 *_of(&AppState)，测试才进得去",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/memory.rs")

    壳入口 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 壳入口.exists():
        rep.check(
            "memory::extract_memory_candidates" in 壳入口.read_text(encoding="utf-8"),
            "代码: 桌面壳注册了提取候选的命令",
            "命令没注册就是死命令，前端调不到",
        )

    契约 = root / "apps" / "desktop" / "contract" / "memory.json"
    if 契约.exists():
        契约内容 = 契约.read_text(encoding="utf-8")
        rep.check(
            "extract_memory_candidates" in 契约内容,
            "契约: memory.json 里有提取候选的命令名",
        )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/memory.json")

    前端服务 = root / "apps" / "desktop" / "src" / "services" / "memory.ts"
    if 前端服务.exists():
        前端服务内容 = 前端服务.read_text(encoding="utf-8")
        rep.check(
            "export async function extractMemoryCandidates(" in 前端服务内容,
            "代码: 前端有提取候选的服务",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/memory.ts")

    记忆页 = root / "apps" / "desktop" / "src" / "pages" / "memory" / "MemoryPage.tsx"
    if 记忆页.exists():
        记忆页内容 = 记忆页.read_text(encoding="utf-8")
        rep.check(
            "await extractMemoryCandidates(" in 记忆页内容,
            "代码: 记忆页真的调了提取",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
        rep.check(
            "提取候选" in 记忆页内容,
            "代码: 记忆页有提取的入口",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/memory/MemoryPage.tsx")

    界面规范 = files.get(UI, "")
    治理节 = section_body(界面规范, "## 4.5.4 记忆治理", "# 4.6 ")
    rep.check(
        "- 从会话提取候选。" in 治理节,
        "docs/ui.md: 记忆页要能从会话提取候选",
    )


def check_command_wiring_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """命令接线：契约 → 后端注册 → 前端 service 调用，三段都得在。

    规范里写着某个命令、契约文件里也留着它的键，但后端没注册、
    前端没调——这条链就断在中间，界面上的按钮点了没反应。
    守卫盯的正是**三段同时在**：契约 JSON 的 `commands` 表里有这个键、
    壳的 `generate_handler!` 里注册了这条命令、前端 service 真的调了。

    为什么不信「全文搜命令名」：**命令名出现在文件里不等于它在那一段里**。
    这里认的是契约表里的确切键值、注册清单里的确切条目、
    service 里 `contract.commands.<键>` 的调用点，以及命令层里的中文方法。

    凭据单独判一条：`get_provider_config` 的返回结构里不许有
    `api_key_ref` 字段，只有「配了没有」的布尔。
    **认键名不认子串**——`has_api_key_ref` 里就带着 `api_key_ref`，
    全文搜会把自己也搜出来。
    """
    print("\n[62] 命令接线（契约 ↔ 后端注册 ↔ 前端调用）")

    接线 = [
        {
            "命令": "delete_memory",
            "契约": "memory.json",
            "键": "delete",
            "模块": "memory",
            "服务": "memory.ts",
            "命令层方法": "删除记忆",
            "类型": "MemoryItem",
        },
        {
            "命令": "get_artifact",
            "契约": "studio.json",
            "键": "getArtifact",
            "模块": "studio",
            "服务": "studio.ts",
            "命令层方法": "读产物详情",
            "类型": "ArtifactDetail",
        },
        {
            "命令": "get_provider_config",
            "契约": "settings.json",
            "键": "getProviderConfig",
            "模块": "settings",
            "服务": "settings.ts",
            "命令层方法": "供应方详情",
            "类型": "ProviderConfigDetail",
        },
    ]

    kernel = files.get(KERNEL, "")
    命令分类节 = section_body(kernel, "## 9.1 Command 分类", "## 9.2 ")

    for 条 in 接线:
        命令 = 条["命令"]
        键 = 条["键"]
        模块 = 条["模块"]

        # 一、契约里有这个键，且指向这条命令。
        契约路径 = root / "apps" / "desktop" / "contract" / 条["契约"]
        契约命令: dict[str, str] = {}
        if 契约路径.exists():
            try:
                契约数据 = json.loads(契约路径.read_text(encoding="utf-8"))
                契约命令 = 契约数据.get("commands", {}) or {}
            except json.JSONDecodeError:
                契约命令 = {}
        else:
            rep.check(False, f"契约: 存在 apps/desktop/contract/{条['契约']}")
        rep.check(
            契约命令.get(键) == 命令,
            f"契约: {条['契约']} 里 {键} 指向 {命令}",
            "契约键与命令名对不上——前端按契约调，名字错了后端收不到",
        )

        # 二、后端注册了这条命令。
        注册文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
        注册清单 = 注册文件.read_text(encoding="utf-8") if 注册文件.exists() else ""
        rep.check(
            f"{模块}::{命令}," in 注册清单,
            f"后端: 壳注册了 {模块}::{命令}",
            "命令没进 generate_handler!——前端调了没人接",
        )

        # 三、壳里有命令本体，也有可测的 `_of` 函数。
        壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / f"{模块}.rs"
        壳内容 = 壳文件.read_text(encoding="utf-8") if 壳文件.exists() else ""
        rep.check(
            f"pub fn {命令}(" in 壳内容,
            f"壳: {模块}.rs 有 {命令} 命令",
        )
        rep.check(
            f"pub fn {命令}_of(" in 壳内容,
            f"壳: {模块}.rs 有 {命令}_of 可测函数",
        )

        # 四、命令层里有对应的业务方法（壳只转发，不写业务）。
        命令层文件 = root / "crates" / "vp-application" / "src" / "commands" / f"{模块}.rs"
        命令层内容 = 命令层文件.read_text(encoding="utf-8") if 命令层文件.exists() else ""
        rep.check(
            f"fn {条['命令层方法']}(" in 命令层内容,
            f"命令层: commands/{模块}.rs 有 {条['命令层方法']}",
            "壳里写了业务、命令层没有——分层就破了",
        )

        # 五、前端 service 真的调了这条命令。
        服务文件 = root / "apps" / "desktop" / "src" / "services" / 条["服务"]
        服务内容 = 服务文件.read_text(encoding="utf-8") if 服务文件.exists() else ""
        rep.check(
            f"contract.commands.{键}" in 服务内容,
            f"前端: services/{条['服务']} 调了 contract.commands.{键}",
            "契约里有键、前端没调——这条命令没有调用点",
        )

        # 六、前端有对应的数据类型（DTO 类型名保持英文）。
        # 类型可能写在 model.ts，也可能就在自己的 service 里——
        # 认的是「声明过这个接口」，不认它住在哪个文件。
        模型文件 = root / "apps" / "desktop" / "src" / "services" / "model.ts"
        模型内容 = 模型文件.read_text(encoding="utf-8") if 模型文件.exists() else ""
        rep.check(
            f"interface {条['类型']}" in (模型内容 + 服务内容),
            f"前端: 有 {条['类型']} 类型声明",
        )
        rep.check(
            条["类型"] in 服务内容,
            f"前端: services/{条['服务']} 用上了 {条['类型']}",
        )

        # 七、规范（docs/kernel.md）里点着这条命令。
        rep.check(
            命令 in 命令分类节,
            f"规范: docs/kernel.md §9.1 列出了 {命令}",
        )

    # 记忆删除的口径：删的是状态，不是行；事件类型跟「标记失效」区分得开。
    记忆节 = section_body(kernel, "## 4.4 Memory Runtime", "## 4.5 ")
    rep.check(
        "记忆删除。" in 记忆节,
        "规范: docs/kernel.md §4.4 写了记忆删除这项职责",
    )
    rep.check(
        "`deleted`" in 记忆节 and "级联删除" in 记忆节,
        "规范: docs/kernel.md §4.4 写明删除不物理删行、事件记 deleted",
        "删除的口径说不清，实现与规范就对不上",
    )

    # 产物详情：本体 + 溯源 + 内容摘要。
    溯源节 = section_body(kernel, "## 7.5 产物溯源", "# 8. ")
    rep.check(
        "get_artifact" in 溯源节 and "溯源" in 溯源节,
        "规范: docs/kernel.md §7.5 写明读产物详情给本体、溯源与内容摘要",
    )

    # 供应方详情：只给非密信息，凭据不出接口。
    凭据节 = section_body(kernel, "## 11.2 本地与远程推理边界", "# 12. ")
    rep.check(
        "get_provider_config" in 凭据节 and "非密" in 凭据节,
        "规范: docs/kernel.md §11.2 写明读供应方配置只给非密信息",
    )

    设置命令层 = root / "crates" / "vp-application" / "src" / "commands" / "settings.rs"
    设置内容 = 设置命令层.read_text(encoding="utf-8") if 设置命令层.exists() else ""
    结构起点 = 设置内容.find("pub struct ProviderConfigDetail")
    if 结构起点 < 0:
        rep.check(False, "代码: commands/settings.rs 有 ProviderConfigDetail 结构")
    else:
        结构 = 设置内容[结构起点:]
        结构尾 = 结构.find("\n}")
        结构 = 结构[:结构尾] if 结构尾 > 0 else 结构
        rep.check(
            "has_api_key_ref: bool" in 结构,
            "代码: ProviderConfigDetail 有 has_api_key_ref 布尔",
            "「配了没有」这个布尔不在，界面没法显示密钥状态",
        )
        # 认字段名，不认子串：has_api_key_ref 里就带着 api_key_ref。
        字段名 = re.findall(r"^\s*pub (\w+):", 结构, re.M)
        rep.check(
            "api_key_ref" not in 字段名,
            "代码: ProviderConfigDetail 没有 api_key_ref 字段",
            "密钥引用本身不该出接口——只能给「配了没有」",
        )


def check_events_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """事件机制：规范 ↔ 领域层 ↔ 契约 ↔ 前端，四段都得在，且每个都得真发过。

    依据 `docs/kernel.md` §9.2：长任务不能靠一次 Command 同步返回结果，
    过程靠事件说。这条链有五段：规范里的事件名清单、领域层的事件名常量、
    桌面端的契约文件、前端的订阅服务，以及**真正发出事件的地方**。

    为什么盯「真的发过」：事件名写进清单不等于有人发它。
    一个从头到尾没人发的事件，前端订了也是白订——
    界面上那个进度条永远不动，还没人知道是哪儿断了。

    恢复执行器也在这一组里查：它跟事件是一对。
    事件只负责通知，SQLite 里的任务状态才是恢复依据（§2.6.3），
    所以恢复那一套必须落在**状态与步骤**上，不能靠重放事件。
    """
    print("\n[63] 事件机制与恢复执行器")

    kernel = files.get(KERNEL, "")

    # 一、规范里的事件名清单。
    事件节 = section_body(kernel, "## 9.2 Event 分类", "# 10. ")
    # 清单在 ```text 代码块里：只认那块。
    # 整节里搜会把「kebab-case」这类说明文字也当成事件名。
    清单块 = ""
    if "```text" in 事件节:
        块尾 = 事件节.split("```text", 1)[1]
        清单块 = 块尾.split("```", 1)[0] if "```" in 块尾 else 块尾
    规范事件 = sorted(set(re.findall(r"\b[a-z][a-z0-9]+(?:-[a-z0-9]+)+\b", 清单块)))
    rep.check(
        len(规范事件) == 21,
        f"规范: docs/kernel.md §9.2 列了 21 个事件名（实际 {len(规范事件)} 个）",
        "事件名是 SSOT：数量变了，领域层与契约文件都要跟着变",
    )

    # 二、领域层的事件名常量。
    领域文件 = root / "crates" / "vp-domain" / "src" / "events.rs"
    领域内容 = 领域文件.read_text(encoding="utf-8") if 领域文件.exists() else ""
    常量名到值: dict[str, str] = {}
    for 中文名, 值 in re.findall(r'pub const (\S+): &str = "([^"]+)";', 领域内容):
        常量名到值[中文名] = 值
    领域事件 = sorted(常量名到值.values())
    rep.check(
        领域事件 == 规范事件,
        "领域: vp-domain 的事件名清单与 docs/kernel.md §9.2 一致",
        f"领域有 {len(领域事件)} 个、规范有 {len(规范事件)} 个："
        + "、".join(sorted(set(领域事件) ^ set(规范事件))[:5]),
    )
    rep.check(
        "pub const 全部: &[&str]" in 领域内容,
        "领域: vp-domain 有「全部事件名」清单供守卫核对",
    )

    # 三、桌面端契约文件。
    契约路径 = root / "apps" / "desktop" / "contract" / "events.json"
    契约事件: list[str] = []
    if 契约路径.exists():
        try:
            契约事件 = json.loads(契约路径.read_text(encoding="utf-8")).get("events", [])
        except json.JSONDecodeError:
            契约事件 = []
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/events.json")
    rep.check(
        sorted(契约事件) == 规范事件,
        "契约: contract/events.json 的事件名与 docs/kernel.md §9.2 一致",
        "前端按契约订事件，对不上就订了个不存在的名字",
    )

    # 四、前端订阅服务。
    服务文件 = root / "apps" / "desktop" / "src" / "services" / "events.ts"
    服务内容 = 服务文件.read_text(encoding="utf-8") if 服务文件.exists() else ""
    rep.check(
        "contract.events" in 服务内容,
        "前端: services/events.ts 从契约文件取事件名",
        "前端自己抄一份事件名，契约改了它不知道",
    )
    rep.check(
        "订阅事件" in 服务内容 and "退订" in 服务内容,
        "前端: services/events.ts 有订阅与退订",
        "页面卸下不退订，回调会一直挂在旧页面上",
    )

    # 五、桌面壳把事件发出去。
    壳事件文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "events.rs"
    壳事件内容 = 壳事件文件.read_text(encoding="utf-8") if 壳事件文件.exists() else ""
    rep.check(
        "impl 事件发布器 for" in 壳事件内容,
        "壳: src-tauri/src/events.rs 实现了事件发布口",
    )
    rep.check(
        ".emit(" in 壳事件内容,
        "壳: 事件发布口真的把事件 emit 出去",
    )
    rep.check(
        "事件只负责通知" in 事件节,
        "规范: docs/kernel.md §9.2 写明事件只负责通知",
    )

    # 六、每个事件都得有人真的发它。
    发事件的源: list[str] = []
    for 目录 in ("crates", "apps/desktop/src-tauri/src"):
        根 = root / 目录
        if not 根.exists():
            continue
        for 源文件 in 根.rglob("*.rs"):
            if 源文件.name == "events.rs" and 源文件.parent.name == "vp-domain":
                continue
            发事件的源.append(源文件.read_text(encoding="utf-8"))
    全部源码 = "\n".join(发事件的源)
    for 中文名, 值 in sorted(常量名到值.items()):
        rep.check(
            f"事件名::{中文名}" in 全部源码,
            f"代码: 事件 {值} 有地方真的发（事件名::{中文名}）",
            "没人发这个事件，界面订了也是白订",
        )

    # 七、恢复执行器：五选一，且落在状态与步骤上。
    恢复文件 = root / "crates" / "vp-task-runtime" / "src" / "recovery.rs"
    恢复内容 = 恢复文件.read_text(encoding="utf-8") if 恢复文件.exists() else ""
    rep.check(
        "pub fn decide_recovery" in 恢复内容,
        "代码: vp-task-runtime 有恢复决策 decide_recovery",
    )
    for 变体 in ("Finished", "Resume", "Retry", "NeedsHuman", "ExternalUnknown"):
        rep.check(
            变体 in 恢复内容,
            f"代码: 恢复决策有 {变体} 分支",
            "五选一少一个分支，任务就落不进任何一条路",
        )
    工作流文件 = root / "crates" / "vp-application" / "src" / "workflows" / "recovery.rs"
    工作流内容 = 工作流文件.read_text(encoding="utf-8") if 工作流文件.exists() else ""
    rep.check(
        "pub fn 扫描" in 工作流内容 and "pub fn 执行" in 工作流内容,
        "代码: workflows/recovery.rs 有扫描与执行两件事",
        "只扫描不执行，扫出来也没人动",
    )
    恢复规范 = section_body(kernel, "### 2.6.3 任务恢复", "## 2.7 ")
    for 决策 in ("finished", "resume", "retry", "needs_human", "external_unknown"):
        rep.check(
            决策 in 恢复规范,
            f"规范: docs/kernel.md §2.6.3 写了 {决策} 这条恢复决策",
        )
    rep.check(
        "幂等" in 恢复规范 and "pending" in 恢复规范,
        "规范: docs/kernel.md §2.6.3 写明重试要退回 pending 且退回是幂等的",
    )

    # 步骤退回：已经是 pending 的也要能再退一次。
    步骤文件 = root / "crates" / "vp-domain" / "src" / "task" / "step.rs"
    步骤内容 = 步骤文件.read_text(encoding="utf-8") if 步骤文件.exists() else ""
    rep.check(
        re.search(
            r"StepStatus::Pending\s*\|\s*StepStatus::Running\s*\|\s*StepStatus::Failed",
            步骤内容,
        )
        is not None,
        "代码: TaskStep::reset 允许退回 pending/running/failed 三态",
        "恢复流程先退一次、重跑时再退一次——第二次退了会报错，"
        "恢复出来的任务一跑就砸",
    )


def check_runtime_behavior_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """运行时一致性：人格禁语检查、内容中间层、多模态任务，三件事都得落地。

    这三条都写在规范里，但规范写「要」不等于运行时真的做。
    守卫盯的是**规范说了，代码里也得有对应的调用**——
    特别是人格一致性检查：它以前只停在文档里，运行时没人调。

    `content_ir_id` 同理：快照里那一栏以前永远是空的，
    说它是「预留」等于说它没实现。现在多模态表达真的用它了，
    规范与实现都得跟着变。
    """
    print("\n[64] 运行时一致性（禁语检查、内容中间层、多模态任务）")

    kernel = files.get(KERNEL, "")

    # 一、人格一致性检查真的在运行时。
    人格文件 = root / "crates" / "vp-persona-runtime" / "src" / "runtime.rs"
    人格内容 = 人格文件.read_text(encoding="utf-8") if 人格文件.exists() else ""
    rep.check(
        "pub fn 检查产出" in 人格内容,
        "代码: PersonaRuntime 有检查产出这一步",
        "§2.1.3 第 6 条要求做一致性检查——运行时没人调它就等于没有",
    )
    智能体文件 = root / "crates" / "vp-agent-runtime" / "src" / "runtime.rs"
    智能体内容 = 智能体文件.read_text(encoding="utf-8") if 智能体文件.exists() else ""
    rep.check(
        "检查产出(" in 智能体内容,
        "代码: AgentRuntime 调了人格一致性检查",
        "检查做出来了却没人调用，等于没做",
    )
    rep.check(
        "Consistency(String)" in 智能体内容,
        "代码: AgentError 有 Consistency 分支",
        "违规的产出没有单独的失败理由，界面看不出是哪里出的问题",
    )
    人格机制节 = section_body(kernel, "### 2.1.3 人格运行机制", "## 2.2 ")
    rep.check(
        "禁语" in 人格机制节 and "最后一步" in 人格机制节,
        "规范: docs/kernel.md §2.1.3 写明查禁语、且只查最后一步",
    )

    # 二、content_ir_id 不再是「预留」。
    快照节 = section_body(kernel, "## 7.3 执行上下文快照", "## 7.4 ")
    rep.check(
        "content_ir_id" in 快照节 and "预留" not in 快照节,
        "规范: docs/kernel.md §7.3 的 content_ir_id 不再是「预留」",
        "多模态表达已经真的用它了，还写着预留，实现与规范就对不上",
    )
    rep.check(
        "单体模态留空" in 快照节,
        "规范: docs/kernel.md §7.3 写清单体模态这一栏留空",
    )
    多模态文件 = root / "crates" / "vp-application" / "src" / "services" / "multimodal.rs"
    多模态内容 = 多模态文件.read_text(encoding="utf-8") if 多模态文件.exists() else ""
    rep.check(
        "content_ir_id: Some(" in 多模态内容,
        "代码: 多模态表达把 IR 标识写进执行上下文快照",
    )
    rep.check(
        "pub content_ir_id: Option<String>" in 智能体内容,
        "代码: ExecutionRequest 带 content_ir_id",
    )

    # 三、多模态表达也是一个任务。
    rep.check(
        'pub const 多模态任务类型: &str = "multimodal"' in 多模态内容,
        "代码: 多模态表达有自己的任务类型",
    )
    rep.check(
        "多模态表达也是一个任务" in section_body(kernel, "## 5.2 创作执行流程", "## 5.3 "),
        "规范: docs/kernel.md §5.2 写明多模态表达也是一个任务",
    )


def main() -> int:
    ap = argparse.ArgumentParser(description="v-people 文档一致性校验")
    ap.add_argument("--cross", action="store_true", help="追加跨文档契约检查")
    ap.add_argument("--files", default=".", help="文档所在目录（默认仓库根）")
    args = ap.parse_args()

    root = Path(args.files).resolve()
    wanted = [KERNEL, UI, SINGLE, ALIGN, README, GUIDE]
    files: dict[str, str] = {}
    missing: list[str] = []
    for name in wanted:
        p = root / name
        if p.exists():
            files[name] = load(p)
        else:
            missing.append(name)

    if missing:
        print(f"缺少文档: {', '.join(missing)}")
        return 1

    rep = Report()
    print(f"v-people 文档一致性校验 —— {root}")
    check_self_consistency(files, rep)
    check_legacy_gone(root, files, rep)
    if args.cross:
        check_cross_document(files, rep)
        check_sql_schema(root, files, rep)
        check_multimodal_contract(files, rep)
        check_multimodal_ui_contract(files, rep)
        check_capability_wiring_contract(files, rep)
        check_execution_options_contract(files, rep)
        check_home_contract(files, rep)
        check_p6_contract(files, rep)
        check_m7_contract(root, files, rep)
        check_upgrade_contract(files, rep)
        check_topbar_contract(files, rep)
        check_builtin_skills_contract(root, files, rep)
        check_source_encoding(root, rep)
        check_v1_delivery_contract(root, files, rep)
        check_real_provider_contract(root, files, rep)
        check_platform_provider_contract(root, files, rep)
        check_credentials_contract(root, files, rep)
        check_provider_site_contract(root, files, rep)
        check_diagnostic_bundle_contract(root, files, rep)
        check_backup_package_contract(root, files, rep)
        check_ops_hygiene_contract(root, files, rep)
        check_keychain_contract(root, files, rep)
        check_vector_retrieval_contract(root, files, rep)
        check_rerank_contract(root, files, rep)
        check_setup_persona_contract(root, files, rep)
        check_main_screen_contract(root, files, rep)
        check_skill_precipitation_contract(root, files, rep)
        check_tool_catalog_contract(root, files, rep)
        check_skill_detail_contract(root, files, rep)
        check_skill_default_disabled_contract(root, files, rep)
        check_tool_registry_contract(root, files, rep)
        check_tool_settings_contract(root, files, rep)
        check_skill_pick_rule_contract(root, files, rep)
        check_skill_choice_contract(root, files, rep)
        check_empowerment_loop_contract(root, files, rep)
        check_main_truth_contract(root, files, rep)
        check_rollback_target_contract(root, files, rep)
        check_verification_layers_contract(root, files, rep)
        check_settings_skill_contract(root, files, rep)
        check_tool_version_contract(root, files, rep)
        check_execution_versions_contract(root, files, rep)
        check_memory_governance_contract(root, files, rep)
        check_evolution_governance_contract(root, files, rep)
        check_remaining_wiring_contract(root, files, rep)
        check_product_positioning_contract(root, files, rep)
        check_executor_contract(root, files, rep)
        check_executor_gates_contract(root, files, rep)
        check_executor_ui_contract(root, files, rep)
        check_wechat_publish_contract(root, files, rep)
        check_user_guide_contract(root, files, rep)
        check_contributing_guide_contract(root, files, rep)
        check_user_guide_packaging_contract(root, files, rep)
        check_memory_extraction_contract(root, files, rep)
        check_command_wiring_contract(root, files, rep)
        check_events_contract(root, files, rep)
        check_runtime_behavior_contract(root, files, rep)
        check_tts_contract(root, files, rep)
        check_skeleton_shape_contract(root, files, rep)
        check_creation_channels_contract(root, files, rep)
        check_creation_tool_catalog_contract(root, files, rep)
        check_creation_skill_contract(root, files, rep)
        check_works_directory_contract(root, files, rep)
        check_skill_permission_backfill_contract(root, files, rep)
        check_skill_seeding_order_contract(root, files, rep)
        check_creation_skill_workflow_contract(root, files, rep)
        check_asset_protocol_contract(root, files, rep)
        check_test_interpreter_contract(root, files, rep)
        check_engine_contract(root, files, rep)
        check_voice_params_contract(root, files, rep)
        check_voice_asset_save_contract(root, files, rep)
        check_identity_export_contract(root, files, rep)
        check_tool_quota(root, files, rep)
        check_user_tools(root, files, rep)
        check_local_model(root, files, rep)
        check_setup_guide_and_status(root, files, rep)
        check_persona_asset_version_contract(root, files, rep)
        check_markdown_body_contract(root, files, rep)
        check_artifact_lineage_contract(root, files, rep)
        check_verification_detail_contract(root, files, rep)
        check_semantic_verification_contract(root, files, rep)
        check_no_conflict_markers(root, rep)
        check_guard_has_own_tests(root, rep)
        check_guard_tests_run_in_ci(root, rep)
        check_task_lookup_contract(root, files, rep)
        check_platform_target_contract(root, files, rep)
        check_engine_contract_contract(root, files, rep)
        check_interpreter_single_source_contract(root, files, rep)
        check_work_layout_contract(root, files, rep)
        check_exit_code_contract(root, files, rep)
        check_docs_tree_contract(root, files, rep)
        check_tree_rules_contract(root, files, rep)
        check_wechat_limits_contract(root, files, rep)
        check_content_contract_limits_contract(root, files, rep)
        check_episode_shape_contract(root, files, rep)
        check_model_schema_contract(root, files, rep)
        check_tier_vocabulary_contract(root, files, rep)
        check_skeleton_shape_vocabulary_contract(root, files, rep)
        check_subtitle_width_contract(root, files, rep)
        check_terminology_contract(root, files, rep)
        check_repo_position_contract(root, files, rep)
        check_repo_root_layout_contract(root, files, rep)
        check_single_roadmap_contract(files, rep)
        check_no_milestone_ledger_contract(files, rep)
        check_cross_reference_budget_contract(root, files, rep)
        check_kernel_runtime_alignment_contract(root, files, rep)
        check_artifact_registration_contract(root, files, rep)
        check_context_freeze_contract(root, files, rep)
        check_side_effect_contract(root, files, rep)
        check_external_submission_contract(root, files, rep)
        check_rerun_attempt_contract(root, files, rep)
        check_plan_dependency_contract(root, files, rep)
        check_plan_approval_contract(root, files, rep)
        check_parallel_branch_contract(root, files, rep)
        check_irreversible_confirm_contract(root, files, rep)
        check_capability_catalog_contract(root, files, rep)
        check_empty_state_contract(root, files, rep)
    else:
        print("\n(跨文档契约检查未启用；加 --cross 启用)")
    return rep.summary()


def check_tts_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """语音合成适配器：密钥从组合根来、没配就说没配、替换不碰原稿。

    依据 `docs/kernel.md` §2.5.4（语音合成适配器的契约）。

    盯四件事：
    - **密钥不进适配器**：适配器不读环境变量、不读钥匙串——「密钥从哪来」
      是组合根的事。同一条 crate 里不该有一种「适配器自己找密钥」的例外。
    - **没配与配错要分开**：没配显示「未启用（未配置音色）」，配错要报出原因。
      把配错显示成「未启用」就是拿假值充数（`AGENTS.md` §9.1）。
    - **替换只作用于送进引擎的文本**：口播稿、字幕表一个字都不改；
      且「一行」这类词只在独立成词时才换。
    - **音频要验头**：十六进制解码只验「是 hex」，base64 载荷恰好全是
      hex 合法字符时会静默解成错字节。
    """
    print("\n[65] 语音合成（密钥从组合根来、没配就说没配、替换不碰原稿）")
    kernel = files.get(KERNEL, "")

    # 规范：§2.5.4 得在，且得说清那四件事。
    rep.check(
        "### 2.5.4 语音合成适配器的契约" in kernel,
        "规范: docs/kernel.md 有 §2.5.4 语音合成适配器的契约",
    )
    契约 = section_body(kernel, "### 2.5.4 语音合成适配器的契约", "## 2.6 ")
    rep.check("密钥从组合根来" in 契约, "规范: §2.5.4 写了密钥从组合根来")
    rep.check("没配就说没配" in 契约, "规范: §2.5.4 写了没配就说没配")
    rep.check(
        "替换只在独立成词时做" in 契约,
        "规范: §2.5.4 写了替换只在独立成词时做",
    )
    rep.check("返回的音频要验头" in 契约, "规范: §2.5.4 写了返回的音频要验头")

    # 适配器：接口 + MiniMax 实现 + 两个入口。
    适配 = root / "crates" / "vp-provider" / "src" / "tts.rs"
    if 适配.exists():
        内容 = 适配.read_text(encoding="utf-8")
        rep.check("pub trait TtsAdapter" in 内容, "代码: 有语音合成适配器接口")
        rep.check("pub struct MiniMaxTts" in 内容, "代码: 有 MiniMax 语音合成实现")
        rep.check(
            "pub fn 选音色供应方按" in 内容,
            "代码: 有按显式配置选供应方的入口",
        )
        rep.check("pub fn 解十六进制" in 内容, "代码: 有十六进制解码")
        rep.check(
            "缺少密钥" in 内容,
            "代码: 构造器拒空白密钥",
            "空白密钥在构造时就拒，与同层其它供应方同一契约",
        )
        rep.check(
            "std::env::var" not in 内容,
            "代码: 适配器不读环境变量",
            "密钥从哪来是组合根的事，不是适配器的事",
        )
        rep.check(
            '"***"' in 内容,
            "代码: 配置的调试输出遮住密钥",
            "密钥原文不能出现在诊断信息里",
        )
        rep.check(
            '"<隐藏>"' in 内容,
            "代码: 供应方的调试输出遮住密钥",
            "密钥原文不能出现在诊断信息里",
        )
        rep.check(
            "独立成词才替换" in 内容 and "复合前缀" in 内容,
            "代码: 多音字替换只在独立成词时做",
        )
        # 这两条钉的是口径本身，不是「有这个常量」：
        # 把「一行」从独立成词表里拿掉，规则就反了。
        rep.check(
            '独立成词才替换: [&str; 1] = ["一行"]' in 内容,
            "代码: 独立成词的词照抄 aiv 口径",
            "「一行」在表里，空表等于把规则反了",
        )
        rep.check(
            '复合前缀: &str = "每哪同这那某上好另第整"' in 内容,
            "代码: 复合前缀照抄 aiv 口径",
            "前缀表变了，「每一行」就会被替换",
        )
        rep.check(
            "pub fn 选音色供应方按(配置: 音色配置) -> Result<Option<Box<dyn TtsAdapter>>, ProviderError>"
            in 内容,
            "代码: 选供应方分得清「没配」与「配错」",
            "配错了要报出原因，不能显示成「未启用」",
        )
        rep.check(
            ".text =" not in 内容,
            "代码: 适配器不改口播稿本身",
            "替换只作用于送进引擎的文本",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/tts.rs")

    # 释放：调用方得能拿到入口。
    库 = root / "crates" / "vp-provider" / "src" / "lib.rs"
    if 库.exists():
        内容 = 库.read_text(encoding="utf-8")
        rep.check(
            "pub use tts::" in 内容 and "选音色供应方按" in 内容,
            "代码: vp-provider 释放了语音合成适配器",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/lib.rs")


def check_skeleton_shape_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """骨架的形状判据：规范里那几条，代码里也得一条不少。

    依据 `docs/superpowers/specs/2026-12-03-数字创作人-design.md` §8.2.1
    的规则表（照抄 aiv 的 `pyv/skeleton.py` 与 `pyv/derive.py`）。

    盯三件事：

    - **每段都要有 `visual`**：aiv 的 `_segment_visual()` 没它就抛
      「段 X 没有 visual」。这一条**以前没人查**——平台的体检只在
      `visual` **存在**时才查它的形状，于是「压根没有 visual」漏了过去，
      要到出片中途才炸（那时配音的钱已经花掉了）。
    - **判据只有一份**：形状是**领域层**的属性
      （`vp-domain` 的 `骨架::体检()`），应用层只许调它，
      不许自己再实现一遍——两份判据以后一定会漂。
    - **平台自己先体检**：骨架交给 aiv 之前，平台得先自己体检一遍；
      别用「aiv 会报错」当校验手段。
    """
    print("\n[66] 骨架形状（规范说 aiv 会炸的，平台得先炸）")

    设计 = root / "docs" / "superpowers" / "specs" / "2026-12-03-数字创作人-design.md"
    if 设计.exists():
        内容 = 设计.read_text(encoding="utf-8")
        rep.check(
            "每一段都必须有 `visual`" in 内容,
            "规范: 设计文档 §8.2.1 写了每段都要有 visual",
        )
        rep.check(
            "`_segment_visual()`" in 内容,
            "规范: §8.2.1 那条规矩点出了 aiv 的出处",
            "出处要能让人自己去核——不然规矩没人信",
        )
    else:
        rep.check(False, "代码: 存在 docs/superpowers/specs/2026-12-03-数字创作人-design.md")

    # 领域层：判据住这儿。
    领域 = root / "crates" / "vp-domain" / "src" / "creation" / "skeleton.rs"
    if 领域.exists():
        内容 = 领域.read_text(encoding="utf-8")
        rep.check(
            "缺视觉" in 内容,
            "代码: 骨架错误里有「缺视觉」这一条",
            "aiv 的 derive 没 visual 就抛——平台也得有对应的一条",
        )
        rep.check(
            "段.visual.is_none()" in 内容,
            "代码: 骨架体检查「段压根没有 visual」",
            "这一条以前漏了：要到出片中途才炸",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/creation/skeleton.rs")

    # 应用层：只许调领域层那份判据。
    应用 = (
        root
        / "crates"
        / "vp-application"
        / "src"
        / "services"
        / "creation"
        / "skeleton_writer.rs"
    )
    if 应用.exists():
        内容 = 应用.read_text(encoding="utf-8")
        rep.check(
            "骨架.体检(" in 内容,
            "代码: 骨架生成器调的是领域层那份体检",
            "形状判据是领域的属性，两份判据以后一定会漂",
        )
        rep.check(
            "定路径(" in 内容,
            "代码: 骨架的路径由平台定",
            "模型不知道母稿相对路径与期目录，瞎猜的路径比没有更糟",
        )
        rep.check(
            "骨架名: &str" in 内容,
            "代码: 骨架写盘用的是给定的骨架名",
            "骨架叫什么由 aiv 的期目录形状说了算（§2.12.6）——"
            "在这儿写死，就是又造一个漂移源",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation/skeleton_writer.rs")


# ---------------------------------------------------------------- 创作三通道
#
# 「数字创作人」这一支的七个判据（Task 17）。
#
# **为什么这七个要盯**：创作这条流水线是**规范、代码、文档各写一份**的地方——
# 通道清单在 `docs/kernel.md` §2.9.1，工具目录在 `vp-domain`，工作流在
# `vp-application`，作品目录在四份文档与 `vp-storage`。任一处改了，
# 别处不会响——而这条流水线一跑就是三步、每步都可能写坏东西。


def check_creation_channels_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """通道清单：`docs/kernel.md` §2.9.1 里那三条通道，权限要写对。

    **权限写错比通道写错更糟**：权限闸查的就是这张表，
    通道要 `execute` 而清单里只写 `write`，那条通道就永远跑不了。
    """
    print("\n[67] 创作通道清单（规范与代码各有一份，得对得上）")

    正文 = section_body(files[KERNEL], "### 2.9.1", "## 2.10")
    期望 = [
        ("draft.write", ["write"]),
        ("aid.compile", ["write"]),
        ("aiv.render", ["write", "execute"]),
    ]
    for 名称, 权限 in 期望:
        行 = next(
            (行 for 行 in 正文.split("\n") if 行.startswith(f"| `{名称}` |")),
            "",
        )
        rep.check(
            行 != "",
            f"规范: §2.9.1 的通道清单里有 {名称}",
            "三条创作通道是内置的，清单里少一条就有一类动作没法授权",
        )
        if 行 == "":
            continue
        格 = [格.strip() for 格 in 行.strip().strip("|").split("|")]
        权限格 = 格[2] if len(格) > 2 else ""
        for 一项 in 权限:
            rep.check(
                一项 in 权限格,
                f"规范: §2.9.1 里 {名称} 的权限含 {一项}",
                f"实际写的是「{权限格}」——权限闸查的就是这一格",
            )


def check_creation_tool_catalog_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """内置工具目录：那三个通道得在目录里，权限也得对。

    **目录里没有 = 技能的工作流引用它会早失败**——沉淀出来的技能
    要是调了个不存在的工具，跑到那一步才炸。
    """
    print("\n[68] 内置工具目录里的三条创作通道")

    路径 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    期望 = [
        ("母稿工具名", "draft.write", ["write"]),
        ("图文工具名", "aid.compile", ["write"]),
        ("成片工具名", "aiv.render", ["write", "execute"]),
    ]
    for 常量, 工具名, 权限 in 期望:
        rep.check(
            re.search(rf"pub const {常量}:\s*&str\s*=\s*\"{re.escape(工具名)}\"", 内容) is not None,
            f"代码: {常量} 就是 {工具名}",
        )
        条目 = re.search(
            rf"名称:\s*{常量}.*?权限:\s*&\[(.*?)\]",
            内容,
            re.DOTALL,
        )
        rep.check(
            条目 is not None,
            f"代码: 内置工具目录里有 {工具名} 的权限声明",
            "目录里没有它，技能引用它会早失败",
        )
        if 条目 is None:
            continue
        for 一项 in 权限:
            rep.check(
                f'"{一项}"' in 条目.group(1),
                f"代码: {工具名} 的权限含 {一项}",
                f"实际声明的是 {条目.group(1)}",
            )


def check_creation_skill_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """`creation` 技能：工作流的三个工具依次是那三步。

    **次序也是契约**：三步是流水线，顺序反了母稿还没写就出片。
    """
    print("\n[69] creation 技能的工作流")

    路径 = root / "crates" / "vp-application" / "src" / "commands" / "skill.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/skill.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    片段 = re.search(
        r'"creation",\s*"[^"]*",\s*"[^"]*",\s*r#"(.*?)"#',
        内容,
        re.DOTALL,
    )
    rep.check(
        片段 is not None,
        "代码: 内置技能里有 creation",
        "没有这条技能，用户点一下起不了流水线",
    )
    if 片段 is None:
        return
    try:
        工作流 = json.loads(片段.group(1))
    except json.JSONDecodeError as 错:
        rep.check(False, "代码: creation 的工作流是合法 JSON", str(错))
        return
    工具 = [步.get("tool") for 步 in 工作流.get("steps", [])]
    rep.check(
        工具 == ["draft.write", "aid.compile", "aiv.render"],
        "代码: creation 的三步依次是写母稿、图文编译、成片",
        f"实际是 {工具}",
    )


def check_works_directory_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """作品目录 `data/works/`：四份文档的树里都有，代码里也建得出来。

    **四份文档的树是同一个事实的四处抄写**——抄漏一处，
    照那份文档找作品的人会扑空。
    """
    print("\n[70] 作品目录 data/works")

    树 = re.compile(r"(?m)^[│\s├└─]*works/")
    文档清单 = [
        (KERNEL, files[KERNEL]),
        ("docs/user-guide.md", (root / "docs" / "user-guide.md").read_text(encoding="utf-8")),
        (GUIDE, files[GUIDE]),
        (SINGLE, files[SINGLE]),
    ]
    for 名字, 正文 in 文档清单:
        rep.check(
            树.search(正文) is not None,
            f"规范: {名字} 的数据目录树里有 works/",
            "作品根得在树里——母稿、身份契约、期节目录都在它下面",
        )

    路径 = root / "crates" / "vp-storage" / "src" / "bootstrap.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 crates/vp-storage/src/bootstrap.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    rep.check(
        re.search(r'WORKS_DIRECTORY:\s*&str\s*=\s*"works"', 内容) is not None,
        "代码: bootstrap 里有 WORKS_DIRECTORY 常量",
    )
    rep.check(
        re.search(r"DATA_DIRECTORIES:[^;]*WORKS_DIRECTORY", 内容) is not None,
        "代码: DATA_DIRECTORIES 里有作品目录这一项",
        "没有它，作品目录不会被创建——第一次创作就会写不进去",
    )


def check_skill_permission_backfill_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """权限补写：「空」是哪几种，文档里要写全。

    **这条语义是代码里已经这么判的**（Task 6 的修复轮 R1）。
    文档不写准，将来照着文档实现的人会退回「只看文本是不是空串」的老写法，
    `[]` 的老装机就补不上权限，P10 复发。
    """
    print("\n[71] 权限补写的语义写准了")

    正文 = section_body(files[KERNEL], "## 4.6 Governance Runtime", "## 4.7")
    行们 = 正文.split("\n")
    起点 = next(
        (序 for 序, 行 in enumerate(行们) if "权限为空时补写" in 行),
        -1,
    )
    rep.check(
        起点 >= 0,
        "规范: §4.6 写了已有技能只在权限为空时补写",
    )
    if 起点 < 0:
        return
    # **看的是那一段，不只是那一行**：「空」有几种写在紧跟着的几行里。
    段 = [行们[起点]]
    for 行 in 行们[起点 + 1 :]:
        if 行.strip() == "":
            break
        段.append(行)
    那句 = "\n".join(段)
    rep.check(
        "None" in 那句 or "没有权限" in 那句,
        "规范: §4.6 写明「没有权限（None）」也算空",
    )
    rep.check(
        "空串" in 那句,
        "规范: §4.6 写明空串也算空",
    )
    rep.check(
        "`[]`" in 那句,
        "规范: §4.6 写明空数组 `[]` 也算空",
        "少了这一种，老装机（权限写成 `[]`）就补不上权限",
    )
    rep.check(
        "解析" in 那句 and "不动" in 那句,
        "规范: §4.6 写明解析不出来就不动",
        "证不出是空就动它，是把别人的东西改掉",
    )


def check_skill_seeding_order_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """种技能要排在种工具前面。

    **种子那一刻注册表里还没有那三条通道**，`工具权限` 的兜底
    （退回内置工具目录）才是必须的。顺序反了，内置技能的权限算不出来。
    """
    print("\n[72] 种技能的顺序")

    路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/lib.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    # **找的是那两次调用，不是注释**：注释里也写着「种下内置技能」，
    # 按名字全文搜会先命中注释，顺序反了也照样绿。
    种技能 = 内容.find("种下内置技能(&")
    种工具 = 内容.find("种下内置工具(&")
    rep.check(种技能 >= 0, "代码: 启动时种下内置技能")
    rep.check(种工具 >= 0, "代码: 启动时种下内置工具")
    if 种技能 >= 0 and 种工具 >= 0:
        rep.check(
            种技能 < 种工具,
            "代码: 种技能排在种工具前面",
            "顺序反了，内置技能的权限算不出来（注册表那时还是空的）",
        )


def check_creation_skill_workflow_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """`docs/kernel.md` §4.2 那张表与代码里的工作流，两边要一样。

    **这张表和那段工作流各写各的**，改了一边另一边不会响——
    文档说成片那一步用的是 `aiv.render`，代码里换成别的，界面照旧跑，
    跑出来的东西却不是文档说的那个。
    """
    print("\n[73] creation 那张表与工作流一致")

    正文 = section_body(files[KERNEL], "### creation 技能", "## 4.3")
    表里的工具: list[str] = []
    for 行 in 正文.split("\n"):
        格 = [格.strip() for 格 in 行.strip().strip("|").split("|")] if 行.startswith("|") else []
        if len(格) >= 2 and 格[1].startswith("`"):
            表里的工具.append(格[1].strip("`"))
    rep.check(
        表里的工具 == ["draft.write", "aid.compile", "aiv.render"],
        "规范: §4.2 的表里三步依次是那三个工具",
        f"实际是 {表里的工具}",
    )

    路径 = root / "crates" / "vp-application" / "src" / "commands" / "skill.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/skill.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    片段 = re.search(
        r'"creation",\s*"[^"]*",\s*"[^"]*",\s*r#"(.*?)"#',
        内容,
        re.DOTALL,
    )
    if 片段 is None:
        rep.check(False, "代码: 内置技能里有 creation")
        return
    工作流 = json.loads(片段.group(1))
    代码里的工具 = [步.get("tool") for 步 in 工作流.get("steps", [])]
    rep.check(
        代码里的工具 == 表里的工具,
        "规范与代码: §4.2 的表与 creation 的工作流逐项一致",
        f"表里是 {表里的工具}，代码里是 {代码里的工具}",
    )


def check_asset_protocol_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """资产协议：配置、特性、规范，三处得对得上。

    **这是编译期的一道坎，不是运行时**：Tauri 的构建脚本拿
    `tauri.conf.json` 里的允许清单跟 `Cargo.toml` 里启用的特性对照，
    对不上就拒绝编译桌面壳。配置开了资产协议、特性没开，
    整个壳编不出来——本地编壳不方便的时候，只能到 CI 上才炸。

    所以这里把两边的对照写成守卫：改了一边忘了另一边，守卫先红。
    """
    print("\n[74] 资产协议：配置与特性对得上")

    正文 = section_body(files[KERNEL], "## 9.3 资产协议", "# 10. UI 架构调整建议")
    rep.check(
        正文.strip() != "",
        "规范: docs/kernel.md §9.3 写了资产协议这一节",
        "本地文件怎么交给前端播放，得有个说法",
    )
    rep.check(
        "protocol-asset" in 正文,
        "规范: §9.3 写明 Cargo.toml 要开 protocol-asset 特性",
        "只写配置不提特性，下一个改配置的人会照着改漏",
    )
    rep.check(
        "assetProtocol" in 正文 and "scope" in 正文,
        "规范: §9.3 写明配置里要开 assetProtocol 并给 scope",
    )

    壳 = root / "apps" / "desktop" / "src-tauri"
    配置路径 = 壳 / "tauri.conf.json"
    if not 配置路径.exists():
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/tauri.conf.json")
        return
    try:
        配置 = json.loads(配置路径.read_text(encoding="utf-8"))
    except json.JSONDecodeError as 错:
        rep.check(False, "代码: tauri.conf.json 是合法的 JSON", str(错))
        return
    协议 = 配置.get("app", {}).get("security", {}).get("assetProtocol", {})
    rep.check(
        协议.get("enable") is True,
        "代码: tauri.conf.json 的 assetProtocol 是开着的",
        "协议不开，前端就没有 asset:// 地址可用",
    )
    rep.check(
        bool(协议.get("scope")),
        "代码: tauri.conf.json 的 assetProtocol.scope 不是空的",
        "scope 空着等于什么都没放行",
    )

    清单路径 = 壳 / "Cargo.toml"
    if not 清单路径.exists():
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/Cargo.toml")
        return
    清单 = 清单路径.read_text(encoding="utf-8")
    依赖 = re.search(r'(?m)^tauri\s*=\s*\{[^}]*\}', 清单)
    rep.check(
        依赖 is not None,
        "代码: Cargo.toml 里有 tauri 依赖",
    )
    if 依赖 is None:
        return
    rep.check(
        "protocol-asset" in 依赖.group(0),
        "代码: Cargo.toml 的 tauri 依赖开着 protocol-asset 特性",
        "配置开了协议、特性没开，桌面壳在编译期就编不过"
        "（Tauri 的构建脚本会拿配置的允许清单对照启用的特性）",
    )


def check_test_interpreter_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """引擎解释器：用例里不写死路径。

    **写死的路径在别人机器上不存在**——CI 上没有那台开发机的
    `/home/dys/...`，于是「跑一个真解释器」那几条用例在流水线上真红。
    用例要找一个真实存在的解释器，找不到就跳过并说一声。
    """
    print("\n[75] 引擎解释器：用例里不写死路径")

    正文 = section_body(files[KERNEL], "### 2.9.1 执行器：对外做事的通道", "## 2.10")
    rep.check(
        "用例里不写死解释器路径" in 正文,
        "规范: §2.9.1 写明用例里不写死解释器路径",
        "写死的路径在别的机器上不存在——那条用例在 CI 上会红",
    )
    rep.check(
        "跳过并说一声" in 正文,
        "规范: §2.9.1 写明找不到解释器就跳过并说一声",
        "跳过要说，不许悄悄绿",
    )

    路径 = root / "crates" / "vp-application" / "src" / "services" / "channels" / "mod.rs"
    if not 路径.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/services/channels/mod.rs")
        return
    内容 = 路径.read_text(encoding="utf-8")
    测试段 = 内容.split("#[cfg(test)]", 1)[-1]
    rep.check(
        "fn 测试解释器()" in 测试段,
        "代码: channels 的测试模块里有找解释器的助手",
        "没有助手，用例就只能写死路径",
    )
    rep.check(
        测试段.count("缺省解释器") == 2,
        "代码: 测试模块里只在助手与固定路径那条断言里出现缺省解释器",
        f"出现了 {测试段.count('缺省解释器')} 次——有哪条用例还在直接用它。"
        "那台机器的固定路径在别人机器上不存在",
    )
    rep.check(
        测试段.count("测试解释器()") == 4,
        "代码: 三条跑解释器的用例都走那个助手",
        f"出现了 {测试段.count('测试解释器()')} 次（一个助手 + 三条用例）",
    )


def check_engine_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """引擎的获取与体检：路径两档、体检逐项、版本只钉核对过的。

    **三个引擎仓在平台外面**——它们不在安装包里。平台这一侧
    能做的是配路径、查依赖、看版本对不对。这几件事一旦没做，
    用户装完应用点「开始创作」，撞到的第一句话就是
    「没配 aiv 仓的路径」。

    **体检必须是真的**：跑探针、读目录、读提交号，每一项都要有
    实际执行的结果。拿静态文案冒充体检，等于把「看着能用其实不能」
    这件事又做了一遍。
    """
    print("\n[76] 引擎的获取与体检")

    正文 = section_body(files[KERNEL], "## 2.12 引擎的获取与体检", "# 3. 核心设计架构")
    rep.check(
        len(正文) > 0,
        "规范: docs/kernel.md 有「引擎的获取与体检」一节",
        "引擎在平台外面，路径怎么来、体检查什么，得写进领域 SSOT",
    )
    rep.check(
        "界面配置" in 正文 and "环境变量" in 正文,
        "规范: §2.12 写明路径从界面配置与环境变量两档来",
        "两档解析是这一节的骨架",
    )
    rep.check(
        "不猜目录" in 正文,
        "规范: §2.12 写明引擎仓不猜目录",
        "猜一个目录然后在别人的仓库里乱写，比停下来问一句糟得多",
    )
    rep.check(
        "PyYAML" in 正文 and "numpy" in 正文,
        "规范: §2.12 的体检项里有 PyYAML 与 numpy",
        "aid 的校验脚本要 yaml、aiv 的 CLI 要 numpy——缺一个就跑不了",
    )
    rep.check(
        "通过" in 正文 and "不通过" in 正文 and "提醒" in 正文 and "未知" in 正文,
        "规范: §2.12 写明体检结论分四档（含「未知」）",
        "版本对不上是提醒不是不通过；探针超时是未知不是通过——说不准的不许当通过",
    )
    rep.check(
        "只钉" in 正文 and "核对过" in 正文,
        "规范: §2.12 写明版本只钉核对过的仓",
        "钉一个没核对过的号，就是拿没依据的话当依据",
    )
    # **体检从「仓在不在」升到「能力可用不可用」**：
    # aid 与 aim 的能力目录行在表格里，读的是引擎自己声明的目录。
    rep.check(
        "| aid 能力目录 |" in 正文 and "| aim 能力目录 |" in 正文,
        "规范: §2.12.2 的体检表格有 aid 与 aim 的能力目录行",
        "只查「仓在不在」，引擎挪了入口、命令起不来，体检照样说绿",
    )
    # **体检看的是通道真依赖的形状**：图文通道走信封之后，
    # aid 的体检要核目录里的 run 声明，并探信封应不应答——
    # 通道断在信封上体检还绿灯，又是「看着能用其实不能」。
    rep.check(
        "| aid 运行信封 |" in 正文 and "声明了不接受信封或没声明" in 正文,
        "规范: §2.12.2 写明体检核信封的声明与应答",
    )
    # **三条缝的探针都要在表里**：aim 的行核声明，aiv 的行说清
    # 「发布平台目录没有 run 字段可核，应答由探针保」。
    rep.check(
        "| aim 运行信封 |" in 正文 and "| aiv 运行信封 |" in 正文,
        "规范: §2.12.2 的表有 aim 与 aiv 的运行信封行",
        "少一条缝的探针行，那条缝断在信封上体检就看不见",
    )
    # **统一 CLI 形态：capabilities 已是现状，run/cancel 还是目标**——
    # 规范得把这个现状说清：不许让读的人以为 run/cancel 已经有了，
    # 也不许让读的人以为平台还在自己维护「能力名 → 旧命令」的表。
    rep.check(
        "capabilities 已经是现状" in 正文 and "run/cancel 还是目标" in 正文
        and "capabilities --json" in 正文,
        "规范: §2.12 写明了统一 CLI 形态的现状与还差的那一半",
    )
    rep.check(
        "图文在用的能力" in 正文 and "形象在用的能力" in 正文,
        "规范: §2.12.2 写明平台在用的能力清单在代码里（按 id 从目录挑）",
    )
    # **统一运行信封的第一片**（§2.12.7）：规矩缺一条，
    # 调用方的产物登记与步骤状态就建在沙子上。
    rep.check(
        "### 2.12.7 统一运行信封" in 正文,
        "规范: §2.12.7 写明运行信封这一节",
        "信封是缝的目标形状，形状不写下来，引擎与调用方迟早各跑各的",
    )
    rep.check(
        "请求坏了也交一份结果" in 正文 and "产物声明前先验存在" in 正文,
        "规范: §2.12.7 写明信封的四条规矩（坏请求交结果、产物先验存在等）",
    )
    rep.check(
        "副作用与耗额度的能力不走信封" in 正文 and "同步阻塞" in 正文,
        "规范: §2.12.7 写明副作用与耗额度不走信封与不做 job 登记的边界",
    )
    # **通道迁没迁是缝的现状**：图文编译那条已走信封（§2.12.7），
    # 其余只剩 aiv——规范不说清，读的人不知道产物登记走的是哪条路。
    rep.check(
        "图文编译通道已走信封" in 正文 and "其余通道只剩 aiv 还没迁" in 正文,
        "规范: §2.12.7 写明图文与身份体检已迁到信封、只剩 aiv",
    )
    rep.check(
        "微信那条适配命令不进体检" in 正文,
        "规范: §2.12 写明了微信适配探针的边界（探了必红的是环境不是缝）",
    )
    rep.check(
        "设置页" in 正文,
        "规范: §2.12 写明缺引擎的报错要指路到设置页",
        "只甩一个环境变量名，刚装上应用的人不知道该干什么",
    )

    服务 = root / "crates" / "vp-application" / "src" / "services" / "engine.rs"
    if not 服务.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/services/engine.rs")
        return
    内容 = 服务.read_text(encoding="utf-8")
    rep.check(
        "pub fn 体检" in 内容 and "pub fn 状态" in 内容,
        "代码: 引擎服务有体检与状态两个入口",
        "体检与生效状态是这一节对外的两件事",
    )
    rep.check(
        "import {模块}" in 内容 and '"yaml"' in 内容 and '"numpy"' in 内容,
        "代码: 体检真的去 import 两个第三方依赖",
        "缺一个就要在跑之前说清楚，不能等引擎自己报 ModuleNotFoundError",
    )
    rep.check(
        '".git"' in 内容 and "packed-refs" in 内容,
        "代码: 读提交号走 .git 目录（含 packed-refs）",
        "只读文件不跑 git——引擎仓不一定是 git 仓",
    )
    rep.check(
        # 这里查的是**报错文案本身**，不是文件里有没有「设置页」三个字——
        # 单元测试的断言里也有这两个字，拿它当证据等于没查。
        "没配" in 内容 and "去设置页" in 内容,
        "代码: 缺仓的报错指路到设置页",
        "报错要指路",
    )

    界面 = files.get(UI, "")
    rep.check(
        "### 引擎" in 界面,
        "界面: docs/ui.md 设置页有「引擎」这一块",
        "引擎路径与体检的入口在设置页",
    )
    rep.check(
        "不在安装包里" in 界面,
        "界面: docs/ui.md 写明引擎不在安装包里",
        "界面不许让人以为自带了引擎",
    )
    rep.check(
        "能力探针" in 界面,
        "界面: docs/ui.md 的体检描述里写了能力探针",
        "体检报什么，界面就得说清什么——少说一项，用户就不知道那几行是什么",
    )

    设置页 = (root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx")
    if 设置页.exists():
        设置内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "settings-subtitle\">引擎" in 设置内容,
            "界面: 设置页有「引擎」分组",
            "路径与体检的入口要真在页面上",
        )
        rep.check(
            "体检引擎" in 设置内容 and "checkEngine" in 设置内容,
            "界面: 设置页调的是真的体检命令",
            "界面上的「体检」得真的去跑，不许是静态文案",
        )
        # **引擎路径的三档可见**（ui.md §4.8.2）：生效值是「现在用哪个」，
        # 界面配置与环境变量的值是「分别配了什么」——只给生效值，
        # 用户看不出自己填的和环境变量谁在起作用（欠债 UI-D16 的教训）。
        rep.check(
            "settings-engine-source" in 设置内容
            and "界面配置：" in 设置内容
            and "环境变量：" in 设置内容,
            "界面: 设置页的引擎路径显示界面与环境两档",
            "只显示生效值，来源打架时用户没处查账",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    契约 = root / "apps" / "desktop" / "contract" / "engine.json"
    if 契约.exists():
        契约文本 = 契约.read_text(encoding="utf-8")
        for 命令 in ["engine_get_config", "engine_save_config", "engine_get_status", "engine_check"]:
            rep.check(
                命令 in 契约文本,
                f"契约: engine.json 里有 {命令}",
                "前后端要认同一个命令名",
            )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/engine.json")

    # **用户手册不在文档清单里**（`files` 装的是 SSOT 与开发手册），
    # 这一段从磁盘读——手册是用户装完应用后第一本该翻的东西。
    手册路径 = root / "docs" / "user-guide.md"
    if 手册路径.exists():
        手册 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "不在安装包里" in 手册,
            "手册: 用户手册写明引擎不在安装包里",
            "手册是用户装完应用后第一本该翻的东西",
        )
    else:
        rep.check(False, "手册: 存在 docs/user-guide.md")


def check_voice_params_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """声音参数只有一个来源：音色标识、音调、语速、情绪。

    依据 `docs/kernel.md` §2.11（声音与视觉身份资产）与 §2.5.4（语音合成适配器）。

    盯四件事：
    - **语音参数有来源**：`voice.voice_id` / `pitch` / `speed` / `emotion`
      以前在契约里是空的——成片那一步卡住，因为压根没有来源。
    - **一把尺子**：音调 `-12`～`12`、语速 `0.5`～`2.0`（MiniMax 的口径）
      写在领域层，界面、导出器、适配器都用它；适配器不许自己再写一份。
    - **超范围不进引擎**：建资产时拒，导出时剔掉并**如实报出来**——
      悄悄写进契约就是让引擎那边回一句看不懂的错。
    - **不设第二份**：多音字表仍然只有人格的语气资产那一个来源。
    """
    print("\n[77] 声音参数只有一个来源")

    正文 = section_body(files[KERNEL], "## 2.11 声音与视觉身份资产", "## 2.12")
    rep.check(
        len(正文) > 0,
        "规范: docs/kernel.md 有「声音与视觉身份资产」一节",
        "语音参数的字段与范围得写进领域 SSOT",
    )
    for 字段 in ["voice_id", "pitch", "speed", "emotion"]:
        rep.check(
            f"| `{字段}` |" in 正文,
            f"规范: §2.11 写明声音资产的 {字段}",
            "这四项以前在契约里是空的——没有来源",
        )
    rep.check(
        "-12" in 正文 and "12" in 正文 and "0.5" in 正文 and "2.0" in 正文,
        "规范: §2.11 写明音调与语速的取值范围",
        "范围是 MiniMax 的口径；没有范围就各写各的",
    )
    rep.check(
        "只有一个来源" in 正文,
        "规范: §2.11 写明语音参数只有一个来源",
        "两处来源就是两套说法，最后谁生效说不清",
    )
    rep.check(
        "多音字" in 正文 and "tone.vocabulary" in 正文,
        "规范: §2.11 说清多音字表的来源",
        "多音字表在人格的语气资产里，不在声音资产里",
    )
    rep.check(
        "超范围就拒" in files[KERNEL],
        "规范: §2.5.4 写明超范围的请求不发",
        "放到发请求之后才知道，引擎那边只会回一句看不懂的错",
    )

    领域 = root / "crates" / "vp-domain" / "src" / "expression_asset" / "mod.rs"
    if not 领域.exists():
        rep.check(False, "代码: 存在 crates/vp-domain/src/expression_asset/mod.rs")
        return
    领域内容 = 领域.read_text(encoding="utf-8")
    for 常量 in ["音调下限", "音调上限", "语速下限", "语速上限"]:
        rep.check(
            f"pub const {常量}" in 领域内容,
            f"代码: 领域层有 {常量}",
            "范围写在领域层，界面、导出器、适配器拿同一把尺子",
        )
    for 字段 in ["pub voice_id", "pub pitch", "pub speed", "pub emotion"]:
        rep.check(
            字段 in 领域内容,
            f"代码: 声音参数有 {字段}",
            "这四项以前在契约里是空的",
        )
    rep.check(
        "pub fn 校验" in 领域内容 and "参数不合法" in 领域内容,
        "代码: 声音参数有自检，超范围有专门的错",
        "超范围的参数在进引擎之前就要被拒",
    )

    导出 = (
        root / "crates" / "vp-application" / "src" / "services" / "creation" / "identity_export.rs"
    )
    if not 导出.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation/identity_export.rs")
        return
    导出内容 = 导出.read_text(encoding="utf-8")
    # 查的是**映射那一行**，不是「文件里有没有 voice_id 这个词」——
    # 测试代码里也写着 `契约.voice.voice_id = ...`，拿它当证据等于没查。
    for 键, 映射行 in [
        ("voice_id", "契约.voice.voice_id = 声.voice_id.clone()"),
        ("pitch", "契约.voice.pitch = Some(音调)"),
        ("speed", "契约.voice.speed = Some(语速)"),
        ("emotion", "契约.voice.emotion = Some(情绪.clone())"),
    ]:
        rep.check(
            映射行 in 导出内容,
            f"代码: 导出器把声音资产的 {键} 映射进契约",
            "映射漏一个，契约里那一项就是空的",
        )
    rep.check(
        "没生效" in 导出内容,
        "代码: 导出器把没生效的项如实报出来",
        "悄悄写进契约就是让引擎那边回一句看不懂的错",
    )

    适配 = root / "crates" / "vp-provider" / "src" / "tts.rs"
    if not 适配.exists():
        rep.check(False, "代码: 存在 crates/vp-provider/src/tts.rs")
        return
    适配内容 = 适配.read_text(encoding="utf-8")
    rep.check(
        "vp_domain::expression_asset" in 适配内容,
        "代码: 适配器用领域层那把尺子",
        "适配器自己写一份范围，两处早晚对不上",
    )
    rep.check(
        "const 音调" not in 适配内容 and "const 语速" not in 适配内容,
        "代码: 适配器不自己定义音调与语速的范围",
        "范围只有一个来源",
    )
    rep.check(
        "超出" in 适配内容 and "InvalidRequest" in 适配内容,
        "代码: 适配器拒超范围的请求",
        "超范围的请求在进引擎之前就要被拒",
    )

    # 前端那份 `VoiceParams` 是**同一个契约的另一面**——
    # 后端加了字段而前端没加，界面上就看不见那两个值。
    前端 = root / "apps" / "desktop" / "src" / "services" / "model.ts"
    if 前端.exists():
        前端内容 = 前端.read_text(encoding="utf-8")
        for 字段, 声明 in [
            ("voice_id", "voice_id: string;"),
            ("pitch", "pitch: number | null;"),
            ("speed", "speed: number | null;"),
            ("emotion", "emotion: string | null;"),
        ]:
            rep.check(
                声明 in 前端内容,
                f"界面: 前端的 VoiceParams 有 {字段}",
                "前后端认同的是同一个契约",
            )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/services/model.ts")


def check_voice_asset_save_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """声音资产的保存链路：存一版新的、校验和重算、界面上真有入口。

    依据 `docs/kernel.md` §2.11（声音与视觉身份资产）与 `docs/ui.md` §4.8.2（语音配置）。

    盯四件事：
    - **版本号只有一个算法**：仓储报「现在最高是第几版」，
      下一版由服务算——仓储不替调用方决定下一版是多少。
    - **校验和由参数算**：调用方给校验和，「可追溯」就是空话。
    - **授权沿用上一版**：改音色参数不等于换了一份授权；
      第一版是本机自建的，**不编造别人的授权**。
    - **界面上真有入口**：设置页原来那句「目前没有改它们的入口」
      让人去找一个没有参数的地方——现在入口在创作工坊页的「声音」那一栏，
      指向的地方得**真的有**那四个输入。
    """
    print("\n[78] 声音资产的保存链路与界面入口")

    正文 = section_body(files[KERNEL], "## 2.11 声音与视觉身份资产", "## 2.12")
    rep.check(
        "保存就是存一版新的" in 正文,
        "规范: §2.11 写明保存就是存一版新的",
        "「保存」到底覆写还是新开一版，不写清楚实现与规范就对不上",
    )
    for 要点 in ["版本号 +1", "校验和重算", "授权沿用上一版"]:
        rep.check(
            要点 in 正文,
            f"规范: §2.11 写明{要点}",
            "这三条是「可追溯」的底线",
        )
    rep.check(
        "超范围的存不进去" in 正文,
        "规范: §2.11 写明超范围的声音参数存不进去",
        "存进去再改就是让坏数据进清单",
    )

    # 仓储：只报最高版本号，不替调用方决定下一版。
    端口 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口.exists():
        端口内容 = 端口.read_text(encoding="utf-8")
        仓储块 = section_body(端口内容, "pub trait IdentityAssetRepository", "pub trait SkillRepository")
        rep.check(
            "fn 最新版本(" in 仓储块,
            "代码: 仓储接口有「最新版本」",
            "没有它，版本号只能靠调用方自己数清单",
        )
        rep.check(
            "版本号由调用方算" in 仓储块,
            "代码: 仓储不替调用方决定下一版是多少",
            "仓储自己加一的话，调用方与仓储两处口径",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # 仓储实现：取的是**最大的**那个版本，不是最后写进去的那个。
    存储 = root / "crates" / "vp-storage" / "src" / "repository" / "identity_asset.rs"
    if 存储.exists():
        存储内容 = 存储.read_text(encoding="utf-8")
        起点 = 存储内容.find("fn 最新版本(")
        # 取这一段函数体：从函数头到**函数结尾那一行**为止。
        # 不能往后截固定字数——截多了会把别的函数也算进来，
        # 守卫就成了「文件里有没有 .max()」。
        实现块 = ""
        if 起点 >= 0:
            段 = 存储内容[起点:]
            结尾 = 段.find("\n    }")
            实现块 = 段[: 结尾 + 6] if 结尾 >= 0 else 段[:600]
        rep.check(
            ".max()" in 实现块,
            "代码: 最新版本取的是最大的那个",
            "版本是乱序存的，按清单顺序取会取错",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/identity_asset.rs")

    # 服务：版本 +1、校验和重算、授权沿用上一版。
    服务 = root / "crates" / "vp-application" / "src" / "services" / "asset.rs"
    if 服务.exists():
        服务内容 = 服务.read_text(encoding="utf-8").replace("\n", "")
        rep.check(
            "pub fn 保存声音资产(" in 服务内容,
            "代码: 有保存声音资产的服务",
        )
        # 查的是**保存那一段里的调用**：文件里另有 `最新版本` 的转发方法，
        # 全文搜会把自己也搜出来。
        保存段 = ""
        起点 = 服务内容.find("pub fn 保存声音资产(")
        if 起点 >= 0:
            尾 = 服务内容.find("pub fn 最新版本(", 起点)
            保存段 = 服务内容[起点:尾] if 尾 > 起点 else 服务内容[起点:]
        rep.check(
            ".最新版本(&资产标识)" in 保存段,
            "代码: 服务问仓储要最新版本号",
            "自己数清单就与仓储两处口径",
        )
        rep.check(
            "IdentityAsset::new(" in 保存段,
            "代码: 保存走 IdentityAsset::new（校验和由它算）",
            "自己拼一个资产出来，校验和就与参数对不上",
        )
        rep.check(
            "资产.license.clone()" in 保存段,
            "代码: 授权沿用上一版的",
            "改音色参数不等于换了一份授权",
        )
        # 查的是**授权里那一行**：注释里也写着「本机创建」，
        # 拿注释当证据等于没查。
        rep.check(
            'proof_ref: "本机创建".to_string()' in 服务内容,
            "代码: 第一版的授权写「本机创建」",
            "**不编造别人的授权**",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/asset.rs")

    # 命令层：壳只转发，业务在命令层。
    命令层 = root / "crates" / "vp-application" / "src" / "commands" / "studio.rs"
    if 命令层.exists():
        命令层内容 = 命令层.read_text(encoding="utf-8")
        rep.check(
            "pub fn 保存声音资产(" in 命令层内容,
            "代码: 命令层有保存声音资产",
            "壳里写业务、命令层没有——分层就破了",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/studio.rs")

    # 三段接线：契约 → 壳注册 → 前端调用。
    契约路径 = root / "apps" / "desktop" / "contract" / "studio.json"
    if 契约路径.exists():
        try:
            契约命令 = json.loads(契约路径.read_text(encoding="utf-8")).get("commands", {}) or {}
        except json.JSONDecodeError:
            契约命令 = {}
    else:
        契约命令 = {}
    rep.check(
        契约命令.get("saveVoiceAsset") == "save_voice_asset",
        "契约: studio.json 里 saveVoiceAsset 指向 save_voice_asset",
        "契约键与命令名对不上——前端按契约调，名字错了后端收不到",
    )

    注册文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    注册清单 = 注册文件.read_text(encoding="utf-8") if 注册文件.exists() else ""
    rep.check(
        "studio::save_voice_asset," in 注册清单,
        "后端: 壳注册了 studio::save_voice_asset",
        "命令没进 generate_handler!——前端调了没人接",
    )

    壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "studio.rs"
    壳内容 = 壳文件.read_text(encoding="utf-8") if 壳文件.exists() else ""
    rep.check(
        "pub fn save_voice_asset(" in 壳内容,
        "壳: studio.rs 有 save_voice_asset 命令",
    )
    rep.check(
        "pub fn save_voice_asset_of(" in 壳内容,
        "壳: studio.rs 有 save_voice_asset_of 可测函数",
    )

    服务文件 = root / "apps" / "desktop" / "src" / "services" / "studio.ts"
    服务内容 = 服务文件.read_text(encoding="utf-8") if 服务文件.exists() else ""
    rep.check(
        "contract.commands.saveVoiceAsset" in 服务内容,
        "前端: services/studio.ts 调了 contract.commands.saveVoiceAsset",
        "契约里有键、前端没调——这条命令没有调用点",
    )

    # 界面：四个输入与保存按钮**真的在**创作工坊页上。
    创作页 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 创作页.exists():
        创作页内容 = 创作页.read_text(encoding="utf-8")
        # 查的是**那一个输入框**：ID 与标签文字都要对得上——
        # 只查「文件里有没有『音调』两个字」，别处的说明文字也算。
        for 输入, 标识 in [
            ("音色标识", "studio-voice-id"),
            ("音调", "studio-voice-pitch"),
            ("语速", "studio-voice-speed"),
            ("情绪", "studio-voice-emotion"),
        ]:
            rep.check(
                f'id="{标识}"' in 创作页内容 and f">{输入}<" in 创作页内容,
                f"界面: 创作工坊页有「{输入}」的输入",
                "四个输入缺一个，参数就少一路",
            )
        rep.check(
            "saveVoiceAsset(" in 创作页内容,
            "界面: 创作工坊页真的调了保存命令",
            "认的是调用点，不是 import——import 了不调等于没接",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")

    # 设置页：不再把人指向一个没有这些参数的地方。
    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        设置页内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "但目前没有改它们的入口" not in 设置页内容,
            "界面: 设置页不再说「没有改它们的入口」",
            "有入口了还这么说，就是拿假话当现状",
        )
        rep.check(
            "创作工坊页的「声音」那一栏" in 设置页内容,
            "界面: 设置页指向真的有这些参数的地方",
            "指的是哪儿得说得准——指错了比不说更坏",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    # 规范（docs/ui.md）也得说清入口在哪儿。
    界面规范 = files.get(UI, "")
    语音节 = section_body(界面规范, "### 语音配置", "### 引擎")
    rep.check(
        "创作工坊页的「声音」那一栏" in 语音节,
        "规范: docs/ui.md 语音配置写明入口在创作工坊页",
        "入口在哪儿是规范的一部分，不是实现自己定的事",
    )
    # 创作工坊页那一节也得有这栏：两处规范说的是同一件事。
    工坊节 = section_body(界面规范, "# 4.6 创作工坊 Studio", "# 4.7 ")
    # 查的是**那一句**：整节里「音色标识」几个字在别处也出现过，
    # 逐词搜等于没查——说的是哪一句才要紧。
    rep.check(
        "音色标识、音调、语速、情绪四个输入" in 工坊节,
        "规范: docs/ui.md 创作工坊页有声音那一栏的四个输入",
        "界面规范与设置页那处说的是同一件事",
    )
    rep.check(
        "加一个保存按钮" in 工坊节,
        "规范: docs/ui.md 创作工坊页有保存声音的按钮",
        "有输入没有保存按钮，等于改不了",
    )
    rep.check(
        "保存是**存一版新的**" in 工坊节,
        "规范: docs/ui.md 写明保存是存一版新的",
        "覆写还是新开一版，界面得说准",
    )



def check_identity_export_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """身份契约的导出接线：跑成片之前先导出 `model.json`。

    依据 `docs/kernel.md` §2.9.1（跑成片之前先导出身份契约）与 §2.11（身份资产）。

    盯四件事：
    - **导出有生产调用方**：`身份导出器::导出` 以前在生产里没人调——
      平台从来不写 `model.json`，而 aiv 的配音链路读的正是它，
      第 3 步根本起不来。
    - **导的是当前身份**：生效的人格契约 + 每个资产标识的最新一版资产。
    - **硬缺项说清缺哪几项**：缺的是音色，就指到能改的地方。
    - **平台用的与 aiv 读的是同一个文件**：导出之后从盘上读回来用。
    """
    print("\n[79] 身份契约的导出接线")

    正文 = section_body(files[KERNEL], "### 2.9.1 执行器：对外做事的通道", "## 2.10 ")
    rep.check(
        "跑成片之前先导出身份契约" in 正文,
        "规范: §2.9.1 写明跑成片之前先导出身份契约",
        "aiv 的配音链路读的就是 model.json——平台不写它，第 3 步起不来",
    )
    rep.check(
        "AssetService::生效资产" in 正文,
        "规范: §2.9.1 写明导进契约的是每个资产标识的最新一版",
        "全导进去的话哪一版生效取决于清单顺序",
    )
    rep.check(
        "硬缺项当场说清缺哪几项" in 正文,
        "规范: §2.9.1 写明硬缺项要说清缺哪几项",
        "只丢一句「契约读不了」，用户会去反复配已经配过的东西",
    )
    rep.check(
        "硬缺项先查" in 正文,
        "规范: §2.9.1 写明硬缺项先查",
        "硬缺项是平台自己的事实——aim 仓没配时也要先说清缺哪几项，"
        "别让「读不到 aim 的形状规则」盖住它",
    )
    rep.check(
        "报进软缺项" in 正文,
        "规范: §2.9.1 写明没生效的项要报进软缺项",
        "悄悄丢掉就没人知道这一版的声音用的是引擎默认值",
    )
    rep.check(
        "平台用的与 aiv 读的是同一个文件" in 正文,
        "规范: §2.9.1 写明平台用的与 aiv 读的是同一个文件",
        "拿内存里那份蒙混过去，平台与引擎会按两套参数干活",
    )
    rep.check(
        "身份体检体检的是当前身份" in 正文,
        "规范: §2.9.1 写明身份体检体检的是当前身份",
        "体检上一次留下的旧文件，等于体检了一个已经过期的身份",
    )

    资产节 = section_body(files[KERNEL], "## 2.11 声音与视觉身份资产", "## 2.12")
    rep.check(
        "导进契约的是每个资产标识的最新一版" in 资产节,
        "规范: §2.11 写明导进契约的是最新一版",
    )
    rep.check(
        "声音资产只认主声音" in 资产节,
        "规范: §2.11 写明声音资产只认主声音",
        "契约里只有一份 voice",
    )

    # 应用层：导出器有「导出身份」这一入口。
    导出文件 = root / "crates" / "vp-application" / "src" / "services" / "creation" / "identity_export.rs"
    导出内容 = ""
    if 导出文件.exists():
        导出内容 = 导出文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn 导出身份(" in 导出内容,
            "代码: 身份导出器有「导出身份」这一入口",
            "只有「导出」的话，人格与资产没人往里合",
        )
        # 查的是**导出身份这一段**：文件里另有「导出」与「合人格」，
        # 全文搜会把自己也搜出来。
        身份段 = ""
        起点 = 导出内容.find("pub fn 导出身份(")
        if 起点 >= 0:
            尾 = 导出内容.find("\n    /// 体检", 起点)
            身份段 = 导出内容[起点:尾] if 尾 > 起点 else 导出内容[起点:]
        rep.check(
            "self.合人格(" in 身份段,
            "代码: 导出身份把人格合进契约",
        )
        rep.check(
            "self.合资产(" in 身份段,
            "代码: 导出身份把身份资产合进契约",
        )
        rep.check(
            "self.导出(" in 身份段,
            "代码: 导出身份最后落盘",
            "合完不落盘等于没导出",
        )
        rep.check(
            "结果.软缺项.extend(没生效.iter().cloned())" in 身份段,
            "代码: 没生效的项并进软缺项",
            "超范围的音调与语速被剔掉了，不报出来就没人知道",
        )
        # **授权闸**（aim-design §5「授权未知的敏感资产，生成能力不可用」）：
        # 过期、还没生效、模态没获准的资产，参数不进契约——
        # 生成链路里配音的声音没有授权顶着，就是拿别人的声音出活。
        rep.check(
            "授权失效的资产不进契约" in files.get(KERNEL, ""),
            "规范: §2.9.1 写明授权失效的资产不进契约",
            "治理规则只活在代码里，过两天就会有人把闸拆了",
        )
        # **闸住在 `合资产` 里**（不在 `导出身份` 段）——查整份导出文件：
        # 这个调用形状在本仓只有一处。
        rep.check(
            ".允许(模态, 现在, 本机创作)" in 导出内容,
            "代码: 合资产先过域模型的授权闸",
            "域模型那份「允许」是唯一判据——这边自己再写一份就是两套词汇",
        )
        rep.check(
            "fn 授权过期的声音资产不进契约(" in 导出内容,
            "用例: 有「授权过期的声音资产不进契约」",
            "闸没有用例钉着，拆掉守卫照样绿",
        )
        rep.check(
            "生成报告(" in 身份段 and "落报告(" in 身份段,
            "代码: 导出身份同批写表现包报告",
            "没有报告不能称为「身份已同步」（§2.9.1）——"
            "契约写了、报告没写，那次同步的账就缺一页",
        )
        # **体检与报告的 schema 是文件级的**：全文查它们不会误伤——
        # 这两个名字（`补doctor结论` / `表现包版本`）在导出文件里只有一处。
        rep.check(
            "补doctor结论(&self.作品目录" in 导出内容,
            "代码: 体检把 doctor 结论补进报告",
            "「同步过、体检齐不齐」是一份账的两面，各写各的迟早漂",
        )
        rep.check(
            'pub const 表现包版本: &str = "identity.bundle/1"' in 导出内容,
            "代码: 报告的 schema 是常量",
            "schema 字面量散两处，报告升版时旧解析器读新文件就是似是而非",
        )
        rep.check(
            "人格.person_id" in 身份段,
            "代码: 契约的 person 取自人格",
            "person 取错了，引擎那边认的是另一个人",
        )
        # 查的是**导出这一段**：文件里另有「导出身份」，全文搜会把自己也搜出来。
        # 顺序是这一条的判据：先问 aim 的话，没配 aim 仓的用户只看到
        # 「读不到形状规则」，跑去折腾 aim，而真正缺的是音色。
        导出段 = ""
        起点 = 导出内容.find("pub fn 导出(")
        if 起点 >= 0:
            尾 = 导出内容.find("pub fn 导出身份(", 起点)
            导出段 = 导出内容[起点:尾] if 尾 > 起点 else 导出内容[起点:]
        硬缺位 = 导出段.find("契约.硬缺项()")
        形状位 = 导出段.find("读模型形状(")
        rep.check(
            硬缺位 >= 0 and 形状位 >= 0 and 硬缺位 < 形状位,
            "代码: 导出时先查硬缺项再读 aim 的形状规则",
            "硬缺项是平台自己的事实——它得先于 aim 的事实报出来",
        )
        rep.check(
            "pub fn 导出错误文案(" in 导出内容,
            "代码: 导出失败有统一的文案",
            "两处各写一份文案，过两天就漂了",
        )
        # 查的是**文案这一段**：注释里也可能写着「声音」。
        文案段 = ""
        起点 = 导出内容.find("pub fn 导出错误文案(")
        if 起点 >= 0:
            尾 = 导出内容.find("\n}\n", 起点)
            文案段 = 导出内容[起点:尾] if 尾 > 起点 else 导出内容[起点:]
        rep.check(
            "声音" in 文案段,
            "代码: 硬缺项的文案指到能改的地方",
            "只丢一句「契约读不了」，用户会去反复配已经配过的东西",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation/identity_export.rs")

    # 通道：跑 aiv 之前先导出。
    通道文件 = root / "crates" / "vp-application" / "src" / "services" / "channels" / "aiv.rs"
    通道内容 = ""
    if 通道文件.exists():
        通道内容 = 通道文件.read_text(encoding="utf-8")
        rep.check(
            "身份: 身份来源" in 通道内容,
            "代码: 成片通道拿着身份来源",
            "没有身份来源就导不出契约",
        )
        rep.check(
            "fn 导身份契约(" in 通道内容,
            "代码: 成片通道有导出身份契约这一步",
        )
        # 查的是**执行这一段**：文件里另有「导身份契约」的定义，
        # 全文搜「导身份契约」连定义带调用一起搜到了，等于没查。
        执行段 = ""
        起点 = 通道内容.find("fn 执行(&self, 输入: &str)")
        if 起点 >= 0:
            尾 = 通道内容.find("\n    }\n}", 起点)
            执行段 = 通道内容[起点:尾] if 尾 > 起点 else 通道内容[起点:]
        rep.check(
            "self.导身份契约()?" in 执行段,
            "代码: 成片通道执行时真的导了身份契约",
            "**导出有生产调用方**——平台不写 model.json，第 3 步就起不来",
        )
        rep.check(
            "读身份契约(&self.作品目录)" in 执行段,
            "代码: 平台用的是盘上那一份契约",
            "拿内存里那份蒙混过去，平台与引擎会按两套参数干活",
        )
        # 查的是**导身份契约这一段**：文案在那个方法里，
        # 执行段里只有一句调用。
        导出段 = ""
        起点 = 通道内容.find("fn 导身份契约(")
        if 起点 >= 0:
            尾 = 通道内容.find("\n    }\n", 起点)
            导出段 = 通道内容[起点:尾] if 尾 > 起点 else 通道内容[起点:]
        rep.check(
            "导出错误文案(" in 导出段,
            "代码: 导出失败用的是统一文案",
            "两处各写一份文案，过两天就漂了",
        )
        rep.check(
            "身份导出器::new(" in 导出段,
            "代码: 导出用的是作品目录与 aim 仓",
        )
        rep.check(
            "跑成片之前把身份契约写出来" in 通道内容,
            "用例: 有用例钉住「跑成片之前导出身份契约」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/channels/aiv.rs")

    # 壳：把身份来源搬进通道；体检命令先导出再体检。
    壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "creation.rs"
    if 壳文件.exists():
        壳内容 = 壳文件.read_text(encoding="utf-8")
        rep.check(
            "fn 装身份来源(" in 壳内容,
            "壳: 组合根把身份来源取出来",
            "端口 trait 没有 Send/Sync，仓储借不进后台线程——组合根得给",
        )
        rep.check(
            "成片通道::new(" in 壳内容 and "身份.clone()" in 壳内容,
            "壳: 成片通道拿得到身份来源",
        )
        rep.check(
            "导出身份(" in 壳内容,
            "壳: 体检命令会导出身份契约",
        )
        # 查的是**体检这一段**：导出必须在体检之前。
        体检段 = ""
        起点 = 壳内容.find("pub fn creation_identity_doctor_with(")
        if 起点 >= 0:
            尾 = 壳内容.find("\n}\n", 起点)
            体检段 = 壳内容[起点:尾] if 尾 > 起点 else 壳内容[起点:]
        导出位 = 体检段.find("导出身份(")
        体检位 = 体检段.find(".体检()")
        rep.check(
            导出位 >= 0 and 体检位 >= 0 and 导出位 < 体检位,
            "壳: 体检之前先导出身份契约",
            "体检的是当前身份该有的样子，不是上一次留下的旧文件",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/creation.rs")

    # 生效资产：每个资产标识的最新一版。
    服务文件 = root / "crates" / "vp-application" / "src" / "services" / "asset.rs"
    if 服务文件.exists():
        服务内容 = 服务文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn 生效资产(" in 服务内容,
            "代码: 资产服务有「生效资产」",
            "导出要的是当前生效的那一版",
        )
        生效段 = ""
        起点 = 服务内容.find("pub fn 生效资产(")
        if 起点 >= 0:
            尾 = 服务内容.find("\n    }\n}", 起点)
            生效段 = 服务内容[起点:尾] if 尾 > 起点 else 服务内容[起点:]
        rep.check(
            "list_assets(None)" in 生效段,
            "代码: 生效资产从仓储列全部资产",
        )
        rep.check(
            "资产.version > 槽.version" in 生效段,
            "代码: 生效资产取的是最高的那一版",
            "全导进去的话哪一版生效取决于清单顺序——那是随机的",
        )
        rep.check(
            "资产.asset_id != 主声音" in 生效段,
            "代码: 声音资产只认主声音",
            "契约里只有一份 voice",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/asset.rs")

    rep.check(
        "导出身份把人格与声音资产写进model_json" in 导出内容,
        "用例: 有用例钉住「导出身份写 model.json」",
    )

    界面规范 = files.get(UI, "")
    体检节 = section_body(界面规范, "### 详情面板·形象体检", "### 详情面板·关键数据")
    rep.check(
        "体检前平台先把当前身份导成" in 体检节,
        "规范: docs/ui.md 形象体检写明体检前先导出",
        "体检的是当前身份该有的样子，不是上一次留下的旧文件",
    )


def check_tool_quota(root: Path, files: dict[str, str], rep: Report) -> None:
    """工具配额：执行器上的第五道闸。

    依据 `docs/kernel.md` §2.9.1（配额是第五道闸）与 §6.1（`tools` 的配额字段）。

    盯五件事：
    - **配额闸真的存在**：挂在执行器上，窗口内调过几次不能超过限额。
    - **次数从审计表数出来**：成功失败都算——配额管的是「调了多少次」。
    - **数不出来就拦住**：有配额却数不出用了多少，等于没有配额。
    - **表数不变**：只加两列，不加表（这条迁移本身不加表）。
    - **界面上的余量是后端给的数**：不是界面上自己记的。
    """
    print("\n[80] 工具配额")

    正文 = section_body(files[KERNEL], "### 2.9.1 执行器：对外做事的通道", "## 2.10 ")
    rep.check(
        "配额是第五道闸" in 正文,
        "规范: §2.9.1 写明配额是第五道闸",
        "配额挂在执行器上——不给内部工具配额入口",
    )
    rep.check(
        "次数从审计表数出来" in 正文,
        "规范: §2.9.1 写明次数从审计表数出来",
        "界面上自己记的数会跟真实调用次数漂",
    )
    rep.check(
        "成功失败都算" in 正文,
        "规范: §2.9.1 写明成功失败都算",
        "额度花出去的是一次机会，不是一次成功",
    )
    rep.check(
        "限额与窗口要一起填" in 正文,
        "规范: §2.9.1 写明限额与窗口要一起填",
        "只填一个说不清「多久调几次」",
    )
    rep.check(
        "数不出来就拦住" in 正文,
        "规范: §2.9.1 写明数不出来就拦住",
        "有配额却数不出用了多少，等于没有配额",
    )
    rep.check(
        "配额只填了一半也不放行" in 正文,
        "规范: §2.9.1 写明配额只填一半也不放行",
        "说不清的配额悄悄放过去，等于给了一个看着有、其实没有的配额",
    )

    实体节 = section_body(files[KERNEL], "## 6.1 核心实体", "## 6.2 核心实体关系")
    rep.check(
        "quota_limit" in 实体节 and "quota_window_seconds" in 实体节,
        "规范: §6.1 写明 tools 的配额字段",
        "改了实现就要有对应的规范",
    )
    rep.check(
        "配额两个字段要一起填" in 实体节,
        "规范: §6.1 写明配额两个字段要一起填",
    )

    # 迁移：只加两列，不加表。
    迁移 = root / "migrations" / "008_tool_quota.sql"
    if 迁移.exists():
        迁移内容 = 迁移.read_text(encoding="utf-8")
        rep.check(
            "ALTER TABLE tools ADD COLUMN quota_limit" in 迁移内容,
            "迁移: tools 加了 quota_limit 列",
        )
        rep.check(
            "ALTER TABLE tools ADD COLUMN quota_window_seconds" in 迁移内容,
            "迁移: tools 加了 quota_window_seconds 列",
        )
        rep.check(
            "CREATE TABLE" not in 迁移内容.upper(),
            "迁移: 配额不加表",
            "加了表，表数就变了",
        )
        rep.check(
            "只加列，不加表" in 迁移内容,
            "迁移: 写明只加列不加表",
        )
    else:
        rep.check(False, "迁移: 存在 migrations/008_tool_quota.sql")

    # 端口：审计仓储要能数窗口内的次数。
    端口文件 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口文件.exists():
        端口内容 = 端口文件.read_text(encoding="utf-8")
        审计段 = ""
        起点 = 端口内容.find("pub trait AuditRepository {")
        if 起点 >= 0:
            尾 = 端口内容.find("\n}", 起点)
            审计段 = 端口内容[起点:尾] if 尾 > 起点 else 端口内容[起点:]
        rep.check(
            "fn count_events(" in 审计段,
            "代码: 审计仓储能数窗口内的次数",
            "配额从这里数——没有计数就只剩一个整数",
        )
        rep.check(
            "since: DateTime<Utc>" in 审计段,
            "代码: 计数带一个时间起点",
            "不按发生时间算，补写的那条会算错",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # 领域：配额两个字段与校验。
    领域文件 = root / "crates" / "vp-domain" / "src" / "skill" / "tool.rs"
    if 领域文件.exists():
        领域内容 = 领域文件.read_text(encoding="utf-8")
        rep.check(
            "pub quota_limit: Option<i64>" in 领域内容,
            "代码: 工具模型有配额限额字段",
        )
        rep.check(
            "pub quota_window_seconds: Option<i64>" in 领域内容,
            "代码: 工具模型有配额窗口字段",
        )
        rep.check(
            "pub fn 设配额(" in 领域内容,
            "代码: 设配额的入口在领域层",
            "范围与「一起填」那把尺子在领域层",
        )
        rep.check(
            "QuotaIncomplete" in 领域内容,
            "代码: 只填一半的配额被拦",
            "只填一个说不清「多久调几次」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/tool.rs")

    # 存储：配额两列要存得进去、读得出来。
    存储文件 = root / "crates" / "vp-storage" / "src" / "repository" / "tool.rs"
    if 存储文件.exists():
        存储内容 = 存储文件.read_text(encoding="utf-8")
        rep.check(
            "quota_limit" in 存储内容 and "quota_window_seconds" in 存储内容,
            "代码: 工具仓储读写配额两列",
        )
        读段 = ""
        起点 = 存储内容.find("fn read_tool(")
        if 起点 >= 0:
            尾 = 存储内容.find("\n}", 起点)
            读段 = 存储内容[起点:尾] if 尾 > 起点 else 存储内容[起点:]
        rep.check(
            "quota_limit" in 读段 and "quota_window_seconds" in 读段,
            "代码: 读工具时把配额两列读出来",
            "读不出来的话配额永远是不限",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/tool.rs")

    # 执行器：第五道闸。
    执行器文件 = root / "crates" / "vp-application" / "src" / "services" / "executor.rs"
    if 执行器文件.exists():
        执行器内容 = 执行器文件.read_text(encoding="utf-8")
        rep.check(
            "fn 过配额闸(" in 执行器内容,
            "代码: 执行器有配额这一道闸",
            "配额挂在执行器上——不给内部工具配额入口",
        )
        配额段 = ""
        起点 = 执行器内容.find("fn 过配额闸(")
        if 起点 >= 0:
            尾 = 执行器内容.find("\n    }\n", 起点)
            配额段 = 执行器内容[起点:尾] if 尾 > 起点 else 执行器内容[起点:]
        rep.check(
            "count_events(" in 配额段,
            "代码: 配额从审计表数次数",
            "界面上自己记的数会跟真实调用次数漂",
        )
        rep.check(
            "QuotaExceeded" in 配额段,
            "代码: 超配额有专门的错",
            "用户得知道是超了配额，不是别的毛病",
        )
        rep.check(
            "QuotaUncountable" in 配额段,
            "代码: 数不出配额就不放行",
            "有配额却数不出用了多少，等于没有配额",
        )
        rep.check(
            "QuotaIncomplete" in 配额段,
            "代码: 配额没配全就不放行",
            "说不清的配额不能悄悄放过去",
        )
        # 查的是**执行这一段**：闸的定义在别处，
        # 全文搜「过配额闸」连定义带调用一起搜到了，等于没查。
        调用段 = ""
        起点 = 执行器内容.find("fn invoke(")
        if 起点 >= 0:
            尾 = 执行器内容.find("\n    }\n", 起点)
            调用段 = 执行器内容[起点:尾] if 尾 > 起点 else 执行器内容[起点:]
        rep.check(
            "self.过配额闸(" in 调用段,
            "代码: 执行通道时真的过了配额闸",
            "闸写了不调用等于没有",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/executor.rs")

    # 应用层服务：设配额与查余量。
    服务文件 = root / "crates" / "vp-application" / "src" / "services" / "tool.rs"
    if 服务文件.exists():
        服务内容 = 服务文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn 设配额(" in 服务内容,
            "代码: 工具服务能设配额",
        )
        rep.check(
            "pub fn 配额余量(" in 服务内容,
            "代码: 工具服务能查配额余量",
        )
        rep.check(
            "count_events(" in 服务内容,
            "代码: 余量从审计表数出来",
            "界面上自己记的数会跟真实调用次数漂",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tool.rs")

    # 命令层：DTO 要带配额，命令要能设与查。
    命令文件 = root / "crates" / "vp-application" / "src" / "commands" / "tool.rs"
    if 命令文件.exists():
        命令全文 = 命令文件.read_text(encoding="utf-8")
        # 查的是**DTO 这一段**：文件里另有命令方法。
        dto段 = ""
        起点 = 命令全文.find("pub struct ToolDto {")
        if 起点 >= 0:
            尾 = 命令全文.find("\n}", 起点)
            dto段 = 命令全文[起点:尾] if 尾 > 起点 else 命令全文[起点:]
        rep.check(
            "quota_limit" in dto段 and "quota_window_seconds" in dto段,
            "代码: 工具 DTO 带配额两列",
            "界面上要看得见配了什么",
        )
        rep.check(
            "pub fn 设配额(" in 命令全文 and "pub fn 配额余量(" in 命令全文,
            "代码: 命令层能设配额与查余量",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/tool.rs")

    # 壳：两个命令。
    壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "tool.rs"
    if 壳文件.exists():
        壳内容 = 壳文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn set_tool_quota(" in 壳内容,
            "壳: 有设配额的命令",
        )
        rep.check(
            "pub fn tool_quota_usage(" in 壳内容,
            "壳: 有查配额余量的命令",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/tool.rs")

    契约文件 = root / "apps" / "desktop" / "contract" / "tool.json"
    if 契约文件.exists():
        契约内容 = 契约文件.read_text(encoding="utf-8")
        rep.check(
            "set_tool_quota" in 契约内容 and "tool_quota_usage" in 契约内容,
            "契约: tool.json 登记了两个配额命令",
        )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/tool.json")

    # 前端：函数与界面。
    服务文件前端 = root / "apps" / "desktop" / "src" / "services" / "tool.ts"
    if 服务文件前端.exists():
        前端内容 = 服务文件前端.read_text(encoding="utf-8")
        rep.check(
            "export async function setToolQuota(" in 前端内容,
            "前端: 有设配额的调用",
        )
        rep.check(
            "export async function toolQuotaUsage(" in 前端内容,
            "前端: 有查余量的调用",
        )
        rep.check(
            "quota_limit" in 前端内容,
            "前端: 工具类型带配额字段",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/tool.ts")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        设置页内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "保存配额" in 设置页内容,
            "前端: 界面上能保存配额",
        )
        rep.check(
            "toolQuotaUsage(" in 设置页内容,
            "前端: 余量是后端给的数",
            "界面上自己编一个「还剩 N 次」就是拿假话充数",
        )
        rep.check(
            "已发起" in 设置页内容,
            "前端: 余量说的是「已发起」不是「已成功」",
            "额度花出去的是一次机会，失败的那次也算",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    界面规范 = files.get(UI, "")
    工具节 = section_body(界面规范, "### 工具", "### 执行通道")
    rep.check(
        "执行通道能设配额" in 工具节,
        "规范: docs/ui.md 写明执行通道能设配额",
        "只给执行通道这个入口——内部工具不走执行器",
    )
    rep.check(
        "剩余次数是后端数出来的" in 工具节,
        "规范: docs/ui.md 写明剩余次数是后端数出来的",
        "界面不许说没后台依据的话（§9.1）",
    )

    # 用例：钉住行为的用例得在。
    用例文件 = root / "crates" / "vp-application" / "tests" / "tool_quota.rs"
    if 用例文件.exists():
        用例内容 = 用例文件.read_text(encoding="utf-8")
        for 名字 in (
            "窗口内调超限额就拦住",
            "超配额时通道一次都没跑",
            "次数是从审计表数出来的",
            "配额数不出来就不放行",
            "配额没配全就不放行",
            "余量是从审计表数出来的",
        ):
            rep.check(
                名字 in 用例内容,
                f"用例: 有用例钉住「{名字}」",
            )
    else:
        rep.check(False, "用例: 存在 crates/vp-application/tests/tool_quota.rs")



def check_user_tools(root: Path, files: dict[str, str], rep: Report) -> None:
    """用户自定义工具：形态只有一个 HTTP，也是执行通道。

    依据 `docs/kernel.md` §2.9.1（用户自定义通道）与 §6.1（`user_tools` 表）。

    盯六件事：
    - **形态只有一个**：HTTP（方法 + 地址 + 超时），别的形态不做。
    - **它也是执行通道**：一样过五道闸；注册表里也得留一行，
      否则等于没有权限、没有配额。
    - **密钥是引用不是密钥**：只认 `env:变量名`；密钥不进数据库。
    - **写方法要有人点头**：有外部副作用的动作不能先放过去。
    - **表数加了**：34 → 35（这一轮加了 `user_tools` 表）。
    - **界面上的数是后端给的**：引用显示出来，密钥值不显示。
    """
    print("\n[81] 用户自定义工具")

    正文 = section_body(files[KERNEL], "### 2.9.1 执行器：对外做事的通道", "## 2.10 ")
    rep.check(
        "形态只有一个：HTTP" in 正文,
        "规范: §2.9.1 写明用户工具的形态只有一个：HTTP",
        "做一半的形态比不做更坏",
    )
    rep.check(
        "密钥填引用，不填密钥本身" in 正文,
        "规范: §2.9.1 写明密钥填引用不填密钥本身",
        "把密钥写进数据库就是把它留在备份里",
    )
    rep.check(
        "方法决定要不要人点头" in 正文,
        "规范: §2.9.1 写明方法决定要不要人点头",
        "有外部副作用的动作不能因为「还没做确认界面」就先放过去",
    )
    rep.check(
        "用户自定义通道也在注册表里" in 正文,
        "规范: §2.9.1 写明用户工具也在注册表里",
        "权限闸与配额闸查的是注册表",
    )
    rep.check(
        "重复注册是「改」不是「重置」" in 正文,
        "规范: §2.9.1 写明重复注册是改不是重置",
        "注册一次就把用户的配额与停用抹回去，是替用户做决定",
    )

    实体节 = section_body(files[KERNEL], "## 6.1 核心实体", "## 6.2 核心实体关系")
    rep.check(
        "| user_tools |" in 实体节,
        "规范: §6.1 写明 user_tools 表",
        "表清单里得有这一行——改了实现就要有对应的规范",
    )
    rep.check(
        "`secret_ref` 存的是引用，不是密钥" in 实体节,
        "规范: §6.1 写明 secret_ref 存的是引用",
        "密钥不进数据库（docs/kernel.md §5.4）",
    )

    # 迁移：这一轮加了表，表数 34 → 35。
    迁移 = root / "migrations" / "009_user_tools.sql"
    if 迁移.exists():
        迁移内容 = 迁移.read_text(encoding="utf-8")
        rep.check(
            "CREATE TABLE user_tools (" in 迁移内容,
            "迁移: 有 user_tools 表",
            "光有前缀不算——user_tools_tmp 不是这张表",
        )
        rep.check(
            "表数 34 → 35" in 迁移内容,
            "迁移: 写明表数 34 → 35",
        )
        rep.check(
            "这里没有密钥本身" in 迁移内容,
            "迁移: 写明这里没有密钥本身",
        )
    else:
        rep.check(False, "迁移: 存在 migrations/009_user_tools.sql")

    # 领域：形态与密钥引用的校验。
    领域文件 = root / "crates" / "vp-domain" / "src" / "skill" / "user_tool.rs"
    if 领域文件.exists():
        领域内容 = 领域文件.read_text(encoding="utf-8")
        rep.check(
            "pub const 用户工具方法" in 领域内容,
            "代码: 用户工具的方法清单是写死的",
            "只认 GET、POST、PUT、PATCH、DELETE",
        )
        rep.check(
            "pub const 只读方法" in 领域内容,
            "代码: 只读方法与写方法分开",
            "只读不改外面的世界，写有外部副作用",
        )
        rep.check(
            "pub const 密钥引用前缀" in 领域内容,
            "代码: 密钥引用有固定前缀",
            "引用是「哪个变量」，不是值本身",
        )
        rep.check(
            "BuiltinConflict(String)" in 领域内容,
            "代码: 跟内置工具撞名被拦",
            "撞了就分不清调的是哪一个",
        )
        rep.check(
            "fn 检查密钥引用(" in 领域内容,
            "代码: 密钥引用在领域层校验",
            "长得像密钥的东西一律拒了",
        )
        rep.check(
            "pub fn 是只读(" in 领域内容,
            "代码: 能说出一个方法是不是只读",
            "界面与闸都要靠它判断要不要人点头",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/skill/user_tool.rs")

    # 端口：用户工具仓储。
    端口文件 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口文件.exists():
        端口内容 = 端口文件.read_text(encoding="utf-8").encode("utf-8").decode("utf-8")
        起点 = 端口内容.find("pub trait UserToolRepository {")
        段 = ""
        if 起点 >= 0:
            尾 = 端口内容.find("\n}", 起点)
            段 = 端口内容[起点:尾] if 尾 > 起点 else 端口内容[起点:]
        rep.check(
            "fn save_user_tool(" in 段,
            "代码: 用户工具仓储能存",
        )
        rep.check(
            "fn list_user_tools(" in 段,
            "代码: 用户工具仓储能列",
        )
        rep.check(
            "fn delete_user_tool(" in 段,
            "代码: 用户工具仓储能删",
        )
        # 注册表也要能删——留着那一行，权限闸还认一个调不了的工具。
        rep.check(
            "fn delete_tool(" in 端口内容,
            "代码: 工具注册表能删工具",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # 应用层：注册、列表、删除；注册表里也要留一行。
    服务文件 = root / "crates" / "vp-application" / "src" / "services" / "tool.rs"
    if 服务文件.exists():
        服务内容 = 服务文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn 注册用户工具(" in 服务内容,
            "代码: 工具服务能注册用户工具",
        )
        rep.check(
            "pub fn 用户工具列表(" in 服务内容,
            "代码: 工具服务能列用户工具",
        )
        rep.check(
            "pub fn 删除用户工具(" in 服务内容,
            "代码: 工具服务能删用户工具",
        )
        注册段 = ""
        起点 = 服务内容.find("pub fn 注册用户工具(")
        if 起点 >= 0:
            # **切到下一个 pub fn 为止**：按花括号切会在函数中间断开，
            # 真正要盯的那行就被切在外面——盯了个空段落。
            尾 = 服务内容.find("\n    pub fn ", 起点 + 1)
            注册段 = 服务内容[起点:尾] if 尾 > 起点 else 服务内容[起点:]
        rep.check(
            "self.tools.save_tool(" in 注册段,
            "代码: 注册用户工具时注册表里也写一行",
            "权限闸与配额闸查的是注册表",
        )
        rep.check(
            "self.tools.delete_tool(" in 服务内容,
            "代码: 删用户工具时注册表里那行也删",
            "留着它，权限闸还认一个调不了的工具",
        )
        # 入参收成一个结构体：七个参数平铺传，漏填与错位都没有编译器提醒。
        结构体段 = ""
        起点 = 服务内容.find("pub struct 注册用户工具入参 {")
        if 起点 >= 0:
            尾 = 服务内容.find("\n}", 起点)
            结构体段 = 服务内容[起点:尾] if 尾 > 起点 else 服务内容[起点:]
        rep.check(
            起点 >= 0,
            "代码: 有注册用户工具的入参结构体",
            "七个参数平铺着传，漏一个、错一个都没有编译器提醒",
        )
        后端字段 = re.findall(r"(?m)^\s+pub (\w+): ", 结构体段)
        rep.check(
            后端字段 == 用户工具入参字段,
            "代码: 入参结构体的字段就是那七项",
            "多一个少一个，前后端就对不上了",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/tool.rs")

    # 治理：技能工作流要认注册表里的工具。
    治理文件 = root / "crates" / "vp-application" / "src" / "services" / "governance.rs"
    if 治理文件.exists():
        治理内容 = 治理文件.read_text(encoding="utf-8").encode("utf-8").decode("utf-8")
        rep.check(
            "fn 可用工具名(" in 治理内容,
            "代码: 工作流校验认注册表里的工具",
            "只认内置目录的话，用户工具永远过不了发布校验",
        )
        rep.check(
            "list_tools(false)" in 治理内容,
            "代码: 可用工具名从注册表读",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/governance.rs")

    # 工作流形状检查要收得下注册表给的 String（内置目录给的是 &str）。
    工作流文件 = root / "crates" / "vp-governance-runtime" / "src" / "workflow.rs"
    if 工作流文件.exists():
        工作流内容 = 工作流文件.read_text(encoding="utf-8")
        rep.check(
            "pub fn 检查工作流<S: AsRef<str>>(" in 工作流内容,
            "代码: 工作流检查收得下两种工具清单",
            "内置目录给 &str、注册表给 String——只收一种的话，用户工具过不了发布校验",
        )
        rep.check(
            "已知工具.iter().any(" in 工作流内容,
            "代码: 工具名比较用 AsRef 逐个比",
            "直接 contains 只能比同一类型",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-governance-runtime/src/workflow.rs")

    # 执行运行时：用户工具通道。
    通道文件 = root / "crates" / "vp-executor-runtime" / "src" / "user.rs"
    if 通道文件.exists():
        通道内容 = 通道文件.read_text(encoding="utf-8")
        rep.check(
            "pub struct 用户工具通道" in 通道内容,
            "代码: 有用户工具的通道",
        )
        rep.check(
            "fn 取密钥(" in 通道内容,
            "代码: 密钥在执行那一刻从环境变量读",
            "执行那一刻读，配置改了不用重启",
        )
        确认段 = ""
        起点 = 通道内容.find("fn 需人工确认(")
        if 起点 >= 0:
            尾 = 通道内容.find("\n    }\n", 起点)
            确认段 = 通道内容[起点:尾] if 尾 > 起点 else 通道内容[起点:]
        rep.check(
            "只读方法" in 确认段,
            "代码: 写方法要人工确认",
            "有外部副作用的动作不能先放过去",
        )
        rep.check(
            "密钥" not in 确认段,
            "代码: 确认闸里不碰密钥",
            "密钥不进错误信息",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-executor-runtime/src/user.rs")

    # 壳：四个命令。
    壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "tool.rs"
    if 壳文件.exists():
        壳内容 = 壳文件.read_text(encoding="utf-8")
        for 名字 in (
            "pub fn register_user_tool(",
            "pub fn list_user_tools(",
            "pub fn get_user_tool(",
            "pub fn delete_user_tool(",
        ):
            rep.check(名字 in 壳内容, f"壳: 有 {名字}( 的命令")
        # 注册命令收一个入参结构体：键名就是「tool」，
        # 前端发的键要跟它一样——不一样的话，界面上的东西进不去后端。
        rep.check(
            "tool: 注册用户工具入参" in 壳内容,
            "壳: 注册命令收一个入参结构体",
            "七个参数平铺传，漏一个、错一个都没有编译器提醒",
        )
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/tool.rs")

    契约文件 = root / "apps" / "desktop" / "contract" / "tool.json"
    if 契约文件.exists():
        契约内容 = 契约文件.read_text(encoding="utf-8")
        rep.check(
            "register_user_tool" in 契约内容
            and "list_user_tools" in 契约内容
            and "get_user_tool" in 契约内容
            and "delete_user_tool" in 契约内容,
            "契约: tool.json 登记了四个用户工具命令",
        )
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/tool.json")

    # 前端：服务与界面。
    服务文件前端 = root / "apps" / "desktop" / "src" / "services" / "tool.ts"
    if 服务文件前端.exists():
        前端内容 = 服务文件前端.read_text(encoding="utf-8")
        rep.check(
            "export async function registerUserTool(" in 前端内容,
            "前端: 有注册用户工具的调用",
        )
        rep.check(
            "export async function listUserTools(" in 前端内容,
            "前端: 有列用户工具的调用",
        )
        rep.check(
            "export async function deleteUserTool(" in 前端内容,
            "前端: 有删用户工具的调用",
        )
        rep.check(
            "export interface UserTool {" in 前端内容,
            "前端: 用户工具有类型",
        )
        # **前端发的键要跟后端的字段逐字一致**：
        # 两边对不上，界面看着填好了，后端却收不到——
        # 这种错只在真跑起来的时候才炸。
        前端段 = ""
        起点 = 前端内容.find("tool: {")
        if 起点 >= 0:
            尾 = 前端内容.find("\n    }", 起点)
            前端段 = 前端内容[起点:尾] if 尾 > 起点 else 前端内容[起点:]
        前端字段 = re.findall(r"(?m)^\s+(\w+)\s*[,:]", 前端段)
        rep.check(
            起点 >= 0,
            "前端: 注册用户工具把工具收在 tool 这一个键里",
            "后端按 tool 这个键取入参；前端不这么发，界面填的东西就进不去",
        )
        rep.check(
            前端字段 == 用户工具入参字段,
            "前端: 发的字段与后端的入参结构体逐字一致",
            "字段名对不上，后端收到的就是空的",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/tool.ts")

    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        设置页内容 = 设置页.read_text(encoding="utf-8")
        rep.check(
            "onClick={() => void 保存用户工具()}" in 设置页内容,
            "前端: 界面上能保存用户工具",
            "表单上得有一个真能点的保存按钮",
        )
        rep.check(
            'placeholder="env:' in 设置页内容
            and "密钥引用（env:变量名）" in 设置页内容,
            "前端: 密钥填的是引用",
            "密钥本身不进数据库、不进界面",
        )
        rep.check(
            "写方法 · 要人点头" in 设置页内容,
            "前端: 写方法标出来要人点头",
            "不能让用户以为写方法已经能跑了",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    界面规范 = files.get(UI, "")
    用户工具节 = section_body(界面规范, "### 用户自定义工具", "### 执行通道")
    rep.check(
        "密钥填引用，不填密钥本身" in 用户工具节,
        "规范: docs/ui.md 写明密钥填引用不填密钥本身",
    )
    rep.check(
        "它也是执行通道" in 用户工具节,
        "规范: docs/ui.md 写明它也是执行通道",
        "它不是「本地的一个小函数」",
    )
    rep.check(
        "只有 GET 能真跑起来" in 用户工具节,
        "规范: docs/ui.md 写明现在只有 GET 能真跑起来",
        "点头的界面还没有，不能让人以为写方法已经能用了",
    )

    # 用例：钉住行为的用例得在。
    for 路径, 名字列表 in (
        (
            root / "crates" / "vp-application" / "tests" / "user_tool.rs",
            [
                "注册用户工具会在注册表里也留一行",
                "重复注册不动用户改过的配额与停用",
                "删除用户工具会把注册表里那一行也删掉",
                "技能工作流引用用户工具能过发布校验",
                "执行器调用户工具真的发了一次http",
                "用户工具也过配额闸",
                "写方法在确认闸就绪前跑不了",
            ],
        ),
        (
            root / "crates" / "vp-executor-runtime" / "tests" / "user_tool.rs",
            [
                "只读方法不用人点头",
                "写方法要有人点头",
                "密钥从环境变量读",
                "环境里没有那个变量就报错不带着空凭据去调",
                "密钥里有不能放进http头的字符要说清楚",
            ],
        ),
        (
            root / "crates" / "vp-domain" / "tests" / "user_tool.rs",
            [
                "密钥必须是引用不是密钥本身",
                "跟内置工具撞名不行",
                "地址不是http不行",
            ],
        ),
    ):
        if 路径.exists():
            用例内容 = 路径.read_text(encoding="utf-8")
            for 名字 in 名字列表:
                rep.check(
                    f"fn {名字}(" in 用例内容,
                    f"用例: {路径.name} 有用例钉住「{名字}」",
                    "盯的是用例函数名——注释里提到不算数",
                )
        else:
            rep.check(False, f"用例: 存在 {路径.relative_to(root)}")




def check_local_model(root: Path, files: dict[str, str], rep: Report) -> None:
    """本地模型链路：不要密钥、本地优先、模型列表是真发请求。

    依据 `docs/kernel.md` §2.13 与 `docs/ui.md` §4.8「本地模型」。

    盯五件事：
    - **本地供应方不要密钥**：本机推理服务默认没有密钥。
      「拿不到密钥就退回 mock」这条对它不成立。
    - **本地优先**：本地供应方启用且选了模型，就用它。
    - **模型列表是真发请求**：查的是代码里有没有 `GET {基址}/models`
      这一次调用，不是查一句文案。
    - **发不出去就报错**：不返回空列表、不退回 mock。
    - **界面那四条都在**：地址 / 模型列表 / 状态检查 / 选用模型。

    外加一条分工：**档案由应用层建，标识只有后端一份**——
    界面只报「选了哪个模型」。两边各写一份，早晚对不上。
    """
    print("\n[82] 本地模型链路")

    正文 = section_body(files[KERNEL], "## 2.13 本地模型链路", "# 3. 核心设计架构")
    rep.check(
        len(正文) > 0,
        "规范: docs/kernel.md 有「本地模型链路」一节",
        "本地供应方的规矩得写进领域 SSOT",
    )
    rep.check(
        "本地供应方不要密钥" in 正文,
        "规范: §2.13 写明本地供应方不要密钥",
        "本机推理服务默认没有密钥——这是协议形状决定的",
    )
    rep.check(
        "没有密钥就不发认证头" in 正文,
        "规范: §2.13 写明没有密钥就不发认证头",
        "发一个空的认证头只会让本机服务多问一句「你是谁」",
    )
    rep.check(
        "没选模型就不启用" in 正文,
        "规范: §2.13 写明没选模型就不启用",
        "拿一个猜的模型名去调，只会得到一句看不懂的「没这个模型」",
    )
    rep.check(
        "本地优先" in 正文,
        "规范: §2.13 写明供应方选择本地优先",
        "本机跑得快、不花钱、不外发",
    )
    rep.check(
        "模型列表与状态检查真的发请求" in 正文,
        "规范: §2.13 写明模型列表与状态检查真的发请求",
        "界面上那串模型名得是服务自己报的",
    )
    rep.check(
        "不返回一个空的冒充" in 正文,
        "规范: §2.13 写明发不出去就报错不返回空列表",
        "拿一个空数组冒充「服务上就这些模型」就是假话",
    )
    rep.check(
        "不与本机 mock 的 `local` 撞" in 正文,
        "规范: §2.13 写明供应方标识不与本机 mock 撞",
        "两个都叫 local，产物溯源里「用了哪个供应方」就分不清了",
    )
    rep.check(
        "档案由应用层建" in 正文,
        "规范: §2.13 写明模型档案由应用层建",
        "两边各写一份，早晚对不上",
    )
    rep.check(
        "供应方标识只有后端一份" in 正文,
        "规范: §2.13 写明供应方标识只有后端一份",
        "前端不自己写死这个标识",
    )

    # 供应方适配器：本地供应方与它发请求的那一处。
    适配器 = root / "crates" / "vp-provider" / "src" / "openai.rs"
    if 适配器.exists():
        适配器内容 = 适配器.read_text(encoding="utf-8")
        rep.check(
            'pub const LOCAL_PROVIDER_ID: &str = "local-openai";' in 适配器内容,
            "代码: 本地供应方标识是 local-openai",
            "标识只有后端一份：前端不自己写死",
        )
        rep.check(
            "pub fn new(" in 适配器内容 and "pub fn with_key(" in 适配器内容,
            "代码: 适配器有不要密钥与带密钥两个入口",
            "本机服务默认没有密钥——得有一个不配密钥的建法",
        )
        rep.check(
            "api_key: Option<String>" in 适配器内容,
            "代码: 密钥是可选的",
            "可选才谈得上「没有密钥就不发认证头」",
        )
        rep.check(
            "None => 请求.call()" in 适配器内容,
            "代码: 没有密钥时那个分支不发认证头",
            "发一个空的认证头只是让本机服务多问一句「你是谁」",
        )
        rep.check(
            'self.发get("/models")' in 适配器内容,
            "代码: 模型列表真的发 GET {基址}/models",
            "查的是这一次调用，不是查一句文案",
        )
        rep.check(
            'format!("{}/chat/completions", self.base_url)' in 适配器内容,
            "代码: 对话走 {基址}/chat/completions",
            "本机服务走 OpenAI 兼容协议",
        )
        rep.check(
            "连不上模型服务（{地址}）" in 适配器内容,
            "代码: 端点不通时报错里带着那个地址",
            "发不出去就说发不出去，得说得清是哪个地址",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/openai.rs")

    # 应用层：模型列表与状态检查真的走适配器。
    服务 = root / "crates" / "vp-application" / "src" / "services" / "settings.rs"
    if 服务.exists():
        服务内容 = 服务.read_text(encoding="utf-8")
        rep.check(
            "pub fn 本地模型列表" in 服务内容 and "供应方.模型列表()" in 服务内容,
            "代码: 模型列表走适配器的那一次请求",
            "自己编一个列表就是拿假话充数",
        )
        rep.check(
            "pub fn 本地模型状态" in 服务内容
            and "reachable: true" in 服务内容
            and "reachable: false" in 服务内容,
            "代码: 状态检查给出连上与连不上两种结论",
            "「看着正常」不算结论",
        )
        rep.check(
            "LocalModelNoEndpoint" in 服务内容,
            "代码: 没配地址就说没配",
            "不是一个猜的地址",
        )
        rep.check(
            "pub fn 选用本地模型(&self, 模型: &str)" in 服务内容
            and "LOCAL_PROVIDER_ID" in 服务内容
            and "save_model_profile" in 服务内容,
            "代码: 选用本地模型的档案在应用层建",
            "界面自己拼一份，拼歪了就是界面选的模型与后端跑的不是同一个",
        )
        rep.check(
            "pub fn 本地模型档案标识" in 服务内容
            and 'format!("{LOCAL_PROVIDER_ID}-{模型}")' in 服务内容,
            "代码: 档案标识的规矩只有一处写",
            "各写一份就等着两边慢慢长歪",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/settings.rs")

    # 应用层命令层：业务规则住在这一层，不在桌面壳里。
    命令层 = root / "crates" / "vp-application" / "src" / "commands" / "settings.rs"
    if 命令层.exists():
        命令层内容 = 命令层.read_text(encoding="utf-8")
        rep.check(
            "pub fn 选用本地模型(&self, 模型: &str)" in 命令层内容
            and "选用本地模型(模型)" in 命令层内容,
            "代码: 命令层有选用本地模型这一条",
            "业务规则住命令层，不在桌面壳里（§3.1）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/settings.rs")

    # 壳层：供应方选择——本地优先、不要密钥。
    供应方 = root / "apps" / "desktop" / "src-tauri" / "src" / "provider.rs"
    if 供应方.exists():
        供应方内容 = 供应方.read_text(encoding="utf-8")
        rep.check(
            "pub fn 解析本地供应方参数" in 供应方内容,
            "代码: 壳层有本地供应方的解析口",
        )
        解析体 = 取顶层块(供应方内容, "pub fn 解析本地供应方参数")
        rep.check(
            "密钥" not in 解析体,
            "代码: 本地供应方的解析不问密钥",
            "本机推理服务默认没有密钥——问了就等于启用不了",
        )
        rep.check(
            "LOCAL_PROVIDER_ID" in 解析体,
            "代码: 本地供应方的解析认的是那个标识",
        )
        选择体 = 取顶层块(供应方内容, "pub fn 选文本供应方从")
        rep.check(
            "解析本地供应方参数(settings)" in 选择体
            and 选择体.find("解析本地供应方参数") < 选择体.find("解析供应方参数("),
            "代码: 选供应方时本地优先",
            "本地跑得快、不花钱、不外发",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/provider.rs")

    # 前端：标识只有后端一份；调用都在。
    前端服务 = root / "apps" / "desktop" / "src" / "services" / "settings.ts"
    if 前端服务.exists():
        前端内容 = 前端服务.read_text(encoding="utf-8")
        rep.check(
            "export const 本地供应方标识" not in 前端内容,
            "前端: 本地供应方标识不在前端自己写一份",
            "两边各写一份，拼歪了就是界面选的模型与后端跑的不是同一个",
        )
        for 函数 in (
            "export async function fetchLocalModelEndpoint(",
            "export async function saveLocalModelEndpoint(",
            "export async function listLocalModels(",
            "export async function checkLocalModel(",
            "export async function selectLocalModel(",
        ):
            rep.check(函数 in 前端内容, f"前端: 有 {函数.split('(')[0].split()[-1]} 的调用")
        rep.check(
            "contract.commands.localModelSelect" in 前端内容,
            "前端: 选用本地模型走契约里的命令",
            "界面上选的模型得真的存下去",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/settings.ts")

    # 前端：生产代码里不出现本地供应方标识的字面量。
    前端源码 = root / "apps" / "desktop" / "src"
    if 前端源码.exists():
        抄了标识的 = []
        for 路径 in sorted(前端源码.rglob("*.ts")) + sorted(前端源码.rglob("*.tsx")):
            if 路径.name.endswith(".test.ts") or 路径.name.endswith(".test.tsx"):
                continue
            if "'local-openai'" in 路径.read_text(encoding="utf-8"):
                抄了标识的.append(路径.relative_to(root).as_posix())
        rep.check(
            not 抄了标识的,
            "前端: 生产代码里不写死本地供应方标识",
            f"标识只有后端一份：{抄了标识的}",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src")

    契约 = root / "apps" / "desktop" / "contract" / "settings.json"
    if 契约.exists():
        契约文本 = 契约.read_text(encoding="utf-8")
        for 命令 in (
            "local_model_get_endpoint",
            "local_model_save_endpoint",
            "local_model_list",
            "local_model_status",
            "local_model_select",
        ):
            rep.check(命令 in 契约文本, f"契约: settings.json 里有 {命令}")
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/settings.json")

    # 壳层：选用本地模型这一条也在（薄壳 + 可测的 `_of` 变体）。
    壳设置 = root / "apps" / "desktop" / "src-tauri" / "src" / "settings.rs"
    if 壳设置.exists():
        壳设置内容 = 壳设置.read_text(encoding="utf-8")
        rep.check(
            "pub fn local_model_select(" in 壳设置内容
            and "pub fn local_model_select_of(" in 壳设置内容,
            "代码: 壳层有选用本地模型的薄壳与可测的变体",
            "每个命令分两层：薄壳取状态，`_of` 才是逻辑",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/settings.rs")

    壳 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 壳.exists():
        壳内容 = 壳.read_text(encoding="utf-8")
        for 命令 in (
            "settings::local_model_get_endpoint",
            "settings::local_model_save_endpoint",
            "settings::local_model_list",
            "settings::local_model_status",
            "settings::local_model_select",
        ):
            rep.check(命令 in 壳内容, f"壳: 注册了 {命令}")
    else:
        rep.check(False, "壳: 存在 apps/desktop/src-tauri/src/lib.rs")

    # 界面：四条都在，且没有密钥那一项。
    设置页 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置页.exists():
        设置页内容 = 设置页.read_text(encoding="utf-8")
        for 标记 in ("本地模型地址", "读模型列表", "状态检查", "用它"):
            rep.check(标记 in 设置页内容, f"界面: 设置页有「{标记}」")
        rep.check(
            "listLocalModels(" in 设置页内容 and "checkLocalModel(" in 设置页内容,
            "界面: 列表与状态走的是后端的调用",
            "界面上的结论得有后台依据（§9.1）",
        )
        选用体 = 取函数体按缩进(设置页内容, "async function 选用本地模型", 2)
        rep.check(
            "selectLocalModel(" in 选用体,
            "界面: 选模型走的是后端那条命令",
            "本地供应方要知道跑哪个模型，靠的就是这份档案",
        )
        rep.check(
            "saveModelProfile(" not in 选用体
            and "model_profile_id" not in 选用体
            and "provider_id" not in 选用体,
            "界面: 选模型时界面自己不拼档案",
            "界面拼一份就多一份可能拼歪的规矩",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    界面规范 = files.get(UI, "")
    本地节 = section_body(界面规范, "### 本地模型", "### 语音配置")
    rep.check(
        len(本地节) > 0,
        "规范: docs/ui.md 设置页有「本地模型」这一块",
    )
    for 标记 in ("地址", "模型列表", "状态检查", "选用模型"):
        rep.check(标记 in 本地节, f"规范: docs/ui.md 写明本地模型有「{标记}」")
    rep.check(
        "没有密钥这一项" in 本地节,
        "规范: docs/ui.md 写明本地模型没有密钥这一项",
        "本机服务默认没有密钥",
    )
    rep.check(
        "不拿一个空列表冒充" in 本地节,
        "规范: docs/ui.md 写明发不出去就报错",
        "拿一个空列表冒充「服务上就这些模型」就是假话",
    )
    rep.check(
        "档案由后端建" in 本地节,
        "规范: docs/ui.md 写明选模型时档案由后端建",
        "界面自己拼一份，拼歪了就是界面选的模型与后端跑的不是同一个",
    )

    # 用例：钉住行为的用例得在。
    for 路径, 名字列表 in (
        (
            root / "crates" / "vp-provider" / "tests" / "openai.rs",
            [
                "模型列表是真的发请求读出来的",
                "对话能走通",
                "本地供应方不要密钥",
                "端点不通时如实报错不退回mock",
                "本地供应方标识不与mock撞",
            ],
        ),
        (
            root / "crates" / "vp-application" / "tests" / "local_model.rs",
            [
                "地址填进去存得下来读得回来",
                "模型列表是真的发请求读出来的",
                "端点不通时如实报错不静默",
                "状态检查说清楚连上了没有",
                "连不上时状态检查说不通",
                "没配地址就说没配",
                "选了模型就存成本地供应方的模型档案",
                "没选模型就存不下档案",
                "没配地址就选不了模型",
            ],
        ),
        (
            root / "apps" / "desktop" / "src-tauri" / "tests" / "provider_selection.rs",
            [
                "本地供应方启用时优先用本地",
                "本地供应方不借密钥",
                "本地供应方没选模型就不启用",
                "本地供应方停用时不用它",
                "后选的模型压过先选的",
            ],
        ),
    ):
        if 路径.exists():
            用例内容 = 路径.read_text(encoding="utf-8")
            for 名字 in 名字列表:
                rep.check(
                    f"fn {名字}(" in 用例内容,
                    f"用例: {路径.name} 有用例钉住「{名字}」",
                    "盯的是用例函数名——注释里提到不算数",
                )
        else:
            rep.check(False, f"用例: 存在 {路径.relative_to(root)}")

    前端用例 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.test.tsx"
    if 前端用例.exists():
        前端用例内容 = 前端用例.read_text(encoding="utf-8")
        for 名字 in (
            "本地模型地址能存下去",
            "本地供应方不填密钥",
            "模型列表是后端读出来的",
            "读不到模型清单时如实报错",
            "状态检查说清楚连上了没有",
            "选了模型就请后端存成本地供应方的模型档案",
            "存不下来的档案就说存不下来",
        ):
            rep.check(
                f"it('{名字}'" in 前端用例内容,
                f"用例: SettingsPage.test.tsx 有用例钉住「{名字}」",
                "盯的是用例名——注释里提到不算数",
            )
    else:
        rep.check(False, "用例: 存在 apps/desktop/src/pages/settings/SettingsPage.test.tsx")


def 取小节(文本: str, 标题: str) -> str:
    """截取某个 `## x.y 标题` 小节的文本。

    小节号会变（加一段就顺延），所以按标题找，不按号找。
    """
    匹配 = re.search(rf"^## \d+\.\d+ {re.escape(标题)}$", 文本, re.M)
    if not 匹配:
        return ""
    之后 = 文本[匹配.end() :]
    下一个 = re.search(r"^## \d+\.\d+ ", 之后, re.M)
    return 之后[: 下一个.start()] if 下一个 else 之后


def check_setup_guide_and_status(root: Path, files: dict[str, str], rep: Report) -> None:
    """用户手册补齐三段配置，README 与落地文档的「未实施」按现状改。

    依据 `docs/user-guide.md` 的交付物定位与 `AGENTS.md` §9.1：
    文档里说的每一件事都得以实现为准——**已落地的还写着「待做」，
    跟没做一样是假话**。

    盯两件事：
    - **手册里那几段真的写了**：本机推理服务、声音、工具配额。
    - **「未实施」的清单按现状**：已落地的不再列进去，还剩下的要写出来。
    """
    print("\n[83] 用户手册与现状收口")

    手册 = root / "docs" / "user-guide.md"
    if 手册.exists():
        手册内容 = 手册.read_text(encoding="utf-8")
        for 标题, 关键词 in (
            ("配本机推理服务", ("/v1", "读模型列表", "状态检查", "没有密钥这一项")),
            ("配声音", ("音色标识", "音调", "语速", "情绪", "创作工坊")),
            ("设工具配额", ("窗口内最多调", "窗口（秒）", "审计表")),
        ):
            小节 = 取小节(手册内容, 标题)
            rep.check(
                len(小节) > 0,
                f"用户手册: 有「{标题}」这一节",
                "配了却没写怎么配，等于没配",
            )
            for 词 in 关键词:
                rep.check(
                    词 in 小节,
                    f"用户手册: 「{标题}」写明 {词}",
                    "这一步要填什么、看到什么，都得写出来",
                )

        引擎节 = 取小节(手册内容, "配三个仓的路径")
        # 体检的正文锚点与解释器版本下限各查一条：
        # 表格里那句「身份体检」不算——那说的是素材，不是这一步体检。
        rep.check(
            "**体检**" in 引擎节,
            "用户手册: 引擎那一节写明了怎么体检",
            "体检逐项给结论：解释器、依赖、三个仓、版本",
        )
        rep.check(
            "3.7 以上" in 引擎节,
            "用户手册: 引擎那一节写明了解释器要 3.7 以上",
            "版本下限不写，装完跑不起来没人知道为什么",
        )
    else:
        rep.check(False, "代码: 存在 docs/user-guide.md")

    readme = files.get(README, "")
    rep.check(
        "工具的配额与超时" not in readme,
        "README: 不再说配额与超时没做",
        "配额与超时是执行器的第五道闸，已经落地了",
    )
    rep.check(
        "发布执行器（「浏览网页」「发布到渠道」要逐个接渠道）" not in readme,
        "README: 不再说发布执行器整块没做",
        "「浏览网页」与「微信公众号草稿箱」已经是通道了",
    )
    for 剩下 in (
        "别的发布渠道",
    ):
        rep.check(
            剩下 in readme,
            f"README: 「未实施」里写明还剩 {剩下}",
            "不说剩下的，用户以为全都能用了",
        )
    rep.check(
        "四类资产独立保存与独立版本化" not in readme,
        "README: 「未实施」里不再列四类资产独立版本化",
        "已经落地了还列在「未实施」里就是假话",
    )
    rep.check(
        "按技能或工具查执行过的任务" not in readme,
        "README: 不再说按技能查执行过的任务没做",
        "反查已经落地（`docs/kernel.md` §7.6），还列在「未实施」里就是假话",
    )

    落地 = root / "docs" / "superpowers" / "specs" / "2026-12-01-ui-backend-consistency-fixes.md"
    if 落地.exists():
        内容 = 落地.read_text(encoding="utf-8")
        起点 = 内容.find("## 6.1 下一轮顺序")
        终点 = 内容.find("## 6.2", 起点) if 起点 >= 0 else -1
        顺序节 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        for 项 in (
            "发布执行器",
            "工具配额与超时",
            "用户自定义工具",
            "音色 / 语速 / 音调",
            "本地模型链路",
        ):
            行 = ""
            for 候选 in 顺序节.splitlines():
                if 候选.startswith("| ") and 项 in 候选:
                    行 = 候选
                    break
            rep.check(
                len(行) > 0 and "待做" not in 行,
                f"落地文档: 「{项}」的状态按现状改了",
                "还写着待做，读者以为没做",
            )
    else:
        rep.check(False, "代码: 存在 docs/superpowers/specs/2026-12-01-ui-backend-consistency-fixes.md")


def check_task_lookup_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """按技能/工具反查任务：规范 ↔ 端口 ↔ 存储 ↔ 命令 ↔ 壳 ↔ 契约 ↔ 前端 ↔ 界面。

    依据 `docs/kernel.md` §7.6 与 `docs/ui.md` §4.1.3、§4.8。

    **这一轮的契约变了**：以前 `docs/ui.md` 写的是「执行上下文刻意不做这种索引，
    这一层另开一轮再定」，`docs/kernel.md` §7.2 的理由是「独立成表正是为了
    不依赖 SQLite JSON 的索引能力」。现在反查做得到，口径写在 §7.6，
    所以这一组判据盯的是新口径有没有真的落到代码里。

    **逐段截，不全文搜**：函数名出现在注释里一次，判据就绿了。
    这里认的是「这一段代码里的那一句」——端口的方法签名、存储层的
    SQL、命令层的中文方法、壳的注册、前端的调用点、界面的渲染。
    """
    print("\n[87] 按技能/工具反查任务（八段都得在）")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")

    # —— 一、规范 ——
    反查节 = section_body(kernel, "## 7.6 按技能/工具反查任务", "\n# 8. ")
    rep.check(反查节 != "", "规范: docs/kernel.md 写了 §7.6 反查任务的口径")
    rep.check(
        "按技能查" in 反查节 and "按工具查" in 反查节,
        "规范: §7.6 写了两条口径（按技能查、按工具查）",
    )
    rep.check(
        "task_steps.tool" in 反查节,
        "规范: §7.6 写明工具的第二个来源是任务步骤",
        "只写一个来源，界面上就会把「计划过」说成「做过」",
    )
    rep.check(
        "serde" in 反查节,
        "规范: §7.6 写明 JSON 列在 Rust 侧解析",
    )

    技能节 = section_body(ui, "### 详情面板·技能详情", "\n### 左栏·历史")
    rep.check(
        "用它跑过的任务" in 技能节,
        "docs/ui.md: 技能详情里有「用它跑过的任务」",
    )
    工具节 = section_body(ui, "### 工具", "\n### 用户自定义工具")
    rep.check(
        "看用过它的任务" in 工具节,
        "docs/ui.md: 工具那一块有「看用过它的任务」",
    )
    rep.check(
        "执行上下文刻意不做这种索引" not in ui,
        "docs/ui.md: 旧口径「执行上下文刻意不做这种索引」已经作废",
        "口径改了，正文里的旧句子要一起改掉",
    )

    # —— 二、端口 ——
    端口路径 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口路径.exists():
        端口内容 = 端口路径.read_text(encoding="utf-8")
        端口节 = section_body(端口内容, "pub trait TaskRepository {", "\n}")
        rep.check(
            "fn list_tasks_by_skill(" in 端口节,
            "代码: TaskRepository 有 list_tasks_by_skill",
        )
        rep.check(
            "fn list_tasks_by_tool(" in 端口节,
            "代码: TaskRepository 有 list_tasks_by_tool",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # —— 三、存储层：真的反查 ——
    存储路径 = root / "crates" / "vp-storage" / "src" / "repository" / "task.rs"
    if 存储路径.exists():
        存储内容 = 存储路径.read_text(encoding="utf-8")
        技能块 = 取函数块(存储内容, "fn list_tasks_by_skill(")
        rep.check(技能块 != "", "代码: 存储层有 list_tasks_by_skill")
        rep.check(
            "上下文登记" in 技能块,
            "代码: 按技能查用的是执行上下文登记",
            "读别的表就答非所问",
        )
        rep.check(
            "== skill_id" in 技能块,
            "代码: 按技能查比的是技能标识",
            "不比标识就答非所问",
        )
        工具块 = 取函数块(存储内容, "fn list_tasks_by_tool(")
        rep.check(工具块 != "", "代码: 存储层有 list_tasks_by_tool")
        rep.check(
            "== tool_id" in 工具块,
            "代码: 按工具查比的是工具标识",
            "不比标识就答非所问",
        )
        rep.check(
            "调过该工具的任务" in 工具块,
            "代码: 按工具查还看步骤里有没有真调过",
            "少了第二个来源，「计划过」就被说成「做过」",
        )
        # SQL 在两个辅助函数里，不在 trait 方法体内——所以分别截。
        登记块 = 取函数块(存储内容, "fn 上下文登记(")
        rep.check(
            "task_contexts" in 登记块,
            "代码: 执行上下文那条查询读的是 task_contexts",
        )
        rep.check(
            "skill_versions" in 登记块 and "tool_versions" in 登记块,
            "代码: 执行上下文把技能版本与工具版本都读出来",
        )
        rep.check(
            "t.person_id = ?1" in 登记块,
            "代码: 执行上下文那条查询按当前数字人筛",
            "不筛就是别人的任务也进来了",
        )
        步骤块 = 取函数块(存储内容, "fn 调过该工具的任务(")
        rep.check(
            "task_steps" in 步骤块 and "s.tool = ?2" in 步骤块,
            "代码: 步骤表那条查询真的按工具筛",
        )
        rep.check(
            "from_json" in 登记块,
            "代码: 执行上下文的 JSON 列在 Rust 侧解析",
            "存储层至今不用 SQL 的 JSON 函数，别在反查这里破例",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/task.rs")

    # —— 四、命令层 ——
    命令路径 = root / "crates" / "vp-application" / "src" / "commands" / "task.rs"
    if 命令路径.exists():
        命令内容 = 命令路径.read_text(encoding="utf-8")
        rep.check(
            "fn 按技能查任务(" in 命令内容,
            "代码: commands/task.rs 有 按技能查任务",
        )
        rep.check(
            "fn 按工具查任务(" in 命令内容,
            "代码: commands/task.rs 有 按工具查任务",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/task.rs")

    # —— 五、壳：命令与注册 ——
    壳路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "task.rs"
    if 壳路径.exists():
        壳内容 = 壳路径.read_text(encoding="utf-8")
        for 命令名 in ["list_tasks_by_skill", "list_tasks_by_tool"]:
            rep.check(f"pub fn {命令名}(" in 壳内容, f"壳: task.rs 有 {命令名} 命令")
            rep.check(f"pub fn {命令名}_of(" in 壳内容, f"壳: task.rs 有 {命令名}_of 可测函数")
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/task.rs")

    注册路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    注册内容 = 注册路径.read_text(encoding="utf-8") if 注册路径.exists() else ""
    for 命令名 in ["list_tasks_by_skill", "list_tasks_by_tool"]:
        rep.check(
            f"task::{命令名}," in 注册内容,
            f"壳: 注册了 task::{命令名}",
            "命令没进 generate_handler!——前端调了没人接",
        )

    # —— 六、契约 ——
    契约路径 = root / "apps" / "desktop" / "contract" / "task.json"
    契约命令: dict[str, str] = {}
    if 契约路径.exists():
        try:
            契约数据 = json.loads(契约路径.read_text(encoding="utf-8"))
            契约命令 = 契约数据.get("commands", {}) or {}
        except json.JSONDecodeError:
            契约命令 = {}
    else:
        rep.check(False, "契约: 存在 apps/desktop/contract/task.json")
    rep.check(
        契约命令.get("bySkill") == "list_tasks_by_skill",
        "契约: task.json 里 bySkill 指向 list_tasks_by_skill",
    )
    rep.check(
        契约命令.get("byTool") == "list_tasks_by_tool",
        "契约: task.json 里 byTool 指向 list_tasks_by_tool",
    )

    # —— 七、前端：真的调了 ——
    服务路径 = root / "apps" / "desktop" / "src" / "services" / "task.ts"
    if 服务路径.exists():
        服务内容 = 服务路径.read_text(encoding="utf-8")
        rep.check(
            "contract.commands.bySkill" in 服务内容,
            "前端: services/task.ts 调了 contract.commands.bySkill",
            "契约里有键、前端没调——这条命令没有调用点",
        )
        rep.check(
            "contract.commands.byTool" in 服务内容,
            "前端: services/task.ts 调了 contract.commands.byTool",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/task.ts")

    # —— 八、界面：真的渲染了 ——
    详情路径 = root / "apps" / "desktop" / "src" / "pages" / "main" / "SkillDetail.tsx"
    if 详情路径.exists():
        详情内容 = 详情路径.read_text(encoding="utf-8")
        rep.check(
            "用它跑过的任务" in 详情内容,
            "界面: 技能详情里渲染了「用它跑过的任务」",
        )
        rep.check(
            "TaskHitList" in 详情内容,
            "界面: 技能详情用的是共用的命中列表",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/main/SkillDetail.tsx")

    设置路径 = root / "apps" / "desktop" / "src" / "pages" / "settings" / "SettingsPage.tsx"
    if 设置路径.exists():
        设置内容 = 设置路径.read_text(encoding="utf-8")
        rep.check(
            "看用过它的任务" in 设置内容,
            "界面: 设置页的工具区有「看用过它的任务」",
        )
        rep.check(
            "fetchTasksByTool" in 设置内容,
            "界面: 设置页真的去查了用过它的任务",
            "按钮在、查询没接——点了什么也没发生",
        )
    else:
        rep.check(False, "界面: 存在 apps/desktop/src/pages/settings/SettingsPage.tsx")

    # —— 九、手册 ——
    手册路径 = root / "docs" / "user-guide.md"
    if 手册路径.exists():
        手册内容 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "看一个技能跑过哪些任务" in 手册内容,
            "手册: 用户手册讲了怎么查技能跑过哪些任务",
        )
        rep.check(
            "看用过它的任务" in 手册内容,
            "手册: 用户手册讲了怎么查工具用过哪些任务",
        )
    else:
        rep.check(False, "手册: 存在 docs/user-guide.md")

    # —— 十、后端有用例 ——
    存储测试 = root / "crates" / "vp-storage" / "tests" / "task_repository.rs"
    if 存储测试.exists():
        存储测试内容 = 存储测试.read_text(encoding="utf-8")
        rep.check(
            "按技能能查到跑过它的任务" in 存储测试内容,
            "用例: 存储层有按技能反查的用例",
        )
        rep.check(
            "按工具能查到登记过与真调过的任务" in 存储测试内容,
            "用例: 存储层有按工具反查的用例",
        )
    else:
        rep.check(False, "用例: 存在 crates/vp-storage/tests/task_repository.rs")

    应用测试 = root / "crates" / "vp-application" / "tests" / "task_service.rs"
    if 应用测试.exists():
        应用测试内容 = 应用测试.read_text(encoding="utf-8")
        rep.check(
            "按技能能查到跑过它的任务" in 应用测试内容,
            "用例: 应用层有按技能反查的用例",
        )
        rep.check(
            "命令层按技能查任务给出命中与版本" in 应用测试内容,
            "用例: 命令层有按技能反查的用例",
        )
    else:
        rep.check(False, "用例: 存在 crates/vp-application/tests/task_service.rs")

    壳测试 = root / "apps" / "desktop" / "src-tauri" / "tests" / "task_commands.rs"
    if 壳测试.exists():
        壳测试内容 = 壳测试.read_text(encoding="utf-8")
        rep.check(
            "按技能能查到这个技能跑过的任务" in 壳测试内容,
            "用例: 桌面壳有按技能反查的用例",
        )
        rep.check(
            "按工具能查到登记过与真调过的任务" in 壳测试内容,
            "用例: 桌面壳有按工具反查的用例",
        )
        rep.check(
            "list_tasks_by_skill" in 壳测试内容 and "list_tasks_by_tool" in 壳测试内容,
            "用例: 桌面壳的契约用例认得这两个命令",
            "契约里加了命令，壳的用例清单没跟上——它会报红",
        )
    else:
        rep.check(False, "用例: 存在 apps/desktop/src-tauri/tests/task_commands.rs")

    前端测试 = root / "apps" / "desktop" / "src" / "services" / "task.test.ts"
    if 前端测试.exists():
        前端测试内容 = 前端测试.read_text(encoding="utf-8")
        rep.check(
            "fetchTasksBySkill" in 前端测试内容 and "fetchTasksByTool" in 前端测试内容,
            "用例: 前端服务有按技能/按工具反查的用例",
        )
    else:
        rep.check(False, "用例: 存在 apps/desktop/src/services/task.test.ts")


def check_no_conflict_markers(root: Path, rep: Report) -> None:
    """仓库里不许有残留的合并冲突标记。

    **这条判据是被一次真的漏删抓出来的。** 2026-12-05 合并流水线加固分支时，
    README 的冲突解成了 ours 侧——内容全对——却忘了把标记行删掉。
    标记就那么留在 main 上，在 GitHub 上是一段肉眼可见的乱码，
    而当时那 1120 项守卫全绿。

    解冲突最容易出的错就是这一种：内容对，标记没删。
    所以「内容看着没问题」不能代替「标记确实没有」。

    判据分三档，避免误伤：

    - 行首是冲突头、尾或基（`<<<<<<<` / `>>>>>>>` / `|||||||`）——直接算冲突。
    - 单独一行七个等号，**且**它的上一行是空行或者也是等号——算冲突。
    - 单独一行七个等号，**上一行紧挨着标题文字**——**不算**：
      那是 Markdown 的 setext 下划线（`标题` 下面一行 `=======`），合法。

    注意 setext 那个「紧挨着」是指**上一行**，不能退化成「上一个非空行」：
    中间隔了空行就不是下划线了，那是解到一半留下的残渣。

    标记用字符拼出来，免得这段代码自己被自己判红。
    """
    print("\n[84] 仓库不许有残留的合并冲突标记")

    头 = "<" * 7
    尾 = ">" * 7
    基 = "|" * 7
    分隔 = "=" * 7

    后缀 = (
        ".md", ".rs", ".toml", ".json", ".ts", ".tsx", ".py", ".sql",
        ".yml", ".yaml", ".sh", ".css", ".html", ".txt", ".conf", ".lock",
    )
    无后缀文本 = {".gitignore"}
    跳过目录 = {"node_modules", "target", "dist", ".git", "__pycache__"}

    坏: list[str] = []
    for 目录, 子目录, 文件 in os.walk(root):
        子目录[:] = [名字 for 名字 in 子目录 if 名字 not in 跳过目录]
        for 名 in 文件:
            路径 = Path(目录) / 名
            if 路径.suffix not in 后缀 and 名 not in 无后缀文本:
                continue
            try:
                文本 = 路径.read_text(encoding="utf-8")
            except (UnicodeDecodeError, OSError):
                continue

            行们 = 文本.splitlines()
            有头尾 = any(行.startswith(头) or 行.startswith(尾) for 行 in 行们)
            有基 = any(行.startswith(基) for 行 in 行们)

            if 有头尾 or 有基:
                坏.append(f"{路径.relative_to(root)}")
                continue

            # 单独一行等号：紧挨着标题文字的，是 Markdown 的 setext 下划线，
            # 合法；前面是空行、或者连着上一行等号的，是解到一半的残渣。
            for 序, 行 in enumerate(行们):
                if 行.rstrip() != 分隔:
                    continue
                前一行 = 行们[序 - 1] if 序 > 0 else ""
                if not 前一行.strip() or 前一行.rstrip() == 分隔:
                    坏.append(f"{路径.relative_to(root)}")
                    break

    rep.check(
        not 坏,
        "仓库: 没有残留的合并冲突标记",
        f"解冲突时漏删了标记：{坏[:5]}",
    )


def check_guard_has_own_tests(root: Path, rep: Report) -> None:
    """守卫脚本自己有测试。

    **为什么这条判据非得有**：守卫是 8000 行 Python，是仓库里最复杂的
    单个文件，它自己一度零测试。它一旦有 bug，就变成「永远通过」的假守卫。

    更要命的是**「测试文件被删掉」这件事本身也查不出来**：
    `python -m unittest discover -s tools` 找不到用例时，
    它报的是 `Ran 0 tests` 加一个 `OK`——**绿灯**。
    所以「跑测试」不等于「有测试」。

    这条判据查三件事：
    - 测试文件在。
    - 用例数量不少于下限（防止把用例删到只剩一两个）。
    - 几条关键用例的名字还在（防止把最要紧的那几条删掉）。

    关键用例挑的是三类：抓得住缺陷的、放行合法写法的、
    以及「守卫在本仓上必须绿」的那道元测试。
    """
    print("\n[85] 守卫脚本自己有测试")

    测试文件 = root / "tools" / "test_check_docs_consistency.py"
    if not 测试文件.exists():
        rep.check(False, "守卫: 有自己的测试文件", "tools/test_check_docs_consistency.py 不在")
        return

    内容 = 测试文件.read_text(encoding="utf-8")

    用例数 = 内容.count("    def test_")
    rep.check(
        用例数 >= 15,
        "守卫: 测试用例不少于 15 条",
        f"只有 {用例数} 条——删多了就不是「有测试」了",
    )

    for 名字 in (
        "test_只有冲突头标记会红",
        "test_Markdown的setext下划线放行",
        "test_取接口块只截那一个",
        "test_本仓跑守卫必须全绿",
    ):
        rep.check(
            f"def {名字}(" in 内容,
            f"守卫: 测试里有「{名字}」",
            "这几条钉的是最容易悄悄坏掉的地方",
        )

    # —— `docs/ci.md` 里说的数得跟守卫自己的一样 ——
    # **那句话是给人看现状的**：数字对不上，文档就落后了，
    # 下一个人照着文档估工作量就估错了。
    ci文档路径 = root / "docs" / "ci.md"
    ci文档 = ci文档路径.read_text(encoding="utf-8") if ci文档路径.exists() else ""
    守卫源路径 = root / "tools" / "check-docs-consistency.py"
    组数 = (
        守卫源路径.read_text(encoding="utf-8").count('print("\\n[')
        if 守卫源路径.exists()
        else 0
    )
    说的组数 = re.findall(r"守卫有\s*(\d+)\s*组判据", ci文档)
    rep.check(
        bool(说的组数) and all(int(数) == 组数 for 数 in 说的组数),
        "文档: docs/ci.md 说的守卫组数与守卫自己的一样",
        f"守卫自己数出来是 {组数} 组——文档说的数对不上，"
        "读文档的人就会读到过期的现状",
    )
    说的用例数 = re.search(r"守卫自己的用例有\s*(\d+)\s*条", ci文档)
    rep.check(
        说的用例数 is not None and int(说的用例数.group(1)) == 用例数,
        "文档: docs/ci.md 说的守卫用例条数与守卫自己的一样",
        f"守卫自己数出来是 {用例数} 条——文档说的数对不上，"
        "读文档的人就会读到过期的现状",
    )


def check_guard_tests_run_in_ci(root: Path, rep: Report) -> None:
    """守卫的测试得真的在 CI 里跑。

    **为什么这条判据非得有**：第 85 组查的是「测试文件在不在、够不够多」，
    但没查「有没有人跑它」。把 CI 里那条 `unittest discover` 删掉，
    测试文件照样在、照样有 19 条用例，第 85 组照样绿——
    而守卫的测试一条都不会执行。这正是「假绿灯」的另一张脸：
    上一条守的是「测试在不在」，这一条守的是「测试跑不跑」。

    查三件事：
    - CI 的 docs job 里跑着 `unittest discover`。
    - 跑出来的那份日志被当 artifact 上传了（跑完就丢，等于没跑）。
    - `docs/ci.md` 写着这道检查——文档没写，下一个人会以为它不存在。
    """
    print("\n[86] 守卫的测试要在 CI 里真的跑起来")

    工作流 = root / ".github" / "workflows" / "ci.yml"
    if not 工作流.exists():
        rep.check(False, "CI: 有流水线定义文件", ".github/workflows/ci.yml 不在")
        return

    内容 = 工作流.read_text(encoding="utf-8")

    # 只看**命令行**，不看注释。
    # 注释里那句「`unittest discover` 找不到用例时报的是 Ran 0 tests」
    # 也在文件里，全文搜会被它骗过——这正是本仓库记着的那个坑
    # （同名成员骗过全文搜索）。命令删了，注释还留着，全文搜照样绿。
    命令行 = [
        行.strip() for 行 in 内容.splitlines()
        if 行.strip() and not 行.strip().startswith("#")
    ]

    rep.check(
        any(
            "unittest discover" in 行 and "tee guard-tests.log" in 行
            for 行 in 命令行
        ),
        "CI: 跑守卫脚本自己的测试，并把日志 tee 出来",
        "docs job 里没有「unittest discover ... | tee guard-tests.log」"
        "——守卫的测试不会被执行，或者跑了没留日志",
    )
    # 上传清单里的 `guard-tests.log` 是**独占一行**的路径项，
    # 与 tee 命令行不是同一行，所以能分开查。
    rep.check(
        any(行 == "guard-tests.log" for 行 in 命令行),
        "CI: 守卫测试的日志被上传",
        "上传清单里没有 guard-tests.log——跑完的日志没上传，等于跑完就丢",
    )

    文档 = root / "docs" / "ci.md"
    文档内容 = 文档.read_text(encoding="utf-8") if 文档.exists() else ""
    # 找的是**这道检查的名字**，不是 `unittest discover` 这串命令。
    # 那串命令在文档里还出现在「找不到用例时报的是 Ran 0 tests」那段警告里，
    # 只搜命令会把这句警告当成「文档写了这道检查」——
    # 删掉真正的说明那一行，守卫照样绿。
    rep.check(
        "守卫脚本自己的测试" in 文档内容,
        "文档: docs/ci.md 写着守卫测试这道检查",
        "docs/ci.md 里没有这道检查的说明——下一个人会以为它不存在",
    )


def check_persona_asset_version_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """四类资产独立保存与独立版本化：从规范到界面都得落地。

    依据 `docs/ui.md` §4.3.2 与 `docs/kernel.md` §2.1.1 / §6.1 A 组。

    这一项以前只写在规范里没做：版本号是四类共用一个全局的，
    改一句语气，身份、立场、审美的版本号也跟着顶上去——
    「每类资产独立版本化」在界面上是句空话。

    判据分四段看：规范说了什么、领域与仓储怎么存、应用层怎么算版本号、
    界面上看得见看不见。少一段就是没落地。
    """
    print("\n[88] 人格四类资产独立版本化")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")
    readme = files.get(README, "")

    # ---- 规范 ----
    契约节 = section_body(kernel, "### 2.1.1 人格契约", "### 2.1.2")
    rep.check(
        "四类资产独立版本化" in 契约节,
        "规范: docs/kernel.md §2.1.1 写明四类资产独立版本化",
    )

    表节 = section_body(kernel, "### A. 实例和人格", "### B. 知识")
    rep.check(
        "版本粒度" in 表节 and "逐类" in 表节,
        "规范: docs/kernel.md §6.1 A 组写明版本粒度是逐类的",
    )

    界面节 = section_body(ui, "## 4.3.2 页面布局", "## 4.3.3")
    rep.check(
        "每类资产独立保存与独立版本化" in 界面节,
        "规范: docs/ui.md §4.3.2 写明每类资产独立保存与独立版本化",
    )

    rep.check(
        "四类资产独立保存与独立版本化" not in readme,
        "README: 「未实施」里不再列四类资产独立版本化",
        "已经落地了还列在「未实施」里就是假话",
    )

    # ---- 领域与仓储 ----
    领域契约 = root / "crates" / "vp-domain" / "src" / "persona" / "contract.rs"
    if 领域契约.exists():
        内容 = 领域契约.read_text(encoding="utf-8")
        # 认行首的声明，不认注释里提到的名字。
        rep.check(
            any(
                行.strip().startswith("pub type AssetVersions =")
                for 行 in 内容.splitlines()
            ),
            "代码: 领域层有逐类版本号的类型",
            "没有这个类型，逐类版本号就无处安放",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/persona/contract.rs")

    领域发布 = root / "crates" / "vp-domain" / "src" / "persona" / "release.rs"
    if 领域发布.exists():
        内容 = 领域发布.read_text(encoding="utf-8")
        块 = 取函数块(内容, "pub fn new_draft_with_versions(")
        rep.check(
            "asset_version: version," in 块,
            "代码: 发布版本逐类记下各自的版本号",
            "写成四类共用的一个版本号，独立版本化就只是句空话",
        )
        rep.check(
            "versions" in 块 and "get(&kind)" in 块,
            "代码: 发布版本的版本号是从逐类版本表里取的",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/persona/release.rs")

    领域端口 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 领域端口.exists():
        内容 = 领域端口.read_text(encoding="utf-8")
        块 = 取trait块(内容, "PersonaRepository")
        rep.check(
            "fn save_asset(" in 块,
            "代码: 仓储接口按单类资产存取",
            "接口还是「整份契约一个版本号」，独立版本化存不进去",
        )
        rep.check(
            "fn latest_asset_version(" in 块,
            "代码: 仓储接口能报出某一类的最高版本号",
            "仓储不报最高版本，调用方就无从知道该升到第几版",
        )
        rep.check(
            "fn save_assets(" not in 块,
            "代码: 仓储接口不再有「四类共用一个版本号」的老接口",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    存储人格 = root / "crates" / "vp-storage" / "src" / "repository" / "persona.rs"
    if 存储人格.exists():
        内容 = 存储人格.read_text(encoding="utf-8")
        块 = 取函数块(内容, "fn latest_asset_version(")
        rep.check(
            "asset_kind = ?2" in 块,
            "代码: 存储层按资产类别取最高版本号",
            "取全局最高版本会让语气改一版把身份的版本号也顶上去",
        )
        块 = 取函数块(内容, "fn save_asset(")
        rep.check(
            "kind: AssetKind" in 块 and "asset_id(person_id, kind, version)" in 块,
            "代码: 存储层一次只存一类资产的某一版",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/persona.rs")

    迁移 = root / "migrations" / "001_initial.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        rep.check(
            "UNIQUE (person_id, asset_kind, version)" in 内容,
            "代码: 资产表的唯一键是逐类版本号",
            "四类共用一个版本号的话，这行唯一键就锁不住独立版本化",
        )
    else:
        rep.check(False, "代码: 存在 migrations/001_initial.sql")

    # ---- 应用层 ----
    服务路径 = root / "crates" / "vp-application" / "src" / "services" / "persona.rs"
    if 服务路径.exists():
        内容 = 服务路径.read_text(encoding="utf-8")
        rep.check(
            "fn next_asset_version(" not in 内容,
            "代码: 应用层不再有全局单一版本号的那套算法",
            "留着它就还会把四类写成同一个版本号",
        )
        块 = 取函数块(内容, "fn next_asset_versions(")
        rep.check(
            "latest_asset_version(" in 块 and "AssetKind::all()" in 块,
            "代码: 应用层逐类算下一个版本号",
        )
        rep.check(
            "checksum()" in 块,
            "代码: 内容没变的类别沿用原版本号",
            "不比内容就会每次保存都凭空升一版",
        )
        块 = 取函数块(内容, "pub fn save_draft(")
        rep.check(
            "save_asset(" in 块,
            "代码: 保存草稿时逐类写入资产",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/persona.rs")

    命令路径 = root / "crates" / "vp-application" / "src" / "commands" / "persona.rs"
    if 命令路径.exists():
        内容 = 命令路径.read_text(encoding="utf-8")
        rep.check(
            "pub asset_versions: AssetVersions" in 内容,
            "代码: 人格详情带着四类资产各自的版本号",
            "界面上要能看见「语气现在第几版」，得有这个字段",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/persona.rs")

    # ---- 界面 ----
    前端人格 = root / "apps" / "desktop" / "src" / "services" / "persona.ts"
    if 前端人格.exists():
        内容 = 前端人格.read_text(encoding="utf-8")
        详情块 = 取接口块(内容, "PersonaDetail")
        rep.check(
            "asset_versions: AssetVersions" in 详情块,
            "代码: 前端的人格详情有逐类版本号字段",
        )
        版本块 = 取接口块(内容, "PersonaVersion")
        rep.check(
            "items: PersonaReleaseItem[]" in 版本块,
            "代码: 前端的发布版本带着它引用的各类资产版本",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/persona.ts")

    人格页 = root / "apps" / "desktop" / "src" / "pages" / "persona" / "PersonaPage.tsx"
    if 人格页.exists():
        内容 = 人格页.read_text(encoding="utf-8")
        起点 = 内容.find('className="persona-tabs"')
        终点 = 内容.find("</div>", 起点) if 起点 >= 0 else -1
        区块 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        rep.check(
            "asset_versions" in 区块,
            "代码: 页签上显示每一类资产自己的版本号",
            "界面上看不见版本号，「独立版本化」用户无从验证",
        )
        起点 = 内容.find("当前人格版本")
        终点 = 内容.find("</p>", 起点) if 起点 >= 0 else -1
        区块 = 内容[起点:终点] if 起点 >= 0 and 终点 > 起点 else ""
        rep.check(
            "active_release_id" in 区块,
            "代码: 「当前人格版本」显示的是生效版本",
            "拿草稿顶替生效版本就是在骗人",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/persona/PersonaPage.tsx")


def check_markdown_body_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """稿子要看得见：回复与作品正文按 Markdown 渲染。

    依据 `docs/ui.md` §4.2.3、§4.6.5、§5.6。

    这一项以前是「有渲染器但没接上」：手册有 Markdown 渲染器，
    对话回复与作品正文却是原样摊着的字。而作品正文那一处更糟——
    **产物连类型都没记**，界面分不出正文与二进制，抽屉里只剩
    一个下载链接，正文一个字也看不见。

    判据分四段看：规范说了什么、渲染器本身安不安全、
    三个界面有没有接上、后端有没有把类型说清。少一段就是没落地。
    """
    print("\n[89] 稿子按 Markdown 看得见")
    ui = files.get(UI, "")

    # ---- 规范 ----
    对话节 = section_body(ui, "## 4.2.3 核心功能", "## 4.2.4")
    rep.check(
        "只对数字人的回复生效" in 对话节,
        "规范: docs/ui.md §4.2.3 写明 Markdown 渲染只对数字人的回复生效",
        "用户自己发的话原样显示——`**` 就是两个星号",
    )
    rep.check(
        "正文里的 HTML 只是文字" in 对话节,
        "规范: docs/ui.md §4.2.3 写明正文里的 HTML 只是文字",
        "回复是模型写的，不是可信页面——`<script>` 不得变成标签",
    )

    作品节 = section_body(ui, "## 4.6.5 作品管理", "# 4.7 人格进化 Evolution")
    rep.check(
        "产出按 Markdown 显示" in 作品节,
        "规范: docs/ui.md §4.6.5 写明创作产出按 Markdown 显示",
    )

    抽屉节 = section_body(ui, "## 5.6 作品抽屉", "# 6. UI 与系统架构的关系")
    rep.check(
        "正文要看得见" in 抽屉节,
        "规范: docs/ui.md §5.6 写明文章类产物在抽屉里直接摊开正文",
        "只给一个下载链接等于没给正文",
    )
    rep.check(
        "只有 Markdown 那一类按 Markdown 摊" in 抽屉节,
        "规范: docs/ui.md §5.6 写明只有 Markdown 那一类按 Markdown 摊",
        "JSON 之类的正文原样摊平——当成稿子排会把结构显示乱",
    )

    手册路径 = root / "docs" / "user-guide.md"
    if 手册路径.exists():
        手册 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "回复按 Markdown 排" in 手册,
            "规范: 手册讲明数字人的回复按 Markdown 排",
            "用户看不懂界面上发生的事",
        )
        rep.check(
            "产出按 Markdown 排" in 手册,
            "规范: 手册讲明创作产出按 Markdown 排",
        )
    else:
        rep.check(False, "代码: 存在 docs/user-guide.md")

    readme = files.get(README, "")
    rep.check(
        "稿子看得见" in readme,
        "README: 讲明稿子看得见——产物按扩展名记类型，回复与正文按 Markdown 摊开",
        "README 是本仓的门面，落地了的事得写上",
    )

    # ---- 渲染器 ----
    渲染器路径 = root / "apps" / "desktop" / "src" / "app" / "markdown.tsx"
    if 渲染器路径.exists():
        内容 = 渲染器路径.read_text(encoding="utf-8")
        rep.check(
            "export function 渲染正文(" in 内容,
            "代码: 渲染器导出「渲染一段正文」",
            "手册之外没有入口，稿子就摊不开",
        )
        rep.check(
            首个代码位置(内容, "dangerouslySetInnerHTML") < 0,
            "代码: 渲染器不把正文当 HTML 插进去",
            "正文进的是 React 节点，原文里的 HTML 只能是文字",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/app/markdown.tsx")

    # ---- 界面：三处都得接上 ----
    对话页 = root / "apps" / "desktop" / "src" / "pages" / "chat" / "ChatPage.tsx"
    if 对话页.exists():
        内容 = 对话页.read_text(encoding="utf-8")
        rep.check(
            首个代码位置(内容, "渲染正文(message.content)") >= 0,
            "代码: 数字人的回复按 Markdown 渲染",
        )
        # **只有回复渲染**：用户的话原样显示。
        # 判据是「渲染正文只在回复那一处出现」——
        # 连用户的话一起渲染，`**` 就被当成了粗体。
        rep.check(
            代码出现次数(内容, "渲染正文(message.content)") == 1,
            "代码: 只有数字人的回复走 Markdown 渲染",
            "用户自己发的话是人的话，不是稿子",
        )
        rep.check(
            '<p className="chat-message-content">{message.content}</p>' in 内容,
            "代码: 用户的消息原样摊着",
        )
        rep.check(
            首个代码位置(内容, "dangerouslySetInnerHTML") < 0,
            "代码: 对话页不把回复当 HTML 插进去",
        )

    # ---- 主界面：与对话页同一套渲染规矩（ui.md §4.1 对话流） ----
    # 主界面与对话页共用同一套会话数据，回复没道理两副面孔。
    主界面路径 = root / "apps" / "desktop" / "src" / "pages" / "main" / "MainPage.tsx"
    if 主界面路径.exists():
        主界面内容 = 主界面路径.read_text(encoding="utf-8")
        rep.check(
            首个代码位置(主界面内容, "渲染正文(消息.content)") >= 0,
            "代码: 主界面的数字人回复按 Markdown 渲染",
        )
        rep.check(
            代码出现次数(主界面内容, "渲染正文(消息.content)") == 1,
            "代码: 主界面只有数字人的回复走 Markdown 渲染",
            "用户自己发的话是人的话，不是稿子",
        )
        rep.check(
            '<p className="chat-message-content">{消息.content}</p>' in 主界面内容,
            "代码: 主界面用户的消息原样摊着",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/chat/ChatPage.tsx")

    抽屉 = root / "apps" / "desktop" / "src" / "components" / "drawers" / "ArtifactDrawer.tsx"
    if 抽屉.exists():
        内容 = 抽屉.read_text(encoding="utf-8")
        rep.check(
            首个代码位置(内容, "渲染正文(内容.text)") >= 0,
            "代码: 作品抽屉把正文按 Markdown 渲染",
            "母稿是 Markdown 写的，原样摊着看不见结构",
        )
        rep.check(
            首个代码位置(内容, "内容.mime_type === 'text/markdown'") >= 0,
            "代码: 抽屉只对 Markdown 那一类走 Markdown 渲染",
            "JSON 之类的正文原样摊平",
        )
        rep.check(
            首个代码位置(内容, "dangerouslySetInnerHTML") < 0,
            "代码: 抽屉不把正文当 HTML 插进去",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/components/drawers/ArtifactDrawer.tsx")

    工坊 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 工坊.exists():
        内容 = 工坊.read_text(encoding="utf-8")
        rep.check(
            首个代码位置(内容, "渲染正文(run.output)") >= 0,
            "代码: 创作工坊的产出按 Markdown 渲染",
        )
        rep.check(
            首个代码位置(内容, "dangerouslySetInnerHTML") < 0,
            "代码: 工坊不把产出当 HTML 插进去",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")

    # ---- 后端：产物得说清自己是什么类型 ----
    创作 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 创作.exists():
        内容 = 创作.read_text(encoding="utf-8")
        块 = 取函数块(内容, "fn 产物类型(")
        rep.check(
            "Some(\"md\") | Some(\"markdown\") => \"text/markdown\"" in 块,
            "代码: 产物类型按扩展名把母稿说成 Markdown",
            "类型不按文件说，界面就分不出正文与二进制",
        )
        块 = 取函数块(内容, "fn 登记产物(")
        rep.check(
            "产物.mime_type = Some(产物类型(&清单.路径));" in 块,
            "代码: 登记产物时把类型记上",
            "不记类型，抽屉里就只剩一个下载链接，正文一个字也看不见",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")


def check_artifact_lineage_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """产物关系要接进界面：分组、父产物链、引擎溯源、来源步骤配对。

    依据 `docs/ui.md` §5.6 与 `docs/kernel.md` §7.5.1。

    这一项以前是「数据层已落、界面断在契约」：存储层早就有
    `parent_artifact_id` / `source_step_id` / `engine_id` 三对列，
    前端类型与界面却一个字段都不接——「这条片子是哪一版引擎做的、
    从哪件母稿来的」在界面上答不上来，只能查库。

    判据分四段看：规范说了什么、抽屉接没接、前端类型带没带、
    任务详情的步骤认不认得出自己的产物。少一段就是没落地。
    """
    print("\n[129] 产物关系接进界面")
    ui = files.get(UI, "")

    # ---- 规范：§5.6 得说分组、来源链与引擎 ----
    抽屉节 = section_body(
        ui, "## 5.6 作品抽屉（全局面板，非独立页面）", "---\n\n# 6."
    )
    rep.check(
        "博客 / 图文 / 视频" in 抽屉节 and "空组不出现" in 抽屉节,
        "规范: docs/ui.md §5.6 写明作品按博客 / 图文 / 视频分组",
        "分组没了，抽屉又退回一锅炖——用户看不出哪条是哪条链",
    )
    rep.check(
        "有父产物就把来源链摊开" in 抽屉节,
        "规范: docs/ui.md §5.6 写明预览要摊开父产物链",
        "链不摊开，`parent_artifact_id` 就只是库里的一个列",
    )
    rep.check(
        "引擎" in 抽屉节 and "身份契约" in 抽屉节,
        "规范: docs/ui.md §5.6 写明溯源面板带引擎与身份契约",
        "「哪一版引擎做的」答不上来，溯源就少了一环",
    )

    # ---- 抽屉：分组、链、引擎都真的渲染 ----
    抽屉 = root / "apps" / "desktop" / "src" / "components" / "drawers" / "ArtifactDrawer.tsx"
    if 抽屉.exists():
        内容 = 抽屉.read_text(encoding="utf-8")
        rep.check(
            "function 作品组(" in 内容
            and "parent_artifact_id ? '图文' : '博客'" in 内容,
            "代码: 作品抽屉按父产物推导分组（有父产物的文字稿是图文）",
            "母稿与图文都是文字，模态分不开它们——分界线是父产物",
        )
        rep.check(
            "function 父产物链(" in 内容,
            "代码: 作品抽屉把父产物串成链",
        )
        rep.check(
            "无（平台自己做的）" in 内容,
            "代码: 平台自己做的产物如实说没有引擎",
            "拿引擎字段空着装作有引擎，与「不说假话」相反",
        )
        块 = 取函数块(内容, "function 短摘要(")
        rep.check(
            bool(块) and "slice(0, 12)" in 块,
            "代码: 引擎提交号与身份契约只给头 12 位",
            "整串 64 位没人看得下去",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/components/drawers/ArtifactDrawer.tsx")

    # ---- 前端类型：字段得真的在契约上 ----
    类型 = root / "apps" / "desktop" / "src" / "services" / "model.ts"
    if 类型.exists():
        内容 = 类型.read_text(encoding="utf-8")
        rep.check(
            "parent_artifact_id: string | null" in 内容
            and "source_step_id: string | null" in 内容,
            "代码: 前端 Artifact 类型带父产物与来源步骤",
            "存储层的列不进前端类型，界面就永远是瞎的",
        )
        rep.check(
            "engine_id: string | null" in 内容
            and "engine_version: string | null" in 内容
            and "identity_contract_version: string | null" in 内容,
            "代码: 前端 Provenance 类型带引擎与身份契约",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/model.ts")

    # ---- 任务详情：步骤认得出自己的产物 ----
    工坊 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 工坊.exists():
        内容 = 工坊.read_text(encoding="utf-8")
        rep.check(
            "artifact.source_step_id === 组.行.step_id" in 内容,
            "代码: 任务详情的产物按来源步骤行配对",
            "按步骤名配对会把重跑前后的产物算混——产物认行不打名",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")


def check_verification_detail_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """核验要说得清为什么：逐层明细落库，界面显示得出来。

    依据 `docs/kernel.md` §2.7.5、`docs/ui.md` §知识核验展示。

    这一项以前是「规范写了，实现没做」：`docs/ui.md` 早就写着「校验项逐条结果」
    与「复核人、复核时间」，可库里只有一串摘要
    （`L0:pass,L1:pass,L2:skip,L3:n/a`）——问「为什么这条没过」答不上来，
    人工裁决是谁裁的也没地方记。更糟的是裁决只改状态不改摘要，
    库里会留下「状态通过、摘要 L3:pending」这种自相矛盾的记录。

    判据分五段看：规范说了什么、迁移与表在不在、领域模型带不带明细、
    存不存得进去、界面显不显示。少一段就是没落地。
    """
    print("\n[90] 核验逐层明细落库")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")

    # ---- 规范 ----
    核验节 = section_body(kernel, "### 2.7.5 知识条目完整字段", "### 2.7.6")
    rep.check(
        "verification_layer_records" in 核验节,
        "规范: docs/kernel.md §2.7.5 写明逐层明细表 verification_layer_records",
        "摘要串答不了「为什么」——判据逐条结果得有个落点",
    )
    rep.check(
        "没跑过的层没有核验人" in 核验节,
        "规范: docs/kernel.md §2.7.5 写明没跑过的层没有核验人",
        "给它挂个核验人等于说「有人核过这一层」",
    )
    rep.check(
        "摘要与明细不许互相矛盾" in 核验节,
        "规范: docs/kernel.md §2.7.5 写明摘要与明细不许互相矛盾",
        "裁决改了 L3，摘要里 L3 那一段必须跟着改",
    )

    展示节 = section_body(ui, "### 知识核验展示", "### 知识详情")
    rep.check(
        "数据来源是逐层明细" in 展示节,
        "规范: docs/ui.md 写明核验面板显示的是逐层明细",
        "界面现编的话，用户看到的还是假数据",
    )
    rep.check(
        "没核过" in 展示节,
        "规范: docs/ui.md 写明没跑过的层显示「没核过」",
        "显示「系统核验」是把没做的事说成做了",
    )

    手册路径 = root / "docs" / "user-guide.md"
    if 手册路径.exists():
        手册 = 手册路径.read_text(encoding="utf-8")
        rep.check(
            "没核过" in 手册,
            "规范: 手册讲明没跑过的层显示「没核过」",
        )
        rep.check(
            "核验人" in 手册 and "核验时间" in 手册,
            "规范: 手册讲明逐层有核验人与核验时间",
        )
    else:
        rep.check(False, "代码: 存在 docs/user-guide.md")

    # ---- 迁移与表 ----
    迁移路径 = root / "migrations" / "010_verification_layer_records.sql"
    if 迁移路径.exists():
        迁移 = 迁移路径.read_text(encoding="utf-8")
        for 列 in ("knowledge_id", "layer", "outcome", "note", "verifier", "verified_at"):
            rep.check(
                列 in 迁移,
                f"迁移: verification_layer_records 有 {列} 列",
                "逐层明细缺这一列，就答不出这一层的问题",
            )
    else:
        rep.check(False, "代码: 存在 migrations/010_verification_layer_records.sql")

    迁移器路径 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    if 迁移器路径.exists():
        迁移器 = 迁移器路径.read_text(encoding="utf-8")
        rep.check(
            "010_verification_layer_records.sql" in 迁移器,
            "代码: 迁移执行器登记了第 10 号迁移",
            "迁移文件写了不登记，等于没建表",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/sqlite/migrate.rs")

    # ---- 领域模型 ----
    领域路径 = root / "crates" / "vp-domain" / "src" / "knowledge" / "verification.rs"
    if 领域路径.exists():
        内容 = 领域路径.read_text(encoding="utf-8")
        记录块 = 取函数块(内容, "pub struct VerificationRecord")
        rep.check(
            "pub verifier: Option<Verifier>" in 记录块,
            "代码: 单层核验记录带核验人",
            "没有核验人，就答不出「哪一层是谁做的」",
        )
        rep.check(
            "pub verified_at: Option<DateTime<Utc>>" in 记录块,
            "代码: 单层核验记录带核验时间",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/knowledge/verification.rs")

    条目路径 = root / "crates" / "vp-domain" / "src" / "knowledge" / "item.rs"
    if 条目路径.exists():
        内容 = 条目路径.read_text(encoding="utf-8")
        rep.check(
            "pub verification_details: Vec<VerificationRecord>" in 内容,
            "代码: 知识条目带逐层明细",
            "明细不挂在条目上，存进去就没地方取",
        )
        核验块 = 取函数块(内容, "pub fn apply_verification(")
        rep.check(
            "self.verification_details = outcome.layers.clone();" in 核验块,
            "代码: 核验结果连同明细一起存",
            "只存摘要，明细就丢了",
        )
        裁决块 = 取函数块(内容, "pub fn record_human_review(")
        rep.check(
            "self.verification_layers = Some(self.新摘要(结论));" in 裁决块,
            "代码: 人工裁决把摘要一起改掉",
            "只改状态不改摘要，库里会留下「状态通过、摘要 L3:pending」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/knowledge/item.rs")

    # ---- 存得进去 ----
    仓储路径 = (
        root / "crates" / "vp-storage" / "src" / "repository" / "knowledge.rs"
    )
    if 仓储路径.exists():
        内容 = 仓储路径.read_text(encoding="utf-8")
        rep.check(
            "INSERT INTO verification_layer_records" in 内容,
            "代码: 仓储把逐层明细写进库",
            "不落库，界面上的说明是现编的",
        )
        rep.check(
            "DELETE FROM verification_layer_records WHERE knowledge_id = ?1" in 内容,
            "代码: 重写明细前先删旧的",
            "明细是全量状态不是增量日志——旧行留着就是假的",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/knowledge.rs")

    # ---- 界面显示 ----
    知识页路径 = root / "apps" / "desktop" / "src" / "pages" / "knowledge" / "KnowledgePage.tsx"
    if 知识页路径.exists():
        内容 = 知识页路径.read_text(encoding="utf-8")
        rep.check(
            "item.verification_details" in 内容,
            "代码: 知识页读逐层明细",
            "明细落库了却没人看，等于没做",
        )
        # **三样都要渲染出来**：只读明细却不显示说明与时间，
        # 用户看到的还是一句「通过」——那跟以前没区别。
        rep.check(
            "一层.note" in 内容,
            "代码: 知识页显示每一层的说明",
            "判据逐条结果不给用户看，「为什么没过」还是答不上来",
        )
        rep.check(
            "一层.verified_at" in 内容,
            "代码: 知识页显示每一层的核验时间",
        )
        rep.check(
            "核验人说法" in 内容,
            "代码: 知识页把核验人显示成人话",
            "直接显示 deterministic，用户看不懂",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/knowledge/KnowledgePage.tsx")

    服务路径 = root / "apps" / "desktop" / "src" / "services" / "knowledge.ts"
    if 服务路径.exists():
        内容 = 服务路径.read_text(encoding="utf-8")
        rep.check(
            "verification_details: VerificationRecord[];" in 内容,
            "契约: 前端条目类型带逐层明细",
            "类型对不上，后端多发的字段前端就看不见",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/knowledge.ts")


def check_semantic_verification_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """L2 语义核验要真跑得起来，不是文档里的一句设想。

    依据 `docs/kernel.md` §2.7.4、`docs/ui.md` §4.4.3 与 §4.8。

    这一项以前是「规范写了，实现没做」：`docs/kernel.md` 早写着
    「L2 只在 L0、L1 均通过后运行」「只发送当前条目与其原文」，
    可整条链路上没有一处构造过 `SemanticOutcome`——
    端口没有、调用点没有、开关没读、界面也没给勾选项。
    规范里的一句「可选」，在代码里等于「没有」。

    判据分六段看：规范说了什么、领域层有没有端口、运行时有没有调用点、
    应用层有没有实现与开关、壳有没有装配、界面有没有勾选项。
    **少一段就是没落地**——只写文档、或只写一半，都得报红。

    判据盯的是**具体那一段代码**（用取函数块、取trait块截出来），
    不是全文搜：同一个词在别处出现一次，这组判据就绿了，
    而真正该跑的地方已经空了（`AGENTS.md` §5.2 记的坑）。
    """
    print("\n[91] L2 语义核验跑得起来")
    kernel = files.get(KERNEL, "")
    ui = files.get(UI, "")

    # ---- 规范 ----
    核验节 = section_body(kernel, "### 2.7.4 知识核验分层", "### 2.7.5")
    rep.check(
        "L2 怎么跑起来" in 核验节,
        "规范: docs/kernel.md §2.7.4 写明 L2 怎么跑起来",
        "只写「L2 可选」不写怎么跑，实现就会一直缺一块",
    )
    rep.check(
        "只发送当前条目正文与它的来源正文" in 核验节,
        "规范: docs/kernel.md §2.7.4 写明 L2 只发当前条目与它的来源正文",
        "隐私边界写不清，实现就可能把整个知识库发出去",
    )
    rep.check(
        "一次导入判别一次" in 核验节,
        "规范: docs/kernel.md §2.7.4 写明判别的粒度是一次导入一次",
        "逐切片判既慢又贵，还会让同一段原文被反复发出去",
    )
    rep.check(
        "模型这一趟没成，不等于通过" in 核验节,
        "规范: docs/kernel.md §2.7.4 写明模型没跑成不算通过",
        "拿一次没跑成的核验充数，条目就被悄悄放行了",
    )
    rep.check(
        "「跳过」与「未启用」不是一回事" in 核验节,
        "规范: docs/kernel.md §2.7.4 区分「跳过」与「未启用」",
        "两种都叫 skip，界面上就看不出发生了什么",
    )

    展示节 = section_body(ui, "### 知识核验展示", "### 知识详情")
    rep.check(
        "已跳过" in 展示节,
        "规范: docs/ui.md 写明 L2 启用了却没跑显示「已跳过」",
        "说成「未启用」就是把一次没跑成的核验说成一次没做",
    )
    # 结束锚点跟着界面走：设置页那一块的区域名是「隐私配置」
    # （`SettingsPage.tsx` 的 `aria-label="隐私配置"`），docs/ui.md 已按实现改名。
    设置节 = section_body(ui, "### 知识核验设置", "### 隐私配置")
    rep.check(
        "本次导入启用语义核验" in 设置节,
        "规范: docs/ui.md 写明导入批次有单独的语义核验勾选项",
    )
    rep.check(
        "不会发送整个知识库" in 设置节,
        "规范: docs/ui.md 写明勾选项旁要说明不会发送整个知识库",
        "用户点了头也不知道发了什么",
    )

    # ---- 领域层：端口 ----
    端口路径 = root / "crates" / "vp-domain" / "src" / "knowledge" / "semantic.rs"
    if 端口路径.exists():
        内容 = 端口路径.read_text(encoding="utf-8")
        # 用取函数块而不是取trait块：这个 trait 带 `Send + Sync` 约束，
        # 声明不是「pub trait X {」，按 trait 块截会截不到。
        端口块 = 取函数块(内容, "pub trait 语义判别器")
        rep.check(
            块里有代码(端口块, "fn 判别("),
            "代码: 领域层有语义判别器端口",
            "端口没有，运行时就没有地方调模型",
        )
        rep.check(
            块里有代码(端口块, "fn 情况("),
            "代码: 判别器要能说出自己是本地、远程还是占位",
            "调用方不知道背后是什么模型，就没法决定能不能发出去",
        )
        请求块 = 取函数块(内容, "pub struct 语义判别请求")
        rep.check(
            块里有代码(请求块, "pub 条目正文: String") and 块里有代码(请求块, "pub 来源正文: String"),
            "代码: 判别请求带条目正文与来源正文",
            "少一样就判不了保真",
        )
        # **只数个数**：多带一个字段同样是越界——
        # 判据只盯「该有的有没有」的话，多出来的就漏了。
        请求字段 = [
            行.strip()
            for 行 in 请求块.splitlines()
            if 行.strip().startswith("pub ") and "struct " not in 行
        ]
        rep.check(
            len(请求字段) == 2,
            "代码: 判别请求只有条目正文与来源正文两个字段",
            f"实际有 {len(请求字段)} 个：{请求字段}——多带一样就是把没打算发的东西发出去了",
        )
        安排块 = 取函数块(内容, "pub enum 语义核验安排")
        rep.check(
            块里有代码(安排块, "未启用") and 块里有代码(安排块, "跳过") and 块里有代码(安排块, "判定"),
            "代码: 语义核验安排分未启用、跳过与判定三种",
            "少一种就得拿别的顶——把没跑成说成没开",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/knowledge/semantic.rs")

    # ---- 运行时：调用点 ----
    运行时路径 = root / "crates" / "vp-knowledge-runtime" / "src" / "runtime.rs"
    if 运行时路径.exists():
        内容 = 运行时路径.read_text(encoding="utf-8")
        主流程 = 取函数块(内容, "fn import_inner")
        rep.check(
            "判语义(" in 主流程,
            "代码: 导入主流程走语义核验",
            "主流程不调，L2 永远不会被触发",
        )
        rep.check(
            块里有代码(内容, "pub fn import_with_semantic"),
            "代码: 运行时对外有带语义核验的导入入口",
        )
        判语义块 = 取函数块(内容, "fn 判语义")
        rep.check(
            块里有代码(判语义块, "全部通过()"),
            "代码: L2 只在 L0、L1 都通过后才调模型",
            "不可溯源的内容不值得花那次模型调用",
        )
        rep.check(
            块里有代码(判语义块, "判别器.判别(&请求)"),
            "代码: 运行时真的调了判别器",
            "光算不算通过，光有端口没有调用等于没做",
        )
        rep.check(
            块里有代码(判语义块, "没跑成"),
            "代码: 模型这一趟没成记成没跑成",
            "记成通过就是拿一次没跑成的核验充数",
        )
        rep.check(
            块里有代码(判语义块, "条目正文") and 块里有代码(判语义块, "来源正文"),
            "代码: 只把当前条目与它的来源正文发给判别器",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-knowledge-runtime/src/runtime.rs")

    # ---- 供应方性质 ----
    性质路径 = root / "crates" / "vp-provider" / "src" / "nature.rs"
    if 性质路径.exists():
        内容 = 性质路径.read_text(encoding="utf-8")
        性质块 = 取函数块(内容, "pub fn 供应方性质")
        rep.check(
            块里有代码(性质块, "供应方性质::占位"),
            "代码: 供应方性质分得清占位模型",
            "拿假模型的结论当核验依据，等于拿假话当证据",
        )
        rep.check(
            块里有代码(性质块, "供应方性质::本地") and 块里有代码(性质块, "供应方性质::远程"),
            "代码: 供应方性质分得清本地与远程",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-provider/src/nature.rs")

    # ---- 应用层：实现与开关 ----
    判别器路径 = root / "crates" / "vp-application" / "src" / "services" / "knowledge_judge.rs"
    if 判别器路径.exists():
        内容 = 判别器路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, "impl 语义判别器 for 模型语义判别器"),
            "代码: 应用层实现了语义判别器端口",
            "端口没有实现，等于没有判别器",
        )
        判别块 = 取函数块(内容, "fn 判别(&self")
        rep.check(
            块里有代码(判别块, "GenerationRequest"),
            "代码: 判别器真的发一次模型请求",
        )
        rep.check(
            块里有代码(判别块, "拼输入(请求)"),
            "代码: 判别器只把两段正文拼给模型",
        )
        解析块 = 取函数块(内容, "pub fn 解析结论")
        rep.check(
            块里有代码(解析块, "SemanticVerdict::Consistent")
            and 块里有代码(解析块, "SemanticVerdict::Inconsistent")
            and 块里有代码(解析块, "SemanticVerdict::Uncertain"),
            "代码: 模型的三种结论都认得出来",
            "认不出来的结论宁可报错，也不能自己猜一个",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/knowledge_judge.rs")

    服务路径 = root / "crates" / "vp-application" / "src" / "services" / "knowledge.rs"
    if 服务路径.exists():
        内容 = 服务路径.read_text(encoding="utf-8")
        安排块 = 取函数块(内容, "fn 语义安排")
        rep.check(
            块里有代码(安排块, "SWITCH_L2_SEMANTIC"),
            "代码: L2 的全局开关在应用层读",
            "开关没人读，勾选框就是个摆设",
        )
        rep.check(
            块里有代码(安排块, "判别器情况::占位 => Ok(语义核验安排::跳过("),
            "代码: 占位模型不许当核验依据",
            "占位模型判出来的结论不算数——拿它当核验依据等于拿假话当证据",
        )
        rep.check(
            块里有代码(安排块, "语义核验安排::跳过"),
            "代码: 不能跑的时候记跳过并说明原因",
            "说成「未启用」，用户就看不出发生过什么",
        )
        隐私块 = 取函数块(内容, "fn 允许发往远程")
        rep.check(
            块里有代码(隐私块, "SWITCH_ALLOW_REMOTE_CALLS")
            and 块里有代码(隐私块, "SWITCH_ALLOW_KNOWLEDGE_CHUNKS"),
            "代码: 远程模型要两个隐私开关都开",
            "少开一个都不发——L2 发的就是知识正文",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/knowledge.rs")

    # ---- 命令层：契约 ----
    命令路径 = root / "crates" / "vp-application" / "src" / "commands" / "knowledge.rs"
    if 命令路径.exists():
        内容 = 命令路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, "pub enable_semantic_verification: Option<bool>"),
            "契约: 导入 DTO 带这一批的语义核验开关",
            "DTO 少这个字段，前端勾了也传不过来",
        )
        导入块 = 取函数块(内容, "pub fn 导入知识(")
        rep.check(
            块里有代码(导入块, "enable_semantic_verification"),
            "代码: 导入把这一批的选择传下去",
        )
        导入文件块 = 取函数块(内容, "pub fn 导入知识文件(")
        rep.check(
            块里有代码(导入文件块, "enable_semantic_verification"),
            "代码: 文件导入把这一批的选择传下去",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/knowledge.rs")

    # ---- 壳：装配 ----
    壳路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    if 壳路径.exists():
        内容 = 壳路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, "pub judge: Box<dyn vp_domain::knowledge::语义判别器>"),
            "代码: 壳的状态里挂着语义判别器",
            "组合根不装配，判别器就永远挂不上",
        )
        rep.check(
            块里有代码(内容, "模型语义判别器::new"),
            "代码: 壳造了一个模型语义判别器",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/lib.rs")

    适配路径 = root / "apps" / "desktop" / "src-tauri" / "src" / "knowledge.rs"
    if 适配路径.exists():
        内容 = 适配路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, ".with_semantic_judge("),
            "代码: 知识命令挂上了语义判别器",
        )
        rep.check(
            块里有代码(内容, ".with_settings("),
            "代码: 知识命令挂上了能力配置仓储",
            "开关没人读，勾选框就是个摆设",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src-tauri/src/knowledge.rs")

    # ---- 界面 ----
    前端服务路径 = root / "apps" / "desktop" / "src" / "services" / "knowledge.ts"
    if 前端服务路径.exists():
        内容 = 前端服务路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, "enable_semantic_verification?: boolean | null;"),
            "契约: 前端导入请求带语义核验开关",
            "类型对不上，后端收不到这一批的选择",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/knowledge.ts")

    知识页路径 = root / "apps" / "desktop" / "src" / "pages" / "knowledge" / "KnowledgePage.tsx"
    if 知识页路径.exists():
        内容 = 知识页路径.read_text(encoding="utf-8")
        rep.check(
            块里有代码(内容, "enable_semantic_verification: 语义核验 ?? null"),
            "代码: 前端把这一批的选择传给后端",
            "`null` 是「跟随全局默认」——没动过勾选框就不替用户选",
        )
        rep.check(
            块里有代码(内容, "本次导入启用语义核验"),
            "代码: 导入表单有语义核验勾选项",
            "用户没有这一批的选择权",
        )
        rep.check(
            块里有代码(内容, "getCapabilityConfig"),
            "代码: 勾选框的初始状态跟着全局开关走",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/knowledge/KnowledgePage.tsx")


def check_platform_target_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """目标平台是 Windows 与 Linux：规范、清单、手册、CI 说的是同一件事。

    依据 `docs/v-people-single-machine-architecture-v1.2.md` §12（目标平台与交付清单）
    与 `docs/kernel.md` §13.7（P6 的交付）。

    **为什么这条得盯死**：目标平台改过一次——原先定的是 macOS，
    改掉的理由是 macOS 的安装包要签名与公证，证书放不进仓库。
    这种改动一旦只改一处，交付就会自相矛盾：
    清单里写着两个平台、手册里教人从 macOS 装、CI 里只打 Linux 的包。
    界面上说的每个状态都得有后台依据，文档也是（`AGENTS.md` §9.1）。

    盯四件事：
    - **清单里有两条**：Windows（NSIS）与 Linux（deb），macOS 那条没了。
    - **规范说的是同一件事**：`docs/ui.md` 的目标平台、`docs/kernel.md` §13.7、
      `README.md` 的边界、`AGENTS.md` 的里程碑表。
    - **手册教的是装得上的那套**：平台行、数据目录的三个路径、
      安装包从哪儿来。
    - **CI 打的是那两个包**：runner 与 bundle 类型对得上，产物真的上传，
      没打出来就算失败。
    """
    print("\n[92] 目标平台：Windows 与 Linux")

    single = files.get(SINGLE, "")
    ui = files.get(UI, "")
    kernel = files.get(KERNEL, "")
    readme = files.get(README, "")
    调试手册 = files.get(GUIDE, "")
    手册路径 = root / "docs" / "user-guide.md"
    手册 = 手册路径.read_text(encoding="utf-8") if 手册路径.exists() else ""
    ci文档路径 = root / "docs" / "ci.md"
    ci文档 = ci文档路径.read_text(encoding="utf-8") if ci文档路径.exists() else ""
    agents路径 = root / "AGENTS.md"
    agents = agents路径.read_text(encoding="utf-8") if agents路径.exists() else ""

    # —— 清单：两个平台各一条，macOS 那条撤了 ——
    清单 = section_body(single, "## 12. V1.0 最终交付清单", "## 13. ")
    for 项 in ("Windows 桌面安装包（NSIS）", "Linux 桌面安装包（deb）"):
        rep.check(
            any(行.startswith(f"- [x] {项}") or 行.startswith(f"- [ ] {项}")
                for 行 in 清单.splitlines()),
            f"规范: 交付清单里有「{项}」这一条",
            "清单里没有这一项——目标平台说一套，清单说另一套",
        )
    rep.check(
        "macOS 桌面安装包" not in 清单,
        "规范: 交付清单里没有 macOS 那一条",
        "目标平台已经改成 Windows 与 Linux，清单里不该还留着 macOS",
    )
    rep.check(
        "目标平台是 Windows 与 Linux" in 清单,
        "规范: 交付清单写明本轮的目标平台是 Windows 与 Linux",
        "为什么改目标平台、要改出什么来，得写在清单旁边",
    )

    # —— 规范：别的几处说的是同一件事 ——
    目标平台行 = [行 for 行 in ui.splitlines() if 行.startswith("| 目标平台 |")]
    rep.check(
        len(目标平台行) == 1 and "Windows" in 目标平台行[0] and "Linux" in 目标平台行[0],
        "规范: docs/ui.md 的目标平台写着 Windows 与 Linux",
        f"实际：{目标平台行}",
    )
    rep.check(
        len(目标平台行) == 1 and "macOS 优先" not in 目标平台行[0],
        "规范: docs/ui.md 不再写「macOS 优先」",
        "目标平台改了，这一行得跟着改",
    )

    kernel_p6 = section_body(kernel, "## 13.7 P6：产品化", "# 14. ")
    rep.check(
        "Windows（NSIS）与 Linux（deb）安装包" in kernel_p6,
        "规范: docs/kernel.md §13.7 写着两个平台的安装包",
        "P6 的交付里只有「安装包」，没说打给谁",
    )

    rep.check(
        "目标平台是 Windows 与 Linux" in readme,
        "README: 写明目标平台是 Windows 与 Linux",
        "README 是现状的权威描述——目标平台改了，这里得说清",
    )
    for 项 in ("Windows 桌面安装包（NSIS）", "Linux 桌面安装包（deb）"):
        rep.check(
            验收行(readme, 项) is not None,
            f"README: 验收表里有「{项}」这一行",
            "清单里有的项，README 的验收表里也得有一行",
        )

    rep.check(
        "目标平台是 **Windows 与 Linux**" in agents,
        "AGENTS.md: 里程碑表里写着目标平台",
        "下一个人读 AGENTS.md 就知道这一轮做的是哪两个平台",
    )

    # —— 手册：教的是装得上的那套 ——
    手册平台行 = [行 for 行 in 手册.splitlines() if 行.startswith("| 平台 |")]
    rep.check(
        len(手册平台行) == 1 and "Windows" in 手册平台行[0] and "Linux" in 手册平台行[0],
        "手册: 平台行写着 Windows 与 Linux",
        f"实际：{手册平台行}",
    )
    rep.check(
        "%APPDATA%\\cn.growduai.vpeople" in 手册
        and "~/.local/share/cn.growduai.vpeople" in 手册,
        "手册: 数据目录给了 Windows 与 Linux 两条路径",
        "两个平台各有一条路径——少一条，那个平台的用户就找不到自己的数据",
    )
    rep.check(
        "desktop-bundle-windows" in 手册 and "desktop-bundle-linux" in 手册,
        "手册: 写明两个平台的安装包从哪儿下载",
        "安装包是 CI 打的，手册得说清去哪儿拿",
    )

    # —— 调试手册与 CI 说明：打包命令对得上 ——
    rep.check(
        "--bundles nsis" in 调试手册 and "--bundles deb" in 调试手册,
        "手册: 调试手册写着两个平台的打包命令",
        "打包命令写错一个，开发者照抄就白等一次构建",
    )
    rep.check(
        "Windows 与 Linux" in ci文档,
        "文档: docs/ci.md 写明目标平台",
        "流水线说明得说清这一轮打的是哪两个平台的包",
    )
    rep.check(
        "release-windows" in ci文档,
        "文档: docs/ci.md 写明了 Windows 那个打包任务",
        "流水线里多了一个 job，说明文档没跟上——"
        "下一个人会以为 Windows 的包还是没人打",
    )

    # —— CI：流水线里打的是那两个包 ——
    #
    # 这一段跟 Windows 打包任务同一个提交落地：判据先写、任务后上，
    # 中间那棵树上的守卫会一直红——仓库的规矩是每条提交都得自己绿。
    工作流路径 = root / ".github" / "workflows" / "ci.yml"
    if not 工作流路径.exists():
        rep.check(False, "CI: 有流水线定义文件", ".github/workflows/ci.yml 不在")
        return
    工作流 = 工作流路径.read_text(encoding="utf-8")
    windows块 = 取_ci_作业块(工作流, "release-windows")
    linux块 = 取_ci_作业块(工作流, "release")
    rep.check(
        "runs-on: windows-latest" in windows块,
        "CI: 流水线里有 Windows runner",
        "目标平台是 Windows 与 Linux，流水线里却没有 Windows runner——"
        "那个平台的安装包永远打不出来",
    )
    # 只看**命令行**，不看注释——注释里提一句「Windows」不算真有这个 job。
    windows命令行 = [
        行.strip() for 行 in windows块.splitlines()
        if 行.strip() and not 行.strip().startswith("#")
    ]
    rep.check(
        any("--bundles nsis" in 行 for 行 in windows命令行),
        "CI: Windows 的打包命令真的写了 nsis",
        "目标平台有 Windows，打包命令却只有 deb",
    )
    rep.check(
        any("desktop-bundle-windows" in 行 for 行 in windows命令行),
        "CI: Windows 的安装包作为 artifact 上传",
        "打出来不交出去，等于没打",
    )
    rep.check(
        any("if-no-files-found: error" in 行 for 行 in windows命令行),
        "CI: Windows 没打出来就算失败",
        "上传清单里没卡这一条，「没打出包」也会算成功",
    )
    rep.check(
        any("--bundles deb" in 行 for 行 in [
            行.strip() for 行 in linux块.splitlines()
            if 行.strip() and not 行.strip().startswith("#")
        ]),
        "CI: Linux 的打包命令真的写了 deb",
        "Linux 那一路不能因为加了 Windows 就没了",
    )


def 取_ci_作业块(工作流: str, 作业名: str) -> str:
    """截出 yml 里某个 job 的正文（按缩进取）。

    **为什么要按 job 取块**：全文搜 `if-no-files-found: error` 会命中
    Linux 那个 job——判据得落在**这一份**作业里，
    否则改错了地方照样绿（`AGENTS.md` §5.2 记的坑）。
    """
    行们 = 工作流.splitlines()
    起 = -1
    for 序, 行 in enumerate(行们):
        if 行.strip() == f"{作业名}:" and 行.startswith("  "):
            起 = 序
            break
    if 起 < 0:
        return ""
    正文: list[str] = []
    for 行 in 行们[起 + 1 :]:
        if 行.strip() and not 行.startswith("    "):
            break
        正文.append(行)
    return "\n".join(正文)



def 取_钉住的仓(源码: str) -> dict[str, tuple[str, str]]:
    """从 `核对过的仓` 常量里读出「仓 → (地址, 提交号)」。

    **为什么不能全文搜那 40 位哈希**：全文搜搜到的是「某个地方出现过
    这个串」，不是「产品钉了这个仓在这个号上」。这里要的是后者，
    所以按常量的形状取——`("aim", "…", "…")` 这样的项才算数。

    **为什么按仓名取而不是按下标取**：三个仓的顺序变了不该让判据失效，
    判据要盯的是「每个仓钉在哪、钉在哪个号」，不是「第一个元素是谁」。

    **地址与提交号一起取**：两者是一对——地址是「哪个仓」，
    提交号是「那个仓的哪一版」。只盯提交号的话，地址写错了没人管。
    """
    起 = 源码.find("pub const 核对过的仓")
    if 起 < 0:
        return {}
    尾 = 源码.find("];", 起)
    块 = 源码[起 : 尾 if 尾 > 0 else len(源码)]
    结果: dict[str, tuple[str, str]] = {}
    形状 = r'\(\s*"([a-z]+)",\s*"(https://[^"]+)",\s*"([0-9a-f]{40})"'
    for 仓, 地址, 号 in re.findall(形状, 块):
        结果[仓] = (地址, 号)
    return 结果


def check_interpreter_single_source_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """解释器：只有一份解析结果，体检与创作跑的是同一个。

    依据 `docs/kernel.md` §2.12.1（路径从哪来）与 §2.9.1（执行器）。

    **为什么要有这一组**：解释器以前有两处读法——体检按
    「界面配置 → 环境变量 → 缺省」解析出来，
    创作流却**自己再读一遍 `VP_PYTHON`**。用户在设置页里配的解释器，
    创作流根本不看：体检说「通过」，创作流去跑的是另一个解释器，
    起不来。那正是「界面不许说没后台依据的话」的反面——
    界面说能用，其实不能用。

    盯五件事：
    - **规范说了**：§2.12.1 写明解析结果只有一份、第三档按平台、
      没配解释器要指路；§2.9.1 写明解释器只有一份解析结果。
    - **只有一处读环境变量**：通道与导出器的生产代码里
      不许再读 `VP_PYTHON`。
    - **解释器是传下去的**：`引擎路径` 带着它，通道与导出器都用它。
    - **第三档按平台**：候选表分平台给，探针验版本，探不到就是「没配」。
    - **壳把解析结果传下去**：设置页里配的那个真的到了创作流。
    """
    print("\n[94] 解释器：只有一份解析结果")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.1 路径从哪来", "### 2.12.2")
    rep.check(
        "解析结果只有一份" in 正文,
        "规范: §2.12.1 写明解析结果只有一份",
        "体检与创作各读各的，就会出现「体检说通过、创作跑不起来」",
    )
    rep.check(
        "Windows" in 正文 and "PATH" in 正文,
        "规范: §2.12.1 写明第三档按平台（Windows 上从 PATH 里探）",
        "Windows 上那个 Linux 固定路径不存在——第三档不分平台就等于没配",
    )
    rep.check(
        "没配解释器就报错并指路" in 正文,
        "规范: §2.12.1 写明没配解释器要报错并指路",
        "报错要指路到设置页，跟缺仓一个待遇",
    )
    执行器 = section_body(kernel, "### 2.9.1 执行器", "## 2.10")
    rep.check(
        "解释器只有一份解析结果" in 执行器,
        "规范: §2.9.1 写明解释器只有一份解析结果",
        "这一节是通道的地盘——不许在这里自己再读一遍环境变量",
    )

    # —— 生产代码里只有一处读环境变量 ——
    生产段 = {}
    for 相对 in (
        "crates/vp-application/src/services/channels/mod.rs",
        "crates/vp-application/src/services/channels/aid.rs",
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/identity_export.rs",
    ):
        路径 = root / 相对
        内容 = 路径.read_text(encoding="utf-8") if 路径.exists() else ""
        # **测试段不算**：用例里找解释器是自己找的，不许当成生产读法。
        生产段[相对] = 内容.split("#[cfg(test)]", 1)[0]
    for 相对, 内容 in 生产段.items():
        rep.check(
            'env::var("VP_PYTHON")' not in 内容,
            f"代码: {相对} 的生产代码里没有再读 VP_PYTHON",
            "自己再读一遍就会跟体检用的不是同一个解释器——"
            "解析只有一处（services::engine）",
        )

    通道 = root / "crates/vp-application/src/services/channels/mod.rs"
    if not 通道.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/services/channels/mod.rs")
        return
    通道内容 = 通道.read_text(encoding="utf-8")
    rep.check(
        "pub 解释器: String" in 通道内容,
        "代码: 引擎路径带着解析出来的解释器",
        "解释器不带着传下去，通道就只能自己去找——那正是两处读法",
    )
    rep.check(
        "pub fn 缺档候选" in 通道内容 and "pub fn 缺档解释器" in 通道内容,
        "代码: 缺档（第三档）的候选与探针在通道这一层",
        "候选表与探针要有一处，探针要真的验版本",
    )
    rep.check(
        'target_os = "windows"' in 通道内容,
        "代码: 缺档候选按平台给",
        "Windows 上那个 Linux 固定路径不存在——候选表不分平台就等于没配",
    )

    图文 = root / "crates/vp-application/src/services/channels/aid.rs"
    if 图文.exists():
        rep.check(
            "&self.引擎.解释器" in 图文.read_text(encoding="utf-8"),
            "代码: 图文编译通道用的是引擎路径里那个解释器",
            "通道自己找一个解释器，就会跟体检用的不是同一个",
        )
    成片 = root / "crates/vp-application/src/services/channels/aiv.rs"
    if 成片.exists():
        rep.check(
            "&self.引擎.解释器" in 成片.read_text(encoding="utf-8"),
            "代码: 成片通道用的是引擎路径里那个解释器",
            "通道自己找一个解释器，就会跟体检用的不是同一个",
        )

    导出 = root / "crates/vp-application/src/services/creation/identity_export.rs"
    if 导出.exists():
        导出内容 = 导出.read_text(encoding="utf-8")
        rep.check(
            "体检解释器" not in 导出内容,
            "代码: 导出器里没有第二个缺省解释器常量",
            "两个缺省路径就是两处读法——体检与创作会跑不同的解释器",
        )
        rep.check(
            "self.解释器.trim()" in 导出内容,
            "代码: 导出器体检用的是传进来的那个解释器",
            "自己再找一个，就会跟体检用的不是同一个",
        )

    服务 = root / "crates/vp-application/src/services/engine.rs"
    if 服务.exists():
        服务内容 = 服务.read_text(encoding="utf-8")
        rep.check(
            "pub fn 解析引擎" in 服务内容,
            "代码: 解析入口把三个仓与解释器一起解析出来",
            "解释器跟仓一样是「从哪来」的问题，要一起解析、一起传下去",
        )
        rep.check(
            "缺档解释器()" in 服务内容 and "没配解释器" in 服务内容,
            "代码: 解析走第三档（按平台）且没配解释器要报错",
            "第三档按平台给；探不到就是「没配」，要报错并指路",
        )

    壳 = root / "apps/desktop/src-tauri/src/creation.rs"
    if 壳.exists():
        壳内容 = 壳.read_text(encoding="utf-8")
        rep.check(
            "解析引擎" in 壳内容,
            "代码: 桌面壳用的是解析出来的引擎位置",
            "设置页里配的解释器要真的到得了创作流",
        )
        rep.check(
            "带解释器" in 壳内容,
            "代码: 桌面壳把解释器传给身份导出器",
            "身份体检与创作流要同一个解释器",
        )

    # —— 文档 ——
    手册 = root / "docs" / "user-guide.md"
    if 手册.exists():
        rep.check(
            "同一个解释器" in 手册.read_text(encoding="utf-8"),
            "手册: 用户手册写明体检与创作跑的是同一个解释器",
            "这是用户照着配的那一条——手册要跟实现说同样的话",
        )
    界面 = files.get(UI, "")
    rep.check(
        "同一个解释器" in 界面,
        "界面: docs/ui.md 写明这里配的解释器就是创作流用的那一个",
        "界面不许说没后台依据的话——这句背后有解析只有一处的实现",
    )


def check_engine_contract_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """跨仓契约：平台与三个引擎仓的缝要对上**真的引擎**。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）与 §2.12.3（版本钉住）。

    **为什么要有这一组**：跨仓的缝是文件与 CLI。引擎挪了入口、
    改了退出码、换了参数名，仓里的假通道与假引擎仓一律照旧绿——
    平台这边什么都不会红，等用户装完应用才发现那条流水线跑不通。

    盯五件事：
    - **规范说了要核**：§2.12.6 写着那四十一条用例与「流水线里不许跳过」。
    - **用例真的在**：测试文件在，四十一条用例在，跑的是真引擎的入口
      （`validate-tree.py` / `build-content-units.py` / `doctor.py` / `pyv.cli`）。
    - **用例走的是平台自己那条路**：图文编译走 `图文编译通道`、
      身份体检走 `身份导出器`、aiv 那两步走信封的请求与参数
      （`派生请求` / `人格体检请求` / `出片信封参数` / `aiv环境`）——
      手搓一遍 argv 的话，
      通道把参数拼错了用例照样绿。
    - **CLI 形状只有一处**：`aid.rs` 与 `aiv.rs` 里那些参数函数
      是各自唯一的出处，通道与契约用例都从这里取。
      两处各拼一遍，改了一处另一处还在，缝就断在两处之间。
    - **版本钉住了**：三个仓各一个提交号，一个都不少；
      **三处说的是同一个号**：代码里的常量、`docs/kernel.md` 的表、
      流水线里 `git checkout` 的那个号。三处不一致，
      就有一处拿着没核对过的号当标准——那正是本节要防的事。
    """
    print("\n[93] 跨仓契约：对着真引擎核")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        len(正文) > 0,
        "规范: docs/kernel.md 有「跨仓契约」一节",
        "缝会不会漂是领域事实，得写进领域 SSOT",
    )

    用例名 = (
        "aid的闸门认平台的母稿树",
        "aid能把母稿树编成内容单元",
        "aid的脚本都认平台给的参数",
        "aid的闸门用契约层那套退出码",
        "aim的体检认平台导出的契约",
        "aim的体检有它自己那套退出码",
        "aiv能从骨架派生出口播稿",
        "aiv能体检平台派生的口播稿",
        "aiv的每条子命令都认平台给的参数",
        "aiv的派生用契约层那套退出码",
        "aiv的人格体检有它自己那套退出码",
        "aiv的能力目录说得出平台与适配命令",
        "aiv的适配命令探针要有依据",
        "aid的能力探针认平台真调的脚本",
        "aim的能力探针探得着体检命令",
        "aid的运行信封交得出状态与产物",
        "aim的运行信封交得出体检报告",
        "aiv的运行信封交得出派生与结论",
        "平台的母稿树照着aid的形状写",
        "平台写出来的稿子编得出内容单元",
        "撞保留名的稿平台自己就拦住",
        "aid改了判据平台跟着改",
        "两份规则对不上平台当场就停",
        "平台写出来的稿子合aid声明的字段",
        "发到微信的限额照aid声明的能力来",
        "aid改了限额平台跟着改",
        "母稿的字段上限照aid声明的契约来",
        "aid改了字段上限平台跟着改",
        "期目录的产物名照aiv声明的来",
        "aiv改了产物名平台跟着改",
        "契约的形状版本照aim声明的来",
        "aim改了形状版本平台当场就红",
        "档位词汇照aiv声明的来",
        "aiv改了档位词汇平台当场就红",
        "骨架的形状照aiv声明的来",
        "aiv改了骨架的形状平台当场就红",
        "字幕的宽度上限照aiv声明的来",
        "aiv改了字幕的宽度上限平台跟着改",
        "平台写出来的稿子合aid声明的词表",
        "aid改了词表平台跟着改",
        "钉住的地址就是钉住的那个仓",
    )
    for 名 in 用例名:
        rep.check(
            名 in 正文,
            f"规范: §2.12.6 写了「{名}」这条用例",
            "四十一条缝各有一条用例——少一条就有一条缝没人核",
        )
    for 变量 in ("VP_AIM_DIR", "VP_AID_DIR", "VP_AIV_DIR", "VP_PYTHON"):
        rep.check(
            变量 in 正文,
            f"规范: §2.12.6 写了 {变量}",
            "跑不跑由环境变量决定——变量名写错，用例就永远在跳过",
        )
    rep.check(
        "VP_ENGINE_CONTRACT" in 正文 and "必须" in 正文,
        "规范: §2.12.6 写了流水线里不许跳过",
        "「跳过」与「跑过」不能都长成绿的——流水线里缺一个变量就得红",
    )
    rep.check(
        "crates/vp-application/tests/engine_contract.rs" in 正文,
        "规范: §2.12.6 写了用例住在哪个文件",
        "判据得落在真的那个文件上",
    )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    if not 用例路径.exists():
        rep.check(False, "代码: 存在 crates/vp-application/tests/engine_contract.rs")
        return
    用例 = 用例路径.read_text(encoding="utf-8")
    for 名 in 用例名:
        rep.check(
            f"fn {名}()" in 用例,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    # **用例点名的入口**：这两个用例自己认入口文件在不在。
    for 入口 in ("validate-tree.py", "doctor.py"):
        rep.check(
            入口 in 用例,
            f"代码: 用例真的调了引擎的 {入口}",
            "用例里没有这个入口，说明它跑的不是真引擎——"
            "拿替身冒充真引擎，缝断了也不会红",
        )
    # **用例跑的是平台的通道，不是手搓的 argv**：
    # 手搓一遍的话，通道把参数拼错了这个用例照样绿——
    # 缝断在通道里，测不出来。
    for 平台路径 in (
        "图文编译通道",
        "身份导出器",
        "编译器脚本",
        "编译参数",
        "闸门脚本",
        "校验参数",
        "aiv流水线",
        "派生请求",
        "人格体检请求",
        "出片信封参数",
        "对齐参数",
        "渲染参数",
        "合成参数",
        "aiv环境",
        # **能力目录与适配探针**：用例问的是 aiv 自己声明了哪些平台、
        # 声明的命令能不能起来——手搓不如走平台的这两个函数。
        "读能力目录",
        "探适配器",
        # **aiv 的信封探针**：argv 由平台的出片信封参数拼。
        "出片信封参数",
        # **aid 与 aim 的能力目录**：读引擎自己声明的清单、按 id 挑
        # 平台在用的、探通用能力跑探针——命令从引擎的目录取，
        # 手搓 argv 就看不住「目录与通道同源」这件事。
        "读引擎能力目录",
        "按标识挑",
        "探通用能力",
        # **运行信封**：用例从统一入口进（§2.12.7），不走手搓的脚本路径。
        # 请求与 argv 用平台的两个形状函数——手搓一份，
        # 「平台真发出去的请求」就没人核了。
        "图文统一入口",
        "信封参数",
        "编译请求",
        # **aim 的那两份**：aim 的体检走信封（§2.12.7），
        # 请求与跑信封的 argv 从这两个形状函数取。
        "体检请求",
        "形象信封参数",
    ):
        rep.check(
            平台路径 in 用例,
            f"代码: 用例走的是平台自己的 {平台路径}",
            "用例手搓 argv 的话，平台那条路断了它照样绿——"
            "缝要对着平台真正走的那条路核",
        )
    # **平台那几处真的调的是引擎的入口**：
    # 通道与导出器才是用户跑的那条路。
    平台入口 = {
        "validate-tree.py": "crates/vp-application/src/services/channels/aid.rs",
        "build-content-units.py": "crates/vp-application/src/services/channels/aid.rs",
        "doctor.py": "crates/vp-application/src/services/creation/identity_export.rs",
        "pyv.cli": "crates/vp-application/src/services/channels/aiv.rs",
    }
    for 入口, 相对 in 平台入口.items():
        平台路径 = root / 相对
        内容 = 平台路径.read_text(encoding="utf-8") if 平台路径.exists() else ""
        rep.check(
            入口 in 内容,
            f"代码: {相对} 真的调了引擎的 {入口}",
            "平台那条路上没有这个入口——用例跑通了，用户那条路照样断",
        )

    # —— aiv 的 CLI 形状只有一处 ——
    # **两处各拼一遍的后果**：改了一处另一处还在，
    # 缝就断在两处之间——用例跑通了，用户那条路照样断。
    aiv相对 = "crates/vp-application/src/services/channels/aiv.rs"
    aiv路径 = root / aiv相对
    aiv内容 = aiv路径.read_text(encoding="utf-8") if aiv路径.exists() else ""
    for 函数 in (
        "pub fn aiv环境",
        # **人格体检换了入口**：persona check 挪进顶层命令，
        # 门面（bin/aiv）与期根环境变量是缝的一部分。
        "pub fn aiv门面",
        "期根环境变量",
        "pub fn aiv流水线",
        "pub fn 派生请求",
        "pub fn 人格体检请求",
        "pub fn 对齐参数",
        "pub fn 渲染参数",
        "pub fn 合成参数",
    ):
        rep.check(
            函数 in aiv内容,
            f"代码: {aiv相对} 里定义了 {函数}",
            "aiv 的 CLI 形状要有唯一出处——散着拼迟早拼出两套",
        )
    rep.check(
        "pyv.cli" in aiv内容,
        f"代码: {aiv相对} 里有 aiv 的真实入口",
        "参数函数在，但里面不是 pyv.cli——拼出来的形状对不上真引擎",
    )
    # **通道自己也得走那些函数**：定义了不用等于没有。
    通道调用 = {
        "派生请求": "&派生请求(&骨架路径",
        "人格体检请求": "&人格体检请求(&期",
        "跑信封": "self.跑信封(&派生请求(",
        "跑信封体检": "self.跑信封(&人格体检请求(",
        "对齐参数": "&对齐参数(",
        "渲染参数": "&渲染参数(",
        "合成参数": "&合成参数(",
        "aiv门面": "aiv门面(",
        "aiv流水线": "aiv流水线(&",
        "aiv环境": "aiv环境(&",
    }
    for 函数, 样子 in 通道调用.items():
        rep.check(
            样子 in aiv内容,
            f"代码: 成片通道调的是 {函数}",
            "通道里手搓了一份 argv——用例核的是那些函数，核不到通道",
        )
    # —— 参数名对着真引擎的 --help 核 ——
    # **平台自己那份永远是「对」的**：问真引擎一句才作数。
    for 探针 in ("--help", "aiv子命令帮助", "aid脚本帮助"):
        rep.check(
            探针 in 用例,
            f"代码: 用例里问真引擎 {探针}",
            "不问真引擎，参数名对不对就没人核——引擎改了参数名，"
            "平台这边什么都不会红",
        )

    # —— 引擎入口的路径只有一处 ——
    # **体检那一处再写一遍字面量**：引擎挪了入口，
    # 体检说「这个仓里没有那个入口」，而真正跑它的那条路还在跑。
    体检相对 = "crates/vp-application/src/services/engine.rs"
    体检路径 = root / 体检相对
    体检内容 = 体检路径.read_text(encoding="utf-8") if 体检路径.exists() else ""
    for 字面量 in ("scripts/doctor.py", "tools/validate-tree.py", "video/pipeline/pyv/cli.py"):
        rep.check(
            字面量 not in 体检内容,
            f"代码: {体检相对} 里没有再写 {字面量}",
            "入口路径要由平台那几处算出来——体检里再写一遍，"
            "引擎挪了入口，体检就与真正调它的那条路对不上了",
        )
    for 函数 in ("体检脚本", "闸门脚本", "aiv入口"):
        rep.check(
            函数 in 体检内容,
            f"代码: {体检相对} 用的是 {函数}",
            "体检里的入口路径要从平台那几处取——"
            "两处各算一遍，缝就断在两处之间",
        )
    for 相对, 函数 in (
        ("crates/vp-application/src/services/creation/identity_export.rs", "pub fn 体检脚本"),
        ("crates/vp-application/src/services/channels/aiv.rs", "pub fn aiv入口"),
        ("crates/vp-application/src/services/channels/aid.rs", "pub fn 闸门脚本"),
    ):
        路径 = root / 相对
        内容 = 路径.read_text(encoding="utf-8") if 路径.exists() else ""
        rep.check(
            函数 in 内容,
            f"代码: {相对} 里定义了 {函数}",
            "入口路径要有唯一出处——散着写迟早写出两套",
        )
    for 形状 in ("体检脚本", "aiv入口"):
        rep.check(
            形状 in 正文,
            f"规范: §2.12.6 写了 {形状}",
            "入口路径只有一处这件事是领域口径，得写进领域 SSOT",
        )

    # —— aid 的 CLI 形状同样只有一处 ——
    aid相对 = "crates/vp-application/src/services/channels/aid.rs"
    aid路径 = root / aid相对
    aid内容 = aid路径.read_text(encoding="utf-8") if aid路径.exists() else ""
    for 函数 in (
        "pub fn 闸门脚本",
        "pub fn 编译器脚本",
        "pub fn 校验参数",
        "pub fn 编译参数",
    ):
        rep.check(
            函数 in aid内容,
            f"代码: {aid相对} 里定义了 {函数}",
            "aid 的 CLI 形状要有唯一出处——散着拼迟早拼出两套",
        )
    for 入口, 相对 in (
        ("validate-tree.py", aid相对),
        ("build-content-units.py", aid相对),
    ):
        rep.check(
            入口 in aid内容,
            f"代码: {相对} 里真的有引擎的 {入口}",
            "参数函数在，但里面没有那个入口——拼出来的形状对不上真引擎",
        )
    # **通道走运行信封（§2.12.7）**：请求与跑信封的参数都从唯一出处取——
    # 通道里手搓请求 JSON 或自己拼 argv，用例核的是那些函数，核不到通道。
    for 函数, 样子 in (
        ("校验请求", "校验请求(&母稿树)"),
        ("编译请求", "编译请求(&母稿树, &单元目录)"),
        ("跑信封", "跑信封(&self.引擎.解释器"),
    ):
        rep.check(
            样子 in aid内容,
            f"代码: 图文编译通道调的是 {函数}",
            "通道手搓了请求或 argv——用例核的是那些函数，核不到通道",
        )

    # —— aim 的信封形状同样只有一处 ——
    # **导出器手搓请求或 argv 的话**：用例核的是那些函数，核不到导出器——
    # 缝断在导出器里，测不出来。
    aim相对 = "crates/vp-application/src/services/creation/identity_export.rs"
    aim路径 = root / aim相对
    aim内容 = aim路径.read_text(encoding="utf-8") if aim路径.exists() else ""
    for (定义, 调用, 名字) in (
        ("pub fn 体检请求", "体检请求(&契约路径)", "体检请求"),
        ("pub fn 形象信封参数", "形象信封参数(&请求文件, &结果文件)", "形象信封参数"),
        ("fn 跑体检信封", "跑体检信封(解释器", "跑体检信封"),
    ):
        rep.check(
            定义 in aim内容,
            f"代码: {aim相对} 里定义了 {名字}",
            "aim 的信封形状要有唯一出处——散着拼迟早拼出两套",
        )
        rep.check(
            调用 in aim内容,
            f"代码: {aim相对} 的体检调的是 {名字}",
            "导出器里手搓了请求或 argv——用例核的是那些函数，核不到导出器",
        )

    # —— aid 与 aim 的能力目录：命令从引擎的目录取，平台不自己拼 ——
    # **目录读不出来、在用的 id 不在目录里，体检要报出来**——
    # 拿「引擎没声明」当「能力不存在」，缝断了体检还绿灯。
    能表相对 = "crates/vp-application/src/services/engine_capabilities.rs"
    能表路径 = root / 能表相对
    能表内容 = 能表路径.read_text(encoding="utf-8") if 能表路径.exists() else ""
    for 函数 in (
        "pub fn 读引擎能力目录",
        "pub fn 解析通用能力目录",
        "pub fn 探通用能力",
        "pub fn 引擎目录体检项",
        "pub const 图文统一入口",
        "pub const 形象统一入口",
    ):
        rep.check(
            函数 in 能表内容,
            f"代码: {能表相对} 里定义了 {函数}",
            "统一入口与目录解析要有唯一出处——散着拼迟早拼出两套",
        )
    # **源码里不许再写引擎的入口路径**——引擎哪条能力由引擎的目录声明；
    # 平台源码里再写一遍，引擎挪了实现位置，体检就与真正调它的那条路对不上。
    # （`#[cfg(test)]` 之后是测试：样例目录照引擎的真输出抄，
    # 引用引擎声明的路径是**证据**，不算平台自己拼。）
    能表源码 = 能表内容.split("#[cfg(test)]")[0]
    for 字面量 in ("validate-tree.py", "build-content-units.py", "doctor.py"):
        rep.check(
            字面量 not in 能表源码,
            f"代码: {能表相对} 的源码里没有再写 {字面量}",
            "引擎能力的实现位置由引擎的能力目录声明——"
            "平台源码里再写一遍，引擎挪了入口，体检就与真正调它的那条路对不上了",
        )

    # **体检看的是通道真依赖的形状**：图文通道走信封之后，
    # 体检要核目录里的 run 声明，并探信封应不应答——
    # 定义了不接进体检，等于没写。
    rep.check(
        "pub fn 信封空转体检项" in 能表内容 and "要信封: bool" in 能表内容,
        f"代码: {能表相对} 里定义了 信封空转体检项 与 要信封",
        "体检不核通道依赖的那一层，缝断在信封上就没人看见",
    )
    rep.check(
        "信封空转体检项(" in 体检内容 and "图文编译通道走信封" in 体检内容,
        "代码: 体检把信封空转探针推进报告",
        "aid 的体检不说清信封应不应答，用户就得点开创作再撞一次错",
    )
    # **aim 的那条缝同理**：身份体检走信封之后，体检也要探 aim 的应答。
    rep.check(
        "aim 运行信封" in 体检内容
        and "形象信封参数" in 体检内容
        and "身份体检走信封" in 体检内容,
        "代码: 体检把 aim 的信封空转探针推进报告",
        "aim 的身份体检不说清信封应不应答，用户就得点开创作再撞一次错",
    )
    # **aiv 的那条缝同理**：出片的只读检查收了信封，体检也要探应答——
    # 它的目录是发布平台目录、没有 run 字段可核，探针就是那条缝的闸。
    rep.check(
        "aiv 运行信封" in 体检内容 and "出片信封参数" in 体检内容,
        "代码: 体检把 aiv 的信封空转探针推进报告",
        "aiv 的信封应不应答没人探，出片的只读检查断在信封上就没人看见",
    )

    # 规范里也得写明「形状只有一处」，否则守卫盯的是没写下来的事。
    for 形状 in (
        "aiv流水线",
        "派生请求",
        "人格体检请求",
        "出片信封参数",
        "aiv环境",
        "编译器脚本",
        "编译参数",
        "闸门脚本",
    ):
        rep.check(
            形状 in 正文,
            f"规范: §2.12.6 写了 {形状}",
            "CLI 形状只有一处这件事是领域口径，得写进领域 SSOT",
        )
    for 变量 in ("VP_AIM_DIR", "VP_AID_DIR", "VP_AIV_DIR", "VP_PYTHON", "VP_ENGINE_CONTRACT"):
        rep.check(
            变量 in 用例,
            f"代码: 用例文件里认 {变量}",
            "环境变量名写错，用例就永远在跳过",
        )

    # —— 版本钉住：三个仓各一个号 ——
    服务路径 = root / "crates" / "vp-application" / "src" / "services" / "engine.rs"
    if not 服务路径.exists():
        rep.check(False, "代码: 存在 crates/vp-application/src/services/engine.rs")
        return
    钉住 = 取_钉住的仓(服务路径.read_text(encoding="utf-8"))
    for 仓 in ("aim", "aid", "aiv"):
        rep.check(
            仓 in 钉住,
            f"代码: 钉住了 {仓} 的提交号",
            "只钉核对过的仓——三个仓都核过，就该都钉上",
        )
    rep.check(
        set(钉住) == {"aim", "aid", "aiv"},
        "代码: 钉住的正好是三个仓",
        f"实际钉了：{sorted(钉住)}",
    )

    # —— docs/kernel.md 的表：钉的号与代码一致 ——
    表 = section_body(kernel, "### 2.12.3 版本钉住", "### 2.12.4")
    for 仓, (地址, 号) in 钉住.items():
        rep.check(
            f"| {仓} | `{地址}` | `{号}` |" in 表,
            f"规范: docs/kernel.md §2.12.3 的表里 {仓} 钉的地址与号与代码一致",
            "规范与代码说的不是同一个号，就有一处拿着没核对过的号当标准",
        )

    # —— CI：按钉住的号拉引擎、跑契约、不许跳过 ——
    工作流路径 = root / ".github" / "workflows" / "ci.yml"
    if not 工作流路径.exists():
        rep.check(False, "CI: 有流水线定义文件", ".github/workflows/ci.yml 不在")
        return
    工作流 = 工作流路径.read_text(encoding="utf-8")
    作业 = 取_ci_作业块(工作流, "engine-contract")
    rep.check(
        len(作业) > 0,
        "CI: 流水线里有「真引擎的跨仓契约」这个任务",
        "跨仓契约没人跑，引擎变了本仓不会红",
    )
    for 仓, (地址, 号) in 钉住.items():
        rep.check(
            f"git -C {仓} checkout --quiet {号}" in 作业,
            f"CI: 流水线按钉住的号拉 {仓}",
            "拉的不是产品核对过的那一版，契约就核在别的版本上",
        )
    for 变量 in ("VP_AIM_DIR", "VP_AID_DIR", "VP_AIV_DIR"):
        rep.check(
            变量 in 作业,
            f"CI: 流水线里设了 {变量}",
            "不设这个变量，契约用例在流水线里就是跳过",
        )
    rep.check(
        "VP_ENGINE_CONTRACT: 必须" in 作业,
        "CI: 流水线里契约用例不许跳过",
        "缺一个变量就红才是「必须」——不设它，流水线里的跳过也长成绿的",
    )
    rep.check(
        "--test engine_contract" in 作业,
        "CI: 流水线跑的是那条契约用例",
        "跑的是别的用例，跨仓契约等于没跑",
    )
    rep.check(
        "ENGINE_REPOS_TOKEN" in 作业,
        "CI: 流水线用令牌拉私有引擎仓",
        "私有仓没有令牌拉不到——令牌从哪来要说清",
    )

    # —— 说明文档 ——
    ci文档路径 = root / "docs" / "ci.md"
    ci文档 = ci文档路径.read_text(encoding="utf-8") if ci文档路径.exists() else ""
    rep.check(
        "engine-contract" in ci文档,
        "文档: docs/ci.md 写明了真引擎契约这个任务",
        "流水线里多了一个 job，说明文档没跟上",
    )
    rep.check(
        "ENGINE_REPOS_TOKEN" in ci文档,
        "文档: docs/ci.md 写明了令牌这个秘密",
        "秘密没配就红——文档得告诉下一个人去哪儿配",
    )


def check_work_layout_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """作品目录的布局只有一处：平台写的与引擎读的必须是同一个文件。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「作品目录的布局只有一处」。

    **为什么要有这一组**：`model.json` 曾在好几处各算一遍——
    导出器写它、aiv 的 `AIM_MODEL` 指它、创作服务读它、成片通道读它。
    哪一处单独改了，平台与引擎就按两套文件干活，
    而那样多半是**悄悄读错**：不报错，只是读到旧的那份，
    直到成片出来的东西不对才有人发现。

    盯四件事：
    - **规范说了**：§2.12.6 写着那五个函数与这件事。
    - **实现只有一处**：`services/layout.rs` 里五个函数各算一次，
      `services/mod.rs` 注册了它。
    - **别处不再自己拼**：生产代码里不许再出现
      `join("model.json")` 这类字面量（测试模块不算——
      那里写死是故意的）。
    - **调用点真的在用**：各通道与导出器用的是那几个函数。
    """
    print("\n[95] 作品目录的布局只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "作品目录的布局只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「作品目录的布局只有一处」",
        "布局只有一处是领域口径，得写进领域 SSOT",
    )
    for 函数 in ("母稿树路径", "内容单元路径", "身份契约路径", "期目录路径", "素材路径"):
        rep.check(
            函数 in 正文,
            f"规范: §2.12.6 写了 {函数}",
            "规范没点名那几个函数，守卫盯的就不是同一件事",
        )

    # —— 实现只有一处 ——
    布局相对 = "crates/vp-application/src/services/layout.rs"
    布局路径 = root / 布局相对
    rep.check(
        布局路径.exists(),
        f"代码: 存在 {布局相对}",
        "没有这个文件，那几个路径就散在各处拼——正是要防的事",
    )
    布局内容 = 布局路径.read_text(encoding="utf-8") if 布局路径.exists() else ""
    for 函数 in ("母稿树路径", "内容单元路径", "身份契约路径", "期目录路径", "素材路径"):
        rep.check(
            f"pub fn {函数}" in 布局内容,
            f"代码: {布局相对} 里定义了 {函数}",
            "布局要有唯一出处——散着拼迟早拼出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod layout;" in 模块内容,
        f"代码: {模块相对} 里注册了 layout 模块",
        "模块没注册就是死代码——那几个函数没人调得到",
    )

    # —— 别处不再自己拼 ——
    # **只扫生产代码**：测试模块里写死 `model.json` 是**故意的**
    # （那是在核对布局本身），不该被这条判据误伤。
    src = root / "crates" / "vp-application" / "src"
    违规: list[str] = []
    if src.exists():
        for 路径 in sorted(src.rglob("*.rs")):
            if 路径 == 布局路径:
                continue
            生产 = 生产部分(路径.read_text(encoding="utf-8"))
            for 号, 行 in enumerate(生产.split("\n"), 1):
                for 片 in ("docs", "model.json", "units", "episodes", "assets"):
                    if f'join("{片}")' not in 行:
                        continue
                    # **实例数据根那一层不是作品目录**：`data/assets/knowledge`
                    # 由 `知识资产目录` 管，那儿已经自己收成一处了。
                    if 片 == "assets" and 'join("data")' in 行:
                        continue
                    违规.append(f"{路径.relative_to(root).as_posix()}:{号} 行的 join(\"{片}\")")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己拼作品目录那几个名字",
        "作品目录的布局只能有一处出处——"
        + ("；".join(违规[:5]) if 违规 else "别处又拼了一遍"),
    )

    # —— 调用点真的在用 ——
    # **定义了不用等于没有**：那一处改成自己拼，缝就断在那儿。
    调用点 = {
        "crates/vp-application/src/services/creation.rs": ("身份契约路径",),
        "crates/vp-application/src/services/creation/identity_export.rs": (
            "身份契约路径",
            "素材路径",
        ),
        "crates/vp-application/src/services/channels/aiv.rs": (
            "母稿树路径",
            "身份契约路径",
            "期目录路径",
        ),
        "crates/vp-application/src/services/channels/aid.rs": ("母稿树路径", "内容单元路径"),
        "crates/vp-application/src/services/channels/draft.rs": ("母稿树路径",),
    }
    for 相对, 函数们 in 调用点.items():
        路径 = root / 相对
        内容 = 生产部分(路径.read_text(encoding="utf-8")) if 路径.exists() else ""
        for 函数 in 函数们:
            rep.check(
                f"{函数}(" in 内容,
                f"代码: {相对} 用的是 {函数}",
                "布局的出处只有一处，但这一处没走那儿——"
                "拼的还是老路径，平台与引擎对不上",
            )


def check_exit_code_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """退出码口径各有一份：平台按各自那份说话，不把码原样甩给用户。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「退出码口径各有一份」。

    **为什么要有这一组**：同一个「2」在几个引擎里是几件事——
    aid 的「2」是「东西还没准备好」，aim 的「2」是「契约读不了」。
    把码原样甩给用户，用户只知道「2」，既不知道是哪一种，
    也不知道该不该重试：缺前置条件等一会儿可能就好，
    用法错等多久也不会好。

    **混了口径更糟**：把「内容不合格」说成「命令写错了」，
    用户照着去查命令，会白查。

    盯四件事：
    - **规范说了**：§2.12.6 写着那几份口径与「只有一处」。
    - **映射只有一处**：`services/exit_code.rs` 里那几个函数。
    - **各调用点用的是自己那份**：aid 与 aiv 的 `derive` 用契约层，
      `persona check` 用它自己那份，aim 用它自己那份。
    - **不许把码原样甩出去**：报错那句话里得有含义，不只是数字。
    """
    print("\n[96] 退出码口径：每个引擎各有一份")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "退出码口径各有一份" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「退出码口径各有一份」",
        "退出码口径是领域口径，得写进领域 SSOT",
    )
    for 口径 in ("契约层", "缺前置条件", "做事失败", "契约读不了", "有硬约束违规"):
        rep.check(
            口径 in 正文,
            f"规范: §2.12.6 写了 {口径}",
            "规范没写明那几份口径，守卫盯的就不是同一件事",
        )

    # —— 映射只有一处 ——
    口径相对 = "crates/vp-application/src/services/exit_code.rs"
    口径路径 = root / 口径相对
    rep.check(
        口径路径.exists(),
        f"代码: 存在 {口径相对}",
        "没有这个文件，退出码到人话的映射就散在各处——正是要防的事",
    )
    口径内容 = 口径路径.read_text(encoding="utf-8") if 口径路径.exists() else ""
    for 函数 in ("契约层含义", "aim体检含义", "aiv检查含义", "通用含义"):
        rep.check(
            f"pub fn {函数}" in 口径内容,
            f"代码: {口径相对} 里定义了 {函数}",
            "每个入口各有一份口径——少一份就有一处没地方取",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod exit_code;" in 模块内容,
        f"代码: {模块相对} 里注册了 exit_code 模块",
        "模块没注册就是死代码——那几份口径没人调得到",
    )

    # —— 各调用点用的是自己那份 ——
    # **用错一份比不用更糟**：把「内容不合格」说成「命令写错了」。
    调用点 = {
        "crates/vp-application/src/services/channels/aid.rs": (
            # **通道走信封之后**：失败的话从结果的 status 与 diagnostics
            # 来（`信封没过的说法`），人话仍按契约层那份说；
            # 结果没交出来时按进程的账说（`失败说明`）。
            '失败说明(&跑, 契约层含义)',
            '契约层含义(结果.退出码)',
        ),
        "crates/vp-application/src/services/channels/aiv.rs": (
            # **派生与人格体检走信封之后**：失败的口径在跑信封那两处给
            # （derive 契约层、persona check 它自己那份），直调的三条
            # 仍是各自的查退出码。
            # **口径随调用给**：derive 契约层、persona check 它自己那份——
            # 换成别份的口径，这两条当场红。
            "self.跑信封(&派生请求(",
            "self.跑信封(&人格体检请求(&期.档位目录()), aiv检查含义)",
            '查退出码(&对齐, "对齐分镜", 通用含义)',
            '查退出码(&渲染, "渲染片段", 通用含义)',
            '查退出码(&合成, "合成成片", 通用含义)',
        ),
        "crates/vp-application/src/services/creation/identity_export.rs": (
            "aim体检含义",
            "aim体检含义(结果.退出码)",
        ),
    }
    for 相对, 样子们 in 调用点.items():
        路径 = root / 相对
        内容 = 路径.read_text(encoding="utf-8") if 路径.exists() else ""
        for 样子 in 样子们:
            rep.check(
                样子 in 内容,
                f"代码: {相对} 用的是 {样子}",
                "那一步用的是**自己那份**口径——用错一份，"
                "用户会照着错的口径去排查",
            )

    # —— 不许把码原样甩出去 ——
    通道相对 = "crates/vp-application/src/services/channels/mod.rs"
    通道路径 = root / 通道相对
    通道内容 = 通道路径.read_text(encoding="utf-8") if 通道路径.exists() else ""
    rep.check(
        "含义(结果.退出码)" in 通道内容,
        f"代码: {通道相对} 的失败说明里带上了含义",
        "只报一个数字，用户既不知道是哪一种，也不知道该不该重试",
    )
    rep.check(
        "含义: fn(i32) -> &'static str" in 通道内容,
        f"代码: {通道相对} 的失败说明要一份口径",
        "失败说明自己不带口径，各调用处就各写一遍——映射又散开了",
    )
    # **单参数的调用**：口径没传进来，等于没解释。
    单参数: list[str] = []
    源目录 = root / "crates" / "vp-application" / "src"
    for 路径 in sorted(源目录.rglob("*.rs")):
        内容 = 路径.read_text(encoding="utf-8")
        for 命中 in re.findall(r"失败说明\([^,)]*\)", 内容):
            单参数.append(f"{路径.relative_to(root).as_posix()}: {命中}")
    rep.check(
        not 单参数,
        "代码: 失败说明的每一处调用都带了口径",
        "有一处没带口径——那一处的报错就只剩一个数字："
        + "；".join(单参数[:5]),
    )


def check_docs_tree_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """母稿树的形状只有一处：读 aid 的规则文件，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「母稿树的形状只有一处」。

    **为什么要有这一组**：分类页叫什么、分类链的键叫什么、
    哪些名字是保留名——都是 aid 的规则（`rules/docs-tree.json`）。
    撞上保留名的稿子 aid **一声不吭地跳过**：稿子写出来了，
    页面上没有。那是最难查的那种问题——人只会去怀疑编译器，
    想不到是名字撞了保留名。

    盯五件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **形状只有一处**：`services/docs_tree.rs` 里那几个函数，
      `services/mod.rs` 注册了它。
    - **别处不再自己写死**：生产代码里不许再出现那几个字面量
      （`_index.md` / `README.md` / `images` / `cascade`）。
    - **调用点真的在用**：写母稿通道先读形状再查撞名，
      图文编译通道按同一份形状数稿子。
    - **读的是 aid 仓里那一份**：路径是 `<aid仓>/rules/docs-tree.json`。
    """
    print("\n[97] 母稿树的形状只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "母稿树的形状只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「母稿树的形状只有一处」",
        "母稿树的形状是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in ("rules/docs-tree.json", "docs_tree.rs", "查撞名"):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 形状只有一处 ——
    形状相对 = "crates/vp-application/src/services/docs_tree.rs"
    形状路径 = root / 形状相对
    rep.check(
        形状路径.exists(),
        f"代码: 存在 {形状相对}",
        "没有这个文件，母稿树的形状就散在各处——正是要防的事",
    )
    形状内容 = 形状路径.read_text(encoding="utf-8") if 形状路径.exists() else ""
    for 函数 in ("形状文件", "读形状", "查撞名", "会被跳过"):
        rep.check(
            f"pub fn {函数}" in 形状内容,
            f"代码: {形状相对} 里定义了 {函数}",
            "形状要有唯一出处——散着拼迟早拼出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod docs_tree;" in 模块内容,
        f"代码: {模块相对} 里注册了 docs_tree 模块",
        "模块没注册就是死代码——那几个函数没人调得到",
    )

    # —— 读的是 aid 仓里那一份 ——
    生产形状 = 生产部分(形状内容)
    for 片 in ('"rules"', '"docs-tree.json"'):
        rep.check(
            片 in 生产形状,
            f"代码: {形状相对} 里指着 {片}",
            "规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那些名字是**故意的**
    # （那是在核对形状本身），不该被这条判据误伤。
    字面量 = ('"_index.md"', '"README.md"', '"images"', '"cascade"')
    违规: list[str] = []
    for 根 in ("crates/vp-application/src", "apps/desktop/src-tauri/src"):
        源 = root / 根
        if not 源.exists():
            continue
        for 路径 in sorted(源.rglob("*.rs")):
            生产 = 生产部分(路径.read_text(encoding="utf-8"))
            for 号, 行 in enumerate(生产.split("\n"), 1):
                for 片 in 字面量:
                    if 片 in 行:
                        违规.append(
                            f"{路径.relative_to(root).as_posix()}:{号} 行的 {片}"
                        )
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死母稿树那几个名字",
        "母稿树的形状只能有一处出处——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 调用点真的在用 ——
    # **定义了不用等于没有**：那一处改成自己写死，缝就断在那儿。
    调用点 = {
        "crates/vp-application/src/services/channels/draft.rs": ("读形状(", "查撞名("),
        "crates/vp-application/src/services/channels/aid.rs": ("读形状(", "会被跳过("),
    }
    for 相对, 样子们 in 调用点.items():
        路径 = root / 相对
        内容 = 生产部分(路径.read_text(encoding="utf-8")) if 路径.exists() else ""
        for 样子 in 样子们:
            rep.check(
                样子 in 内容,
                f"代码: {相对} 用的是 {样子}",
                "形状的出处只有一处，但这一处没走那儿——"
                "平台与引擎对不上同一棵树",
            )


def check_tree_rules_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """母稿的字段口径只有一处：读 aid 的闸门判据，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「母稿的字段口径只有一处」。

    **为什么要有这一组**：分类页要哪些字段、文章要哪些字段、
    分类页的标题要等于分类链里的第几项——都是 aid 的判据
    （`rules/tree-rules.json`）。写死一份，aid 改了判据，
    平台这边还在按旧的写：闸门报的是「内容不合格」，
    用户会去改稿子，想不到是平台按着旧规则写的。

    盯五件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **判据只有一处**：`services/tree_rules.rs` 里那几个函数，
      `services/mod.rs` 注册了它。
    - **别处不再自己写死**：生产代码里不许再出现那个键名。
    - **调用点真的在用**：写母稿通道先读判据再写分类页。
    - **读的是 aid 仓里那一份**：路径是 `<aid仓>/rules/tree-rules.json`。
    """
    print("\n[98] 母稿的字段口径只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "母稿的字段口径只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「母稿的字段口径只有一处」",
        "母稿的字段口径是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in ("rules/tree-rules.json", "tree_rules.rs", "核对两份规则"):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 判据只有一处 ——
    判据相对 = "crates/vp-application/src/services/tree_rules.rs"
    判据路径 = root / 判据相对
    rep.check(
        判据路径.exists(),
        f"代码: 存在 {判据相对}",
        "没有这个文件，母稿的字段口径就散在各处——正是要防的事",
    )
    判据内容 = 判据路径.read_text(encoding="utf-8") if 判据路径.exists() else ""
    for 函数 in ("判据文件", "读判据", "核对两份规则"):
        rep.check(
            f"pub fn {函数}" in 判据内容,
            f"代码: {判据相对} 里定义了 {函数}",
            "判据要有唯一出处——散着拼迟早拼出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod tree_rules;" in 模块内容,
        f"代码: {模块相对} 里注册了 tree_rules 模块",
        "模块没注册就是死代码——那几个函数没人调得到",
    )

    # —— 读的是 aid 仓里那一份 ——
    生产判据 = 生产部分(判据内容)
    for 片 in ('"rules"', '"tree-rules.json"'):
        rep.check(
            片 in 生产判据,
            f"代码: {判据相对} 里指着 {片}",
            "判据文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那个键名是**故意的**
    # （那是在核对判据本身），不该被这条判据误伤。
    违规: list[str] = []
    for 根 in ("crates/vp-application/src", "apps/desktop/src-tauri/src"):
        源 = root / 根
        if not 源.exists():
            continue
        for 路径 in sorted(源.rglob("*.rs")):
            生产 = 生产部分(路径.read_text(encoding="utf-8"))
            for 号, 行 in enumerate(生产.split("\n"), 1):
                if '"categories"' in 行:
                    违规.append(f"{路径.relative_to(root).as_posix()}:{号} 行的 \"categories\"")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死分类链里那一列的键名",
        "那个键名只能从判据来（aid 的 rules/tree-rules.json）——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )
    # **写 front matter 的只有一处**（写母稿通道）：
    # 那一处的键名得从判据来，不许自己写一个。
    写盘相对 = "crates/vp-application/src/services/channels/draft.rs"
    写盘路径 = root / 写盘相对
    写盘内容 = 生产部分(写盘路径.read_text(encoding="utf-8")) if 写盘路径.exists() else ""
    写死 = [
        f"{号} 行"
        for 号, 行 in enumerate(写盘内容.split("\n"), 1)
        if "categories" in 行
    ]
    rep.check(
        not 写死,
        f"代码: {写盘相对} 里没有写死分类链里那一列的键名",
        "那一列的键名只能从判据来——"
        + ("；".join(写死[:5]) if 写死 else "aid 改了判据，平台这边还在写旧的"),
    )

    # —— 调用点真的在用 ——
    # **定义了不用等于没有**：那一处改成自己写死，缝就断在那儿。
    for 样子 in ("读判据(", "核对两份规则(", "判据.链里的名(", "判据.分类链键("):
        rep.check(
            样子 in 写盘内容,
            f"代码: {写盘相对} 用的是 {样子}",
            "判据的出处只有一处，但这一处没走那儿——"
            "平台与引擎对不上同一份判据",
        )



def check_wechat_limits_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """发到微信的限额只有一处：读 aid 声明的能力，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「发到微信的限额只有一处」。

    **为什么要有这一组**：微信的标题、正文、摘要各有多长——
    aid 把它声明成了**数据**（`platforms/wechat/capability.toml` 的
    `[limits]` 段），平台原先在通道里写死了 120（摘要），
    标题与正文根本没查。微信改了上限，平台这边毫无察觉：
    文章发出去，微信回一个用户看不懂的错码，
    而真正的原因是平台按着旧上限写。

    盯六件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **限额只有一处**：`services/channels/wechat.rs` 里那两个函数，
      `services/channels/mod.rs` 注册了它。
    - **读的是 aid 仓里那一份**：路径是
      `<aid仓>/platforms/wechat/capability.toml`。
    - **别处不再自己写死**：生产代码里不许再出现那几个数。
    - **核在碰网络之前**：超限的文章压根不该走到微信那儿去。
    - **调用点真的在用**：发布命令读限额，桌面层把 aid 仓的路径给它。
    """
    print("\n[99] 发到微信的限额只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "发到微信的限额只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「发到微信的限额只有一处」",
        "微信的限额是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in (
        "platforms/wechat/capability.toml",
        "channels/wechat.rs",
        "读限额",
        "按限额核",
    ):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 限额只有一处 ——
    读取相对 = "crates/vp-application/src/services/channels/wechat.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，微信的限额就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 函数 in ("能力文件", "读限额"):
        rep.check(
            f"pub fn {函数}" in 读取内容,
            f"代码: {读取相对} 里定义了 {函数}",
            "限额要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/channels/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod wechat;" in 模块内容,
        f"代码: {模块相对} 里注册了 wechat 模块",
        "模块没注册就是死代码——那两个函数没人调得到",
    )

    # —— 读的是 aid 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"platforms"', '"wechat"', '"capability.toml"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "能力声明的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那几个数是**故意的**
    # （那是在核对声明本身），不该被这条判据误伤。
    违规: list[str] = []
    for 相对 in (
        "crates/vp-executor-runtime/src/wechat.rs",
        "crates/vp-application/src/services/channels/wechat.rs",
        "crates/vp-application/src/commands/executor.rs",
        "apps/desktop/src-tauri/src/executor.rs",
    ):
        路径 = root / 相对
        if not 路径.exists():
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 数 in ("64", "60000", "120"):
                if re.search(rf"\b{数}\b", 行):
                    违规.append(f"{相对}:{号} 行写着 {数}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死微信的限额",
        "那三个数只能从 aid 声明的能力来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 核在碰网络之前 ——
    通道相对 = "crates/vp-executor-runtime/src/wechat.rs"
    通道路径 = root / 通道相对
    通道内容 = 通道路径.read_text(encoding="utf-8") if 通道路径.exists() else ""
    核位 = 通道内容.find("let 文章 = 按限额核(&文章")
    令牌位 = 通道内容.find("let 令牌 = self.取令牌()")
    rep.check(
        核位 != -1 and 令牌位 != -1 and 核位 < 令牌位,
        f"代码: {通道相对} 里先按限额核再取令牌",
        "超限的文章压根不该走到微信那儿去——"
        "先取令牌再核，用户只会看到微信回的一个看不懂的错码",
    )
    rep.check(
        "take(上限 - 1)" in 通道内容,
        f"代码: {通道相对} 里裁摘要时省略号算在上限里",
        "微信按字符数收摘要——多一个字符就是「摘要超长」，草稿建不出来",
    )

    # —— 调用点真的在用 ——
    命令相对 = "crates/vp-application/src/commands/executor.rs"
    命令路径 = root / 命令相对
    命令内容 = 命令路径.read_text(encoding="utf-8") if 命令路径.exists() else ""
    rep.check(
        "读限额(&self.aid仓)" in 命令内容,
        f"代码: {命令相对} 用的是读限额",
        "限额的出处只有一处，但这一处没走那儿——"
        "平台与引擎对不上同一份声明",
    )
    rep.check(
        "微信配置::new(app_id, app_secret, 封面, 限额)" in 命令内容,
        f"代码: {命令相对} 把限额交给通道",
        "限额读出来了却不给通道，等于没读",
    )
    桌面相对 = "apps/desktop/src-tauri/src/executor.rs"
    桌面路径 = root / 桌面相对
    桌面内容 = 桌面路径.read_text(encoding="utf-8") if 桌面路径.exists() else ""
    rep.check(
        '解析单仓(&状态, "aid")' in 桌面内容,
        f"代码: {桌面相对} 解析出 aid 仓的路径",
        "发布要认得 aid 仓（限额声明在那儿）——"
        "没有路径，平台就只能拿一份写死的数字顶上",
    )



def check_content_contract_limits_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """母稿的字段上限只有一处：读 aid 声明的内容契约，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「母稿的字段上限只有一处」。

    **为什么要有这一组**：标题与描述各能有多长，是 aid 的内容契约
    （`rules/content-contract.json`）。平台原先在写母稿通道里写死那两个数，
    aid 改了上限，平台这边还在按旧的写——闸门报的是「内容不合格」，
    用户会去改稿子，想不到是平台按着旧上限写的。

    盯六件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **上限只有一处**：`services/content_contract.rs` 里那两个函数，
      `services/mod.rs` 注册了它。
    - **读的是 aid 仓里那一份**：路径是
      `<aid仓>/rules/content-contract.json`。
    - **别处不再自己写死**：生产代码里不许再出现那几个上限的字面量。
    - **调用点真的在用**：写母稿通道先读上限，再核标题与描述。
    - **提示里说的上限也是读来的**：叫模型按旧上限写标题，
      与平台自己按旧上限核，是同一个漂移源。
    """
    print("\n[100] 母稿的字段上限只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "母稿的字段上限只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「母稿的字段上限只有一处」",
        "母稿的字段上限是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in ("rules/content-contract.json", "content_contract.rs", "读上限"):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 上限只有一处 ——
    读取相对 = "crates/vp-application/src/services/content_contract.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，母稿的字段上限就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 函数 in ("规则文件", "读上限"):
        rep.check(
            f"pub fn {函数}" in 读取内容,
            f"代码: {读取相对} 里定义了 {函数}",
            "上限要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod content_contract;" in 模块内容,
        f"代码: {模块相对} 里注册了 content_contract 模块",
        "模块没注册就是死代码——那两个函数没人调得到",
    )

    # —— 读的是 aid 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"rules"', '"content-contract.json"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那些数是**故意的**
    # （那是在核对上限表本身），不该被这条判据误伤。
    违规: list[str] = []
    for 相对 in (
        "crates/vp-application/src/services/channels/draft.rs",
        读取相对,
    ):
        路径 = root / 相对
        if not 路径.exists():
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 数 in ("80", "150", "32", "120"):
                if re.search(rf"\b{数}\b", 行):
                    违规.append(f"{相对}:{号} 行写着 {数}")
            for 名 in ("const 名字上限", "const 描述上限"):
                if 名 in 行:
                    违规.append(f"{相对}:{号} 行写着 {名}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死母稿的字段上限",
        "那几个上限只能从 aid 声明的内容契约来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 调用点真的在用 ——
    写盘相对 = "crates/vp-application/src/services/channels/draft.rs"
    写盘路径 = root / 写盘相对
    写盘内容 = 生产部分(写盘路径.read_text(encoding="utf-8")) if 写盘路径.exists() else ""
    for 样子 in ("读上限(", "上限.标题上限", "上限.描述上限"):
        rep.check(
            样子 in 写盘内容,
            f"代码: {写盘相对} 用的是 {样子}",
            "上限的出处只有一处，但这一处没走那儿——"
            "平台与引擎对不上同一份上限",
        )
    # **提示里说的上限也是读来的**：叫模型按旧上限写标题，
    # 与平台自己按旧上限核，是同一个漂移源。
    rep.check(
        "母稿格式提示(&形状, &上限" in 写盘内容,
        f"代码: {写盘相对} 把上限交给格式提示",
        "提示里那个上限没接上读来的数——"
        "模型照着旧上限写标题，平台照着旧上限核",
    )


def check_episode_shape_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """期目录的产物名只有一处：读 aiv 声明的期目录形状，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「期目录的产物名只有一处」。

    **为什么要有这一组**：期目录里那些文件叫什么（口播稿、视觉契约、
    配音、分镜、骨架），是 aiv 的期目录形状
    （`rules/episode-shape.json`）。平台原先在成片通道与骨架写出处
    各写死那几个名字，aiv 改了名字，平台这边还在按旧的找——
    片子出不来（或者更糟：找着另一个文件），而用户只看到一句
    「成片失败」，想不到是平台按着旧名字找的。

    盯六件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **形状只有一处**：`services/episode_shape.rs` 里那两个函数，
      `services/mod.rs` 注册了它。
    - **读的是 aiv 仓里那一份**：路径是
      `<aiv仓>/rules/episode-shape.json`。
    - **要的是同一批键**：平台问 aiv 要的产物名键集得跟 aiv 一样——
      少一个就是平台按半张表找，aiv 按整张表写。
    - **别处不再自己写死**：生产代码里不许再出现那几个文件名字面量。
    - **调用点真的在用**：成片通道先读形状，再拿名字去找文件。
    """
    print("\n[101] 期目录的产物名只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "期目录的产物名只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「期目录的产物名只有一处」",
        "期目录的产物名是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in ("rules/episode-shape.json", "episode_shape.rs", "读期目录形状"):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 形状只有一处 ——
    读取相对 = "crates/vp-application/src/services/episode_shape.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，期目录的产物名就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 函数 in ("规则文件", "读期目录形状"):
        rep.check(
            f"pub fn {函数}" in 读取内容,
            f"代码: {读取相对} 里定义了 {函数}",
            "形状要有唯一出处——散着写迟早写出两套",
        )
    rep.check(
        "pub const 必需键" in 读取内容,
        f"代码: {读取相对} 里写明了必需键",
        "平台得说清自己要哪一批键——"
        "否则只能按半张表找，aiv 按整张表写",
    )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod episode_shape;" in 模块内容,
        f"代码: {模块相对} 里注册了 episode_shape 模块",
        "模块没注册就是死代码——那两个函数没人调得到",
    )

    # —— 读的是 aiv 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"rules"', '"episode-shape.json"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那些名字是**故意的**
    # （那是在核对形状表本身），不该被这条判据误伤。
    违规: list[str] = []
    for 相对 in (
        "crates/vp-application/src/services/channels/aiv.rs",
        "crates/vp-application/src/services/creation/skeleton_writer.rs",
        读取相对,
    ):
        路径 = root / 相对
        if not 路径.exists():
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 名 in (
                '"口播稿.md"',
                '"contract.json"',
                '"narration.mp3"',
                '"storyboard.json"',
                '"skeleton.yaml"',
            ):
                if 名 in 行:
                    违规.append(f"{相对}:{号} 行写着 {名}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死期目录的产物名",
        "那几个名字只能从 aiv 声明的形状表来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 调用点真的在用 ——
    通道相对 = "crates/vp-application/src/services/channels/aiv.rs"
    通道路径 = root / 通道相对
    通道内容 = 生产部分(通道路径.read_text(encoding="utf-8")) if 通道路径.exists() else ""
    for 样子 in (
        "读期目录形状(",
        "形状.配音名",
        "形状.分镜名",
        "形状.骨架名",
        # **派生走信封之后**：口播稿与契约的路径从结果的 artifacts 取
        # （引擎声明、声明前验存在）——按名字取，名字走**那份常量**
        # （`口播稿产物名` / `分镜契约产物名`）：通道、体检的目录核对
        # 与契约用例按同一份常量说话，引擎改了名字三处一起红，
        # 不会一处红一处还在装跑通。
        "取产物(口播稿产物名)",
        "取产物(分镜契约产物名)",
    ):
        rep.check(
            样子 in 通道内容,
            f"代码: {通道相对} 用的是 {样子}",
            "形状的出处只有一处，但这一处没走那儿——"
            "平台与引擎对不上同一份形状",
        )
    写盘相对 = "crates/vp-application/src/services/creation/skeleton_writer.rs"
    写盘路径 = root / 写盘相对
    写盘内容 = 生产部分(写盘路径.read_text(encoding="utf-8")) if 写盘路径.exists() else ""
    rep.check(
        "骨架名: &str" in 写盘内容,
        f"代码: {写盘相对} 收的是给定的骨架名",
        "骨架的名字该由 aiv 的形状表给——"
        "在这儿写死，就是又造一个漂移源",
    )


def check_model_schema_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """model.json 的形状版本只有一处：读 aim 声明的版本号，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「model.json 的形状版本只有一处」。

    **为什么要有这一组**：`model.json` 里的 `schema` 是契约的版本号，
    而这个号**一直在涨**——aim 那边 2 加了 `look_spec` 与
    `brand.backgrounds`，3 加了 `brand.colors`。平台原先在领域层写死
    一个号（`vp_domain::creation::identity` 的 `身份契约版本`），
    aim 涨了版本，平台这边还在按旧的写：写出去的契约 aim 读不了，
    报错落在 aim 那一头（「比本仓认识的旧」），**根因却在平台这一头**
    ——用户只会去折腾 aim，而真正要改的是平台。

    盯六件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **版本只有一处**：`services/model_schema.rs` 里那两个函数，
      `services/mod.rs` 注册了它。
    - **读的是 aim 仓里那一份**：路径是
      `<aim仓>/rules/model-schema.json`。
    - **别处不再自己写死要写进 model.json 的号**：导出器写进契约的那个
      版本号得是读来的，不是自己记的一个数。
    - **两边对不上就当场停**：平台写到第几版是平台的事实，
      aim 声明的是第几版是 aim 的事实——两个事实对不上就在导出这一层
      报错，不写一份 aim 读不了的契约出去。
    - **用例真的在**：那两条契约用例在 `engine_contract.rs` 里，
      跑的是真 aim 仓。
    """
    print("\n[102] model.json 的形状版本只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "model.json 的形状版本只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「model.json 的形状版本只有一处」",
        "契约的版本号是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in (
        "rules/model-schema.json",
        "model_schema.rs",
        "读模型形状",
    ):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 版本只有一处 ——
    读取相对 = "crates/vp-application/src/services/model_schema.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，形状版本就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 函数 in ("规则文件", "读模型形状"):
        rep.check(
            f"pub fn {函数}" in 读取内容,
            f"代码: {读取相对} 里定义了 {函数}",
            "版本号要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod model_schema;" in 模块内容,
        f"代码: {模块相对} 里注册了 model_schema 模块",
        "模块没注册就是死代码——那两个函数没人调得到",
    )

    # —— 读的是 aim 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"rules"', '"model-schema.json"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 导出器写进契约的号得是读来的 ——
    导出相对 = "crates/vp-application/src/services/creation/identity_export.rs"
    导出路径 = root / 导出相对
    导出内容 = 生产部分(导出路径.read_text(encoding="utf-8")) if 导出路径.exists() else ""
    for 样子 in ("读模型形状(", "落盘.schema"):
        rep.check(
            样子 in 导出内容,
            f"代码: {导出相对} 用的是 {样子}",
            "版本号的出处只有一处，但这一处没走那儿——"
            "平台与 aim 对不上同一份版本号",
        )
    rep.check(
        "形状.版本" in 导出内容,
        f"代码: {导出相对} 写进契约的号是读来的那个",
        "写进 model.json 的版本号要是自己记的数，"
        "aim 涨了版本平台这边还在按旧的写",
    )
    # **别处不再自己写死要写进 model.json 的号**：
    # 生产代码里不许出现 `schema = 3` 这类字面量赋值。
    违规: list[str] = []
    for 号, 行 in enumerate(导出内容.split("\n"), 1):
        if re.search(r"schema\s*=\s*\d", 行):
            违规.append(f"{导出相对}:{号} 行写着 {行.strip()}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死要写进 model.json 的版本号",
        "那个号只能从 aim 声明的形状规则来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 两边对不上就当场停 ——
    rep.check(
        "形状.版本 != 身份契约版本" in 导出内容,
        f"代码: {导出相对} 拿平台自己那版与 aim 声明的那版对",
        "两边对不上要当场停——"
        "写出去的契约 aim 读不了，而报错会落在 aim 那一头",
    )
    领域相对 = "crates/vp-domain/src/creation/identity.rs"
    领域路径 = root / 领域相对
    领域内容 = 领域路径.read_text(encoding="utf-8") if 领域路径.exists() else ""
    rep.check(
        "pub const 身份契约版本" in 领域内容,
        f"代码: {领域相对} 里写着平台自己写到第几版",
        "平台那一版得有个出处——它是平台的事实，"
        "但要与 aim 声明的那一版对上",
    )
    for 出处 in ("rules/model-schema.json", "model_schema.rs"):
        rep.check(
            出处 in 领域内容,
            f"代码: {领域相对} 指着 {出处}",
            "领域层那一份得说清它跟哪一份对——"
            "否则两边各记一个号，谁都不觉得自己该改",
        )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    用例内容 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    for 名 in ("契约的形状版本照aim声明的来", "aim改了形状版本平台当场就红"):
        rep.check(
            f"fn {名}()" in 用例内容,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    rep.check(
        "rules/model-schema.json" in 用例内容,
        "代码: 用例真的读 aim 仓里的形状规则文件",
        "用例里没有这个路径，说明它跑的不是真 aim——"
        "拿替身冒充真引擎，缝断了也不会红",
    )


def check_tier_vocabulary_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """档位的词汇只有一处：读 aiv 声明的档位词汇，平台不自己抄一份。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「档位的词汇只有一处」。

    **为什么要有这一组**：档位名是期坐标的第四层，
    平台把它当 `--tier` 递给 aiv。平台在领域层写死了一个档位名
    （`vp_domain::creation::episode` 的 `第一版档位`）——
    那是**平台第一版要做哪一档**（平台的事实），
    可**一共有哪几档、叫什么**是 **aiv 的事实**：
    aiv 在 `rules/episode-shape.json` 的 `tiers` 里声明它。
    aiv 改了档位词汇，平台还在递旧名——aiv 报「档位不认识」
    （用法错，退出码 1），**报错落在 aiv 那一头**，
    用户只会去折腾 aiv，而真正要改的是平台。

    盯六件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **词汇只有一处**：`services/episode_shape.rs` 里读 `tiers`、
      核档位；`services/mod.rs` 注册了它。
    - **读的是 aiv 仓里那一份**：路径是
      `<aiv仓>/rules/episode-shape.json`。
    - **词汇读得出来**：缺 `tiers`、不是非空字符串数组，一律报错——
      平台跟 aiv 要同一批（aiv 的 `load_shape` 也是这么判的）。
    - **别处不再自己写死档位名**：生产代码里只许有领域层那一个
      （平台要做哪一档），别处一个都不许有。
    - **两个事实对不上就当场停**：成片通道里核档位，
      领域层那一份得说清它跟哪一份对。
    """
    print("\n[103] 档位的词汇只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "档位的词汇只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「档位的词汇只有一处」",
        "档位词汇是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in (
        "rules/episode-shape.json",
        "episode_shape.rs",
        "核档位",
        "tiers",
    ):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 词汇只有一处 ——
    读取相对 = "crates/vp-application/src/services/episode_shape.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，档位词汇就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 样子 in ("pub fn 核档位", "pub 档位集合"):
        rep.check(
            样子 in 读取内容,
            f"代码: {读取相对} 里写着 {样子}",
            "档位词汇要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod episode_shape;" in 模块内容,
        f"代码: {模块相对} 里注册了 episode_shape 模块",
        "模块没注册就是死代码——读档位词汇的那个函数没人调得到",
    )

    # —— 读的是 aiv 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"rules"', '"episode-shape.json"', '"tiers"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置与键名都是缝的一部分——"
            "引擎挪了位置或改了键名，平台这边什么都不会红",
        )

    # —— 别处不再自己写死档位名 ——
    # **只扫生产代码**：测试模块里写死那些档位名是**故意的**
    # （那是在核对形状表本身），不该被这条判据误伤。
    # **只许领域层那一个**：平台第一版要做哪一档是平台的事实，
    # 它可以写死；别处再写就是又抄了一份词汇。
    允许 = "crates/vp-domain/src/creation/episode.rs"
    违规: list[str] = []
    for 路径 in sorted((root / "crates").rglob("*.rs")):
        相对 = str(路径.relative_to(root))
        if "tests" in 相对.split(os.sep):
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 名 in ('"short"', '"mid"', '"full"'):
                if 名 not in 行:
                    continue
                if 相对 == 允许 and "第一版档位" in 行:
                    continue
                违规.append(f"{相对}:{号} 行写着 {名}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死档位名",
        "档位词汇只能从 aiv 声明的规则文件来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 两个事实对不上就当场停 ——
    通道相对 = "crates/vp-application/src/services/channels/aiv.rs"
    通道路径 = root / 通道相对
    通道内容 = 生产部分(通道路径.read_text(encoding="utf-8")) if 通道路径.exists() else ""
    rep.check(
        "核档位(" in 通道内容,
        f"代码: {通道相对} 里核了档位",
        "两个事实对不上要当场停——"
        "不然报错会落在 aiv 那一头（用法错），用户只会去折腾 aiv",
    )
    领域相对 = 允许
    领域路径 = root / 领域相对
    领域内容 = 领域路径.read_text(encoding="utf-8") if 领域路径.exists() else ""
    rep.check(
        "pub const 第一版档位" in 领域内容,
        f"代码: {领域相对} 里写着平台第一版要做哪一档",
        "平台那一档得有个出处——它是平台的事实，"
        "但要与 aiv 声明的词汇对得上",
    )
    for 出处 in ("rules/episode-shape.json", "episode_shape.rs"):
        rep.check(
            出处 in 领域内容,
            f"代码: {领域相对} 指着 {出处}",
            "领域层那一份得说清它跟哪一份对——"
            "否则两边各记一个号，谁都不觉得自己该改",
        )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    用例内容 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    for 名 in ("档位词汇照aiv声明的来", "aiv改了档位词汇平台当场就红"):
        rep.check(
            f"fn {名}()" in 用例内容,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    rep.check(
        "shape.TIERS" in 用例内容,
        "代码: 用例真的跟 aiv 自己的档位词汇对拍",
        "用例里没有这一句，说明它跑的不是真 aiv——"
        "拿替身冒充真引擎，缝断了也不会红",
    )


def check_skeleton_shape_vocabulary_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """骨架的形状只有一处：读 aiv 声明的角色与画面种类，平台不自己抄一份。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「骨架的形状只有一处」。

    **为什么要有这一组**：母稿骨架里的角色（`role`）与画面种类
    （`visual.kind`）是**共享的词汇**——写骨架的人（平台的模型）与
    读骨架的人（aiv 的 `pyv`）得认同一批。aiv 认哪几个是 **aiv 的事实**
    （aiv 在 `rules/skeleton-shape.json` 里声明），平台认哪几个是
    **平台的事实**（领域层那两份枚举）。
    两边对不上，模型照着平台那份旧清单写出 aiv 不认的 `role`——
    那一段在「按 role 裁剪」的口径下从**三档里同时消失**，
    而页面上看不出少了东西。**静默降级**，没人会发现。

    盯八件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **词汇只有一处**：`services/skeleton_shape.rs` 里读形状、核形状；
      `services/mod.rs` 注册了它。
    - **读的是 aiv 仓里那一份**：路径是
      `<aiv仓>/rules/skeleton-shape.json`，键是那三份词表。
    - **读得出来**：缺键、空数组、`ref_kinds` 里有不是种类的东西、
      渲染器的键不是种类——一律报错（跟 aiv 的读取器同一口径）。
    - **别处不再自己写死**：生产代码里除了领域层那一份枚举，
      一个角色名、一个画面种类名都不许有。
    - **提示词的清单从单一出处生成**：`skeleton_writer.rs` 用的是
      领域层那两份 `全部`，不是自己抄的一串字。
    - **两个事实对不上就当场停**：成片通道里核骨架形状。
    - **用例真的在**：那两条跨仓契约用例在 `engine_contract.rs` 里，
      且真的跟 aiv 自己的契约层对拍。
    """
    print("\n[104] 骨架的形状只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "骨架的形状只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「骨架的形状只有一处」",
        "骨架的词汇是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in (
        "rules/skeleton-shape.json",
        "skeleton_shape.rs",
        "核骨架形状",
        "roles",
        "visual_kinds",
        "ref_kinds",
    ):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 词汇只有一处 ——
    读取相对 = "crates/vp-application/src/services/skeleton_shape.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，骨架的词汇就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 样子 in (
        "pub fn 读骨架形状",
        "pub fn 核骨架形状",
        "pub 角色",
        "pub 画面种类",
        "pub 引用种类",
    ):
        rep.check(
            样子 in 读取内容,
            f"代码: {读取相对} 里写着 {样子}",
            "骨架的词汇要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        re.search(r"^\s*pub mod skeleton_shape;", 模块内容, re.MULTILINE) is not None,
        f"代码: {模块相对} 里注册了 skeleton_shape 模块",
        "模块没注册就是死代码——读骨架形状的那个函数没人调得到",
    )

    # —— 读的是 aiv 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in (
        '"rules"',
        '"skeleton-shape.json"',
        '"roles"',
        '"visual_kinds"',
        '"ref_kinds"',
        '"renderers"',
    ):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置与键名都是缝的一部分——"
            "引擎挪了位置或改了键名，平台这边什么都不会红",
        )

    # —— 别处不再自己写死 ——
    # **只扫生产代码**：测试模块里写死那些名字是**故意的**
    # （那是在核对形状表本身），不该被这条判据误伤。
    # **只许领域层那一份**：领域层得知道自己认哪几个角色与种类，
    # 它那一份是**平台的事实**，由应用层那条对拍盯着。
    允许 = "crates/vp-domain/src/creation/skeleton.rs"
    违规: list[str] = []
    for 路径 in sorted((root / "crates").rglob("*.rs")):
        相对 = str(路径.relative_to(root))
        if "tests" in 相对.split(os.sep):
            continue
        # **只在测试里编译的模块**（`test_support.rs` 那种）：
        # 文件本身没有 `#[cfg(test)]` 标记，切不掉——
        # 按文件名放行（它们不是生产代码）。
        if 路径.stem.startswith("test"):
            continue
        if 相对 == 允许:
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 名 in ('"hook"', '"mechanism"', '"aside"', '"mermaid"', '"scene"', '"card"'):
                if 名 not in 行:
                    continue
                违规.append(f"{相对}:{号} 行写着 {名}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死角色名与画面种类名",
        "骨架的词汇只能从 aiv 声明的规则文件来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 领域层那一份得说清它跟哪一份对 ——
    领域路径 = root / 允许
    领域内容 = 领域路径.read_text(encoding="utf-8") if 领域路径.exists() else ""
    for 样子 in (
        "pub const 全部: [角色; 5]",
        "pub const 全部: [视觉类别; 5]",
    ):
        rep.check(
            样子 in 领域内容,
            f"代码: {允许} 里写着 {样子}",
            "领域层得有一份完整的清单——"
            "应用层那条对拍要拿它跟 aiv 的声明比",
        )
    for 出处 in ("rules/skeleton-shape.json", "核骨架形状"):
        rep.check(
            出处 in 领域内容,
            f"代码: {允许} 指着 {出处}",
            "领域层那一份得说清它跟哪一份对——"
            "否则两边各记一套，谁都不觉得自己该改",
        )

    # —— 提示词的清单从单一出处生成 ——
    提示相对 = "crates/vp-application/src/services/creation/skeleton_writer.rs"
    提示路径 = root / 提示相对
    提示内容 = 生产部分(提示路径.read_text(encoding="utf-8")) if 提示路径.exists() else ""
    for 样子 in ("角色::全部", "视觉类别::全部"):
        rep.check(
            样子 in 提示内容,
            f"代码: {提示相对} 里用的是 {样子}",
            "提示词里的清单得从领域层那份生成——"
            "自己抄一串字就有两份，改一处忘一处，模型照着旧清单产出 aiv 认不了的骨架",
        )

    # —— 两个事实对不上就当场停 ——
    通道相对 = "crates/vp-application/src/services/channels/aiv.rs"
    通道路径 = root / 通道相对
    通道内容 = 生产部分(通道路径.read_text(encoding="utf-8")) if 通道路径.exists() else ""
    rep.check(
        "核骨架形状(" in 通道内容,
        f"代码: {通道相对} 里核了骨架形状",
        "两个事实对不上要当场停——"
        "不然模型照着旧清单产出 aiv 不认的 role，那一段从三档里同时消失，"
        "而页面上看不出少了东西",
    )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    用例内容 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    for 名 in ("骨架的形状照aiv声明的来", "aiv改了骨架的形状平台当场就红"):
        rep.check(
            f"fn {名}()" in 用例内容,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    rep.check(
        "skeleton_shape.ROLES" in 用例内容,
        "代码: 用例真的跟 aiv 自己的骨架词汇对拍",
        "用例里没有这一句，说明它跑的不是真 aiv——"
        "拿替身冒充真引擎，缝断了也不会红",
    )


def check_subtitle_width_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """字幕的宽度上限只有一处：读 aiv 声明的那个数，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「字幕的宽度上限只有一处」。

    **为什么要有这一组**：母稿骨架的字幕**单行**能有多宽，
    是渲染那侧（aiv）的排版规矩——aiv 的 `pyv/timeline.py` 校验、
    `pyv/subtitle.py` 切行，用的是同一个数。
    平台以前在领域层写死一份（`vp_domain::creation::skeleton` 的
    `字幕宽度上限`），于是**同一个数有三份**：aiv 两份、平台一份。
    三份各改各的——平台照着旧的数写提示词，模型就写出排不下的字幕，
    要到**渲染那一步**才炸，**而那时配音的钱已经花了**。

    盯八件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **读的是 aiv 仓里那一份**：读取器读 `subtitle_max_width`。
    - **读得出来**：缺键、不是数、不是正数——一律报错。
    - **别处不再自己写死**：生产代码里不许再有一个「宽度上限」的常量。
    - **领域层不写死**：上限是**调用方给的参数**，不是领域层的事实。
    - **提示词与体检用同一个数**：都从读来的那份形状来。
    - **用例真的在**：那两条跨仓契约用例在 `engine_contract.rs` 里，
      且真的跟 aiv 自己的代码对拍。
    """
    print("\n[105] 字幕的宽度上限只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "字幕的宽度上限只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「字幕的宽度上限只有一处」",
        "字幕行宽上限是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in (
        "rules/skeleton-shape.json",
        "subtitle_max_width",
        "读骨架形状",
    ):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 读的是 aiv 仓里那一份 ——
    读取相对 = "crates/vp-application/src/services/skeleton_shape.rs"
    读取路径 = root / 读取相对
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    生产读取 = 生产部分(读取内容)
    rep.check(
        '"subtitle_max_width"' in 生产读取,
        f"代码: {读取相对} 里读的是 subtitle_max_width",
        "规则文件的位置与键名都是缝的一部分——"
        "引擎挪了位置或改了键名，平台这边什么都不会红",
    )
    rep.check(
        "pub 字幕宽度上限" in 生产读取,
        f"代码: {读取相对} 里有一份读来的字幕宽度上限",
        "读来的那个数得有个地方放——不然读它干什么",
    )

    # —— 规则文件坏了要立刻知道 ——
    # —— 读得出来：坏掉的规则文件要立刻报错 ——
    # **只盯读上限那个函数**：整个文件里还留着别处的「缺键」字样
    # （读词表那几处），盯着全文会以为这条判据还在管用，
    # 实际上读上限的那处早被删了。
    读上限片段 = ""
    起 = 生产读取.find("fn 读上限(")
    if 起 >= 0:
        读上限片段 = 生产读取[起 : 生产读取.find("\n}\n", 起)]
    for 片 in ("缺键", "不是一个数", "不是一个正数"):
        rep.check(
            片 in 读上限片段,
            f"代码: {读取相对} 里说了「{片}」",
            "规则文件坏了要立刻知道：缺上限就是没有上限，"
            "什么都放行，字幕排不下要到渲染那一步才炸",
        )

    # —— 生产代码里不许再写死一个上限 ——
    # **只扫生产代码**：测试里的夹具值是**故意的**（用例得自己给一个数），
    # 不该被这条判据误伤。
    违规: list[str] = []
    for 路径 in sorted((root / "crates").rglob("*.rs")):
        相对 = str(路径.relative_to(root))
        if "tests" in 相对.split(os.sep):
            continue
        if 路径.stem.startswith("test"):
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            if re.search(r"const\s+\S*宽度\S*:\s*f64\s*=\s*[0-9]", 行):
                违规.append(f"{相对}:{号} 行写着 {行.strip()}")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死字幕的宽度上限",
        "字幕行宽上限只能从 aiv 声明的规则文件来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 领域层不写死那个数 ——
    领域相对 = "crates/vp-domain/src/creation/skeleton.rs"
    领域路径 = root / 领域相对
    领域内容 = 生产部分(领域路径.read_text(encoding="utf-8")) if 领域路径.exists() else ""
    rep.check(
        "pub const 字幕宽度上限" not in 领域内容,
        f"代码: {领域相对} 里没有写死字幕的宽度上限",
        "那个数是 aiv 的事实——领域层写死一份就是第二份上限，"
        "两份各改各的，平台就会放过去排不下的字幕",
    )
    rep.check(
        re.search(r"pub fn 体检\(&self,\s*字幕宽度上限:\s*f64\)", 领域内容) is not None,
        f"代码: {领域相对} 的体检把上限当参数收",
        "领域层不许读文件——上限得由调用方从 aiv 的规则文件读来传进来",
    )
    领域模块文档 = "\n".join(
        行 for 行 in 领域内容.split("\n") if 行.strip().startswith("//!")
    )
    rep.check(
        "宽度上限不是这一层的事" in 领域模块文档 and "aiv 的事实" in 领域模块文档,
        f"代码: {领域相对} 说清了那个数是哪一份的",
        "两边各记一套，谁都不觉得自己该改",
    )

    # —— 提示词与体检用同一个数 ——
    提示相对 = "crates/vp-application/src/services/creation/skeleton_writer.rs"
    提示路径 = root / 提示相对
    提示内容 = 生产部分(提示路径.read_text(encoding="utf-8")) if 提示路径.exists() else ""
    rep.check(
        "骨架.体检(形状.字幕宽度上限)" in 提示内容
        and "整数文本(形状.字幕宽度上限)" in 提示内容,
        f"代码: {提示相对} 里用的是读来的那个上限",
        "提示词里的上限得从 aiv 的声明来——"
        "写死一份，模型就照着旧上限写，字幕排不下",
    )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    用例内容 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    for 名 in ("字幕的宽度上限照aiv声明的来", "aiv改了字幕的宽度上限平台跟着改"):
        rep.check(
            f"fn {名}()" in 用例内容,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    rep.check(
        "MAX_SUBTITLE_LINE" in 用例内容,
        "代码: 用例真的跟 aiv 自己的行宽上限对拍",
        "用例里没有这一句，说明它跑的不是真 aiv——"
        "拿替身冒充真引擎，缝断了也不会红",
    )


def check_terminology_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """术语的词表只有一处：读 aid 声明的术语词表，平台不自己写死。

    依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「术语的词表只有一处」。

    **为什么要有这一组**：标题、分类名与正文里的用词，是 aid 的
    **作者的术语纪律**（「要么用有公认定义的术语，要么用通用描述，不造词」），
    它住在 aid 仓的 `rules/terminology.json`——**别的仓读规则只认
    这一个目录**（aid 的 `rules/README.md` 就是这么说的）。
    平台原先根本不读它：稿子写出来了、发上去了，
    **没人说得清是哪儿不对**——aid 那边只报一句「内容不合格」，
    用户会去改稿子，想不到是平台按着旧词表写的。

    盯七件事：
    - **规范说了**：§2.12.6 写着那件事与那几处出处。
    - **词表只有一处**：`services/terminology.rs` 里那两个函数，
      `services/mod.rs` 注册了它。
    - **读的是 aid 仓里那一份**：路径是
      `<aid仓>/rules/terminology.json`。
    - **规则文件坏了要立刻知道**：缺表、值不是字符串——一律报错。
    - **别处不再自己写死**：生产代码里不许再出现那些词的字面量。
    - **写盘前就核**：调用点先读词表，再核标题、分类名与正文。
    - **提示里说的词表也是读来的**：叫模型按旧词表避让，
      与平台自己按旧词表核，是同一个漂移源。
    """
    print("\n[106] 术语的词表只有一处")

    kernel = files.get(KERNEL, "")
    正文 = section_body(kernel, "### 2.12.6 跨仓契约", "## 2.13 本地模型链路")
    rep.check(
        "术语的词表只有一处" in 正文,
        "规范: docs/kernel.md §2.12.6 写了「术语的词表只有一处」",
        "用词的口径是跨仓口径，得写进领域 SSOT",
    )
    for 出处 in ("rules/terminology.json", "terminology.rs", "读词表"):
        rep.check(
            出处 in 正文,
            f"规范: §2.12.6 写了 {出处}",
            "规范没点名那几处出处，守卫盯的就不是同一件事",
        )

    # —— 词表只有一处 ——
    读取相对 = "crates/vp-application/src/services/terminology.rs"
    读取路径 = root / 读取相对
    rep.check(
        读取路径.exists(),
        f"代码: 存在 {读取相对}",
        "没有这个文件，用词的口径就散在各处——正是要防的事",
    )
    读取内容 = 读取路径.read_text(encoding="utf-8") if 读取路径.exists() else ""
    for 函数 in ("词表文件", "读词表"):
        rep.check(
            f"pub fn {函数}" in 读取内容,
            f"代码: {读取相对} 里定义了 {函数}",
            "词表要有唯一出处——散着写迟早写出两套",
        )
    模块相对 = "crates/vp-application/src/services/mod.rs"
    模块路径 = root / 模块相对
    模块内容 = 模块路径.read_text(encoding="utf-8") if 模块路径.exists() else ""
    rep.check(
        "pub mod terminology;" in 模块内容,
        f"代码: {模块相对} 里注册了 terminology 模块",
        "模块没注册就是死代码——那两个函数没人调得到",
    )

    # —— 读的是 aid 仓里那一份 ——
    生产读取 = 生产部分(读取内容)
    for 片 in ('"rules"', '"terminology.json"'):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里指着 {片}",
            "规则文件的位置是缝的一部分——引擎挪了位置，平台这边什么都不会红",
        )

    # —— 规则文件坏了要立刻知道 ——
    # **缺表那句在读词表里**（表名是那儿列的），
    # **类型那句在取词表那个帮手里**（值得逐个查）。
    # 两处都在这个文件里——盯全文就够，
    # 盯某一个函数会以为另一处没管。
    # **盯带冒号的那半句**：模块文档里也写着「缺表、值不是字符串」，
    # 盯光秃秃的两个词，文档改一个字这条判据就废了。
    for 片 in ("缺表：", "说明不是字符串"):
        rep.check(
            片 in 生产读取,
            f"代码: {读取相对} 里说了「{片}」",
            "规则文件坏了要立刻知道：缺表就是半张词表，"
            "按半张词表写出去的稿子，用户查不出是哪儿不对",
        )

    # —— 别处不再自己写死 ——
    # **只盯硬表里的词**：软表（常见行话、标题懒词）里的词
    # 在别的上下文里是常用字（`沉淀` 就是治理那一套的说法），
    # 拿它们当判据会误伤一片。
    # **只扫生产代码**：测试里的夹具值是**故意的**。
    硬词 = (
        "管线",
        "心智模型",
        "抓手",
        "拉齐",
        "三摊",
        "揭秘",
        "干货",
        "一文读懂",
        "玩转",
        "保姆级",
        "终极",
        "最强",
        "必看",
        "史上最全",
        "全面解析",
        "深度解析",
        "震惊",
        "惊呆",
        "必学",
        "神器",
        "宝藏",
        "起步与全景",
    )
    违规: list[str] = []
    for 路径 in sorted((root / "crates").rglob("*.rs")):
        相对 = str(路径.relative_to(root))
        if "tests" in 相对.split(os.sep):
            continue
        if 路径.stem.startswith("test"):
            continue
        for 号, 行 in enumerate(生产部分(路径.read_text(encoding="utf-8")).split("\n"), 1):
            for 词 in 硬词:
                if 词 in 行:
                    违规.append(f"{相对}:{号} 行写着「{词}」")
    rep.check(
        not 违规,
        "代码: 生产代码里没有再自己写死那些词",
        "用词的判据只能从 aid 声明的术语词表来——"
        + ("；".join(违规[:5]) if 违规 else "别处又写死了一遍"),
    )

    # —— 写盘前就核 ——
    写盘相对 = "crates/vp-application/src/services/channels/draft.rs"
    写盘路径 = root / 写盘相对
    写盘内容 = 生产部分(写盘路径.read_text(encoding="utf-8")) if 写盘路径.exists() else ""
    for 样子 in ("读词表(", "核用词(", "核标题(", "核命名(", "核正文("):
        rep.check(
            样子 in 写盘内容 or 样子 in 生产读取,
            f"代码: 写母稿通道用上了 {样子}",
            "词表的出处只有一处，但这一处没走那儿——"
            "平台与引擎对不上同一份词表",
        )
    rep.check(
        "核用词(&词表, &分类, &标题, &描述, &正文)?" in 写盘内容,
        f"代码: {写盘相对} 在写盘前核了那四个字段",
        "带禁词的稿子写出去就是一篇标题党的稿子——"
        "下一个闸门才发现的话，用户只看到一句「内容不合格」",
    )

    # —— 提示里说的词表也是读来的 ——
    rep.check(
        "母稿格式提示(&形状, &上限, &词表)" in 写盘内容,
        f"代码: {写盘相对} 把词表交给格式提示",
        "提示里那个词表没接上读来的数——"
        "模型照着旧词表写标题，平台照着旧词表核",
    )
    rep.check(
        "pub fn 提示(" in 生产读取,
        f"代码: {读取相对} 里有一份读来的提示",
        "读来的词表得能进提示词——"
        "先说给模型听，比写完了再报错省一趟",
    )

    # —— 用例真的在 ——
    用例路径 = root / "crates" / "vp-application" / "tests" / "engine_contract.rs"
    用例内容 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    for 名 in ("平台写出来的稿子合aid声明的词表", "aid改了词表平台跟着改"):
        rep.check(
            f"fn {名}()" in 用例内容,
            f"代码: 用例文件里有「{名}」这条用例",
            "规范里写的用例在代码里没有——文档说了不算",
        )
    rep.check(
        "terminology.json" in 用例内容,
        "代码: 用例真的跟 aid 的术语词表对拍",
        "用例里没有这一句，说明它跑的不是真 aid——"
        "拿替身冒充真引擎，缝断了也不会红",
    )


def check_repo_position_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """本仓在链上的位置只有一处：位置、地址、提交号说的是同一件事。

    依据 `docs/kernel.md` §1.5（本仓在链上的位置）与 §2.12.3（版本钉住）。

    **为什么要有这一组**：本仓与三个引擎仓的关系，有两半。
    一半是**位置**（本仓在母稿层，三个引擎仓在下游，缝只有文件与 CLI），
    这一半原来只活在引擎仓自己的 `REPOS.md` 里——**本仓这边没有一处**，
    于是「本仓在整条链上算什么」这件事，每个读本仓的人都要自己猜。
    另一半是**地址与提交号**：地址只存在于 `.github/workflows/ci.yml`，
    手册里只说「引擎不在安装包里，要另外装」，**没说到哪儿拿**——
    用户装不了，用户也不会知道是自己没找对地方。

    盯六件事：
    - **规范说了位置**：§2.12 写明本仓是母稿层、三个引擎仓在下游、
      缝只有文件与 CLI、跨仓零 import、引擎那一侧怎么说话（`REPOS.md`）、
      红只有一个方向。
    - **规范说了地址**：§2.12.3 的表里三个仓各一行，行里有地址与提交号。
    - **地址与提交号是一对**：换地址就是换了仓，只换一半，
      体检就拿旧号的版本去对新仓，核的是不相干的东西。
    - **代码里那一份与规范一致**：`services/engine.rs` 的 `核对过的仓`。
    - **体检报得出地址**：版本对不上时要把地址一起报——
      用户得知道去哪儿拿那一版，只给一个提交号没有用。
    - **流水线拉的就是那个地址**：`git clone` 的地址与 `git checkout`
      的号都按着同一张表。
    """
    print("\n[107] 本仓在链上的位置只有一处")

    kernel = files.get(KERNEL, "")
    引言 = section_body(kernel, "## 1.5 本仓在链上的位置", "## 1.6 ")
    rep.check(
        "## 1.5 本仓在链上的位置" in kernel,
        "规范: §1.5 写了「本仓在链上的位置」",
        "本仓与三个引擎仓是什么关系，得在领域 SSOT 里有一处——"
        "只在引擎仓的 REPOS.md 里有，本仓这边就没人知道",
    )
    for 片, 为什么 in (
        ("本仓是母稿层", "位置说不清，就不知道本仓管什么、引擎管什么"),
        ("`aik` 仓", "引擎那边也有一个母稿层（aik），本仓不用它——"
         "不说清就有人拿引擎仓那张图当本仓的图"),
        ("跨仓零 import", "缝只有文件与 CLI 是「引擎变了本仓要红」的前提"),
        ("REPOS.md", "引擎那一侧怎么说话，有它自己的出处——本仓不复制那份图"),
        ("红只有一个方向", "本仓改了缝上的东西，引擎那边不会红——这一条得写明，"
         "否则会以为两边互相守着"),
    ):
        rep.check(
            片 in 引言,
            f"规范: §1.5 写了「{片}」",
            为什么,
        )
    for 仓 in ("aim", "aid", "aiv"):
        rep.check(
            仓 in 引言,
            f"规范: §1.5 的位置图里点了 {仓}",
            "位置图要三个引擎仓都在——漏一个就有人以为那个仓不是下游",
        )

    # —— 表：三个仓各一行，行里有地址与提交号 ——
    表 = section_body(kernel, "### 2.12.3 版本钉住", "### 2.12.4")
    rep.check(
        "地址与提交号是一对" in 表,
        "规范: §2.12.3 写了「地址与提交号是一对」",
        "换地址就是换了仓——只换一半，体检就核在不相干的东西上",
    )

    # —— 代码里那一份 ——
    服务相对 = "crates/vp-application/src/services/engine.rs"
    服务路径 = root / 服务相对
    if not 服务路径.exists():
        rep.check(False, f"代码: 存在 {服务相对}")
        return
    服务内容 = 服务路径.read_text(encoding="utf-8")
    钉住 = 取_钉住的仓(服务内容)
    rep.check(
        len(钉住) == 3,
        "代码: 钉住的正好是三个引擎仓",
        f"实际读到：{sorted(钉住)}",
    )
    for 仓, (地址, 号) in 钉住.items():
        rep.check(
            f"| {仓} | `{地址}` | `{号}` |" in 表,
            f"规范: §2.12.3 的表里 {仓} 的地址与号与代码一致",
            "规范与代码说的不是同一个地址，就有一处拉错了仓",
        )

    # —— 体检报得出地址 ——
    rep.check(
        "版本对不上的话(&本地, 期望, 地址)" in 服务内容,
        f"代码: {服务相对} 的体检把地址带进那句话",
        "版本对不上时要告诉用户去哪儿拿那一版——"
        "只给一个提交号，用户满世界找那个仓也不知道是哪一个",
    )

    # —— 流水线拉的就是那个地址 ——
    工作流路径 = root / ".github" / "workflows" / "ci.yml"
    if not 工作流路径.exists():
        rep.check(False, "CI: 有流水线定义文件", ".github/workflows/ci.yml 不在")
        return
    作业 = 取_ci_作业块(工作流路径.read_text(encoding="utf-8"), "engine-contract")
    rep.check(
        len(作业) > 0,
        "CI: 流水线里有「真引擎的跨仓契约」这个任务",
        "跨仓契约没人跑，引擎变了本仓不会红",
    )
    for 仓, (地址, 号) in 钉住.items():
        rep.check(
            f"git clone --quiet {地址} {仓}" in 作业,
            f"CI: 流水线克隆的是钉住的那个地址（{仓}）",
            "拉的不是产品核对过的那个仓，契约就核在别的仓上",
        )
        rep.check(
            f"git -C {仓} checkout --quiet {号}" in 作业,
            f"CI: 流水线拉的是钉住的那一版（{仓}）",
            "拉的不是产品核对过的那一版，契约就核在别的版本上",
        )

    # —— 手册告诉用户去哪儿拿 ——
    手册路径 = root / "docs" / "user-guide.md"
    手册 = 手册路径.read_text(encoding="utf-8") if 手册路径.exists() else ""
    手册引擎 = section_body(手册, "## 2.5 配三个仓的路径", "## 2.6 ")
    rep.check(
        len(手册引擎) > 0,
        "文档: 用户手册有一节讲怎么配三个仓的路径",
        "手册里没有这一节，用户装引擎就没人指路",
    )
    for 仓, (地址, _) in 钉住.items():
        rep.check(
            地址 in 手册引擎,
            f"文档: 用户手册写了 {仓} 的地址",
            "手册说「引擎不在安装包里，要另外装」却不说到哪儿拿——"
            "用户装不了，只会以为自己没找对地方",
        )


def check_repo_root_layout_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """根目录只留入口文档：其余文档归到 `docs/` 下。

    依据 `AGENTS.md` §2（权威文档：读错顺序会白干）与 `README.md` 的文档优先级表。

    **为什么要有这一组**：根目录是别人打开仓库第一眼看到的地方。
    规范、架构稿、裁定记录混在根目录里，读的人得自己分辨哪份是 SSOT、
    哪份是历史稿——分错了就照着过期的那份干活。
    **根目录只留三个入口**：`README.md`（这是什么）、`AGENTS.md` 与
    `CLAUDE.md`（怎么干活）；其余文档一律在 `docs/` 下。

    **为什么旧稿要删而不是留**：留着就得靠横幅提醒别人别看它，
    而横幅是软的——有人不看。删了就没有这个坑。

    盯五件事：
    - **根目录的文档只有那三个**：多一份就有人不知道该读哪份。
    - **根目录没有散落的图片**：视觉稿跟着 `docs/ui.md` 走。
    - **SSOT 在 `docs/` 下**：两份领域规范与那份产品约束都在。
    - **守卫自己的清单指向真文件**：常量写错路径，守卫就在读空气。
    - **入口文档指向新位置**：`README.md` 与 `AGENTS.md` 的文档表
      说的是新路径，不是搬走前的旧路径。
    """
    print("\n[108] 根目录只留入口文档")

    # —— 根目录的文档只有那三个 ——
    入口文档 = {"README.md", "AGENTS.md", "CLAUDE.md"}
    根文档 = sorted(p.name for p in root.glob("*.md"))
    rep.check(
        set(根文档) == 入口文档,
        "根目录: 只留 README.md、AGENTS.md、CLAUDE.md 三个入口",
        f"根目录现在有：{根文档}",
    )
    for 多余 in set(根文档) - 入口文档:
        rep.check(
            False,
            f"根目录: 没有 {多余}",
            "文档归到 docs/ 下——根目录只留入口，"
            "否则读的人得自己分辨哪份是 SSOT、哪份是旧稿",
        )

    # —— 根目录没有散落的图片 ——
    根图片 = sorted(p.name for p in root.glob("*.png")) + sorted(
        p.name for p in root.glob("*.jpg")
    )
    rep.check(
        not 根图片,
        "根目录: 没有散落的图片",
        f"根目录现在有：{根图片}——视觉稿跟着 docs/ui.md 走",
    )

    # —— SSOT 在 docs/ 下 ——
    for 相对, 为什么 in (
        (KERNEL, "领域 SSOT"),
        (UI, "界面 SSOT"),
        (SINGLE, "产品约束"),
    ):
        rep.check(
            (root / 相对).exists(),
            f"docs/ 下有 {相对}（{为什么}）",
            "搬家之后文件得在新地方——旧的路径读不到",
        )
    # **裁定记录归过程记录区**：docs/ 只描述最新设计，
    # 裁定与理由是过程记录，住 docs/superpowers/specs/。
    rep.check(
        (root / ALIGN).exists(),
        f"裁定记录在过程记录区（{ALIGN}）",
        "docs/ 只留最新设计；裁定记录搬走了就得在新地方——"
        "旧的 docs/design-alignment-v1.0.md 路径不该再回来",
    )
    for 旧 in ("kernel.md", "ui.md", "v-people-architecture-v1.0.md", "image.png"):
        rep.check(
            not (root / 旧).exists(),
            f"根目录: 没有 {旧}",
            "旧稿要么搬到 docs/ 下，要么删掉——"
            "留在根目录就有人照着过期的那份干活",
        )

    # —— 守卫自己的清单指向真文件 ——
    # （ALIGN 不在本循环里：它已归过程记录区，不在 docs/ 直下，见上。）
    for 名, 相对 in (("KERNEL", KERNEL), ("UI", UI), ("SINGLE", SINGLE)):
        rep.check(
            相对.startswith("docs/"),
            f"守卫: {名} 指向 docs/ 下的路径",
            f"{名} 现在指向 {相对}——搬家之后路径要跟着改",
        )
        rep.check(
            (root / 相对).exists(),
            f"守卫: {名} 指的那个文件真的在",
            f"{名} 指向 {相对}，但那个文件不在——守卫在读空气",
        )

    # —— 入口文档指向新位置 ——
    readme = files.get(README, "")
    agents = (root / "AGENTS.md")
    agents_text = agents.read_text(encoding="utf-8") if agents.exists() else ""
    for 名, 文本 in ((README, readme), ("AGENTS.md", agents_text)):
        for 相对 in (KERNEL, UI, SINGLE):
            rep.check(
                相对 in 文本,
                f"文档: {名} 的文档表指向 {相对}",
                "入口文档说的是搬走前的旧路径——"
                "按它找文件的人会扑空",
            )

    # —— 搬家之后，文档里的相对链接还得指得到 ——
    #
    # **为什么盯这一条**：搬家改的是**相对路径**。文档从根目录挪到
    # `docs/` 下，同一个 `](kernel.md)` 指向的东西就变了——
    # 链接不会自己跟着挪，点过去是 404。
    #
    # **为什么按所在目录解析**：链接目标是相对于**写它的那份文件**的，
    # 不是相对于仓库根。判据若按根算，`docs/kernel.md` 里的
    # `](superpowers/specs/…)` 会被算成 `docs/docs/…`，
    # 一条好链接被判成断的。
    链接式 = re.compile(r"\]\(([^)]*)\)")
    断链 = []
    for p in sorted(root.glob("*.md")) + sorted(root.glob("docs/**/*.md")):
        try:
            文本 = p.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        所在 = p.parent.relative_to(root).as_posix()
        for m in 链接式.finditer(文本):
            目标 = m.group(1)
            if not 目标 or 目标.startswith(("http://", "https://", "mailto:", "#")):
                continue
            路径 = 目标.split("#")[0]
            if not 路径:
                continue
            解析 = posixpath.normpath(posixpath.join(所在, 路径))
            if not (root / 解析).exists():
                断链.append(f"{p.relative_to(root).as_posix()}: {目标}")
    rep.check(
        not 断链,
        "文档: 相对链接都指得到",
        f"{断链[:5]}——搬家改了相对路径，链接不会自己跟着挪，"
        "点过去是 404",
    )


def check_single_roadmap_contract(files: dict[str, str], rep: Report) -> None:
    """实施路线只有一处：阶段表在 kernel §13，别的文档不复述。

    **为什么要有这一组**：P0–P6 的阶段表曾经同时活在三处——
    `docs/kernel.md` §13、`docs/v-people-single-machine-architecture-v1.2.md` §12
    与 `docs/ui.md` §10。三份说法各自漂移，读的人得自己挑一份信；
    而文档之间一旦有分歧，通常没人去核，任选一份照着干。

    盯三件事：
    - **kernel 有一份**：§13 的阶段表在，P0 到 P6 七段都在。
    - **别的文档没有第二份**：v1.2 与 ui.md 里不再有阶段小节。
    - **被并掉的章节名不许复活**：旧稿抄回来时通常连标题一起抄。
    """
    print("\n[109] 实施路线只有一处")

    kernel = files.get(KERNEL, "")
    single = files.get(SINGLE, "")
    ui = files.get(UI, "")

    阶段节 = section_body(kernel, "# 13. 实施路线", "# 14. ")
    rep.check(
        len(阶段节) > 0,
        "规范: docs/kernel.md 有「实施路线」一节",
        "实施顺序得有唯一出处，否则三份说法各说各的",
    )
    for 序 in range(7):
        rep.check(
            f"## 13.{序 + 1} P{序}：" in 阶段节,
            f"规范: 阶段表里有 P{序} 那一节",
            "阶段表缺一段，说明实施顺序说不全",
        )

    for 文档名, 文本 in (("v1.2", single), ("ui", ui)):
        小节 = re.findall(r"^### P[0-6]：", 文本, re.M)
        rep.check(
            not 小节,
            f"文档: {文档名} 里没有第二份阶段表",
            f"命中 {小节[:3]}——阶段表只在 kernel §13",
        )
        for 旧名 in ("分阶段实施与验收", "MVP 页面实现优先级", "最终设计基线"):
            rep.check(
                旧名 not in 文本,
                f"文档: {文档名} 里没有「{旧名}」这一节",
                "旧稿的标题又回来了——说明有人把并掉的那份抄了回来",
            )


def check_no_milestone_ledger_contract(files: dict[str, str], rep: Report) -> None:
    """README 按能力域组织，不按里程碑记账。

    **为什么要有这一组**：README 曾经一节挂一个里程碑
    （`## 人格（P1 已实现）`），开头还挂一份 P0–P6 的清单。
    读的人要问的是「这个软件能干什么」，却被迫先读一份进度流水账；
    而里程碑一改，全节标题都得跟着改，架构本身一点没变。

    盯三件事：
    - **标题里不许挂里程碑**：那是最明显的一处「按进度编排」。
    - **开头不许挂阶段清单**：`- P0：…` 那一串。
    - **状态得有一张表**：删掉里程碑清单，状态不能跟着丢——
      换成一张按能力域的状态表，说清哪个能力域做到哪儿了。
    """
    print("\n[110] README 不按里程碑记账")

    readme = files.get(README, "")

    里程碑标题 = re.findall(r"^##\s+.+（P\d", readme, re.M)
    rep.check(
        not 里程碑标题,
        "README: 标题里不挂里程碑",
        f"命中 {里程碑标题[:3]}——节标题该说这一节讲什么，不说进度",
    )
    阶段清单 = re.findall(r"^- P\d+：", readme, re.M)
    rep.check(
        not 阶段清单,
        "README: 开头没有阶段清单",
        f"命中 {阶段清单[:3]}——README 是架构说明，不是进度流水账",
    )
    for 域 in (
        "人格",
        "知识与记忆",
        "对话、创作与任务",
        "人格成长闭环",
        "多模态表达",
        "能力接线",
    ):
        rep.check(
            f"## {域}" in readme,
            f"README: 有「{域}」一节",
            "README 按能力域组织，六个能力域都得有",
        )
        行 = 状态行(readme, 域)
        rep.check(
            行 is not None and "已实现" in 行,
            f"README: 状态表里「{域}」标成已实现",
            "状态表是删掉里程碑清单之后状态的去处，不能缺",
        )


def check_cross_reference_budget_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """跨文档的章节引用有上限：每份文档自己把话说完。

    **为什么要有这一组**：文档之间互相指来指去，最后没有一份能独立读完——
    读的人得在几份文档之间来回跳，才拼得出一个结论。
    规则一旦这么定，每加一个 `见 docs/xxx.md §y.z` 都要重新想一遍：
    这句话非得指出去，还是本节自己说清更好？

    **上限是硬数字**：超了就是又多了一处要跳的地方。
    要放宽，先想清楚是不是文档结构本身出了问题——
    放宽得同时改这里的数字与本段说明，让人看得见。

    **裁定记录不在表里**：那份文档记的就是「当时谁怎么说」，
    指着旧稿的章节是它的职责，不是它的毛病。
    """
    print("\n[111] 跨文档章节引用有上限")

    上限 = {
        "README.md": 1,
        "AGENTS.md": 12,
        "docs/kernel.md": 6,
        "docs/ui.md": 20,
        "docs/v-people-single-machine-architecture-v1.2.md": 8,
        "docs/contributing.md": 7,
        "docs/user-guide.md": 2,
        "docs/ci.md": 6,
        "docs/ui-debugging-guide.md": 10,
    }
    引用式 = re.compile(
        r"(kernel\.md|ui\.md|v-people-single-machine-architecture-v1\.2\.md"
        r"|2026-11-27-设计对齐与canonical定义V1\.0\.md|ui-debugging-guide\.md|user-guide\.md"
        r"|contributing\.md|ci\.md)`?\s*§"
    )
    for 相对, 顶 in 上限.items():
        路径 = root / 相对
        if not 路径.exists():
            rep.check(False, f"文档: {相对} 在")
            continue
        次数 = len(引用式.findall(路径.read_text(encoding="utf-8")))
        rep.check(
            次数 <= 顶,
            f"文档: {相对} 的跨文档章节引用不超过 {顶} 处",
            f"实际 {次数} 处——多出来的都是要读者跳过去的地方",
        )


def check_kernel_runtime_alignment_contract(root: Path, files: dict[str, str], rep: Report) -> None:
    """kernel.md 有两处曾经与实现对不上，这里把它们钉住。

    依据 `docs/kernel.md` §2.1.1（版本元数据）与 §2.7.1（知识处理流程）。

    盯两件事：

    - **变更说明有没有落处**：规范曾说 `ChangeDescription` 由 `persona_releases`
      承载，实现里 `PersonaRelease` 一直没有这个字段——照着规范写代码的人会
      去找一个不存在的列。字段哪天真加上了，这条会红，逼着把规范改回去。
    - **知识入库的顺序**：实现是「候选态入库 → 核验 → 建索引」，规范却写成
      「索引构建 → 知识入库」且没有核验。顺序反了，读的人会以为索引里可能
      留着没过核验的内容。
    """
    print("\n[112] kernel.md 与运行时对得上（变更说明、入库顺序）")
    kernel = files.get(KERNEL, "")

    版本元数据 = section_body(kernel, "**关于版本元数据：**", "**四类资产独立版本化：**")
    rep.check(bool(版本元数据), "规范: docs/kernel.md 有「关于版本元数据」一段")

    发布版本 = root / "crates" / "vp-domain" / "src" / "persona" / "release.rs"
    有变更说明字段 = False
    if 发布版本.exists():
        内容 = 发布版本.read_text(encoding="utf-8")
        匹配 = re.search(r"pub struct PersonaRelease \{(.*?)\n\}", 内容, re.S)
        rep.check(bool(匹配), "代码: 找得到 PersonaRelease 结构")
        有变更说明字段 = bool(匹配) and "change_description" in 匹配.group(1)
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/persona/release.rs")

    if 有变更说明字段:
        rep.check(
            "`ChangeDescription` **不属于第五类资产**，由 `persona_releases` 承载" in 版本元数据,
            "规范: 字段已实现，kernel.md 要写明它由 persona_releases 承载",
        )
    else:
        rep.check(
            "ChangeDescription" in 版本元数据 and "没有落处" in 版本元数据,
            "规范: kernel.md 写明变更说明目前没有落处",
            "实现里没有这个字段，规范不能再说它由 persona_releases 承载",
        )
        rep.check(
            "`ChangeDescription` **不属于第五类资产**" not in 版本元数据,
            "规范: 不再声称变更说明由 persona_releases 承载",
        )

    流程 = section_body(kernel, "### 2.7.1 知识处理流程", "### 2.7.2")
    入库 = 流程.find("知识入库")
    核验 = 流程.find("核验")
    索引 = 流程.find("索引构建")
    rep.check(
        入库 != -1 and 核验 != -1 and 索引 != -1,
        "规范: §2.7.1 的流程里有入库、核验、建索引三步",
    )
    rep.check(
        0 <= 入库 < 核验 < 索引,
        "规范: §2.7.1 的顺序是入库 → 核验 → 建索引",
        f"实际位置 {入库}/{核验}/{索引}——顺序反了，索引里就可能留着没核验的内容",
    )

    运行时 = root / "crates" / "vp-knowledge-runtime" / "src" / "runtime.rs"
    if 运行时.exists():
        内容 = 运行时.read_text(encoding="utf-8")
        码入库 = 内容.find("self.repo.save_item(&item)?;")
        码核验 = 内容.find("item.transition_to(KnowledgeLifecycle::Validating)?;")
        码索引 = 内容.find("self.search.rebuild_index(&request.person_id)?;")
        rep.check(
            0 <= 码入库 < 码核验 < 码索引,
            "代码: 导入是候选态入库 → 核验 → 建索引",
            f"实际位置 {码入库}/{码核验}/{码索引}——规范写的是这个顺序，代码也得是",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-knowledge-runtime/src/runtime.rs")



def check_artifact_registration_contract(root: Path, files: dict, rep: Report) -> None:
    """产物登记不留假成功：核过才登记，登记时记来源步骤、父产物与实际引擎版本。

    依据 `docs/kernel.md` §6.1 D 组与 §7.5.1。

    **为什么要有这一组**：原来登记产物是「通道报一个路径，平台照着存」——
    路径是通道说的，文件在不在没人核；aiv 的产物路径还是平台按引擎的规则
    文件自己拼的。引擎说「成了」，平台就记一条指向空处的产物，
    界面上那件作品点开是空的。规范写了「核不过这一步就算失败」，
    就得有判据盯着实现别退回去。
    """
    print("\n[113] 产物登记不留假成功（核验、来源步骤、父产物、引擎版本）")
    kernel = files.get(KERNEL, "")

    登记节 = section_body(kernel, "### 7.5.1 登记产物之前要核", "## 7.6 ")
    rep.check(bool(登记节), "规范: docs/kernel.md 有 §7.5.1 登记产物之前要核")
    rep.check(
        "通道说「成了」只是它自己说" in 登记节 and "核不过这一步就算失败" in 登记节,
        "规范: §7.5.1 写明通道说成了不算数、核不过这一步就失败",
    )
    rep.check(
        "| 路径 |" in 登记节 and "| 文件 |" in 登记节 and "| 摘要与大小 |" in 登记节,
        "规范: §7.5.1 列了要核的三样（路径、文件、摘要与大小）",
    )
    rep.check(
        "目录也要有摘要" in 登记节 and "按路径排序" in 登记节,
        "规范: §7.5.1 写明目录怎么算摘要、为什么要排序",
    )

    表清单 = section_body(kernel, "### D. 任务与表达", "### E. 治理和反馈")
    for 字段 in ("source_step_id", "parent_artifact_id", "engine_id", "engine_version"):
        rep.check(
            字段 in 表清单,
            f"规范: §6.1 D 组写了 {字段}",
            "产物与溯源的字段块在 §6.1 D 组，少一个就没人知道这列是干什么的",
        )

    迁移 = root / "migrations" / "011_artifact_lineage.sql"
    if 迁移.exists():
        迁移内容 = 迁移.read_text(encoding="utf-8")
        for 列 in (
            "ALTER TABLE artifacts ADD COLUMN source_step_id",
            "ALTER TABLE artifacts ADD COLUMN parent_artifact_id",
            "ALTER TABLE provenance ADD COLUMN engine_id",
            "ALTER TABLE provenance ADD COLUMN engine_version",
        ):
            rep.check(列 in 迁移内容, f"迁移: 011 加了 {列.split()[-1]} 列")
        rep.check(
            "CREATE TABLE" not in 迁移内容.upper(),
            "迁移: 011 只加列不加表",
        )
    else:
        rep.check(False, "代码: 存在 migrations/011_artifact_lineage.sql")

    迁移器 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    if 迁移器.exists():
        rep.check(
            "011_artifact_lineage.sql" in 迁移器.read_text(encoding="utf-8"),
            "代码: 迁移清单里登记了 011",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/sqlite/migrate.rs")

    领域 = root / "crates" / "vp-domain" / "src" / "artifact" / "mod.rs"
    if 领域.exists():
        内容 = 领域.read_text(encoding="utf-8")
        产物结构 = re.search(r"pub struct Artifact \{(.*?)\n\}", 内容, re.S)
        溯源结构 = re.search(r"pub struct Provenance \{(.*?)\n\}", 内容, re.S)
        rep.check(
            bool(产物结构)
            and "source_step_id" in 产物结构.group(1)
            and "parent_artifact_id" in 产物结构.group(1),
            "代码: Artifact 有来源步骤与父产物两个字段",
        )
        rep.check(
            bool(溯源结构)
            and "engine_id" in 溯源结构.group(1)
            and "engine_version" in 溯源结构.group(1),
            "代码: Provenance 有引擎与引擎版本两个字段",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/artifact/mod.rs")

    仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "artifact.rs"
    if 仓储.exists():
        内容 = 仓储.read_text(encoding="utf-8")
        rep.check(
            "source_step_id" in 内容 and "parent_artifact_id" in 内容,
            "代码: 产物仓储读写带着来源步骤与父产物",
        )
        rep.check(
            "engine_id" in 内容 and "engine_version" in 内容,
            "代码: 溯源仓储读写带着引擎与引擎版本",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/artifact.rs")

    编排 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 编排.exists():
        内容 = 编排.read_text(encoding="utf-8")
        # **单步执行挪进了自由函数 跑一步**（并行分支的每步线程各调它），
        # 顺序判的是文件里的先后：核在前、登记在后。
        核 = 内容.find("核产物(步序, 步, &结果.output, 作品目录)")
        登 = 内容.find("登记产物(")
        rep.check(
            0 <= 核 < 登,
            "代码: 跑一步里先核产物再登记",
            f"实际位置 核={核} 登={登}——先登记后核，核不过也已经记进库了",
        )
        rep.check(
            "产物.record_digest(&清单.sha256, 清单.大小)" in 内容,
            "代码: 登记时把平台自己算的摘要写进产物",
        )
        rep.check(
            "产物.source_step_id = Some(步骤标识.to_string())" in 内容
            and "产物.parent_artifact_id = 父产物.map(str::to_string)" in 内容,
            "代码: 登记时记来源步骤与父产物",
        )
        rep.check(
            "engine_id: 清单.引擎" in 内容 and "engine_version: 清单.引擎版本" in 内容,
            "代码: 溯源记的是通道报的实际引擎版本",
        )
        摘要函数 = section_body(内容, "fn 产物摘要(", "/// 把目录里的文件逐个收进清单。")
        rep.check(
            "std::fs::metadata" in 摘要函数 and "这一步不算成功" in 摘要函数,
            "代码: 产物摘要先核文件在不在，不在就报错",
        )
        rep.check(
            "条目.sort()" in 摘要函数,
            "代码: 目录摘要按相对路径排序后再算",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")

    for 相对, 仓 in (
        ("crates/vp-application/src/services/channels/aid.rs", "aid"),
        ("crates/vp-application/src/services/channels/aiv.rs", "aiv"),
    ):
        通道 = root / 相对
        if not 通道.exists():
            rep.check(False, f"代码: 存在 {相对}")
            continue
        内容 = 通道.read_text(encoding="utf-8")
        rep.check(
            f'"引擎": "{仓}"' in 内容
            and '"引擎版本": 读提交号(&self.引擎.' in 内容,
            f"代码: {仓} 通道报出实际跑的引擎与提交号",
        )


def check_context_freeze_contract(root: Path, files: dict, rep: Report) -> None:
    """执行上下文冻结：启动时写一次，之后不许悄悄改写。

    依据 `docs/kernel.md` §7.3.1。

    **为什么要有这一组**：以前 `save_context` 是整份 upsert——恢复执行时
    人格可能已经发了新版、模型可能已经换了，再写一次就把快照覆盖成
    「最后那次跑的时候环境是什么样」，「这条任务是在什么条件下启动的」
    就答不上来了。规范现在写死了「库里没有才写 / 同内容幂等 / 内容不同拒绝 /
    改写要理由」，判据盯的就是实现别退回整份覆盖。

    **还要盯住「冻结了什么」**：引擎提交与身份包摘要要真的写进去；
    读不出提交号的仓宁可不记，也不许编一个假提交号。
    """
    print("\n[114] 执行上下文冻结（写一次、内容不同拒绝、改写要理由）")
    kernel = files.get(KERNEL, "")

    冻结节 = section_body(kernel, "### 7.3.1 快照只写一次", "## 7.4 ")
    rep.check(bool(冻结节), "规范: docs/kernel.md 有 §7.3.1 快照只写一次")
    for 短语 in (
        "库里没有才写",
        "同一份内容再写一遍是幂等的",
        "内容不同就拒绝",
        "读不出提交号的仓不记",
        "文件不在就留空",
        "重跑不改快照",
    ):
        rep.check(短语 in 冻结节, f"规范: §7.3.1 写了「{短语}」")
    快照节 = section_body(kernel, "## 7.3 执行上下文快照", "### 7.3.1 ")
    for 字段 in ("engine_commits", "identity_bundle_digest", "rewrite_reason"):
        rep.check(字段 in 快照节, f"规范: §7.3 的快照结构写了 {字段}")

    # —— 迁移：只加列，不加表 ——
    迁移 = root / "migrations" / "012_context_freeze.sql"
    if 迁移.exists():
        迁移内容 = 迁移.read_text(encoding="utf-8")
        for 列 in ("engine_commits", "identity_bundle_digest", "rewrite_reason"):
            rep.check(
                f"ALTER TABLE task_contexts ADD COLUMN {列}" in 迁移内容,
                f"迁移: 012 给 task_contexts 加了 {列} 列",
            )
        rep.check(
            "CREATE TABLE" not in 迁移内容.upper(),
            "迁移: 012 只加列不加表",
        )
    else:
        rep.check(False, "代码: 存在 migrations/012_context_freeze.sql")

    迁移器 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    if 迁移器.exists():
        rep.check(
            "012_context_freeze.sql" in 迁移器.read_text(encoding="utf-8"),
            "代码: 迁移清单里登记了 012",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/sqlite/migrate.rs")

    # —— 领域：快照带三样新内容，内容比较不把「来历」算进去 ——
    领域 = root / "crates" / "vp-domain" / "src" / "task" / "context.rs"
    if 领域.exists():
        内容 = 领域.read_text(encoding="utf-8")
        rep.check("pub struct EngineCommitRef" in 内容, "代码: 领域定义 EngineCommitRef")
        快照结构 = re.search(r"pub struct TaskContextSnapshot \{(.*?)\n\}", 内容, re.S)
        rep.check(
            bool(快照结构)
            and all(
                字段 in 快照结构.group(1)
                for 字段 in ("engine_commits", "identity_bundle_digest", "rewrite_reason")
            ),
            "代码: TaskContextSnapshot 带着引擎提交、身份包摘要与改写理由",
        )
        rep.check(
            "EmptyEngineCommit" in 内容 and "EmptyIdentityBundleDigest" in 内容,
            "代码: 空引擎提交与空身份包摘要会被拒绝",
        )
        内容相同 = 取函数块(内容, "pub fn 内容相同(")
        rep.check(
            bool(内容相同)
            and "engine_commits" in 内容相同
            and "identity_bundle_digest" in 内容相同
            and "self.created_at" not in 内容相同
            and "self.rewrite_reason" not in 内容相同,
            "代码: 内容相同比冻结内容，不比时刻与改写理由",
        )
        rep.check(
            "fn 内容相同不比时刻与改写理由" in 内容
            and "fn 身份包摘要不许是空字符串" in 内容,
            "测试: 领域用例钉住幂等口径与空摘要",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/context.rs")

    # —— 端口：写一次是默认行为，底层写入与显式改写分成两道口 ——
    端口 = root / "crates" / "vp-domain" / "src" / "ports.rs"
    if 端口.exists():
        内容 = 端口.read_text(encoding="utf-8")
        保存 = 取函数块(内容, "fn save_context(")
        rep.check(
            bool(保存)
            and "load_context(&snapshot.task_id)" in 保存
            and "旧.内容相同(snapshot)" in 保存
            and "已经冻结" in 保存,
            "代码: save_context 先问库里有没有，内容不同就拒绝",
        )
        rep.check(
            "fn 写入上下文" in 内容 and "fn 改写上下文" in 内容,
            "代码: 底层写入与显式改写分成两道口",
        )
        改写 = 取函数块(内容, "fn 改写上下文(")
        rep.check(
            bool(改写)
            and "理由.trim()" in 改写
            and "还没有冻结" in 改写
            and "rewrite_reason = Some" in 改写,
            "代码: 改写口要理由、先冻结过、理由跟着快照存",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/ports.rs")

    # —— 存储：三列真的读写，自持连接仓储把写入转给 SQLite 仓储 ——
    仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "task.rs"
    if 仓储.exists():
        内容 = 仓储.read_text(encoding="utf-8")
        写入 = 取函数块(内容, "fn 写入上下文(")
        rep.check(
            bool(写入)
            and all(
                字段 in 写入
                for 字段 in ("engine_commits", "identity_bundle_digest", "rewrite_reason")
            ),
            "代码: 上下文仓储写入三样新内容",
        )
        读取 = 取函数块(内容, "fn load_context(")
        rep.check(
            bool(读取)
            and all(
                字段 in 读取
                for 字段 in ("engine_commits", "identity_bundle_digest", "rewrite_reason")
            ),
            "代码: 上下文仓储读出三样新内容",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/task.rs")

    自持 = root / "crates" / "vp-storage" / "src" / "repository" / "owned.rs"
    if 自持.exists():
        内容 = 自持.read_text(encoding="utf-8")
        rep.check(
            "fn 写入上下文(&self, snapshot: &TaskContextSnapshot)" in 内容
            and "SqliteTaskRepository::new(&self.conn).写入上下文(snapshot)" in 内容,
            "代码: 自持连接仓储把底层写入转给 SQLite 仓储",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/owned.rs")

    # —— 编排：新建与重跑都在启动时冻，已有就什么都不做 ——
    编排 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 编排.exists():
        内容 = 编排.read_text(encoding="utf-8")
        rep.check(
            代码出现次数(内容, "self.冻快照(") >= 2,
            "代码: 新建与重跑两条路都在启动时冻快照",
            "漏掉重跑那条，重跑就会按新环境跑、却仍挂着旧快照",
        )
        冻 = 取函数块(内容, "fn 冻快照(")
        rep.check(
            bool(冻)
            and "load_context(任务标识)?.is_some()" in 冻
            and "save_context(&snapshot)" in 冻,
            "代码: 冻快照库里已有就什么都不做，没有才写",
        )
        rep.check(
            bool(冻)
            and "冻知识快照(person_id)" in 冻
            and "冻引擎提交(&self.引擎)" in 冻
            and "身份契约版本(&self.作品目录)" in 冻,
            "代码: 冻快照记知识快照、引擎提交与身份包摘要",
        )
        冻知识 = 取函数块(内容, "fn 冻知识快照(")
        rep.check(
            bool(冻知识)
            and "list_items(person_id" in 冻知识
            and "save_snapshot(&快照)" in 冻知识,
            "代码: 知识快照是启动那一刻知识库里的条目，真的落库",
        )
        冻引擎 = 取函数块(内容, "fn 冻引擎提交(")
        rep.check(
            bool(冻引擎)
            and "读提交号(目录)" in 冻引擎
            and "filter_map" in 冻引擎,
            "代码: 读不出提交号的引擎仓不记，不编假提交号",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")

    # —— 智能体运行时：恢复出来的任务按快照里的人格版本跑 ——
    运行时 = root / "crates" / "vp-agent-runtime" / "src" / "runtime.rs"
    if 运行时.exists():
        执行 = 取函数块(运行时.read_text(encoding="utf-8"), "pub fn execute_existing(")
        rep.check(
            bool(执行)
            and "load_context(&request.task_id)" in 执行
            and "旧.persona_release_id" in 执行
            and "save_context(&snapshot)" in 执行,
            "代码: 恢复任务沿用库里的快照与它记的人格版本",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-agent-runtime/src/runtime.rs")

    # —— 用例：这几条口径都有测试钉着 ——
    仓储测试 = root / "crates" / "vp-storage" / "tests" / "task_repository.rs"
    if 仓储测试.exists():
        内容 = 仓储测试.read_text(encoding="utf-8")
        for 名字 in (
            "同一份内容再写一遍什么都不改",
            "内容不同不许悄悄改写",
            "显式改写要写理由并把理由存下来",
            "没冻结过不许走改写口",
            "引擎提交与身份包摘要能原样往返",
        ):
            rep.check(f"fn {名字}(" in 内容, f"测试: 仓储用例有「{名字}」")
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/tests/task_repository.rs")

    编排测试 = root / "crates" / "vp-application" / "tests" / "creation_flow.rs"
    if 编排测试.exists():
        内容 = 编排测试.read_text(encoding="utf-8")
        for 名字 in ("跑三步会冻结执行上下文", "引擎提交读得出来就记上", "重跑不改快照"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 创作编排用例有「{名字}」")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/tests/creation_flow.rs")

    智能体测试 = root / "crates" / "vp-agent-runtime" / "tests" / "agent_runtime.rs"
    if 智能体测试.exists():
        rep.check(
            "fn 恢复出来的任务沿用冻结的快照("
            in 智能体测试.read_text(encoding="utf-8"),
            "测试: 智能体运行时用例有「恢复出来的任务沿用冻结的快照」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-agent-runtime/tests/agent_runtime.rs")


def check_side_effect_contract(root: Path, files: dict, rep: Report) -> None:
    """外部副作用：批准在动作发出之前就用掉，结果未知不许报成失败。

    依据 `docs/kernel.md` §2.9.1 批准那一节与 §2.9 执行器那一节。

    **为什么要有这一组**：批准是一次性的，原来的实现是「执行成功才把
    批准用掉」。那在超时、进程被杀、回信没收到这些「结果未知」的情况下
    会把批准留着，恢复扫描一重试就悄悄又发一遍。规范现在写死了「先标
    用掉，再执行」「标不掉就不发」，判据盯的就是实现别退回成功才用掉。

    还要盯住 `wechat.draft`：它是**目前唯一有副作用的通道**（写进草稿
    箱就是对外写），规范里那句「现在的通道没有需要确认的」要改过来——
    不改，读规范的人会以为确认闸白做了。
    """
    print("\n[115] 外部副作用：批准在动作发出前就用掉，结果未知不许报失败")
    kernel = files.get(KERNEL, "")

    # —— 规范：批准的一次性要说清「先标用掉再执行」——
    批准节 = section_body(kernel, "**批准是一次性的**", "**注册表里停用的工具")
    rep.check(bool(批准节), "规范: docs/kernel.md 有批准是一次性的那一节")
    for 短语 in ("失败不等于没发出去", "先标用掉，再执行", "结果未知"):
        rep.check(短语 in 批准节, f"规范: 批准那节写了「{短语}」")

    # —— 规范：副作用通道只有 wechat.draft，不是「没有需要确认的」——
    执行器节 = section_body(kernel, "## 2.9 难题九：权限与治理模型", "## 2.10")
    rep.check(bool(执行器节), "规范: docs/kernel.md 有 §2.9 权限与治理模型")
    rep.check(
        "wechat.draft" in 执行器节 and "确认闸的实现已经在了" in 执行器节,
        "规范: §2.9.1 点名 wechat.draft 是当前唯一要确认的通道",
    )
    rep.check(
        "现在的通道没有需要确认的" not in 执行器节,
        "规范: §2.9.1 不再说「现在的通道没有需要确认的」",
    )

    # —— 界面规范：结果不确定得说清「先看草稿箱」——
    界面 = files.get("docs/ui.md", "")
    rep.check(
        "这次发布结果不确定" in 界面 and "先看草稿箱" in 界面,
        "规范: docs/ui.md 写了结果不确定时「先看草稿箱，别直接重发」",
    )

    # —— 执行器：批准在动作发出之前就用掉 ——
    执行器 = root / "crates" / "vp-application" / "src" / "services" / "executor.rs"
    if 执行器.exists():
        内容 = 执行器.read_text(encoding="utf-8")
        调度 = 取函数块(内容, "fn invoke(")
        用掉 = 调度.find("consume_approval(") if 调度 else -1
        执行 = 调度.find("执行(input)") if 调度 else -1
        rep.check(
            bool(调度) and 0 <= 用掉 < 执行,
            "代码: 执行器先把批准用掉，再调通道执行",
        )
        rep.check(
            bool(调度) and "self.过时限闸()?" in 调度 and 用掉 > 调度.find("self.过时限闸()?"),
            "代码: 用掉批准在时限闸之后",
        )
        rep.check(
            bool(调度)
            and "consume_approval(&标识, chrono::Utc::now()).is_err()" in 调度,
            "代码: 用不掉批准就整笔失败，不放行",
        )
        rep.check(
            "ApprovalUnconsumable { name: String }" in 内容,
            "代码: 有「批准没能标成已用」这个错误类型",
        )
        确认 = 取函数块(内容, "fn 过确认闸(")
        rep.check(
            bool(确认)
            and "let Some(仓储) = self.批准仓储 else" in 确认
            and 确认.count("ApprovalUnconsumable") >= 2,
            "代码: 指不出是哪条批准就不发（缺仓储或查不到都拦）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/executor.rs")

    # —— 微信通道：建草稿这笔失败报「未知」，不报失败 ——
    微信 = root / "crates" / "vp-executor-runtime" / "src" / "wechat.rs"
    if 微信.exists():
        内容 = 微信.read_text(encoding="utf-8")
        建 = 取函数块(内容, "fn 建草稿(")
        rep.check(
            bool(建) and "draft/add" in 建,
            "代码: 微信通道只走 draft/add，不碰会被 WAF 拦的 draft/update",
        )
        执行 = 取函数块(内容, "fn 执行(&self, 输入: &str)")
        rep.check(
            bool(执行) and "取令牌与建草稿两笔分开记" in 执行 and '"status": "unknown"' in 执行,
            "代码: 建草稿这笔失败报「未知」，不报「失败」",
        )
        rep.check(
            bool(执行) and "取令牌" in 执行 and 执行.find("取令牌") < 执行.find("建草稿(&文章"),
            "代码: 取令牌这笔失败才是真的失败（草稿一笔都没动）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-executor-runtime/src/wechat.rs")

    # —— 命令层：未知结果要翻成人话，别把 JSON 甩给界面 ——
    命令 = root / "crates" / "vp-application" / "src" / "commands" / "executor.rs"
    if 命令.exists():
        内容 = 命令.read_text(encoding="utf-8")
        rep.check(
            "pub fn 发布结果文案(" in 内容
            and "先去公众号后台的草稿箱看看有没有这一篇" in 内容,
            "代码: 未知的发布结果翻译成「先看草稿箱，别直接重发」",
        )
        rep.check(
            "Ok(发布结果文案(&结果.output))" in 内容,
            "代码: 发布命令的返回值都过一遍发布结果文案",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/executor.rs")

    微信测试 = root / "crates" / "vp-executor-runtime" / "tests" / "wechat_draft.rs"
    if 微信测试.exists():
        rep.check(
            "fn 草稿这笔失败要报未知不报失败("
            in 微信测试.read_text(encoding="utf-8"),
            "测试: 微信通道用例有「草稿这笔失败要报未知不报失败」",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-executor-runtime/tests/wechat_draft.rs")

    # —— 用例：这两条口径都有测试钉着 ——
    闸测试 = root / "crates" / "vp-application" / "tests" / "executor_gates.rs"
    if 闸测试.exists():
        内容 = 闸测试.read_text(encoding="utf-8")
        for 名字 in (
            "通道执行失败也已经把批准用掉了",
            "结果未知不报失败批准也照样用掉了",
            "需确认却没有批准仓储就不发",
            "发布结果未知要说清先看草稿箱",
            "发布结果成功原样给",
        ):
            rep.check(f"fn {名字}(" in 内容, f"测试: 执行器用例有「{名字}」")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/tests/executor_gates.rs")


def check_external_submission_contract(root: Path, files: dict, rep: Report) -> None:
    """对外提交：幂等键记「尝试过」，恢复遇它不自动重发。

    依据 `docs/kernel.md` §2.6.3 的 `external_unknown` 与 §2.9.1
    「对外提交的幂等键」那一段。

    **为什么要有这一组**：普通幂等键的意思是「重跑无害」，恢复遇到
    带键的「执行中」步骤会自动重试。对外提交要是也这么办，进程死在
    半路的那一笔就会被恢复悄悄再发一遍——失败不等于没发出去，微信的
    草稿又没有去重键，同一篇就是两篇。规范把「外部提交」这个标记
    编码进键的前缀里，判据盯的就是三件事：执行器真的会打这个前缀、
    恢复决策认出前缀就不许自动重试、键的形状只有一处定义。
    """
    print("\n[116] 对外提交：幂等键记「尝试过」，恢复遇它不自动重发")
    kernel = files.get(KERNEL, "")

    # —— 规范：恢复决策表有第五行，且写清「不重发、先核实」——
    恢复规范 = section_body(kernel, "### 2.6.3 任务恢复", "## 2.7 ")
    rep.check(
        bool(恢复规范) and "五选一" in 恢复规范,
        "规范: docs/kernel.md §2.6.3 说恢复是五选一",
    )
    for 短语 in ("external_unknown", "对外提交的幂等键不是重跑的通行证", "这次提交尝试过"):
        rep.check(短语 in 恢复规范, f"规范: §2.6.3 写了「{短语}」")

    # —— 规范：§2.9.1 写了键的形状与为什么不能当通行证 ——
    执行器节 = section_body(kernel, "## 2.9 难题九：权限与治理模型", "## 2.10")
    for 短语 in ("外部提交:{通道名}:{内容摘要}", "外面的系统未必去重", "没有副作用的通道不给这种键"):
        rep.check(短语 in 执行器节, f"规范: §2.9.1 写了「{短语}」")

    # —— 界面规范：对外提交的恢复决策要说「先去核实」 ——
    界面 = files.get("docs/ui.md", "")
    rep.check(
        "对外提交结果不确定" in 界面 and "先去核实" in 界面,
        "规范: docs/ui.md 的待恢复任务写了对外提交「结果不确定，先去核实」",
    )

    # —— 领域：键的前缀与「是不是对外提交」只有一处定义 ——
    步骤 = root / "crates" / "vp-domain" / "src" / "task" / "step.rs"
    if 步骤.exists():
        内容 = 步骤.read_text(encoding="utf-8")
        rep.check(
            'pub const 外部提交键前缀: &str = "外部提交:";' in 内容,
            "代码: 键的前缀在领域层只有一处定义",
            "前缀散在两处，生成方与消费方各写一份迟早漂移",
        )
        造键 = 取函数块(内容, "pub fn 外部提交键(")
        rep.check(
            bool(造键) and "外部提交键前缀" in 造键,
            "代码: 对外提交的键由一个函数造，执行器不自己拼",
        )
        判定 = 取函数块(内容, "pub fn 是对外提交(")
        rep.check(
            bool(判定) and "starts_with(外部提交键前缀)" in 判定,
            "代码: 「是不是对外提交」看键的前缀（恢复时没有注册表可查）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/step.rs")

    # —— 恢复决策：对外提交先于普通幂等键判，且不许落进 Retry ——
    恢复 = root / "crates" / "vp-task-runtime" / "src" / "recovery.rs"
    if 恢复.exists():
        内容 = 恢复.read_text(encoding="utf-8")
        决策 = 取函数块(内容, "pub fn decide_recovery(")
        rep.check(
            bool(决策) and "是对外提交()" in 决策,
            "代码: 恢复决策认键的前缀，不看工具名",
        )
        # **并行分支下决策不再是一个 match**：看全部当前行、按安全优先。
        # 顺序判的是「谁先出现」——对外提交的结果未知必须排在
        # 普通幂等键与 Retry 之前，带「外部提交」键的步骤先判键
        # 就落进 Retry 被重发了。
        对外 = 决策.find("是对外提交()")
        没键 = 决策.find("!行.has_idempotency_key()")
        重试 = 决策.find("RecoveryDecision::Retry {")
        rep.check(
            bool(决策) and 0 <= 对外 < 没键 and 对外 < 重试,
            "代码: 执行中分支里对外提交的判断在普通幂等键之前"
            "（不然带键就先落进 Retry 了）",
        )
        rep.check(
            bool(决策) and "ExternalUnknown" in 决策,
            "代码: 执行中的对外提交落 ExternalUnknown，不自动重发",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-task-runtime/src/recovery.rs")

    # —— 执行器：有副作用的通道给键，没副作用的不给 ——
    执行器 = root / "crates" / "vp-application" / "src" / "services" / "executor.rs"
    if 执行器.exists():
        内容 = 执行器.read_text(encoding="utf-8")
        键 = 取函数块(内容, "fn idempotency_key(")
        rep.check(
            bool(键) and "需人工确认()" in 键 and "TaskStep::外部提交键(" in 键,
            "代码: 执行器给有副作用的通道打「外部提交」键，键由领域层造",
        )
        rep.check(
            bool(键) and "return None;" in 键,
            "代码: 没有副作用的通道不给键",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/executor.rs")

    # —— 工作流与命令：结果未知机器不动任务，前端词汇对上 ——
    工作流 = root / "crates" / "vp-application" / "src" / "workflows" / "recovery.rs"
    if 工作流.exists():
        内容 = 工作流.read_text(encoding="utf-8")
        rep.check(
            "RecoveryDecision::ExternalUnknown { reason, .. }" in 内容
            and "needs_human: true" in 内容,
            "代码: 恢复工作流对结果未知不动任务（needs_human）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/workflows/recovery.rs")

    命令 = root / "crates" / "vp-application" / "src" / "commands" / "task.rs"
    if 命令.exists():
        内容 = 命令.read_text(encoding="utf-8")
        rep.check(
            '"external_unknown"' in 内容,
            "代码: 恢复命令把结果未知翻成 external_unknown（前端按名字分派）",
        )
        rep.check(
            "RecoveryAction::ExternalUnknown {" in 内容,
            "代码: 前端动作里也有结果未知这一支",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/task.rs")

    契约 = root / "apps" / "desktop" / "contract" / "task.json"
    if 契约.exists():
        rep.check(
            '"external_unknown"' in 契约.read_text(encoding="utf-8"),
            "契约: contract/task.json 的 recoveryActions 有 external_unknown",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/contract/task.json")

    前端 = root / "apps" / "desktop" / "src" / "services" / "task.ts"
    if 前端.exists():
        内容 = 前端.read_text(encoding="utf-8")
        rep.check(
            内容.count("'external_unknown'") >= 2,
            "前端: RecoveryAction 与 RecoveryResult 都认 external_unknown",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/services/task.ts")

    界面页 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 界面页.exists():
        rep.check(
            "对外提交结果不确定" in 界面页.read_text(encoding="utf-8"),
            "前端: 待恢复任务把结果未知说成「先去核实」",
        )
    else:
        rep.check(False, "代码: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")

    # —— 用例钉着两条口径 ——
    恢复测试 = root / "crates" / "vp-task-runtime" / "tests" / "task_recovery.rs"
    if 恢复测试.exists():
        内容 = 恢复测试.read_text(encoding="utf-8")
        for 名字 in ("执行中的对外提交步骤不自动重发", "对外提交的步骤失败了仍然可以重试"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 恢复用例有「{名字}」")
    else:
        rep.check(False, "代码: 存在 crates/vp-task-runtime/tests/task_recovery.rs")

    闸测试 = root / "crates" / "vp-application" / "tests" / "executor_gates.rs"
    if 闸测试.exists():
        内容 = 闸测试.read_text(encoding="utf-8")
        for 名字 in ("对外提交的通道带外部提交键", "只读通道不带幂等键"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 执行器用例有「{名字}」")
    else:
        rep.check(False, "代码: 存在 crates/vp-application/tests/executor_gates.rs")


def check_rerun_attempt_contract(root: Path, files: dict, rep: Report) -> None:
    """重跑语义：一次执行一次尝试、输入换过了后面的结果就不算了、产物不许被静默覆盖。

    依据 `docs/kernel.md` §2.6.2（尝试号与已失效）、§2.6.3（恢复只认
    没失效的行）、§6.1 D 组（`task_steps.attempt` 与 `artifacts.version`）
    与 §7.5.2（产物不许被静默覆盖）。

    **为什么要有这一组**：重跑最容易出的事是**旧账当新账**——
    输入换过了，后面的结果却还摆在那儿；旧产物的路径被改写成新内容，
    记录与文件说的不是同一件事。这三样都不报错，只是悄悄说假话：
    用户看到「已完成」，其实那一版已经不算数了。

    判据盯三头：
    - **规范**：把四条口径写下来（尝试号、已失效、只认没失效的行、
      产物不许被静默覆盖）。
    - **数据**：迁移加了哪两列（`task_steps.attempt` / `artifacts.version`），
      加的是列不是表。
    - **代码**：领域层有第六个状态与尝试号、存储层拒绝静默覆盖、
      应用层作废后继行并归档旧产物、恢复只看没失效的行、前端词汇对得上。
    """
    print("\n[117] 重跑语义（尝试号、已失效、产物不许被静默覆盖）")
    kernel = files.get(KERNEL, "")
    界面 = files.get("docs/ui.md", "")

    # —— 规范：§2.6.2 把重跑的四条口径写清楚 ——
    执行规范 = section_body(kernel, "### 2.6.2 任务执行要求", "### 2.6.3 ")
    for 短语 in ("一次执行一次尝试", "attempt", "invalidated", "只认没失效的行"):
        rep.check(短语 in 执行规范, f"规范: §2.6.2 写了「{短语}」")
    rep.check(
        "已失效" in 执行规范 and "输入换过了" in 执行规范,
        "规范: §2.6.2 写明输入换过了后面的结果就不算了",
    )

    # —— 规范：§2.6.3 说恢复只认没失效的行 ——
    恢复规范 = section_body(kernel, "### 2.6.3 任务恢复", "## 2.7 ")
    rep.check(
        "已失效的行不算做过" in 恢复规范 and "needs_human" in 恢复规范,
        "规范: §2.6.3 说已失效的行不算做过、要人工处理",
    )

    # —— 规范：§6.1 D 组记着两列，§7.5.2 说产物不许被静默覆盖 ——
    数据组 = section_body(kernel, "### D. 任务与表达", "### E. ")
    rep.check(
        "version" in 数据组 and "attempt" in 数据组,
        "规范: §6.1 D 组写了 artifacts.version 与 task_steps.attempt",
    )
    rep.check(
        "### 7.5.2 产物不许被静默覆盖" in kernel,
        "规范: docs/kernel.md 有 §7.5.2 产物不许被静默覆盖",
    )
    溯源节 = section_body(kernel, "### 7.5.2 产物不许被静默覆盖", "## 7.6 ")
    for 短语 in ("versions", "归档", "第几次尝试"):
        rep.check(短语 in 溯源节, f"规范: §7.5.2 写了「{短语}」")

    # —— 界面规范：步骤状态有第六态，标签一一对应 ——
    rep.check(
        "| `invalidated` | 已失效 |" in 界面,
        "规范: docs/ui.md §3.4 的步骤状态表有 invalidated → 已失效",
    )

    # —— 领域：第六个状态与尝试号 ——
    步骤 = root / "crates" / "vp-domain" / "src" / "task" / "step.rs"
    if 步骤.exists():
        内容 = 步骤.read_text(encoding="utf-8")
        rep.check(
            "Invalidated" in 内容 and '"invalidated"' in 内容,
            "代码: 步骤状态有已失效这一态（枚举与 as_str 都在）",
        )
        rep.check(
            "pub attempt: i64" in 内容,
            "代码: 步骤行带尝试号",
        )
        判定 = 取函数块(内容, "pub fn 是当前事实(")
        rep.check(
            bool(判定) and "Invalidated" in 判定,
            "代码: 「是不是当前事实」看有没有失效",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/step.rs")

    # —— 数据：迁移只加列，不加表 ——
    迁移 = root / "migrations" / "013_rerun_attempt.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        rep.check(
            "ALTER TABLE task_steps ADD COLUMN attempt" in 内容,
            "数据: 迁移给 task_steps 加了 attempt 列",
        )
        rep.check(
            "ALTER TABLE artifacts ADD COLUMN version" in 内容,
            "数据: 迁移给 artifacts 加了 version 列",
        )
        rep.check(
            "CREATE TABLE" not in 内容.upper(),
            "数据: 迁移只加列，不加表",
            "加表要另走一次评审（`docs/kernel.md` §6.1 的表数是数着的）",
        )
    else:
        rep.check(False, "数据: 存在 migrations/013_rerun_attempt.sql")

    迁移登记 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    if 迁移登记.exists():
        rep.check(
            "013_rerun_attempt.sql" in 迁移登记.read_text(encoding="utf-8"),
            "数据: 迁移登记了 013 这一版",
        )
    else:
        rep.check(False, "数据: 存在 crates/vp-storage/src/sqlite/migrate.rs")

    # —— 存储：同一个标识、内容不一样 → 拒绝 ——
    产物仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "artifact.rs"
    if 产物仓储.exists():
        内容 = 产物仓储.read_text(encoding="utf-8")
        保存 = 取函数块(内容, "fn save_artifact(")
        rep.check(
            bool(保存) and "产物冲突" in 保存,
            "代码: 产物登记遇到不一样的摘要会拒绝（不静默覆盖）",
        )
        rep.check(
            "version" in 内容,
            "代码: 产物表读写都带着 version 列",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/artifact.rs")

    # —— 应用层：作废后继行、归档旧产物 ——
    创作 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 创作.exists():
        内容 = 创作.read_text(encoding="utf-8")
        失效 = 取函数块(内容, "fn 失效后继行(")
        rep.check(
            bool(失效) and "invalidate()" in 失效,
            "代码: 重跑把后继做完的行标成已失效",
        )
        归档 = 取函数块(内容, "fn 归档旧版产物(")
        rep.check(
            bool(归档) and "归档产物文件" in 归档,
            "代码: 重跑先把旧产物归档（文件被改写前先挪走）",
        )
        rep.check(
            "set_attempt(" in 内容,
            "代码: 新建的步骤行带尝试号",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")

    布局 = root / "crates" / "vp-application" / "src" / "services" / "layout.rs"
    if 布局.exists():
        rep.check(
            "pub fn 版本目录(" in 布局.read_text(encoding="utf-8"),
            "代码: 版本目录由布局那一处算（别处不许自己拼）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/layout.rs")

    # —— 恢复：只认没失效的行 ——
    恢复 = root / "crates" / "vp-task-runtime" / "src" / "recovery.rs"
    if 恢复.exists():
        内容 = 恢复.read_text(encoding="utf-8")
        决策 = 取函数块(内容, "pub fn decide_recovery(")
        rep.check(
            bool(决策) and "是当前事实()" in 决策,
            "代码: 恢复决策只看没失效的行",
        )
        rep.check(
            bool(决策) and "StepStatus::Invalidated" in 决策,
            "代码: 恢复决策认已失效这一态",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-task-runtime/src/recovery.rs")

    # —— 前端：词汇与标签对得上 ——
    前端模型 = root / "apps" / "desktop" / "src" / "services" / "model.ts"
    if 前端模型.exists():
        内容 = 前端模型.read_text(encoding="utf-8")
        rep.check(
            "'invalidated'" in 内容,
            "前端: 步骤状态类型里有 invalidated",
        )
        rep.check(
            "invalidated: '已失效'" in 内容,
            "前端: 已失效的标签是「已失效」",
        )
        rep.check(
            "attempt: number" in 内容,
            "前端: 步骤行带尝试号",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/model.ts")

    前端任务 = root / "apps" / "desktop" / "src" / "services" / "task.ts"
    if 前端任务.exists():
        内容 = 前端任务.read_text(encoding="utf-8")
        rep.check(
            "export function 分步骤(" in 内容,
            "前端: 同名的步骤行按尝试号取最新（重跑追加行）",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/task.ts")

    # —— 用例钉着这几条口径 ——
    应用测试 = root / "crates" / "vp-application" / "tests" / "creation_flow.rs"
    if 应用测试.exists():
        内容 = 应用测试.read_text(encoding="utf-8")
        for 名字 in (
            "重跑之后后继步骤做完的那行标成已失效",
            "重跑出来的行尝试号加一",
            "重跑会把旧产物归档到版本目录",
        ):
            rep.check(f"fn {名字}(" in 内容, f"测试: 创作流用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-application/tests/creation_flow.rs")

    存储测试 = root / "crates" / "vp-storage" / "tests" / "artifact_repository.rs"
    if 存储测试.exists():
        内容 = 存储测试.read_text(encoding="utf-8")
        for 名字 in ("产物不许被静默覆盖", "同一件产物登记两次放行", "产物位置挪了也算同一件"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 产物仓储用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-storage/tests/artifact_repository.rs")

    恢复测试 = root / "crates" / "vp-task-runtime" / "tests" / "task_recovery.rs"
    if 恢复测试.exists():
        内容 = 恢复测试.read_text(encoding="utf-8")
        for 名字 in ("已失效的步骤要人工处理", "失效的行不参与恢复判断"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 恢复用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-task-runtime/tests/task_recovery.rs")


def check_plan_dependency_contract(root: Path, files: dict, rep: Report) -> None:
    """计划与依赖：步骤依赖是显式的、计划有版本与摘要、输入摘要冻进快照。

    依据 `docs/kernel.md` §2.6.2（依赖是显式的、计划有版本也有摘要）、
    §6.1 D 组（`task_steps.depends_on`）与 §7.3（快照冻住计划与输入）。

    **为什么要有这一组**：「排在后面」与「依赖前面」是两件事。
    拿位置当依赖，重跑一步就会作废不该作废的那几步——
    用户的稿子凭空变成「不算数」，而且没人说得清为什么。
    计划也要有版本与摘要：任务得说清自己跑的是哪一版计划，
    否则「这些步骤从哪来」只能靠猜。

    判据盯三头：
    - **规范**：§2.6.2 的三条口径（依赖显式、传递闭包、计划版本与摘要）。
    - **数据**：迁移加了哪四列（`task_steps.depends_on` 与
      `task_contexts.plan_version` / `plan_digest` / `input_digest`），
      加的是列不是表。
    - **代码**：领域层有依赖表与后继闭包、存储层读写那几列、
      应用层按依赖作废后继并冻住计划与输入、前端词汇对得上。
    """
    print("\n[118] 计划与依赖（依赖显式、计划有版本、输入摘要）")
    kernel = files.get(KERNEL, "")
    界面 = files.get("docs/ui.md", "")

    # —— 规范：§2.6.2 三条口径 ——
    执行规范 = section_body(kernel, "### 2.6.2 任务执行要求", "### 2.6.3 ")
    for 短语 in ("依赖是显式的", "传递闭包", "plan_version", "plan_digest"):
        rep.check(短语 in 执行规范, f"规范: §2.6.2 写了「{短语}」")
    rep.check(
        "排在后面" in 执行规范 and "不等于" in 执行规范,
        "规范: §2.6.2 说清了排在后面不等于依赖前面",
    )
    # **重跑范围也按依赖图算**：只说作废按依赖算，不够——
    # 重跑哪些步骤同样不能拿位置当依赖。
    rep.check(
        "重跑哪些步骤也按依赖图算" in 执行规范,
        "规范: §2.6.2 写了重跑哪些步骤也按依赖图算",
    )
    rep.check(
        "上游不重跑" in 执行规范,
        "规范: §2.6.2 说清了上游不重跑",
    )

    # —— 规范：§7.3 的快照字段表里有计划与输入 ——
    快照节 = section_body(kernel, "## 7.3 执行上下文快照", "### 7.3.1 ")
    for 列 in ("plan_version", "plan_digest", "input_digest"):
        rep.check(列 in 快照节, f"规范: §7.3 的快照字段表有 {列}")

    # —— 规范：§6.1 D 组记着依赖这一列 ——
    数据组 = section_body(kernel, "### D. 任务与表达", "### E. ")
    rep.check(
        "depends_on" in 数据组,
        "规范: §6.1 D 组写了 task_steps.depends_on",
    )

    # —— 界面规范：依赖与计划版本都要显示 ——
    rep.check(
        "标出依赖" in 界面,
        "规范: docs/ui.md 说了界面上要标出依赖",
    )
    for 短语 in ("计划版本", "计划摘要", "输入摘要"):
        rep.check(
            短语 in 界面,
            f"规范: docs/ui.md 说了界面上要显示{短语}",
        )

    # —— 领域：步骤行带依赖；依赖与摘要的算法住 plan.rs ——
    # **算法从 step.rs 挪进了 plan.rs**（计划是值对象，依赖与摘要跟着它走）；
    # step.rs 只留步骤行自己的字段。判据跟着算法走，别盯错文件。
    步骤 = root / "crates" / "vp-domain" / "src" / "task" / "step.rs"
    if 步骤.exists():
        内容 = 步骤.read_text(encoding="utf-8")
        rep.check(
            "pub depends_on: Vec<String>" in 内容,
            "代码: 步骤行带依赖",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/step.rs")

    计划模块 = root / "crates" / "vp-domain" / "src" / "task" / "plan.rs"
    if 计划模块.exists():
        内容 = 计划模块.read_text(encoding="utf-8")
        rep.check(
            "pub type 依赖表" in 内容 and "pub fn 后继闭包(" in 内容,
            "代码: 领域层有依赖表与后继闭包（依赖的算法只有一处）",
        )
        闭包 = 取函数块(内容, "pub fn 后继闭包(")
        rep.check(
            bool(闭包) and "上游" in 闭包,
            "代码: 后继闭包按上游往下走",
        )
        # **上游闭包也要在领域层**：上游是「输入来自谁」，
        # 方向跟后继相反——自己算一份，两边会对不上。
        rep.check(
            "pub fn 上游闭包(" in 内容,
            "代码: 领域层有上游闭包（上游的算法只有一处）",
        )
        # **计划摘要的算法只有一处**：别处自己拼，两边算出的值不一样，
        # 任务再说不出自己跑的是哪一版计划。
        rep.check(
            "pub fn 计划摘要(" in 内容,
            "代码: 领域层有计划摘要（摘要的算法只有一处）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/plan.rs")

    上下文 = root / "crates" / "vp-domain" / "src" / "task" / "context.rs"
    if 上下文.exists():
        内容 = 上下文.read_text(encoding="utf-8")
        for 字段 in ("pub plan_version: i64", "pub plan_digest: String", "pub input_digest: String"):
            rep.check(字段 in 内容, f"代码: 执行上下文有 {字段}")
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/context.rs")

    # —— 数据：迁移只加列，不加表 ——
    迁移 = root / "migrations" / "014_plan_dependencies.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        for 语句 in (
            "ALTER TABLE task_steps ADD COLUMN depends_on",
            "ALTER TABLE task_contexts ADD COLUMN plan_version",
            "ALTER TABLE task_contexts ADD COLUMN plan_digest",
            "ALTER TABLE task_contexts ADD COLUMN input_digest",
        ):
            rep.check(语句 in 内容, f"数据: 迁移有「{语句}」")
        rep.check(
            "CREATE TABLE" not in 内容.upper(),
            "数据: 迁移只加列，不加表",
            "加表要另走一次评审（`docs/kernel.md` §6.1 的表数是数着的）",
        )
        rep.check(
            "只加列，不加表" in 内容,
            "数据: 迁移写明只加列不加表",
        )
    else:
        rep.check(False, "数据: 存在 migrations/014_plan_dependencies.sql")

    迁移登记 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    if 迁移登记.exists():
        rep.check(
            "014_plan_dependencies.sql" in 迁移登记.read_text(encoding="utf-8"),
            "数据: 迁移登记了 014 这一版",
        )
    else:
        rep.check(False, "数据: 存在 crates/vp-storage/src/sqlite/migrate.rs")

    # —— 存储：读写那几列 ——
    任务仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "task.rs"
    if 任务仓储.exists():
        内容 = 任务仓储.read_text(encoding="utf-8")
        保存行 = 取函数块(内容, "fn save_step(")
        rep.check(
            bool(保存行) and "step.depends_on" in 保存行,
            "代码: 步骤行写入依赖",
        )
        读行 = 取函数块(内容, "fn list_steps(")
        rep.check(
            bool(读行) and "depends_on" in 读行,
            "代码: 步骤行读出依赖",
        )
        写上下文 = 取函数块(内容, "fn 写入上下文(")
        rep.check(
            bool(写上下文) and "plan_version" in 写上下文,
            "代码: 执行上下文写入计划版本与摘要",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/task.rs")

    # —— 应用层：按依赖作废后继、冻住计划与输入 ——
    创作 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 创作.exists():
        内容 = 创作.read_text(encoding="utf-8")
        失效 = 取函数块(内容, "fn 失效后继行(")
        rep.check(
            bool(失效) and "后继闭包(" in 失效,
            "代码: 重跑按依赖图算后继（不是按位置）",
        )
        rep.check(
            "set_depends_on(" in 内容,
            "代码: 新建的步骤行带依赖",
        )
        冻 = 取函数块(内容, "fn 冻快照(")
        rep.check(
            bool(冻) and "plan_version" in 冻 and "input_digest" in 冻,
            "代码: 快照冻住计划版本与输入摘要",
        )
        rep.check(
            bool(冻) and "文本摘要(&上下文.user_request)" in 冻,
            "代码: 输入摘要是算出来的，不是空字符串",
            "空摘要等于说「输入是空的」——那是句假话",
        )
        # **计划摘要由领域层一处算**：冻进快照的那串取自计划对象
        # （`计划::new` 构造时算好的），别处不许自己再拼一份。
        rep.check(
            bool(冻) and "plan_digest: 计划.digest" in 冻 and "fn 计划摘要(" not in 内容,
            "代码: 计划摘要由一处算（别处不许自己拼）",
        )
        # **重跑范围也按依赖图算**：跑的是这一步加上依赖它的那些步，
        # 上游不重跑——拿位置当依赖就会白跑一遍没变的步骤。
        重跑范围 = 取函数块(内容, "fn 要重跑的步骤(")
        rep.check(
            bool(重跑范围) and "后继闭包(" in 重跑范围,
            "代码: 重跑范围按依赖图算（不是按位置）",
        )
        重跑上游 = 取函数块(内容, "fn 要重跑步骤的上游(")
        rep.check(
            bool(重跑上游) and "上游闭包(" in 重跑上游,
            "代码: 重跑的上游按依赖图算（上游不重跑）",
        )
        rep.check(
            "三步[步序..]" not in 内容,
            "代码: 重跑不再按位置取步骤",
            "拿位置当依赖：排在后面但没依赖关系的步骤会跟着重跑，"
            "上游的产物也会被归档——白花一次钱",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")

    # —— 前端：词汇对得上 ——
    前端模型 = root / "apps" / "desktop" / "src" / "services" / "model.ts"
    if 前端模型.exists():
        内容 = 前端模型.read_text(encoding="utf-8")
        rep.check(
            "depends_on?: string[]" in 内容,
            "前端: 步骤行带依赖",
        )
        rep.check(
            "plan_version?: number" in 内容 and "input_digest?: string" in 内容,
            "前端: 执行上下文带计划版本与输入摘要",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/model.ts")

    前端任务 = root / "apps" / "desktop" / "src" / "services" / "task.ts"
    if 前端任务.exists():
        内容 = 前端任务.read_text(encoding="utf-8")
        rep.check(
            "export function 依赖说明(" in 内容,
            "前端: 依赖说明只有一处写（别处不许自己拼）",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/services/task.ts")

    # —— 界面：计划版本、计划摘要、输入摘要都要显示 ——
    工坊 = root / "apps" / "desktop" / "src" / "pages" / "studio" / "StudioPage.tsx"
    if 工坊.exists():
        内容 = 工坊.read_text(encoding="utf-8")
        for 短语 in ("计划版本：", "计划摘要：", "输入摘要："):
            rep.check(短语 in 内容, f"前端: 任务详情显示「{短语}」")
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/pages/studio/StudioPage.tsx")

    # —— 界面：重跑按钮要说清会波及到哪 ——
    # **按钮上只写「重跑这一步」是半句真话**：依赖它的那几步也跟着重跑，
    # 用户的稿子会「凭空不算数」——不说清楚就是界面上骗人。
    rep.check(
        "重跑这一步" in 界面 and "依赖它的那几步一起重跑" in 界面,
        "规范: docs/ui.md 说了重跑会连依赖它的步骤一起重跑",
    )
    创作流 = root / "apps" / "desktop" / "src" / "pages" / "main" / "CreationFlow.tsx"
    if 创作流.exists():
        内容 = 创作流.read_text(encoding="utf-8")
        rep.check(
            "重跑这一步，以及依赖它的那些步骤" in 内容,
            "前端: 重跑按钮写清会波及到哪",
        )
    else:
        rep.check(False, "前端: 存在 apps/desktop/src/pages/main/CreationFlow.tsx")

    # —— 用例钉着这几条口径 ——
    应用测试 = root / "crates" / "vp-application" / "tests" / "creation_flow.rs"
    if 应用测试.exists():
        内容 = 应用测试.read_text(encoding="utf-8")
        for 名字 in (
            "步骤行记着依赖",
            "快照记着计划版本与输入摘要",
            "重跑的范围是这一步加上依赖它的那些步",
        ):
            rep.check(f"fn {名字}(" in 内容, f"测试: 创作流用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-application/tests/creation_flow.rs")

    应用单元 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 应用单元.exists():
        内容 = 应用单元.read_text(encoding="utf-8")
        for 名字 in ("要重跑的是这一步加上依赖它的那些步", "上游不跟着重跑", "计划摘要钉住了"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 创作服务用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-application/src/services/creation.rs")

    存储测试 = root / "crates" / "vp-storage" / "tests" / "task_repository.rs"
    if 存储测试.exists():
        内容 = 存储测试.read_text(encoding="utf-8")
        for 名字 in ("步骤的依赖会被保存", "计划版本与输入摘要能原样往返"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 任务仓储用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-storage/tests/task_repository.rs")

    领域测试 = root / "crates" / "vp-domain" / "src" / "task" / "plan.rs"
    if 领域测试.exists():
        内容 = 领域测试.read_text(encoding="utf-8")
        for 名字 in (
            "后继闭包沿依赖一路走到底",
            "不在下游的步骤不算后继",
            "上游闭包往回走",
            "摘要认的是内容",
        ):
            rep.check(f"fn {名字}(" in 内容, f"测试: 领域用例有「{名字}」")
    else:
        rep.check(False, "测试: 存在 crates/vp-domain/src/task/plan.rs")


def check_plan_approval_contract(root: Path, files: dict, rep: Report) -> None:
    """计划先给人看，批准了才跑；批的是哪一版，改了就作废。

    依据 `docs/kernel.md` §2.6.4（计划先给人看，批准了才跑）。

    **为什么要有这一组**：计划是「跑之前给人看的那个东西」，任务是
    「已启动的执行对象」——两件事混在一处，审批就成了走过场：
    改了计划的旧批准还在，「批过了」三个字盖着的是另一份计划。

    判据盯四头：
    - **规范**：§2.6.4 的口径（计划与任务是两件事、批的是哪一版、
      旧批准作废、驳回是终态、审批记录是一个整体）。
    - **领域**：计划审批结构、核摘要当场重算（不信缓存）。
    - **数据**：`tasks.plan_approval` 一列（只加列不加表），仓储读写。
    - **应用**：计划闸（批准/驳回/核批准）、按产品策略自动批留痕、
      命令层三个入口；界面规范有小节、欠债清单登记着没接的部分。
    """
    print("\n[125] 计划审批（批准了才跑、批的是哪一版）")
    print("\n[126] 并行分支（调度按依赖图、互不依赖同时跑、恢复看全部分支）")
    kernel = files.get(KERNEL, "")
    界面 = files.get("docs/ui.md", "")

    # —— 规范：§2.6.4 的口径 ——
    审批规范 = section_body(kernel, "### 2.6.4 计划先给人看", "## 2.7 ")
    rep.check(bool(审批规范), "规范: docs/kernel.md 有 §2.6.4 计划审批那一节")
    for 短语 in (
        "计划与任务是两件事",
        "批的是哪一版",
        "旧批准作废",
        "驳回是终态",
        "产品策略",
        "tasks.plan_approval",
    ):
        rep.check(短语 in 审批规范, f"规范: §2.6.4 写了「{短语}」")
    # **没获准不是失败**：审批没过的任务停在「处理中」等人，
    # 落 failed 就把「没批」跟「跑砸了」混成一回事了。
    rep.check(
        "没获准不是失败" in 审批规范,
        "规范: §2.6.4 说清了没获准不是失败",
    )
    # **§7.3 不再把审批说成「还没冻结」**：审批记在任务上，不冻进快照。
    快照节 = section_body(kernel, "### 7.3.1 ", "## 7.4 ")
    rep.check(
        "审批结果不冻进快照" in 快照节,
        "规范: §7.3.1 说清了审批结果记在任务上，不冻进快照",
    )
    数据组 = section_body(kernel, "### D. 任务与表达", "### E. ")
    rep.check(
        "plan_approval" in 数据组,
        "规范: §6.1 D 组记着 tasks.plan_approval",
    )

    # —— 界面规范：计划预览与审批有小节，没接的部分登记欠债 ——
    rep.check(
        "计划先给人看" in 界面 and "批准 / 驳回" in 界面,
        "规范: docs/ui.md 有计划预览与批准 / 驳回的小节",
    )
    # **ui-debt 不在 files 字典里**（那里只装六份 SSOT），直接从盘上读。
    欠债清单路径 = root / "docs" / "ui-debt.md"
    欠债清单 = 欠债清单路径.read_text(encoding="utf-8") if 欠债清单路径.exists() else ""
    rep.check(
        "UI-D21" in 界面 and "UI-D21" in 欠债清单,
        "欠债: 计划审批的界面没接的部分登记在 ui-debt（UI-D21）",
        "规范承诺了、界面没有的，得在原处标「尚未实现」并登记——不静默",
    )

    # —— 领域：计划审批结构，核摘要当场重算 ——
    计划模块 = root / "crates" / "vp-domain" / "src" / "task" / "plan.rs"
    if 计划模块.exists():
        内容 = 计划模块.read_text(encoding="utf-8")
        rep.check(
            "pub struct 计划审批" in 内容 and "pub enum 审批决定" in 内容,
            "代码: 领域层有计划审批与决定",
        )
        对上 = 取函数块(内容, "pub fn 对得上(")
        rep.check(
            bool(对上) and "计划摘要(计划)" in 对上 and "计划.digest" not in 对上,
            "代码: 核批准当场重算摘要（不信缓存）",
            "拿缓存对缓存：改了对外标记的旧批准还能蒙混过关",
        )
        rep.check(
            "pub fn 要人点头(" in 内容,
            "代码: 要不要人点头口径只有一处",
        )
        状态 = root / "crates" / "vp-domain" / "src" / "task" / "status.rs"
        rep.check(
            状态.exists() and "pub plan_approval: Option<" in 状态.read_text(encoding="utf-8"),
            "代码: 任务带着审批记录",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-domain/src/task/plan.rs")

    # —— 数据：只加列，不加表；仓储读写 ——
    迁移 = root / "migrations" / "015_plan_approval.sql"
    if 迁移.exists():
        内容 = 迁移.read_text(encoding="utf-8")
        rep.check(
            "ALTER TABLE tasks ADD COLUMN plan_approval" in 内容,
            "数据: 迁移给 tasks 加 plan_approval 列",
        )
        rep.check(
            "CREATE TABLE" not in 内容.upper(),
            "数据: 迁移只加列，不加表",
            "加表要另走一次评审（`docs/kernel.md` §6.1 的表数是数着的）",
        )
    else:
        rep.check(False, "数据: 存在 migrations/015_plan_approval.sql")
    迁移登记 = root / "crates" / "vp-storage" / "src" / "sqlite" / "migrate.rs"
    rep.check(
        迁移登记.exists() and "015_plan_approval.sql" in 迁移登记.read_text(encoding="utf-8"),
        "数据: 迁移登记了 015 这一笔",
    )
    任务仓储 = root / "crates" / "vp-storage" / "src" / "repository" / "task.rs"
    if 任务仓储.exists():
        内容 = 任务仓储.read_text(encoding="utf-8")
        rep.check(
            "plan_approval" in 内容 and "from_json::<计划审批>" in 内容,
            "代码: 任务仓储读写审批记录",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-storage/src/repository/task.rs")

    # —— 应用：计划闸、按策略自动批留痕、命令层入口 ——
    计划闸 = root / "crates" / "vp-application" / "src" / "services" / "plan.rs"
    if 计划闸.exists():
        内容 = 计划闸.read_text(encoding="utf-8")
        for 函数 in ("pub fn 批准(", "pub fn 驳回(", "pub fn 核批准("):
            rep.check(函数 in 内容, f"代码: 计划闸有 {函数[:-1]}")
        驳回块 = 取函数块(内容, "pub fn 驳回(")
        rep.check(
            bool(驳回块) and "TaskStatus::Rejected" in 驳回块,
            "代码: 驳回把任务落 rejected（终态）",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/plan.rs")

    创作 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    if 创作.exists():
        内容 = 创作.read_text(encoding="utf-8")
        rep.check(
            "pub const 策略批准人" in 内容 and '"产品策略"' in 内容,
            "代码: 按策略自动批的留痕（批准人=产品策略）",
        )
        闸 = 取函数块(内容, "fn 过闸门(")
        rep.check(
            bool(闸) and "核批准" in 闸 and "要人点头" in 闸,
            "代码: 跑之前过计划闸，要人点头的没有自动批这条路",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/services/creation.rs")

    命令 = root / "crates" / "vp-application" / "src" / "commands" / "creation.rs"
    if 命令.exists():
        内容 = 命令.read_text(encoding="utf-8")
        for 函数 in ("pub fn 预览计划(", "pub fn 批准计划(", "pub fn 驳回计划("):
            rep.check(函数 in 内容, f"代码: 命令层有 {函数[:-1]}")
        rep.check(
            "needs_approval" in 内容,
            "前端词汇: 计划Dto 带要不要人点头",
        )
    else:
        rep.check(False, "代码: 存在 crates/vp-application/src/commands/creation.rs")

    # —— 用例钉着口径 ——
    领域测试 = root / "crates" / "vp-domain" / "src" / "task" / "plan.rs"
    if 领域测试.exists():
        内容 = 领域测试.read_text(encoding="utf-8")
        for 名字 in ("摘要变了旧的批准就对不上", "涨了版本旧的批准就对不上", "驳回的那笔不算批准"):
            rep.check(f"fn {名字}(" in 内容, f"测试: 领域用例有「{名字}」")
    服务测试 = root / "crates" / "vp-application" / "src" / "services" / "plan.rs"
    if 服务测试.exists():
        内容 = 服务测试.read_text(encoding="utf-8")
        rep.check(
            "fn 摘要前十二位不切坏汉字(" in 内容,
            "测试: 计划闸用例有「摘要前十二位不切坏汉字」",
        )


def check_parallel_branch_contract(root: Path, files: dict, rep: Report) -> None:
    """第 126 组判据：调度按依赖图，不按位置。

    **为什么要有这一组**：「没有依赖的两步可以并行」这句话先写进了规范
    （作废范围那段），可执行循环要是还按列表顺序跑，「可以并行」就只是
    作废范围的免责声明，不是执行的事实。判据钉住三件事：
    调度只认行上的依赖（就绪判定只有一处，在领域层）、互不依赖的步骤
    真的同时跑（每步线程各用自己那套仓储）、恢复决策看全部没做完的分支。

    注入的每个缺陷都是「只改一处」：把某一处改回旧的做法，
    守卫就该报红——不然这组判据守的是一个已经修好的东西。
    """
    kernel = files.get(KERNEL, "")
    界面 = files.get("docs/ui.md", "")

    # —— 规范：§2.6.2 的调度口径 ——
    rep.check(
        "调度按依赖图，不按位置" in kernel,
        "规范: §2.6.2 写了「调度按依赖图，不按位置」",
    )
    for 短语 in (
        "互不依赖的步骤**同时跑**",
        "它的上游闭包**的输出",
        "就绪判定与依赖验证的算法只有一处",
        "全部步骤到终态，任务才落 `completed`",
    ):
        rep.check(短语 in kernel, f"规范: §2.6.2 写了「{短语}」")
    # **恢复决策的多分支口径**：并行分支下「当前那一步」不止一个。
    rep.check(
        "并行分支下「当前那一步」不止一个" in kernel,
        "规范: §2.6.3 写了并行分支下的恢复决策看全部当前行",
    )
    rep.check(
        "取 seq 最小的" in kernel,
        "规范: §2.6.3 说清了多条可重试取 seq 最小的（结论不随扫描顺序漂）",
    )

    # —— 界面规范：待执行的含义是「上游没跑完」，不是「还没轮到」 ——
    rep.check(
        "| `pending` | 待执行 | 上游没跑完，还不能跑 |" in 界面,
        "界面: docs/ui.md 步骤状态的 pending 说的是上游，不是轮次",
        "并行调度下没有「轮到」——没跑是因为上游没齐，按轮次说就是撒谎",
    )
    rep.check(
        "还没轮到" not in 界面,
        "界面: docs/ui.md 不再说「还没轮到」",
    )

    # —— 领域：就绪判定与依赖验证，算法只有一处 ——
    计划模块 = root / "crates" / "vp-domain" / "src" / "task" / "plan.rs"
    领域 = 计划模块.read_text(encoding="utf-8") if 计划模块.exists() else ""
    rep.check(
        "pub fn 就绪步骤(" in 领域 and "pub fn 验证依赖(" in 领域,
        "代码: 领域层有 就绪步骤 与 验证依赖（调度与验证只有一处）",
        "调度器自己再数一遍位置，「可以并行」就名存实亡",
    )
    rep.check(
        "pub enum 依赖错误" in 领域 and "上游不在计划" in 领域 and "成环(String)" in 领域,
        "代码: 依赖写错的两种报法（上游不在、成环）",
    )
    rep.check(
        "fn 就绪步骤只看依赖不看位置(" in 领域 and "fn 依赖成环就报错(" in 领域,
        "代码: 领域层的用例钉着「只看依赖」与「成环报错」",
    )

    # —— 通道与仓储能进线程 ——
    通道文件 = root / "crates" / "vp-executor-runtime" / "src" / "channel.rs"
    通道 = 通道文件.read_text(encoding="utf-8") if 通道文件.exists() else ""
    rep.check(
        "pub trait 执行通道: Send + Sync" in 通道,
        "代码: 通道 trait 带 Send + Sync（每步线程各借一份）",
        "通道进不了线程，并行就只剩一个名字",
    )
    编排文件 = root / "crates" / "vp-application" / "src" / "services" / "creation.rs"
    编排 = 编排文件.read_text(encoding="utf-8") if 编排文件.exists() else ""
    rep.check(
        "pub trait 创作仓储组: Send" in 编排,
        "代码: 仓储组 trait 带 Send（每步线程搬一整套自己的仓储）",
    )
    rep.check(
        "pub 母稿: Arc<dyn 执行通道>" in 编排,
        "代码: 通道组是 Arc 不是 Box（一份声明几处共享）",
        "Box 借不进第二个线程：并行分支同用一条通道时就得抢所有权",
    )
    # 壳里的通道构造也得跟着 Arc——壳本机编不了，靠守卫盯着。
    壳文件 = root / "apps" / "desktop" / "src-tauri" / "src" / "creation.rs"
    壳 = 壳文件.read_text(encoding="utf-8") if 壳文件.exists() else ""
    rep.check(
        "Arc::new(写母稿通道::new(" in 壳 and "Arc::new(没装上的通道" in 壳,
        "代码: 桌面壳的通道构造用 Arc（与通道组的字段对上）",
    )

    # —— 调度器：只认行上的依赖，波次并发 ——
    调度 = 取函数块(编排, "fn 跑步骤段(")
    rep.check(bool(调度), "代码: 跑步骤段 在")
    if 调度:
        rep.check(
            "就绪步骤(&依赖" in 调度 and "上游闭包(&依赖, 就结名)" in 调度,
            "代码: 调度只认行上的依赖，输入按上游闭包取",
            "输入改回「前面所有输出拼一段」，互不相关的分支就在互相喂输出",
        )
        rep.check(
            "std::thread::scope" in 调度 and "(self.再造仓储)()" in 调度,
            "代码: 互不依赖的一波同时跑，每步线程各造一套仓储",
            "端口 trait 没有 Sync，主服务的仓储借不进线程",
        )
        rep.check(
            "的上游失败了" in 编排,
            "代码: 被挡住的步骤说清是谁挡的",
            "任务失败只说「有一步失败」的话，被挡住的分支就成了没头没脑的 pending",
        )
        rep.check(
            "fn 互不依赖的步骤同时跑(" in 编排
            and "fn 一步失败只挡依赖它的分支(" in 编排,
            "代码: 用例钉着「同时跑」与「失败只挡依赖」",
            "峰值计数就是判据：串行的 for 循环峰值只有 1",
        )

    # —— 恢复决策：看全部当前行，安全优先 ——
    恢复文件 = root / "crates" / "vp-task-runtime" / "src" / "recovery.rs"
    恢复文件测试 = root / "crates" / "vp-task-runtime" / "tests" / "task_recovery.rs"
    恢复 = 恢复文件.read_text(encoding="utf-8") if 恢复文件.exists() else ""
    决策 = 取函数块(恢复, "pub fn decide_recovery(")
    rep.check(bool(决策), "代码: decide_recovery 在")
    if 决策:
        对外键判 = 决策.find("是对外提交()")
        普通键判 = 决策.find("has_idempotency_key()")
        rep.check(
            0 <= 对外键判 < 普通键判,
            "代码: 恢复决策里对外提交先于普通幂等键判",
            "先判键的话，带「外部提交」键的步骤就落进 retry 被重发了",
        )
        # **逐个名字看失效**：只看一个锚行，别的分支失效了它也看不见。
        rep.check(
            "for 名 in 名字们" in 决策 and "行.status == StepStatus::Invalidated" in 决策,
            "代码: 只剩已失效的分支逐个名字看（不靠单个锚行）",
        )
    if 恢复文件测试.exists():
        测试 = 恢复文件测试.read_text(encoding="utf-8")
        rep.check(
            "fn 并行分支停在执行中没键的照样要人工处理(" in 测试
            and "fn 并行分支里对外提交的结果未知压过别的分支(" in 测试,
            "代码: 恢复的多分支用例钉着（旧判据只看锚行会漏）",
        )

    # —— 台账：增量 6 记着这两片 ——
    台账路径 = (
        root / "docs" / "superpowers" / "specs"
        / "2026-12-07-创作能力扩展-契约盘点.md"
    )
    台账 = 台账路径.read_text(encoding="utf-8") if 台账路径.exists() else ""
    rep.check(
        "**增量 6 已落地**" in 台账 and "DAG 的并行分支" in 台账,
        "台账: 契约盘点的增量 6 记着计划闸与并行分支",
    )


def check_irreversible_confirm_contract(root: Path, files: dict, rep: Report) -> None:
    """不可逆操作一律先确认，对话框说清对象与后果（docs/ui.md §5.1）。

    依据 `docs/ui.md` §5.1 与 `docs/ui-debt.md` 的维护规则（UI-B08 已还清）。

    盯三件事：
    - **规范说了要确认**：§5.1 写明不可逆操作先确认、对话框说清
      对象与后果——规范不说，读的人不知道删错能不能找回。
    - **四处不可逆操作都挂着确认对话框**：知识条目、用户工具、任务记录、
      备份恢复——挂载被摘掉一处，那个操作就回到「点一下直接执行」，
      误触即成事。
    - **用例钉住流程**：恢复备份的用例要走「先确认、取消不动、确认才恢复」
      ——没有用例，对话框被摘掉守卫照样绿。
    """
    print("\n[127] 不可逆操作先确认（对话框说清对象与后果）")
    界面 = files.get(UI, "")

    rep.check(
        "不可逆操作一律**先确认**" in 界面,
        "规范: ui.md §5.1 写明不可逆操作一律先确认",
        "规范不说清，读的人不知道删错能不能找回",
    )

    对话框相对 = "apps/desktop/src/components/common/ConfirmDialog.tsx"
    rep.check(
        (root / 对话框相对).exists(),
        f"代码: 存在 {对话框相对}",
        "确认对话框不在，规范说的确认就没有着落",
    )

    for 相对, 标签 in (
        ("apps/desktop/src/pages/knowledge/KnowledgePage.tsx", "知识条目删除"),
        ("apps/desktop/src/pages/settings/SettingsPage.tsx", "用户工具删除与备份恢复"),
        ("apps/desktop/src/pages/studio/StudioPage.tsx", "任务记录删除"),
    ):
        路径 = root / 相对
        内容 = 路径.read_text(encoding="utf-8") if 路径.exists() else ""
        rep.check(
            "<ConfirmDialog" in 内容,
            f"代码: {相对} 挂了确认对话框（{标签}）",
            "不可逆操作回到点一下直接执行——误触即成事",
        )

    用例相对 = "apps/desktop/src/pages/settings/SettingsPage.test.tsx"
    用例路径 = root / 用例相对
    用例 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    rep.check(
        "恢复备份前先确认" in 用例,
        "用例: SettingsPage.test.tsx 有用例钉住「恢复备份前先确认」",
        "确认的流程没有用例，对话框被摘掉守卫照样绿",
    )


def check_capability_catalog_contract(root: Path, files: dict, rep: Report) -> None:
    """能力目录的完整契约：引擎声明吃什么/交什么/重跑/审批，体检对着缝核。

    依据 `docs/kernel.md` §2.12.2 与 §2.12.7。

    盯四件事：
    - **期望契约是数据不是散落的字面量**：`能力契约` / `运行能力契约`
      两份期望表（含平台在用的清单）在 engine_capabilities.rs，
      引擎改了输入名或产物名，体检对着它当场红；
    - **通道的缝词汇走常量**：请求里的输入名、params 键与取产物的名字
      各有一份常量，通道、体检的目录核对与契约用例按同一份说话——
      谁绕开常量自己写字面量，谁就是又造一个漂移源；
    - **体检真的在核**：引擎目录体检项收期望契约、aiv 的运行目录
      体检项接进了体检，「信封只收审批 none」的治理不变量在全表核；
    - **契约用例对真引擎核**：三仓目录契约对缝的四条用例在
      engine_contract.rs。
    """
    print("\n[128] 能力目录的完整契约（引擎声明、体检核对）")

    期望相对 = "crates/vp-application/src/services/engine_capabilities.rs"
    期望路径 = root / 期望相对
    期望 = 期望路径.read_text(encoding="utf-8") if 期望路径.exists() else ""
    for 样子, 为什么 in (
        ("pub struct 能力契约",
         "期望契约没有结构，就是散在各处的字面量——漂了没人知道"),
        ("pub const 图文在用的契约", "aid 在用的期望不在，体检就核不了缝"),
        ("pub const 形象在用的契约", "aim 在用的期望不在，体检就核不了缝"),
        ("pub struct 运行能力契约", "aiv 的运行契约多一格参数，没有结构就核不了"),
        ("pub const 成片在用的契约", "aiv 在用的期望不在，「要信封」那个口子就还开着"),
        ("pub const 成片在用的运行能力", "平台在用的运行能力没有清单，体检挑不出要核的"),
        ("pub fn 解析aiv运行目录", "运行目录没有解析，适配表的账就进不了平台"),
        ("pub fn aiv运行目录体检项", "aiv 的运行目录没有体检项，目录漂了没人红"),
        ("不在词表里", "契约词汇不核词表，引擎冒出没约过的词平台照样收"),
    ):
        rep.check(
            样子 in 期望,
            f"代码: {期望相对} 有 {样子}",
            为什么 + ("；" + 期望相对 + " 里没有它" if 期望路径.exists() else "；文件不在"),
        )

    体检相对 = "crates/vp-application/src/services/engine.rs"
    体检路径 = root / 体检相对
    体检 = 体检路径.read_text(encoding="utf-8") if 体检路径.exists() else ""
    for 样子 in (
        # **缝收拢成 `目录缝`**（参数清单太长的那次收拢）：
        # 期望契约跟着缝走——体检接的是缝，缝里带着期望。
        "super::engine_capabilities::图文目录缝",
        "super::engine_capabilities::形象目录缝",
        "super::engine_capabilities::aiv运行目录体检项",
    ):
        rep.check(
            样子 in 体检,
            f"代码: {体检相对} 体检接的是 {样子.split('::')[-1]}",
            "期望契约造出来了没接进体检，就是一张没人核的表",
        )
    能力相对 = "crates/vp-application/src/services/engine_capabilities.rs"
    for 样子 in (
        "pub const 图文目录缝",
        "pub const 形象目录缝",
    ):
        rep.check(
            样子 in 期望,
            f"代码: {能力相对} 有 {样子}",
            "缝没有单处的出处，引擎挪了入口体检与契约各改各的",
        )

    # —— 通道的缝词汇走常量（谁绕开谁红）——
    常量表 = (
        ("crates/vp-application/src/services/channels/aid.rs",
         ("pub const 母稿树输入名", "校验请求(母稿树"),
         ("pub const 单元产物名",)),
        ("crates/vp-application/src/services/creation/identity_export.rs",
         ("pub const 身份契约输入名", "体检请求(契约路径"),
         ()),
        ("crates/vp-application/src/services/channels/aiv.rs",
         ("pub const 骨架输入名", "pub const 档位参数名", "pub const 期号参数名",
          "pub const 口播稿产物名", "pub const 分镜契约产物名"),
         ()),
    )
    for 相对, 必须有, _任一 in 常量表:
        内容 = (root / 相对).read_text(encoding="utf-8") if (root / 相对).exists() else ""
        for 样子 in 必须有:
            rep.check(
                样子 in 内容,
                f"代码: {相对} 有 {样子}",
                "缝的词汇没有常量，通道与体检各写一份字面量，"
                "引擎改了名字只有一处红",
            )

    契约相对 = "crates/vp-application/tests/engine_contract.rs"
    契约路径 = root / 契约相对
    契约 = 契约路径.read_text(encoding="utf-8") if 契约路径.exists() else ""
    for 用例名 in (
        "aid的目录契约对得上图文的缝",
        "aim的目录契约对得上身份体检的缝",
        "aiv的运行目录对得上成片的缝",
        "三个引擎的信封能力审批都是none",
    ):
        rep.check(
            f"fn {用例名}(" in 契约,
            f"用例: engine_contract.rs 有「{用例名}」",
            "目录契约不对真引擎核，体检的核对只是对着假数据自说自话",
        )

    # —— 平台侧的红测试（判据要能反向验红的另一半：用例在钉）——
    for 测试名 in (
        "在用的输入对不上期望体检就不放行",
        "在用的产物缺声明体检就不放行",
        "信封能力标了要批准体检就不放行",
        "aiv运行目录的声明漂了体检就红",
        "aiv运行目录没在表里体检就红",
    ):
        rep.check(
            f"fn {测试名}(" in 期望,
            f"用例: engine_capabilities.rs 有「{测试名}」",
            "体检的核对没有红测试，判据抓不抓得住缺陷没人知道",
        )


def check_empty_state_contract(root: Path, files: dict, rep: Report) -> None:
    """列表的空状态：真空指路、筛空一键回全部（共享 EmptyState）。

    依据 `docs/ui.md` §5.4 与 `docs/ui-debt.md` 的维护规则（UI-B11 已还清）。

    盯三件事：
    - **规范说了空状态的形状**：§5.4 写明共享组件与「真空 / 筛空」
      的分法——规范不说，后人各写各的空 ul，欠债又回来；
    - **五处文件的六类列表都挂着空状态**：知识列表三态、长期记忆两态、
      变更提案、作品抽屉两态、会话与消息列表——挂载被摘掉一处，
      那个列表就回到空白一片，用户对着它猜为什么空、能干什么；
    - **用例钉住流程**：空库出现空状态、筛空一键回全部——没有用例，
      空状态被摘掉守卫照样绿。
    """
    print("\n[129] 列表的空状态（真空指路、筛空一键回全部）")
    界面 = files.get(UI, "")

    rep.check(
        # **钉句子不钉组件名**：§5.4 里组件路径、代码引用都含 EmptyState，
        # 只搜组件名，规范句被改口后照样骗过判据。
        "空状态走共享组件" in 界面 and "EmptyState" in 界面,
        "规范: ui.md §5.4 写明空状态走共享 EmptyState 组件",
        "规范不说共享组件，后人各写各的空 ul，欠债又回来",
    )

    组件相对 = "apps/desktop/src/components/common/EmptyState.tsx"
    组件路径 = root / 组件相对
    组件 = 组件路径.read_text(encoding="utf-8") if 组件路径.exists() else ""
    rep.check(
        "export function EmptyState" in 组件,
        f"代码: 存在 {组件相对} 并导出 EmptyState",
        "空状态组件不在，规范说的形状就没有着落",
    )

    # **按处钉不是按文件钉**：一个文件里挂了两三处，摘掉一处剩下
    # 的照样骗过全文搜索——所以每处给最少挂载数。
    for 相对, 最少, 标签 in (
        ("apps/desktop/src/pages/knowledge/KnowledgePage.tsx", 3, "知识列表三态"),
        ("apps/desktop/src/pages/memory/MemoryPage.tsx", 2, "长期记忆两态"),
        ("apps/desktop/src/pages/evolution/EvolutionPage.tsx", 1, "变更提案列表"),
        ("apps/desktop/src/components/drawers/ArtifactDrawer.tsx", 2, "作品抽屉两态"),
        ("apps/desktop/src/pages/chat/ChatPage.tsx", 2, "会话列表与消息列表"),
    ):
        内容 = (root / 相对).read_text(encoding="utf-8") if (root / 相对).exists() else ""
        rep.check(
            内容.count("<EmptyState") >= 最少,
            f"代码: {相对} 挂了空状态（{标签}，至少 {最少} 处）",
            "这个列表回到空白一片，用户对着它猜为什么空、能干什么",
        )

    用例相对 = "apps/desktop/src/pages/knowledge/KnowledgePage.test.tsx"
    用例路径 = root / 用例相对
    用例 = 用例路径.read_text(encoding="utf-8") if 用例路径.exists() else ""
    rep.check(
        "空库显示空状态" in 用例 and "分类筛空了显示空状态" in 用例,
        "用例: KnowledgePage.test.tsx 钉住空库与筛空两条空状态用例",
        "空状态的流程没有用例，摘掉组件守卫照样绿",
    )


if __name__ == "__main__":
    sys.exit(main())
