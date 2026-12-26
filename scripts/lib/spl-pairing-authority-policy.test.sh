#!/usr/bin/env sh
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
POLICY_SCRIPT=$SCRIPT_DIR/spl-pairing-authority-policy.sh

TEST_ROOT=$(mktemp -d "${TMPDIR:-/var/tmp}/spl-policy-test.XXXXXX")
cleanup() {
  rm -rf "$TEST_ROOT"
}
trap cleanup EXIT HUP INT TERM

# Test 1: Real repository passes policy cleanly
sh "$POLICY_SCRIPT"

# Helper to populate a clean passing mock fixture in TEST_ROOT
setup_clean_fixture() {
  rm -rf "$TEST_ROOT"
  mkdir -p "$TEST_ROOT/crates/observer-pl/src"
  mkdir -p "$TEST_ROOT/crates/pl-transport-win/src"
  mkdir -p "$TEST_ROOT/src-tauri/src"
  cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$TEST_ROOT/"
  touch "$TEST_ROOT/crates/observer-pl/src/lib.rs"
  touch "$TEST_ROOT/crates/pl-transport-win/src/pairing.rs"
}

# Test 2: Clean mock fixture passes
setup_clean_fixture
sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null

# Test 3: Fails when superseded file exists in crates/observer-pl/src/
setup_clean_fixture
touch "$TEST_ROOT/crates/observer-pl/src/pairlink.rs"
if sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null 2>&1; then
  echo "expected policy failure when pairlink.rs exists" >&2
  exit 1
fi

# Test 4: Fails when a stale import exists in a Rust source file
setup_clean_fixture
cat <<'EOF' > "$TEST_ROOT/crates/pl-transport-win/src/stale.rs"
use observer_pl::pairlink::parse;
EOF
if sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null 2>&1; then
  echo "expected policy failure when stale observer_pl::pairlink import exists" >&2
  exit 1
fi

for override in 'tag = "v0.7.2"' 'branch = "main"' 'path = "../spl-core"' 'rev = "wrong"'; do
  setup_clean_fixture
  sed -i "/^spl-core = /s|rev = \"[^\"]*\"|$override|" "$TEST_ROOT/Cargo.toml"
  if sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null 2>&1; then
    echo "unexpectedly accepted $override" >&2
    exit 1
  fi
done

setup_clean_fixture
rm "$TEST_ROOT/Cargo.lock"
sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null
rm "$TEST_ROOT/Cargo.toml"
sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >/dev/null

# Leave a valid source on another package even when both pins are wrong.
for wrong in spl-core spl-transport both; do
  setup_clean_fixture
  awk -v wrong="$wrong" '
    /^name = / { target = ($2 == "=" && ($3 == "\"spl-core\"" || $3 == "\"spl-transport\"")) }
    target && /^name = / { change = (wrong == "both" || $3 == "\"" wrong "\"") }
    target && /^source = / {
      good = $0
      if (change) sub(/#[^"]+/, "#wrong")
    }
    { print }
    END { print "\n[[package]]\nname = \"other\"\nversion = \"0.1.0\""; print good }
  ' "$ROOT/Cargo.lock" > "$TEST_ROOT/Cargo.lock"
  if sh "$POLICY_SCRIPT" --root "$TEST_ROOT" >"$TEST_ROOT/log" 2>&1; then
    echo "unexpectedly accepted wrong $wrong lock source" >&2
    exit 1
  fi
  for package in spl-core spl-transport; do
    if [ "$wrong" = both ] || [ "$wrong" = "$package" ]; then
      grep -F "Cargo.lock $package" "$TEST_ROOT/log"
    fi
  done
done

echo "spl-pairing-authority-policy tests passed"
