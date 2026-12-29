"""Exercise the CI policy without fetching an advisory database."""

from datetime import date
from pathlib import Path
from runpy import run_path

check = run_path(str(Path(__file__).resolve().parents[2] / "scripts/check-rustsec.py"))["check"]
today = date(2026, 12, 29)
item = {"package": {"name": "heapless", "version": "0.7.17"}, "advisory": {"id": "RUSTSEC-2026-0574"}}
report = {"settings": {"ignore": []}, "vulnerabilities": {"list": []}, "warnings": {"unsound": [item]}}

assert not check(report, today)
assert check(report, date(2027, 1, 29))
item["package"]["version"] = "0.7.18"
assert check(report, today)
item["package"]["version"] = "0.7.17"
item["advisory"]["id"] = "RUSTSEC-2099-0001"
assert check(report, today)
report["warnings"] = {"unmaintained": [item]}
assert not check(report, today)
report["vulnerabilities"]["list"] = [item]
assert check(report, today)
