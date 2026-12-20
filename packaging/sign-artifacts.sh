#!/usr/bin/env bash
# Sign release artifacts with minisign. The secret key is read from
# PIXSEE_MINISIGN_SECRET_KEY or PIXSEE_MINISIGN_SECRET_KEY_FILE and is never printed.
# Set PIXSEE_MINISIGN_PASSWORD for non-interactive signing with an encrypted key.
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "usage: sign-artifacts.sh <file> [file...]" >&2
  exit 1
fi

VERSION="${PIXSEE_VERSION:?PIXSEE_VERSION must be set (for the trusted comment)}"
KEY_FILE="${PIXSEE_MINISIGN_SECRET_KEY_FILE:-}"
CLEANUP_KEY=0

if [[ -z "$KEY_FILE" ]]; then
  if [[ -z "${PIXSEE_MINISIGN_SECRET_KEY:-}" ]]; then
    echo "PIXSEE_MINISIGN_SECRET_KEY or PIXSEE_MINISIGN_SECRET_KEY_FILE is required" >&2
    exit 1
  fi
  KEY_FILE="$(mktemp)"
  CLEANUP_KEY=1
  printf '%s\n' "$PIXSEE_MINISIGN_SECRET_KEY" > "$KEY_FILE"
  chmod 600 "$KEY_FILE"
fi

cleanup() {
  if [[ "$CLEANUP_KEY" -eq 1 ]]; then
    rm -f "$KEY_FILE"
  fi
}
trap cleanup EXIT

for file in "$@"; do
  if [[ ! -f "$file" ]]; then
    echo "missing artifact: $file" >&2
    exit 1
  fi
  sign_args=(-S -q -s "$KEY_FILE" -t "version:${VERSION}" -m "$file")
  if [[ -n "${PIXSEE_MINISIGN_PASSWORD:-}" ]]; then
    minisign "${sign_args[@]}" <<< "$PIXSEE_MINISIGN_PASSWORD"
  else
    minisign "${sign_args[@]}"
  fi
  echo "signed $(basename "$file")"
done
