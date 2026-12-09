apt_update_with_retries() {
  local attempt=1

  while (( attempt <= 3 )); do
    if apt-get -o Acquire::Retries=5 update; then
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
    if apt-get -o Acquire::Retries=5 install -y --no-install-recommends "$@"; then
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
