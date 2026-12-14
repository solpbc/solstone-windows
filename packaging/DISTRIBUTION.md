# Distribution channels

solstone for Windows has three distribution channels, all intended to point at the
**same finalized signed artifacts**. Direct publication scripts are locked.
The aggregate provenance publisher handles R2. Publish the required GitHub
mirror separately; package-manager submissions are hand-run from the reviewed
manifests in this repo. R2 at
`updates.solstone.app/solstone-windows/` is the authoritative update feed; any
GitHub Releases is non-authoritative for app updates but is required for the
package-manager download URLs.

| Channel | Artifact | Who owns updates |
|---------|----------|------------------|
| Direct download (`solstone.app/download/windows`) | `solstone-setup-{version}.exe` | the app itself (in-app updater) |
| **winget** (`winget install solstone`) | `solstone-setup-{version}.exe` | the app itself; `winget upgrade` can also update it, by running the installer over the install |
| **scoop** (`scoop install solstone`) | `Solstone-win-Portable.zip` | `scoop update solstone` or the app's in-app updater; these paths are not coordinated |

The installer supports silent install (`Setup.exe --silent`), installs per-user to
`%LocalAppData%\Solstone` with no elevation, and registers an Add/Remove-Programs
entry that winget uses for version detection. Released 2.0.11's ARP name is `sol`;
the next release's is `solstone`. Correlation is anchored to the stable ProductCode
`Solstone`, not the changing DisplayName. This repo omits DisplayName; the published
2.0.11 manifest in microsoft/winget-pkgs keeps the artifact-accurate ProductCode.

## The manifests live in this repo

**`packaging/winget/` and `packaging/scoop/` are authoritative manifest inputs.**
Edit and review the copies here, then submit the whole checked manifest to each
package repository. Do not patch selected fields of a live copy.

This is worth stating loudly because it was not true until 2026-07-13, and the
silence cost us. Both publish scripts used to be *version bumpers*: they took the
last **published** manifest and changed only version/url/hash. Every other field —
product copy, dependencies, ARP correlation, the scoop `bin` — carried forward from
whatever was first published, and nothing in this repo could correct it. Three live
defects came out of that single shape:

- **winget sat at 0.2.0 for ten releases.** `publish-winget.sh` shelled out to
  `komac update`, which requires `komac` on the release host. It was not installed,
  so the step exited 1 and was skipped in silence while every other channel shipped.
- **winget's published copy kept retired product vocabulary,** and its
  `AppsAndFeaturesEntries.DisplayName` said `Solstone` (not `sol`), so `winget
  upgrade` could not correlate the installed app. The corrected copy had been sitting
  in `packaging/winget/` the whole time — unread.
- **`scoop install solstone` was outright broken in 0.2.9 and 0.2.10.** The brand
  sweep renamed `--packTitle` to `sol`, so the portable zip's launcher became
  `sol.exe`; the bucket manifest went on shimming `Solstone.exe`, a file that no
  longer exists. `publish-scoop.sh` only ever touched version/url/hash, so it never
  noticed.

**The rule that prevents a fourth: package submissions use the whole checked
manifest from this repo, never patched fields from a live copy.**

## Release boundary

`EXPECTED_RELEASE_COMMIT=<full-lowercase-commit>
SOLSTONE_ADVISORY_TREE_SHA256=<reviewed-lowercase-digest> make package` runs the
complete source-bound build-to-finalize transaction. `Releases/` is its accumulated
Velopack workspace, not its distributable result. The promoted result is the
current-only `target/release-candidate/<VERSION>/` six/seven-artifact bundle plus
its companion manifest (seven/eight files total); the matching finalization
receipt is outside the candidate at
`target/release-evidence/<VERSION>/rust-release-finalization.json`. A successful
native proof adds `windows-native-proof.json` beside that receipt. `make
pull-releases` remains an artifact transport for a controlled aggregate workflow;
it does not publish or replace candidate validation.

`make publish`, `make publish-r2`, `make publish-winget`, `make publish-scoop`, and
their `publish-packages` aggregate are deliberate fail-closed guards. They accept no
version override and perform no authentication or transport. The aggregate
provenance publisher handles R2; the required GitHub mirror and package-channel
publication are separate steps.

After aggregate publication, **`make check-channels`** remains read-only. Its
`xtask version-gate` prerequisite verifies that the winget locale carries the
current `CHANGELOG.md` release notes and matching GitHub release URL. It then
reports live winget/scoop versions and artifact hashes; it never repairs or publishes.

## winget

Manifests live in the community repo `microsoft/winget-pkgs` under
`manifests/s/solpbc/Solstone/<version>/` — **not** the Microsoft Store (no Store
account / MSIX). Our source of truth is [`winget/`](winget/).

The direct winget script is locked. After the finalized signed installer and
GitHub release exist, fill the installer URL and hash, copy the versioned
`CHANGELOG.md` notes into `ReleaseNotes` (headings without `###`) and set
`ReleaseNotesUrl` to the matching GitHub release. Run
`cargo run --locked -q -p xtask -- version-gate` and `make check-channels`
from the release source. Submit the **checked three manifests** from
`packaging/winget/` in one PR to `microsoft/winget-pkgs`, or update the existing
PR for that version. Do not copy a partially filled locale manifest. Winget's
pipeline validates schema, hash, and an interactive Windows-Sandbox install
before a moderator/bot merges. Read the PR's metadata warnings too: validation
success does not establish that release notes survived the submission. Compare
all three PR files byte-for-byte with these checked source manifests before
treating submission as done.

- **Keep Actions disabled on the fork.** The fork inherits winget-pkgs' workflows, and
  every branch push triggers its Spell Checking run — which fails on package jargon and
  emails the fork owner a "build error" that looks like the PR failed. It is fork-local
  noise: upstream gates on CLA + the Azure validation pipeline only (verified against the
  merged first-package PR, which had no spell-check run). Disabled 2026-07-13
  (`gh api -X PUT repos/<owner>/winget-pkgs/actions/permissions -F enabled=false`);
  re-disable if the fork is ever recreated.
- Version-update PRs are the fast path — frequently auto-merged with no human,
  unlike the multi-day first-package gate.

**Two things a tool will try to "fix" wrongly — don't let it:**

- **`Architecture: x64` is correct.** Both the native 64-bit `Setup.exe` stub
  (packed with `--runtime win-x64`) and the application it installs
  (`solstone-windows-app.exe`) are PE32+ x86-64. Older 32-bit Velopack stubs
  misled PE sniffers into guessing `x86`; keep `Architecture: x64`.
- **`AppsAndFeaturesEntries.ProductCode: Solstone`** — the Velopack `--packId`
  (capital S), not `--packTitle` / ARP DisplayName (`sol` today, `solstone` next).
  Omit DisplayName so correlation spans that transition; do not write either name
  into this section. ProductCode must also remain at installer scope (winget 1.12).

## scoop

Bucket: [`solpbc/scoop-solstone`](https://github.com/solpbc/scoop-solstone).
Users add it with `scoop bucket add solstone https://github.com/solpbc/scoop-solstone`.

Our source of truth is [`scoop/solstone.json`](scoop/solstone.json). It points at
`Solstone-win-Portable.zip` and carries `checkver`/`autoupdate` blocks (the latter
let a maintainer auto-refresh from a scoop checkout — `bin/checkver.ps1 solstone -u`).

The direct scoop script is locked, and **nothing automated replaced it** — the aggregate
provenance publisher covers R2 and has no GitHub or package-channel leg. Publishing
scoop is a **hand-run one-file commit**: hash the finalized `Portable.zip`, put that digest in
`packaging/scoop/solstone.json`, and commit the whole reviewed manifest into `solpbc/scoop-solstone`
as `bucket/solstone.json` (message `solstone <version>`). Our own bucket, so no third-party queue.
⚠ **Hash the artifact; do not carry the previous release's digest forward** — 2.0.8 shipped with
2.0.7's hash here, which fails every install because scoop verifies before extracting.
✅ `make check-channels`, run **from the release commit**, downloads the committed URL and compares
its sha256, so it catches exactly that.

**`bin` / `shortcuts` must name a file that exists in the portable zip.** Velopack
names the top-level launcher after `--packTitle` — today `solstone.exe`. If `--packTitle`
ever changes again, these change with it, or `scoop install` breaks at shim time.
Check with `unzip -Z1 Solstone-win-Portable.zip`.

**The scoop shim is named `solstone-app`, not `solstone`.** Scoop puts its shims
directory ahead of other user PATH entries, and the journal's command line is
`solstone` (`solstone journal …`). A `solstone` shim would shadow it on any machine
with both installed. `bin` maps the launcher to the `solstone-app` shim; the Start menu
shortcut keeps the `solstone` name. Scoop removes the old shim at the first
`scoop update solstone` that installs a release carrying this manifest.

## Coexistence

the app's updater is available in both the installed and portable builds.
for a winget install, the app can update itself and `winget upgrade` can also
update it. for a Scoop install, both `scoop update solstone` and the in-app
updater are reachable. there is no coordination guarantee between these two
paths, and an in-app update does not guarantee that Scoop's recorded version
changes with it.

## Owner state across updates

The app's state and locally held segments live in `%LocalAppData%\Solstone`,
which is also the folder the installer installs into. Each way of updating
treats that folder differently:

| Path | What happens to the folder |
|------|----------------------------|
| In-app updater | Replaces only `current\`. |
| `scoop update solstone` | Leaves it alone. Scoop unpacks the portable zip under its own `apps` folder. |
| Installer over an existing install, including `winget upgrade` | Replaces all of it, then the new version's install hook moves the state back. |

The installer renames the existing folder to `Solstone.<16 alphanumerics>`, installs
fresh, runs the new version's install hook, and only then deletes the renamed
folder. The hook (`crates/platform-win/src/setup_over.rs`) first renames that folder
to `Solstone.kept.<same suffix>`, out of the installer's reach, then renames every
entry that isn't Velopack's back into place. Anything it can't move stays in the kept
folder, and the next launch moves it. If that first rename keeps failing, the hook
moves entries from the renamed folder, and the installer deletes whatever it can't
move. The hook can't stop the installer, and it
runs only if the installer is 2.0.43 or newer, so **an older installer run over an
install or a Scoop owner's state still deletes the state**. This depends on the order
of those steps in Velopack's `Setup`, so after a Velopack upgrade, run the new
installer over a paired older install and confirm the state came back.

The installer also stops the app before it replaces the folder, and a silent run
(`--silent`, which `winget upgrade` uses) doesn't start it again. So while the app
runs it keeps a `running` file in the folder naming the Windows sign-in, and Quit
removes it. When the hook finds that file from the current sign-in, it starts
Windows PowerShell, which waits for the installer to exit and then starts the app
the way sign-in does (`crates/platform-win/src/setup_restart.rs`). The hook can't
start the app itself: when the hook exits, the installer stops everything still
running from the folder. A file from an earlier sign-in, or an installer run in a
different one (an elevated one included), starts nothing. The app writes the file
from 2.0.43, so the first silent update from an older version still leaves it
stopped until the owner opens it, or signs in again with start at sign-in on.

Uninstalling the installed app removes the folder and any kept folder, state included.
