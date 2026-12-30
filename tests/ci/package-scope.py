import json
from pathlib import Path
import runpy
import unittest

scripts = Path(__file__).resolve().parents[2] / ".github/scripts"
platforms = runpy.run_path(str(scripts / "package-scope.py"))["platforms"]
native = "apps/tauri/src-tauri/"


class PackageScope(unittest.TestCase):
    def test_ordinary_changes(self):
        self.assertEqual(platforms(["docs/design.md", "apps/tauri/src/ui.tsx",
                                    "packages/core/src/index.ts", native + "src/services/foo.rs"]), set())

    def test_platform_union(self):
        self.assertEqual(platforms([native + "Info.plist", native + "src/windows/mod.rs"]),
                         {"macos", "windows"})
        for path in ["apps/tauri/packaging/arch/PKGBUILD", native + "tauri.linux.conf.json",
                     "apps/tauri/scripts/build-universal-deb.py"]:
            self.assertEqual(platforms([path]), {"linux"})

    def test_shared_build_inputs(self):
        for path in ["package.json", "package-lock.json", native + "Cargo.lock",
                     native + "tauri.conf.json", "tests/ci/mcp-stdio-smoke.mjs",
                     native + "src/services/mcp/mod.rs", ".github/workflows/ci.yml"]:
            self.assertEqual(platforms([native + "linux/icon.png", path]),
                             {"macos", "windows", "linux"})

    def test_targets(self):
        targets = json.loads((scripts / "package-targets.json").read_text())
        self.assertCountEqual([t["platform"] for t in targets],
                              ["macos", "macos-intel", "windows", "windows-arm64", "linux", "linux-arm64"])


if __name__ == "__main__":
    unittest.main()
