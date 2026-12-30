import json
import os
from pathlib import Path
import re
import subprocess


def platforms(paths):
    selected = set()
    for path in paths:
        if path.endswith(".md") or path.startswith(("docs/", ".agents/")):
            continue
        if not path or path.startswith(("apps/tauri/src/", "packages/", "tests/")):
            if not path.endswith(("package.json", "mcp-stdio-smoke.mjs")):
                continue
        if path.startswith("vendor/"):
            return {"macos", "windows", "linux"}
        matches = re.findall(r"(?:^|[/_.-])(windows|linux|macos|arch|deb|debian)(?=[/_.-]|$)", path)
        if path.endswith(("Info.plist", ".entitlements")):
            matches.append("macos")
        if not matches and path.startswith("apps/tauri/src-tauri/src/"):
            if not re.search(r"/(main\.rs|lib\.rs|lib/|bin/|runtime/|app_icon|.*mcp)", path):
                continue
        if not matches:
            return {"macos", "windows", "linux"}
        selected.update("linux" if m in ("arch", "deb", "debian") else m for m in matches)
    return selected


if __name__ == "__main__":
    targets = json.loads(Path(__file__).with_name("package-targets.json").read_text())
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        # Compare the tested merge tree against its base parent, including deleted paths.
        diff = subprocess.check_output(["git", "diff", "--no-renames", "--name-only", "-z", "HEAD^1", "HEAD"])
        selected = platforms(os.fsdecode(diff).split("\0"))
        targets = [t for t in targets if t["platform"].split("-")[0] in selected]
    print("targets=" + json.dumps(targets, separators=(",", ":")))
    print("linux=" + json.dumps(any(t["platform"] == "linux" for t in targets)))
