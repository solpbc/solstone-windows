// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Source-bound build-to-finalize release transaction.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::artifact_fs::{self, child_process_path_text, ContainedRoot, UnixModePolicy};
use crate::release_advisory::{
    run_advisory_check, AdvisoryError, AdvisoryProvenance, MirrorPacketInputs,
};
use crate::release_clock::Clock;
use crate::release_container::{
    compare_executable_baseline, pe_member_names, ContainerKind, ContainerMemberReader,
    ExecutableContainerReader, ReleaseContainerError,
};
use crate::release_exec::{CommandOutput, CommandRunner};
use crate::release_finalizer_fs::{
    create_candidate_temp, create_contained_directory, DeletionPlan, ReleaseCleanupCatalog,
};
use crate::release_receipt::{
    candidate_relative_path, stage_finalization_receipt, AdvisoryDatabaseReceipt, CandidateReceipt,
    CompanionManifestReceipt, FinalizationReceipt, PackagedExecutableEvidence,
    FINALIZATION_RECEIPT_SCHEMA_V2,
};
use crate::release_selection::{
    artifact_sign_argv, ManifestSafeToolProjection, ReleaseToolSelection, SelectedAction,
    SelectionMode, ARTIFACT_SIGN_SCRIPT, PORTABLE_LAUNCHER,
};
use crate::release_signing::{
    verify_internal_signature, verify_release_signing, SigningError, SigningPolicy,
    SigningVerificationRequest,
};
use crate::release_source_binding::{SourceBinding, SourceBindingError, SourceBindingVerifier};
use crate::rust_release_manifest::{
    self, companion_basename, ArtifactEvidence, BundleNames, DependencyPolicy, ReleaseEvidence,
    RustEvidence, TargetEvidence, PRODUCT, TARGET_FEATURES, TARGET_PROFILE, TARGET_TRIPLE,
};
use crate::version_gate;

const STAGED_EXECUTABLE: &str = "solstone-windows-app.exe";
const STAGED_NOTICE: &str = "THIRD_PARTY_NOTICES.md";
const NUPKG_NOTICE: &str = "lib/app/THIRD_PARTY_NOTICES.md";
const PORTABLE_NOTICE: &str = "current/THIRD_PARTY_NOTICES.md";
const STAGED_RUST_NOTICES: &str = "RUST_DEPENDENCY_NOTICES.txt";
const NUPKG_RUST_NOTICES: &str = "lib/app/RUST_DEPENDENCY_NOTICES.txt";
const PORTABLE_RUST_NOTICES: &str = "current/RUST_DEPENDENCY_NOTICES.txt";
const SIGNING_POLICY: &str = "packaging/signing-policy.json";
/// Every executable Velopack signs inside each package: the app, its execution
/// stub and the updater. The setup is signed separately.
const NUPKG_SIGNED_INTERNALS: [&str; 4] = [
    "lib/app/solstone-windows-app.exe",
    "lib/app/solstone-windows-app_ExecutionStub.exe",
    "lib/app/Squirrel.exe",
    "lib/app/solstone-share-target.exe",
];
const PORTABLE_SIGNED_INTERNALS: [&str; 4] = [
    "current/solstone-windows-app.exe",
    PORTABLE_LAUNCHER,
    "Update.exe",
    "current/solstone-share-target.exe",
];
const ACTION_OUTPUT_TAIL_BYTES: usize = 512;

pub const PHASE_1_REQUEST_SOURCE: &str = "finalize.phase-1.request-source";
pub const PHASE_2_CLEANUP: &str = "finalize.phase-2.cleanup";
pub const PHASE_3_ADVISORY_PREFLIGHT: &str = "finalize.phase-3.advisory-preflight";
pub const PHASE_4_BUILD: &str = "finalize.phase-4.build";
pub const PHASE_5_VELOPACK: &str = "finalize.phase-5.velopack";
pub const PHASE_6_BASELINE_CANDIDATE: &str = "finalize.phase-6.baseline-candidate";
pub const PHASE_7_EVIDENCE: &str = "finalize.phase-7.evidence";
pub const PHASE_8_PROMOTION: &str = "finalize.phase-8.promotion";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinalizeRequest {
    pub expected_release_commit: String,
    pub sign_mode: SelectionMode,
    pub selection_record: Vec<u8>,
    pub delta_base_fulls: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct FinalizeRuntime<'a> {
    pub checkout_root: &'a Path,
    pub git_program: &'a Path,
    pub advisory_tree_sha256: &'a str,
    pub signing_keypair_alias: Option<&'a str>,
    pub mirror_locator: String,
    pub freshness_receipt: PathBuf,
    pub mirror_public_key: PathBuf,
    pub minisign_program: PathBuf,
    pub mirror_public_key_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinalizeResult {
    pub version: String,
    pub candidate_relative_path: String,
    pub receipt_relative_path: String,
    pub manifest_sha256: String,
    pub signing_mode: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutableReadSource {
    VelopackOutput,
    FullNupkg,
    PortableZip,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FinalizeError {
    PhaseTransition,
    RequestInvalid,
    SelectionInvalid,
    SelectionModeMismatch,
    VersionAuthority,
    SourceBinding(SourceBindingError),
    Cleanup,
    TransactionDirectory,
    Advisory(AdvisoryError),
    ReleaseNotes,
    SigningRuntime,
    ActionFailed {
        action: &'static str,
        output_tail: String,
        output_truncated: bool,
    },
    BuildArtifact,
    MainThreadStack {
        reserve: Option<u64>,
    },
    ThirdPartyNotice,
    RustDependencyNotice,
    ShareTargetPayload(&'static str),
    DeltaSeed,
    VelopackInventory,
    DeltaSeedChanged,
    AssetsReconciliation,
    LedgerReconciliation,
    SigningVerification(SigningError),
    SignedInternalsInventory {
        container: ContainerKind,
    },
    InternalSigning {
        member: String,
        cause: SigningError,
    },
    ExecutableDivergence {
        nupkg: PackagedExecutableEvidence,
        portable: PackagedExecutableEvidence,
        pre_pack: Option<PackagedExecutableEvidence>,
    },
    ExecutableContainer(ReleaseContainerError),
    ExecutableRead(ExecutableReadSource),
    NoticeContainer(ReleaseContainerError),
    NoticeDivergence {
        expected: PackagedExecutableEvidence,
        nupkg: PackagedExecutableEvidence,
        portable: PackagedExecutableEvidence,
    },
    RustNoticeDivergence {
        expected: PackagedExecutableEvidence,
        nupkg: PackagedExecutableEvidence,
        portable: PackagedExecutableEvidence,
    },
    CandidateAssembly,
    EvidenceConstruction,
    ManifestValidation,
    ReceiptStaging,
    SourceReverification(SourceBindingError),
    CandidatePromotion,
    ReceiptPromotion,
    FailureCleanup,
}

impl fmt::Display for FinalizeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PhaseTransition => write!(
                formatter,
                "release finalizer phase transition could not be witnessed; recreate the command runner and restart the transaction"
            ),
            Self::RequestInvalid => write!(
                formatter,
                "release finalizer request is incomplete or non-canonical; pass the full expected commit and reviewed runtime evidence"
            ),
            Self::SelectionInvalid => write!(
                formatter,
                "release-tool selection record is invalid; rerun preflight and pass its exact JSON bytes on stdin"
            ),
            Self::SelectionModeMismatch => write!(
                formatter,
                "requested signing mode disagrees with the selection record; rerun preflight in the requested mode"
            ),
            Self::VersionAuthority => write!(
                formatter,
                "selected Cargo could not establish the metadata version authority; restore the locked checkout and selected Cargo"
            ),
            Self::SourceBinding(cause) => {
                write!(formatter, "release source binding failed: {cause}")
            }
            Self::Cleanup => write!(
                formatter,
                "release cleanup confinement or execution failed; remediate the reported catalog path and restart before building"
            ),
            Self::TransactionDirectory => write!(
                formatter,
                "release transaction directories are not newly empty and contained; run confined cleanup and restart"
            ),
            Self::Advisory(cause) => {
                write!(formatter, "release advisory gate failed: {cause}")
            }
            Self::ReleaseNotes => write!(
                formatter,
                "CHANGELOG lacks one nonempty section for the cargo-metadata release version; cut the reviewed release notes and restart"
            ),
            Self::SigningRuntime => write!(
                formatter,
                "signed finalization lacks a safe keypair alias runtime input; provide the build-box SM_KEYPAIR_ALIAS and restart"
            ),
            Self::ActionFailed {
                action,
                output_tail,
                output_truncated,
            } => {
                if output_tail.is_empty() {
                    write!(
                        formatter,
                        "selected release action {action} failed without child output; repair that selected tool or its inputs and restart the whole transaction"
                    )
                } else if *output_truncated {
                    write!(
                        formatter,
                        "selected release action {action} failed; child output tail (truncated to {ACTION_OUTPUT_TAIL_BYTES} bytes): {output_tail}; repair that selected tool or its inputs and restart the whole transaction"
                    )
                } else {
                    write!(
                        formatter,
                        "selected release action {action} failed; child output: {output_tail}; repair that selected tool or its inputs and restart the whole transaction"
                    )
                }
            }
            Self::BuildArtifact => write!(
                formatter,
                "the release build did not produce one stable contained app executable; repair the selected Cargo build and restart"
            ),
            Self::MainThreadStack { reserve } => match reserve {
                Some(reserve) => write!(
                    formatter,
                    "the app executable reserves {reserve} bytes of main-thread stack, below the required {}; restore the /STACK link argument in src-tauri/build.rs and restart",
                    crate::pe_stack::MAIN_THREAD_STACK_RESERVE
                ),
                None => write!(
                    formatter,
                    "the app executable's main-thread stack reserve could not be read from its PE header; repair the selected Cargo build and restart"
                ),
            },
            Self::ShareTargetPayload(member) => write!(formatter, "packaged share target member {member} is missing or differs from the staged release"),
            Self::ThirdPartyNotice => write!(
                formatter,
                "the third-party notice is missing, empty, or changed before packaging; restore THIRD_PARTY_NOTICES.md and restart"
            ),
            Self::RustDependencyNotice => write!(
                formatter,
                "the Rust dependency notices are missing, empty, or changed before packaging; restore RUST_DEPENDENCY_NOTICES.txt and restart"
            ),
            Self::DeltaSeed => write!(
                formatter,
                "an explicit delta-base full package could not be copied exactly; restore the allowlisted historical package and restart"
            ),
            Self::VelopackInventory => write!(
                formatter,
                "Velopack output differs from the explicit seeds plus exact current output set; clear transaction output and restart"
            ),
            Self::DeltaSeedChanged => write!(
                formatter,
                "Velopack changed an allowlisted historical full package; restore the immutable seed and restart"
            ),
            Self::AssetsReconciliation => write!(
                formatter,
                "assets.win.json does not contain exactly one default Installer record to version; rebuild with pinned Velopack"
            ),
            Self::LedgerReconciliation => write!(
                formatter,
                "Velopack ledgers disagree about the current full or delta artifacts; rebuild the complete output in one transaction"
            ),
            Self::SigningVerification(cause) => {
                write!(formatter, "final setup signing verification failed: {cause}")
            }
            Self::SignedInternalsInventory { container } => write!(
                formatter,
                "{} does not hold exactly the executables Velopack signs for this app (app, execution stub, updater); inspect the pinned Velopack output and rebuild the candidate",
                container.label()
            ),
            Self::InternalSigning { member, cause } => {
                write!(formatter, "{member} failed signing verification: {cause}")
            }
            Self::ExecutableDivergence {
                nupkg,
                portable,
                pre_pack,
            } => {
                write!(
                    formatter,
                    "full nupkg and portable executable evidence disagree (full nupkg sha256={}, bytes={}; portable ZIP sha256={}, bytes={}; ",
                    nupkg.sha256, nupkg.bytes, portable.sha256, portable.bytes
                )?;
                if let Some(pre_pack) = pre_pack {
                    write!(
                        formatter,
                        "pre-pack diagnostic sha256={}, bytes={}, not an equality term",
                        pre_pack.sha256, pre_pack.bytes
                    )?;
                } else {
                    write!(
                        formatter,
                        "pre-pack diagnostic unavailable, not an equality term"
                    )?;
                }
                write!(
                    formatter,
                    "); rebuild both containers in this transaction and retry"
                )
            }
            Self::ExecutableContainer(cause) => cause.fmt(formatter),
            Self::ExecutableRead(source) => match source {
                ExecutableReadSource::VelopackOutput => write!(
                    formatter,
                    "Velopack output containment could not be established for executable comparison; restore the newly produced output directory and restart the transaction"
                ),
                ExecutableReadSource::FullNupkg => write!(
                    formatter,
                    "full nupkg could not be stable-read for executable comparison; restore one regular contained current full package and restart the transaction"
                ),
                ExecutableReadSource::PortableZip => write!(
                    formatter,
                    "portable ZIP could not be stable-read for executable comparison; restore one regular contained portable package and restart the transaction"
                ),
            },
            Self::NoticeContainer(cause) => fmt_notice_container_error(cause, formatter),
            Self::NoticeDivergence {
                expected,
                nupkg,
                portable,
            } => write!(
                formatter,
                "packaged third-party notice differs from THIRD_PARTY_NOTICES.md (source sha256={}, bytes={}; full nupkg sha256={}, bytes={}; portable ZIP sha256={}, bytes={}); rebuild both containers in this transaction and retry",
                expected.sha256,
                expected.bytes,
                nupkg.sha256,
                nupkg.bytes,
                portable.sha256,
                portable.bytes
            ),
            Self::RustNoticeDivergence {
                expected,
                nupkg,
                portable,
            } => write!(
                formatter,
                "packaged Rust dependency notices differ from RUST_DEPENDENCY_NOTICES.txt (source sha256={}, bytes={}; full nupkg sha256={}, bytes={}; portable ZIP sha256={}, bytes={}); rebuild both containers in this transaction and retry",
                expected.sha256,
                expected.bytes,
                nupkg.sha256,
                nupkg.bytes,
                portable.sha256,
                portable.bytes
            ),
            Self::CandidateAssembly => write!(
                formatter,
                "candidate assembly failed before evidence rendering; discard the temporary candidate and restart"
            ),
            Self::EvidenceConstruction => write!(
                formatter,
                "release evidence could not be constructed canonically; restore verified artifact, tool, and advisory inputs"
            ),
            Self::ManifestValidation => write!(
                formatter,
                "the assembled candidate failed strict release-manifest validation; discard it and rebuild the full bundle"
            ),
            Self::ReceiptStaging => write!(
                formatter,
                "the finalization receipt could not be staged atomically; restore the contained evidence directory and restart"
            ),
            Self::SourceReverification(cause) => {
                write!(formatter, "release source reverification failed: {cause}")
            }
            Self::CandidatePromotion => write!(
                formatter,
                "the complete candidate could not be atomically promoted; clear the confined same-version target and restart"
            ),
            Self::ReceiptPromotion => write!(
                formatter,
                "the candidate promoted but its receipt did not; the candidate was withdrawn, so restore evidence storage and restart"
            ),
            Self::FailureCleanup => write!(
                formatter,
                "release finalization failed and confined temporary cleanup also refused; remediate containment before retrying"
            ),
        }
    }
}

impl std::error::Error for FinalizeError {}

fn fmt_notice_container_error(
    cause: &ReleaseContainerError,
    formatter: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    match cause {
        ReleaseContainerError::CanonicalMemberIsDirectory { container } => write!(
            formatter,
            "{} stores the third-party notice as a directory; rebuild it with the notice as one regular file",
            container.label()
        ),
        ReleaseContainerError::MissingCanonicalMember { container } => write!(
            formatter,
            "{} is missing the exact third-party notice member; rebuild that container in this transaction",
            container.label()
        ),
        ReleaseContainerError::DuplicateCanonicalMember { container } => write!(
            formatter,
            "{} contains the third-party notice more than once; rebuild it with exactly one notice member",
            container.label()
        ),
        ReleaseContainerError::EmptyCanonicalMember { container } => write!(
            formatter,
            "{} contains an empty third-party notice; rebuild that container in this transaction",
            container.label()
        ),
        ReleaseContainerError::CanonicalMemberSizeMismatch { container } => write!(
            formatter,
            "{} third-party notice size disagrees with its streamed bytes; rebuild that container in this transaction",
            container.label()
        ),
        ReleaseContainerError::CanonicalMemberReadFailed { container } => write!(
            formatter,
            "{} third-party notice could not be streamed and verified; rebuild that container in this transaction",
            container.label()
        ),
        _ => write!(formatter, "third-party notice verification failed: {cause}"),
    }
}

#[derive(Clone, Debug)]
struct TransactionPaths {
    cargo_target_relative: String,
    cargo_target: PathBuf,
    stage: PathBuf,
    output: PathBuf,
    notes: PathBuf,
    internals: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct AssetsRecord {
    #[serde(rename = "RelativeFileName")]
    relative_file_name: String,
    #[serde(rename = "Type")]
    asset_type: String,
}

pub fn finalize<R: CommandRunner + ?Sized, C: Clock + ?Sized>(
    runtime: FinalizeRuntime<'_>,
    request: &FinalizeRequest,
    runner: &R,
    clock: &C,
) -> Result<FinalizeResult, FinalizeError> {
    record_phase(runner, PHASE_1_REQUEST_SOURCE)?;
    let checkout = ContainedRoot::new(
        runtime.checkout_root,
        "release checkout",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::RequestInvalid)?;
    if request.selection_record.is_empty() || runtime.advisory_tree_sha256.len() != 64 {
        return Err(FinalizeError::RequestInvalid);
    }
    let selection = ReleaseToolSelection::parse(&request.selection_record)
        .map_err(|_| FinalizeError::SelectionInvalid)?;
    if selection.mode != request.sign_mode {
        return Err(FinalizeError::SelectionModeMismatch);
    }
    let safe_tools = selection
        .sanitized_projection(checkout.canonical_path())
        .map_err(|_| FinalizeError::SelectionInvalid)?;
    let version = version_gate::authoritative_version_with_runner(
        checkout.canonical_path(),
        &selection.tools.cargo.path,
        runner,
    )
    .map_err(|_| FinalizeError::VersionAuthority)?;
    let source_verifier =
        SourceBindingVerifier::new(checkout.canonical_path(), runtime.git_program, runner)
            .map_err(FinalizeError::SourceBinding)?;
    let source = source_verifier
        .verify(&request.expected_release_commit)
        .map_err(FinalizeError::SourceBinding)?;

    record_phase(runner, PHASE_2_CLEANUP)?;
    let catalog = ReleaseCleanupCatalog::for_version(checkout.canonical_path(), &version)
        .map_err(|_| FinalizeError::Cleanup)?;
    let plan = DeletionPlan::materialize(&catalog, &request.delta_base_fulls)
        .map_err(|_| FinalizeError::Cleanup)?;
    plan.execute().map_err(|_| FinalizeError::Cleanup)?;

    let transaction_result = run_mutating_transaction(
        &checkout,
        &runtime,
        request,
        &selection,
        safe_tools,
        &version,
        &source,
        &source_verifier,
        runner,
        clock,
    );
    if transaction_result.is_err()
        && cleanup_failed_transaction(
            checkout.canonical_path(),
            &version,
            &request.delta_base_fulls,
        )
        .is_err()
    {
        return Err(FinalizeError::FailureCleanup);
    }
    transaction_result
}

#[allow(clippy::too_many_arguments)]
fn run_mutating_transaction<R: CommandRunner + ?Sized, C: Clock + ?Sized>(
    checkout: &ContainedRoot,
    runtime: &FinalizeRuntime<'_>,
    request: &FinalizeRequest,
    selection: &ReleaseToolSelection,
    safe_tools: ManifestSafeToolProjection,
    version: &str,
    source: &SourceBinding,
    source_verifier: &SourceBindingVerifier<'_, R>,
    runner: &R,
    clock: &C,
) -> Result<FinalizeResult, FinalizeError> {
    record_phase(runner, PHASE_3_ADVISORY_PREFLIGHT)?;
    let paths = create_transaction_paths(checkout, version)?;
    let mirror = MirrorPacketInputs {
        locator: &runtime.mirror_locator,
        receipt_path: &runtime.freshness_receipt,
        public_key_path: &runtime.mirror_public_key,
        minisign_program: &runtime.minisign_program,
        expected_public_key_sha256: &runtime.mirror_public_key_sha256,
        expected_public_key_id: None,
    };
    let advisory = run_advisory_check(
        checkout.canonical_path(),
        version,
        runtime.git_program,
        runtime.advisory_tree_sha256,
        &selection.actions.cargo_deny_advisories,
        &mirror,
        runner,
        clock,
    )
    .map_err(FinalizeError::Advisory)?;
    materialize_release_notes(checkout, version, &paths.notes)?;
    let signing_child_env = if selection.mode == SelectionMode::Signed {
        let signing_child_env = selection
            .signing_child_env_overlay()
            .map_err(|_| FinalizeError::SelectionInvalid)?;
        let smctl = selection
            .tools
            .smctl
            .as_ref()
            .ok_or(FinalizeError::SelectionInvalid)?;
        run_action(
            selection
                .actions
                .signing_auth_preflight
                .as_ref()
                .ok_or(FinalizeError::SelectionInvalid)?,
            &BTreeMap::from([(
                "{smctl_path}",
                child_process_path_text(&smctl.path).ok_or(FinalizeError::SigningRuntime)?,
            )]),
            Some(&signing_child_env),
            "signing_auth_preflight",
            runner,
        )?;
        Some(signing_child_env)
    } else {
        None
    };

    record_phase(runner, PHASE_4_BUILD)?;
    run_action(
        &selection.actions.npm_ci,
        &BTreeMap::new(),
        None,
        "npm_ci",
        runner,
    )?;
    run_action(
        &selection.actions.npm_build,
        &BTreeMap::new(),
        None,
        "npm_build",
        runner,
    )?;
    let mut msvc_env = selection.msvc_env_overlay();
    msvc_env.insert(
        "CARGO_TARGET_DIR".to_owned(),
        child_process_path_text(&paths.cargo_target).ok_or(FinalizeError::TransactionDirectory)?,
    );
    run_action(
        &selection.actions.cargo_release_build,
        &BTreeMap::new(),
        Some(&msvc_env),
        "cargo_release_build",
        runner,
    )?;
    copy_from_checkout(
        checkout,
        &format!(
            "{}/release/solstone-windows-app.exe",
            paths.cargo_target_relative
        ),
        &paths.stage,
        STAGED_EXECUTABLE,
        FinalizeError::BuildArtifact,
    )?;
    let staged_executable =
        ContainedRoot::new(&paths.stage, "Velopack stage", UnixModePolicy::AllowExecute)
            .and_then(|stage| stage.read(STAGED_EXECUTABLE, "staged app executable"))
            .map_err(|_| FinalizeError::BuildArtifact)?;
    let reserve = crate::pe_stack::stack_reserve(&staged_executable);
    if reserve.is_none_or(|reserve| reserve < crate::pe_stack::MAIN_THREAD_STACK_RESERVE) {
        return Err(FinalizeError::MainThreadStack { reserve });
    }
    let notice_bytes = checkout
        .read(STAGED_NOTICE, "third-party notice")
        .map_err(|_| FinalizeError::ThirdPartyNotice)?;
    let expected_notice =
        nonempty_evidence(&notice_bytes).ok_or(FinalizeError::ThirdPartyNotice)?;
    write_new_synced(
        &paths.stage.join(STAGED_NOTICE),
        &notice_bytes,
        FinalizeError::ThirdPartyNotice,
    )?;
    let rust_notice_bytes = checkout
        .read(STAGED_RUST_NOTICES, "Rust dependency notices")
        .map_err(|_| FinalizeError::RustDependencyNotice)?;
    let expected_rust_notice =
        nonempty_evidence(&rust_notice_bytes).ok_or(FinalizeError::RustDependencyNotice)?;
    write_new_synced(
        &paths.stage.join(STAGED_RUST_NOTICES),
        &rust_notice_bytes,
        FinalizeError::RustDependencyNotice,
    )?;
    crate::rust_notices::check_repo(checkout.canonical_path())
        .map_err(|_| FinalizeError::RustDependencyNotice)?;

    record_phase(runner, PHASE_5_VELOPACK)?;
    let seed_digests = seed_delta_bases(checkout, &paths.output, &request.delta_base_fulls)?;
    let share_build = SelectedAction {
        program: selection.tools.powershell.path.clone(),
        argv: vec![
            "-NoProfile".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            "packaging/share-target/build.ps1".into(),
            "-Stage".into(),
            child_process_path_text(&paths.stage).ok_or(FinalizeError::TransactionDirectory)?,
            "-Version".into(),
            version.into(),
            "-SdkLib".into(),
            child_process_path_text(&selection.tools.windows_sdk.path)
                .ok_or(FinalizeError::SelectionInvalid)?,
        ],
    };
    run_action(
        &share_build,
        &BTreeMap::new(),
        None,
        "build_share_target",
        runner,
    )?;
    if selection.mode == SelectionMode::Signed {
        let package = child_process_path_text(&paths.stage.join("solstone-share-target.msix"))
            .ok_or(FinalizeError::TransactionDirectory)?;
        let file = BTreeMap::from([("{file}", package)]);
        run_action(
            selection
                .actions
                .internal_sign
                .as_ref()
                .ok_or(FinalizeError::SelectionInvalid)?,
            &file,
            signing_child_env.as_ref(),
            "sign_share_target_package",
            runner,
        )?;
        run_action(
            selection
                .actions
                .signtool_verify
                .as_ref()
                .ok_or(FinalizeError::SelectionInvalid)?,
            &file,
            signing_child_env.as_ref(),
            "verify_share_target_package",
            runner,
        )?;
    }
    let mut vpk_args = substitute_args(
        &selection.actions.vpk_pack,
        &BTreeMap::from([
            ("{version}", version.to_owned()),
            (
                "{stage_dir}",
                child_process_path_text(&paths.stage).ok_or(FinalizeError::TransactionDirectory)?,
            ),
            (
                "{output_dir}",
                child_process_path_text(&paths.output)
                    .ok_or(FinalizeError::TransactionDirectory)?,
            ),
            (
                "{release_notes}",
                child_process_path_text(&paths.notes).ok_or(FinalizeError::ReleaseNotes)?,
            ),
        ]),
    )?;
    let signing_policy = match selection.mode {
        SelectionMode::Unsigned => None,
        SelectionMode::Signed => {
            let policy_bytes = checkout
                .read(SIGNING_POLICY, "signing policy")
                .map_err(|_| FinalizeError::SigningVerification(SigningError::PolicyUnavailable))?;
            Some(SigningPolicy::parse(&policy_bytes).map_err(FinalizeError::SigningVerification)?)
        }
    };
    let signing_alias = match selection.mode {
        SelectionMode::Unsigned => None,
        SelectionMode::Signed => Some(
            runtime
                .signing_keypair_alias
                .filter(|value| safe_alias(value))
                .ok_or(FinalizeError::SigningRuntime)?,
        ),
    };
    if let (Some(policy), Some(alias)) = (signing_policy.as_ref(), signing_alias) {
        // With an internal signer, Velopack signs every file it signs (the setup
        // too) with Artifact Signing; the setup takes DigiCert after reconciliation.
        let template = if policy.internal.is_some() {
            artifact_sign_template(
                selection
                    .actions
                    .internal_sign
                    .as_ref()
                    .ok_or(FinalizeError::SelectionInvalid)?,
                checkout,
            )?
        } else {
            sign_template(
                selection
                    .actions
                    .smctl_sign
                    .as_ref()
                    .ok_or(FinalizeError::SelectionInvalid)?,
                alias,
            )?
        };
        vpk_args.push("--signTemplate".to_owned());
        vpk_args.push(template);
    }
    run_program(
        &selection.actions.vpk_pack,
        &vpk_args,
        signing_child_env.as_ref(),
        "vpk_pack",
        runner,
    )?;
    let has_delta = reconcile_vpk_output(version, &paths.output, &seed_digests)?;
    // Velopack's default-named setup becomes the versioned setup in reconciliation,
    // so the setup's own signatures are made on the final name, before any ledger
    // check: Velopack's Artifact signature off, DigiCert on as the primary, then
    // the nested Artifact signature after it.
    let names = BundleNames::for_version(version);
    if let (Some(policy), Some(alias)) = (signing_policy.as_ref(), signing_alias) {
        let setup = BTreeMap::from([(
            "{file}",
            child_process_path_text(&paths.output.join(names.setup()))
                .ok_or(FinalizeError::TransactionDirectory)?,
        )]);
        if policy.internal.is_some() {
            run_action(
                selection
                    .actions
                    .signature_remove
                    .as_ref()
                    .ok_or(FinalizeError::SelectionInvalid)?,
                &setup,
                signing_child_env.as_ref(),
                "signature_remove",
                runner,
            )?;
            let mut smctl_replacements = setup.clone();
            smctl_replacements.insert("{keypair_alias}", alias.to_owned());
            run_action(
                selection
                    .actions
                    .smctl_sign
                    .as_ref()
                    .ok_or(FinalizeError::SelectionInvalid)?,
                &smctl_replacements,
                signing_child_env.as_ref(),
                "smctl_sign",
                runner,
            )?;
        }
        if policy.nested.is_some() {
            run_action(
                selection
                    .actions
                    .nested_sign
                    .as_ref()
                    .ok_or(FinalizeError::SelectionInvalid)?,
                &setup,
                signing_child_env.as_ref(),
                "nested_sign",
                runner,
            )?;
        }
    }
    rust_release_manifest::validate_release_ledgers(&paths.output, version, has_delta)
        .map_err(|_| FinalizeError::LedgerReconciliation)?;

    record_phase(runner, PHASE_6_BASELINE_CANDIDATE)?;
    let signing_mode = match selection.mode {
        SelectionMode::Unsigned => {
            verify_release_signing(SigningVerificationRequest::Unsigned, runner)
                .map_err(FinalizeError::SigningVerification)?
                .signing_mode
        }
        SelectionMode::Signed => {
            let policy = signing_policy
                .as_ref()
                .ok_or(FinalizeError::SelectionInvalid)?;
            verify_release_signing(
                SigningVerificationRequest::Signed {
                    policy,
                    candidate_root: &paths.output,
                    setup_relative: names.setup(),
                    selected_signtool: &selection
                        .tools
                        .signtool
                        .as_ref()
                        .ok_or(FinalizeError::SelectionInvalid)?
                        .path,
                    action: selection
                        .actions
                        .signtool_verify
                        .as_ref()
                        .ok_or(FinalizeError::SelectionInvalid)?,
                },
                runner,
            )
            .map_err(FinalizeError::SigningVerification)?
            .signing_mode
        }
    };
    let output = ContainedRoot::new(
        &paths.output,
        "Velopack output",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::ExecutableRead(ExecutableReadSource::VelopackOutput))?;
    let nupkg_bytes = output
        .read(names.full_package(), "full nupkg")
        .map_err(|_| FinalizeError::ExecutableRead(ExecutableReadSource::FullNupkg))?;
    let portable_bytes = output
        .read(names.portable(), "portable ZIP")
        .map_err(|_| FinalizeError::ExecutableRead(ExecutableReadSource::PortableZip))?;
    let nupkg = ExecutableContainerReader::read_nupkg(&nupkg_bytes)
        .map_err(FinalizeError::ExecutableContainer)?;
    let portable = ExecutableContainerReader::read_portable(&portable_bytes)
        .map_err(FinalizeError::ExecutableContainer)?;
    let nupkg_notice = ContainerMemberReader::read_nupkg(&nupkg_bytes, NUPKG_NOTICE)
        .map_err(FinalizeError::NoticeContainer)?;
    let portable_notice = ContainerMemberReader::read_portable(&portable_bytes, PORTABLE_NOTICE)
        .map_err(FinalizeError::NoticeContainer)?;
    if nupkg_notice != expected_notice || portable_notice != expected_notice {
        return Err(FinalizeError::NoticeDivergence {
            expected: expected_notice,
            nupkg: nupkg_notice,
            portable: portable_notice,
        });
    }
    let nupkg_rust_notice = ContainerMemberReader::read_nupkg(&nupkg_bytes, NUPKG_RUST_NOTICES)
        .map_err(FinalizeError::NoticeContainer)?;
    let portable_rust_notice =
        ContainerMemberReader::read_portable(&portable_bytes, PORTABLE_RUST_NOTICES)
            .map_err(FinalizeError::NoticeContainer)?;
    if nupkg_rust_notice != expected_rust_notice || portable_rust_notice != expected_rust_notice {
        return Err(FinalizeError::RustNoticeDivergence {
            expected: expected_rust_notice,
            nupkg: nupkg_rust_notice,
            portable: portable_rust_notice,
        });
    }

    // The packaged equality authority is deliberately container-only. create_transaction_paths
    // creates and verifies a new, empty stage, the build uses a transaction-local CARGO_TARGET_DIR,
    // exactly one executable and the tracked third-party notice are copied into that stage, and the
    // selected vpk action packs only that directory. Those structural bindings make the pre-pack
    // executable transaction-bound without
    // requiring signed container bytes to equal it; vpk signs private copies and leaves the stage
    // unsigned.
    let pre_pack = ContainedRoot::new(&paths.stage, "Velopack stage", UnixModePolicy::AllowExecute)
        .ok()
        .and_then(|stage| stage.read(STAGED_EXECUTABLE, "staged app executable").ok())
        .and_then(|bytes| nonempty_evidence(&bytes));
    let packaged_executable = compare_executable_baseline(&nupkg, &portable).ok_or_else(|| {
        FinalizeError::ExecutableDivergence {
            nupkg: nupkg.clone(),
            portable: portable.clone(),
            pre_pack,
        }
    })?;
    let stage = ContainedRoot::new(&paths.stage, "Velopack stage", UnixModePolicy::AllowExecute)
        .map_err(|_| FinalizeError::TransactionDirectory)?;
    for member in [
        "solstone-share-target.msix",
        "solstone-share-registration.ps1",
    ] {
        let expected = stage
            .read(member, "share target")
            .ok()
            .and_then(|bytes| nonempty_evidence(&bytes))
            .ok_or(FinalizeError::ShareTargetPayload(member))?;
        let full = ContainerMemberReader::read_nupkg(&nupkg_bytes, &format!("lib/app/{member}"))
            .map_err(|_| FinalizeError::ShareTargetPayload(member))?;
        let portable =
            ContainerMemberReader::read_portable(&portable_bytes, &format!("current/{member}"))
                .map_err(|_| FinalizeError::ShareTargetPayload(member))?;
        if full != expected || portable != expected {
            return Err(FinalizeError::ShareTargetPayload(member));
        }
    }
    if let Some(policy) = signing_policy
        .as_ref()
        .filter(|policy| policy.internal.is_some())
    {
        verify_signed_internals(
            policy,
            &paths.internals,
            &nupkg_bytes,
            &portable_bytes,
            selection,
            runner,
        )?;
    }

    let candidate = create_candidate_temp(checkout.canonical_path(), version)
        .map_err(|_| FinalizeError::CandidateAssembly)?;
    let artifact_names = names.artifact_names(has_delta);
    copy_candidate_artifacts(&output, &candidate.path(), &artifact_names)?;

    record_phase(runner, PHASE_7_EVIDENCE)?;
    let facts = rust_release_manifest::gather_checkout_facts_from_binding(
        checkout.canonical_path(),
        version,
        source,
    )
    .map_err(|_| FinalizeError::EvidenceConstruction)?;
    let artifacts = hash_candidate_artifacts(&candidate.path(), &artifact_names)?;
    let evidence = ReleaseEvidence {
        schema_version: 1,
        product: PRODUCT.to_owned(),
        version: version.to_owned(),
        source_commit: source.commit.clone(),
        source_dirty: false,
        cargo_lock_sha256: source.cargo_lock_sha256.clone(),
        rust: RustEvidence {
            rustc_verbose: safe_tools.rustc_verbose,
            cargo_version: safe_tools.cargo_version,
        },
        target: TargetEvidence::Compiled {
            triple: TARGET_TRIPLE.to_owned(),
            profile: TARGET_PROFILE.to_owned(),
            features: TARGET_FEATURES
                .iter()
                .map(|feature| (*feature).to_owned())
                .collect(),
        },
        native_tools: safe_tools.native_tools,
        dependency_policy: DependencyPolicy {
            cargo_deny_version: safe_tools.cargo_deny_version,
            deterministic_gate: "pass".to_owned(),
            advisory_checked_at: advisory.checked_at.clone(),
        },
        active_exceptions: facts.active_exceptions.clone(),
        artifacts,
    };
    let manifest_bytes = rust_release_manifest::render_release_evidence(&evidence)
        .map_err(|_| FinalizeError::EvidenceConstruction)?;
    write_new_synced(
        &candidate.path().join(companion_basename()),
        &manifest_bytes,
        FinalizeError::EvidenceConstruction,
    )?;
    rust_release_manifest::validate_release_dir_with_facts(&candidate.path(), &facts)
        .map_err(|_| FinalizeError::ManifestValidation)?;
    let manifest_sha256 = sha256_hex(&manifest_bytes);
    let candidate_relative =
        candidate_relative_path(version).map_err(|_| FinalizeError::EvidenceConstruction)?;
    let receipt = finalization_receipt(
        version,
        source,
        &manifest_sha256,
        u64::try_from(artifact_names.len() + 1).map_err(|_| FinalizeError::EvidenceConstruction)?,
        &request.selection_record,
        signing_mode,
        &advisory,
        packaged_executable,
    );
    let staged_receipt = stage_finalization_receipt(checkout.canonical_path(), &receipt)
        .map_err(|_| FinalizeError::ReceiptStaging)?;
    source_verifier
        .reverify(source)
        .map_err(FinalizeError::SourceReverification)?;
    validate_candidate_unchanged(&candidate.path(), &facts, &manifest_bytes, &manifest_sha256)?;

    record_phase(runner, PHASE_8_PROMOTION)?;
    validate_candidate_unchanged(&candidate.path(), &facts, &manifest_bytes, &manifest_sha256)?;
    candidate
        .promote()
        .map_err(|_| FinalizeError::CandidatePromotion)?;
    let receipt_relative = staged_receipt
        .promote()
        .map_err(|_| FinalizeError::ReceiptPromotion)?;
    Ok(FinalizeResult {
        version: version.to_owned(),
        candidate_relative_path: candidate_relative,
        receipt_relative_path: receipt_relative,
        manifest_sha256,
        signing_mode: signing_mode.to_owned(),
    })
}

fn validate_candidate_unchanged(
    candidate: &Path,
    facts: &rust_release_manifest::CheckoutFacts,
    manifest_bytes: &[u8],
    manifest_sha256: &str,
) -> Result<(), FinalizeError> {
    rust_release_manifest::validate_release_dir_with_facts(candidate, facts)
        .map_err(|_| FinalizeError::ManifestValidation)?;
    let candidate_root = ContainedRoot::new(
        candidate,
        "candidate staging directory",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::ManifestValidation)?;
    let final_manifest_bytes = candidate_root
        .read(&companion_basename(), "companion manifest")
        .map_err(|_| FinalizeError::ManifestValidation)?;
    if final_manifest_bytes != manifest_bytes
        || sha256_hex(&final_manifest_bytes) != manifest_sha256
    {
        return Err(FinalizeError::ManifestValidation);
    }
    Ok(())
}

fn record_phase<R: CommandRunner + ?Sized>(
    runner: &R,
    phase: &'static str,
) -> Result<(), FinalizeError> {
    runner
        .record_phase(phase)
        .map_err(|_| FinalizeError::PhaseTransition)
}

fn create_transaction_paths(
    checkout: &ContainedRoot,
    version: &str,
) -> Result<TransactionPaths, FinalizeError> {
    let root_relative = format!("target/release-finalizer/{version}");
    if fs::symlink_metadata(checkout.canonical_path().join(&root_relative)).is_ok() {
        return Err(FinalizeError::TransactionDirectory);
    }
    create_contained_directory(checkout.path(), checkout.canonical_path(), &root_relative)
        .map_err(|_| FinalizeError::TransactionDirectory)?;
    let stage_relative = format!("{root_relative}/vpk-stage");
    let output_relative = format!("{root_relative}/vpk-output");
    let cargo_target_relative = format!("{root_relative}/cargo-target");
    let internals_relative = format!("{root_relative}/signed-internals");
    for relative in [
        &stage_relative,
        &output_relative,
        &cargo_target_relative,
        &internals_relative,
    ] {
        create_contained_directory(checkout.path(), checkout.canonical_path(), relative)
            .map_err(|_| FinalizeError::TransactionDirectory)?;
        let inventory = artifact_fs::walk_directory(
            &checkout.canonical_path().join(relative),
            "new release transaction directory",
            UnixModePolicy::AllowExecute,
        )
        .map_err(|_| FinalizeError::TransactionDirectory)?;
        if !inventory.files.is_empty() || !inventory.directories.is_empty() {
            return Err(FinalizeError::TransactionDirectory);
        }
    }
    let notes_relative = format!("{root_relative}/release-notes.md");
    Ok(TransactionPaths {
        cargo_target: checkout.canonical_path().join(&cargo_target_relative),
        cargo_target_relative,
        stage: checkout.canonical_path().join(&stage_relative),
        output: checkout.canonical_path().join(&output_relative),
        notes: checkout.canonical_path().join(&notes_relative),
        internals: checkout.canonical_path().join(&internals_relative),
    })
}

fn materialize_release_notes(
    checkout: &ContainedRoot,
    version: &str,
    destination: &Path,
) -> Result<(), FinalizeError> {
    let bytes = checkout
        .read("CHANGELOG.md", "CHANGELOG.md")
        .map_err(|_| FinalizeError::ReleaseNotes)?;
    let source = std::str::from_utf8(&bytes).map_err(|_| FinalizeError::ReleaseNotes)?;
    let header = format!("## [{version}]");
    let mut lines = source.lines();
    let mut found = false;
    let mut body = Vec::new();
    for line in lines.by_ref() {
        if line.starts_with(&header)
            && line
                .strip_prefix(&header)
                .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with(" - "))
        {
            found = true;
            break;
        }
    }
    if found {
        for line in lines {
            if line.starts_with("## [") {
                break;
            }
            body.push(line);
        }
    }
    while body.first().is_some_and(|line| line.trim().is_empty()) {
        body.remove(0);
    }
    while body.last().is_some_and(|line| line.trim().is_empty()) {
        body.pop();
    }
    if !found || body.is_empty() {
        return Err(FinalizeError::ReleaseNotes);
    }
    write_new_synced(
        destination,
        body.join("\n").as_bytes(),
        FinalizeError::ReleaseNotes,
    )
}

fn run_action<R: CommandRunner + ?Sized>(
    action: &SelectedAction,
    replacements: &BTreeMap<&str, String>,
    env: Option<&BTreeMap<String, String>>,
    name: &'static str,
    runner: &R,
) -> Result<(), FinalizeError> {
    let args = substitute_args(action, replacements)?;
    run_program(action, &args, env, name, runner)
}

fn run_program<R: CommandRunner + ?Sized>(
    action: &SelectedAction,
    args: &[String],
    env: Option<&BTreeMap<String, String>>,
    name: &'static str,
    runner: &R,
) -> Result<(), FinalizeError> {
    let output = runner
        .run(&action.program, args, None, env)
        .map_err(|_| action_failed(name, None))?;
    if output.status != 0 {
        let mut report = Vec::new();
        let error = failed_action(name, &output, &mut report);
        eprint!("{}", String::from_utf8_lossy(&report));
        return Err(error);
    }
    Ok(())
}

/// A failed action's whole output goes to `sink` before the transaction's
/// cleanup removes its work directory, so the release's log keeps what the
/// one-line diagnostic truncates (a signer's own error sits ahead of its
/// wrapper's in the output Velopack reports).
fn failed_action(
    action: &'static str,
    output: &CommandOutput,
    sink: &mut dyn Write,
) -> FinalizeError {
    let _ = write!(
        sink,
        "--- {action} exited {}: full stdout ---\n{}\n--- {action}: full stderr ---\n{}\n--- end of {action} output ---\n",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    action_failed(action, Some(output))
}

fn action_failed(action: &'static str, output: Option<&CommandOutput>) -> FinalizeError {
    let (output_tail, output_truncated) = output
        .map(action_output_tail)
        .unwrap_or_else(|| (String::new(), false));
    FinalizeError::ActionFailed {
        action,
        output_tail,
        output_truncated,
    }
}

fn action_output_tail(output: &CommandOutput) -> (String, bool) {
    let stderr = normalize_child_output(&output.stderr);
    let normalized = if stderr.is_empty() {
        normalize_child_output(&output.stdout)
    } else {
        stderr
    };
    if normalized.len() <= ACTION_OUTPUT_TAIL_BYTES {
        return (normalized, false);
    }

    let mut start = normalized.len() - ACTION_OUTPUT_TAIL_BYTES;
    while !normalized.is_char_boundary(start) {
        start += 1;
    }
    (normalized[start..].to_owned(), true)
}

fn normalize_child_output(bytes: &[u8]) -> String {
    let mut normalized = String::new();
    let mut separating = true;
    for character in String::from_utf8_lossy(bytes).chars() {
        if character.is_whitespace() || character.is_control() {
            if !separating {
                normalized.push(' ');
                separating = true;
            }
        } else {
            normalized.push(character);
            separating = false;
        }
    }
    if separating {
        normalized.pop();
    }
    normalized
}

fn substitute_args(
    action: &SelectedAction,
    replacements: &BTreeMap<&str, String>,
) -> Result<Vec<String>, FinalizeError> {
    action
        .argv
        .iter()
        .map(|arg| {
            if let Some(value) = replacements.get(arg.as_str()) {
                Ok(value.clone())
            } else if arg.contains('{') || arg.contains('}') {
                Err(FinalizeError::SelectionInvalid)
            } else {
                Ok(arg.clone())
            }
        })
        .collect()
}

fn sign_template(action: &SelectedAction, alias: &str) -> Result<String, FinalizeError> {
    if action.argv.iter().map(String::as_str).ne([
        "sign",
        "--keypair-alias",
        "{keypair_alias}",
        "--input",
        "{file}",
    ]) {
        return Err(FinalizeError::SelectionInvalid);
    }
    let program = child_process_path_text(&action.program).ok_or(FinalizeError::SigningRuntime)?;
    Ok(format!(
        "\"{program}\" sign --keypair-alias {alias} --input {{{{file}}}}"
    ))
}

/// Velopack's `--signTemplate` for the Artifact signer in replace mode, built
/// from the validated `internal_sign` action. Velopack runs it through
/// `cmd.exe /S /C` in its own working directory and substitutes a quoted path
/// for `{{file}}`, so the program and the checkout's script are absolute and
/// quoted.
fn artifact_sign_template(
    action: &SelectedAction,
    checkout: &ContainedRoot,
) -> Result<String, FinalizeError> {
    if action
        .argv
        .iter()
        .map(String::as_str)
        .ne(artifact_sign_argv("replace"))
    {
        return Err(FinalizeError::SelectionInvalid);
    }
    let program = child_process_path_text(&action.program).ok_or(FinalizeError::SigningRuntime)?;
    let script = ARTIFACT_SIGN_SCRIPT
        .split('/')
        .fold(checkout.canonical_path().to_path_buf(), |path, part| {
            path.join(part)
        });
    let script = child_process_path_text(&script).ok_or(FinalizeError::SigningRuntime)?;
    let mut template = format!("\"{program}\"");
    for arg in &action.argv {
        template.push(' ');
        match arg.as_str() {
            ARTIFACT_SIGN_SCRIPT => template.push_str(&format!("\"{script}\"")),
            "{file}" => template.push_str("{{file}}"),
            other => template.push_str(other),
        }
    }
    Ok(template)
}

/// Extracts every executable Velopack signs from both packages into the
/// transaction's own directory and verifies each carries Artifact Signing alone.
fn verify_signed_internals<R: CommandRunner + ?Sized>(
    policy: &SigningPolicy,
    root: &Path,
    nupkg_bytes: &[u8],
    portable_bytes: &[u8],
    selection: &ReleaseToolSelection,
    runner: &R,
) -> Result<(), FinalizeError> {
    let signtool = &selection
        .tools
        .signtool
        .as_ref()
        .ok_or(FinalizeError::SelectionInvalid)?
        .path;
    let action = selection
        .actions
        .signtool_verify
        .as_ref()
        .ok_or(FinalizeError::SelectionInvalid)?;
    for (container, archive, expected, prefix) in [
        (
            ContainerKind::Nupkg,
            nupkg_bytes,
            NUPKG_SIGNED_INTERNALS,
            "nupkg",
        ),
        (
            ContainerKind::Portable,
            portable_bytes,
            PORTABLE_SIGNED_INTERNALS,
            "portable",
        ),
    ] {
        let found: BTreeSet<String> = pe_member_names(archive, container)
            .map_err(FinalizeError::ExecutableContainer)?
            .into_iter()
            .collect();
        if found != expected.iter().map(|member| (*member).to_owned()).collect() {
            return Err(FinalizeError::SignedInternalsInventory { container });
        }
        for member in expected {
            let bytes = match container {
                ContainerKind::Nupkg => ContainerMemberReader::extract_nupkg(archive, member),
                ContainerKind::Portable => ContainerMemberReader::extract_portable(archive, member),
            }
            .map_err(FinalizeError::ExecutableContainer)?;
            let basename = member.rsplit('/').next().unwrap_or(member);
            let relative = format!("{prefix}-{basename}");
            write_new_synced(
                &root.join(&relative),
                &bytes,
                FinalizeError::TransactionDirectory,
            )?;
            verify_internal_signature(policy, root, &relative, signtool, action, runner).map_err(
                |cause| FinalizeError::InternalSigning {
                    member: format!("{} {member}", container.label()),
                    cause,
                },
            )?;
        }
    }
    Ok(())
}

fn safe_alias(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn copy_from_checkout(
    checkout: &ContainedRoot,
    source_relative: &str,
    destination_root: &Path,
    destination_name: &str,
    error: FinalizeError,
) -> Result<(), FinalizeError> {
    let bytes = checkout
        .read(source_relative, "release build executable")
        .map_err(|_| error.clone())?;
    if bytes.is_empty() {
        return Err(error);
    }
    write_new_synced(&destination_root.join(destination_name), &bytes, error)
}

fn seed_delta_bases(
    checkout: &ContainedRoot,
    output: &Path,
    basenames: &[String],
) -> Result<BTreeMap<String, String>, FinalizeError> {
    let mut digests = BTreeMap::new();
    for basename in basenames {
        let relative = format!("Releases/{basename}");
        let bytes = checkout
            .read(&relative, "delta-base full package")
            .map_err(|_| FinalizeError::DeltaSeed)?;
        write_new_synced(&output.join(basename), &bytes, FinalizeError::DeltaSeed)?;
        digests.insert(basename.clone(), sha256_hex(&bytes));
    }
    Ok(digests)
}

fn reconcile_vpk_output(
    version: &str,
    output_path: &Path,
    seed_digests: &BTreeMap<String, String>,
) -> Result<bool, FinalizeError> {
    let names = BundleNames::for_version(version);
    let output = ContainedRoot::new(output_path, "Velopack output", UnixModePolicy::AllowExecute)
        .map_err(|_| FinalizeError::VelopackInventory)?;
    let inventory = artifact_fs::walk_directory(
        output.path(),
        "Velopack output",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::VelopackInventory)?;
    if !inventory.directories.is_empty() {
        return Err(FinalizeError::VelopackInventory);
    }
    let has_delta = inventory.files.contains(names.delta_package());
    let mut expected = names.artifact_names(has_delta);
    expected.remove(names.setup());
    expected.insert(BundleNames::velopack_setup_exe().to_owned());
    expected.extend(seed_digests.keys().cloned());
    if inventory.files != expected {
        return Err(FinalizeError::VelopackInventory);
    }
    for (basename, expected_digest) in seed_digests {
        let bytes = output
            .read(basename, "delta-base full package")
            .map_err(|_| FinalizeError::DeltaSeedChanged)?;
        if sha256_hex(&bytes) != *expected_digest {
            return Err(FinalizeError::DeltaSeedChanged);
        }
    }
    fs::rename(
        output
            .canonical_path()
            .join(BundleNames::velopack_setup_exe()),
        output.canonical_path().join(names.setup()),
    )
    .map_err(|_| FinalizeError::VelopackInventory)?;
    rewrite_assets_installer(&output, names.assets(), names.setup())?;

    let final_inventory = artifact_fs::walk_directory(
        output.path(),
        "reconciled Velopack output",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::VelopackInventory)?;
    let mut final_expected = names.artifact_names(has_delta);
    final_expected.extend(seed_digests.keys().cloned());
    if !final_inventory.directories.is_empty() || final_inventory.files != final_expected {
        return Err(FinalizeError::VelopackInventory);
    }
    Ok(has_delta)
}

fn rewrite_assets_installer(
    output: &ContainedRoot,
    assets_name: &str,
    setup_name: &str,
) -> Result<(), FinalizeError> {
    let bytes = output
        .read(assets_name, "assets.win.json")
        .map_err(|_| FinalizeError::AssetsReconciliation)?;
    let mut records: Vec<AssetsRecord> =
        serde_json::from_slice(&bytes).map_err(|_| FinalizeError::AssetsReconciliation)?;
    let installers: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.asset_type == "Installer")
        .map(|(index, _)| index)
        .collect();
    let [installer_index] = installers.as_slice() else {
        return Err(FinalizeError::AssetsReconciliation);
    };
    let installer = &mut records[*installer_index];
    if installer.relative_file_name != BundleNames::velopack_setup_exe() {
        return Err(FinalizeError::AssetsReconciliation);
    }
    installer.relative_file_name = setup_name.to_owned();
    let rendered = serde_json::to_vec(&records).map_err(|_| FinalizeError::AssetsReconciliation)?;
    let mut file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(output.canonical_path().join(assets_name))
        .map_err(|_| FinalizeError::AssetsReconciliation)?;
    file.write_all(&rendered)
        .and_then(|()| file.sync_all())
        .map_err(|_| FinalizeError::AssetsReconciliation)
}

fn nonempty_evidence(bytes: &[u8]) -> Option<PackagedExecutableEvidence> {
    let count = u64::try_from(bytes.len()).ok()?;
    if count == 0 {
        return None;
    }
    Some(PackagedExecutableEvidence {
        sha256: sha256_hex(bytes),
        bytes: count,
    })
}

fn copy_candidate_artifacts(
    output: &ContainedRoot,
    candidate: &Path,
    names: &BTreeSet<String>,
) -> Result<(), FinalizeError> {
    for name in names {
        let bytes = output
            .read(name, name)
            .map_err(|_| FinalizeError::CandidateAssembly)?;
        write_new_synced(
            &candidate.join(name),
            &bytes,
            FinalizeError::CandidateAssembly,
        )?;
    }
    Ok(())
}

fn hash_candidate_artifacts(
    candidate: &Path,
    names: &BTreeSet<String>,
) -> Result<Vec<ArtifactEvidence>, FinalizeError> {
    let root = ContainedRoot::new(
        candidate,
        "candidate staging directory",
        UnixModePolicy::AllowExecute,
    )
    .map_err(|_| FinalizeError::EvidenceConstruction)?;
    names
        .iter()
        .map(|name| {
            let bytes = root
                .read(name, name)
                .map_err(|_| FinalizeError::EvidenceConstruction)?;
            Ok(ArtifactEvidence {
                path: name.clone(),
                sha256: sha256_hex(&bytes),
                bytes: u64::try_from(bytes.len())
                    .map_err(|_| FinalizeError::EvidenceConstruction)?,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn finalization_receipt(
    version: &str,
    source: &SourceBinding,
    manifest_sha256: &str,
    file_count: u64,
    selection_record: &[u8],
    signing_mode: &str,
    advisory: &AdvisoryProvenance,
    packaged_executable: PackagedExecutableEvidence,
) -> FinalizationReceipt {
    FinalizationReceipt {
        schema: FINALIZATION_RECEIPT_SCHEMA_V2.to_owned(),
        product: PRODUCT.to_owned(),
        version: version.to_owned(),
        target: TARGET_TRIPLE.to_owned(),
        source_commit: source.commit.clone(),
        cargo_lock_sha256: source.cargo_lock_sha256.clone(),
        ui_package_lock_sha256: source.ui_package_lock_sha256.clone(),
        companion_manifest: CompanionManifestReceipt {
            filename: companion_basename(),
            sha256: manifest_sha256.to_owned(),
        },
        candidate: CandidateReceipt {
            relative_path: candidate_relative_path(version)
                .expect("finalizer version was already validated by cargo metadata"),
            file_count,
        },
        packaged_executable,
        selection_record_sha256: sha256_hex(selection_record),
        signing_mode: signing_mode.to_owned(),
        advisory_database: AdvisoryDatabaseReceipt {
            source_id: advisory.source_id.clone(),
            commit: advisory.commit.clone(),
            tree_sha256: advisory.tree_sha256.clone(),
            acquired_at: advisory.acquired_at.clone(),
        },
        advisory_checked_at: advisory.checked_at.clone(),
    }
}

fn write_new_synced(path: &Path, bytes: &[u8], error: FinalizeError) -> Result<(), FinalizeError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| error.clone())?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| error)
}

fn cleanup_failed_transaction(
    checkout_root: &Path,
    version: &str,
    delta_base_fulls: &[String],
) -> Result<(), FinalizeError> {
    let catalog = ReleaseCleanupCatalog::for_version(checkout_root, version)
        .map_err(|_| FinalizeError::FailureCleanup)?;
    DeletionPlan::materialize(&catalog, delta_base_fulls)
        .and_then(DeletionPlan::execute)
        .map_err(|_| FinalizeError::FailureCleanup)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_failure_prefers_stderr_and_normalizes_one_operator_line() {
        let output = CommandOutput {
            status: 1,
            stdout: b"stdout fallback".to_vec(),
            stderr: b"\n child\tfailed\r\nwith\0details \xff ".to_vec(),
        };

        assert_eq!(
            action_output_tail(&output),
            ("child failed with details \u{fffd}".to_owned(), false)
        );
    }

    #[test]
    fn action_failure_uses_stdout_fallback_and_keeps_a_bounded_utf8_tail() {
        let expected_suffix = "x".repeat(ACTION_OUTPUT_TAIL_BYTES - 1);
        let output = CommandOutput {
            status: 1,
            stdout: format!("discarded\u{e9}{expected_suffix}").into_bytes(),
            stderr: b" \r\n\t".to_vec(),
        };
        let normalized = normalize_child_output(&output.stdout);
        let nominal_start = normalized.len() - ACTION_OUTPUT_TAIL_BYTES;
        assert!(!normalized.is_char_boundary(nominal_start));

        let (tail, truncated) = action_output_tail(&output);
        assert!(truncated);
        assert!(tail.len() <= ACTION_OUTPUT_TAIL_BYTES);
        assert_eq!(tail, expected_suffix);

        let diagnostic = action_failed("npm_ci", Some(&output)).to_string();
        assert!(diagnostic.contains("child output tail (truncated to 512 bytes):"));
        assert!(diagnostic.contains(&tail));
    }

    #[test]
    fn a_failed_action_reports_its_whole_output_beyond_the_tail() {
        let stdout = format!("signer said: {}", "o".repeat(ACTION_OUTPUT_TAIL_BYTES * 2));
        let stderr = format!(
            "{}then the wrapper threw",
            "e".repeat(ACTION_OUTPUT_TAIL_BYTES * 2)
        );
        let output = CommandOutput {
            status: 1,
            stdout: stdout.clone().into_bytes(),
            stderr: stderr.clone().into_bytes(),
        };
        let mut sink = Vec::new();

        let error = failed_action("vpk_pack", &output, &mut sink);

        let report = String::from_utf8(sink).unwrap();
        assert!(report.contains("vpk_pack exited 1"));
        assert!(report.contains(&stdout));
        assert!(report.contains(&stderr));
        assert_eq!(error, action_failed("vpk_pack", Some(&output)));
    }

    #[test]
    fn action_failure_without_output_says_so_explicitly() {
        assert_eq!(
            action_failed("cargo_release_build", None).to_string(),
            "selected release action cargo_release_build failed without child output; repair that selected tool or its inputs and restart the whole transaction"
        );
    }
}
