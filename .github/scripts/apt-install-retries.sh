apt_configure_ubuntu_snapshot() {
  if [[ ! -r /etc/os-release ]]; then
    return 0
  fi

  . /etc/os-release
  if [[ "${ID:-}" != ubuntu || "${VERSION_CODENAME:-}" != jammy ]]; then
    return 0
  fi

  # Minimal Jammy images may omit CA certificates; install them from the signed HTTP archive first.
  if [[ ! -s /etc/ssl/certs/ca-certificates.crt ]]; then
    local bootstrap_attempt=1
    while (( bootstrap_attempt <= 3 )); do
      if apt_get_with_timeout update && \
        apt_get_with_timeout install -y --no-install-recommends ca-certificates; then
        break
      fi
      if (( bootstrap_attempt == 3 )); then
        return 1
      fi
      sleep "$bootstrap_attempt"
      bootstrap_attempt=$((bootstrap_attempt + 1))
    done
  fi

  local snapshot_id="${FILETERM_UBUNTU_APT_SNAPSHOT:-$(date -u +%Y%m%dT000000Z)}"

  # Keep package indexes and package files on one immutable archive snapshot.
  printf '%s\n' \
    "deb [snapshot=${snapshot_id}] http://archive.ubuntu.com/ubuntu/ jammy main restricted universe multiverse" \
    "deb [snapshot=${snapshot_id}] http://archive.ubuntu.com/ubuntu/ jammy-updates main restricted universe multiverse" \
    "deb [snapshot=${snapshot_id}] http://archive.ubuntu.com/ubuntu/ jammy-backports main restricted universe multiverse" \
    "deb [snapshot=${snapshot_id}] http://security.ubuntu.com/ubuntu jammy-security main restricted universe multiverse" \
    > /etc/apt/sources.list
  rm -f /etc/apt/sources.list.d/*
}

apt_get_with_timeout() {
  timeout --signal=TERM --kill-after=15s 180s \
    apt-get -o Acquire::Retries=1 "$@"
}

apt_update_with_retries() {
  local attempt=1

  apt_configure_ubuntu_snapshot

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
