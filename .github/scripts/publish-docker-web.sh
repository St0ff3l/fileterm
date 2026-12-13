#!/usr/bin/env bash
set -euo pipefail

tag="$GITHUB_REF_NAME"
if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[a-z0-9]+([.-][a-z0-9]+)*)?$ ]] || (( ${#tag} > 128 )); then
  echo '::error::Expected a FileTerm version tag.'
  exit 1
fi
if [[ -z "$DOCKERHUB_USERNAME" || -z "$DOCKERHUB_TOKEN" ]]; then
  echo '::error::Set the DOCKERHUB_USERNAME repository variable and DOCKERHUB_TOKEN Actions secret.'
  exit 1
fi

ghcr="ghcr.io/$(printf '%s' "$GITHUB_REPOSITORY" | tr '[:upper:]' '[:lower:]')"
hub="docker.io/$DOCKERHUB_USERNAME/fileterm"
sources=()
for arch in amd64 arm64; do
  digest="$(cat "$RUNNER_TEMP/docker-digests/$arch")"
  if ! [[ "$digest" =~ ^sha256:[0-9a-f]{64}$ ]]; then
    echo "::error::Missing or invalid tested digest for $arch."
    exit 1
  fi
  sources+=("$ghcr@$digest")
done

printf '%s' "$GHCR_TOKEN" | docker login ghcr.io -u "$GITHUB_ACTOR" --password-stdin
printf '%s' "$DOCKERHUB_TOKEN" | docker login docker.io -u "$DOCKERHUB_USERNAME" --password-stdin

docker buildx imagetools create --dry-run "${sources[@]}" | jq -e '
  [.manifests[] | select(.platform.os == "linux") | .platform.architecture] | sort == ["amd64", "arm64"]
' >/dev/null

metadata="$RUNNER_TEMP/docker-index.json"
docker buildx imagetools create --metadata-file "$metadata" \
  --tag "$ghcr:$tag" --tag "$hub:$tag" "${sources[@]}"
index_digest="$(jq -er '."containerimage.descriptor".digest' "$metadata")"

channels=(--tag "$ghcr:beta" --tag "$hub:beta")
if [[ "$tag" != *-* ]]; then
  channels+=(--tag "$ghcr:latest" --tag "$hub:latest")
fi
docker buildx imagetools create "${channels[@]}" "$ghcr@$index_digest"
