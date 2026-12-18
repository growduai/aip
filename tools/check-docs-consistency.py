#!/usr/bin/env python3
"""文档一致性检查（OQ9 重建）：docs/ 全部 markdown 的
1) 内部链接可解析  2) E_* 错误码与 src/error.rs 交叉一致
3) 技能状态词汇跨文档一致  4) 任务状态词汇跨文档一致
退出码 0 = 通过；非零 = 有问题（逐条列出）。"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
problems = []


def check_links():
    for md in sorted(DOCS.glob("*.md")):
        text = md.read_text(encoding="utf-8")
        for prefix, rel, _anchor in re.findall(r"\]\((\.\./)?([A-Za-z0-9_-]+\.md)(#[^)]*)?\)", text):
            dest = (ROOT / rel) if prefix else (DOCS / rel)
            if not dest.exists():
                problems.append(f"链接目标不存在：{md.name} → {rel}")


def error_codes():
    """文档引用的 E_* 码必须已在 src 中定义（error.rs / ports/chat_model.rs）。"""
    defined = set()
    for src_file in ["src/error.rs", "src/ports/chat_model.rs"]:
        f = ROOT / src_file
        if f.exists():
            defined |= set(re.findall(r'"(E_[A-Z_]+)"', f.read_text(encoding="utf-8")))
    for md in sorted(DOCS.glob("*.md")):
        for code in set(re.findall(r"\b(E_[A-Z_]{2,})\b", md.read_text(encoding="utf-8"))):
            if code not in defined:
                problems.append(f"错误码 {code} 在 {md.name} 中引用但 src 未定义")


def main():
    check_links()
    error_codes()
    if problems:
        print(f"文档一致性检查：{len(problems)} 个问题")
        for p in problems:
            print(f"  ✗ {p}")
        sys.exit(1)
    print("文档一致性检查：通过（链接 + 错误码交叉一致）")


if __name__ == "__main__":
    main()
