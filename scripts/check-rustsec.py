"""Check a complete cargo audit --json report. See docs/quality/rustsec-advisory-exceptions.md."""

import json
import sys
from datetime import date, datetime, timezone

# iso7816 still requires heapless 0.7. Remove when the RDP stack upgrades.
EXPIRES = date(2027, 1, 29)
KNOWN_UNSOUND = {
    ("heapless", "0.7.17", "RUSTSEC-2026-0574"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0575"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0576"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0577"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0578"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0579"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0580"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0581"),
    ("heapless", "0.7.17", "RUSTSEC-2026-0582"),
}


def check(report, today):
    errors = []
    if report["settings"]["ignore"]:
        errors.append("RustSec report must not suppress advisories")
    if KNOWN_UNSOUND and today >= EXPIRES:
        errors.append(f"RustSec exceptions expired on {EXPIRES} UTC")
    for item in report["vulnerabilities"]["list"]:
        errors.append(f'{item["package"]["name"]} {item["advisory"]["id"]}')
    for kind, items in report["warnings"].items():
        for item in items:
            package = item["package"]
            advisory = (item.get("advisory") or {}).get("id", "")
            key = (package["name"], package["version"], advisory)
            message = f'{kind}: {" ".join(key)}'
            if kind == "unsound" and key not in KNOWN_UNSOUND:
                errors.append(message)
            else:
                print(f"::warning::{message}")
    return errors


if __name__ == "__main__":
    failures = check(json.load(sys.stdin), datetime.now(timezone.utc).date())
    for failure in failures:
        print(f"::error::{failure}")
    sys.exit(bool(failures))
