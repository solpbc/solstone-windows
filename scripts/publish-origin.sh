#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

# Publish one exact finalized Windows candidate to the static R2 Velopack origin,
# optionally advancing post-quantum (`solpbc-update-auth/1`) trust and offer
# metadata. Native-only publication is permitted solely when the Windows offer
# pointer is absent on origin AND the candidate is positively identified as a
# pre-bridge commit whose packaged executable lacks the compiled ML-DSA-65 root pin.
# Shared trust genesis is never created here (authenticated Linux activation is
# required on every post-quantum publish).

set -euo pipefail

umask 077
export LC_ALL=C

PRODUCT="solstone-windows"
BUCKET="${SOLSTONE_ORIGIN_BUCKET:-solstone-updates}"
PREFIX="$PRODUCT"
ORIGIN_URL="https://updates.solstone.app"
FEED="releases.win.json"
PUBLICATION_LOCK_KEY="$PREFIX/.publication-lock.json"
R2_ACCOUNT_ID="${SOLSTONE_R2_ACCOUNT_ID:-}"
R2_ENDPOINT="https://${R2_ACCOUNT_ID}.r2.cloudflarestorage.com"

PQ_PREFIX="solstone/update-auth/v1"
PQ_TRUST_KEY="$PQ_PREFIX/trust.cbor"
PQ_LINUX_PRODUCT="solstone-linux-tree"
PQ_LINUX_OFFER_KEY="$PQ_PREFIX/$PQ_LINUX_PRODUCT/release/offer.cose"
PQ_PRODUCT="solstone-windows-x86_64"
PQ_LANE="release"
PQ_ARCH="x86_64"
PQ_KIND="full-package"
PQ_OFFER_PREFIX="$PQ_PREFIX/$PQ_PRODUCT/$PQ_LANE"
PQ_OFFER_KEY="$PQ_OFFER_PREFIX/offer.cose"
PQ_ROOT_PUB_BYTES=1952
PQ_PRODUCTION_ROOT_PUB_SHA256="fb5e780adab5e79a9afabc56b3cb83410f97ae0f4adf431170b382e935cc22bd"

die() {
    printf 'windows release origin publisher: %s\n' "$1" >&2
    exit 1
}

usage() {
    cat >&2 <<'EOF'
usage: publish-origin.sh --candidate-dir <directory> --package-signature <minisig> --finalization-receipt <json> --source-checkout <directory> --clearance <json> --receipt <json> [--dry-run] [--require-pq] [--pq-trust-bundle <cbor> --pq-policy <cose> [--pq-transition <cbor>]... --pq-offer <cose> --pq-signer-bin <path> --pq-root-pub <pub> [--pq-now <unix>]]
EOF
    exit 2
}

is_loopback_http_url() {
    if [[ "$1" =~ ^http://(127\.0\.0\.1|\[::1\]):([1-9][0-9]{0,4})(/.*)?$ ]]; then
        local port="${BASH_REMATCH[2]}"
        ((10#$port >= 1 && 10#$port <= 65535))
        return $?
    fi
    return 1
}

# Fixture/test endpoint mode requires BOTH validated loopback URLs together AND
# explicit non-empty test credentials in env, with zero ambient credential file access.
# Partial or mixed configuration is refused before any IO, lock, or credential read.
loopback_test_mode=false
origin_is_loopback=false
if [[ -n "${SOLSTONE_ORIGIN_TEST_URL:-}" || -n "${SOLSTONE_R2_TEST_ENDPOINT:-}" ]]; then
    [[ -n "${SOLSTONE_ORIGIN_TEST_URL:-}" && -n "${SOLSTONE_R2_TEST_ENDPOINT:-}" ]] ||
        die "origin-config-invalid: SOLSTONE_ORIGIN_TEST_URL and SOLSTONE_R2_TEST_ENDPOINT must both be set for loopback fixture mode"
    is_loopback_http_url "$SOLSTONE_ORIGIN_TEST_URL" ||
        die "origin-config-invalid: SOLSTONE_ORIGIN_TEST_URL must be an http:// loopback URL with port"
    is_loopback_http_url "$SOLSTONE_R2_TEST_ENDPOINT" ||
        die "origin-config-invalid: SOLSTONE_R2_TEST_ENDPOINT must be an http:// loopback URL with port"
    [[ -n "${AWS_ACCESS_KEY_ID:-}" && -n "${AWS_SECRET_ACCESS_KEY:-}" ]] ||
        die "origin-auth-missing: explicit AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY are required in loopback fixture mode"
    ORIGIN_URL="${SOLSTONE_ORIGIN_TEST_URL%/}"
    R2_ENDPOINT="${SOLSTONE_R2_TEST_ENDPOINT%/}"
    origin_is_loopback=true
    loopback_test_mode=true
    export AWS_EC2_METADATA_DISABLED=true
    export AWS_SHARED_CREDENTIALS_FILE=/dev/null
    export AWS_CONFIG_FILE=/dev/null
    unset AWS_PROFILE AWS_DEFAULT_PROFILE AWS_SESSION_TOKEN AWS_WEB_IDENTITY_TOKEN_FILE AWS_ROLE_ARN SOLSTONE_R2_ACCOUNT_ID
    R2_ACCOUNT_ID=""
fi

if [[ -n "${SOLSTONE_ORIGIN_FAIL_AFTER:-}" ]] && ! $loopback_test_mode; then
    die "origin-config-invalid: SOLSTONE_ORIGIN_FAIL_AFTER is permitted only in full loopback fixture mode"
fi

candidate_directory=""
finalization_receipt=""
source_checkout=""
clearance=""
publication_receipt=""
package_signature=""
dry_run=false
require_pq=false
pq_trust_bundle=""
pq_policy=""
pq_transitions=()
pq_offer=""
pq_signer_bin=""
pq_root_pub=""
pq_now=""

while (($# > 0)); do
    case "$1" in
        --candidate-dir)
            (($# >= 2)) || usage
            candidate_directory="$2"
            shift 2
            ;;
        --package-signature)
            (($# >= 2)) || usage
            package_signature="$2"
            shift 2
            ;;
        --finalization-receipt)
            (($# >= 2)) || usage
            finalization_receipt="$2"
            shift 2
            ;;
        --source-checkout)
            (($# >= 2)) || usage
            source_checkout="$2"
            shift 2
            ;;
        --clearance)
            (($# >= 2)) || usage
            clearance="$2"
            shift 2
            ;;
        --receipt)
            (($# >= 2)) || usage
            publication_receipt="$2"
            shift 2
            ;;
        --pq-trust-bundle)
            (($# >= 2)) || usage
            pq_trust_bundle="$2"
            shift 2
            ;;
        --pq-policy)
            (($# >= 2)) || usage
            pq_policy="$2"
            shift 2
            ;;
        --pq-transition)
            (($# >= 2)) || usage
            pq_transitions+=("$2")
            shift 2
            ;;
        --pq-offer)
            (($# >= 2)) || usage
            pq_offer="$2"
            shift 2
            ;;
        --pq-signer-bin)
            (($# >= 2)) || usage
            pq_signer_bin="$2"
            shift 2
            ;;
        --pq-root-pub)
            (($# >= 2)) || usage
            pq_root_pub="$2"
            shift 2
            ;;
        --pq-now)
            (($# >= 2)) || usage
            pq_now="$2"
            shift 2
            ;;
        --require-pq)
            require_pq=true
            shift
            ;;
        --dry-run)
            dry_run=true
            shift
            ;;
        *) usage ;;
    esac
done
[[ -n "$candidate_directory" && -n "$package_signature" && -n "$finalization_receipt" && -n "$source_checkout" && -n "$clearance" && -n "$publication_receipt" ]] || usage

# Refuse partial post-quantum flag combinations before any origin call.
any_pq_flag=false
if [[ -n "$pq_trust_bundle" || -n "$pq_policy" || -n "$pq_offer" || -n "$pq_signer_bin" || -n "$pq_root_pub" || -n "$pq_now" || ${#pq_transitions[@]} -gt 0 ]]; then
    any_pq_flag=true
fi
if [[ -n "$pq_now" ]]; then
    $loopback_test_mode ||
        die "pq-now-forbidden: --pq-now is permitted only in full loopback fixture mode"
    [[ "$pq_now" =~ ^[0-9]+$ ]] ||
        die "pq-flags-invalid: --pq-now must be unsigned Unix seconds"
fi
pq_enabled=false
if $any_pq_flag; then
    if [[ -z "$pq_trust_bundle" || -z "$pq_policy" || -z "$pq_offer" || -z "$pq_signer_bin" || -z "$pq_root_pub" ]]; then
        die "pq-flags-incomplete: supply --pq-trust-bundle, --pq-policy, --pq-offer, --pq-signer-bin, and --pq-root-pub together"
    fi
    pq_enabled=true
elif $require_pq; then
    die "pq-required: --require-pq set without post-quantum inputs"
fi

required_tools=(awk cargo cat cmp cp curl date dirname find git grep jq minisign mkdir mktemp mv python3 realpath rm sha1sum sha256sum sort tr unzip wc)
$dry_run || required_tools+=(aws)
for tool in "${required_tools[@]}"; do
    command -v "$tool" >/dev/null 2>&1 || die "required release tool is unavailable: $tool"
done

# Verify pinned production ML-DSA-65 root public key digest BEFORE any credential
# check, git inspection, lock, or origin IO (including --dry-run).
if $pq_enabled; then
    [[ -f "$pq_root_pub" && ! -L "$pq_root_pub" ]] ||
        die "pq-input-invalid: $pq_root_pub must be a regular non-symlink file"
    [[ "$(wc -c < "$pq_root_pub" | tr -d ' ')" == "$PQ_ROOT_PUB_BYTES" ]] ||
        die "pq-input-invalid: --pq-root-pub must be exactly $PQ_ROOT_PUB_BYTES bytes"
    if ! $loopback_test_mode; then
        pq_root_pub_sha256="$(sha256sum "$pq_root_pub" | awk '{print $1}')"
        [[ "$pq_root_pub_sha256" == "$PQ_PRODUCTION_ROOT_PUB_SHA256" ]] ||
            die "pq-root-pin-mismatch: --pq-root-pub SHA-256 ($pq_root_pub_sha256) does not match pinned production root ($PQ_PRODUCTION_ROOT_PUB_SHA256); non-production roots require full loopback fixture mode"
    fi
fi

if ! $dry_run; then
    if ! $loopback_test_mode; then
        [[ "$R2_ACCOUNT_ID" =~ ^[0-9a-f]{32}$ ]] || die "origin-auth-missing: SOLSTONE_R2_ACCOUNT_ID must be lowercase 32-hex"
    fi
    [[ -n "${AWS_ACCESS_KEY_ID:-}" ]] || die "origin-auth-missing: AWS_ACCESS_KEY_ID is required"
    [[ -n "${AWS_SECRET_ACCESS_KEY:-}" ]] || die "origin-auth-missing: AWS_SECRET_ACCESS_KEY is required"
    export AWS_EC2_METADATA_DISABLED=true
fi

script_directory="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
tooling_root="$(git -C "$script_directory" rev-parse --show-toplevel 2>/dev/null)" ||
    die "publisher is not inside a Git worktree"
tooling_commit="$(git -C "$tooling_root" rev-parse HEAD)" ||
    die "publisher tooling commit is unavailable"
[[ -z "$(git -C "$tooling_root" status --porcelain=v1 --untracked-files=all)" ]] ||
    die "tooling-unbound: publisher checkout must be clean"

[[ -d "$candidate_directory" && ! -L "$candidate_directory" ]] ||
    die "candidate-set-invalid: candidate directory must be a real directory"
candidate_directory="$(realpath "$candidate_directory")" ||
    die "candidate-set-invalid: candidate directory could not be resolved"

[[ -f "$finalization_receipt" && ! -L "$finalization_receipt" ]] ||
    die "candidate-set-invalid: finalization receipt must be one regular file"
finalization_receipt="$(realpath "$finalization_receipt")" ||
    die "candidate-set-invalid: finalization receipt could not be resolved"

[[ -f "$clearance" && ! -L "$clearance" ]] ||
    die "clearance-invalid: clearance must be one regular file"
clearance="$(realpath "$clearance")" || die "clearance-invalid: clearance could not be resolved"

[[ -d "$source_checkout" && ! -L "$source_checkout" ]] ||
    die "source-unbound: source checkout must be a real directory"
source_checkout="$(realpath "$source_checkout")" || die "source-unbound: source checkout could not be resolved"
source_root="$(git -C "$source_checkout" rev-parse --show-toplevel 2>/dev/null)" ||
    die "source-unbound: source checkout is not a Git worktree"
source_root="$(realpath "$source_root")"
[[ "$source_root" == "$source_checkout" ]] ||
    die "source-unbound: source checkout must name the worktree root"

changelog_file="$source_root/CHANGELOG.md"
[[ -f "$changelog_file" && ! -L "$changelog_file" ]] ||
    die "changelog-missing: $changelog_file must be a regular file"
changelog_key="$PREFIX/CHANGELOG.md"

mapfile -d '' -t manifests < <(
    find "$candidate_directory" -mindepth 1 -maxdepth 1 -type f \
        -name 'solstone-windows-*-pc-windows-msvc.rust-release-manifest.json' -print0
)
((${#manifests[@]} == 1)) ||
    die "candidate-set-invalid: candidate must contain exactly one companion manifest"
manifest="${manifests[0]}"

version="$(jq -er '.version' "$manifest")" || die "candidate-set-invalid: manifest version is unavailable"
source_commit="$(jq -er '.source_commit' "$manifest")" || die "candidate-set-invalid: manifest source commit is unavailable"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "candidate-set-invalid: version must be strict SemVer"
[[ "$source_commit" =~ ^[0-9a-f]{40}$ ]] || die "candidate-set-invalid: source commit must be lowercase 40-hex"

manifest_name="solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json"
[[ "${manifest##*/}" == "$manifest_name" ]] || die "candidate-set-invalid: companion manifest basename is unexpected"
full="Solstone-$version-full.nupkg"
delta="Solstone-$version-delta.nupkg"
portable="Solstone-win-Portable.zip"
setup="solstone-setup-$version.exe"
assets="assets.win.json"
releases="releases.win.json"
release_index="RELEASES"
has_delta=false
if [[ -f "$candidate_directory/$delta" && ! -L "$candidate_directory/$delta" ]]; then
    has_delta=true
fi
expected_names=("$assets" "$release_index" "$releases" "$full" "$setup" "$portable" "$manifest_name")
$has_delta && expected_names+=("$delta")
mapfile -t expected_names < <(printf '%s\n' "${expected_names[@]}" | sort)

actual_names=()
while IFS= read -r -d '' path; do
    [[ -f "$path" && ! -L "$path" ]] || die "candidate-set-invalid: candidate entries must be regular files"
    actual_names+=("${path##*/}")
done < <(find "$candidate_directory" -mindepth 1 -maxdepth 1 -print0 | sort -z)
((${#actual_names[@]} == ${#expected_names[@]})) ||
    die "candidate-set-invalid: candidate file set is incomplete or unlisted"
for index in "${!expected_names[@]}"; do
    [[ "${actual_names[$index]}" == "${expected_names[$index]}" ]] ||
        die "candidate-set-invalid: candidate file set is incomplete or unlisted"
done

expected_artifact_count=6
expected_candidate_count=7
if $has_delta; then
    expected_artifact_count=7
    expected_candidate_count=8
fi
jq -e --arg version "$version" --arg source "$source_commit" \
    --argjson expected_artifact_count "$expected_artifact_count" '
    .schema_version == 1 and .product == "solstone-windows" and
    .version == $version and .source_commit == $source and .source_dirty == false and
    .target.triple == "x86_64-pc-windows-msvc" and
    .native_tools.signing_mode == "signed-verified" and
    (.artifacts | type) == "array" and (.artifacts | length) == $expected_artifact_count
' "$manifest" >/dev/null || die "candidate-set-invalid: companion manifest does not describe one signed Windows candidate"

manifest_sha256="$(sha256sum "$manifest" | awk '{print $1}')"
jq -e --arg version "$version" --arg source "$source_commit" --arg manifest_name "$manifest_name" \
    --arg manifest_sha "$manifest_sha256" --argjson expected_candidate_count "$expected_candidate_count" '
    .schema == "solstone.rust-release-finalization.v2" and
    .product == "solstone-windows" and .version == $version and .target == "x86_64-pc-windows-msvc" and
    .source_commit == $source and .candidate.file_count == $expected_candidate_count and .signing_mode == "signed-verified" and
    .companion_manifest.filename == $manifest_name and .companion_manifest.sha256 == $manifest_sha
' "$finalization_receipt" >/dev/null || die "candidate-set-invalid: finalization receipt does not bind this signed candidate"

manifest_artifact_names="$(jq -er '.artifacts[].path' "$manifest" | sort)" ||
    die "candidate-set-invalid: manifest artifact names are unavailable"
expected_artifact_name_array=("$assets" "$release_index" "$releases" "$full" "$setup" "$portable")
$has_delta && expected_artifact_name_array+=("$delta")
expected_artifact_names="$(printf '%s\n' "${expected_artifact_name_array[@]}" | sort)"
[[ "$manifest_artifact_names" == "$expected_artifact_names" ]] ||
    die "candidate-set-invalid: manifest artifact set is incomplete or unlisted"

while IFS=$'\t' read -r name expected_sha expected_bytes; do
    [[ "$name" =~ ^[A-Za-z0-9][A-Za-z0-9._+-]*$ ]] || die "candidate-set-invalid: invalid artifact name"
    file="$candidate_directory/$name"
    observed_sha="$(sha256sum "$file" | awk '{print $1}')"
    observed_bytes="$(wc -c < "$file" | tr -d ' ')"
    [[ "$observed_sha" == "$expected_sha" && "$observed_bytes" == "$expected_bytes" ]] ||
        die "digest-mismatch: $name differs from the companion manifest"
done < <(jq -r '.artifacts[] | [.path, .sha256, (.bytes | tostring)] | @tsv' "$manifest")

stage_root="$(mktemp -d "${TMPDIR:-/tmp}/$PRODUCT-publish-origin.XXXXXX")"
lock_held=false
lock_etag=""
lock_available_file="$stage_root/publication-lock-available.json"
cleanup() {
    local status=$?
    trap - EXIT HUP INT TERM
    if $lock_held && [[ -s "$lock_available_file" && -n "$lock_etag" ]]; then
        lock_held=false
        if ! aws s3api put-object --endpoint-url "$R2_ENDPOINT" --region auto \
            --bucket "$BUCKET" --key "$PUBLICATION_LOCK_KEY" --body "$lock_available_file" \
            --if-match "$lock_etag" --content-type "application/json" --cache-control "no-cache" >/dev/null 2>&1; then
            printf 'windows release origin publisher: publication lock retained after failure; inspect %s before recovery\n' \
                "$PUBLICATION_LOCK_KEY" >&2
        fi
    fi
    rm -rf -- "$stage_root"
    exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

signature_name="$full.minisig"
signature_snapshot="$stage_root/$signature_name"
release_public_key="$tooling_root/packaging/keys/solstone-release.pub"
[[ -f "$package_signature" && ! -L "$package_signature" &&
   -f "$release_public_key" && ! -L "$release_public_key" ]] ||
    die "package-signature-invalid: a regular detached signature and compiled release pin are required"
[[ "$(wc -c < "$package_signature")" -le 4096 ]] ||
    die "package-signature-invalid: detached signature exceeds the size limit"
cp -- "$package_signature" "$signature_snapshot" || die "package-signature-invalid: could not snapshot signature"
minisign -V -H -m "$candidate_directory/$full" -x "$signature_snapshot" -p "$release_public_key" \
    > "$stage_root/package-signature.log" 2>&1 ||
    die "package-signature-invalid: full package did not verify against the compiled release pin"
python3 - "$signature_snapshot" "$full" <<'PY' || die "package-signature-invalid: detached signature trusted comment must equal 'package $full'"
import sys
sig_path, expected_file = sys.argv[1], sys.argv[2]
with open(sig_path, "rb") as fh:
    raw = fh.read()
try:
    text = raw.decode("utf-8")
except UnicodeDecodeError:
    sys.exit(1)
lines = text.splitlines()
if len(lines) != 4:
    sys.exit(1)
if lines[2] != f"trusted comment: package {expected_file}":
    sys.exit(1)
PY
signature_sha256="$(sha256sum "$signature_snapshot" | awk '{print $1}')"

publication_file() {
    case "$1" in
        "$signature_name") printf '%s\n' "$signature_snapshot" ;;
        rust-release-finalization.json) printf '%s\n' "$finalization_receipt" ;;
        *) printf '%s/%s\n' "$candidate_directory" "$1" ;;
    esac
}

expected_executable_sha="$(jq -er '.packaged_executable.sha256' "$finalization_receipt")" ||
    die "candidate-set-invalid: packaged executable digest is unavailable"
expected_executable_bytes="$(jq -er '.packaged_executable.bytes' "$finalization_receipt")" ||
    die "candidate-set-invalid: packaged executable size is unavailable"
unzip -p "$candidate_directory/$full" 'lib/app/solstone-windows-app.exe' > "$stage_root/nupkg-app.exe" ||
    die "candidate-set-invalid: full package does not contain the app executable"
unzip -p "$candidate_directory/$portable" 'current/solstone-windows-app.exe' > "$stage_root/portable-app.exe" ||
    die "candidate-set-invalid: portable package does not contain the app executable"
for executable in "$stage_root/nupkg-app.exe" "$stage_root/portable-app.exe"; do
    [[ "$(sha256sum "$executable" | awk '{print $1}')" == "$expected_executable_sha" &&
        "$(wc -c < "$executable" | tr -d ' ')" == "$expected_executable_bytes" ]] ||
        die "digest-mismatch: packaged executable differs from finalization receipt"
done

full_sha256_lower="$(sha256sum "$candidate_directory/$full" | awk '{print $1}')"
full_bytes="$(wc -c < "$candidate_directory/$full" | tr -d ' ')"

release_full_sha1="$(sha1sum "$candidate_directory/$full" | awk '{print toupper($1)}')"
release_entry_found=false
while IFS= read -r release_entry || [[ -n "$release_entry" ]]; do
    release_entry="${release_entry#$'\xef\xbb\xbf'}"
    if [[ "$release_entry" == "$release_full_sha1 $full $full_bytes" ]]; then
        release_entry_found=true
    fi
done < "$candidate_directory/$release_index"
$release_entry_found || die "candidate-set-invalid: RELEASES does not name the exact current full package"

jq -e --arg version "$version" --arg full "$full" --arg delta "$delta" \
    --argjson has_delta "$has_delta" \
    --arg full_sha "${full_sha256_lower^^}" \
    --arg delta_sha "$(if $has_delta; then sha256sum "$candidate_directory/$delta" | awk '{print toupper($1)}'; fi)" \
    --argjson full_bytes "$full_bytes" \
    --argjson delta_bytes "$(if $has_delta; then wc -c < "$candidate_directory/$delta"; else printf 0; fi)" '
    ([.Assets[] | select(.Version == $version and .Type == "Full" and .FileName == $full and .SHA256 == $full_sha and .Size == $full_bytes)] | length) == 1 and
    (if $has_delta then
        ([.Assets[] | select(.Version == $version and .Type == "Delta" and .FileName == $delta and .SHA256 == $delta_sha and .Size == $delta_bytes)] | length) == 1
     else
        ([.Assets[] | select(.Version == $version and .Type == "Delta")] | length) == 0
     end)
' "$candidate_directory/$releases" >/dev/null ||
    die "candidate-set-invalid: releases.win.json does not bind the exact current packages"

jq -e --arg version "$version" --arg full "$full" --arg delta "$delta" --arg portable "$portable" --arg setup "$setup" \
    --argjson has_delta "$has_delta" '
    (map([.RelativeFileName, .Type]) | sort) == (([
        [$portable, "Portable"], [$setup, "Installer"], [$full, "Full"]
    ] + (if $has_delta then [[$delta, "Delta"]] else [] end)) | sort)
' "$candidate_directory/$assets" >/dev/null ||
    die "candidate-set-invalid: assets.win.json does not name the exact current artifacts"

[[ -z "$(git -C "$source_root" status --porcelain=v1 --untracked-files=all)" ]] ||
    die "source-unbound: source checkout must be clean"
[[ "$(git -C "$source_root" rev-parse HEAD)" == "$source_commit" ]] ||
    die "source-unbound: source checkout HEAD differs from the companion manifest"
source_version="$(cargo run --manifest-path "$source_root/Cargo.toml" --locked -q -p xtask -- version-gate --root "$source_root")" ||
    die "source-unbound: source version gate failed"
[[ "$source_version" == "$version" ]] || die "source-unbound: source version differs from the candidate"

jq -e --arg version "$version" --arg source "$source_commit" --arg manifest "$manifest_sha256" '
    .schema == "solstone.windows.origin-clearance.v1" and .decision == "publish" and
    .product == "solstone-windows" and .channel == "release" and
    .version == $version and .source_commit == $source and
    .companion_manifest_sha256 == $manifest and
    (.recorded_founder_clearance | type) == "string" and (.recorded_founder_clearance | length) > 0
' "$clearance" >/dev/null || die "clearance-invalid: recorded clearance does not authorize this exact candidate and release channel"

# ── Local post-quantum validation (before any origin call) ───────────────────

pq_now_args=()
[[ -n "$pq_now" ]] && pq_now_args=(--now "$pq_now")

pq_staged_dir="$stage_root/pq-staged"
pq_policy_sha256=""
pq_offer_sha256=""
pq_trust_sha256=""
pq_transition_shas=()
cand_root_gen=""
cand_policy_gen=""
cand_root_kid=""
cand_offer_seq=""
cand_offer_expires=""

inspect_offer_cbor() {
    local offer_file="$1" exp_version="$2" exp_full="$3" exp_bytes="$4" exp_sha="$5"
    python3 - "$offer_file" "$exp_version" "$exp_full" "$exp_bytes" "$exp_sha" "$PQ_PRODUCT" "$PQ_LANE" "$PQ_KIND" "$PQ_ARCH" <<'PY'
import sys

offer_path, exp_ver, exp_full, exp_bytes_s, exp_sha, exp_prod, exp_lane, exp_kind, exp_arch = sys.argv[1:]
exp_bytes = int(exp_bytes_s)
data = open(offer_path, "rb").read()

class CborReader:
    def __init__(self, buf):
        self.buf = buf
        self.pos = 0
    def take(self, n):
        if self.pos + n > len(self.buf):
            raise ValueError("truncated")
        out = self.buf[self.pos:self.pos + n]
        self.pos += n
        return out
    def arg(self, info):
        if info < 24:
            return info
        if info == 24:
            return self.take(1)[0]
        if info == 25:
            return int.from_bytes(self.take(2), "big")
        if info == 26:
            return int.from_bytes(self.take(4), "big")
        if info == 27:
            return int.from_bytes(self.take(8), "big")
        raise ValueError("indefinite or reserved")
    def read(self, depth=0):
        if depth > 16:
            raise ValueError("too deep")
        b = self.take(1)[0]
        major, info = b >> 5, b & 0x1f
        if major == 7:
            raise ValueError("simple/float forbidden")
        n = self.arg(info)
        if major == 0:
            return n
        if major == 1:
            return -1 - n
        if major == 2:
            return self.take(n)
        if major == 3:
            return self.take(n).decode("utf-8")
        if major == 4:
            return [self.read(depth + 1) for _ in range(n)]
        if major == 5:
            out = {}
            for _ in range(n):
                k = self.read(depth + 1)
                if k in out:
                    raise ValueError("duplicate key")
                out[k] = self.read(depth + 1)
            return out
        if major == 6:
            return ("tag", n, self.read(depth + 1))
        raise ValueError("bad major")

def decode_one(buf):
    r = CborReader(buf)
    val = r.read()
    if r.pos != len(buf):
        raise ValueError("trailing bytes")
    return val

outer = decode_one(data)
if not (isinstance(outer, tuple) and outer[0] == "tag" and outer[1] == 18):
    raise SystemExit("offer is not tagged COSE_Sign1")
arr = outer[2]
if not (isinstance(arr, list) and len(arr) == 4 and isinstance(arr[2], (bytes, bytearray))):
    raise SystemExit("invalid COSE_Sign1 array")
payload = decode_one(arr[2])
if not isinstance(payload, dict):
    raise SystemExit("offer payload is not a map")
if payload.get("product") != exp_prod or payload.get("lane") != exp_lane:
    raise SystemExit("offer product/lane mismatch")
rel = payload.get("release")
if not isinstance(rel, dict) or rel.get("revision") != 0 or rel.get("coordinate") != exp_ver:
    raise SystemExit("offer release revision/coordinate mismatch")
if payload.get("advisories") != []:
    raise SystemExit("offer advisories must be empty")
targets = payload.get("targets")
if not (isinstance(targets, list) and len(targets) == 1 and isinstance(targets[0], dict)):
    raise SystemExit("offer must carry exactly one target")
t = targets[0]
exp_path = f"solstone-windows/{exp_full}"
if t.get("path") != exp_path:
    raise SystemExit(f"unexpected target path: {t.get('path')!r}")
if t.get("kind") != exp_kind:
    raise SystemExit(f"unexpected target kind: {t.get('kind')!r}")
if t.get("arch") != exp_arch:
    raise SystemExit(f"unexpected target arch: {t.get('arch')!r}")
if t.get("length") != exp_bytes:
    raise SystemExit(f"unexpected target length: {t.get('length')!r}")
sha = t.get("sha256")
if not isinstance(sha, (bytes, bytearray)) or sha.hex() != exp_sha:
    raise SystemExit("unexpected target sha256")
PY
}

if $pq_enabled; then
    [[ -f "$pq_signer_bin" && -x "$pq_signer_bin" ]] ||
        die "pq-input-invalid: --pq-signer-bin must be an executable file"
    pq_signer_bin="$(realpath "$pq_signer_bin")" || die "pq-input-invalid: could not resolve --pq-signer-bin"
    for f in "$pq_trust_bundle" "$pq_policy" "$pq_offer" "$pq_root_pub"; do
        [[ -f "$f" && ! -L "$f" ]] || die "pq-input-invalid: $f must be a regular non-symlink file"
    done
    pq_trust_bundle="$(realpath "$pq_trust_bundle")"
    pq_policy="$(realpath "$pq_policy")"
    pq_offer="$(realpath "$pq_offer")"
    pq_root_pub="$(realpath "$pq_root_pub")"
    [[ "$(wc -c < "$pq_root_pub" | tr -d ' ')" == "$PQ_ROOT_PUB_BYTES" ]] ||
        die "pq-input-invalid: --pq-root-pub must be exactly $PQ_ROOT_PUB_BYTES bytes"

    resolved_transitions=()
    bundle_transition_args=()
    for tr_file in "${pq_transitions[@]}"; do
        [[ -f "$tr_file" && ! -L "$tr_file" ]] ||
            die "pq-input-invalid: transition $tr_file must be a regular non-symlink file"
        tr_file="$(realpath "$tr_file")"
        resolved_transitions+=("$tr_file")
        bundle_transition_args+=(--transition "$tr_file")
        pq_transition_shas+=("$(sha256sum "$tr_file" | awk '{print $1}')")
    done
    pq_transitions=("${resolved_transitions[@]}")

    # Reconstruct trust bundle deterministically and require exact byte equality.
    rebuilt_trust="$stage_root/rebuilt-trust.cbor"
    "$pq_signer_bin" bundle --policy "$pq_policy" "${bundle_transition_args[@]}" \
        --root-pub "$pq_root_pub" "${pq_now_args[@]}" --out "$rebuilt_trust" \
        >"$stage_root/pq-bundle.json" 2>"$stage_root/pq-bundle.err" ||
        die "pq-bundle-invalid: $(cat "$stage_root/pq-bundle.err")"
    cmp -s "$rebuilt_trust" "$pq_trust_bundle" ||
        die "pq-bundle-mismatch: --pq-trust-bundle does not match deterministic bundle of --pq-policy and --pq-transition inputs"

    # Prepare single-package staged layout for signer verification.
    mkdir -p "$pq_staged_dir/$PREFIX"
    cp -- "$candidate_directory/$full" "$pq_staged_dir/$PREFIX/$full"
    cp -- "$signature_snapshot" "$pq_staged_dir/$PREFIX/$signature_name"

    cand_verify_json="$stage_root/pq-cand-verify.json"
    "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$pq_trust_bundle" \
        --offer "$pq_offer" --product "$PQ_PRODUCT" --lane "$PQ_LANE" \
        --staged "$pq_staged_dir" "${pq_now_args[@]}" \
        >"$cand_verify_json" 2>"$stage_root/pq-cand-verify.err" ||
        die "pq-offer-invalid: $(cat "$stage_root/pq-cand-verify.err")"

    jq -e --arg version "$version" '
        .result == "accepted" and
        .offer.targets == 1 and
        .offer.coordinate == $version and
        .offer.advisory_sequence == null
    ' "$cand_verify_json" >/dev/null ||
        die "pq-offer-invalid: offer verification report does not match single-target release $version"

    inspect_offer_cbor "$pq_offer" "$version" "$full" "$full_bytes" "$full_sha256_lower" ||
        die "pq-offer-invalid: offer CBOR target kind/arch/digest check failed"

    cand_root_gen="$(jq -er '.root_generation' "$cand_verify_json")"
    cand_policy_gen="$(jq -er '.policy_generation' "$cand_verify_json")"
    cand_root_kid="$(jq -er '.root_kid' "$cand_verify_json")"
    cand_offer_seq="$(jq -er '.offer.sequence' "$cand_verify_json")"
    cand_offer_expires="$(jq -er '.offer.expires' "$cand_verify_json")"
    pq_policy_sha256="$(sha256sum "$pq_policy" | awk '{print $1}')"
    pq_offer_sha256="$(sha256sum "$pq_offer" | awk '{print $1}')"
    pq_trust_sha256="$(sha256sum "$pq_trust_bundle" | awk '{print $1}')"
fi

# ── Transport helpers ────────────────────────────────────────────────────────

content_type_for() {
    case "$1" in
        *.cose) echo "application/cose" ;;
        *.cbor) echo "application/cbor" ;;
        *.json) echo "application/json" ;;
        *.zip) echo "application/zip" ;;
        RELEASES) echo "text/plain; charset=utf-8" ;;
        CHANGELOG.md) echo "text/plain; charset=utf-8" ;;
        *) echo "application/octet-stream" ;;
    esac
}

public_curl_get() {
    local url="$1" destination="$2"
    if $origin_is_loopback; then
        curl --proto '=http' --connect-timeout 15 --max-time 120 -fsS "$url" -o "$destination"
    else
        curl --proto '=https' --tlsv1.2 --connect-timeout 15 --max-time 120 -fsS "$url" -o "$destination"
    fi
}

# Probe public offer.cose for --dry-run activation enforcement.
# Returns 0 if HTTP 404 (confirmed absent), dies on 200 (pq-required) or any non-404 status.
probe_public_offer_absent() {
    local url="$ORIGIN_URL/$PQ_OFFER_KEY"
    local probe_body="$stage_root/probe-offer.body"
    local http_code=""
    local -a proto_args=(--proto '=https' --tlsv1.2)
    $origin_is_loopback && proto_args=(--proto '=http')
    http_code="$(curl "${proto_args[@]}" --connect-timeout 15 --max-time 30 -sS \
        -o "$probe_body" -w '%{http_code}' "$url")" ||
        die "origin-unreachable: could not probe $PQ_OFFER_KEY during dry-run"
    if [[ "$http_code" == "404" ]]; then
        rm -f "$probe_body"
        return 0
    fi
    rm -f "$probe_body"
    if [[ "$http_code" == "200" ]]; then
        die "pq-required: $PQ_OFFER_KEY is already active on origin; post-quantum inputs are required"
    fi
    die "origin-unreachable: probing $PQ_OFFER_KEY returned HTTP $http_code (expected 404 for absent)"
}

remote_get() {
    local key="$1" destination="$2" log="$stage_root/r2-get.log"
    REMOTE_GET_ETAG=""
    if aws s3api get-object --endpoint-url "$R2_ENDPOINT" --region auto \
        --bucket "$BUCKET" --key "$key" "$destination" >"$log" 2>&1; then
        REMOTE_GET_ETAG="$(jq -er '.ETag | select(type == "string" and length > 0)' "$log")" ||
            die "origin-unreachable: $key did not return an ETag"
        return 0
    fi
    if grep -Eq 'NoSuchKey|\(404\)|status code: 404|Not Found' "$log"; then
        rm -f "$destination"
        return 1
    fi
    cat "$log" >&2
    die "origin-unreachable: could not read $key"
}

# A successful If-None-Match:* PUT is the create-only boundary. Exit 3 means a
# concurrent writer won; callers must fetch and compare the committed bytes.
remote_put_create_only() {
    local key="$1" file="$2" cache_control="$3" log="$stage_root/r2-create.log"
    if aws s3api put-object --endpoint-url "$R2_ENDPOINT" --region auto \
        --bucket "$BUCKET" --key "$key" --body "$file" --if-none-match '*' \
        --content-type "$(content_type_for "${key##*/}")" --cache-control "$cache_control" >"$log" 2>&1; then
        return 0
    fi
    if grep -Eq 'PreconditionFailed|ConditionalRequestConflict|status code: (409|412)' "$log"; then
        return 3
    fi
    cat "$log" >&2
    die "origin-unreachable: could not create $key"
}

# Mutable promotion is compare-and-swap against the ETag (or absence) captured
# before any upload. Exit 3 means another publisher changed the channel after
# this process validated it; the caller must abort and restart from a new
# snapshot rather than overwrite that winner.
remote_put_if_snapshot() {
    local key="$1" file="$2" present="$3" etag="$4" cache_control="${5:-no-cache}"
    local log="$stage_root/r2-promote.log"
    local -a condition
    if [[ "$present" == 1 ]]; then
        condition=(--if-match "$etag")
    else
        condition=(--if-none-match '*')
    fi
    if aws s3api put-object --endpoint-url "$R2_ENDPOINT" --region auto \
        --bucket "$BUCKET" --key "$key" --body "$file" "${condition[@]}" \
        --content-type "$(content_type_for "${key##*/}")" --cache-control "$cache_control" >"$log" 2>&1; then
        return 0
    fi
    if grep -Eq 'PreconditionFailed|ConditionalRequestConflict|status code: (409|412)' "$log"; then
        return 3
    fi
    cat "$log" >&2
    die "origin-unreachable: could not promote $key"
}

# ── Positive pre-bridge provenance verification (when PQ flags omitted) ──────

verify_positive_pre_bridge_provenance() {
    local compiled_pin="$tooling_root/packaging/keys/update-pq-root.pub"
    [[ -f "$compiled_pin" && ! -L "$compiled_pin" && "$(wc -c < "$compiled_pin" | tr -d ' ')" == "$PQ_ROOT_PUB_BYTES" ]] ||
        die "pq-required: compiled root pin $compiled_pin is missing or malformed; cannot verify pre-bridge provenance"
    if ! $loopback_test_mode; then
        local compiled_pin_sha
        compiled_pin_sha="$(sha256sum "$compiled_pin" | awk '{print $1}')"
        [[ "$compiled_pin_sha" == "$PQ_PRODUCTION_ROOT_PUB_SHA256" ]] ||
            die "pq-root-pin-mismatch: compiled root pin $compiled_pin SHA-256 ($compiled_pin_sha) does not match pinned production root ($PQ_PRODUCTION_ROOT_PUB_SHA256)"
    fi

    if jq -e '.pq_update_bridge == true' "$finalization_receipt" >/dev/null 2>&1; then
        die "pq-required: finalization receipt declares post-quantum update bridge capability"
    fi

    # Inspect the exact bound source_commit inside source_root (never working-tree files).
    for required_file in \
        "src-tauri/src/update_feed.rs" \
        "crates/pl-transport-win/src/release_signature.rs" \
        "packaging/keys/solstone-release.pub"; do
        git -C "$source_root" cat-file -e "$source_commit:$required_file" 2>/dev/null ||
            die "pq-required: source commit $source_commit lacks pre-bridge marker $required_file (unclassified candidate)"
    done
    if git -C "$source_root" cat-file -e "$source_commit:packaging/keys/update-pq-root.pub" 2>/dev/null; then
        die "pq-required: source commit $source_commit embeds packaging/keys/update-pq-root.pub (bridge candidate)"
    fi
    if git -C "$source_root" grep -q -E 'update_auth|update-auth/v1' "$source_commit" -- \
        src-tauri/src src-tauri/Cargo.toml crates/pl-transport-win/src crates/pl-transport-win/Cargo.toml 2>/dev/null; then
        die "pq-required: source commit $source_commit references post-quantum update_auth (bridge candidate)"
    fi

    # Inspect the real .nupkg ZIP directly via Python (independent of unzip on PATH)
    # and binary-scan lib/app/solstone-windows-app.exe for the raw 1,952-byte root pin
    # (which includes NUL and LF bytes).
    python3 - "$candidate_directory/$full" "$compiled_pin" "$expected_executable_sha" "$expected_executable_bytes" <<'PY' || die "pq-required: packaged executable failed pre-bridge verification"
import hashlib
import sys
import zipfile

nupkg_path, pin_path, exp_sha, exp_bytes_s = sys.argv[1:]
exp_bytes = int(exp_bytes_s)
pin = open(pin_path, "rb").read()
if len(pin) != 1952:
    sys.stderr.write("root pin must be 1952 bytes\n")
    sys.exit(1)

target_entry = "lib/app/solstone-windows-app.exe"
try:
    with zipfile.ZipFile(nupkg_path, "r") as zf:
        names = [info.filename for info in zf.infolist() if info.filename == target_entry]
        if len(names) != 1:
            sys.stderr.write(f"missing unique {target_entry} in {nupkg_path}\n")
            sys.exit(1)
        h = hashlib.sha256()
        total = 0
        overlap = len(pin) - 1
        tail = b""
        with zf.open(target_entry, "r") as fh:
            while True:
                chunk = fh.read(1 << 20)
                if not chunk:
                    break
                total += len(chunk)
                h.update(chunk)
                window = tail + chunk
                if pin in window:
                    sys.stderr.write("packaged executable embeds the compiled post-quantum root pin\n")
                    sys.exit(1)
                tail = window[-overlap:] if len(window) >= overlap else window
except zipfile.BadZipFile:
    sys.stderr.write(f"{nupkg_path} is not a valid ZIP archive\n")
    sys.exit(1)

if total != exp_bytes or h.hexdigest() != exp_sha:
    sys.stderr.write("packaged executable digest/size mismatch inside ZIP\n")
    sys.exit(1)
PY
}

# ── Shared trust & Linux activation snapshot evaluator ───────────────────────

LIVE_TRUST_FILE="$stage_root/live-trust.cbor"
LIVE_TRUST_ETAG=""
LIVE_LINUX_OFFER_FILE="$stage_root/live-linux-offer.cose"
LIVE_WIN_OFFER_FILE="$stage_root/live-win-offer.cose"
LIVE_OFFER_PRESENT=0
LIVE_OFFER_ETAG=""
LIVE_OFFER_SHA256=""
TRUST_ACTION=""
EFFECTIVE_TRUST=""
EFFECTIVE_ROOT_GEN=""
EFFECTIVE_POLICY_GEN=""
PROMOTE_RESULT=""
EXPECTED_PREVIOUS=""

evaluate_pq_origin_snapshot() {
    local phase="$1"
    rm -f "$LIVE_TRUST_FILE" "$LIVE_LINUX_OFFER_FILE" "$LIVE_WIN_OFFER_FILE"

    # Never initialize genesis trust.cbor from the Windows publisher.
    remote_get "$PQ_TRUST_KEY" "$LIVE_TRUST_FILE" ||
        die "pq-linux-not-active: $PQ_TRUST_KEY is absent on origin ($phase); shared trust must already be active"
    LIVE_TRUST_ETAG="$REMOTE_GET_ETAG"

    # Always require authenticated Linux activation on every PQ publish,
    # even when candidate trust.cbor equals live trust.cbor.
    remote_get "$PQ_LINUX_OFFER_KEY" "$LIVE_LINUX_OFFER_FILE" ||
        die "pq-linux-not-active: $PQ_LINUX_OFFER_KEY is absent on origin ($phase); authenticated Linux activation is required"

    local live_linux_json="$stage_root/live-linux-verify-$phase.json"
    "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$LIVE_TRUST_FILE" \
        --offer "$LIVE_LINUX_OFFER_FILE" --product "$PQ_LINUX_PRODUCT" --lane "$PQ_LANE" \
        "${pq_now_args[@]}" >"$live_linux_json" 2>"$stage_root/live-linux-verify-$phase.err" ||
        die "pq-linux-not-active: live origin trust bundle or Linux offer failed verification ($phase): $(cat "$stage_root/live-linux-verify-$phase.err")"

    local live_root_gen live_policy_gen
    live_root_gen="$(jq -er '.root_generation' "$live_linux_json")"
    live_policy_gen="$(jq -er '.policy_generation' "$live_linux_json")"

    if cmp -s "$LIVE_TRUST_FILE" "$pq_trust_bundle"; then
        TRUST_ACTION="skip"
        EFFECTIVE_TRUST="$LIVE_TRUST_FILE"
        EFFECTIVE_ROOT_GEN="$live_root_gen"
        EFFECTIVE_POLICY_GEN="$live_policy_gen"
    elif (( (live_root_gen > cand_root_gen && live_policy_gen >= cand_policy_gen) ||
            (live_root_gen >= cand_root_gen && live_policy_gen > cand_policy_gen) )); then
        # Live trust.cbor is strictly newer: verify candidate Windows offer against live trust.
        local cand_live_json="$stage_root/cand-under-live-$phase.json"
        "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$LIVE_TRUST_FILE" \
            --offer "$pq_offer" --product "$PQ_PRODUCT" --lane "$PQ_LANE" \
            --staged "$pq_staged_dir" "${pq_now_args[@]}" \
            >"$cand_live_json" 2>"$stage_root/cand-under-live-$phase.err" ||
            die "pq-trust-incompatible: candidate offer does not verify under newer live trust bundle ($phase): $(cat "$stage_root/cand-under-live-$phase.err")"
        TRUST_ACTION="keep-live"
        EFFECTIVE_TRUST="$LIVE_TRUST_FILE"
        EFFECTIVE_ROOT_GEN="$live_root_gen"
        EFFECTIVE_POLICY_GEN="$live_policy_gen"
    elif (( (cand_root_gen > live_root_gen && cand_policy_gen >= live_policy_gen) ||
            (cand_root_gen >= live_root_gen && cand_policy_gen > live_policy_gen) )); then
        # Candidate trust.cbor is strictly newer: confirm live Linux offer stays valid under it.
        "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$pq_trust_bundle" \
            --offer "$LIVE_LINUX_OFFER_FILE" --product "$PQ_LINUX_PRODUCT" --lane "$PQ_LANE" \
            "${pq_now_args[@]}" >"$stage_root/linux-under-cand-$phase.json" \
            2>"$stage_root/linux-under-cand-$phase.err" ||
            die "pq-linux-regression: live Linux offer does not verify under candidate trust bundle ($phase): $(cat "$stage_root/linux-under-cand-$phase.err")"
        TRUST_ACTION="advance"
        EFFECTIVE_TRUST="$pq_trust_bundle"
        EFFECTIVE_ROOT_GEN="$cand_root_gen"
        EFFECTIVE_POLICY_GEN="$cand_policy_gen"
    elif (( cand_root_gen == live_root_gen && cand_policy_gen == live_policy_gen )); then
        die "policy-conflict: candidate trust.cbor differs from live trust.cbor at generation ($cand_root_gen, $cand_policy_gen)"
    else
        die "policy-rollback: candidate trust.cbor ($cand_root_gen, $cand_policy_gen) crosses live trust.cbor ($live_root_gen, $live_policy_gen)"
    fi

    # Single get-object snapshot of current Windows offer.cose (capturing body + ETag together).
    local current_arg
    if remote_get "$PQ_OFFER_KEY" "$LIVE_WIN_OFFER_FILE"; then
        LIVE_OFFER_PRESENT=1
        LIVE_OFFER_ETAG="$REMOTE_GET_ETAG"
        LIVE_OFFER_SHA256="$(sha256sum "$LIVE_WIN_OFFER_FILE" | awk '{print $1}')"
        current_arg="$LIVE_WIN_OFFER_FILE"
    else
        LIVE_OFFER_PRESENT=0
        LIVE_OFFER_ETAG=""
        LIVE_OFFER_SHA256=""
        current_arg="none"
    fi

    local promote_json="$stage_root/promote-check-$phase.json"
    "$pq_signer_bin" promote-check --root-pub "$pq_root_pub" --bundle "$EFFECTIVE_TRUST" \
        --product "$PQ_PRODUCT" --lane "$PQ_LANE" --candidate "$pq_offer" \
        --current "$current_arg" "${pq_now_args[@]}" \
        >"$promote_json" 2>"$stage_root/promote-check-$phase.err" ||
        die "pq-promote-refused: $(cat "$stage_root/promote-check-$phase.err")"

    PROMOTE_RESULT="$(jq -er '.result' "$promote_json")" ||
        die "pq-promote-refused: promote-check missing result field"
    [[ "$PROMOTE_RESULT" == "promote" || "$PROMOTE_RESULT" == "noop" ]] ||
        die "pq-promote-refused: unexpected promote-check result '$PROMOTE_RESULT'"
    EXPECTED_PREVIOUS="$(jq -r 'if .expected_previous == null then "" else .expected_previous end' "$promote_json")"

    if [[ "$LIVE_OFFER_PRESENT" == 1 ]]; then
        [[ "$EXPECTED_PREVIOUS" == "$LIVE_OFFER_SHA256" ]] ||
            die "pq-offer-conflict: expected_previous ($EXPECTED_PREVIOUS) does not match snapshotted $PQ_OFFER_KEY SHA-256 ($LIVE_OFFER_SHA256)"
    else
        [[ -z "$EXPECTED_PREVIOUS" ]] ||
            die "pq-offer-conflict: expected_previous ($EXPECTED_PREVIOUS) must be null when $PQ_OFFER_KEY is absent"
    fi
}

acquire_publication_lock() {
    local existing="$stage_root/publication-lock-existing.json"
    local held="$stage_root/publication-lock-held.json"
    local present etag put_status operation_id acquired_at
    operation_id="$(printf '%s\n' "$tooling_commit" "$source_commit" "$manifest_sha256" "$$" "$stage_root" | sha256sum | awk '{print $1}')"
    acquired_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    jq -n --arg product "$PRODUCT" --arg operation "$operation_id" --arg version "$version" \
        --arg source "$source_commit" --arg tooling "$tooling_commit" --arg acquired "$acquired_at" \
        '{schema:"solstone.origin-publication-lock.v1",state:"held",product:$product,
          operation_id:$operation,version:$version,source_commit:$source,tooling_commit:$tooling,
          acquired_at:$acquired}' > "$held" || die "publication-lock-invalid: could not render lock"
    jq -n --arg product "$PRODUCT" --arg operation "$operation_id" \
        '{schema:"solstone.origin-publication-lock.v1",state:"available",product:$product,
          released_operation_id:$operation}' > "$lock_available_file" ||
        die "publication-lock-invalid: could not render release state"

    if remote_get "$PUBLICATION_LOCK_KEY" "$existing"; then
        present=1
        etag="$REMOTE_GET_ETAG"
        jq -e --arg product "$PRODUCT" '
            .schema == "solstone.origin-publication-lock.v1" and .product == $product and
            .state == "available"
        ' "$existing" >/dev/null ||
            die "publication-lock-held: another publication owns $PUBLICATION_LOCK_KEY; do not clear it while that process may run"
    else
        present=0
        etag=""
    fi
    if remote_put_if_snapshot "$PUBLICATION_LOCK_KEY" "$held" "$present" "$etag"; then
        put_status=0
    else
        put_status=$?
    fi
    ((put_status != 3)) || die "publication-lock-raced: another publisher acquired the channel; rerun after it finishes"
    ((put_status == 0)) || die "publication-lock-unreachable: could not acquire publication lock"
    remote_get "$PUBLICATION_LOCK_KEY" "$existing" || die "publication-lock-lost: lock disappeared after acquisition"
    cmp -s "$existing" "$held" || die "publication-lock-lost: lock bytes changed after acquisition"
    lock_etag="$REMOTE_GET_ETAG"
    lock_held=true
    printf '  locked   %s\n' "$PUBLICATION_LOCK_KEY"
}

release_publication_lock() {
    local put_status
    lock_held=false
    if remote_put_if_snapshot "$PUBLICATION_LOCK_KEY" "$lock_available_file" 1 "$lock_etag"; then
        put_status=0
    else
        put_status=$?
    fi
    ((put_status != 3)) || die "publication-lock-lost: lock changed before release; manual inspection required"
    ((put_status == 0)) || die "publication-lock-unreachable: could not release publication lock"
    printf '  unlocked %s\n' "$PUBLICATION_LOCK_KEY"
}

checkpoint() {
    [[ "${SOLSTONE_ORIGIN_FAIL_AFTER:-}" == "$1" ]] || return 0
    die "injected-failure $1"
}

version_is_not_older() {
    local candidate="$1" existing="$2"
    local -a candidate_parts existing_parts
    local index
    IFS='.' read -r -a candidate_parts <<<"$candidate"
    IFS='.' read -r -a existing_parts <<<"$existing"
    for index in 0 1 2; do
        ((10#${candidate_parts[$index]} > 10#${existing_parts[$index]})) && return 0
        ((10#${candidate_parts[$index]} < 10#${existing_parts[$index]})) && return 1
    done
    return 0
}

put_immutable() {
    local key="$1" file="$2" remote="$stage_root/remote-object" create_status
    if remote_get "$key" "$remote"; then
        cmp -s "$remote" "$file" || die "object-immutable: $key already exists with different bytes"
        printf '  present  %s\n' "$key"
    else
        if remote_put_create_only "$key" "$file" "public, max-age=31536000, immutable"; then
            create_status=0
        else
            create_status=$?
        fi
        if ((create_status == 3)); then
            remote_get "$key" "$remote" || die "origin-conflict: $key disappeared after a concurrent create"
            cmp -s "$remote" "$file" || die "object-immutable: concurrent create committed different bytes at $key"
            printf '  present  %s (concurrent equal create)\n' "$key"
            rm -f "$remote"
            return 0
        fi
        ((create_status == 0)) || die "origin-unreachable: create-only PUT failed for $key"
        remote_get "$key" "$remote" || die "origin-unreachable: $key was absent after upload"
        cmp -s "$remote" "$file" || die "digest-mismatch: $key differs after upload"
        printf '  put      %s\n' "$key"
    fi
    rm -f "$remote"
}

put_mutable() {
    local key="$1" file="$2" remote="$stage_root/remote-object" promote_status
    if [[ "${MUTABLE_PRESENT[$key]}" == 1 ]] && cmp -s "${MUTABLE_SNAPSHOT[$key]}" "$file"; then
        printf '  present  %s\n' "$key"
    else
        if remote_put_if_snapshot "$key" "$file" "${MUTABLE_PRESENT[$key]}" "${MUTABLE_ETAG[$key]}" "no-cache"; then
            promote_status=0
        else
            promote_status=$?
        fi
        ((promote_status != 3)) ||
            die "origin-conflict: mutable promotion lost snapshot at $key; rerun from a fresh channel snapshot"
        ((promote_status == 0)) || die "origin-unreachable: conditional promotion failed for $key"
        remote_get "$key" "$remote" || die "origin-unreachable: $key was absent after upload"
        cmp -s "$remote" "$file" || die "digest-mismatch: $key differs after upload"
        printf '  put      %s\n' "$key"
    fi
    rm -f "$remote"
}

archive_names=("$signature_name" "${expected_names[@]}" "rust-release-finalization.json")
flat_immutable=("$signature_name" "$full" "$setup")
$has_delta && flat_immutable+=("$delta")
flat_mutable=("$portable" "$manifest_name" "$assets" "$release_index")

# ── Pre-bridge provenance & dry-run / preflight before any write or lock ─────

if $dry_run; then
    if ! $pq_enabled; then
        verify_positive_pre_bridge_provenance
        probe_public_offer_absent
    fi
    printf 'validated %s %s from source %s with tooling %s\n' "$PRODUCT" "$version" "$source_commit" "$tooling_commit"
    for name in "${archive_names[@]}"; do printf '  would publish %s/%s/v/%s/%s\n' "$ORIGIN_URL" "$PREFIX" "$version" "$name"; done
    for name in "${flat_immutable[@]}"; do printf '  would publish %s/%s/%s\n' "$ORIGIN_URL" "$PREFIX" "$name"; done
    if $pq_enabled; then
        printf '  would publish %s/%s/policies/%s.cose\n' "$ORIGIN_URL" "$PQ_PREFIX" "$pq_policy_sha256"
        for tr_sha in "${pq_transition_shas[@]}"; do
            printf '  would publish %s/%s/transitions/%s.cbor\n' "$ORIGIN_URL" "$PQ_PREFIX" "$tr_sha"
        done
        printf '  would publish %s/%s/offers/%s.cose\n' "$ORIGIN_URL" "$PQ_OFFER_PREFIX" "$pq_offer_sha256"
        printf '  would publish %s/%s\n' "$ORIGIN_URL" "$PQ_TRUST_KEY"
        printf '  would publish %s/%s\n' "$ORIGIN_URL" "$PQ_OFFER_KEY"
    fi
    for name in "${flat_mutable[@]}" "$FEED"; do printf '  would publish %s/%s/%s\n' "$ORIGIN_URL" "$PREFIX" "$name"; done
    printf '  would publish %s/%s\n' "$ORIGIN_URL" "$changelog_key"
    printf 'dry-run complete; no origin writes and no receipt written\n'
    exit 0
fi

# Preflight origin snapshot BEFORE acquire_publication_lock so every refusal makes 0 writes.
if $pq_enabled; then
    evaluate_pq_origin_snapshot "preflight"
else
    verify_positive_pre_bridge_provenance
    if remote_get "$PQ_OFFER_KEY" "$stage_root/preflight-win-offer.cose"; then
        die "pq-required: $PQ_OFFER_KEY is already active on origin; post-quantum inputs are required"
    fi
fi

printf 'validated %s %s from source %s with tooling %s\n' "$PRODUCT" "$version" "$source_commit" "$tooling_commit"

acquire_publication_lock

# Re-snapshot PQ pointers under the publication lock to close TOCTOU windows.
if $pq_enabled; then
    evaluate_pq_origin_snapshot "locked"
else
    if remote_get "$PQ_OFFER_KEY" "$stage_root/locked-win-offer.cose"; then
        die "pq-required: $PQ_OFFER_KEY became active on origin before publication; post-quantum inputs are required"
    fi
fi

declare -A MUTABLE_PRESENT MUTABLE_ETAG MUTABLE_SNAPSHOT
for name in "${flat_mutable[@]}" "$FEED"; do
    key="$PREFIX/$name"
    snapshot="$stage_root/snapshot-$name"
    MUTABLE_SNAPSHOT["$key"]="$snapshot"
    if remote_get "$key" "$snapshot"; then
        MUTABLE_PRESENT["$key"]=1
        MUTABLE_ETAG["$key"]="$REMOTE_GET_ETAG"
    else
        MUTABLE_PRESENT["$key"]=0
        MUTABLE_ETAG["$key"]=""
    fi
done

changelog_snapshot="$stage_root/snapshot-changelog"
MUTABLE_SNAPSHOT["$changelog_key"]="$changelog_snapshot"
if remote_get "$changelog_key" "$changelog_snapshot"; then
    MUTABLE_PRESENT["$changelog_key"]=1
    MUTABLE_ETAG["$changelog_key"]="$REMOTE_GET_ETAG"
else
    MUTABLE_PRESENT["$changelog_key"]=0
    MUTABLE_ETAG["$changelog_key"]=""
fi

current_feed="${MUTABLE_SNAPSHOT["$PREFIX/$FEED"]}"
if [[ "${MUTABLE_PRESENT["$PREFIX/$FEED"]}" == 1 ]]; then
    current_versions_file="$stage_root/current-versions"
    jq -er '.Assets | if type == "array" and length > 0 then .[].Version else error("invalid feed") end' "$current_feed" > "$current_versions_file" ||
        die "latest-invalid: current releases.win.json is malformed"
    mapfile -t current_versions < "$current_versions_file"
    highest_current="0.0.0"
    for current_version in "${current_versions[@]}"; do
        [[ "$current_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
            die "latest-invalid: current releases.win.json contains a non-release version"
        if version_is_not_older "$current_version" "$highest_current"; then
            highest_current="$current_version"
        fi
    done
    version_is_not_older "$version" "$highest_current" ||
        die "latest-refused: candidate $version is older than live $highest_current"
fi

# 1. Immutable native archive & public readback.
for name in "${archive_names[@]}"; do
    file="$(publication_file "$name")"
    put_immutable "$PREFIX/v/$version/$name" "$file"
    checkpoint "archive:$name"
done
checkpoint "archive"

for name in "${archive_names[@]}"; do
    file="$(publication_file "$name")"
    public_copy="$stage_root/public-archive-$name"
    public_curl_get "$ORIGIN_URL/$PREFIX/v/$version/$name" "$public_copy" ||
        die "origin-unreachable: public GET failed for v/$version/$name"
    cmp -s "$public_copy" "$file" ||
        die "digest-mismatch: public GET differs for v/$version/$name"
done
checkpoint "archive-public"

# 2. Immutable native flat artifacts & public readback.
for name in "${flat_immutable[@]}"; do
    put_immutable "$PREFIX/$name" "$(publication_file "$name")"
    checkpoint "immutable:$name"
done
checkpoint "immutable"

for name in "${flat_immutable[@]}"; do
    public_copy="$stage_root/public-immutable-$name"
    public_curl_get "$ORIGIN_URL/$PREFIX/$name" "$public_copy" ||
        die "origin-unreachable: public GET failed for $name"
    cmp -s "$public_copy" "$(publication_file "$name")" ||
        die "digest-mismatch: public GET differs for $name"
done
checkpoint "immutable-public"

# 3. Immutable post-quantum objects, shared trust.cbor CAS, then offer.cose CAS.
if $pq_enabled; then
    pq_immutable_keys=()
    pq_immutable_files=()
    if [[ "$TRUST_ACTION" != "keep-live" ]]; then
        policy_key="$PQ_PREFIX/policies/$pq_policy_sha256.cose"
        put_immutable "$policy_key" "$pq_policy"
        pq_immutable_keys+=("$policy_key")
        pq_immutable_files+=("$pq_policy")
        for idx in "${!pq_transitions[@]}"; do
            tr_key="$PQ_PREFIX/transitions/${pq_transition_shas[$idx]}.cbor"
            put_immutable "$tr_key" "${pq_transitions[$idx]}"
            pq_immutable_keys+=("$tr_key")
            pq_immutable_files+=("${pq_transitions[$idx]}")
        done
    fi
    offer_imm_key="$PQ_OFFER_PREFIX/offers/$pq_offer_sha256.cose"
    put_immutable "$offer_imm_key" "$pq_offer"
    pq_immutable_keys+=("$offer_imm_key")
    pq_immutable_files+=("$pq_offer")
    checkpoint "pq-immutable"

    for idx in "${!pq_immutable_keys[@]}"; do
        key="${pq_immutable_keys[$idx]}"
        file="${pq_immutable_files[$idx]}"
        public_copy="$stage_root/public-pq-imm-$idx"
        public_curl_get "$ORIGIN_URL/$key" "$public_copy" ||
            die "origin-unreachable: public GET failed for $key"
        cmp -s "$public_copy" "$file" ||
            die "digest-mismatch: public GET differs for $key"
    done
    checkpoint "pq-immutable-public"

    # Shared trust.cbor CAS promotion (strictly when candidate is newer).
    case "$TRUST_ACTION" in
        advance)
            if remote_put_if_snapshot "$PQ_TRUST_KEY" "$pq_trust_bundle" 1 "$LIVE_TRUST_ETAG" "no-store, max-age=0"; then
                trust_put_status=0
            else
                trust_put_status=$?
            fi
            ((trust_put_status != 3)) ||
                die "origin-conflict: mutable promotion lost snapshot at $PQ_TRUST_KEY; rerun from a fresh snapshot"
            ((trust_put_status == 0)) ||
                die "origin-unreachable: conditional promotion failed for $PQ_TRUST_KEY"
            remote_get "$PQ_TRUST_KEY" "$stage_root/readback-trust.cbor" ||
                die "origin-unreachable: $PQ_TRUST_KEY absent after upload"
            cmp -s "$stage_root/readback-trust.cbor" "$pq_trust_bundle" ||
                die "digest-mismatch: $PQ_TRUST_KEY differs after upload"
            public_curl_get "$ORIGIN_URL/$PQ_TRUST_KEY" "$stage_root/public-trust.cbor" ||
                die "origin-unreachable: public GET failed for $PQ_TRUST_KEY"
            cmp -s "$stage_root/public-trust.cbor" "$pq_trust_bundle" ||
                die "digest-mismatch: public GET differs for $PQ_TRUST_KEY"
            printf '  put      %s\n' "$PQ_TRUST_KEY"
            ;;
        keep-live)
            printf '  kept     %s (live generation %s/%s is newer)\n' "$PQ_TRUST_KEY" "$EFFECTIVE_ROOT_GEN" "$EFFECTIVE_POLICY_GEN"
            ;;
        skip)
            printf '  present  %s\n' "$PQ_TRUST_KEY"
            ;;
        *)
            die "internal error: unexpected TRUST_ACTION '$TRUST_ACTION'"
            ;;
    esac
    checkpoint "pq-trust"

    # Per-product offer.cose CAS promotion using the exact ETag from our single snapshot.
    if [[ "$PROMOTE_RESULT" == "noop" ]]; then
        printf '  present  %s\n' "$PQ_OFFER_KEY"
    else
        if [[ "$LIVE_OFFER_PRESENT" == 1 ]]; then
            [[ "$EXPECTED_PREVIOUS" == "$LIVE_OFFER_SHA256" ]] ||
                die "pq-offer-conflict: expected_previous mismatch before promote"
        else
            [[ -z "$EXPECTED_PREVIOUS" ]] ||
                die "pq-offer-conflict: non-empty expected_previous for absent $PQ_OFFER_KEY"
        fi
        if remote_put_if_snapshot "$PQ_OFFER_KEY" "$pq_offer" "$LIVE_OFFER_PRESENT" "$LIVE_OFFER_ETAG" "no-store, max-age=0"; then
            offer_put_status=0
        else
            offer_put_status=$?
        fi
        ((offer_put_status != 3)) ||
            die "origin-conflict: mutable promotion lost snapshot at $PQ_OFFER_KEY; rerun from a fresh snapshot"
        ((offer_put_status == 0)) ||
            die "origin-unreachable: conditional promotion failed for $PQ_OFFER_KEY"
        remote_get "$PQ_OFFER_KEY" "$stage_root/readback-offer.cose" ||
            die "origin-unreachable: $PQ_OFFER_KEY absent after upload"
        cmp -s "$stage_root/readback-offer.cose" "$pq_offer" ||
            die "digest-mismatch: $PQ_OFFER_KEY differs after upload"
        public_curl_get "$ORIGIN_URL/$PQ_OFFER_KEY" "$stage_root/public-offer.cose" ||
            die "origin-unreachable: public GET failed for $PQ_OFFER_KEY"
        cmp -s "$stage_root/public-offer.cose" "$pq_offer" ||
            die "digest-mismatch: public GET differs for $PQ_OFFER_KEY"
        printf '  put      %s\n' "$PQ_OFFER_KEY"
    fi
    checkpoint "pq-offer"
fi

# 4. Mutable native objects & CHANGELOG.md.
for name in "${flat_mutable[@]}"; do
    put_mutable "$PREFIX/$name" "$candidate_directory/$name"
    checkpoint "mutable:$name"
done

# CHANGELOG.md mirror — lane-independent and sourced from the exact validated
# source checkout so release notes cannot drift from what shipped.
put_mutable "$changelog_key" "$changelog_file"
changelog_public="$stage_root/public-changelog"
public_curl_get "$ORIGIN_URL/$changelog_key" "$changelog_public" ||
    die "origin-unreachable: public GET failed for CHANGELOG.md"
cmp -s "$changelog_public" "$changelog_file" ||
    die "digest-mismatch: public GET differs for CHANGELOG.md"
checkpoint "changelog"

# 5. Mutable native Velopack feed strictly LAST.
checkpoint "before-feed"
put_mutable "$PREFIX/$FEED" "$candidate_directory/$FEED"
checkpoint "feed"

for name in "${flat_immutable[@]}" "${flat_mutable[@]}" "$FEED"; do
    public_copy="$stage_root/public-$name"
    public_curl_get "$ORIGIN_URL/$PREFIX/$name" "$public_copy" ||
        die "origin-unreachable: public GET failed for $name"
    cmp -s "$public_copy" "$(publication_file "$name")" ||
        die "digest-mismatch: public GET differs for $name"
done

receipt_parent="$(dirname -- "$publication_receipt")"
mkdir -p "$receipt_parent"
receipt_temp="$receipt_parent/.origin-publication.$$.tmp"
published_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

if $pq_enabled; then
    effective_trust_sha256="$(sha256sum "$EFFECTIVE_TRUST" | awk '{print $1}')"
    jq -n --arg product "$PRODUCT" --arg version "$version" --arg source "$source_commit" \
        --arg tooling "$tooling_commit" --arg manifest "$manifest_sha256" --arg origin "$ORIGIN_URL/$PREFIX" \
        --arg published "$published_at" --arg clearance_sha "$(sha256sum "$clearance" | awk '{print $1}')" \
        --arg signature_name "$signature_name" --arg signature_sha "$signature_sha256" \
        --arg pq_product "$PQ_PRODUCT" --arg pq_lane "$PQ_LANE" --arg pq_arch "$PQ_ARCH" \
        --arg pq_root_kid "$cand_root_kid" --arg trust_action "$TRUST_ACTION" \
        --arg trust_sha "$effective_trust_sha256" --arg policy_sha "$pq_policy_sha256" \
        --arg offer_sha "$pq_offer_sha256" --arg promote_result "$PROMOTE_RESULT" \
        --argjson eff_root_gen "$EFFECTIVE_ROOT_GEN" --argjson eff_policy_gen "$EFFECTIVE_POLICY_GEN" \
        --argjson offer_seq "$cand_offer_seq" --argjson offer_expires "$cand_offer_expires" \
        --arg offer_key "$PQ_OFFER_KEY" --arg offer_imm_key "$PQ_OFFER_PREFIX/offers/$pq_offer_sha256.cose" \
        --arg trust_key "$PQ_TRUST_KEY" \
        '{schema:"solstone.windows.origin-publication.v1", product:$product, version:$version,
          source_commit:$source, tooling_commit:$tooling, companion_manifest_sha256:$manifest,
          origin:$origin,
          ordering:"immutable archive, flat versioned artifacts, immutable post-quantum objects, trust.cbor, offer.cose, mutable metadata, releases.win.json last",
          mutable_promotion:"snapshot ETag compare-and-swap; stale writers abort",
          clearance_sha256:$clearance_sha, package_signature:{filename:$signature_name,sha256:$signature_sha},
          pq:{
            product:$pq_product,
            lane:$pq_lane,
            arch:$pq_arch,
            root_kid:$pq_root_kid,
            root_generation:$eff_root_gen,
            policy_generation:$eff_policy_gen,
            policy_sha256:$policy_sha,
            trust_key:$trust_key,
            trust_sha256:$trust_sha,
            trust_action:$trust_action,
            offer_key:$offer_key,
            offer_immutable_key:$offer_imm_key,
            offer_sha256:$offer_sha,
            offer_sequence:$offer_seq,
            offer_expires:$offer_expires,
            offer_action:$promote_result
          },
          public_byte_verification:true, published_at:$published}' > "$receipt_temp" ||
        die "receipt-write-failed: could not render publication receipt"
else
    jq -n --arg product "$PRODUCT" --arg version "$version" --arg source "$source_commit" \
        --arg tooling "$tooling_commit" --arg manifest "$manifest_sha256" --arg origin "$ORIGIN_URL/$PREFIX" \
        --arg published "$published_at" --arg clearance_sha "$(sha256sum "$clearance" | awk '{print $1}')" \
        --arg signature_name "$signature_name" --arg signature_sha "$signature_sha256" \
        '{schema:"solstone.windows.origin-publication.v1", product:$product, version:$version,
          source_commit:$source, tooling_commit:$tooling, companion_manifest_sha256:$manifest,
          origin:$origin, ordering:"immutable archive, flat versioned artifacts, mutable metadata, releases.win.json last",
          mutable_promotion:"snapshot ETag compare-and-swap; stale writers abort",
          clearance_sha256:$clearance_sha, package_signature:{filename:$signature_name,sha256:$signature_sha},
          public_byte_verification:true, published_at:$published}' > "$receipt_temp" ||
        die "receipt-write-failed: could not render publication receipt"
fi
mv "$receipt_temp" "$publication_receipt" || die "receipt-write-failed: could not promote publication receipt"
release_publication_lock
printf 'published and verified %s %s; receipt: %s\n' "$PRODUCT" "$version" "$publication_receipt"
