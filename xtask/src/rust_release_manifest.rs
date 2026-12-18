// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Offline Rust release-manifest validation, classification, and rendering.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use jsonschema::{PatternOptions, Validator};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::artifact_fs::{self, ArtifactFsError, UnixModePolicy};
use crate::release_exec::CommandRunner;
use crate::release_receipt::{
    bind_finalization_receipt, candidate_relative_path, render_finalization_receipt,
    CandidateBinding, FinalizationReceipt, FINALIZATION_RECEIPT_FILENAME,
};
use crate::release_source_binding::SourceBinding;
use crate::version_gate;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedSchemaImport {
    pub schema_id: &'static str,
    pub sha256: &'static str,
    pub dialect: &'static str,
    pub schema_version: u64,
    pub schema_path: &'static str,
    pub vendor_root: &'static str,
}

pub const RUST_RELEASE_MANIFEST_V1_IMPORT: SharedSchemaImport = SharedSchemaImport {
    schema_id: "https://solpbc.org/schemas/rust-release-manifest/v1.json",
    sha256: "45e12a73062eededbe4d47b1101425eeca7be03f55dbc75ce087f477ae3a8a72",
    dialect: "https://json-schema.org/draft/2020-12/schema",
    schema_version: 1,
    schema_path: "v1.json",
    vendor_root: "schemas/rust-release-manifest",
};
pub const PRODUCT: &str = "solstone-windows";
pub const TARGET_TRIPLE: &str = "x86_64-pc-windows-msvc";
pub const TARGET_PROFILE: &str = "release";
pub const TARGET_FEATURES: &[&str] = &["custom-protocol"];
const KEYED_FEATURES: &[&str] = &["custom-protocol", "spl2"];

pub fn release_features() -> &'static [&'static str] {
    if std::env::var_os("SOLSTONE_SPL2").as_deref() == Some(std::ffi::OsStr::new("1")) {
        KEYED_FEATURES
    } else {
        TARGET_FEATURES
    }
}
pub const MANIFEST_DISCLAIMER: &str =
    "MANIFEST mode verifies named sibling bytes; this is not a complete/publishable-directory classification.";

const SCHEMA_BYTES: &[u8] = include_bytes!("../../schemas/rust-release-manifest/v1.json");
const SHARED_SCHEMA_IMPORT_CONTRACT_BYTES: &[u8] =
    include_bytes!("../../contracts/rust-release-manifest-import.json");
const RELEASE_TOOLCHAIN_PATH: &str = "packaging/release-toolchain.json";
const DENY_PATH: &str = "deny.toml";
const CARGO_LOCK_PATH: &str = "Cargo.lock";
const FIXTURE_ROOT: &str = "xtask/tests/fixtures/rust-release-manifest";

const UNSIGNED_TOOL_NAMES: &[&str] = &[
    "rustc",
    "cargo",
    "cargo-deny",
    "dotnet",
    "vpk",
    "node",
    "npm",
    "msvc-cl",
    "windows-sdk",
    "powershell",
];
const SIGNED_ADDITIONAL_TOOL_NAMES: &[&str] = &["smctl", "signtool"];
const UNSIGNED_NATIVE_KEYS: &[&str] = &[
    "dotnet",
    "msvc-cl",
    "node",
    "npm",
    "powershell",
    "signing_mode",
    "vpk",
    "windows-sdk",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundleNames {
    companion: String,
    assets: &'static str,
    releases: &'static str,
    release_feed: &'static str,
    full: String,
    delta: String,
    setup: String,
    portable: &'static str,
}

impl BundleNames {
    pub fn for_version(version: &str) -> Self {
        Self {
            companion: companion_basename(),
            assets: "assets.win.json",
            releases: "RELEASES",
            release_feed: "releases.win.json",
            full: format!("Solstone-{version}-full.nupkg"),
            delta: format!("Solstone-{version}-delta.nupkg"),
            setup: version_gate::setup_exe_name(version),
            portable: "Solstone-win-Portable.zip",
        }
    }

    pub fn artifact_names(&self, has_delta: bool) -> BTreeSet<String> {
        let mut names = BTreeSet::from([
            self.assets.to_owned(),
            self.releases.to_owned(),
            self.release_feed.to_owned(),
            self.full.clone(),
            self.setup.clone(),
            self.portable.to_owned(),
        ]);
        if has_delta {
            names.insert(self.delta.clone());
        }
        names
    }

    pub fn full_package(&self) -> &str {
        &self.full
    }

    pub fn delta_package(&self) -> &str {
        &self.delta
    }

    pub fn assets(&self) -> &'static str {
        self.assets
    }

    pub fn releases(&self) -> &'static str {
        self.releases
    }

    pub fn release_feed(&self) -> &'static str {
        self.release_feed
    }

    pub fn setup(&self) -> &str {
        &self.setup
    }

    pub fn portable(&self) -> &'static str {
        self.portable
    }

    pub fn velopack_setup_exe() -> &'static str {
        "Solstone-win-Setup.exe"
    }
}

pub fn companion_basename() -> String {
    format!("solstone-windows-{TARGET_TRIPLE}.rust-release-manifest.json")
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u64,
    pub product: String,
    pub version: String,
    pub source_commit: String,
    pub source_dirty: bool,
    pub cargo_lock_sha256: String,
    pub rust: RustEvidence,
    pub target: TargetEvidence,
    pub native_tools: BTreeMap<String, String>,
    pub dependency_policy: DependencyPolicy,
    pub active_exceptions: Vec<String>,
    pub artifacts: Vec<ArtifactEvidence>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RustEvidence {
    pub rustc_verbose: String,
    pub cargo_version: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(tag = "kind")]
pub enum TargetEvidence {
    #[serde(rename = "compiled")]
    Compiled {
        triple: String,
        profile: String,
        features: Vec<String>,
    },
    #[serde(rename = "source")]
    Source,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DependencyPolicy {
    pub cargo_deny_version: String,
    pub deterministic_gate: String,
    pub advisory_checked_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ArtifactEvidence {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Checkout-derived authority injected into semantic checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckoutFacts {
    pub product: String,
    pub version: String,
    pub source_commit: String,
    pub source_dirty: bool,
    pub cargo_lock_sha256: String,
    pub rustc_verbose: String,
    pub cargo_version: String,
    pub target_triple: String,
    pub target_profile: String,
    pub target_features: Vec<String>,
    pub cargo_deny_version: String,
    pub active_exceptions: Vec<String>,
    pub unsigned_native_tools: BTreeMap<String, String>,
    pub signed_native_tools: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseToolProjection {
    pub rustc_verbose: String,
    pub cargo_version: String,
    pub cargo_deny_version: String,
    pub unsigned_native_tools: BTreeMap<String, String>,
    pub signed_native_tools: BTreeMap<String, String>,
}

/// Explicit, normalized renderer input. Rendering has no ambient inputs.
#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct ReleaseEvidence {
    pub schema_version: u64,
    pub product: String,
    pub version: String,
    pub source_commit: String,
    pub source_dirty: bool,
    pub cargo_lock_sha256: String,
    pub rust: RustEvidence,
    pub target: TargetEvidence,
    pub native_tools: BTreeMap<String, String>,
    pub dependency_policy: DependencyPolicy,
    pub active_exceptions: Vec<String>,
    pub artifacts: Vec<ArtifactEvidence>,
}

impl From<Manifest> for ReleaseEvidence {
    fn from(manifest: Manifest) -> Self {
        Self {
            schema_version: manifest.schema_version,
            product: manifest.product,
            version: manifest.version,
            source_commit: manifest.source_commit,
            source_dirty: manifest.source_dirty,
            cargo_lock_sha256: manifest.cargo_lock_sha256,
            rust: manifest.rust,
            target: manifest.target,
            native_tools: manifest.native_tools,
            dependency_policy: manifest.dependency_policy,
            active_exceptions: manifest.active_exceptions,
            artifacts: manifest.artifacts,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClassificationMode {
    FixtureSelfCheck,
    SiblingBytesOnly,
    CompleteCurrentBundle,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClassifierReport {
    pub mode: ClassificationMode,
    pub artifact_count: usize,
    pub disclaimer: Option<&'static str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManifestError {
    Usage,
    SchemaImportMismatch {
        coordinate: &'static str,
    },
    FinalizationReceiptBinding {
        coordinate: &'static str,
    },
    SchemaCompile,
    SchemaViolation,
    ManifestJsonMalformed,
    ProductMismatch,
    VersionMismatch,
    SourceCommitMismatch,
    SourceDirty {
        commit: String,
    },
    CargoLockMismatch,
    RustcEvidenceMismatch,
    CargoVersionMismatch,
    TargetKindMismatch,
    TargetTripleMismatch,
    TargetProfileMismatch,
    TargetFeaturesMismatch,
    CargoDenyVersionMismatch,
    DeterministicGateMismatch,
    ActiveExceptionsMismatch,
    SigningModeInvalid,
    NativeToolsMismatch,
    ToolchainContractMalformed,
    ToolchainContractMismatch,
    DenyTomlMalformed,
    CheckoutFactUnavailable,
    Io {
        path: String,
    },
    UnsafePath {
        path: String,
        reason: artifact_fs::UnsafePathReason,
    },
    Traversal {
        path: String,
    },
    Backslash {
        path: String,
    },
    ControlChar {
        path: String,
    },
    CaseCollision {
        first: String,
        second: String,
    },
    NonRegularFile {
        path: String,
        kind: &'static str,
    },
    ReparsePoint {
        path: String,
    },
    UnsafeResolution {
        path: String,
    },
    InvalidSpecialMode {
        path: String,
        mode: u32,
    },
    ArtifactDuplicate,
    ArtifactInventoryMismatch,
    ArtifactMissing,
    ArtifactBytesMismatch,
    ArtifactSha256Mismatch,
    WrongManifestName,
    ExtraManifest,
    DirectoryNotFlat,
    MissingBundleEntry,
    UnknownBundleEntry,
    HistoricalArtifact,
    UnmanifestedRustOutput,
    LedgerJsonMalformed,
    LedgerRecordMalformed,
    LedgerPackageIdMismatch,
    LedgerPathUnsafe,
    LedgerDuplicate,
    LedgerConflict,
    LedgerVersionMalformed,
    LedgerVersionNewerThanCandidate,
    LedgerCurrentMismatch,
    ReleasesBomMissing,
    ReleasesMalformed,
    AssetsDefaultSetupForbidden,
    DeltaMismatch,
    EvidenceNotCanonical {
        field: &'static str,
    },
    EvidenceInvalid {
        field: &'static str,
    },
    RendererSerialization,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Usage => "select exactly one rust-release-manifest check mode",
            Self::SchemaImportMismatch { coordinate } => {
                return write!(f, "release-manifest shared schema import does not match its frozen {coordinate} coordinate; restore the vendored authority bytes and import contract");
            }
            Self::FinalizationReceiptBinding { coordinate } => {
                return write!(f, "release finalization receipt does not bind this candidate at {coordinate}; restore the receipt emitted with the finalized candidate");
            }
            Self::SchemaCompile => "embedded release-manifest schema failed to compile",
            Self::SchemaViolation => "candidate does not satisfy the release-manifest schema",
            Self::ManifestJsonMalformed => "candidate manifest is not valid JSON",
            Self::ProductMismatch => "manifest product does not match checkout authority",
            Self::VersionMismatch => "manifest version does not match checkout authority",
            Self::SourceCommitMismatch => {
                "manifest source commit does not match checkout authority"
            }
            Self::SourceDirty { commit } => {
                return write!(f, "checkout at commit {commit} has uncommitted source changes");
            }
            Self::CargoLockMismatch => "manifest lock digest does not match checkout authority",
            Self::RustcEvidenceMismatch => {
                "manifest rustc evidence does not match the canonical projection"
            }
            Self::CargoVersionMismatch => "manifest cargo version does not match the tool contract",
            Self::TargetKindMismatch => "manifest target kind does not match the compiled lane",
            Self::TargetTripleMismatch => "manifest target triple does not match the compiled lane",
            Self::TargetProfileMismatch => {
                "manifest target profile does not match the compiled lane"
            }
            Self::TargetFeaturesMismatch => {
                "manifest target features do not match the compiled lane"
            }
            Self::CargoDenyVersionMismatch => {
                "manifest cargo-deny version does not match the tool contract"
            }
            Self::DeterministicGateMismatch => "manifest deterministic gate is not pass",
            Self::ActiveExceptionsMismatch => {
                "manifest active exceptions do not match repository policy"
            }
            Self::SigningModeInvalid => "manifest signing mode is invalid",
            Self::NativeToolsMismatch => {
                "manifest native-tool evidence does not match the exact projection"
            }
            Self::ToolchainContractMalformed => "release-toolchain contract is malformed",
            Self::ToolchainContractMismatch => {
                "release-toolchain contract does not match its required shape"
            }
            Self::DenyTomlMalformed => "dependency policy document is malformed",
            Self::CheckoutFactUnavailable => "a checkout authority fact could not be established; ensure configured cargo and git are available and the checkout authority files are readable",
            Self::Io { .. } => "artifact I/O failed",
            Self::UnsafePath { .. } => "artifact path is unsafe",
            Self::Traversal { .. } => "artifact path contains traversal",
            Self::Backslash { .. } => "artifact path contains a backslash",
            Self::ControlChar { .. } => "artifact path contains a control character",
            Self::CaseCollision { .. } => "artifact paths collide under ASCII case folding",
            Self::NonRegularFile { .. } => "artifact is not a regular file",
            Self::ReparsePoint { .. } => "artifact is a reparse point or symbolic link",
            Self::UnsafeResolution { .. } => "artifact containment could not be established",
            Self::InvalidSpecialMode { .. } => "artifact has a forbidden special mode bit",
            Self::ArtifactDuplicate => "manifest contains a duplicate artifact path",
            Self::ArtifactInventoryMismatch => {
                "manifest artifact inventory is not the exact current set"
            }
            Self::ArtifactMissing => "a named artifact is missing",
            Self::ArtifactBytesMismatch => "artifact byte count does not match the manifest",
            Self::ArtifactSha256Mismatch => "artifact digest does not match the manifest",
            Self::WrongManifestName => "complete bundle uses the wrong companion manifest name",
            Self::ExtraManifest => "complete bundle contains an extra companion manifest",
            Self::DirectoryNotFlat => "complete bundle contains a subdirectory",
            Self::MissingBundleEntry => "complete bundle is missing a required file",
            Self::UnknownBundleEntry => "complete bundle contains an unknown file",
            Self::HistoricalArtifact => "complete bundle contains a historical artifact",
            Self::UnmanifestedRustOutput => "complete bundle contains unmanifested release output",
            Self::LedgerJsonMalformed => "release ledger JSON is malformed",
            Self::LedgerRecordMalformed => "release ledger contains a malformed record",
            Self::LedgerPackageIdMismatch => "release ledger package identifier is invalid",
            Self::LedgerPathUnsafe => "release ledger filename is unsafe",
            Self::LedgerDuplicate => "release ledger contains a duplicate version/type record",
            Self::LedgerConflict => "release ledger contains conflicting version/type records",
            Self::LedgerVersionMalformed => "release ledger contains a malformed semantic version",
            Self::LedgerVersionNewerThanCandidate => {
                "release ledger contains a version newer than the candidate"
            }
            Self::LedgerCurrentMismatch => {
                "current release ledger evidence does not match artifact bytes"
            }
            Self::ReleasesBomMissing => "RELEASES is missing its UTF-8 BOM",
            Self::ReleasesMalformed => "RELEASES does not match its exact row grammar",
            Self::AssetsDefaultSetupForbidden => {
                "assets ledger references the forbidden default setup name"
            }
            Self::DeltaMismatch => {
                "current delta presence is inconsistent across manifest and ledgers"
            }
            Self::EvidenceNotCanonical { field } => {
                return write!(f, "release evidence is not canonical: field `{field}`");
            }
            Self::EvidenceInvalid { field } => {
                return write!(f, "release evidence is invalid: field `{field}`");
            }
            Self::RendererSerialization => "release evidence could not be serialized",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ManifestError {}

impl From<ArtifactFsError> for ManifestError {
    fn from(error: ArtifactFsError) -> Self {
        match error {
            ArtifactFsError::Io { path, .. } => Self::Io { path },
            ArtifactFsError::UnsafePath { path, reason } => Self::UnsafePath { path, reason },
            ArtifactFsError::Traversal { path } => Self::Traversal { path },
            ArtifactFsError::Backslash { path } => Self::Backslash { path },
            ArtifactFsError::ControlChar { path } => Self::ControlChar { path },
            ArtifactFsError::CaseCollision { first, second } => {
                Self::CaseCollision { first, second }
            }
            ArtifactFsError::NonRegularFile { path, kind } => Self::NonRegularFile { path, kind },
            ArtifactFsError::ReparsePoint { path } => Self::ReparsePoint { path },
            ArtifactFsError::UnsafeResolution { path } => Self::UnsafeResolution { path },
            ArtifactFsError::InvalidFileMode { path, mode } => {
                Self::InvalidSpecialMode { path, mode }
            }
        }
    }
}

static COMPILED_SCHEMA: OnceLock<Result<Validator, ManifestError>> = OnceLock::new();

fn compiled_schema() -> Result<&'static Validator, ManifestError> {
    COMPILED_SCHEMA
        .get_or_init(compile_schema)
        .as_ref()
        .map_err(Clone::clone)
}

fn compile_schema() -> Result<Validator, ManifestError> {
    let contract = shared_schema_import()?;
    compile_schema_with_import(&contract)
}

fn shared_schema_import() -> Result<SharedSchemaImport, ManifestError> {
    parse_shared_schema_import_contract(SHARED_SCHEMA_IMPORT_CONTRACT_BYTES)
}

pub fn parse_shared_schema_import_contract(
    bytes: &[u8],
) -> Result<SharedSchemaImport, ManifestError> {
    let descriptor: Map<String, Value> =
        serde_json::from_slice(bytes).map_err(|_| ManifestError::SchemaImportMismatch {
            coordinate: "schema_id",
        })?;
    if descriptor.len() != 6 {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "schema_id",
        });
    }
    let expected = RUST_RELEASE_MANIFEST_V1_IMPORT;
    for (field, value, coordinate) in [
        ("schema_id", expected.schema_id, "schema_id"),
        ("schema_sha256", expected.sha256, "sha256"),
        ("schema_dialect", expected.dialect, "dialect"),
        ("schema_path", expected.schema_path, "schema_path"),
        ("vendored_root", expected.vendor_root, "vendor_root"),
    ] {
        if descriptor.get(field).and_then(Value::as_str) != Some(value) {
            return Err(ManifestError::SchemaImportMismatch { coordinate });
        }
    }
    if descriptor.get("schema_version").and_then(Value::as_u64) != Some(expected.schema_version) {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "schema_version",
        });
    }
    Ok(expected)
}

pub fn compile_schema_with_import(
    contract: &SharedSchemaImport,
) -> Result<Validator, ManifestError> {
    validate_schema_import_location(contract, Some(&RUST_RELEASE_MANIFEST_V1_IMPORT))?;
    let schema = verify_schema_import_bytes(SCHEMA_BYTES, contract)?;
    compile_schema_value(&schema)
}

pub(crate) fn compile_schema_value(schema: &Value) -> Result<Validator, ManifestError> {
    jsonschema::draft202012::options()
        .with_pattern_options(PatternOptions::fancy_regex())
        .should_validate_formats(true)
        .should_ignore_unknown_formats(false)
        .build(schema)
        .map_err(|_| ManifestError::SchemaCompile)
}

pub fn verify_schema_import(
    root: &Path,
    contract: &SharedSchemaImport,
) -> Result<(), ManifestError> {
    validate_schema_import_location(contract, None)?;
    let vendor_root = Path::new(contract.vendor_root);
    let vendor_root = root.join(vendor_root);
    if !vendor_root.is_dir() {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "vendor_root",
        });
    }
    let schema_path = Path::new(contract.schema_path);
    let bytes = fs::read(vendor_root.join(schema_path)).map_err(|_| {
        ManifestError::SchemaImportMismatch {
            coordinate: "schema_path",
        }
    })?;
    verify_schema_import_bytes(&bytes, contract)?;
    compiled_schema().map(|_| ())
}

fn validate_schema_import_location(
    contract: &SharedSchemaImport,
    embedded_contract: Option<&SharedSchemaImport>,
) -> Result<(), ManifestError> {
    let vendor_root = Path::new(contract.vendor_root);
    if !vendor_root.is_relative()
        || vendor_root
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
        || embedded_contract.is_some_and(|embedded| contract.vendor_root != embedded.vendor_root)
    {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "vendor_root",
        });
    }
    let schema_path = Path::new(contract.schema_path);
    if !schema_path.is_relative()
        || schema_path
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
        || embedded_contract.is_some_and(|embedded| contract.schema_path != embedded.schema_path)
    {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "schema_path",
        });
    }
    Ok(())
}

fn verify_schema_import_bytes(
    bytes: &[u8],
    contract: &SharedSchemaImport,
) -> Result<Value, ManifestError> {
    if sha256_hex(bytes) != contract.sha256 {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "sha256",
        });
    }
    let schema: Value =
        serde_json::from_slice(bytes).map_err(|_| ManifestError::SchemaImportMismatch {
            coordinate: "schema_id",
        })?;
    if schema.get("$id").and_then(Value::as_str) != Some(contract.schema_id) {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "schema_id",
        });
    }
    if schema.get("$schema").and_then(Value::as_str) != Some(contract.dialect) {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "dialect",
        });
    }
    if schema
        .pointer("/properties/schema_version/const")
        .and_then(Value::as_u64)
        != Some(contract.schema_version)
    {
        return Err(ManifestError::SchemaImportMismatch {
            coordinate: "schema_version",
        });
    }
    Ok(schema)
}

pub fn validate_manifest_bytes(bytes: &[u8]) -> Result<Manifest, ManifestError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| ManifestError::ManifestJsonMalformed)?;
    compiled_schema()?
        .validate(&value)
        .map_err(|_| ManifestError::SchemaViolation)?;
    serde_json::from_value(value).map_err(|_| ManifestError::SchemaViolation)
}

pub fn project_release_toolchain(root: &Path) -> Result<ReleaseToolProjection, ManifestError> {
    let bytes = fs::read(root.join(RELEASE_TOOLCHAIN_PATH))
        .map_err(|_| ManifestError::ToolchainContractMalformed)?;
    let contract: Value =
        serde_json::from_slice(&bytes).map_err(|_| ManifestError::ToolchainContractMalformed)?;
    let top = contract
        .as_object()
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    exact_object_keys(top, &["schema", "groups", "selection", "tools"])?;
    if top.get("schema").and_then(Value::as_str) != Some("solstone.release-toolchain.v1") {
        return Err(ManifestError::ToolchainContractMismatch);
    }

    let groups = top
        .get("groups")
        .and_then(Value::as_object)
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    exact_object_keys(groups, &["unsigned", "signedAdditional"])?;
    require_string_array(groups.get("unsigned"), UNSIGNED_TOOL_NAMES)?;
    require_string_array(groups.get("signedAdditional"), SIGNED_ADDITIONAL_TOOL_NAMES)?;

    let tools = top
        .get("tools")
        .and_then(Value::as_object)
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    let all_tools: Vec<&str> = UNSIGNED_TOOL_NAMES
        .iter()
        .chain(SIGNED_ADDITIONAL_TOOL_NAMES)
        .copied()
        .collect();
    exact_object_keys(tools, &all_tools)?;

    let rustc = expected_object(tools, "rustc", &["release", "host"])?;
    let rust_release = required_string(rustc, "release")?;
    let rust_host = required_string(rustc, "host")?;
    let rustc_verbose = format!("release: {rust_release}\nhost: {rust_host}");
    let cargo_version = expected_version(tools, "cargo")?;
    let cargo_deny_version = expected_version(tools, "cargo-deny")?;

    let mut unsigned = BTreeMap::new();
    unsigned.insert("dotnet".to_owned(), expected_version(tools, "dotnet")?);

    let vpk = expected_object(tools, "vpk", &["packageId", "version", "command"])?;
    if required_string(vpk, "packageId")? != "vpk" || required_string(vpk, "command")? != "vpk" {
        return Err(ManifestError::ToolchainContractMismatch);
    }
    unsigned.insert(
        "vpk".to_owned(),
        required_string(vpk, "version")?.to_owned(),
    );
    unsigned.insert("node".to_owned(), expected_version(tools, "node")?);
    unsigned.insert("npm".to_owned(), expected_version(tools, "npm")?);

    let msvc = expected_object(
        tools,
        "msvc-cl",
        &["compilerVersion", "toolsetVersion", "host", "target"],
    )?;
    unsigned.insert(
        "msvc-cl".to_owned(),
        format!(
            "{} toolset {} {}->{}",
            required_string(msvc, "compilerVersion")?,
            required_string(msvc, "toolsetVersion")?,
            required_string(msvc, "host")?,
            required_string(msvc, "target")?
        ),
    );
    unsigned.insert(
        "windows-sdk".to_owned(),
        expected_version(tools, "windows-sdk")?,
    );
    let powershell = expected_object(tools, "powershell", &["majorMinor"])?;
    unsigned.insert(
        "powershell".to_owned(),
        required_string(powershell, "majorMinor")?.to_owned(),
    );
    unsigned.insert("signing_mode".to_owned(), "unsigned".to_owned());

    let mut signed = unsigned.clone();
    signed.insert("signing_mode".to_owned(), "signed-verified".to_owned());
    signed.insert("smctl".to_owned(), expected_version(tools, "smctl")?);
    let signtool = expected_object(
        tools,
        "signtool",
        &["path", "productVersion", "originalFilename"],
    )?;
    let signtool_path = required_string(signtool, "path")?;
    let basename = signtool_path.rsplit(['\\', '/']).next().unwrap_or("");
    if basename != "signtool.exe"
        || required_string(signtool, "originalFilename")? != "SIGNTOOL.EXE"
    {
        return Err(ManifestError::ToolchainContractMismatch);
    }
    signed.insert(
        "signtool".to_owned(),
        format!(
            "productVersion {}",
            required_string(signtool, "productVersion")?
        ),
    );

    Ok(ReleaseToolProjection {
        rustc_verbose,
        cargo_version,
        cargo_deny_version,
        unsigned_native_tools: unsigned,
        signed_native_tools: signed,
    })
}

fn exact_object_keys(object: &Map<String, Value>, expected: &[&str]) -> Result<(), ManifestError> {
    let actual: BTreeSet<&str> = object.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = expected.iter().copied().collect();
    if actual != expected {
        return Err(ManifestError::ToolchainContractMismatch);
    }
    Ok(())
}

fn require_string_array(value: Option<&Value>, expected: &[&str]) -> Result<(), ManifestError> {
    let values = value
        .and_then(Value::as_array)
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    let actual: Option<Vec<&str>> = values.iter().map(Value::as_str).collect();
    if actual.as_deref() != Some(expected) {
        return Err(ManifestError::ToolchainContractMismatch);
    }
    Ok(())
}

fn expected_object<'a>(
    tools: &'a Map<String, Value>,
    tool: &str,
    expected_keys: &[&str],
) -> Result<&'a Map<String, Value>, ManifestError> {
    let tool = tools
        .get(tool)
        .and_then(Value::as_object)
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    exact_object_keys(tool, &["expected", "observation", "repair"])?;
    if tool.get("observation").and_then(Value::as_str).is_none()
        || tool.get("repair").and_then(Value::as_str).is_none()
    {
        return Err(ManifestError::ToolchainContractMalformed);
    }
    let expected = tool
        .get("expected")
        .and_then(Value::as_object)
        .ok_or(ManifestError::ToolchainContractMalformed)?;
    exact_object_keys(expected, expected_keys)?;
    Ok(expected)
}

fn expected_version(tools: &Map<String, Value>, tool: &str) -> Result<String, ManifestError> {
    let expected = expected_object(tools, tool, &["version"])?;
    Ok(required_string(expected, "version")?.to_owned())
}

fn required_string<'a>(
    object: &'a Map<String, Value>,
    key: &str,
) -> Result<&'a str, ManifestError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(ManifestError::ToolchainContractMalformed)
}

pub fn read_active_exceptions(root: &Path) -> Result<Vec<String>, ManifestError> {
    let source =
        fs::read_to_string(root.join(DENY_PATH)).map_err(|_| ManifestError::DenyTomlMalformed)?;
    let document: toml::Value =
        toml::from_str(&source).map_err(|_| ManifestError::DenyTomlMalformed)?;
    let ignore = document
        .get("advisories")
        .and_then(|value| value.get("ignore"))
        .and_then(toml::Value::as_array)
        .ok_or(ManifestError::DenyTomlMalformed)?;
    let mut ids = BTreeSet::new();
    for entry in ignore {
        let id = match entry {
            toml::Value::String(id) => id.as_str(),
            toml::Value::Table(table) => table
                .get("id")
                .and_then(toml::Value::as_str)
                .ok_or(ManifestError::DenyTomlMalformed)?,
            _ => return Err(ManifestError::DenyTomlMalformed),
        };
        if id.is_empty() || !ids.insert(id.to_owned()) {
            return Err(ManifestError::DenyTomlMalformed);
        }
    }
    Ok(ids.into_iter().collect())
}

pub fn gather_checkout_facts(
    root: &Path,
    cargo: &OsStr,
    git: &OsStr,
) -> Result<CheckoutFacts, ManifestError> {
    let git_path = Path::new(git);
    if !git_path.is_absolute() && git_path.components().count() != 1 {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    let version = version_gate::authoritative_version(root, cargo)
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    Version::parse(&version).map_err(|_| ManifestError::LedgerVersionMalformed)?;

    let commit_output = Command::new(git)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .current_dir(root)
        .output()
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    if !commit_output.status.success() {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    let status = Command::new(git)
        .args([
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ])
        .current_dir(root)
        .output()
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    finish_checkout_facts(
        root,
        version,
        &commit_output.stdout,
        status.status.success(),
        &status.stdout,
    )
}

pub fn gather_checkout_facts_with_runner<R: CommandRunner + ?Sized>(
    root: &Path,
    cargo: &Path,
    git: &Path,
    runner: &R,
) -> Result<CheckoutFacts, ManifestError> {
    if !cargo.is_absolute() || !git.is_absolute() {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    let version = version_gate::authoritative_version_with_runner(root, cargo, runner)
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    Version::parse(&version).map_err(|_| ManifestError::LedgerVersionMalformed)?;
    let root_text = root
        .to_str()
        .ok_or(ManifestError::CheckoutFactUnavailable)?
        .to_owned();
    let commit_output = runner
        .run(
            git,
            &[
                "-C".to_owned(),
                root_text.clone(),
                "rev-parse".to_owned(),
                "--verify".to_owned(),
                "HEAD^{commit}".to_owned(),
            ],
            None,
            None,
        )
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    if commit_output.status != 0 {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    let status = runner
        .run(
            git,
            &[
                "-C".to_owned(),
                root_text,
                "status".to_owned(),
                "--porcelain=v1".to_owned(),
                "-z".to_owned(),
                "--untracked-files=all".to_owned(),
                "--ignore-submodules=none".to_owned(),
            ],
            None,
            None,
        )
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    finish_checkout_facts(
        root,
        version,
        &commit_output.stdout,
        status.status == 0,
        &status.stdout,
    )
}

fn finish_checkout_facts(
    root: &Path,
    version: String,
    commit_stdout: &[u8],
    status_succeeded: bool,
    status_stdout: &[u8],
) -> Result<CheckoutFacts, ManifestError> {
    let source_commit = std::str::from_utf8(commit_stdout)
        .map_err(|_| ManifestError::CheckoutFactUnavailable)?
        .trim_end_matches(['\r', '\n'])
        .to_owned();
    if source_commit.len() != 40
        || !source_commit
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ManifestError::CheckoutFactUnavailable);
    }

    if !status_succeeded {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    if !status_stdout.is_empty() {
        return Err(ManifestError::SourceDirty {
            commit: source_commit,
        });
    }

    let lock =
        fs::read(root.join(CARGO_LOCK_PATH)).map_err(|_| ManifestError::CheckoutFactUnavailable)?;
    let projection = project_release_toolchain(root)?;
    let active_exceptions = read_active_exceptions(root)?;
    Ok(CheckoutFacts {
        product: PRODUCT.to_owned(),
        version,
        source_commit,
        source_dirty: false,
        cargo_lock_sha256: sha256_hex(&lock),
        rustc_verbose: projection.rustc_verbose,
        cargo_version: projection.cargo_version,
        target_triple: TARGET_TRIPLE.to_owned(),
        target_profile: TARGET_PROFILE.to_owned(),
        target_features: release_features()
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        cargo_deny_version: projection.cargo_deny_version,
        active_exceptions,
        unsigned_native_tools: projection.unsigned_native_tools,
        signed_native_tools: projection.signed_native_tools,
    })
}

pub fn gather_checkout_facts_from_binding(
    root: &Path,
    version: &str,
    binding: &SourceBinding,
) -> Result<CheckoutFacts, ManifestError> {
    let parsed = Version::parse(version).map_err(|_| ManifestError::LedgerVersionMalformed)?;
    if parsed.to_string() != version
        || binding.commit.len() != 40
        || !is_lower_hex(&binding.commit)
        || binding.cargo_lock_sha256.len() != 64
        || !is_lower_hex(&binding.cargo_lock_sha256)
        || binding.ui_package_lock_sha256.len() != 64
        || !is_lower_hex(&binding.ui_package_lock_sha256)
    {
        return Err(ManifestError::CheckoutFactUnavailable);
    }
    let projection = project_release_toolchain(root)?;
    let active_exceptions = read_active_exceptions(root)?;
    Ok(CheckoutFacts {
        product: PRODUCT.to_owned(),
        version: version.to_owned(),
        source_commit: binding.commit.clone(),
        source_dirty: false,
        cargo_lock_sha256: binding.cargo_lock_sha256.clone(),
        rustc_verbose: projection.rustc_verbose,
        cargo_version: projection.cargo_version,
        target_triple: TARGET_TRIPLE.to_owned(),
        target_profile: TARGET_PROFILE.to_owned(),
        target_features: release_features()
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        cargo_deny_version: projection.cargo_deny_version,
        active_exceptions,
        unsigned_native_tools: projection.unsigned_native_tools,
        signed_native_tools: projection.signed_native_tools,
    })
}

pub fn validate_semantic_binding(
    manifest: &Manifest,
    facts: &CheckoutFacts,
) -> Result<(), ManifestError> {
    Version::parse(&facts.version).map_err(|_| ManifestError::LedgerVersionMalformed)?;
    if manifest.product != facts.product || manifest.product != PRODUCT {
        return Err(ManifestError::ProductMismatch);
    }
    if manifest.version != facts.version {
        return Err(ManifestError::VersionMismatch);
    }
    if manifest.source_commit != facts.source_commit {
        return Err(ManifestError::SourceCommitMismatch);
    }
    if facts.source_dirty || manifest.source_dirty {
        return Err(ManifestError::SourceDirty {
            commit: facts.source_commit.clone(),
        });
    }
    if manifest.cargo_lock_sha256 != facts.cargo_lock_sha256 {
        return Err(ManifestError::CargoLockMismatch);
    }
    if manifest.rust.rustc_verbose.as_bytes() != facts.rustc_verbose.as_bytes() {
        return Err(ManifestError::RustcEvidenceMismatch);
    }
    if manifest.rust.cargo_version != facts.cargo_version {
        return Err(ManifestError::CargoVersionMismatch);
    }
    match &manifest.target {
        TargetEvidence::Source => return Err(ManifestError::TargetKindMismatch),
        TargetEvidence::Compiled {
            triple,
            profile,
            features,
        } => {
            if triple != &facts.target_triple {
                return Err(ManifestError::TargetTripleMismatch);
            }
            if profile != &facts.target_profile {
                return Err(ManifestError::TargetProfileMismatch);
            }
            if features != &facts.target_features || !is_strictly_sorted(features) {
                return Err(ManifestError::TargetFeaturesMismatch);
            }
        }
    }
    if manifest.dependency_policy.cargo_deny_version != facts.cargo_deny_version {
        return Err(ManifestError::CargoDenyVersionMismatch);
    }
    if manifest.dependency_policy.deterministic_gate != "pass" {
        return Err(ManifestError::DeterministicGateMismatch);
    }
    if manifest.active_exceptions != facts.active_exceptions
        || !is_strictly_sorted(&manifest.active_exceptions)
    {
        return Err(ManifestError::ActiveExceptionsMismatch);
    }
    let signing_mode = manifest
        .native_tools
        .get("signing_mode")
        .map(String::as_str);
    let expected = match signing_mode {
        Some("unsigned") => &facts.unsigned_native_tools,
        Some("signed-verified") => &facts.signed_native_tools,
        _ => return Err(ManifestError::SigningModeInvalid),
    };
    if &manifest.native_tools != expected {
        return Err(ManifestError::NativeToolsMismatch);
    }
    Ok(())
}

pub fn render_release_evidence(evidence: &ReleaseEvidence) -> Result<Vec<u8>, ManifestError> {
    let features = match &evidence.target {
        TargetEvidence::Compiled {
            triple,
            profile,
            features,
        } => {
            if triple != TARGET_TRIPLE {
                return Err(ManifestError::EvidenceInvalid {
                    field: "target.triple",
                });
            }
            if profile != TARGET_PROFILE {
                return Err(ManifestError::EvidenceInvalid {
                    field: "target.profile",
                });
            }
            features
        }
        TargetEvidence::Source => {
            return Err(ManifestError::EvidenceInvalid {
                field: "target.kind",
            });
        }
    };
    if evidence.schema_version != 1 {
        return Err(ManifestError::EvidenceInvalid {
            field: "schema_version",
        });
    }
    if evidence.product != PRODUCT {
        return Err(ManifestError::EvidenceInvalid { field: "product" });
    }
    if evidence.source_dirty {
        return Err(ManifestError::EvidenceInvalid {
            field: "source_dirty",
        });
    }
    if evidence.dependency_policy.deterministic_gate != "pass" {
        return Err(ManifestError::EvidenceInvalid {
            field: "dependency_policy.deterministic_gate",
        });
    }
    if !matches!(evidence.source_commit.len(), 40 | 64) || !is_lower_hex(&evidence.source_commit) {
        return Err(ManifestError::EvidenceInvalid {
            field: "source_commit",
        });
    }
    if evidence.cargo_lock_sha256.len() != 64 || !is_lower_hex(&evidence.cargo_lock_sha256) {
        return Err(ManifestError::EvidenceInvalid {
            field: "cargo_lock_sha256",
        });
    }
    // Historical fixtures and both package modes share this renderer.
    // Validation against the selected source still requires an exact match.
    if features.as_slice() != TARGET_FEATURES && features.as_slice() != KEYED_FEATURES {
        return Err(ManifestError::EvidenceInvalid {
            field: "target.features",
        });
    }
    if !is_strictly_sorted(&evidence.active_exceptions) {
        return Err(ManifestError::EvidenceNotCanonical {
            field: "active_exceptions",
        });
    }
    let mut artifact_names = BTreeSet::new();
    let mut folded_artifact_names = BTreeMap::new();
    for artifact in &evidence.artifacts {
        if artifact_fs::validate_relative_path(&artifact.path).is_err()
            || artifact.path.contains('/')
        {
            return Err(ManifestError::EvidenceInvalid {
                field: "artifacts.path",
            });
        }
        if !artifact_names.insert(&artifact.path) {
            return Err(ManifestError::EvidenceNotCanonical {
                field: "artifacts.path",
            });
        }
        artifact_fs::check_case_collision(&mut folded_artifact_names, &artifact.path)?;
        if artifact.bytes == 0 {
            return Err(ManifestError::EvidenceInvalid {
                field: "artifacts.bytes",
            });
        }
        if artifact.sha256.len() != 64 || !is_lower_hex(&artifact.sha256) {
            return Err(ManifestError::EvidenceInvalid {
                field: "artifacts.sha256",
            });
        }
    }
    if !evidence
        .artifacts
        .windows(2)
        .all(|pair| pair[0].path < pair[1].path)
    {
        return Err(ManifestError::EvidenceNotCanonical { field: "artifacts" });
    }
    let signing_mode = evidence
        .native_tools
        .get("signing_mode")
        .map(String::as_str);
    let mut expected_keys: BTreeSet<&str> = UNSIGNED_NATIVE_KEYS.iter().copied().collect();
    match signing_mode {
        Some("unsigned") => {}
        Some("signed-verified") => {
            expected_keys.extend(SIGNED_ADDITIONAL_TOOL_NAMES.iter().copied());
        }
        _ => {
            return Err(ManifestError::EvidenceInvalid {
                field: "native_tools.signing_mode",
            });
        }
    }
    let actual_keys: BTreeSet<&str> = evidence.native_tools.keys().map(String::as_str).collect();
    if actual_keys != expected_keys {
        return Err(ManifestError::EvidenceInvalid {
            field: "native_tools",
        });
    }
    let value = serde_json::to_value(evidence).map_err(|_| ManifestError::RendererSerialization)?;
    compiled_schema()?
        .validate(&value)
        .map_err(|_| ManifestError::EvidenceInvalid { field: "schema" })?;
    render_canonical_json(evidence).map_err(|_| ManifestError::RendererSerialization)
}

pub(crate) fn render_canonical_json<T: Serialize + ?Sized>(
    value: &T,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"  ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value.serialize(&mut serializer)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn is_strictly_sorted(values: &[String]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

fn is_lower_hex(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn sha256_hex(bytes: &[u8]) -> String {
    lower_hex(&Sha256::digest(bytes))
}

fn sha1_hex(bytes: &[u8]) -> String {
    lower_hex(&Sha1::digest(bytes))
}

fn lower_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;

    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

pub fn expected_artifact_names(version: &str, has_delta: bool) -> BTreeSet<String> {
    BundleNames::for_version(version).artifact_names(has_delta)
}

pub fn default_velopack_setup_basename() -> &'static str {
    BundleNames::velopack_setup_exe()
}

pub fn validate_manifest_with_facts(
    manifest_path: &Path,
    facts: &CheckoutFacts,
) -> Result<ClassifierReport, ManifestError> {
    let base = match manifest_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let manifest_name = manifest_path.file_name().and_then(OsStr::to_str).ok_or(
        ManifestError::UnsafeResolution {
            path: "manifest".to_owned(),
        },
    )?;
    let resolver =
        artifact_fs::ContainedRoot::new(base, "manifest directory", UnixModePolicy::AllowExecute)?;
    let manifest = read_manifest(&resolver, manifest_name)?;
    validate_semantic_binding(&manifest, facts)?;
    let has_delta = validate_manifest_inventory(&manifest, &facts.version)?;
    verify_artifacts(&resolver, &manifest.artifacts)?;
    validate_ledgers(&resolver, &facts.version, has_delta)?;
    Ok(ClassifierReport {
        mode: ClassificationMode::SiblingBytesOnly,
        artifact_count: manifest.artifacts.len(),
        disclaimer: Some(MANIFEST_DISCLAIMER),
    })
}

pub fn validate_release_dir_with_facts(
    release_dir: &Path,
    facts: &CheckoutFacts,
) -> Result<ClassifierReport, ManifestError> {
    validate_release_dir_with_facts_detailed(release_dir, facts).map(|(report, _)| report)
}

pub fn validate_release_dir_with_facts_detailed(
    release_dir: &Path,
    facts: &CheckoutFacts,
) -> Result<(ClassifierReport, Manifest), ManifestError> {
    let names = BundleNames::for_version(&facts.version);
    let resolver = artifact_fs::ContainedRoot::new(
        release_dir,
        "release directory",
        UnixModePolicy::AllowExecute,
    )?;
    let inventory = artifact_fs::walk_directory(
        resolver.path(),
        "release directory",
        UnixModePolicy::AllowExecute,
    )?;
    if !inventory.directories.is_empty() {
        return Err(ManifestError::DirectoryNotFlat);
    }
    let manifest_names: Vec<&String> = inventory
        .files
        .iter()
        .filter(|name| name.ends_with(".rust-release-manifest.json"))
        .collect();
    if !inventory.files.contains(&names.companion) {
        if manifest_names.is_empty() {
            return Err(ManifestError::MissingBundleEntry);
        }
        return Err(ManifestError::WrongManifestName);
    }
    if manifest_names.len() != 1 {
        return Err(ManifestError::ExtraManifest);
    }

    let manifest = read_manifest(&resolver, &names.companion)?;
    validate_semantic_binding(&manifest, facts)?;
    let has_delta = validate_manifest_inventory(&manifest, &facts.version)?;

    let mut expected = names.artifact_names(has_delta);
    expected.insert(names.companion);
    if let Some(extra) = inventory.files.difference(&expected).next() {
        if extra.ends_with(".rust-release-manifest.json") {
            return Err(ManifestError::ExtraManifest);
        }
        if artifact_version(extra).is_some_and(|version| version != facts.version) {
            return Err(ManifestError::HistoricalArtifact);
        }
        if is_release_output(extra) {
            return Err(ManifestError::UnmanifestedRustOutput);
        }
        return Err(ManifestError::UnknownBundleEntry);
    }
    if expected.difference(&inventory.files).next().is_some() {
        return Err(ManifestError::MissingBundleEntry);
    }

    verify_artifacts(&resolver, &manifest.artifacts)?;
    validate_ledgers(&resolver, &facts.version, has_delta)?;
    Ok((
        ClassifierReport {
            mode: ClassificationMode::CompleteCurrentBundle,
            artifact_count: manifest.artifacts.len(),
            disclaimer: None,
        },
        manifest,
    ))
}

pub fn validate_release_dir_finalization_receipt_with_facts(
    root: &Path,
    release_dir: &Path,
    facts: &CheckoutFacts,
) -> Result<ClassifierReport, ManifestError> {
    let contract = shared_schema_import()?;
    verify_schema_import(root, &contract)?;
    let (report, manifest) = validate_release_dir_with_facts_detailed(release_dir, facts)?;
    let candidate = artifact_fs::ContainedRoot::new(
        release_dir,
        "release directory",
        UnixModePolicy::AllowExecute,
    )?;
    let version_directory = candidate
        .canonical_path()
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or(ManifestError::FinalizationReceiptBinding {
            coordinate: "candidate.directory",
        })?;
    if version_directory != manifest.version {
        return Err(ManifestError::FinalizationReceiptBinding {
            coordinate: "candidate.directory",
        });
    }
    let candidate_root =
        candidate
            .canonical_path()
            .parent()
            .ok_or(ManifestError::FinalizationReceiptBinding {
                coordinate: "candidate.parent",
            })?;
    if candidate_root.file_name().and_then(OsStr::to_str) != Some("release-candidate") {
        return Err(ManifestError::FinalizationReceiptBinding {
            coordinate: "candidate.parent",
        });
    }
    let layout_root = candidate_root
        .parent()
        .ok_or(ManifestError::FinalizationReceiptBinding {
            coordinate: "candidate.parent",
        })?;
    let evidence_root = artifact_fs::ContainedRoot::new(
        layout_root,
        "release evidence layout root",
        UnixModePolicy::AllowExecute,
    )?;
    let receipt_relative = format!(
        "release-evidence/{}/{}",
        manifest.version, FINALIZATION_RECEIPT_FILENAME
    );
    let receipt_bytes = evidence_root
        .read(&receipt_relative, "release finalization receipt")
        .map_err(|_| ManifestError::FinalizationReceiptBinding {
            coordinate: "receipt",
        })?;
    let receipt: FinalizationReceipt = serde_json::from_slice(&receipt_bytes).map_err(|_| {
        ManifestError::FinalizationReceiptBinding {
            coordinate: "receipt",
        }
    })?;
    if render_finalization_receipt(&receipt).map_err(|_| {
        ManifestError::FinalizationReceiptBinding {
            coordinate: "receipt",
        }
    })? != receipt_bytes
    {
        return Err(ManifestError::FinalizationReceiptBinding {
            coordinate: "receipt",
        });
    }
    let manifest_filename = companion_basename();
    let manifest_bytes = candidate
        .read(&manifest_filename, "release companion manifest")
        .map_err(|_| ManifestError::FinalizationReceiptBinding {
            coordinate: "companion_manifest.sha256",
        })?;
    let candidate_relative = candidate_relative_path(&manifest.version).map_err(|_| {
        ManifestError::FinalizationReceiptBinding {
            coordinate: "candidate.relative_path",
        }
    })?;
    let manifest_sha256 = sha256_hex(&manifest_bytes);
    let binding = CandidateBinding {
        companion_filename: &manifest_filename,
        companion_sha256: &manifest_sha256,
        relative_path: &candidate_relative,
        file_count: u64::try_from(report.artifact_count + 1).map_err(|_| {
            ManifestError::FinalizationReceiptBinding {
                coordinate: "candidate.file_count",
            }
        })?,
    };
    bind_finalization_receipt(&receipt, &manifest, &binding)
        .map_err(|coordinate| ManifestError::FinalizationReceiptBinding { coordinate })?;
    Ok(report)
}

fn read_manifest(
    resolver: &artifact_fs::ContainedRoot,
    relative: &str,
) -> Result<Manifest, ManifestError> {
    let bytes = resolver.read(relative, "manifest")?;
    validate_manifest_bytes(&bytes)
}

fn validate_manifest_inventory(manifest: &Manifest, version: &str) -> Result<bool, ManifestError> {
    let names = BundleNames::for_version(version);
    let has_delta = manifest
        .artifacts
        .iter()
        .any(|artifact| artifact.path == names.delta);
    let expected = names.artifact_names(has_delta);
    let mut actual = BTreeSet::new();
    let mut folded = BTreeMap::new();
    for artifact in &manifest.artifacts {
        artifact_fs::validate_relative_path(&artifact.path)?;
        if Path::new(&artifact.path).parent() != Some(Path::new("")) {
            return Err(ManifestError::ArtifactInventoryMismatch);
        }
        if !actual.insert(artifact.path.clone()) {
            return Err(ManifestError::ArtifactDuplicate);
        }
        artifact_fs::check_case_collision(&mut folded, &artifact.path)?;
    }
    if actual != expected {
        return Err(ManifestError::ArtifactInventoryMismatch);
    }
    Ok(has_delta)
}

fn verify_artifacts(
    resolver: &artifact_fs::ContainedRoot,
    artifacts: &[ArtifactEvidence],
) -> Result<(), ManifestError> {
    for artifact in artifacts {
        let bytes = resolver.read(&artifact.path, &artifact.path)?;
        if artifact.bytes != bytes.len() as u64 {
            return Err(ManifestError::ArtifactBytesMismatch);
        }
        if artifact.sha256 != sha256_hex(&bytes) {
            return Err(ManifestError::ArtifactSha256Mismatch);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct ReleaseFeed {
    #[serde(rename = "Assets")]
    assets: Vec<FeedAsset>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct FeedAsset {
    #[serde(rename = "PackageId")]
    package_id: String,
    #[serde(rename = "Version")]
    version: String,
    #[serde(rename = "Type")]
    asset_type: String,
    #[serde(rename = "FileName")]
    file_name: String,
    #[serde(rename = "SHA1")]
    sha1: String,
    #[serde(rename = "SHA256")]
    sha256: String,
    #[serde(rename = "Size")]
    size: u64,
    #[serde(rename = "NotesMarkdown")]
    notes_markdown: String,
    #[serde(rename = "NotesHTML")]
    notes_html: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct AssetRecord {
    #[serde(rename = "RelativeFileName")]
    relative_file_name: String,
    #[serde(rename = "Type")]
    asset_type: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActualFile {
    bytes: u64,
    sha1: String,
    sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ReleaseRow {
    sha1: String,
    filename: String,
    size: u64,
}

fn validate_ledgers(
    resolver: &artifact_fs::ContainedRoot,
    candidate_text: &str,
    manifest_has_delta: bool,
) -> Result<(), ManifestError> {
    let candidate =
        Version::parse(candidate_text).map_err(|_| ManifestError::LedgerVersionMalformed)?;
    let names = BundleNames::for_version(candidate_text);
    let full = digest_file(resolver, &names.full)?;
    let delta = if manifest_has_delta {
        Some(digest_file(resolver, &names.delta)?)
    } else {
        None
    };

    let feed_bytes = read_ledger(resolver, names.release_feed)?;
    let feed: ReleaseFeed =
        serde_json::from_slice(&feed_bytes).map_err(|_| ManifestError::LedgerJsonMalformed)?;
    let feed_has_delta =
        validate_release_feed(&feed, &candidate, candidate_text, &full, delta.as_ref())?;

    let releases = read_ledger(resolver, names.releases)?;
    validate_releases(&releases, &candidate, candidate_text, &full, &feed)?;

    let assets_bytes = read_ledger(resolver, names.assets)?;
    let assets: Vec<AssetRecord> =
        serde_json::from_slice(&assets_bytes).map_err(|_| ManifestError::LedgerJsonMalformed)?;
    let assets_has_delta = validate_assets(&assets, candidate_text)?;

    if manifest_has_delta != feed_has_delta || manifest_has_delta != assets_has_delta {
        return Err(ManifestError::DeltaMismatch);
    }
    Ok(())
}

pub(crate) fn validate_release_ledgers(
    release_dir: &Path,
    version: &str,
    has_delta: bool,
) -> Result<(), ManifestError> {
    let resolver = artifact_fs::ContainedRoot::new(
        release_dir,
        "Velopack output directory",
        UnixModePolicy::AllowExecute,
    )?;
    validate_ledgers(&resolver, version, has_delta)
}

fn validate_release_feed(
    feed: &ReleaseFeed,
    candidate: &Version,
    candidate_text: &str,
    full: &ActualFile,
    delta: Option<&ActualFile>,
) -> Result<bool, ManifestError> {
    let mut records = BTreeMap::<(Version, String), FeedAsset>::new();
    for asset in &feed.assets {
        if asset.package_id != "Solstone" {
            return Err(ManifestError::LedgerPackageIdMismatch);
        }
        let version =
            Version::parse(&asset.version).map_err(|_| ManifestError::LedgerVersionMalformed)?;
        if &version > candidate {
            return Err(ManifestError::LedgerVersionNewerThanCandidate);
        }
        let names = BundleNames::for_version(&asset.version);
        let expected_name = match asset.asset_type.as_str() {
            "Full" => names.full.as_str(),
            "Delta" => names.delta.as_str(),
            _ => return Err(ManifestError::LedgerRecordMalformed),
        };
        validate_ledger_basename(&asset.file_name)?;
        if asset.file_name != expected_name
            || !is_hex(&asset.sha1, 40)
            || !is_hex(&asset.sha256, 64)
            || asset.size == 0
        {
            return Err(ManifestError::LedgerRecordMalformed);
        }
        let key = (version, asset.asset_type.clone());
        if let Some(previous) = records.get(&key) {
            return if previous == asset {
                Err(ManifestError::LedgerDuplicate)
            } else {
                Err(ManifestError::LedgerConflict)
            };
        }
        records.insert(key, asset.clone());
    }

    let candidate_names = BundleNames::for_version(candidate_text);
    let full_record = records
        .get(&(candidate.clone(), "Full".to_owned()))
        .ok_or(ManifestError::LedgerCurrentMismatch)?;
    if full_record.version != candidate_text
        || full_record.file_name != candidate_names.full.as_str()
        || full_record.size != full.bytes
        || !full_record.sha1.eq_ignore_ascii_case(&full.sha1)
        || !full_record.sha256.eq_ignore_ascii_case(&full.sha256)
    {
        return Err(ManifestError::LedgerCurrentMismatch);
    }
    let delta_record = records.get(&(candidate.clone(), "Delta".to_owned()));
    match (delta_record, delta) {
        (Some(record), Some(actual))
            if record.version == candidate_text
                && record.file_name == candidate_names.delta.as_str()
                && record.size == actual.bytes
                && record.sha1.eq_ignore_ascii_case(&actual.sha1)
                && record.sha256.eq_ignore_ascii_case(&actual.sha256) =>
        {
            Ok(true)
        }
        (None, None) => Ok(false),
        (Some(_), Some(_)) => Err(ManifestError::LedgerCurrentMismatch),
        _ => Ok(delta_record.is_some()),
    }
}

fn validate_releases(
    bytes: &[u8],
    candidate: &Version,
    candidate_text: &str,
    full: &ActualFile,
    feed: &ReleaseFeed,
) -> Result<(), ManifestError> {
    let names = BundleNames::for_version(candidate_text);
    const BOM: &[u8] = &[0xef, 0xbb, 0xbf];
    let payload = bytes
        .strip_prefix(BOM)
        .ok_or(ManifestError::ReleasesBomMissing)?;
    let text = std::str::from_utf8(payload).map_err(|_| ManifestError::ReleasesMalformed)?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() || text.contains('\r') || text.ends_with('\n') {
        return Err(ManifestError::ReleasesMalformed);
    }
    let mut rows = BTreeMap::<Version, ReleaseRow>::new();
    for line in text.split('\n') {
        let columns: Vec<&str> = line.split(' ').collect();
        if columns.len() != 3 || columns.iter().any(|column| column.is_empty()) {
            return Err(ManifestError::ReleasesMalformed);
        }
        if !is_hex(columns[0], 40) {
            return Err(ManifestError::ReleasesMalformed);
        }
        validate_ledger_basename(columns[1])?;
        let version_text = columns[1]
            .strip_prefix("Solstone-")
            .and_then(|value| value.strip_suffix("-full.nupkg"))
            .ok_or(ManifestError::ReleasesMalformed)?;
        let version =
            Version::parse(version_text).map_err(|_| ManifestError::LedgerVersionMalformed)?;
        if &version > candidate {
            return Err(ManifestError::LedgerVersionNewerThanCandidate);
        }
        let size = columns[2]
            .parse::<u64>()
            .ok()
            .filter(|size| *size > 0)
            .ok_or(ManifestError::ReleasesMalformed)?;
        let row = ReleaseRow {
            sha1: columns[0].to_owned(),
            filename: columns[1].to_owned(),
            size,
        };
        if let Some(previous) = rows.get(&version) {
            return if previous == &row {
                Err(ManifestError::LedgerDuplicate)
            } else {
                Err(ManifestError::LedgerConflict)
            };
        }
        rows.insert(version, row);
    }
    let current = rows
        .get(candidate)
        .ok_or(ManifestError::LedgerCurrentMismatch)?;
    let feed_full = feed
        .assets
        .iter()
        .find(|asset| asset.version == candidate_text && asset.asset_type == "Full")
        .ok_or(ManifestError::LedgerCurrentMismatch)?;
    if current.filename != names.full.as_str()
        || current.size != full.bytes
        || !current.sha1.eq_ignore_ascii_case(&full.sha1)
        || !current.sha1.eq_ignore_ascii_case(&feed_full.sha1)
    {
        return Err(ManifestError::LedgerCurrentMismatch);
    }
    Ok(())
}

fn validate_assets(assets: &[AssetRecord], candidate: &str) -> Result<bool, ManifestError> {
    let names = BundleNames::for_version(candidate);
    let mut by_type = BTreeMap::<String, String>::new();
    for asset in assets {
        if asset.relative_file_name == "Solstone-win-Setup.exe" {
            return Err(ManifestError::AssetsDefaultSetupForbidden);
        }
        validate_ledger_basename(&asset.relative_file_name)?;
        let expected = match asset.asset_type.as_str() {
            "Full" => names.full.as_str(),
            "Delta" => names.delta.as_str(),
            "Installer" => names.setup.as_str(),
            "Portable" => names.portable,
            _ => return Err(ManifestError::LedgerRecordMalformed),
        };
        if asset.relative_file_name != expected {
            return Err(ManifestError::LedgerCurrentMismatch);
        }
        if let Some(previous) =
            by_type.insert(asset.asset_type.clone(), asset.relative_file_name.clone())
        {
            return if previous == asset.relative_file_name {
                Err(ManifestError::LedgerDuplicate)
            } else {
                Err(ManifestError::LedgerConflict)
            };
        }
    }
    let has_delta = by_type.contains_key("Delta");
    let expected: BTreeSet<&str> = if has_delta {
        BTreeSet::from(["Delta", "Full", "Installer", "Portable"])
    } else {
        BTreeSet::from(["Full", "Installer", "Portable"])
    };
    let actual: BTreeSet<&str> = by_type.keys().map(String::as_str).collect();
    if actual != expected {
        return Err(ManifestError::LedgerCurrentMismatch);
    }
    Ok(has_delta)
}

fn validate_ledger_basename(path: &str) -> Result<(), ManifestError> {
    artifact_fs::validate_relative_path(path).map_err(|_| ManifestError::LedgerPathUnsafe)?;
    if Path::new(path).parent() != Some(Path::new("")) {
        return Err(ManifestError::LedgerPathUnsafe);
    }
    Ok(())
}

fn digest_file(
    resolver: &artifact_fs::ContainedRoot,
    name: &str,
) -> Result<ActualFile, ManifestError> {
    let bytes = match resolver.read(name, name) {
        Ok(bytes) => bytes,
        Err(ArtifactFsError::Io { .. }) => return Err(ManifestError::ArtifactMissing),
        Err(error) => return Err(error.into()),
    };
    Ok(ActualFile {
        bytes: bytes.len() as u64,
        sha1: sha1_hex(&bytes),
        sha256: sha256_hex(&bytes),
    })
}

fn read_ledger(
    resolver: &artifact_fs::ContainedRoot,
    name: &str,
) -> Result<Vec<u8>, ManifestError> {
    resolver.read(name, name).map_err(ManifestError::from)
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_release_output(path: &str) -> bool {
    let folded = path.to_ascii_lowercase();
    [".nupkg", ".exe", ".zip", ".dll", ".pdb"]
        .iter()
        .any(|suffix| folded.ends_with(suffix))
}

fn artifact_version(path: &str) -> Option<String> {
    if let Some(value) = path
        .strip_prefix("Solstone-")
        .and_then(|value| value.strip_suffix("-full.nupkg"))
        .or_else(|| {
            path.strip_prefix("Solstone-")
                .and_then(|value| value.strip_suffix("-delta.nupkg"))
        })
        .or_else(|| {
            path.strip_prefix("solstone-setup-")
                .and_then(|value| value.strip_suffix(".exe"))
        })
    {
        Version::parse(value).ok()?;
        let names = BundleNames::for_version(value);
        if path == names.full || path == names.delta || path == names.setup {
            return Some(value.to_owned());
        }
    }
    None
}

pub fn run_check(
    root: &Path,
    cargo: &OsStr,
    git: &OsStr,
    manifest_path: Option<&OsStr>,
    release_dir: Option<&OsStr>,
) -> Result<ClassifierReport, ManifestError> {
    match (manifest_path, release_dir) {
        (None, None) => run_self_check(root),
        (Some(_), Some(_)) => Err(ManifestError::Usage),
        (Some(path), None) => {
            let contract = shared_schema_import()?;
            verify_schema_import(root, &contract)?;
            let facts = gather_checkout_facts(root, cargo, git)?;
            validate_manifest_with_facts(&PathBuf::from(path), &facts)
        }
        (None, Some(path)) => {
            let facts = gather_checkout_facts(root, cargo, git)?;
            validate_release_dir_finalization_receipt_with_facts(root, &PathBuf::from(path), &facts)
        }
    }
}

pub fn run_self_check(root: &Path) -> Result<ClassifierReport, ManifestError> {
    let contract = shared_schema_import()?;
    verify_schema_import(root, &contract)?;
    let fixture = root.join(FIXTURE_ROOT);
    let release_dir = fixture.join("release-candidate/0.2.11");
    let resolver = artifact_fs::ContainedRoot::new(
        &release_dir,
        "release directory",
        UnixModePolicy::AllowExecute,
    )?;
    let manifest = read_manifest(&resolver, &companion_basename())?;
    let names = BundleNames::for_version(&manifest.version);
    resolver.resolve(&names.full, "release fixture full package")?;
    let manifest_fixture = artifact_fs::ContainedRoot::new(
        &fixture.join("manifest-mode"),
        "manifest fixture directory",
        UnixModePolicy::AllowExecute,
    )?;
    manifest_fixture.resolve(&names.full, "manifest fixture full package")?;
    let facts = fixture_facts(root, &manifest)?;
    let release_report =
        validate_release_dir_finalization_receipt_with_facts(root, &release_dir, &facts)?;
    validate_manifest_with_facts(&fixture.join("manifest-mode/manifest.json"), &facts)?;

    let evidence = ReleaseEvidence::from(manifest.clone());
    let first = render_release_evidence(&evidence)?;
    let second = render_release_evidence(&evidence)?;
    if first != second {
        return Err(ManifestError::RendererSerialization);
    }

    let mut invalid_date =
        serde_json::to_value(manifest).map_err(|_| ManifestError::RendererSerialization)?;
    invalid_date["dependency_policy"]["advisory_checked_at"] = Value::String("invalid".to_owned());
    let invalid_bytes =
        serde_json::to_vec(&invalid_date).map_err(|_| ManifestError::RendererSerialization)?;
    if validate_manifest_bytes(&invalid_bytes) != Err(ManifestError::SchemaViolation) {
        return Err(ManifestError::SchemaViolation);
    }
    Ok(ClassifierReport {
        mode: ClassificationMode::FixtureSelfCheck,
        artifact_count: release_report.artifact_count,
        disclaimer: None,
    })
}

fn fixture_facts(root: &Path, manifest: &Manifest) -> Result<CheckoutFacts, ManifestError> {
    // Historical test evidence keeps its own captured compiler policy.
    let projection = project_release_toolchain(&root.join(FIXTURE_ROOT))?;
    let active_exceptions = read_active_exceptions(root)?;
    Ok(CheckoutFacts {
        product: PRODUCT.to_owned(),
        version: manifest.version.clone(),
        source_commit: manifest.source_commit.clone(),
        source_dirty: false,
        cargo_lock_sha256: manifest.cargo_lock_sha256.clone(),
        rustc_verbose: projection.rustc_verbose,
        cargo_version: projection.cargo_version,
        target_triple: TARGET_TRIPLE.to_owned(),
        target_profile: TARGET_PROFILE.to_owned(),
        target_features: TARGET_FEATURES
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        cargo_deny_version: projection.cargo_deny_version,
        active_exceptions,
        unsigned_native_tools: projection.unsigned_native_tools,
        signed_native_tools: projection.signed_native_tools,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_release_manifest_schema_compile_errors_fail_closed() {
        let mut schema: Value = serde_json::from_slice(SCHEMA_BYTES).unwrap();
        schema["properties"]["artifacts"]["items"]["properties"]["path"]["pattern"] =
            Value::String("(".to_owned());
        assert!(matches!(
            compile_schema_value(&schema),
            Err(ManifestError::SchemaCompile)
        ));
    }

    #[test]
    fn dirty_checkout_fact_reports_the_parsed_commit() {
        let commit = "a".repeat(40);
        assert_eq!(
            finish_checkout_facts(
                Path::new("unused-after-dirty-status"),
                "0.2.11".to_owned(),
                format!("{commit}\n").as_bytes(),
                true,
                b" M Cargo.toml\0",
            ),
            Err(ManifestError::SourceDirty { commit })
        );
    }
}
