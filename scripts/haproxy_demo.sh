#!/bin/bash
# Builds the documentation of each HAProxy version that demos/haproxy/dkt.toml lists.
# The documents of a version come from its last release tag, or from master when it has none.
# HAPROXY_REPO names a repository to read, which is then not fetched.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEMO="$ROOT/demos/haproxy"
OUT="$ROOT/public/demos/haproxy"
DKT="${DKT:-$ROOT/target/release/dkt}"

if [ -n "${HAPROXY_REPO:-}" ]; then
  REPO="$HAPROXY_REPO"
else
  REPO="$ROOT/.cache/haproxy.git"
  if [ -d "$REPO" ]; then
    git -C "$REPO" fetch --quiet --tags origin
  else
    git clone --quiet --bare --filter=blob:none https://github.com/haproxy/haproxy.git "$REPO"
  fi
fi

TREE="$(mktemp -d)"
trap 'rm -rf "$TREE"' EXIT

for version in $(sed -n 's/^versions = \[\(.*\)\]$/\1/p' "$DEMO/dkt.toml" | tr -d '",'); do
  tag="$(git -C "$REPO" tag --list --sort=-v:refname | grep -E "^v${version//./\\.}\.[0-9]+$" | head -n 1 || true)"
  ref="${tag:-master}"
  echo "HAProxy $version from $ref"
  rm -rf "$TREE/doc"
  git -C "$REPO" archive "$ref" doc | tar -x -C "$TREE"
  "$DKT" site "$DEMO/dkt.toml" -o "$OUT" --docs-version "$version" --source "haproxy=$TREE/doc"
done

"$DKT" site "$DEMO/dkt.toml" -o "$OUT" --only versions
