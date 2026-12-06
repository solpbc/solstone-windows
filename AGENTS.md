# solstone-windows

Development guide for coding agents working in this repository. This file is the
canonical agent guide; `CLAUDE.md` is a symlink to it. It holds directives and
engineering context for changing the code here, not a description of the
product.

## 1. Project Overview

This repo builds the windows tray app (`solstone-windows-app`): per-user,
non-elevated, one process per session. A new install starts with each source off
and writes no source media until the owner turns one on. An install that already ran
keeps its saved source choices; an install without saved choices, an older one
included, opens setup with each source off. Other files on disk never stand in for
the owner's choices.
Enabled screen, system-audio, and microphone segments go to local disk on
5-minute clock boundaries and, once paired, into your journal. Journal data and
service behavior live in the journal repository.

This is a public open-source repo. Keep every visible file clean of private
operational context, internal paths, personal machine names, and unreleasable
history. Reference only the public charter and license.

## 2. Principles

- **KISS / YAGNI.** Build for a current requirement only; do not add
  speculative machinery, options, or crates for a case that does not exist yet.
- **Honest state, always earned.** Never render `observing` / `ok` unless the
  durable fact is true. `AppPhase::Observing` is *computed* by the reducer, never
  settable. "No microphone input device" is a first-class `SourceState`, not an
  error.
- **Privacy is architecture.** Never add analytics, telemetry, tracking SDKs,
  crash reporters, or phone-home; the privacy denylist in `deny.toml` enforces
  it at the dependency-graph level (§ 8).
- **Quarantine the platform.** Direct `windows` / `windows-rs` use in shipped
  code stays in the audited, target-gated platform-tier crates
  (`capture-screen-encode`, `capture-wgc`, `capture-wasapi`, `platform-win`,
  `pl-transport-win`, `tile-host`). The Windows family is forbidden in each strict member's
  shipped (normal+build) graph; dev-only reachability is out of scope because
  dev-dependencies never ship. `xtask` is reviewed Windows-capable build tooling:
  its reparse support and pinned offline jsonschema validator may reach
  `windows-link`, but it never ships. The pure tier carries
  `#![forbid(unsafe_code)]` and is host-testable. Dependency arrows never point
  pure → platform.
- **No GitHub Actions release path.** Releases are operator-driven, by hand, from
  a known build box via local `make`. `.github/workflows/` does not exist, by
  policy, permanently.
- **Agent-native CLI surface.** `--dump-state` / `/healthz` expose the honest
  state; `--check-update` readies an update headlessly (check + download + stage)
  and `--apply-update` installs the staged one (the CLI analogs of the in-app
  check / relaunch-to-install); atomic `make` verbs wrap every multi-step
  operation. Never hand-chain `cargo build` → `vpk pack` or any publication
  transport; invoke the packaging verb. The aggregate provenance publisher handles R2; the required GitHub mirror is a separate operator step.
- **Shared protocols are code.** The AutomationId identifiers and the
  health/state token vocabulary are a generated, committed,
  drift-gated `automation-contract.json`; not prose. The source of truth is the
  `observer-contract` crate; the state-token vocabulary derives from the
  `observer-model` enums.
- **Per-user, single-process.** `%LocalAppData%`, no UAC, one per-session named
  mutex. Capture runs in-process; the separate capture-worker split is a
  deferred, named escape hatch; do not build it without a soak-instability
  reason.

## 3. Commands

| Verb | Does |
|---|---|
| `make rust-toolchain` | idempotently install the exact pinned Rust toolchain, rustfmt, clippy, and Windows MSVC target |
| `make build` | `cargo build` the binary + `npm run build` the webview → `ui/dist` |
| `make test` | repository-local workspace tests; real transport and process fixtures require the full test lane |
| `make test-transport` | explicit host execution of all transport tests, including TCP/TLS peers and process fixtures |
| `make ci` | the code-landing gate, repository-local: host fmt/clippy/contract/tests · Windows-target check · offline locked bans/licenses/sources · UI/shell tests; no remote host |
| `make check-windows-target` | `cargo check` every crate for `x86_64-pc-windows-msvc` from any host, except the two whose graph compiles C with MSVC tools (`pl-transport-win`, the app) |
| `make ci-full` | the operator gate on the final tree: `make ci`, then `check-release-advisory-config`, then `win-host-ci` (native build/test, app crate included); coding agents run `make ci` only |
| `make audit` | verify the signed advisory packet and self-contained bundle, then check advisories against the locked graph offline |
| `make contract` | regenerate `automation-contract.json` and `setup-handoff-contract.json` + the ui codegen; commit the result |
| `make check-observer-contract` | offline local structural/behavioral verification of the pinned observer-client authority bundle |
| `make check-rust-release-manifest` | offline schema, checkout binding, ledger, current-bundle, and deterministic-render verification; mode selected by `MANIFEST` or `RELEASE_DIR` |
| `make check-release-advisory-config` | materialize the isolated release advisory config and prove the real pinned cargo-deny accepts it offline |
| `make package` | source-bound build-to-finalize transaction → `target/release-candidate/<VERSION>/`; requires full lowercase `EXPECTED_RELEASE_COMMIT`, reviewed `SOLSTONE_ADVISORY_TREE_SHA256`, and the signed mirror packet environment documented in the release runbook (unsigned unless `SOLSTONE_SIGN=1`) |
| `make prove-rust-release-native RELEASE_DIR=<candidate>` | strict signed-candidate install and explicit-binary smoke → `target/release-evidence/<VERSION>/windows-native-proof.json` |
| `make publish-origin CANDIDATE_DIR=<candidate> FINALIZATION_RECEIPT=<json> SOURCE_CHECKOUT=<exact-source-tree> CLEARANCE=<json> PUBLICATION_RECEIPT=<json>` | validate the retained signed candidate, exact clean source, and clearance document bound to the candidate/channel; publish immutable archive/versioned bytes before mutable Velopack metadata, write `releases.win.json` last, GET/compare every public byte, and emit a receipt; does not publish to GitHub |
| `make publish-transparency RELEASE_DIR=<candidate>` | not active for this product: exits 2 unless `TRANSPARENCY_ACTIVATED=1`, and is not a release step (see § 7 below) |
| `make resign-transparency-pointer` | not active for this product: exits 2 unless `TRANSPARENCY_ACTIVATED=1` |
| `make publish-r2` | fail-closed direct-publication guard; R2 publication belongs to the aggregate provenance publisher |
| `make pull-releases` | pull the box's packed `Releases/` for a controlled aggregate workflow; does not publish |
| `make publish` | fail-closed direct-publication guard; publish the required exact-byte GitHub mirror separately after aggregate R2 publication |
| `make smoke` | Session-1 scheduled-task FlaUI smoke vs the installed app |
| `make run` | launch from the tree + tail `%LocalAppData%\Solstone\logs\` |
| `make clean` | `cargo clean` + remove `ui/dist` and `Releases/` |

### Target evidence

| Repository entry point | Evidence class | Exact claim |
|---|---|---|
| `make test`, `make ui-test`, `make test-scripts`, and the host Rust legs of `make ci` | Host evidence | Linux-host formatting, compilation/tests for the host-testable subset, UI tests, and shell policy |
| `make check-windows-target` (in `make ci`) | Cross-target compile evidence | Type-checks Windows-only (`cfg(windows)`) code for the Windows target without MSVC tools; no linking, no tests, and not `pl-transport-win` or the app crate |
| `make audit` | Host evidence | Verifies the pinned signing identity and fresh receipt, proves a self-contained bundle advertises only `HEAD` and `refs/heads/main` at the signed commit, materializes one full clean isolated checkout, and runs the pinned cargo-deny offline; temporary database bytes are removed before the success witness is emitted as a single line of canonical JSON |
| `make purity-check` | Cross-target classification evidence | Enumerates every workspace member from `cargo metadata` and inspects each exactly once with `cargo tree --target all --all-features -e normal,build`; the Windows family is forbidden in each strict member's shipped (normal+build) graph. Dev-only reachability is out of scope because dev-dependencies never ship; the reviewed Windows-capable set includes platform/composition/app members and `xtask` build tooling. Unknown or stale exceptions fail. This does not compile or link MSVC code |
| `make rust-notices-check` | Host evidence | Committed `RUST_DEPENDENCY_NOTICES.txt` matches `Cargo.lock` via `packaging/rust-notices/index.json`. Crate license reproduction, not a prebuilt-binary determination; see `packaging/rust-notices/` |
| `make check-rust-release-manifest` | Host evidence | Offline exact-schema and semantic self-check with no environment selector; `MANIFEST=<path>` verifies one manifest and its named sibling bytes without claiming completeness; `RELEASE_DIR=<path>` classifies one exact flat current-only bundle |
| `make publish-transparency RELEASE_DIR=<candidate>` | Host-orchestrated publication (not active) | Re-validates a snapshot, retains candidate artifact bytes only through the operator archive channel, and publishes an immutable signed entry plus derived mutable pointers through conditional HTTP operations; host tests use fakes and do not prove a real bucket |
| `make win-host-ci` → `scripts/win-ci.cmd` (in `make ci-full`) | Native-target evidence | Windows build/test for the workspace with the full transport tests enabled, then the UI build and the app crate's tests and `custom-protocol` binary, plus contract and purity checks; the caller matches the box's reported HEAD, `Cargo.lock` SHA-256, and `ui/package-lock.json` SHA-256 to the transferred binding; no app package, install, sign, or smoke |
| `make package` / `scripts/win-package.cmd` | Package-finalization evidence | One source-bound transaction builds, packs, optionally signs and verifies, renders evidence, and atomically promotes the exact current-only candidate; it does not install, smoke, or publish |
| `make prove-rust-release-native RELEASE_DIR=<candidate>` | Native-proof orchestration | Strictly classifies one signed candidate before resolving native action tools, then installs and explicitly smokes its bytes; read-only checkout-fact acquisition precedes classification, fake action seams are host-tested, and a green real receipt is box evidence |
| `make publish-origin ...` | Host-orchestrated release-origin publication | Re-validates the exact eight-file candidate, signed-verification finalization receipt, packaged executable digest, and exact clean source commit, then validates a clearance document bound to the candidate/channel; a fail-closed R2 mutex serializes the channel, versioned archive/live objects use conditional create and refuse byte changes, each mutable object also uses snapshot-ETag compare-and-swap, `releases.win.json` is conditionally promoted last, and every live public GET is byte-compared before an atomic receipt. CI exercises ordering, mocked 412 conflicts including stale-feed refusal, lock exclusion, interruption/retry, immutability and refusal paths against fakes; only an approved live run proves R2 |

Linux cannot link the Windows MSVC target, and the native C crypto crates (`ring`
and `aws-lc-sys`) need the MSVC tools, so the host cross-target check type-checks
without linking and skips the two crates whose graph compiles those C sources. `make ci` needs npm and the warmed
cargo and npm caches, but no remote host or private advisory mirror. Its
cargo-deny bans/licenses/sources sub-gate is offline. `make ci-full` adds the
native build box (`WIN_REMOTE_HOST`) and the private advisory mirror
(`SOLSTONE_ADVISORY_MIRROR_LOCATOR`).

All gated project dependency resolution holds `Cargo.lock` with `--locked`. The
one deliberate dependency-update path is `cargo update -p <crate>`: review and
commit the resulting `Cargo.lock`, then rerun `make ci`; rerun `make audit` with
`SOLSTONE_ADVISORY_MIRROR_LOCATOR`, `SOLSTONE_ADVISORY_RECEIPT`,
`SOLSTONE_ADVISORY_MIRROR_PUB`, and `SOLSTONE_ADVISORY_BUNDLE` set to one current
signed advisory packet.

The workspace lint floor denies unsafe code. Item-level exceptions may exist only
inside the six audited platform crates named above; crate-wide
`#![allow(unsafe_code)]` is forbidden.

**Off-Windows dev host:** the Rust-MSVC / windows-rs / Tauri toolchain only builds
on Windows, so on a non-Windows dev host the native leg runs on the Windows build
box: `WIN_REMOTE_HOST=user@host make ci-full`, or `make win-host-ci` alone. It refuses untracked non-ignored
files and an unmerged index, then snapshots the exact committed, staged, and
unstaged tracked working tree into a uniquely named, verified bundle on the
CAS-guarded stable `refs/heads/__swsync` ref. A common-directory flock serializes
overlapping runs; `flock` is required on the Linux driver host, with no unlocked
fallback. The caller ships the bundle over SSH as `swbuild.bundle` (git bundle +
scp; no rsync); the box bootstrap hard-checks it out under `~/swbuild` and runs
`scripts/win-ci.cmd`. The transferred
`target/win-host-ci-source-binding.json` carries the exact snapshot commit plus
the SHA-256 of `Cargo.lock` and `ui/package-lock.json`. Before byte-changing work,
the box requires a clean checkout and all three values; the caller accepts the
result only when exactly one matching `WIN_CI_HEAD`,
`WIN_CI_CARGO_LOCK_SHA256`, and `WIN_CI_UI_LOCK_SHA256` precede `WIN_CI_OK`.
`WIN_REMOTE_HOST` is supplied by your environment, never committed. When the build box is reserved for a release run, set `SOLPBC_WINBUILD_TRAIN` to that run's reservation name and the gate carries it into the box's remote process; the name bypasses the reservation only, never another hold; unset, it adds nothing. The live FlaUI
smoke + lifecycle matrix stay operator-direct on the box (not part of
`win-host-ci`).

Build-box gotchas: the FlaUI harness targets **net48** and needs
`Accessibility.dll` in the publish layout; invoke `.cmd` shims via `cmd.exe /c`;
use explicit tool paths until `PATH` refreshes after a package install; the smoke
runs via a scheduled task into Session 1. **Keep `.ps1` scripts ASCII-only** —
Windows PowerShell 5.1 (the box default shell) reads a non-BOM `.ps1` in the
system codepage, so a UTF-8 em-dash or smart-quote corrupts and can break string
parsing (e.g. an em-dash inside a `throw "..."` aborts `vpk pack`). Use plain `-`
and `'`/`"` in scripts that run on the box.

## 4. Source Layout

```text
crates/
  ── pure tier ── (no `windows` in the shipped normal+build graph; #![forbid(unsafe_code)]; host-testable)
  observer-model/      shared vocabulary + the source traits + HealthDump
  observer-segment/    5-min clock-boundary rotation + segment-key math
  observer-state/      honest reducer — Observing is computed, never settable
  observer-health/     --dump-state / /healthz serialization of HealthDump
  observer-recovery/   incomplete-segment scan/finalize over a RecoveryFs trait
  observer-lifecycle/  backoff + circuit-breaker state machine
  observer-contract/   AutomationId source of truth + the JSON generator
  observer-pl/         protocol-v3 wire + multipart + custody + civil date (pure)
  observer-audio/      combine + downmix + resample + FLAC-encode segment audio
  ── platform tier ── (windows-rs quarantine, target-gated; unsafe only here)
  capture-wgc/         Windows.Graphics.Capture screen source
  capture-wasapi/      WASAPI loopback system audio + eCapture mic (owns NoInputDevice)
  platform-win/        session/power pump, named-mutex, %LocalAppData%, fs impls
  pl-transport-win/    framed-mTLS transport (rustls) + observer client + upload coordinator + heartbeat
  tile-host/           verified in-memory DASL web tile package and locked-down WebView2 host
  ── composition tier ──
  capture-engine/      orchestrator: sources→writer→rotation→state→recovery
  obsidian-source/     the Obsidian vault source: the vault engine's schedule and journal seam
  screenshots-source/  the screenshots source: folder rules, ledger, pause windows and delivery over a journal seam
src-tauri/             the binary: tray + Settings/About + IPC + arg dispatch
ui/                    WebView2 front-end (vanilla TS + Vite); pure renderer
xtask/                 cargo xtask: contract [--check], purity-check, rust-notices check, version-gate, package, dev
contracts/observer-client/ test-only vendored authority bytes + checked consumer adoption metadata
contracts/spl-pair-link/   test-only vendored SPL pair-link definition bundle + sibling-style adoption record
contracts/device-migration/ test-only vendored journal device-migration v1 schema + vectors, with adoption record
harness/               net48 FlaUI/UIA smoke driver (not a cargo member)
packaging/             Velopack config + hooks/ + signing/ seam
scripts/               PowerShell impls behind the make verbs
docs/                  architecture / contract / runbook / lifecycle
spikes/                reference-only, excluded from the workspace build
```

The **DAG rule**: dependency arrows never point pure → platform. The pure tier
holds all the logic worth testing; the platform tier holds the `unsafe`
WinRT/COM seams.

**`pl-transport-win` keeps its transport core rustls-based and host-testable; its
only `windows-rs` / `unsafe` use is the target-gated DPAPI credential-wrap at rest**.
It sits in the platform tier because it owns the OS-adjacent transport (sockets,
TLS, the network seam), but it compiles and tests on the Linux dev host too.
That is deliberate: the live cross-repo pair+ingest gate can run off-Windows
against a journal on the dev box (`--integration upload --carrier direct|relay`),
and the box's `win-host-ci` still builds + tests it on real MSVC alongside the
windows-rs tier.

## 5. The contract

The AutomationId identifiers and the health/state token vocabulary live in
two generated artifacts, `automation-contract.json` and `setup-handoff-contract.json`,
at the repo root. Source of
truth: the `observer-contract` crate (AutomationId `const`s + the generator); the
token vocabulary derives from the `observer-model` enums via `strum::EnumIter`.

- `make contract` regenerates the JSON + `ui/src/lib/contract.ts`; commit both.
- `cargo xtask contract --check` (run by `make ci`) exits 1 on drift.
- Three consumers: the FlaUI harness (finds elements), the webview codegen
  (stamps `data-automation-id`), and `--dump-state` / `/healthz` (the tokens).

To extend: edit the source of truth, run `make contract`, commit the regenerated
files. Never hand-edit the generated files.

The FlaUI smoke asserts on the **health dump** (Tier 0) and **native chrome**
(Tier 1); the webview `data-automation-id` is best-effort (Tier 2) and the green
path must not depend on Chromium UIA resolving.

### Observer-client authority bundle

The language-neutral Journal observer-client contract is vendored as immutable,
test-only bytes under `contracts/observer-client/bundle/`. Consumer adoption
metadata lives beside, not inside, the bundle. The offline verifier and
authority-derived conformance tests do not enter the production dependency or
packaging graph. This authority bundle is distinct from the generated
AutomationId/state-token contract above.

Routine observer-client contract verification checks the pinned bundle and local
behavior without opening transport sockets. `make test-transport` runs the live
transport conformance tests on the host; native `win-ci.cmd` enables the same
`pl-transport-win/transport-tests` feature. These tests require explicit full
validation and remain part of `make ci-full`.

See `docs/observer-contract-adoption.md`.

## 6. Lifecycle

- **Production launch:** an opt-in per-user login item into interactive Session 1; a
  single named value under the `HKCU\…\CurrentVersion\Run` key (no admin, no
  machine-wide `HKLM`, no scheduled task). The copy that owns it *reconciles it
  idempotently on launch* according to the owner's choice in `setup.json`: the owning
  copy registers the login item only when start-at-login is on, and a new install
  does not register until the owner opts in (removing it when disabled) via
  `platform_win::autostart`, not tied to a one-shot install signal. The app uses
  Velopack's locator to decide who may write it: the installed copy may always
  write; a portable copy (the ZIP, and so every scoop install) only when the value
  does not already name an installed copy; a dev build or copied binary never does.
  The Velopack uninstall hook removes it only while it still names the executable
  being uninstalled. **Test launch:** low-privilege scheduled task
  (`LogonType=Interactive`) into Session 1 (FlaUI smoke only).
  Never conflate them.
- **Handlers:** lock pauses, and unlock resumes only when the session is active
  and unlocked; locked, disconnected, or unknown stays paused, and owner pause is
  not cleared; display-change re-acquires the screen source; power suspend
  pauses, and resume resumes only when the session is active and unlocked; locked,
  disconnected, or unknown stays paused, and owner pause is not cleared. An
  enabled-source fault (other than access denial) drops out of `observing` into
  `Error` via the backoff/breaker; a fault leaves observing only for an enabled
  source. When all sources are off, the phase is `idle`.
- **Single instance:** a per-session named mutex; a second launch signals the first
  and exits. A pairing link only fills the field; `--setup-handoff` asks the first
  to read the fixed file. A journal link uses a separate per-user file and a fixed
  control verb. It waits for pairing and mark confirmation, then opens the place in
  the journal window, navigating that window if it is already open. A bare second
  launch surfaces Settings. These launches never pair silently or open a browser.
- **Velopack hooks** the app must handle: `--veloapp-install`, `--veloapp-updated`,
  `--veloapp-obsolete`, `--veloapp-uninstall` (the uninstall fast-callback removes
  the autostart login item it owns). The app must be Velopack-aware so the hooks exit 0.
  The install hook keeps the owner's state when Setup runs over an existing install:
  `%LocalAppData%\Solstone` is both the data root and Velopack's folder, and Setup
  replaces it (`crates/platform-win/src/setup_over.rs`,
  `packaging/DISTRIBUTION.md` § Owner state across updates).

See `docs/lifecycle-matrix.md` for the full table.

## 7. Packaging & release

Velopack, per-user `%LocalAppData%`, no UAC. The **primary update feed is R2** at
`updates.solstone.app/solstone-windows/`. Keep every update check (scheduled,
manual, `--check-update`) a bare manifest GET to it with **no query string** (no
app version, no app id, no per-user identifier), and never point it at a
third-party update host.
(The updater neutralizes Velopack's per-install staging id; see
`src-tauri/src/update.rs`.) R2 is the authoritative update feed. A GitHub
Releases mirror (a tagged `v<version>` release with the exact signed artifacts
and the `CHANGELOG.md ## [<version>]` notes attached) is required for release
completion and supplies package-manager download URLs. Direct R2, GitHub,
winget, and scoop publication entry points remain fail-closed.
The aggregate origin publisher publishes each finalized signed release to R2 as the
authoritative feed. Publish and verify the exact-byte GitHub mirror separately
after R2 publication, before refreshing package-manager channels.
The in-app updater fetches `releases.win.json` via a query-free first-party
manifest GET (a small custom Velopack `UpdateSource`); package downloads still
request the package files by filename from the same first-party feed host.
Release artifacts are signed (the setup
with DigiCert KeyLocker plus a nested Artifact signature, every other executable
with Microsoft Artifact Signing via Velopack's `--signTemplate`); signing is opt-in and release-only
(`-Sign` / `SOLSTONE_SIGN=1`) so dev/local packs stay unsigned, and the
credentials are env-supplied, never committed. Signing covers release artifacts
only. Package construction performs no publication auth or transport; R2
publication belongs to the aggregate provenance publisher. See `docs/release-runbook.md`.

`EXPECTED_RELEASE_COMMIT=<full-lowercase-commit>
SOLSTONE_ADVISORY_TREE_SHA256=<reviewed-lowercase-digest>
SOLSTONE_ADVISORY_MIRROR_LOCATOR=<private-git-url>
SOLSTONE_ADVISORY_RECEIPT=<absolute-body-path>
SOLSTONE_ADVISORY_MIRROR_PUB=<absolute-pubkey-path> make package` is the
canonical source-bound build-to-finalize transaction. The advisory digest is an
operator-reviewed input computed from the intended isolated RustSec commit, not
derived by the finalizer from the database it is checking. The transaction validates the selected tool/action
record, local commit lineage and allowed ref, clean source state, and both lock
digests before cleanup or build. It then runs the advisory gate, UI/app build,
Velopack pack, optional signing and selected SignTool verification, executable
cross-container comparison between the canonical full-nupkg and portable
members, evidence rendering, strict whole-directory classification, and a final
source/lock recheck before atomic promotion. The pre-pack executable is
transaction-bound by the newly empty stage, transaction-local build target,
single copy, and stage-only vpk input; its hash is divergence diagnostics, not a
signed-container equality term. In signed mode the finalizer constructs the
authentication-preflight and Velopack child environments from the pinned
selection record, prepending the selected SignTool directory to the record's
full `PATH`; MSVC/vcvars activation is not what supplies SignTool.
`Releases/` is an accumulated internal Velopack workspace; it is not the promoted
release candidate.

The promoted `target/release-candidate/<VERSION>/` contains the six canonical
current artifacts, a seventh artifact only when the current feeds advertise a
delta, and the companion manifest: seven or eight files total. The matching
machine-readable receipt is outside the candidate at
`target/release-evidence/<VERSION>/rust-release-finalization.json`. For signed
candidates, `make prove-rust-release-native RELEASE_DIR=<candidate>` performs the
clean isolated install and explicit-binary smoke and writes
`target/release-evidence/<VERSION>/windows-native-proof.json`. Neither receipt is
a candidate member. Direct R2, GitHub, winget, and scoop publication remains
fail-closed; only the aggregate provenance publisher may publish finalized R2
bytes. The exact-byte GitHub release mirror is required for delivery completion
and uses the separate documented operator step; R2 remains the authoritative
app-update feed.

Each changed release gets a v2 transparency record after origin publication,
followed by an independent audit. Records are published at
[trust.solstone.app](https://trust.solstone.app/). The v2 record is produced
outside this repository; a late or failed record never holds app delivery.

The in-repo v1 publisher is retired, so both transparency targets exit 2 unless
`TRANSPARENCY_ACTIVATED=1`; that flag does not by itself authorize a publish.
Do not override that guard during a release. The dormant v1 publisher archives the
full retained candidate plus evidence before exposing only manifests, proofs,
the signed hash-chained entry, the derived ledger, and the signed latest
pointer at `transparency.solstone.app`; artifact bytes must never reach that
public surface. The operator supplies storage, credential, archive-channel, secret-key,
and trust-anchor locations through the documented environment. The public
trust-anchor filename `solpbc-transparency-1.pub` and served location
`releases/keys/solpbc-transparency-1.pub` are contract; rotation increments the
numeric suffix and uses cross-signed successor files. The environment supplies
only the operator's local key path through `TRANSPARENCY_MINISIGN_PUB`; it does
not change the public filename or served location, and no production public key
is committed. Version keys are create-only and permanent, while staged retries
reuse exact bytes. The tracked `transparency-head-log.jsonl` records witnessed
heads for an ordinary later commit.

The offline Rust release-manifest verifier has three modes. With no selector it
runs only committed fixtures and deterministic rendering. `MANIFEST=<path>`
checks that manifest plus every exact named sibling but is not a complete or
publishable-directory classification. `RELEASE_DIR=<path>` requires a flat
current-only directory containing the companion
`solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json` and exactly
these six manifest-listed files: `assets.win.json`, `RELEASES`,
`releases.win.json`, `Solstone-<VERSION>-full.nupkg`,
`solstone-setup-<VERSION>.exe`, and `Solstone-win-Portable.zip`; when the current
feeds advertise a delta, `Solstone-<VERSION>-delta.nupkg` is required too. The
companion is never self-listed, so a complete bundle has seven files, or eight
with the current delta. This verifier does not package, sign, authenticate, or
publish, and all direct publication entry points remain fail-closed.

## 8. Safety Rails

- No telemetry, analytics, tracking, crash reporting, or phone-home. The privacy
  denylist in `deny.toml` enforces it at the dependency-graph level.
- Never render unearned state. The reducer computes `Observing`; nothing else may
  set it.
- No `.github/workflows/`. Releases are operator-driven, by hand.
- Do not commit secrets, keystores, signing credentials, certificates, captured
  media, or screenshots.
- Do not make the webview UIA tree load-bearing for the smoke.
- Do not split the capture worker into a separate process without a documented
  soak-instability reason.

## 9. Two-register brand voice

- **solstone** is the platform and the app an owner installs (the **solstone
  app**); the memory is **your journal**; **sol pbc** is the company. Brand
  names are lowercase always.
- "observer/observers/observe/observing" is engineering-internal vocabulary that
  NEVER appears in user-visible copy.
- In owner-visible copy, the **solstone app** may run on a device and take in
  what you share with it; an intake claim lands "all of it goes into
  your journal" in the same breath. The app never takes custody or cognition
  predicates.
- Never (user-visible): app claims that it listens, hears, observes, watches,
  sees, captures, records, monitors, tracks, thinks, keeps, remembers, tends,
  or experiences; "keeper" as a title; "meet sol"; "sol agent".
- Banned surveillance verbs describing the app in owner-visible copy: watch,
  capture, record, monitor, track, collect.
- **Code identifiers keep technical terms verbatim** (`capture-engine`,
  `ScreenSource`, the `capture-wgc` crate); `capture`/`observer` are fine in
  code, never in owner-visible copy.

## 10. SPDX Source Headers

New `.rs`, `.ts`, `.ps1`, and `.cs` source files carry:

```text
SPDX-License-Identifier: AGPL-3.0-only
Copyright (c) 2026 sol pbc
```

Use the comment syntax native to the file type. Do **not** add headers to
generated files, scaffolding configuration, or docs.

## 11. License

AGPL-3.0-only.

## 12. String catalog

Owner-visible copy belongs in `i18n/catalog/source/en-US.ftl`, with its metadata
sidecar. This includes labels, errors, tray text, notifications, native dialog
text and accessible names. Use whole messages and named arguments; keep state
and AutomationId tokens separate from their display text. Do not put source
English in TypeScript, Rust or HTML, or edit generated resources by hand.

Read `i18n/README.md` before changing copy. Regenerate with the pinned compiler
in `i18n/compiler.json`, commit the catalog and generated resources together,
and run the existing review and landing checks. The generated-byte check in
`make ci` checks synchronization; it does not review wording. Only approved
locales belong in production resources.
