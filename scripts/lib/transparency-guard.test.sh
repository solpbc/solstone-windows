#!/usr/bin/env sh
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

set -eu
cd "$(dirname "$0")/../.."
temporary=$(mktemp -d "${TMPDIR:-/var/tmp}/transparency-guard.XXXXXX")
trap 'rm -rf "$temporary"' EXIT HUP INT TERM

CARGO_NET_OFFLINE=true "${CARGO:-cargo}" build --locked -q -p xtask
xtask="${CARGO_TARGET_DIR:-target}/debug/xtask"
test -x "$xtask"
mkdir "$temporary/bin"
for tool in cargo curl git minisign gh wrangler scp; do
  printf '%s\n' '#!/bin/sh' 'echo "$0" >> "$WITNESS"' 'exit 99' > "$temporary/bin/$tool"
  chmod +x "$temporary/bin/$tool"
done
cp transparency-head-log.jsonl "$temporary/head"
candidate=xtask/tests/fixtures/rust-release-manifest/release-candidate/0.2.11
test -d "$candidate"
printf 'unread\n' > "$temporary/input"

isolated() {
  env -i PATH="$temporary/bin:$PATH" HOME="$temporary" WITNESS="$temporary/work" \
    CARGO_NET_OFFLINE=true "$@"
}

for tool in cargo curl minisign; do
  isolated "$tool" || test "$?" = 99
  test -s "$temporary/work"
  rm "$temporary/work"
done

refuses() {
  exec 3< "$temporary/input"
  status=0
  isolated ${switch:+"$switch"} "$@" <&3 >"$temporary/out" 2>"$temporary/err" || status=$?
  if [ "$status" != 2 ] || ! grep -q 'retired' "$temporary/err" ||
     [ -s "$temporary/out" ] || [ -e "$temporary/work" ] ||
     ! read -r line <&3 || [ "$line" != unread ]; then
    echo "expected immediate retirement refusal for $* ($switch), got $status" >&2
    cat "$temporary/err" >&2
    exit 1
  fi
  exec 3<&-
  cmp "$temporary/head" transparency-head-log.jsonl
}

for switch in '' TRANSPARENCY_ACTIVATED=1; do
  refuses make -s publish-transparency RELEASE_DIR="$candidate"
  refuses make -s publish-transparency
  refuses make -s resign-transparency-pointer
  refuses "$xtask" transparency publish --release-dir "$candidate"
  refuses "$xtask" transparency publish
  refuses "$xtask" transparency resign-pointer
  refuses "$xtask" transparency resign-pointer extra
done
echo "v1 transparency commands refused with and without activation"
