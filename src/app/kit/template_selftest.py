#!/usr/bin/env python3
"""模拟宿主自测：建任务目录 → 准备示例输入 → 调用入口 → 校验响应与产物。

用法：python test/selftest.py        （在能力目录内执行）
"""
import hashlib
import json
import os
import re
import subprocess
import sys

for _s in (sys.stdout, sys.stderr):
    try:
        _s.reconfigure(encoding="utf-8", errors="replace")
    except Exception:  # noqa: BLE001
        pass
import tempfile
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        h.update(f.read())
    return h.hexdigest()


def main():
    manifest = open(os.path.join(ROOT, "capability.toml"), encoding="utf-8").read()
    cap_id = re.search(r'^id\s*=\s*"([^"]+)"', manifest, re.M).group(1)
    entry = re.search(r'^entry\s*=\s*"([^"]+)"', manifest, re.M).group(1)
    operations = re.search(r'^operations\s*=\s*\[(.*?)\]', manifest, re.M).group(1)
    operation = re.findall(r'"([^"]+)"', operations)[0]
    entry_path = os.path.join(ROOT, entry.replace("/", os.sep))
    if entry.endswith(".py"):
        cmd = [sys.executable, entry_path]
    elif entry.endswith(".mjs") or entry.endswith(".js"):
        cmd = ["node", entry_path]
    else:
        cmd = [entry_path]

    task = tempfile.mkdtemp(prefix="aip-selftest-")
    os.makedirs(os.path.join(task, "in"))
    sample = os.path.join(task, "in", "sample.md")
    with open(sample, "w", encoding="utf-8", newline="\n") as f:
        f.write("# 示例\n\n这是一段用来自测的正文。\n")
    os.makedirs(os.path.join(task, "out"))
    request = {
        "protocol": 1, "capability": cap_id, "operation": operation,
        "request_id": str(uuid.uuid4()), "output_dir": "out",
        "inputs": [{"path": "in/sample.md", "sha256": sha256_of(sample)}],
        "options": {},
    }
    request_file = os.path.join(task, "request.json")
    with open(request_file, "w", encoding="utf-8") as f:
        json.dump(request, f, ensure_ascii=False)

    print(f"能力 {cap_id} · 操作 {operation} · 入口 {entry}")
    print(f"任务目录 {task}")
    started = time.time()
    proc = subprocess.run(cmd, cwd=task, input=json.dumps(request).encode("utf-8"),
                          capture_output=True, timeout=120)
    print(f"退出码 {proc.returncode} · 用时 {time.time() - started:.2f}s")
    if proc.stderr:
        print("---- stderr ----")
        print(proc.stderr.decode("utf-8", "replace").rstrip())
    problems = []
    if proc.returncode != 0:
        problems.append(f"退出码必须为 0，实际 {proc.returncode}")
    try:
        resp = json.loads(proc.stdout.decode("utf-8"))
    except Exception as e:  # noqa: BLE001
        print("---- stdout ----")
        print(proc.stdout.decode("utf-8", "replace"))
        problems.append(f"stdout 不是单个 JSON：{e}")
        resp = None
    if resp is not None:
        if resp.get("protocol") != 1:
            problems.append("protocol 必须为 1")
        if resp.get("request_id") != request["request_id"]:
            problems.append("request_id 与请求不一致")
        if resp.get("ok") is True:
            for a in resp.get("artifacts", []):
                path = a.get("path", "")
                full = os.path.normpath(os.path.join(task, path))
                if not full.startswith(os.path.normpath(os.path.join(task, "out"))):
                    problems.append(f"产物越出 output_dir：{path}")
                    continue
                if not os.path.isfile(full):
                    problems.append(f"产物不存在：{path}")
                elif sha256_of(full) != str(a.get("sha256", "")).lower():
                    problems.append(f"产物摘要不匹配：{path}")
                else:
                    print(f"✓ 产物 {path} ({a.get('kind')})")
        else:
            if not resp.get("error"):
                problems.append("ok:false 时必须带 error")
            else:
                print(f"能力返回失败：{resp['error']}")
        if not resp.get("artifacts") and resp.get("ok") is True:
            print("（提示）没有产物；如果操作本应产出文件，请检查 output_dir 的写入。")
    for p in problems:
        print("✗ " + p)
    if problems:
        print("自测未通过。")
        return 1
    print("自测通过。可以把目录打成 ZIP 安装（capability.toml 放在压缩包根）。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
