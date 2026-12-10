apt_configure_smoke_sources() {
  local attempt="$1" mirror archive security
  . /etc/os-release
  case "$ID:$VERSION_CODENAME" in
    ubuntu:jammy)
      mirror=azure.archive.ubuntu.com
      security="$mirror"
      if (( attempt == 2 )); then
        mirror=archive.ubuntu.com
        security=security.ubuntu.com
      fi
      printf '%s\n' \
        "deb http://$mirror/ubuntu jammy main restricted universe multiverse" \
        "deb http://$mirror/ubuntu jammy-updates main restricted universe multiverse" \
        "deb http://$mirror/ubuntu jammy-backports main restricted universe multiverse" \
        "deb http://$security/ubuntu jammy-security main restricted universe multiverse" \
        > /etc/apt/sources.list
      ;;
    debian:bullseye)
      archive=http://archive.debian.org/debian
      security=http://archive.debian.org/debian-security
      if (( attempt == 2 )); then
        archive=http://snapshot.debian.org/archive/debian/20260903T220410Z
        security=http://snapshot.debian.org/archive/debian-security/20260903T220410Z
      fi
      printf '%s\n' \
        "deb [check-valid-until=no] $archive bullseye main" \
        "deb [check-valid-until=no] $security bullseye-security main" \
        > /etc/apt/sources.list
      ;;
    *)
      return 0
      ;;
  esac
  rm -f /etc/apt/sources.list.d/*
}

apt_get_with_timeout() {
  timeout --signal=TERM --kill-after=15s 300s \
    apt-get -o Acquire::Retries=1 -o Acquire::http::Timeout=30 \
      -o Acquire::https::Timeout=30 "$@"
}

apt_install_with_retries() {
  local attempt
  for attempt in 1 2 3; do
    echo "::group::APT install attempt $attempt"
    apt_configure_smoke_sources "$attempt"
    if apt_get_with_timeout -o APT::Update::Error-Mode=any update \
      && apt_get_with_timeout install -y --no-install-recommends "$@"; then
      echo "::endgroup::"
      return 0
    fi
    echo "::endgroup::"
    echo "::warning::APT install attempt $attempt failed."
  done
  return 1
}
