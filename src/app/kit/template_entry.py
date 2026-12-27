#!/usr/bin/env python3
"""{{NAME}} —— AIP 能力协议 v1 入口。

宿主把一次 JSON 请求写入 stdin；这里做完事后把一个 JSON 响应写到 stdout。
日志请用 log()（走 stderr），绝不要 print 到 stdout。
"""
import hashlib
import json
import os
import sys

for _s in (sys.stdout, sys.stderr):
    try:
        _s.reconfigure(encoding="utf-8", errors="replace")
    except Exception:  # noqa: BLE001
        pass


def log(msg: str) -> None:
    print(msg, file=sys.stderr, flush=True)


def fail(request_id: str, code: str, message: str, retryable: bool = False) -> None:
    json.dump({"protocol": 1, "request_id": request_id, "ok": False,
               "error": {"code": code, "message": message, "retryable": retryable}}, sys.stdout)
    sys.stdout.flush()
    sys.exit(0)


def sha256_of(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    try:
        request = json.load(sys.stdin)
    except Exception as e:  # noqa: BLE001
        log(f"请求不是合法 JSON：{e}")
        return 1
    request_id = str(request.get("request_id", ""))
    operation = request.get("operation", "")
    output_dir = request.get("output_dir", "")
    if not request_id or not operation or not output_dir:
        fail(request_id, "REQUEST_INVALID", "缺少 request_id / operation / output_dir")
    os.makedirs(output_dir, exist_ok=True)
    inputs = request.get("inputs") or []
    options = request.get("options") or {}
    text = ""
    for item in inputs:
        p = item.get("path", "")
        with open(p, "r", encoding="utf-8") as f:
            text += f.read() + "\n"

    try:
        # ===== 在这里实现你的操作：按 operation 分发 =====
        if operation == "{{OP}}":
            result = {"chars": len(text), "lines": text.count("\n"), "operation": operation}
        else:
            fail(request_id, "OPERATION_UNSUPPORTED", f"未实现操作 {operation}")
            return 0
        # ===============================================

        out_path = os.path.join(output_dir, "result.json")
        with open(out_path, "w", encoding="utf-8", newline="\n") as f:
            json.dump(result, f, ensure_ascii=False, indent=2)
        artifacts = [{"kind": "document", "path": out_path.replace(os.sep, "/"), "sha256": sha256_of(out_path)}]
        json.dump({"protocol": 1, "request_id": request_id, "ok": True, "artifacts": artifacts}, sys.stdout)
        sys.stdout.flush()
        return 0
    except Exception as e:  # noqa: BLE001
        log(f"处理失败：{e!r}")
        fail(request_id, "INTERNAL", str(e), retryable=False)
        return 0


if __name__ == "__main__":
    sys.exit(main())
