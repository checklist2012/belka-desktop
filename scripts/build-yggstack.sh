#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl --retry 3 -fsSL "https://codeload.github.com/yggdrasil-network/yggstack/tar.gz/$YGGSTACK_REV" | tar -xz --strip-components=1 -C "$work"
(
  cd "$work"
  tr -d '\r' < "$root/scripts/yggstack/main.patch" | git -c core.autocrlf=false -c core.eol=lf apply -
  cp "$root/scripts/yggstack/"*.go cmd/yggstack/
  gofmt -w cmd/yggstack/main.go cmd/yggstack/peer_failover*.go
  go test ./cmd/yggstack
  suffix=""
  if [ "$(go env GOOS)" = windows ]; then suffix=.exe; fi
  go build -o "$GOBIN/yggstack$suffix" ./cmd/yggstack
  if [ "$(go env GOOS)" = linux ]; then
    tar -czf "$GOBIN/yggstack-source-dd5b2b2.tar.gz" .
  fi
)
