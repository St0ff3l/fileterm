apt_configure_ubuntu_archive() {
  if [[ ! -r /etc/os-release ]]; then
    return 0
  fi

  . /etc/os-release
  if [[ "${ID:-}" != ubuntu || "${VERSION_CODENAME:-}" != jammy ]]; then
    return 0
  fi

  # Match the fast Azure archive mirror used by GitHub's Ubuntu 22.04 runner.
  printf '%s\n' \
    "deb http://azure.archive.ubuntu.com/ubuntu jammy main restricted universe multiverse" \
    "deb http://azure.archive.ubuntu.com/ubuntu jammy-updates main restricted universe multiverse" \
    "deb http://azure.archive.ubuntu.com/ubuntu jammy-backports main restricted universe multiverse" \
    "deb http://azure.archive.ubuntu.com/ubuntu jammy-security main restricted universe multiverse" \
    > /etc/apt/sources.list
  rm -f /etc/apt/sources.list.d/*
}

apt_get_with_timeout() {
  timeout --signal=TERM --kill-after=15s 300s \
    apt-get -o Acquire::Retries=2 "$@"
}

apt_update_with_retries() {
  local attempt=1

  apt_configure_ubuntu_archive

  while (( attempt <= 3 )); do
    if apt_get_with_timeout update; then
      return 0
    fi
    if (( attempt == 3 )); then
      return 1
    fi

    sleep "$attempt"
    attempt=$((attempt + 1))
  done
}

apt_install_with_retries() {
  local attempt=1

  apt_update_with_retries
  while (( attempt <= 3 )); do
    if apt_get_with_timeout install -y --no-install-recommends "$@"; then
      return 0
    fi
    if (( attempt == 3 )); then
      return 1
    fi

    sleep "$attempt"
    apt_update_with_retries
    attempt=$((attempt + 1))
  done
}
