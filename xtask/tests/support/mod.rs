// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::collections::BTreeMap;
use std::fs::{self, FileTimes};
use std::io::{Cursor, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde_json::{json, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use xtask::artifact_fs::child_process_path_text;
use xtask::release_advisory::{
    canonical_freshness_body, format_advisory_mirror_trusted_comment, ADVISORY_DB_RELATIVE,
};
use xtask::release_clock::UtcTimestamp;
use xtask::release_exec::{CommandOutput, CommandRunner, CommandRunnerError};
use xtask::release_finalizer::{FinalizeRequest, FinalizeRuntime};
use xtask::release_selection::{artifact_sign_argv, SelectionMode, PACK_TITLE, PORTABLE_LAUNCHER};
use xtask::release_source_binding::SourceBinding;
use xtask::rust_release_manifest::{
    companion_basename, default_velopack_setup_basename, gather_checkout_facts_from_binding,
    render_release_evidence, validate_manifest_bytes, BundleNames, CheckoutFacts, ReleaseEvidence,
};
use xtask::version_gate::setup_exe_name;
use zip::write::{SimpleFileOptions, ZipWriter};
use zip::CompressionMethod;

pub const VERSION: &str = "0.2.11";
pub const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
pub const ADVISORY_COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
pub const ACQUIRED_AT: &str = "2026-07-21T10:00:00Z";
pub const CHECKED_AT: &str = "2026-07-21T12:00:00Z";
#[cfg(not(windows))]
pub const FAKE_TOOLS_ROOT: &str = "/fake-tools";
#[cfg(windows)]
pub const FAKE_TOOLS_ROOT: &str = r"C:\fake-tools";
#[cfg(not(windows))]
pub const GIT: &str = "/fake-tools/git";
#[cfg(windows)]
pub const GIT: &str = r"C:\fake-tools\git.exe";
#[cfg(not(windows))]
pub const CARGO: &str = "/fake-tools/cargo";
#[cfg(windows)]
pub const CARGO: &str = r"C:\fake-tools\cargo.exe";
#[cfg(not(windows))]
pub const MINISIGN: &str = "/fake-tools/minisign";
#[cfg(windows)]
pub const MINISIGN: &str = r"C:\fake-tools\minisign.exe";
#[cfg(not(windows))]
pub const NPM: &str = "/fake-tools/npm";
#[cfg(windows)]
pub const NPM: &str = r"C:\fake-tools\npm.cmd";
#[cfg(not(windows))]
pub const VPK: &str = "/fake-tools/vpk";
#[cfg(windows)]
pub const VPK: &str = r"C:\fake-tools\vpk.exe";
#[cfg(not(windows))]
pub const POWERSHELL: &str = "/fake-tools/powershell";
#[cfg(windows)]
pub const POWERSHELL: &str = r"C:\fake-tools\powershell.exe";
#[cfg(not(windows))]
pub const DOTNET: &str = "/fake-tools/dotnet";
#[cfg(windows)]
pub const DOTNET: &str = r"C:\fake-tools\dotnet.exe";
#[cfg(not(windows))]
pub const SMCTL: &str = "/fake-tools/smctl";
#[cfg(windows)]
pub const SMCTL: &str = r"C:\fake-tools\smctl.exe";
#[cfg(not(windows))]
pub const SIGNTOOL: &str = "/fake-tools/signtool";
#[cfg(windows)]
pub const SIGNTOOL: &str = r"C:\fake-tools\signtool.exe";
/// The fake release build's executable: a minimal PE32+ header whose
/// `SizeOfStackReserve` meets the finalizer's main-thread stack check. The rest of
/// the fake pipeline treats these bytes as opaque.
pub const UNSIGNED_APP_BYTES: &[u8] = &pe_header_with_stack_reserve(8 * 1024 * 1024);
/// The same header at the MSVC default reserve that closed 2.0.11 on pair.
pub const DEFAULT_STACK_APP_BYTES: &[u8] = &pe_header_with_stack_reserve(1024 * 1024);

const fn pe_header_with_stack_reserve(reserve: u64) -> [u8; 0x100] {
    let mut bytes = [0_u8; 0x100];
    bytes[0] = b'M';
    bytes[1] = b'Z';
    bytes[0x3c] = 0x80;
    bytes[0x80] = b'P';
    bytes[0x81] = b'E';
    bytes[0x98] = 0x0b;
    bytes[0x99] = 0x02;
    let reserve = reserve.to_le_bytes();
    let mut index = 0;
    while index < 8 {
        bytes[0xe0 + index] = reserve[index];
        index += 1;
    }
    bytes
}
pub const SIGNED_APP_BYTES: &[u8] = b"inert signed release executable";
pub const THIRD_PARTY_NOTICE_BYTES: &[u8] = include_bytes!("../../../THIRD_PARTY_NOTICES.md");
pub const RUST_DEPENDENCY_NOTICE_BYTES: &[u8] =
    include_bytes!("../../../RUST_DEPENDENCY_NOTICES.txt");
pub const VELOPACK_NUPKG_ENTRY_NAMES: [&str; 13] = [
    "[Content_Types].xml",
    "setup.ico",
    "Solstone.nuspec",
    "_rels/.rels",
    "lib/app/solstone-windows-app.exe",
    "lib/app/THIRD_PARTY_NOTICES.md",
    "lib/app/solstone_ExecutionStub.exe",
    "lib/app/sq.version",
    "lib/app/Squirrel.exe",
    "lib/app/RUST_DEPENDENCY_NOTICES.txt",
    "lib/app/solstone-share-target.exe",
    "lib/app/solstone-share-target.msix",
    "lib/app/solstone-share-registration.ps1",
];
pub const VELOPACK_PORTABLE_ENTRY_NAMES: [&str; 10] = [
    ".portable",
    PORTABLE_LAUNCHER,
    "Update.exe",
    "current/solstone-windows-app.exe",
    "current/THIRD_PARTY_NOTICES.md",
    "current/sq.version",
    "current/RUST_DEPENDENCY_NOTICES.txt",
    "current/solstone-share-target.exe",
    "current/solstone-share-target.msix",
    "current/solstone-share-registration.ps1",
];

pub const ADVISORY_MIRROR_LOCATOR: &str =
    "https://private-token@mirror.example.invalid/advisory-db";
// These shaped basenames are shared by the focused grammar-only advisory fixtures.
// cargo-deny owns the URL-hash algorithm; production accepts any canonical shape.
const ADVISORY_REPOSITORY: &str = "advisory-db-a5a5a5a5a5a5a5a5";
// Grammar-only mirror-shaped fixture, unrelated to any real locator.
pub const MIRROR_ADVISORY_REPOSITORY: &str = "rustsec-advisory-db.git-b0b0b0b0b0b0b0b0";
const ADVISORY_ARCHIVE: &[u8] = b"deterministic RustSec git archive bytes";
const ADVISORY_MIRROR_PUBLIC_KEY: &[u8] = b"untrusted comment: fake mirror key\nRWQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n";

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

#[allow(dead_code)]
const GIT_SELECTION_ENV_VARS: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_REPLACE_REF_BASE",
];

#[allow(dead_code)]
pub fn scrub_git_environment(command: &mut Command) {
    for variable in GIT_SELECTION_ENV_VARS {
        command.env_remove(variable);
    }
}

#[allow(dead_code)]
pub struct TestRepository {
    pub root: PathBuf,
}

#[allow(dead_code)]
impl TestRepository {
    pub fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "solstone-git-test-{label}-{}-{}",
            std::process::id(),
            NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("create synthetic repository root");
        Self { root }
    }

    pub fn init(&self) {
        git_ok(&self.root, &["init", "-b", "main"]);
        git_ok(&self.root, &["config", "user.email", "tests@solstone.app"]);
        git_ok(&self.root, &["config", "user.name", "solstone tests"]);
        git_ok(&self.root, &["config", "core.autocrlf", "false"]);
    }

    pub fn commit(&self) {
        git_ok(
            &self.root,
            &["commit", "--no-gpg-sign", "-m", "synthetic committed tree"],
        );
    }

    pub fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create synthetic file parent");
        }
        fs::write(path, bytes).expect("write synthetic repository file");
    }
}

impl Drop for TestRepository {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).expect("remove synthetic repository root");
    }
}

#[allow(dead_code)]
pub fn fixture_git_output(root: &Path, args: &[&str], stdin: Option<&[u8]>) -> Output {
    let mut git = Command::new("git");
    git.args(args).current_dir(root);
    scrub_git_environment(&mut git);
    if let Some(bytes) = stdin {
        let mut input = tempfile::tempfile().expect("create synthetic Git input");
        input.write_all(bytes).expect("write synthetic Git input");
        input.flush().expect("flush synthetic Git input");
        input
            .seek(SeekFrom::Start(0))
            .expect("rewind synthetic Git input");
        git.stdin(Stdio::from(input));
    }
    git.output().expect("run synthetic fixture Git")
}

#[allow(dead_code)]
pub fn git_ok(root: &Path, args: &[&str]) {
    let output = fixture_git_output(root, args, None);
    assert!(
        output.status.success(),
        "synthetic fixture Git exited with {}",
        output.status
    );
}

#[allow(dead_code)]
pub fn git_output_with_stdin(root: &Path, args: &[&str], stdin: &[u8]) -> Vec<u8> {
    let output = fixture_git_output(root, args, Some(stdin));
    assert!(
        output.status.success(),
        "synthetic fixture Git exited with {}",
        output.status
    );
    output.stdout
}

pub fn action_uses_script(args: &[String], expected: &Path) -> bool {
    args.windows(2)
        .any(|pair| pair[0] == "-File" && Path::new(&pair[1]).ends_with(expected))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WitnessEvent {
    Phase(String),
    Invocation {
        program: PathBuf,
        args: Vec<String>,
        env: Option<BTreeMap<String, String>>,
    },
}

/// One engine-boundary mutation per runner. Pure validation details remain in
/// the focused module tests; these hooks prove the transaction propagates them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RunnerMutation {
    #[default]
    None,
    SingleSignaturePolicy,
    NestedSigningFailure,
    SignatureRemoveFailure,
    SmctlSignFailure,
    InternalDigiCertSigned,
    InternalUnsigned,
    SourceDirty,
    SourceUntracked,
    SourceUnmerged,
    SourceSubmodule,
    SourceObjectAbsent,
    SourceWrongLineage,
    SourceWrongHead,
    SourceWrongRef,
    SourceDetached,
    DetachedBoxMismatch,
    CargoLockUntracked,
    UiLockUntracked,
    LateHead,
    LateRef,
    LateStatus,
    LateCargoLock,
    LateUiLock,
    VersionAuthorityFailure,
    AdvisoryDirty,
    AdvisorySourceMismatch,
    AdvisoryShallow,
    AdvisoryArchiveMismatch,
    AdvisoryCommandFailure,
    AdvisoryMirrorWrongKey,
    AdvisoryMirrorSignatureFailure,
    AdvisoryMirrorMalformedComment,
    AdvisoryMirrorBodyMismatch,
    AdvisoryMirrorFuture,
    AdvisoryMirrorStale,
    AdvisoryMirrorCommitMismatch,
    SigningAuthFailure,
    NpmCiFailure,
    CargoBuildNoOutput,
    CargoBuildDefaultStack,
    VpkMissingOutput,
    VpkExtraOutput,
    VpkDefaultSetupConflict,
    AssetsMissingInstaller,
    AssetsMalformed,
    AssetsDuplicateInstaller,
    AssetsChangedInstaller,
    DeltaFeedMissing,
    DeltaAssetsMissing,
    DeltaPackageMissing,
    ReleasesFullMissing,
    NupkgExecutableDiverges,
    PortableExecutableDiverges,
    NupkgMemberMissing,
    NupkgMemberCaseCollision,
    DuplicateNotice(&'static str),
    NupkgNoticeMissing,
    NupkgNoticeChanged,
    PortableNoticeMissing,
    PortableNoticeChanged,
    BothNoticesChanged,
    NupkgRustNoticeMissing,
    NupkgRustNoticeChanged,
    PortableRustNoticeMissing,
    PortableRustNoticeChanged,
    Phase6ContainerReadFailure,
    SignToolFailure,
    SignToolGrammarDrift,
    HistoricalCandidateLeak,
    PostHashArtifactMutation,
    PostHashManifestMutation,
    ManifestDeltaEntryMissing,
    Phase8ArtifactMutation,
    PromotionTargetRace,
    ReceiptTargetRace,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NativeProofMutation {
    #[default]
    None,
    ResolverStdoutLegacyCodepageBytes,
    NupkgContainerReadFailure,
    PortableContainerReadFailure,
    NonemptyProofRoot,
    PreexistingInstalledApp,
    PreexistingMatchingInstalledApp,
    InstallerNoOp,
    InstallerFailure,
    InstallerTimeout,
    InstallerSkipped,
    InstallerMissingApp,
    InstalledAppDiverges,
    InstallerMissingNotice,
    InstallerMissingRustNotice,
    InstalledRustNoticeDiverges,
    InstalledNoticeDiverges,
    DumpStateWrongVersion,
    DumpStateMalformed,
    SmokeMissingAppArgument,
    SmokeMissingVersionArgument,
    SmokeMissingHashArgument,
    SmokeFallbackEnabled,
    SmokeWrongHashTemplate,
    SmokeWrongVersionTemplate,
    SmokeFailure,
    SmokeMissingOk,
    SmokeMutatesArtifact,
    SmokeMutatesManifest,
    SmokeMutatesSourceNotice,
    SmokeMutatesRustSource,
    HostStateCaptureFailure,
    HostStateRestoreFailure,
    HostStateRestoreMissingOk,
    SmokeFailureAndHostStateRestoreFailure,
    ReceiptPromotionRace,
}

pub struct FakeReleaseCheckout {
    root: PathBuf,
    advisory_repository_name: String,
}

impl FakeReleaseCheckout {
    pub fn new(label: &str, delta_base: bool) -> Self {
        Self::with_advisory_repository(label, delta_base, ADVISORY_REPOSITORY)
    }

    pub fn with_advisory_repository(
        label: &str,
        delta_base: bool,
        advisory_repository_name: &str,
    ) -> Self {
        let root = std::env::temp_dir().join(format!(
            "solstone-finalizer-{label}-{}-{}",
            std::process::id(),
            NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("create fake release checkout");
        for relative in [
            "ui",
            "packaging",
            "target/release-advisory-db",
            "target/release",
        ] {
            fs::create_dir_all(root.join(relative)).expect("create fixture directory");
        }
        fs::write(root.join("Cargo.toml"), b"[workspace]\n").expect("write Cargo.toml");
        copy_workspace_file(&root, "Cargo.lock");
        copy_workspace_file(&root, "ui/package-lock.json");
        copy_workspace_file(&root, "deny.toml");
        copy_workspace_file(&root, "packaging/release-toolchain.json");
        copy_workspace_file(&root, "packaging/signing-policy.json");
        copy_workspace_file(&root, "packaging/signing/artifact-sign.ps1");
        copy_workspace_file(&root, "THIRD_PARTY_NOTICES.md");
        copy_workspace_file(&root, "RUST_DEPENDENCY_NOTICES.txt");
        copy_workspace_file(&root, "packaging/rust-notices/index.json");
        fs::write(
            root.join("CHANGELOG.md"),
            b"# Changelog\n\n## [0.2.11] - 2026-07-21\n\n- Deterministic inert release fixture.\n\n## [0.2.10] - 2026-07-01\n\n- Older.\n",
        )
        .expect("write changelog");

        let repository = root
            .join(ADVISORY_DB_RELATIVE)
            .join(advisory_repository_name);
        fs::create_dir_all(repository.join(".git")).expect("create advisory git directory");
        fs::write(repository.join(".git/HEAD"), b"ref: refs/heads/main\n")
            .expect("write advisory HEAD");
        fs::write(repository.join(".git/FETCH_HEAD"), b"fetch evidence\n")
            .expect("write advisory FETCH_HEAD");
        fs::write(repository.join("README.md"), b"inert RustSec snapshot\n")
            .expect("write advisory snapshot file");
        let acquired = UtcTimestamp::parse(ACQUIRED_AT)
            .expect("parse acquisition time")
            .system_time();
        fs::OpenOptions::new()
            .write(true)
            .open(repository.join(".git/FETCH_HEAD"))
            .expect("open advisory FETCH_HEAD")
            .set_times(FileTimes::new().set_modified(acquired))
            .expect("set advisory acquisition time");

        let packet_root = root.join("operator-mirror-packet");
        fs::create_dir(&packet_root).expect("create advisory mirror packet directory");
        write_mirror_packet(&packet_root, ADVISORY_COMMIT, CHECKED_AT, false);
        fs::write(
            packet_root.join("solpbc-advisory-mirror.pub"),
            ADVISORY_MIRROR_PUBLIC_KEY,
        )
        .expect("write advisory mirror public key");

        if delta_base {
            fs::create_dir(root.join("Releases")).expect("create Releases");
            fs::write(
                root.join("Releases/Solstone-0.2.10-full.nupkg"),
                b"inert historical full package",
            )
            .expect("write historical full package");
        }
        Self {
            root,
            advisory_repository_name: advisory_repository_name.to_owned(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn advisory_repository(&self) -> PathBuf {
        fs::canonicalize(
            self.root
                .join(ADVISORY_DB_RELATIVE)
                .join(&self.advisory_repository_name),
        )
        .expect("canonical advisory repository")
    }

    pub fn freshness_receipt(&self) -> PathBuf {
        self.root.join("operator-mirror-packet/freshness.json")
    }

    pub fn mirror_public_key(&self) -> PathBuf {
        self.root
            .join("operator-mirror-packet/solpbc-advisory-mirror.pub")
    }

    pub fn runtime<'a>(&'a self, signing_alias: Option<&'a str>) -> FinalizeRuntime<'a> {
        FinalizeRuntime {
            checkout_root: &self.root,
            git_program: Path::new(GIT),
            advisory_tree_sha256: advisory_tree_sha256_static(),
            signing_keypair_alias: signing_alias,
            mirror_locator: ADVISORY_MIRROR_LOCATOR.to_owned(),
            freshness_receipt: self.freshness_receipt(),
            mirror_public_key: self.mirror_public_key(),
            minisign_program: PathBuf::from(MINISIGN),
            mirror_public_key_sha256: advisory_mirror_public_key_sha256().to_owned(),
        }
    }
}

impl Drop for FakeReleaseCheckout {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).expect("remove fake release checkout");
    }
}

pub struct FakeReleaseRunner {
    checkout: PathBuf,
    advisory_repository: PathBuf,
    reverse_output_order: bool,
    mutation: RunnerMutation,
    native_proof_mutation: NativeProofMutation,
    source_head_reads: AtomicU64,
    source_ref_reads: AtomicU64,
    source_status_reads: AtomicU64,
    events: Mutex<Vec<WitnessEvent>>,
    template_signatures: Mutex<Vec<String>>,
    internal_signer: Mutex<Option<&'static str>>,
}

/// The fake setup records its signatures in its own bytes, so each signing step
/// sees what the previous one left and a step out of order fails.
const SETUP_SIGNATURES: &str = "inert signed setup executable; signatures: ";
pub const ARTIFACT_SIGN_SCRIPT: &str = "packaging/signing/artifact-sign.ps1";

impl FakeReleaseRunner {
    pub fn new(checkout: &FakeReleaseCheckout, reverse_output_order: bool) -> Self {
        Self::with_mutations(
            checkout,
            reverse_output_order,
            RunnerMutation::None,
            NativeProofMutation::None,
        )
    }

    pub fn with_mutation(
        checkout: &FakeReleaseCheckout,
        reverse_output_order: bool,
        mutation: RunnerMutation,
    ) -> Self {
        Self::with_mutations(
            checkout,
            reverse_output_order,
            mutation,
            NativeProofMutation::None,
        )
    }

    #[allow(dead_code)]
    pub fn with_native_proof_mutation(
        checkout: &FakeReleaseCheckout,
        mutation: NativeProofMutation,
    ) -> Self {
        Self::with_mutations(checkout, false, RunnerMutation::None, mutation)
    }

    fn with_mutations(
        checkout: &FakeReleaseCheckout,
        reverse_output_order: bool,
        mutation: RunnerMutation,
        native_proof_mutation: NativeProofMutation,
    ) -> Self {
        let advisory_repository_name = checkout.advisory_repository_name.clone();
        let packet_root = checkout.root().join("operator-mirror-packet");
        if mutation == RunnerMutation::SingleSignaturePolicy {
            let policy_path = checkout.root().join("packaging/signing-policy.json");
            let mut policy: Value =
                serde_json::from_slice(&fs::read(&policy_path).expect("read checkout policy"))
                    .expect("parse checkout policy");
            policy
                .as_object_mut()
                .expect("policy object")
                .remove("nested");
            policy
                .as_object_mut()
                .expect("policy object")
                .remove("internal");
            fs::write(
                &policy_path,
                serde_json::to_vec(&policy).expect("render single-signature policy"),
            )
            .expect("write single-signature checkout policy");
        }
        match mutation {
            RunnerMutation::AdvisoryMirrorWrongKey => {
                fs::write(
                    packet_root.join("solpbc-advisory-mirror.pub"),
                    b"untrusted comment: substituted key\nattacker-controlled-key\n",
                )
                .expect("substitute advisory mirror public key");
            }
            RunnerMutation::AdvisoryMirrorMalformedComment => {
                fs::write(
                    packet_root.join("freshness.json.minisig"),
                    b"untrusted comment: signature\ntrusted comment: malformed-private-comment\nsignature\n",
                )
                .expect("malform advisory mirror trusted comment");
            }
            RunnerMutation::AdvisoryMirrorBodyMismatch => {
                write_mirror_packet(&packet_root, ADVISORY_COMMIT, CHECKED_AT, true);
            }
            RunnerMutation::AdvisoryMirrorFuture => {
                write_mirror_packet(&packet_root, ADVISORY_COMMIT, "2026-07-21T12:05:01Z", false);
            }
            RunnerMutation::AdvisoryMirrorStale => {
                write_mirror_packet(&packet_root, ADVISORY_COMMIT, "2026-07-20T11:59:59Z", false);
            }
            RunnerMutation::AdvisoryMirrorCommitMismatch => {
                write_mirror_packet(
                    &packet_root,
                    "fedcba9876543210fedcba9876543210fedcba98",
                    CHECKED_AT,
                    false,
                );
            }
            _ => {}
        }
        let canonical_checkout =
            fs::canonicalize(checkout.root()).expect("canonical fake checkout");
        let checkout = PathBuf::from(
            child_process_path_text(&canonical_checkout).expect("child-process fake checkout"),
        );
        Self {
            advisory_repository: checkout
                .join(ADVISORY_DB_RELATIVE)
                .join(advisory_repository_name),
            checkout,
            reverse_output_order,
            mutation,
            native_proof_mutation,
            source_head_reads: AtomicU64::new(0),
            source_ref_reads: AtomicU64::new(0),
            source_status_reads: AtomicU64::new(0),
            events: Mutex::new(Vec::new()),
            template_signatures: Mutex::new(Vec::new()),
            internal_signer: Mutex::new(None),
        }
    }

    pub fn events(&self) -> Vec<WitnessEvent> {
        self.events.lock().expect("read fake witness").clone()
    }

    /// The files Velopack signed through `--signTemplate`, in order. They run
    /// inside the vpk invocation, so they are not runner invocations.
    #[allow(dead_code)]
    pub fn template_signatures(&self) -> Vec<String> {
        self.template_signatures
            .lock()
            .expect("read fake template signatures")
            .clone()
    }

    fn policy_names_internal_signer(&self) -> bool {
        let policy: Value = serde_json::from_slice(
            &fs::read(self.checkout.join("packaging/signing-policy.json"))
                .expect("read checkout signing policy"),
        )
        .expect("parse checkout signing policy");
        policy.get("internal").is_some()
    }

    /// The exact template the finalizer must hand Velopack for Artifact Signing.
    fn artifact_template(&self) -> Result<String, CommandRunnerError> {
        let script = ARTIFACT_SIGN_SCRIPT
            .split('/')
            .fold(self.checkout.clone(), |path, part| path.join(part));
        if !script.is_file() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let script =
            child_process_path_text(&script).ok_or(CommandRunnerError::UnexpectedInvocation)?;
        Ok(format!(
            "\"{POWERSHELL}\" -NoProfile -ExecutionPolicy Bypass -File \"{script}\" -Mode replace -Path {{{{file}}}}"
        ))
    }

    fn versioned_setup(&self) -> PathBuf {
        self.checkout.join(format!(
            "target/release-finalizer/{VERSION}/vpk-output/{}",
            setup_exe_name(VERSION)
        ))
    }

    /// The signatures the versioned setup carries now. Refuses any path other
    /// than the versioned setup and a setup that does not exist yet.
    fn setup_signatures(&self, path: &Path) -> Result<String, CommandRunnerError> {
        let canonical =
            fs::canonicalize(path).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let expected = fs::canonicalize(self.versioned_setup())
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        if canonical != expected {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let bytes = fs::read(path).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        String::from_utf8(bytes)
            .ok()
            .and_then(|text| text.strip_prefix(SETUP_SIGNATURES).map(str::to_owned))
            .ok_or(CommandRunnerError::UnexpectedInvocation)
    }

    fn set_setup_signatures(
        &self,
        path: &Path,
        signatures: &str,
    ) -> Result<(), CommandRunnerError> {
        fs::write(path, format!("{SETUP_SIGNATURES}{signatures}"))
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)
    }

    fn run_artifact_signer(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        self.require_signing_child_env(env)?;
        let mode = argument_after(args, "-Mode")?;
        let path = PathBuf::from(argument_after(args, "-Path")?);
        if args.last() != Some(&path.to_string_lossy().into_owned()) {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        if path
            .file_name()
            .is_some_and(|name| name == "solstone-share-target.msix")
        {
            if mode != "replace"
                || fs::read(&path).ok().as_deref() != Some(b"unsigned share package")
            {
                return Err(CommandRunnerError::UnexpectedInvocation);
            }
            fs::write(&path, b"signed share package")
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
            return Ok(Self::output(Vec::new()));
        }
        let signatures = self.setup_signatures(&path)?;
        match mode {
            // Removal strips whatever Velopack's template put on the setup.
            "remove" if self.policy_names_internal_signer() => {
                if self.mutation == RunnerMutation::SignatureRemoveFailure {
                    return Ok(Self::failure(
                        b"artifact signing: jsign exited 1; the setup still carries its signature.",
                    ));
                }
                if signatures != "artifact" {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                self.set_setup_signatures(&path, "none")?;
                Ok(Self::output(Vec::new()))
            }
            // The nested signature goes after a DigiCert primary, never before it.
            "append" if self.policy_names_nested_signer() => {
                if self.mutation == RunnerMutation::NestedSigningFailure {
                    return Ok(Self::failure(
                        b"artifact signing: jsign exited 1; the setup was not given its nested signature.",
                    ));
                }
                if signatures != "digicert" {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                self.set_setup_signatures(&path, "digicert+nested")?;
                Ok(Self::output(Vec::new()))
            }
            // replace runs only inside Velopack, through the template.
            _ => Err(CommandRunnerError::UnexpectedInvocation),
        }
    }

    fn run_smctl(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        self.require_signing_child_env(env)?;
        let [sign, alias_flag, alias, input_flag, path] = args else {
            return Err(CommandRunnerError::UnexpectedInvocation);
        };
        if sign != "sign"
            || alias_flag != "--keypair-alias"
            || alias != "test-keypair"
            || input_flag != "--input"
            || !self.policy_names_internal_signer()
        {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let path = PathBuf::from(path);
        if self.setup_signatures(&path)? != "none" {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        if self.mutation == RunnerMutation::SmctlSignFailure {
            return Ok(Self::failure(b"smctl: keypair signing failed"));
        }
        self.set_setup_signatures(&path, "digicert")?;
        Ok(Self::output(Vec::new()))
    }

    fn run_signtool(&self, args: &[String]) -> Result<CommandOutput, CommandRunnerError> {
        let file = PathBuf::from(
            args.last()
                .ok_or(CommandRunnerError::UnexpectedInvocation)?,
        );
        if !file.is_file() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if name == "solstone-share-target.msix" {
            return Ok(
                if fs::read(file).ok().as_deref() == Some(b"signed share package") {
                    Self::output(artifact_signtool_grammar().into_bytes())
                } else {
                    Self::failure(b"unsigned share package")
                },
            );
        }
        if name != setup_exe_name(VERSION) {
            return self.verify_internal(name);
        }
        Ok(match self.mutation {
            RunnerMutation::SignToolFailure => Self::failure(b"signature verification failed"),
            RunnerMutation::SignToolGrammarDrift => {
                let mut drift = concat!(
                    "Verifying: synthetic-setup.exe\n",
                    "Signature Index: 0 (Primary Signature)\n",
                    "SYNTHETIC-SIGNTOOL-GRAMMAR-DRIFT\n",
                    "The signature is timestamped: synthetic-time\n",
                    "Timestamp Verified by:\n",
                )
                .to_owned();
                if self.policy_names_nested_signer() {
                    drift.push_str(concat!(
                        "Signature Index: 1\n",
                        "The signature is timestamped: synthetic-time\n",
                        "Timestamp Verified by:\n",
                    ));
                }
                Self::output(drift.into_bytes())
            }
            _ => match self.setup_signatures(&file)?.as_str() {
                "digicert+nested" => Self::output(
                    include_str!("../fixtures/signtool/verify-nested-signed-setup.txt")
                        .as_bytes()
                        .to_vec(),
                ),
                "digicert" => Self::output(accepted_signtool_grammar().into_bytes()),
                "artifact" => Self::output(artifact_signtool_grammar().into_bytes()),
                _ => Self::failure(b"SignTool Error: No signature found."),
            },
        })
    }

    /// SignTool's answer for one executable extracted from a package: whatever
    /// Velopack's template signed it with, unless a mutation replaces one member.
    fn verify_internal(&self, name: &str) -> Result<CommandOutput, CommandRunnerError> {
        if self.mutation == RunnerMutation::InternalDigiCertSigned && name.ends_with("Squirrel.exe")
        {
            return Ok(Self::output(accepted_signtool_grammar().into_bytes()));
        }
        if self.mutation == RunnerMutation::InternalUnsigned && name.ends_with("Update.exe") {
            return Ok(Self::failure(b"SignTool Error: No signature found."));
        }
        match *self
            .internal_signer
            .lock()
            .map_err(|_| CommandRunnerError::FakeStatePoisoned)?
        {
            Some("artifact") => Ok(Self::output(artifact_signtool_grammar().into_bytes())),
            Some("digicert") => Ok(Self::output(accepted_signtool_grammar().into_bytes())),
            _ => Err(CommandRunnerError::UnexpectedInvocation),
        }
    }

    fn output(stdout: impl Into<Vec<u8>>) -> CommandOutput {
        CommandOutput {
            status: 0,
            stdout: stdout.into(),
            stderr: Vec::new(),
        }
    }

    fn failure(stderr: &'static [u8]) -> CommandOutput {
        CommandOutput {
            status: 1,
            stdout: Vec::new(),
            stderr: stderr.to_vec(),
        }
    }

    fn candidate_temp(&self) -> Result<PathBuf, CommandRunnerError> {
        let parent = self.checkout.join("target/release-candidate");
        let mut matches = fs::read_dir(parent)
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.starts_with(&format!(".{VERSION}.finalize-")) && name.ends_with(".tmp")
                    })
            });
        let candidate = matches
            .next()
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if matches.next().is_some() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        Ok(candidate)
    }

    fn native_proof_root(&self) -> Result<PathBuf, CommandRunnerError> {
        let parent = self
            .checkout
            .join(format!("target/release-native-proof/{VERSION}"));
        let mut roots = fs::read_dir(parent)
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?
            .filter_map(Result::ok)
            .filter(|entry| {
                entry.file_name().to_str().is_some_and(|name| {
                    name.starts_with(".native-proof-") && name.ends_with(".tmp")
                })
            })
            .map(|entry| entry.path());
        let root = roots
            .next()
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if roots.next().is_some() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        Ok(root)
    }

    fn apply_late_mutation(&self) -> Result<(), CommandRunnerError> {
        let write = |path: &Path, bytes: &[u8]| {
            fs::write(path, bytes).map_err(|_| CommandRunnerError::UnexpectedInvocation)
        };
        match self.mutation {
            RunnerMutation::LateCargoLock => write(
                &self.checkout.join("Cargo.lock"),
                b"late Cargo.lock drift\n",
            )?,
            RunnerMutation::LateUiLock => write(
                &self.checkout.join("ui/package-lock.json"),
                b"late UI lock drift\n",
            )?,
            RunnerMutation::PostHashArtifactMutation => write(
                &self.candidate_temp()?.join("assets.win.json"),
                b"post-hash artifact mutation\n",
            )?,
            RunnerMutation::PostHashManifestMutation => write(
                &self
                    .candidate_temp()?
                    .join("solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json"),
                b"post-hash manifest mutation\n",
            )?,
            RunnerMutation::ManifestDeltaEntryMissing => {
                let manifest = self
                    .candidate_temp()?
                    .join("solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json");
                let mut value: Value = serde_json::from_slice(
                    &fs::read(&manifest).map_err(|_| CommandRunnerError::UnexpectedInvocation)?,
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                value["artifacts"]
                    .as_array_mut()
                    .ok_or(CommandRunnerError::UnexpectedInvocation)?
                    .retain(|artifact| {
                        artifact["filename"]
                            .as_str()
                            .is_none_or(|name| !name.ends_with("-delta.nupkg"))
                    });
                write(
                    &manifest,
                    &serde_json::to_vec(&value)
                        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?,
                )?;
            }
            _ => {}
        }
        Ok(())
    }

    fn run_git(&self, args: &[String]) -> Result<CommandOutput, CommandRunnerError> {
        if args.len() < 3 || args[0] != "-C" {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let repository = Path::new(&args[1]);
        let tail: Vec<&str> = args[2..].iter().map(String::as_str).collect();
        if repository == self.checkout {
            match tail.as_slice() {
                ["cat-file", "-e", expression] if *expression == format!("{COMMIT}^{{commit}}") => {
                    if self.mutation == RunnerMutation::SourceObjectAbsent {
                        Ok(Self::failure(b"object absent"))
                    } else {
                        Ok(Self::output(Vec::new()))
                    }
                }
                ["merge-base", "--is-ancestor", commit, "HEAD"] if *commit == COMMIT => {
                    if self.mutation == RunnerMutation::SourceWrongLineage {
                        Ok(Self::failure(b"wrong lineage"))
                    } else {
                        Ok(Self::output(Vec::new()))
                    }
                }
                ["rev-parse", "HEAD"] => {
                    let read = self.source_head_reads.fetch_add(1, Ordering::Relaxed);
                    if read == 1 {
                        self.apply_late_mutation()?;
                    }
                    if matches!(
                        self.mutation,
                        RunnerMutation::SourceWrongHead | RunnerMutation::DetachedBoxMismatch
                    ) || (self.mutation == RunnerMutation::LateHead && read == 1)
                    {
                        Ok(Self::output(
                            b"fedcba9876543210fedcba9876543210fedcba98\n".to_vec(),
                        ))
                    } else {
                        Ok(Self::output(format!("{COMMIT}\n")))
                    }
                }
                ["symbolic-ref", "HEAD"] => {
                    let read = self.source_ref_reads.fetch_add(1, Ordering::Relaxed);
                    if self.mutation == RunnerMutation::SourceDetached {
                        Ok(Self::failure(b"detached"))
                    } else if self.mutation == RunnerMutation::SourceWrongRef
                        || (self.mutation == RunnerMutation::LateRef && read == 1)
                    {
                        Ok(Self::output(b"refs/heads/release-wrong\n".to_vec()))
                    } else {
                        Ok(Self::output(b"refs/heads/main\n".to_vec()))
                    }
                }
                ["status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignore-submodules=none"] =>
                {
                    let read = self.source_status_reads.fetch_add(1, Ordering::Relaxed);
                    let dirty = match self.mutation {
                        RunnerMutation::SourceDirty => Some(b" M Cargo.toml\0".as_slice()),
                        RunnerMutation::SourceUntracked => Some(b"?? private.tmp\0".as_slice()),
                        RunnerMutation::SourceUnmerged => Some(b"UU Cargo.toml\0".as_slice()),
                        RunnerMutation::SourceSubmodule => {
                            Some(b" M crates/submodule\0".as_slice())
                        }
                        RunnerMutation::LateStatus if read == 1 => {
                            Some(b" M Cargo.toml\0".as_slice())
                        }
                        _ => None,
                    };
                    Ok(Self::output(dirty.unwrap_or_default().to_vec()))
                }
                ["ls-files", "--error-unmatch", "--", "Cargo.lock"] => {
                    if self.mutation == RunnerMutation::CargoLockUntracked {
                        Ok(Self::failure(b"not tracked"))
                    } else {
                        Ok(Self::output(Vec::new()))
                    }
                }
                ["ls-files", "--error-unmatch", "--", "ui/package-lock.json"] => {
                    if self.mutation == RunnerMutation::UiLockUntracked {
                        Ok(Self::failure(b"not tracked"))
                    } else {
                        Ok(Self::output(Vec::new()))
                    }
                }
                _ => Err(CommandRunnerError::UnexpectedInvocation),
            }
        } else if repository == self.advisory_repository {
            match tail.as_slice() {
                ["status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignored"] => {
                    if self.mutation == RunnerMutation::AdvisoryDirty {
                        Ok(Self::output(b"?? injected-advisory\0".to_vec()))
                    } else {
                        Ok(Self::output(Vec::new()))
                    }
                }
                ["remote", "get-url", "origin"] => {
                    if self.mutation == RunnerMutation::AdvisorySourceMismatch {
                        Ok(Self::output(
                            b"https://other.example.invalid/advisory-db\n".to_vec(),
                        ))
                    } else {
                        Ok(Self::output(format!("{ADVISORY_MIRROR_LOCATOR}\n")))
                    }
                }
                ["rev-parse", "HEAD^{commit}"] => Ok(Self::output(format!("{ADVISORY_COMMIT}\n"))),
                ["rev-parse", "--is-shallow-repository"] => Ok(Self::output(
                    if self.mutation == RunnerMutation::AdvisoryShallow {
                        b"true\n".to_vec()
                    } else {
                        b"false\n".to_vec()
                    },
                )),
                ["-c", "core.autocrlf=false", "archive", "--format=tar", "HEAD"] => {
                    Ok(Self::output(
                        if self.mutation == RunnerMutation::AdvisoryArchiveMismatch {
                            b"swapped advisory archive".to_vec()
                        } else {
                            ADVISORY_ARCHIVE.to_vec()
                        },
                    ))
                }
                _ => Err(CommandRunnerError::UnexpectedInvocation),
            }
        } else {
            Err(CommandRunnerError::UnexpectedInvocation)
        }
    }

    fn run_cargo(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        match args.first().map(String::as_str) {
            Some("metadata") => Ok(
                if self.mutation == RunnerMutation::VersionAuthorityFailure {
                    Self::failure(b"metadata authority unavailable")
                } else {
                    Self::output(
                        serde_json::to_vec(&json!({
                            "packages": [{
                                "name": "solstone-windows-app",
                                "version": VERSION
                            }]
                        }))
                        .expect("render metadata"),
                    )
                },
            ),
            Some("deny") => Ok(if self.mutation == RunnerMutation::AdvisoryCommandFailure {
                Self::failure(b"offline advisory rejection")
            } else {
                Self::output(Vec::new())
            }),
            Some("build") => {
                let environment = env.ok_or(CommandRunnerError::UnexpectedInvocation)?;
                if !environment.contains_key("VCToolsVersion")
                    || !environment.contains_key("WindowsSDKVersion")
                {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                if self.mutation == RunnerMutation::CargoBuildNoOutput {
                    return Ok(Self::output(Vec::new()));
                }
                let cargo_target = environment
                    .get("CARGO_TARGET_DIR")
                    .ok_or(CommandRunnerError::UnexpectedInvocation)?;
                fs::create_dir_all(Path::new(cargo_target).join("release"))
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                let executable = if self.mutation == RunnerMutation::CargoBuildDefaultStack {
                    DEFAULT_STACK_APP_BYTES
                } else {
                    UNSIGNED_APP_BYTES
                };
                fs::write(
                    Path::new(cargo_target).join("release/solstone-windows-app.exe"),
                    executable,
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                Ok(Self::output(Vec::new()))
            }
            _ => Err(CommandRunnerError::UnexpectedInvocation),
        }
    }

    fn policy_names_nested_signer(&self) -> bool {
        let policy: Value = serde_json::from_slice(
            &fs::read(self.checkout.join("packaging/signing-policy.json"))
                .expect("read checkout signing policy"),
        )
        .expect("parse checkout signing policy");
        policy.get("nested").is_some()
    }

    fn require_signing_child_env(
        &self,
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<(), CommandRunnerError> {
        let environment = env.ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if environment.len() != 1 {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let path = environment
            .get("PATH")
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        let signtool_parent = Path::new(SIGNTOOL)
            .parent()
            .and_then(child_process_path_text)
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if path.split(';').next() != Some(signtool_parent.as_str()) {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        Ok(())
    }

    fn run_vpk(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        let stage = argument_after(args, "--packDir")?;
        let output = argument_after(args, "--outputDir")?;
        let signed = args.iter().any(|arg| arg == "--signTemplate");
        let signer = if signed {
            self.require_signing_child_env(env)?;
            let template = argument_after(args, "--signTemplate")?;
            let signer = if template == self.artifact_template()? {
                "artifact"
            } else if template.starts_with(&format!("\"{SMCTL}\" sign --keypair-alias "))
                && template.ends_with(" --input {{file}}")
            {
                "digicert"
            } else {
                return Err(CommandRunnerError::UnexpectedInvocation);
            };
            // Velopack signs the app, the stub and the updater it builds, then
            // the setup, once each through the template.
            self.template_signatures
                .lock()
                .map_err(|_| CommandRunnerError::FakeStatePoisoned)?
                .extend(
                    [
                        "solstone-windows-app.exe",
                        "solstone_ExecutionStub.exe",
                        "Squirrel.exe",
                        "solstone-share-target.exe",
                        default_velopack_setup_basename(),
                    ]
                    .map(str::to_owned),
                );
            *self
                .internal_signer
                .lock()
                .map_err(|_| CommandRunnerError::FakeStatePoisoned)? = Some(signer);
            Some(signer)
        } else if env.is_some() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        } else {
            None
        };
        let staged_bytes = fs::read(Path::new(stage).join("solstone-windows-app.exe"))
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let notice_bytes = fs::read(Path::new(stage).join("THIRD_PARTY_NOTICES.md"))
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let rust_notice_bytes = fs::read(Path::new(stage).join("RUST_DEPENDENCY_NOTICES.txt"))
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let app_bytes = if signed {
            SIGNED_APP_BYTES
        } else {
            &staged_bytes
        };
        emit_velopack_output(
            Path::new(output),
            app_bytes,
            &notice_bytes,
            &rust_notice_bytes,
            signer,
            self.reverse_output_order,
            self.mutation,
        )?;
        Ok(Self::output(Vec::new()))
    }

    fn run_minisign(
        &self,
        args: &[String],
        stdin: Option<&[u8]>,
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        // Build the scratch path segment-by-segment so the platform separator
        // matches the finalizer's canonicalized path. A single forward-slash
        // literal joined onto a Windows base leaves mixed separators that no
        // longer string-equal the product's all-backslash canonical path.
        let scratch = self
            .checkout
            .join("target")
            .join("release-finalizer")
            .join(VERSION)
            .join(".advisory-mirror-verify");
        let expected = vec![
            "-V".to_owned(),
            "-p".to_owned(),
            child_process_path_text(&scratch.join("mirror.pub"))
                .ok_or(CommandRunnerError::UnexpectedInvocation)?,
            "-m".to_owned(),
            child_process_path_text(&scratch.join("freshness.json"))
                .ok_or(CommandRunnerError::UnexpectedInvocation)?,
            "-x".to_owned(),
            child_process_path_text(&scratch.join("freshness.json.minisig"))
                .ok_or(CommandRunnerError::UnexpectedInvocation)?,
        ];
        if args != expected || stdin.is_some() || env.is_some() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        Ok(
            if self.mutation == RunnerMutation::AdvisoryMirrorSignatureFailure {
                Self::failure(b"signature verification failed")
            } else {
                Self::output(Vec::new())
            },
        )
    }
}

impl CommandRunner for FakeReleaseRunner {
    fn record_phase(&self, phase: &'static str) -> Result<(), CommandRunnerError> {
        self.events
            .lock()
            .map_err(|_| CommandRunnerError::FakeStatePoisoned)?
            .push(WitnessEvent::Phase(phase.to_owned()));
        if phase == xtask::release_finalizer::PHASE_6_BASELINE_CANDIDATE
            && self.mutation == RunnerMutation::Phase6ContainerReadFailure
        {
            fs::remove_file(self.checkout.join(format!(
                "target/release-finalizer/{VERSION}/vpk-output/Solstone-{VERSION}-full.nupkg"
            )))
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
        if phase == xtask::release_finalizer::PHASE_7_EVIDENCE
            && self.mutation == RunnerMutation::HistoricalCandidateLeak
        {
            fs::write(
                self.candidate_temp()?.join("Solstone-0.2.10-full.nupkg"),
                b"leaked historical package",
            )
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
        if phase == xtask::release_finalizer::PHASE_8_PROMOTION {
            if self.mutation == RunnerMutation::Phase8ArtifactMutation {
                fs::write(
                    self.candidate_temp()?.join("assets.win.json"),
                    b"phase-eight post-hash mutation",
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
            }
            match self.mutation {
                RunnerMutation::PromotionTargetRace => {
                    fs::create_dir_all(
                        self.checkout
                            .join(format!("target/release-candidate/{VERSION}")),
                    )
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                }
                RunnerMutation::ReceiptTargetRace => {
                    fs::write(
                        self.checkout.join(format!(
                            "target/release-evidence/{VERSION}/rust-release-finalization.json"
                        )),
                        b"partial invalid receipt",
                    )
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                }
                _ => {}
            }
        }
        if phase == xtask::native_release_proof::STEP_4_CONTAINERS {
            let names = BundleNames::for_version(VERSION);
            let container = match self.native_proof_mutation {
                NativeProofMutation::NupkgContainerReadFailure => Some(names.full_package()),
                NativeProofMutation::PortableContainerReadFailure => Some(names.portable()),
                _ => None,
            };
            if let Some(container) = container {
                fs::remove_file(
                    self.checkout
                        .join(format!("target/release-candidate/{VERSION}/{container}")),
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
            }
        }
        if phase == xtask::native_release_proof::STEP_5_ROOT_READY {
            let proof_root = self.native_proof_root()?;
            match self.native_proof_mutation {
                NativeProofMutation::NonemptyProofRoot => {
                    fs::write(proof_root.join("unexpected-private-state"), b"private")
                        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                }
                NativeProofMutation::PreexistingInstalledApp
                | NativeProofMutation::PreexistingMatchingInstalledApp => {
                    let installed = proof_root.join("Solstone/current/solstone-windows-app.exe");
                    fs::create_dir_all(
                        installed
                            .parent()
                            .ok_or(CommandRunnerError::UnexpectedInvocation)?,
                    )
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                    let bytes = if self.native_proof_mutation
                        == NativeProofMutation::PreexistingMatchingInstalledApp
                    {
                        SIGNED_APP_BYTES
                    } else {
                        b"preexisting divergent app"
                    };
                    fs::write(installed, bytes)
                        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                }
                _ => {}
            }
        }
        if phase == xtask::native_release_proof::STEP_11_RECEIPT_STAGED
            && self.native_proof_mutation == NativeProofMutation::ReceiptPromotionRace
        {
            fs::write(
                self.checkout.join(format!(
                    "target/release-evidence/{VERSION}/windows-native-proof.json"
                )),
                b"partial promotion race",
            )
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
        Ok(())
    }

    fn run(
        &self,
        program: &Path,
        args: &[String],
        stdin: Option<&[u8]>,
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        self.events
            .lock()
            .map_err(|_| CommandRunnerError::FakeStatePoisoned)?
            .push(WitnessEvent::Invocation {
                program: program.to_path_buf(),
                args: args.to_vec(),
                env: env.cloned(),
            });
        match program.to_str() {
            Some(GIT) => self.run_git(args),
            Some(CARGO) => self.run_cargo(args, env),
            Some(MINISIGN) => self.run_minisign(args, stdin, env),
            Some(NPM) if args.starts_with(&["--prefix".to_owned(), "ui".to_owned()]) => Ok(
                if self.mutation == RunnerMutation::NpmCiFailure
                    && args.iter().any(|arg| arg == "ci")
                {
                    Self::failure(b"offline npm cache missing")
                } else {
                    Self::output(Vec::new())
                },
            ),
            Some(VPK) => self.run_vpk(args, env),
            Some(POWERSHELL)
                if action_uses_script(args, Path::new("packaging/share-target/build.ps1")) =>
            {
                let stage = Path::new(argument_after(args, "-Stage")?);
                if argument_after(args, "-Version")? != VERSION || env.is_some() {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                fs::write(
                    stage.join("solstone-share-registration.ps1"),
                    b"share registration script",
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                fs::write(
                    stage.join("solstone-share-target.msix"),
                    b"unsigned share package",
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                Ok(Self::output(Vec::new()))
            }
            Some(POWERSHELL)
                if action_uses_script(args, Path::new("packaging/preflight-release-tools.ps1")) =>
            {
                if !args.iter().any(|arg| arg == "-Sign") || env.is_some() {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                Ok(Self::output(native_proof_selection_record(
                    self.native_proof_mutation,
                )))
            }
            Some(POWERSHELL)
                if args
                    .iter()
                    .any(|arg| arg == "packaging/signing/preflight-auth.ps1") =>
            {
                self.require_signing_child_env(env)?;
                Ok(if self.mutation == RunnerMutation::SigningAuthFailure {
                    Self::failure(b"signing authentication unavailable")
                } else {
                    Self::output(Vec::new())
                })
            }
            Some(POWERSHELL) if args.iter().any(|arg| arg == ARTIFACT_SIGN_SCRIPT) => {
                self.run_artifact_signer(args, env)
            }
            Some(SMCTL) => self.run_smctl(args, env),
            Some(SIGNTOOL) => self.run_signtool(args),
            Some(POWERSHELL) if args.iter().any(|arg| arg == "scripts/smoke.ps1") => {
                self.run_native_smoke(args, env)
            }
            Some(POWERSHELL)
                if action_uses_script(args, Path::new("scripts/native-proof-host-state.ps1")) =>
            {
                self.run_native_host_state(args, env)
            }
            Some(program) if Path::new(program) == self.native_setup_path() => {
                self.run_native_installer(args, env)
            }
            Some(program)
                if Path::new(program)
                    .ends_with(Path::new("Solstone/current/solstone-windows-app.exe")) =>
            {
                if args != ["--dump-state"] || env.is_none() {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                match self.native_proof_mutation {
                    NativeProofMutation::DumpStateMalformed => Ok(Self::output(b"{".to_vec())),
                    NativeProofMutation::DumpStateWrongVersion => Ok(Self::output(
                        serde_json::to_vec(&json!({
                            "version": "0.2.10",
                            "app_state": "idle"
                        }))
                        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?,
                    )),
                    _ => Ok(Self::output(
                        serde_json::to_vec(&json!({"version": VERSION, "app_state": "idle"}))
                            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?,
                    )),
                }
            }
            _ => Err(CommandRunnerError::UnexpectedInvocation),
        }
    }
}

impl FakeReleaseRunner {
    fn native_setup_path(&self) -> PathBuf {
        self.checkout.join(format!(
            "target/release-candidate/{VERSION}/solstone-setup-{VERSION}.exe"
        ))
    }

    fn run_native_installer(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        if args.len() != 3 || args[0] != "--silent" || args[1] != "--installto" {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let install_root = PathBuf::from(&args[2]);
        let local_app_data = install_root
            .parent()
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if env
            .and_then(|values| values.get("LOCALAPPDATA"))
            .map(String::as_str)
            != local_app_data.to_str()
        {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let installed = install_root.join("current/solstone-windows-app.exe");
        match self.native_proof_mutation {
            NativeProofMutation::InstallerFailure => return Ok(Self::failure(b"install failed")),
            NativeProofMutation::InstallerTimeout => {
                return Ok(CommandOutput {
                    status: 124,
                    stdout: Vec::new(),
                    stderr: b"install timed out".to_vec(),
                });
            }
            NativeProofMutation::InstallerSkipped => {
                return Ok(CommandOutput {
                    status: 3,
                    stdout: b"install skipped".to_vec(),
                    stderr: Vec::new(),
                });
            }
            NativeProofMutation::InstallerNoOp => return Ok(Self::output(Vec::new())),
            NativeProofMutation::InstallerMissingApp => {
                fs::create_dir_all(install_root.join("current"))
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                return Ok(Self::output(Vec::new()));
            }
            _ => {}
        }
        fs::create_dir_all(
            installed
                .parent()
                .ok_or(CommandRunnerError::UnexpectedInvocation)?,
        )
        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let app_bytes = if self.native_proof_mutation == NativeProofMutation::InstalledAppDiverges {
            b"divergent installed executable".as_slice()
        } else {
            SIGNED_APP_BYTES
        };
        fs::write(installed, app_bytes).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        if self.native_proof_mutation != NativeProofMutation::InstallerMissingNotice {
            let notice_bytes =
                if self.native_proof_mutation == NativeProofMutation::InstalledNoticeDiverges {
                    b"divergent installed notice".as_slice()
                } else {
                    THIRD_PARTY_NOTICE_BYTES
                };
            fs::write(
                install_root.join("current/THIRD_PARTY_NOTICES.md"),
                notice_bytes,
            )
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
        if self.native_proof_mutation != NativeProofMutation::InstallerMissingRustNotice {
            let bytes =
                if self.native_proof_mutation == NativeProofMutation::InstalledRustNoticeDiverges {
                    THIRD_PARTY_NOTICE_BYTES
                } else {
                    RUST_DEPENDENCY_NOTICE_BYTES
                };
            fs::write(
                install_root.join("current/RUST_DEPENDENCY_NOTICES.txt"),
                bytes,
            )
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
        Ok(Self::output(Vec::new()))
    }

    /// Stands in for the host-state guard: capture writes the state file beside
    /// a fresh proof root, and restore requires that file and the same root.
    fn run_native_host_state(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        if env.is_some() {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let state = PathBuf::from(argument_after(args, "-StatePath")?);
        let proof_root = state
            .to_str()
            .and_then(|text| text.strip_suffix(".host-state.json"))
            .map(PathBuf::from)
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if proof_root.parent()
            != Some(
                self.checkout
                    .join(format!("target/release-native-proof/{VERSION}"))
                    .as_path(),
            )
        {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        match argument_after(args, "-Mode")? {
            "Capture" => {
                if args.iter().any(|arg| arg == "-ProofRoot")
                    || state.exists()
                    || !proof_root.is_dir()
                    || fs::read_dir(&proof_root)
                        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?
                        .next()
                        .is_some()
                {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                if self.native_proof_mutation == NativeProofMutation::HostStateCaptureFailure {
                    return Ok(Self::failure(b"host state could not be read"));
                }
                fs::write(&state, b"{}").map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                Ok(Self::output(
                    b"host-state before: recorded\nHOST_STATE_CAPTURED\n".to_vec(),
                ))
            }
            "Restore" => {
                if Path::new(argument_after(args, "-ProofRoot")?) != proof_root || !state.is_file()
                {
                    return Err(CommandRunnerError::UnexpectedInvocation);
                }
                match self.native_proof_mutation {
                    NativeProofMutation::HostStateRestoreFailure
                    | NativeProofMutation::SmokeFailureAndHostStateRestoreFailure => {
                        Ok(Self::failure(b"shortcut still points into the proof root"))
                    }
                    NativeProofMutation::HostStateRestoreMissingOk => {
                        Ok(Self::output(b"host-state after: restored\n".to_vec()))
                    }
                    _ => Ok(Self::output(
                        b"host-state after: restored\nHOST_STATE_RESTORED\n".to_vec(),
                    )),
                }
            }
            _ => Err(CommandRunnerError::UnexpectedInvocation),
        }
    }

    fn run_native_smoke(
        &self,
        args: &[String],
        env: Option<&BTreeMap<String, String>>,
    ) -> Result<CommandOutput, CommandRunnerError> {
        let installed = PathBuf::from(argument_after(args, "-AppExe")?);
        let expected_version = argument_after(args, "-ExpectedVersion")?;
        let expected_sha256 = argument_after(args, "-ExpectedSha256")?;
        let dotnet = argument_after(args, "-DotnetPath")?;
        if expected_version != VERSION
            || expected_sha256 != hex_sha256(SIGNED_APP_BYTES)
            || dotnet != DOTNET
            || args.iter().filter(|arg| *arg == "-AppExe").count() != 1
            || args
                .iter()
                .filter(|arg| *arg == "-DisableInstalledFallback")
                .count()
                != 1
            || fs::read(&installed).map_err(|_| CommandRunnerError::UnexpectedInvocation)?
                != SIGNED_APP_BYTES
        {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        let local_app_data = installed
            .ancestors()
            .nth(3)
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        if env
            .and_then(|values| values.get("LOCALAPPDATA"))
            .map(String::as_str)
            != local_app_data.to_str()
        {
            return Err(CommandRunnerError::UnexpectedInvocation);
        }
        match self.native_proof_mutation {
            NativeProofMutation::SmokeFailure
            | NativeProofMutation::SmokeFailureAndHostStateRestoreFailure => {
                Ok(Self::failure(b"health/render failed"))
            }
            NativeProofMutation::SmokeMissingOk => {
                Ok(Self::output(b"health/render gate passed\n".to_vec()))
            }
            NativeProofMutation::SmokeMutatesArtifact => {
                fs::write(
                    self.checkout.join(format!(
                        "target/release-candidate/{VERSION}/assets.win.json"
                    )),
                    b"mutated during smoke",
                )
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                Ok(Self::output(b"SMOKE_OK\n".to_vec()))
            }
            NativeProofMutation::SmokeMutatesManifest => {
                mutate_companion_after_smoke(&self.checkout)?;
                Ok(Self::output(b"SMOKE_OK\n".to_vec()))
            }
            NativeProofMutation::SmokeMutatesSourceNotice
            | NativeProofMutation::SmokeMutatesRustSource => {
                let name =
                    if self.native_proof_mutation == NativeProofMutation::SmokeMutatesRustSource {
                        "RUST_DEPENDENCY_NOTICES.txt"
                    } else {
                        "THIRD_PARTY_NOTICES.md"
                    };
                fs::write(self.checkout.join(name), b"mutated source notice")
                    .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
                Ok(Self::output(b"SMOKE_OK\n".to_vec()))
            }
            _ => Ok(Self::output(
                b"health/render gate passed\nSMOKE_OK\n".to_vec(),
            )),
        }
    }
}

pub fn request(mode: SelectionMode, delta: bool) -> FinalizeRequest {
    FinalizeRequest {
        expected_release_commit: COMMIT.to_owned(),
        sign_mode: mode,
        selection_record: selection_record(mode),
        delta_base_fulls: if delta {
            vec!["Solstone-0.2.10-full.nupkg".to_owned()]
        } else {
            Vec::new()
        },
    }
}

pub fn selection_record(mode: SelectionMode) -> Vec<u8> {
    serde_json::to_vec(&selection_value(mode)).expect("render fake selection")
}

fn native_proof_selection_record(mutation: NativeProofMutation) -> Vec<u8> {
    let mut value = selection_value(SelectionMode::Signed);
    let argv = value["actions"]["native_smoke"]["argv"]
        .as_array_mut()
        .expect("native smoke argv");
    let remove_pair = |argv: &mut Vec<Value>, flag: &str| {
        let index = argv
            .iter()
            .position(|argument| argument.as_str() == Some(flag))
            .expect("native smoke flag");
        argv.drain(index..=index + 1);
    };
    match mutation {
        NativeProofMutation::SmokeMissingAppArgument => remove_pair(argv, "-AppExe"),
        NativeProofMutation::SmokeMissingVersionArgument => remove_pair(argv, "-ExpectedVersion"),
        NativeProofMutation::SmokeMissingHashArgument => remove_pair(argv, "-ExpectedSha256"),
        NativeProofMutation::SmokeFallbackEnabled => {
            argv.retain(|argument| argument.as_str() != Some("-DisableInstalledFallback"));
        }
        NativeProofMutation::SmokeWrongHashTemplate => {
            let value = argv
                .iter_mut()
                .find(|argument| argument.as_str() == Some("{expected_sha256}"))
                .expect("expected hash placeholder");
            *value = Value::String("0".repeat(64));
        }
        NativeProofMutation::SmokeWrongVersionTemplate => {
            let value = argv
                .iter_mut()
                .find(|argument| argument.as_str() == Some("{expected_version}"))
                .expect("expected version placeholder");
            *value = Value::String("0.2.10".to_owned());
        }
        _ => {}
    }
    let mut record = serde_json::to_vec(&value).expect("render native proof selection");
    if mutation == NativeProofMutation::ResolverStdoutLegacyCodepageBytes {
        let installation_path = b"/VisualStudio";
        let insertion = record
            .windows(installation_path.len())
            .position(|window| window == installation_path)
            .expect("native proof Visual Studio path")
            + installation_path.len();
        record.insert(insertion, 0xe9);
    }
    record
}

fn mutate_companion_after_smoke(checkout: &Path) -> Result<(), CommandRunnerError> {
    let path = checkout
        .join(format!("target/release-candidate/{VERSION}"))
        .join(companion_basename());
    let bytes = fs::read(&path).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    let manifest =
        validate_manifest_bytes(&bytes).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    let mut evidence = ReleaseEvidence::from(manifest);
    evidence.dependency_policy.advisory_checked_at = "2026-07-21T12:00:01Z".to_owned();
    let changed =
        render_release_evidence(&evidence).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    fs::write(path, changed).map_err(|_| CommandRunnerError::UnexpectedInvocation)
}

pub fn checkout_facts(checkout: &FakeReleaseCheckout) -> CheckoutFacts {
    let binding = SourceBinding {
        commit: COMMIT.to_owned(),
        checkout_ref: "refs/heads/main".to_owned(),
        cargo_lock_sha256: hex_sha256(
            &fs::read(checkout.root().join("Cargo.lock")).expect("read fake Cargo.lock"),
        ),
        ui_package_lock_sha256: hex_sha256(
            &fs::read(checkout.root().join("ui/package-lock.json")).expect("read fake UI lock"),
        ),
    };
    gather_checkout_facts_from_binding(checkout.root(), VERSION, &binding)
        .expect("gather fake checkout facts")
}

pub fn advisory_tree_sha256() -> String {
    hex_sha256(ADVISORY_ARCHIVE)
}

fn advisory_tree_sha256_static() -> &'static str {
    static DIGEST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIGEST.get_or_init(advisory_tree_sha256).as_str()
}

fn advisory_mirror_public_key_sha256() -> &'static str {
    static DIGEST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIGEST
        .get_or_init(|| hex_sha256(ADVISORY_MIRROR_PUBLIC_KEY))
        .as_str()
}

fn write_mirror_packet(packet_root: &Path, commit: &str, utc: &str, body_mismatch: bool) {
    let mut body = canonical_freshness_body(commit, utc, 86_400);
    if body_mismatch {
        body.extend_from_slice(b" ");
    }
    fs::write(packet_root.join("freshness.json"), body)
        .expect("write advisory mirror freshness receipt");
    let trusted = format_advisory_mirror_trusted_comment(commit, utc, 86_400);
    fs::write(
        packet_root.join("freshness.json.minisig"),
        format!(
            "untrusted comment: signature from fake mirror\ntrusted comment: {trusted}\nfake-global-signature\n"
        ),
    )
    .expect("write advisory mirror freshness signature");
}

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has workspace parent")
}

fn copy_workspace_file(root: &Path, relative: &str) {
    let destination = root.join(relative);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).expect("create copied-file parent");
    }
    fs::copy(workspace_root().join(relative), destination).expect("copy workspace fixture file");
}

fn action(program: &str, argv: &[&str]) -> Value {
    json!({"program": program, "argv": argv})
}

fn selection_value(mode: SelectionMode) -> Value {
    let projection = xtask::rust_release_manifest::project_release_toolchain(workspace_root())
        .expect("release toolchain");
    let rust_version = projection.cargo_version;
    let vpk_version = projection
        .unsigned_native_tools
        .get("vpk")
        .expect("vpk version")
        .clone();
    let mut tools = json!({
        "rustc": {"path": format!("{FAKE_TOOLS_ROOT}/rustc"), "version": rust_version, "host": "x86_64-pc-windows-msvc"},
        "cargo": {"path": CARGO, "version": rust_version},
        "cargo-deny": {"path": format!("{FAKE_TOOLS_ROOT}/cargo-deny"), "version": "0.20.2"},
        "dotnet": {"path": DOTNET, "version": "8.0.422"},
        "vpk": {"path": VPK, "version": vpk_version, "packageId": "vpk"},
        "node": {"path": format!("{FAKE_TOOLS_ROOT}/node"), "version": "24.16.0"},
        "npm": {"path": NPM, "version": "11.13.0"},
        "msvc-cl": {
            "path": format!("{FAKE_TOOLS_ROOT}/VC/bin/cl.exe"), "compilerVersion": "19.44.35228",
            "toolsetVersion": "14.44.35207", "host": "x64", "target": "x64",
            "vcvarsallPath": format!("{FAKE_TOOLS_ROOT}/VC/vcvarsall.bat"),
            "vcvarsVersionArg": "-vcvars_ver=14.44.35207",
            "installationPath": format!("{FAKE_TOOLS_ROOT}/VisualStudio")
        },
        "windows-sdk": {"path": format!("{FAKE_TOOLS_ROOT}/WindowsKits"), "version": "10.0.26100.0"},
        "powershell": {"path": POWERSHELL, "version": "5.1"}
    });
    let mut actions = json!({
        "npm_ci": action(NPM, &["--prefix", "ui", "ci", "--offline"]),
        "npm_build": action(NPM, &["--prefix", "ui", "run", "build"]),
        "cargo_release_build": action(CARGO, &["build", "--locked", "-p", "solstone-windows-app", "--release", "--features", &xtask::rust_release_manifest::release_features().join(",")]),
        "vpk_pack": action(VPK, &["pack", "--packId", "Solstone", "--packVersion", "{version}", "--packDir", "{stage_dir}", "--mainExe", "solstone-windows-app.exe", "--outputDir", "{output_dir}", "--packTitle", PACK_TITLE, "--packAuthors", "sol pbc", "--icon", "src-tauri/icons/icon.ico", "--channel", "win", "--runtime", "win-x64", "--framework", "webview2", "--releaseNotes", "{release_notes}"]),
        "cargo_deny_advisories": action(CARGO, &["deny", "--locked", "--offline", "--config", "{advisory_config}", "check", "advisories"]),
        "native_smoke": action(POWERSHELL, &["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "scripts/smoke.ps1", "-AppExe", "{installed_exe}", "-ExpectedVersion", "{expected_version}", "-ExpectedSha256", "{expected_sha256}", "-DisableInstalledFallback", "-DotnetPath", "{dotnet_path}"])
    });
    if mode == SelectionMode::Signed {
        tools["smctl"] = json!({"path": SMCTL, "version": "1.64.2"});
        tools["signtool"] = json!({"path": SIGNTOOL, "version": "10.0.26100.7705", "originalFilename": "SIGNTOOL.EXE"});
        actions["signing_auth_preflight"] = action(
            POWERSHELL,
            &[
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                "packaging/signing/preflight-auth.ps1",
                "-SmctlPath",
                "{smctl_path}",
            ],
        );
        actions["smctl_sign"] = action(
            SMCTL,
            &[
                "sign",
                "--keypair-alias",
                "{keypair_alias}",
                "--input",
                "{file}",
            ],
        );
        actions["signtool_verify"] = action(SIGNTOOL, &["verify", "/pa", "/all", "/v", "{file}"]);
        for (name, mode) in [
            ("nested_sign", "append"),
            ("internal_sign", "replace"),
            ("signature_remove", "remove"),
        ] {
            actions[name] = action(POWERSHELL, &artifact_sign_argv(mode));
        }
    }
    json!({
        "schema": "solstone.release-tool-selection.v1",
        "mode": if mode == SelectionMode::Signed { "signed" } else { "unsigned" },
        "tools": tools,
        "actions": actions,
        "msvc_environment": {
            "PATH": format!("{FAKE_TOOLS_ROOT}/VC/bin;{FAKE_TOOLS_ROOT}/WindowsKits/bin"),
            "INCLUDE": format!("{FAKE_TOOLS_ROOT}/VC/include"),
            "LIB": format!("{FAKE_TOOLS_ROOT}/VC/lib"),
            "LIBPATH": format!("{FAKE_TOOLS_ROOT}/VC/libpath"),
            "VCINSTALLDIR": format!("{FAKE_TOOLS_ROOT}/VC"),
            "VCToolsInstallDir": format!("{FAKE_TOOLS_ROOT}/VC/Tools/MSVC/14.44.35207"),
            "VCToolsVersion": "14.44.35207",
            "UniversalCRTSdkDir": format!("{FAKE_TOOLS_ROOT}/WindowsKits"),
            "UCRTVersion": "10.0.26100.0",
            "WindowsSdkDir": format!("{FAKE_TOOLS_ROOT}/WindowsKits"),
            "WindowsSdkBinPath": format!("{FAKE_TOOLS_ROOT}/WindowsKits/bin"),
            "WindowsLibPath": format!("{FAKE_TOOLS_ROOT}/WindowsKits/UnionMetadata"),
            "WindowsSDKVersion": "10.0.26100.0"
        }
    })
}

fn argument_after<'a>(args: &'a [String], name: &str) -> Result<&'a str, CommandRunnerError> {
    let index = args
        .iter()
        .position(|arg| arg == name)
        .ok_or(CommandRunnerError::UnexpectedInvocation)?;
    args.get(index + 1)
        .map(String::as_str)
        .ok_or(CommandRunnerError::UnexpectedInvocation)
}

fn emit_velopack_output(
    output: &Path,
    app_bytes: &[u8],
    notice_bytes: &[u8],
    rust_notice_bytes: &[u8],
    setup_signer: Option<&str>,
    reverse_order: bool,
    mutation: RunnerMutation,
) -> Result<(), CommandRunnerError> {
    let historical: Vec<String> = fs::read_dir(output)
        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?
        .map(|entry| {
            entry
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?
                .file_name()
                .into_string()
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)
        })
        .collect::<Result<_, _>>()?;
    let has_delta = !historical.is_empty();
    let canonical_names = BundleNames::for_version(VERSION);
    let full_name = canonical_names.full_package().to_owned();
    let delta_name = canonical_names.delta_package().to_owned();
    let portable_name = canonical_names.portable().to_owned();
    let assets_name = canonical_names.assets().to_owned();
    let releases_name = canonical_names.releases().to_owned();
    let feed_name = canonical_names.release_feed().to_owned();
    let default_setup_name = default_velopack_setup_basename();
    let nupkg_notice = match mutation {
        RunnerMutation::NupkgNoticeMissing => None,
        RunnerMutation::NupkgNoticeChanged | RunnerMutation::BothNoticesChanged => {
            Some(rust_notice_bytes)
        }
        _ => Some(notice_bytes),
    };
    let nupkg_rust_notice = match mutation {
        RunnerMutation::NupkgRustNoticeMissing => None,
        RunnerMutation::NupkgRustNoticeChanged => Some(notice_bytes),
        _ => Some(rust_notice_bytes),
    };
    let full = match mutation {
        RunnerMutation::NupkgExecutableDiverges => build_velopack_nupkg(
            "lib/app/solstone-windows-app.exe",
            b"divergent nupkg executable",
            false,
        ),
        RunnerMutation::NupkgMemberMissing => build_velopack_nupkg_with_notices(
            "lib/app/not-the-app.exe",
            app_bytes,
            nupkg_notice,
            nupkg_rust_notice,
            false,
        ),
        RunnerMutation::NupkgMemberCaseCollision => {
            build_velopack_nupkg("lib/app/solstone-windows-app.exe", app_bytes, true)
        }
        _ => build_velopack_nupkg_with_notices(
            "lib/app/solstone-windows-app.exe",
            app_bytes,
            nupkg_notice,
            nupkg_rust_notice,
            false,
        ),
    };
    let portable_notice = match mutation {
        RunnerMutation::PortableNoticeMissing => None,
        RunnerMutation::PortableNoticeChanged | RunnerMutation::BothNoticesChanged => {
            Some(rust_notice_bytes)
        }
        _ => Some(notice_bytes),
    };
    let portable_rust_notice = match mutation {
        RunnerMutation::PortableRustNoticeMissing => None,
        RunnerMutation::PortableRustNoticeChanged => Some(notice_bytes),
        _ => Some(rust_notice_bytes),
    };
    let portable = match mutation {
        RunnerMutation::PortableExecutableDiverges => build_velopack_portable_with_notices(
            b"divergent portable executable",
            portable_notice,
            portable_rust_notice,
        ),
        _ => build_velopack_portable_with_notices(app_bytes, portable_notice, portable_rust_notice),
    };
    let (full, portable) = match mutation {
        RunnerMutation::DuplicateNotice(member) if member.starts_with("lib/") => {
            (duplicate_member(full, member), portable)
        }
        RunnerMutation::DuplicateNotice(member) => (full, duplicate_member(portable, member)),
        _ => (full, portable),
    };
    let delta = format!("inert delta for {VERSION}").into_bytes();
    let setup = match setup_signer {
        Some(signer) => format!("{SETUP_SIGNATURES}{signer}").into_bytes(),
        None => b"inert unsigned setup executable".to_vec(),
    };
    let mut assets = assets_bytes(
        &full_name,
        has_delta,
        &delta_name,
        default_setup_name,
        &portable_name,
    );
    if matches!(
        mutation,
        RunnerMutation::AssetsMissingInstaller
            | RunnerMutation::AssetsMalformed
            | RunnerMutation::AssetsDuplicateInstaller
            | RunnerMutation::AssetsChangedInstaller
            | RunnerMutation::DeltaAssetsMissing
    ) {
        let mut records: Vec<Value> = serde_json::from_slice(&assets)
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        match mutation {
            RunnerMutation::AssetsMalformed => {
                assets = b"{".to_vec();
            }
            RunnerMutation::AssetsMissingInstaller => {
                records.retain(|record| record["Type"] != "Installer");
            }
            RunnerMutation::AssetsDuplicateInstaller => records.push(json!({
                "RelativeFileName": default_setup_name, "Type": "Installer"
            })),
            RunnerMutation::AssetsChangedInstaller => {
                if let Some(record) = records
                    .iter_mut()
                    .find(|record| record["Type"] == "Installer")
                {
                    record["RelativeFileName"] = Value::String(setup_exe_name(VERSION));
                }
            }
            RunnerMutation::DeltaAssetsMissing => {
                records.retain(|record| record["Type"] != "Delta");
            }
            _ => {}
        }
        if mutation != RunnerMutation::AssetsMalformed {
            assets = serde_json::to_vec(&records)
                .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        }
    }
    let feed_has_delta = has_delta && mutation != RunnerMutation::DeltaFeedMissing;
    let feed = feed_bytes(
        &full_name,
        &full,
        feed_has_delta,
        &delta_name,
        &delta,
        &historical,
        output,
    )?;
    let releases = if mutation == RunnerMutation::ReleasesFullMissing {
        releases_bytes(
            "Solstone-0.2.9-full.nupkg",
            b"missing current",
            &historical,
            output,
        )?
    } else {
        releases_bytes(&full_name, &full, &historical, output)?
    };
    let mut files: Vec<(String, &[u8])> = vec![
        (assets_name, &assets),
        (releases_name, &releases),
        (feed_name, &feed),
        (full_name.clone(), &full),
        (portable_name.clone(), &portable),
        (default_setup_name.to_owned(), &setup),
    ];
    if has_delta && mutation != RunnerMutation::DeltaPackageMissing {
        files.push((delta_name.clone(), &delta));
    }
    if reverse_order {
        files.reverse();
    }
    for (name, bytes) in files {
        if mutation == RunnerMutation::VpkMissingOutput && name == portable_name {
            continue;
        }
        fs::write(output.join(&name), bytes)
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    }
    if mutation == RunnerMutation::VpkExtraOutput {
        fs::write(output.join("unexpected-vpk-output.bin"), b"unexpected")
            .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    }
    if mutation == RunnerMutation::VpkDefaultSetupConflict {
        fs::write(
            output.join(setup_exe_name(VERSION)),
            b"conflicting versioned setup",
        )
        .map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
    }
    Ok(())
}

pub fn build_velopack_nupkg(
    app_name: &str,
    app_bytes: &[u8],
    add_case_colliding_canonical: bool,
) -> Vec<u8> {
    build_velopack_nupkg_with_notices(
        app_name,
        app_bytes,
        Some(THIRD_PARTY_NOTICE_BYTES),
        Some(RUST_DEPENDENCY_NOTICE_BYTES),
        add_case_colliding_canonical,
    )
}

#[allow(dead_code)]
pub fn build_velopack_nupkg_with_notices(
    app_name: &str,
    app_bytes: &[u8],
    notice_bytes: Option<&[u8]>,
    rust_notice_bytes: Option<&[u8]>,
    add_case_colliding_canonical: bool,
) -> Vec<u8> {
    let mut members: Vec<(&str, &[u8])> = vec![
        (VELOPACK_NUPKG_ENTRY_NAMES[0], b"inert content types"),
        (VELOPACK_NUPKG_ENTRY_NAMES[1], b"inert icon"),
        (VELOPACK_NUPKG_ENTRY_NAMES[2], b"inert nuspec"),
        (VELOPACK_NUPKG_ENTRY_NAMES[3], b"inert relationships"),
        (app_name, app_bytes),
        (VELOPACK_NUPKG_ENTRY_NAMES[6], b"inert execution stub"),
        (VELOPACK_NUPKG_ENTRY_NAMES[7], VERSION.as_bytes()),
        (VELOPACK_NUPKG_ENTRY_NAMES[8], b"inert squirrel executable"),
    ];
    if let Some(notice_bytes) = notice_bytes {
        members.insert(5, (VELOPACK_NUPKG_ENTRY_NAMES[5], notice_bytes));
    }
    if let Some(rust_notice_bytes) = rust_notice_bytes {
        members.push((VELOPACK_NUPKG_ENTRY_NAMES[9], rust_notice_bytes));
    }
    members.push((VELOPACK_NUPKG_ENTRY_NAMES[10], b"inert share target"));
    members.push((
        VELOPACK_NUPKG_ENTRY_NAMES[11],
        if app_bytes == UNSIGNED_APP_BYTES {
            b"unsigned share package"
        } else {
            b"signed share package"
        },
    ));
    members.push((VELOPACK_NUPKG_ENTRY_NAMES[12], b"share registration script"));
    if add_case_colliding_canonical {
        members.push(("LIB/APP/SOLSTONE-WINDOWS-APP.EXE", app_bytes));
    }
    build_zip_members(&members)
}

#[allow(dead_code)]
pub fn build_velopack_portable(app_bytes: &[u8]) -> Vec<u8> {
    build_velopack_portable_with_notices(
        app_bytes,
        Some(THIRD_PARTY_NOTICE_BYTES),
        Some(RUST_DEPENDENCY_NOTICE_BYTES),
    )
}

#[allow(dead_code)]
pub fn build_velopack_portable_with_notices(
    app_bytes: &[u8],
    notice_bytes: Option<&[u8]>,
    rust_notice_bytes: Option<&[u8]>,
) -> Vec<u8> {
    let mut members: Vec<(&str, &[u8])> = vec![
        (VELOPACK_PORTABLE_ENTRY_NAMES[0], b""),
        (VELOPACK_PORTABLE_ENTRY_NAMES[1], b"inert portable launcher"),
        (VELOPACK_PORTABLE_ENTRY_NAMES[2], b"inert portable updater"),
        (VELOPACK_PORTABLE_ENTRY_NAMES[3], app_bytes),
        (VELOPACK_PORTABLE_ENTRY_NAMES[5], VERSION.as_bytes()),
    ];
    if let Some(notice_bytes) = notice_bytes {
        members.insert(4, (VELOPACK_PORTABLE_ENTRY_NAMES[4], notice_bytes));
    }
    if let Some(rust_notice_bytes) = rust_notice_bytes {
        members.push((VELOPACK_PORTABLE_ENTRY_NAMES[6], rust_notice_bytes));
    }
    members.push((VELOPACK_PORTABLE_ENTRY_NAMES[7], b"inert share target"));
    members.push((
        VELOPACK_PORTABLE_ENTRY_NAMES[8],
        if app_bytes == UNSIGNED_APP_BYTES {
            b"unsigned share package"
        } else {
            b"signed share package"
        },
    ));
    members.push((
        VELOPACK_PORTABLE_ENTRY_NAMES[9],
        b"share registration script",
    ));
    build_zip_members(&members)
}

pub fn duplicate_member(bytes: Vec<u8>, name: &str) -> Vec<u8> {
    // Write a distinct name first because ZipWriter rejects duplicate names.
    let alias = format!("{}!", &name[..name.len() - 1]);
    let mut zip = ZipWriter::new_append(Cursor::new(bytes)).unwrap();
    zip.start_file(&alias, SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"duplicate").unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    let mut count = 0;
    while let Some(i) = bytes
        .windows(alias.len())
        .position(|w| w == alias.as_bytes())
    {
        bytes[i..i + name.len()].copy_from_slice(name.as_bytes());
        count += 1;
    }
    assert_eq!(count, 2);
    bytes
}

fn build_zip_members(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    for (member, bytes) in members {
        writer
            .start_file(*member, options)
            .expect("start inert member");
        writer.write_all(bytes).expect("write inert member");
    }
    writer.finish().expect("finish inert archive").into_inner()
}

fn assets_bytes(full: &str, has_delta: bool, delta: &str, setup: &str, portable: &str) -> Vec<u8> {
    let mut records = vec![
        json!({"RelativeFileName": full, "Type": "Full"}),
        json!({"RelativeFileName": setup, "Type": "Installer"}),
        json!({"RelativeFileName": portable, "Type": "Portable"}),
    ];
    if has_delta {
        records.insert(1, json!({"RelativeFileName": delta, "Type": "Delta"}));
    }
    serde_json::to_vec(&records).expect("render assets")
}

fn feed_bytes(
    full_name: &str,
    full: &[u8],
    has_delta: bool,
    delta_name: &str,
    delta: &[u8],
    historical: &[String],
    output: &Path,
) -> Result<Vec<u8>, CommandRunnerError> {
    let mut assets = Vec::new();
    for name in historical {
        let bytes =
            fs::read(output.join(name)).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        let version = name
            .strip_prefix("Solstone-")
            .and_then(|value| value.strip_suffix("-full.nupkg"))
            .ok_or(CommandRunnerError::UnexpectedInvocation)?;
        assets.push(feed_record(version, "Full", name, &bytes));
    }
    assets.push(feed_record(VERSION, "Full", full_name, full));
    if has_delta {
        assets.push(feed_record(VERSION, "Delta", delta_name, delta));
    }
    serde_json::to_vec(&json!({"Assets": assets}))
        .map_err(|_| CommandRunnerError::UnexpectedInvocation)
}

fn feed_record(version: &str, kind: &str, name: &str, bytes: &[u8]) -> Value {
    json!({
        "PackageId": "Solstone", "Version": version, "Type": kind, "FileName": name,
        "SHA1": hex_sha1(bytes), "SHA256": hex_sha256(bytes), "Size": bytes.len(),
        "NotesMarkdown": "", "NotesHTML": ""
    })
}

fn releases_bytes(
    full_name: &str,
    full: &[u8],
    historical: &[String],
    output: &Path,
) -> Result<Vec<u8>, CommandRunnerError> {
    let mut rows = Vec::new();
    for name in historical {
        let bytes =
            fs::read(output.join(name)).map_err(|_| CommandRunnerError::UnexpectedInvocation)?;
        rows.push(format!("{} {} {}", hex_sha1(&bytes), name, bytes.len()));
    }
    rows.push(format!("{} {} {}", hex_sha1(full), full_name, full.len()));
    rows.sort();
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend_from_slice(rows.join("\n").as_bytes());
    bytes.push(b'\n');
    Ok(bytes)
}

fn accepted_signtool_grammar() -> String {
    include_str!("../fixtures/signtool/verify-signed-setup.txt").to_owned()
}

fn artifact_signtool_grammar() -> String {
    include_str!("../fixtures/signtool/verify-artifact-signed-internal.txt").to_owned()
}

fn hex_sha1(bytes: &[u8]) -> String {
    Sha1::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
