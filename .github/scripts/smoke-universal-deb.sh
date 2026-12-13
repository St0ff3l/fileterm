#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
deb_file="$(realpath "$1")"
version="$(dpkg-deb -f "$deb_file" Version)"
output_dir="$(mktemp -d)"
trap 'rm -rf "$output_dir"' EXIT
universal_deb="$output_dir/FileTerm-$version-linux-x86_64.deb"
apt_helper="$repo/.github/scripts/apt-install-retries.sh"

docker run --rm --platform linux/amd64 \
  --volume "$repo/apps/tauri/scripts/build-universal-deb.py:/tmp/build-universal-deb.py:ro" \
  --volume "$apt_helper:/tmp/apt-install-retries.sh:ro" \
  --volume "$deb_file:/tmp/fileterm-input.deb:ro" \
  --volume "$output_dir:/output" \
  ubuntu:22.04 bash -euc '
    export DEBIAN_FRONTEND=noninteractive
    source /tmp/apt-install-retries.sh
    apt_install_with_retries \
      libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 \
      libssl3 libgl1-mesa-dri patchelf python3
    python3 /tmp/build-universal-deb.py /tmp/fileterm-input.deb /output
    apt_get_with_timeout install -y --no-install-recommends "$1"
    if ! trace="$(/bin/sh -x /usr/bin/fileterm --help 2>&1)" \
      || ! grep -Fq "+ exec /usr/lib/fileterm/fileterm --help" <<< "$trace"; then
      printf "Ubuntu system runtime smoke failed:\n%s\n" "$trace" >&2
      exit 1
    fi
    dpkg -V file-term
  ' _ "/output/$(basename "$universal_deb")"

docker run --rm --platform linux/amd64 \
  --volume "$universal_deb:/tmp/fileterm.deb:ro" \
  --volume "$apt_helper:/tmp/apt-install-retries.sh:ro" \
  debian:bullseye-slim bash -euc '
    export DEBIAN_FRONTEND=noninteractive
    source /tmp/apt-install-retries.sh
    apt_install_with_retries /tmp/fileterm.deb
    if ! trace="$(/bin/sh -x /usr/bin/fileterm --help 2>&1)" \
      || ! grep -Fq "+ exec /usr/lib/fileterm/runtime/fileterm --help" <<< "$trace"; then
      printf "Debian 11 private runtime smoke failed:\n%s\n" "$trace" >&2
      exit 1
    fi
    if dpkg-query --show libwebkit2gtk-4.1-0 >/dev/null 2>&1; then
      echo "Debian 11 unexpectedly installed the system WebKitGTK 4.1 runtime." >&2
      exit 1
    fi
    dpkg -V file-term
  '

mv "$universal_deb" "$deb_file"
