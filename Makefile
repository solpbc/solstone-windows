# solstone-windows — agent-native build verbs.
#
# One verb per intent. The agent invokes a verb; it never hand-chains
# `cargo build` -> `vpk pack` -> `gh release`. Windows-only steps live in
# scripts/*.ps1 so they are lockdown-able outside the agent's normal write scope.
#
# Releases are operator-driven from a known build box. There is no GitHub Actions
# path and .github/workflows/ does not exist — by policy, permanently.

SHELL := /bin/sh
PWSH ?= pwsh
CARGO ?= cargo
GIT ?= git
SCP ?= scp
SSH ?= ssh
TAURI_BIN := solstone-windows-app

# Windows-only crates: their real build/test/lint runs on the Windows box
# (windows-rs + MSVC) via win-host-ci. Excluded from the local fast checks,
# which cover the cross-platform crates only (pure tier + capture-engine).
REMOTE_CRATES := --exclude $(TAURI_BIN) --exclude capture-wgc --exclude capture-wasapi --exclude platform-win --exclude capture-screen-encode

# The local Windows-target check compiles every crate except these two, whose
# graph builds `ring` and `aws-lc-sys` C sources and needs the MSVC tools only
# the build box has. ci-full builds and tests both natively there.
WIN_TARGET := x86_64-pc-windows-msvc
WIN_TARGET_NATIVE_C_CRATES := --exclude $(TAURI_BIN) --exclude pl-transport-win

# Remote build host. The Windows-only toolchain (Rust-MSVC, windows-rs, Tauri,
# Velopack, FlaUI) builds on a Windows build box; code + git stay on the dev host
# and only the build/test runs remotely, streamed back. Transport is git: a bundle
# of the exact working tree (committed or not) carried by scp and fetched on the
# box — no rsync, no remote `make`, no POSIX assumptions about the box. The box
# bootstrap (C:\sol\sw-ci.cmd) fetches the bundle, hard-checks-out, and runs
# scripts/win-ci.cmd. WIN_REMOTE_HOST is supplied by the build environment, never
# committed (public hygiene): WIN_REMOTE_HOST=user@host make win-host-ci.
WIN_REMOTE_HOST ?=
WIN_SCP ?= scp -o ControlMaster=auto -o ControlPath=/tmp/sw-%r@%h:%p -o ControlPersist=60s
# The in-repo v1 publisher is retired. Each changed app release gets a v2 record
# produced outside this repository, followed by an independent audit. Records are
# published at trust.solstone.app. Keep the v1 targets dormant.
# This flag alone does not authorize a v1 publish.
TRANSPARENCY_ACTIVATED ?= 0

.PHONY: install ui-deps-update rust-toolchain preflight-toolchain preflight-cargo-deny \
	        provision-cargo-deny provision-advisory-cargo-home preflight-release-tools build test ui-test pseudo-locale \
	        test-scripts gate-minisign ci ci-full i18n-dev check-windows-target audit contract purity-check rust-notices-check check-observer-contract check-rust-release-manifest check-release-advisory-config package prove-rust-release-native publish-transparency resign-transparency-pointer publish-origin publish publish-r2 \
	        publish-winget publish-scoop publish-packages check-channels \
	        pull-releases require-win-remote-host sync-win-host win-host-ci \
	        smoke screenshots journal-live brand-sync help

help:
	@echo "verbs: install ui-deps-update rust-toolchain provision-cargo-deny provision-advisory-cargo-home build test ci ci-full check-windows-target audit contract purity-check rust-notices-check check-observer-contract check-rust-release-manifest check-release-advisory-config package prove-rust-release-native publish-transparency resign-transparency-pointer smoke screenshots journal-live run clean"
	@echo "release: package runs the source-bound provenance transaction -> target/release-candidate/<VERSION>/ (requires EXPECTED_RELEASE_COMMIT, SOLSTONE_ADVISORY_TREE_SHA256, and the signed mirror packet environment)"
	@echo "proof: prove-rust-release-native RELEASE_DIR=<candidate> installs and smokes one exact signed candidate"
	@echo "delivery: publish-origin CANDIDATE_DIR=<candidate> FINALIZATION_RECEIPT=<json> SOURCE_CHECKOUT=<exact-source-tree> CLEARANCE=<json> PUBLICATION_RECEIPT=<json>"
	@echo "ci = repository-local code-landing checks; no remote host or private advisory mirror"
	@echo "ci-full = ci + release advisory config + the native Windows build/test, app crate included; needs WIN_REMOTE_HOST=user@host and SOLSTONE_ADVISORY_MIRROR_LOCATOR"

# Local dev-tooling setup. The Rust/MSVC toolchain is remote (see win-host-ci);
# locally we only set up the UI's JS deps when present. Run during local workspace setup.
install:
	@if [ -f ui/package.json ]; then npm --prefix ui ci; else echo "no local tooling to install"; fi

# The only dependency-update path. Network is permitted; review and commit the
# resulting ui/package-lock.json diff before using deterministic consumers.
ui-deps-update:
	npm --prefix ui install

# Re-vendor brand assets from the canonical brand source. CI verifies the
# committed output (it does not run brand-sync) — run this locally when the
# brand spec updates, then commit the diff.
#
# The app icon and its PNG are committed binaries in the brand source and are
# copied as-is. The tray set has no committed raster anywhere: it is built from
# the brand status marks by scripts/build-tray-icons.sh, which needs
# rsvg-convert and icotool. See that script for the frame table. Each of the
# five tray visuals has its own brand mark, and a twin carrying the attention dot.
brand-sync:
	@test -n "$(BRAND_DIR)" || { echo "brand: BRAND_DIR is required — point it at your brand asset directory (BRAND_DIR=/path/to/brand make brand-sync)"; exit 1; }
	@test -d "$(BRAND_DIR)" || { echo "brand: BRAND_DIR=$(BRAND_DIR) not found"; exit 1; }
	cp "$(BRAND_DIR)/windows/icon.ico"                                     src-tauri/icons/icon.ico
	cp "$(BRAND_DIR)/app-icon/png-transparent/app-icon-transparent-256.png" src-tauri/icons/icon.png
	@BRAND_DIR="$(BRAND_DIR)" sh scripts/build-tray-icons.sh
	@echo "brand: synced from $(BRAND_DIR)"

rust-toolchain:
	@version=$$(sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*$$/\1/p' rust-toolchain.toml | sed -n '1p'); \
	  test -n "$$version" || { echo "ERROR: unable to read rust-toolchain.toml channel" >&2; exit 1; }; \
	  rustup toolchain install "$$version" --profile minimal --component rustfmt --component clippy --target x86_64-pc-windows-msvc

preflight-toolchain:
	@sh scripts/preflight-toolchain.sh

preflight-cargo-deny:
	@CARGO="$(CARGO)" sh scripts/preflight-cargo-deny.sh

provision-cargo-deny:
	cargo install cargo-deny --version 0.20.2 --locked

# Build or refresh the checkout-local Cargo home whose advisory-dbs holds
# only the approved private RustSec mirror (docs/release-runbook.md's
# "provision a clean cargo home" step, made reproducible). check-release-
# advisory-config runs this automatically when CARGO_HOME is unset; call it
# directly to inspect or pre-warm the cache, or to point `make audit`/
# `make package` at the same isolated home via CARGO_HOME=target/advisory-
# cargo-home. Requires SOLSTONE_ADVISORY_MIRROR_LOCATOR.
provision-advisory-cargo-home:
	@sh scripts/advisory-cargo-home.sh

# Windows build-box release-tool observation only: no credentials or network.
preflight-release-tools:
	$(PWSH) -NoProfile -File packaging/preflight-release-tools.ps1

# Build the webview bundle + the binary. The webview is built FIRST: Tauri embeds
# ui/dist into the exe at cargo-compile time, so building it after would embed a
# stale bundle.
build: preflight-toolchain
	npm --prefix ui ci --offline
	npm --prefix ui run build
	$(CARGO) build --locked -p $(TAURI_BIN) --features custom-protocol

# Local cross-platform tests (pure tier + capture-engine), host-testable, no live
# target. The windows-only crates test remotely via win-host-ci.
test: preflight-toolchain
	$(CARGO) test --locked --workspace $(REMOTE_CRATES) --features pl-transport-win/awaiting-hold -- --skip transparency

# Explicit real TCP/TLS/process execution; native win-ci activates the same feature.
.PHONY: test-transport
test-transport: preflight-toolchain
	$(CARGO) test --locked -p pl-transport-win --features awaiting-hold,transport-tests

# Host-testable deterministic/package/publication policy checks on the Linux host.
test-scripts:
	python3 scripts/lib/rust-notices-vendor.test.py
	sh scripts/lib/deterministic-gates.test.sh
	sh scripts/lib/publication-guard.test.sh
	bash scripts/lib/publish-origin.test.sh
	sh scripts/lib/make-audit-ordering.test.sh
	sh scripts/lib/advisory-audit-real-tool.test.sh
	sh scripts/lib/make-package-ordering.test.sh
	sh scripts/lib/make-prove-native-ordering.test.sh
	sh scripts/lib/doc-stale-scan.test.sh
	sh scripts/lib/spl-pairing-authority-policy.test.sh
	sh scripts/lib/spl-ordinary-request-authority-policy.test.sh
	sh scripts/lib/spl-journal-bridge-authority-policy.test.sh
	sh scripts/lib/ac11-discovery-policy.test.sh

# UI unit tests (vitest+jsdom) on the Linux host. Materialize only the committed
# graph from the warmed cache; fail if the cache is incomplete.
ui-test:
	npm --prefix ui ci --offline
	npm --prefix ui run test

# Dev/test-only en-XA pseudo-locale sweep across ESM and Rust catalog templates
# and reachable UI states without mutating production catalog snapshots.
pseudo-locale:
	npm --prefix ui ci --offline
	node scripts/pseudo-locale.mjs --strict

# Code-landing gate: repository-local, fast, deterministic. fmt/deny/contract/
# purity are host-independent; clippy + test cover the cross-platform crates
# (pure tier + capture-engine); check-windows-target compiles the Windows-only
# code for the Windows target. It never reaches a remote host or the private
# advisory mirror. What it does not prove is printed at the end.
ci: preflight-toolchain preflight-cargo-deny
	sha256sum -c vendor/solstone-core-structured-exports.sha256
	sha256sum -c crates/folders-source/vendor/solstone-folder-eligibility.sha256
	sha256sum -c vendor/solstone-import-transfer.sha256
	sha256sum -c vendor/solstone-agent-sessions.sha256
	sha256sum -c vendor/solstone-notice-presentation.sha256
	node scripts/i18n.mjs --check
	$(CARGO) fmt --check
	$(CARGO) clippy --locked --workspace $(REMOTE_CRATES) --all-targets -- -D warnings
	$(MAKE) check-windows-target
	$(CARGO) run --locked -q -p xtask -- contract --check
	$(CARGO) run --locked -q -p xtask -- purity-check
	$(CARGO) run --locked -q -p xtask -- rust-notices check
	$(MAKE) check-observer-contract
	MANIFEST= RELEASE_DIR= $(MAKE) check-rust-release-manifest
	$(CARGO) test --locked --workspace $(REMOTE_CRATES) --features pl-transport-win/awaiting-hold -- --skip transparency
	$(CARGO) deny --offline --locked check bans licenses sources
	$(MAKE) ui-test
	$(MAKE) test-scripts
	@echo "ci: not run here: native Windows build/test, the app crate ($(TAURI_BIN)), pl-transport-win on Windows, release advisory config (make ci-full); pl-transport-win's real TCP/TLS/process tests (make test-transport); package, install, sign, smoke"

# Windows-target compile of every crate whose build needs no MSVC tools, from
# any host. Catches Windows-only (cfg(windows)) type errors that the host build
# never compiles. The two native-C crates are compiled natively by ci-full.
check-windows-target: preflight-toolchain
	$(CARGO) check --locked --target $(WIN_TARGET) --workspace $(WIN_TARGET_NATIVE_C_CRATES)

# Full operator gate on the final tree: the code-landing gate, the release
# advisory config against the private mirror, then the native Windows build and
# test on the build box, app crate included. Coding agents run `make ci` only.
ci-full:
	sha256sum -c vendor/solstone-core-structured-exports.sha256
	sha256sum -c crates/folders-source/vendor/solstone-folder-eligibility.sha256
	sha256sum -c vendor/solstone-import-transfer.sha256
	sha256sum -c vendor/solstone-agent-sessions.sha256
	sha256sum -c vendor/solstone-notice-presentation.sha256
	$(MAKE) ci
	$(MAKE) check-release-advisory-config
	$(MAKE) win-host-ci

i18n-dev:
	node scripts/i18n.mjs --channel development

# Verify the signed advisory packet and self-contained bundle, then check the
# locked graph against the contained database with network access disabled.
audit:
	@set -eu; if [ -z "$${SOLSTONE_ADVISORY_MIRROR_LOCATOR:-}" ]; then echo "ERROR: SOLSTONE_ADVISORY_MIRROR_LOCATOR is required; supply all four signed advisory packet values and retry." >&2; exit 1; fi; if [ -z "$${SOLSTONE_ADVISORY_RECEIPT:-}" ]; then echo "ERROR: SOLSTONE_ADVISORY_RECEIPT is required; supply all four signed advisory packet values and retry." >&2; exit 1; fi; if [ -z "$${SOLSTONE_ADVISORY_MIRROR_PUB:-}" ]; then echo "ERROR: SOLSTONE_ADVISORY_MIRROR_PUB is required; supply all four signed advisory packet values and retry." >&2; exit 1; fi; if [ -z "$${SOLSTONE_ADVISORY_BUNDLE:-}" ]; then echo "ERROR: SOLSTONE_ADVISORY_BUNDLE is required; supply all four signed advisory packet values and retry." >&2; exit 1; fi
	@sh scripts/preflight-toolchain.sh
	@CARGO="$(CARGO)" sh scripts/preflight-cargo-deny.sh
	@CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- advisory-audit

# Regenerate automation-contract.json, setup-handoff-contract.json, and the ui codegen; the operator commits.
contract: preflight-toolchain
	$(CARGO) run --locked -q -p xtask -- contract

# Structural gate: the `windows` family must not reach a strict member's shipped
# normal+build graph. Dev-only reachability never ships; `xtask` is reviewed tooling.
purity-check: preflight-toolchain
	$(CARGO) run --locked -q -p xtask -- purity-check

# Lock-bound check: committed Rust crate license bodies match Cargo.lock.
rust-notices-check: preflight-toolchain
	$(CARGO) run --locked -q -p xtask -- rust-notices check

# Local offline observer-client contract structural/behavioral evidence only.
check-observer-contract: preflight-toolchain
	@echo "local offline observer-client authority bundle structural/behavioral evidence"
	CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- observer-contract check
	CARGO_NET_OFFLINE=true $(CARGO) test --locked -p xtask observer_contract
	CARGO_NET_OFFLINE=true $(CARGO) test --locked -p observer-pl observer_contract_authority
	CARGO_NET_OFFLINE=true $(CARGO) test --locked -p pl-transport-win --lib

# Offline schema, semantic, ledger, current-bundle, and deterministic-render gate.
check-rust-release-manifest: preflight-toolchain
	@echo "offline Rust release-manifest evidence"
	MANIFEST="$(MANIFEST)" RELEASE_DIR="$(RELEASE_DIR)" CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- rust-release-manifest check
	CARGO_NET_OFFLINE=true $(CARGO) test --locked -p xtask rust_release_manifest

# Offline real-pin acceptance for the deterministic release advisory config.
# The default cargo-deny cache is only the source snapshot; the check itself
# always uses the isolated target/release-advisory-db path written into config.
# When the caller has not pointed CARGO_HOME at an already-provisioned mirror
# cache, self-provision a checkout-local one (scripts/advisory-cargo-home.sh)
# so this gate is reproducible on any host without hand-built scratch state
# and never collides with an ambient ~/.cargo/advisory-dbs that also carries
# cargo-deny's public default cache. An explicit CARGO_HOME is honored as-is.
check-release-advisory-config: preflight-toolchain preflight-cargo-deny
	@set -eu; \
	  mirror_locator="$${SOLSTONE_ADVISORY_MIRROR_LOCATOR:-}"; \
	  if [ -z "$$mirror_locator" ]; then \
	    echo "ERROR: SOLSTONE_ADVISORY_MIRROR_LOCATOR is required; set it to the approved private mirror Git URL and retry." >&2; \
	    exit 1; \
	  fi; \
	  cargo_home="$${CARGO_HOME:-}"; \
	  if [ -z "$$cargo_home" ]; then \
	    cargo_home=$$(SOLSTONE_ADVISORY_MIRROR_LOCATOR="$$mirror_locator" sh scripts/advisory-cargo-home.sh) || exit 1; \
	  fi; \
	  host_db_root="$$cargo_home/advisory-dbs"; \
	  fail_unsafe_advisory_cache() { \
	    echo "ERROR: advisory database root or child under $$host_db_root is unsafe/inaccessible; use a clean/isolated cargo home containing the approved mirror cache, then retry." >&2; \
	    exit 1; \
	  }; \
	  if [ -L "$$host_db_root" ] || [ ! -d "$$host_db_root" ] || [ ! -r "$$host_db_root" ] || [ ! -x "$$host_db_root" ]; then \
	    fail_unsafe_advisory_cache; \
	  fi; \
	  if ! find "$$host_db_root" -mindepth 1 -maxdepth 1 -print >/dev/null; then \
	    fail_unsafe_advisory_cache; \
	  fi; \
	  host_repo=; \
	  host_repo_count=0; \
	  for c in "$$host_db_root"/* "$$host_db_root"/.[!.]* "$$host_db_root"/..?*; do \
	    if [ ! -e "$$c" ] && [ ! -L "$$c" ]; then \
	      if [ "$$c" = "$$host_db_root/*" ] || [ "$$c" = "$$host_db_root/.[!.]*" ] || [ "$$c" = "$$host_db_root/..?*" ]; then \
	        continue; \
	      fi; \
	      fail_unsafe_advisory_cache; \
	    fi; \
	    child_name=$${c##*/}; \
	    if [ "$$child_name" = db.lock ]; then \
	      if [ -f "$$c" ] && [ ! -L "$$c" ]; then \
	        continue; \
	      fi; \
	      fail_unsafe_advisory_cache; \
	    fi; \
	    if [ -d "$$c" ] && [ ! -L "$$c" ] && [ -d "$$c/.git" ] && [ ! -L "$$c/.git" ]; then \
	      host_repo_count=$$(($$host_repo_count + 1)); \
	      if [ "$$host_repo_count" -eq 1 ]; then \
	        host_repo=$$c; \
	      fi; \
	      continue; \
	    fi; \
	    fail_unsafe_advisory_cache; \
	  done; \
	  if [ "$$host_repo_count" -ne 1 ]; then \
	    echo "ERROR: advisory database root $$host_db_root does not contain exactly one contained mirror repository; use a clean/isolated cargo home containing the approved mirror cache, then retry." >&2; \
	    exit 1; \
	  fi; \
	  repo_root=$$(pwd -P); \
	  if [ -L "$$repo_root/target" ]; then \
	    echo "ERROR: target is a symlink; restore a real checkout-local target directory, then retry." >&2; \
	    exit 1; \
	  fi; \
	  mkdir -p "$$repo_root/target"; \
	  isolated="$$repo_root/target/release-advisory-db"; \
	  if [ -L "$$isolated" ] || { [ -e "$$isolated" ] && [ ! -d "$$isolated" ]; }; then \
	    echo "ERROR: target/release-advisory-db is not a real directory; remove the unsafe entry and retry." >&2; \
	    exit 1; \
	  fi; \
	  stage=$$(mktemp -d "$$repo_root/target/.release-advisory-db-map.XXXXXX"); \
	  db_lock=; \
	  cleanup() { \
	    if [ -n "$$db_lock" ] && [ -f "$$db_lock" ] && [ ! -L "$$db_lock" ]; then rm -f "$$db_lock"; fi; \
	    rm -rf "$$stage"; \
	  }; \
	  trap cleanup EXIT HUP INT TERM; \
	  mkdir "$$stage/new"; \
	  cp -a "$$host_repo" "$$stage/new/"; \
	  repo_name=$${host_repo##*/}; \
	  [ -d "$$stage/new/$$repo_name/.git" ] || { echo "ERROR: mapped advisory cache lacks its Git repository; use a clean/isolated cargo home containing the approved mirror cache, then retry." >&2; exit 1; }; \
	  previous=; \
	  if [ -d "$$isolated" ]; then \
	    previous="$$stage/previous"; \
	    mv "$$isolated" "$$previous"; \
	  fi; \
	  if ! mv "$$stage/new" "$$isolated"; then \
	    [ -z "$$previous" ] || mv "$$previous" "$$isolated"; \
	    echo "ERROR: isolated RustSec cache mapping failed; restore target permissions and retry." >&2; \
	    exit 1; \
	  fi; \
	  [ -z "$$previous" ] || rm -rf "$$previous"; \
	  check_dir="$$repo_root/target/release-advisory-config-check"; \
	  if [ -L "$$check_dir" ] || { [ -e "$$check_dir" ] && [ ! -d "$$check_dir" ]; }; then \
	    echo "ERROR: advisory config check output is not a real directory; remove the unsafe entry and retry." >&2; \
	    exit 1; \
	  fi; \
	  mkdir -p "$$check_dir"; \
	  config="$$check_dir/deny.toml"; \
	  if [ -L "$$config" ] || { [ -e "$$config" ] && [ ! -f "$$config" ]; }; then \
	    echo "ERROR: advisory config check output is not a regular file; remove the unsafe entry and retry." >&2; \
	    exit 1; \
	  fi; \
	  rm -f "$$config"; \
	  SOLSTONE_ADVISORY_MIRROR_LOCATOR="$$mirror_locator" CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- rust-release-manifest advisory-config --db-root "$$isolated" --out "$$config"; \
	  $(CARGO) deny --locked --version; \
	  db_lock="$$isolated/db.lock"; \
	  CARGO_NET_OFFLINE=true $(CARGO) deny --locked --offline --config "$$config" check advisories; \
	  if [ -L "$$db_lock" ] || { [ -e "$$db_lock" ] && [ ! -f "$$db_lock" ]; }; then \
	    echo "ERROR: cargo-deny advisory lock is not a regular file; remove the unsafe target/release-advisory-db/db.lock entry and retry." >&2; \
	    exit 1; \
	  fi; \
	  rm -f "$$db_lock"

# Thin bootstrap into the one source-bound build-to-finalize transaction.
# package.ps1 performs defense-in-depth preflight/version/lock gates; xtask owns
# the authoritative source binding and every native build/package action.
package:
	@set -eu; \
	  if [ -z "$${EXPECTED_RELEASE_COMMIT:-}" ]; then \
	    echo "ERROR: EXPECTED_RELEASE_COMMIT is required; set it to the full lowercase 40-hex release commit and retry." >&2; \
	    exit 1; \
	  fi; \
	  advisory_digest="$${SOLSTONE_ADVISORY_TREE_SHA256:-}"; \
	  if [ "$${#advisory_digest}" -ne 64 ]; then \
	    echo "ERROR: SOLSTONE_ADVISORY_TREE_SHA256 is required as 64 lowercase hex; supply the reviewed isolated RustSec archive digest and retry." >&2; \
	    exit 1; \
	  fi; \
	  case "$$advisory_digest" in *[!0-9a-f]*) echo "ERROR: SOLSTONE_ADVISORY_TREE_SHA256 is required as 64 lowercase hex; supply the reviewed isolated RustSec archive digest and retry." >&2; exit 1 ;; esac; \
	  if [ -z "$${SOLSTONE_ADVISORY_MIRROR_LOCATOR:-}" ]; then \
	    echo "ERROR: SOLSTONE_ADVISORY_MIRROR_LOCATOR is required; set the approved private mirror locator and retry." >&2; \
	    exit 1; \
	  fi; \
	  if [ -z "$${SOLSTONE_ADVISORY_RECEIPT:-}" ]; then \
	    echo "ERROR: SOLSTONE_ADVISORY_RECEIPT is required; set the signed mirror freshness receipt body path and retry." >&2; \
	    exit 1; \
	  fi; \
	  if [ -z "$${SOLSTONE_ADVISORY_MIRROR_PUB:-}" ]; then \
	    echo "ERROR: SOLSTONE_ADVISORY_MIRROR_PUB is required; set the approved mirror public-key path and retry." >&2; \
	    exit 1; \
	  fi; \
	  sign_arg=; \
	  case "$${SOLSTONE_SIGN:-}" in \
	    "") ;; \
	    1) sign_arg=-Sign ;; \
	    *) echo "ERROR: SOLSTONE_SIGN must be exactly 1 when signing is requested; unset it for unsigned finalization and retry." >&2; exit 1 ;; \
	  esac; \
	  delta_arg=; \
	  if [ -n "$${SOLSTONE_DELTA_BASE_FULL:-}" ]; then \
	    delta_arg="-DeltaBaseFull $${SOLSTONE_DELTA_BASE_FULL}"; \
	  fi; \
	  if [ -n "$$sign_arg" ]; then \
	    GIT="$(GIT)" $(PWSH) -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -Sign $$delta_arg; \
	  else \
	    GIT="$(GIT)" $(PWSH) -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 $$delta_arg; \
	  fi

# Strict native install/smoke proof for one already-finalized signed candidate.
# Build then invoke directly: cargo run adds rustup's toolchain bin to PATH, making
# signed-preflight cargo/rustc resolution ambiguous. configured_cargo() otherwise
# loses cargo run's injected CARGO; SOLSTONE_VERSION_GATE_CARGO prevents PATH fallback.
prove-rust-release-native:
	@set -eu; \
	  if [ -z "$(RELEASE_DIR)" ]; then \
	    echo "ERROR: RELEASE_DIR is required; pass target/release-candidate/<VERSION> and retry." >&2; \
	    exit 1; \
	  fi; \
	  target_dir="$${CARGO_TARGET_DIR:-target}"; \
	  CARGO_NET_OFFLINE=true $(CARGO) build --locked -q -p xtask; \
	  xtask_bin="$$target_dir/debug/xtask"; \
	  if [ ! -x "$$xtask_bin" ]; then \
	    xtask_bin="$$target_dir/debug/xtask.exe"; \
	  fi; \
	  if [ ! -x "$$xtask_bin" ]; then \
	    echo "ERROR: built xtask executable not found at $$target_dir/debug/xtask or $$target_dir/debug/xtask.exe; restore CARGO_TARGET_DIR consistency and retry." >&2; \
	    exit 1; \
	  fi; \
	  SOLSTONE_PROOF_POWERSHELL="$(PWSH)" SOLSTONE_VERSION_GATE_CARGO="$(CARGO)" CARGO_NET_OFFLINE=true "$$xtask_bin" rust-release-manifest prove-native --release-dir "$(RELEASE_DIR)"

# Publish evidence for one already-delivered validated candidate. Artifact bytes
# go only to the operator archive channel; the public surface receives evidence.
publish-transparency:
	@set -eu; \
	  if [ "$(TRANSPARENCY_ACTIVATED)" != 1 ]; then \
	    echo "the in-repo v1 transparency publisher is retired; v2 app records are produced outside this repository (see trust.solstone.app); TRANSPARENCY_ACTIVATED=1 does not by itself authorize a publish" >&2; \
	    exit 2; \
	  fi; \
	  if [ -z "$(RELEASE_DIR)" ]; then \
	    echo "ERROR: RELEASE_DIR is required; pass target/release-candidate/<VERSION> and retry transparency publication." >&2; \
	    exit 1; \
	  fi; \
	  CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- transparency publish --release-dir "$(RELEASE_DIR)"

# Refresh only the signed latest pointer. This deliberately has no candidate input.
resign-transparency-pointer:
	@test "$(TRANSPARENCY_ACTIVATED)" = 1 || { echo "the in-repo v1 transparency publisher is retired; v2 app records are produced outside this repository (see trust.solstone.app); TRANSPARENCY_ACTIVATED=1 does not by itself authorize a publish" >&2; exit 2; }
	CARGO_NET_OFFLINE=true $(CARGO) run --locked -q -p xtask -- transparency resign-pointer

# Real-tool acceptance for the declared minisign development prerequisite.
gate-minisign:
	sh scripts/gate-minisign.sh

# The aggregate publisher is separate from the fail-closed direct entry points.
publish-origin:
	@test -n "$(strip $(CANDIDATE_DIR))" || { echo "ERROR: CANDIDATE_DIR is required" >&2; exit 2; }
	@test -n "$(strip $(FINALIZATION_RECEIPT))" || { echo "ERROR: FINALIZATION_RECEIPT is required" >&2; exit 2; }
	@test -n "$(strip $(SOURCE_CHECKOUT))" || { echo "ERROR: SOURCE_CHECKOUT is required" >&2; exit 2; }
	@test -n "$(strip $(CLEARANCE))" || { echo "ERROR: CLEARANCE is required" >&2; exit 2; }
	@test -n "$(strip $(PUBLICATION_RECEIPT))" || { echo "ERROR: PUBLICATION_RECEIPT is required" >&2; exit 2; }
	bash scripts/publish-origin.sh --candidate-dir "$(CANDIDATE_DIR)" --package-signature "$(PACKAGE_SIGNATURE)" --finalization-receipt "$(FINALIZATION_RECEIPT)" --source-checkout "$(SOURCE_CHECKOUT)" --clearance "$(CLEARANCE)" --receipt "$(PUBLICATION_RECEIPT)"

# Direct publication is fail-closed. These entry points remain visible while
# publication ownership stays at the aggregate provenance boundary above.
publish:
	sh scripts/publish-gh.sh

publish-r2:
	sh scripts/publish-r2.sh

publish-winget:
	sh scripts/publish-winget.sh

publish-scoop:
	sh scripts/publish-scoop.sh

publish-packages: publish-winget publish-scoop

# Assert the package-manager channels carry the metadata-derived current release.
# Read-only; it never publishes or repairs channel drift.
check-channels:
	sh scripts/check-channels.sh

# Pull the box's packed Releases/ for a controlled aggregate workflow.
# The box checks the working tree out under ~/swbuild (sync-win-host's bundle).
pull-releases: require-win-remote-host
	rm -rf Releases
	$(WIN_SCP) -r $(WIN_REMOTE_HOST):swbuild/Releases Releases
	@echo "pulled Releases/ from $(WIN_REMOTE_HOST)"

# Launch the installed app in Session 1, then run the load-bearing health/render
# smoke directly from Session 0. Live target - run on the build box.
smoke:
	$(PWSH) -File scripts/smoke.ps1

# Capture Settings/About in Session 1. Live target - run on the build box.
screenshots:
	$(PWSH) -File scripts/screenshot.ps1

# Validate the native Journal window against a committed mock journal.
# Live target - VPE-run on the build box, not part of ci.
journal-live:
	$(PWSH) -File scripts/journal-window-live.ps1

# Launch from the tree and tail the logs.
run:
	$(PWSH) -File scripts/run.ps1

clean:
	$(CARGO) clean
	rm -rf ui/dist Releases

# ── Remote build host ─────────────────────────────────────────────────────────
require-win-remote-host:
	@test -n "$(WIN_REMOTE_HOST)" || (echo "Set WIN_REMOTE_HOST=user@host" >&2; exit 2)

# Bundle the exact working tree (incl. uncommitted) and ship it to the box.
# Internal transfer step; win-host-ci serializes runs, and its HEAD check rejects out-of-band bundle overwrites.
sync-win-host: require-win-remote-host
	@WIN_REMOTE_HOST="$(WIN_REMOTE_HOST)" GIT="$(GIT)" SCP="$(SCP)" sh scripts/sync-win-host.sh

# Native leg of ci-full: preflights, workspace and app-crate build and tests, contract, and purity; accept only the exact transferred snapshot HEAD.
# The live FlaUI smoke + lifecycle matrix are operator-direct, not part of this.
win-host-ci: require-win-remote-host
	@WIN_REMOTE_HOST="$(WIN_REMOTE_HOST)" GIT="$(GIT)" SCP="$(SCP)" SSH="$(SSH)" sh scripts/win-host-ci.sh
