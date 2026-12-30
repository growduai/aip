"""Exercise both SDK templates through the public CLI in disposable workspaces."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

AIP = Path(sys.argv[1]).resolve()


def exercise(root, language):
    workspace = root / "workspace"
    ident = "fixture-" + language
    extension = root / ident

    def run(*args, expect_failure=False):
        result = subprocess.run([AIP, "--workspace", workspace, "--json", *args],
                                text=True, capture_output=True, timeout=40)
        assert (result.returncode != 0) == expect_failure, (args, result.stdout, result.stderr)
        if not expect_failure and result.stdout.startswith("{"):
            return json.loads(result.stdout)["data"]

    run("workspace", "init", "--path", workspace)
    run("person", "create", "--name", "Teacher", "--bio", "demo")
    run("capability", "scaffold", root, "--id", ident, "--name", "Example",
        "--language", language, "--operation", "sample.count=Count",
        "--permission", "input.read", "--permission", "output.write")
    cmd = [sys.executable, "test/selftest.py"] if language == "python" else ["node", "test/selftest.mjs"]
    subprocess.run(cmd, cwd=extension, check=True, timeout=30)
    run("capability", "install", extension)
    run("capability", "enable", ident)
    choices = ("capability", "pipelines", "--person", "Teacher")
    assert run(*choices) == []
    for permission in ["input.read", "output.write"]:
        run("capability", "grant", ident, permission)
    assert run(*choices) == []
    run("capability", "person", "Teacher", "load", ident)
    assert run(*choices) == [ident + ":example"]
    source = root / "source.md"
    source.write_text("hello", encoding="utf8")
    created = run("production", "create", "--person", "Teacher", "--source", source)
    assert created["next_action"] == "export", created
    output = root / "result.json"
    run("production", "export", "--person", "Teacher", created["production_id"], "--output", output)
    assert json.loads(output.read_text())["operation"] == "sample.count"
    plan = root / "flow.json"
    plan.write_text(json.dumps([
        {"id": "a", "operation": "sample.count", "providers": ["absent",ident]},
        {"id": "b", "operation": "sample.count"},
        {"id": "next", "operation": "sample.count", "after": ["a"], "when": "document"},
        {"id": "skip", "operation": "sample.count", "after": ["b"], "when": "video"},
    ]))
    result = run("capability", "flow", "--person", "Teacher", plan, source)
    assert [result[k]["state"] for k in ("a","b","next","skip")] == ["Completed"]*3+["Skipped"], result
    run("capability", "revoke", ident, "input.read")
    assert run(*choices) == []
    run("capability", "uninstall", ident)
    assert run(*choices) == []
    print("PASS", language, "scaffold -> selftest -> grants -> production -> export -> revoke -> uninstall")


for runtime in ["python", "node"]:
    with tempfile.TemporaryDirectory() as folder:
        exercise(Path(folder), runtime)
