#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

# Quiet-lane unchanged-release post-quantum offer renewal for solstone-windows.
#
# Re-signs the currently published canonical full package at its unchanged version
# and exact bytes (`solpbc-update-sign offer --renew`), uploads immutable
# `offers/<sha256>.cose`, optionally advances shared `trust.cbor` via ETag CAS
# (after confirming authenticated Linux activation), and CAS-updates `offer.cose`.
# Makes ZERO PUTs to `releases.win.json`, `RELEASES`, or any native artifact.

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
    printf 'windows release pq renew: %s\n' "$1" >&2
    exit 1
}

usage() {
    cat >&2 <<'EOF'
usage: renew-pq-offer.sh --version <X.Y.Z> --package <nupkg> --package-signature <minisig> --config <json> [--ledger <dir>] --pq-trust-bundle <cbor> --pq-policy <cose> [--pq-transition <cbor>]... --pq-signer-bin <path> --pq-root-pub <pub> --receipt <json> [--now <unix>]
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

version=""
package_path=""
package_signature=""
signer_config=""
signer_ledger=""
pq_trust_bundle=""
pq_policy=""
pq_transitions=()
pq_signer_bin=""
pq_root_pub=""
receipt_path=""
now_unix=""

while (($# > 0)); do
    case "$1" in
        --version)
            (($# >= 2)) || usage
            version="$2"
            shift 2
            ;;
        --package)
            (($# >= 2)) || usage
            package_path="$2"
            shift 2
            ;;
        --package-signature)
            (($# >= 2)) || usage
            package_signature="$2"
            shift 2
            ;;
        --config)
            (($# >= 2)) || usage
            signer_config="$2"
            shift 2
            ;;
        --ledger)
            (($# >= 2)) || usage
            signer_ledger="$2"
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
        --receipt)
            (($# >= 2)) || usage
            receipt_path="$2"
            shift 2
            ;;
        --now)
            (($# >= 2)) || usage
            now_unix="$2"
            shift 2
            ;;
        *) usage ;;
    esac
done

[[ -n "$version" && -n "$package_path" && -n "$package_signature" && -n "$signer_config" && \
   -n "$pq_trust_bundle" && -n "$pq_policy" && -n "$pq_signer_bin" && -n "$pq_root_pub" && \
   -n "$receipt_path" ]] || usage

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
    die "version-invalid: --version must be strict 3-part SemVer"

if [[ -n "$now_unix" ]]; then
    $loopback_test_mode ||
        die "now-forbidden: --now is permitted only in full loopback fixture mode"
    [[ "$now_unix" =~ ^[0-9]+$ ]] ||
        die "now-invalid: --now must be unsigned Unix seconds"
fi

required_tools=(awk aws cat cmp cp curl date dirname git grep jq minisign mkdir mktemp mv python3 realpath rm sha256sum tr wc)
for tool in "${required_tools[@]}"; do
    command -v "$tool" >/dev/null 2>&1 || die "required release tool is unavailable: $tool"
done

# Verify pinned production ML-DSA-65 root public key digest BEFORE any credential
# check, git inspection, lock, or origin IO.
[[ -f "$pq_root_pub" && ! -L "$pq_root_pub" ]] ||
    die "pq-input-invalid: $pq_root_pub must be a regular non-symlink file"
[[ "$(wc -c < "$pq_root_pub" | tr -d ' ')" == "$PQ_ROOT_PUB_BYTES" ]] ||
    die "pq-input-invalid: --pq-root-pub must be exactly $PQ_ROOT_PUB_BYTES bytes"
if ! $loopback_test_mode; then
    pq_root_pub_sha256="$(sha256sum "$pq_root_pub" | awk '{print $1}')"
    [[ "$pq_root_pub_sha256" == "$PQ_PRODUCTION_ROOT_PUB_SHA256" ]] ||
        die "pq-root-pin-mismatch: --pq-root-pub SHA-256 ($pq_root_pub_sha256) does not match pinned production root ($PQ_PRODUCTION_ROOT_PUB_SHA256); non-production roots require full loopback fixture mode"
fi

# Bind signer config authority and ledger isolation strictly to mode BEFORE any
# credential check, git inspection, lock, or origin IO.
[[ -f "$signer_config" && ! -L "$signer_config" ]] ||
    die "authority-config-invalid: --config must be a regular non-symlink file: $signer_config"
config_authority="$(jq -er 'if type == "object" and (.authority | type) == "string" then .authority else empty end' "$signer_config" 2>/dev/null)" ||
    die "authority-config-invalid: --config must be a JSON object with string .authority: $signer_config"
if $loopback_test_mode; then
    [[ "$config_authority" == "test" ]] ||
        die "authority-mismatch: loopback fixture mode requires --config authority 'test', got '$config_authority'"
    [[ -n "$signer_ledger" ]] ||
        die "fixture-ledger-required: loopback fixture mode requires explicit isolated --ledger"
    python3 - "$signer_ledger" "${HOME:-}" <<'PY' || die "fixture-ledger-forbidden: fixture --ledger must not overlap the default production ledger"
import os, sys
from pathlib import Path
ledger = Path(os.path.realpath(os.path.expanduser(sys.argv[1])))
home = sys.argv[2]
if home:
    prod_ledger = Path(os.path.realpath(os.path.join(home, ".local", "state", "solpbc", "update-signer")))
    def under(a: Path, b: Path) -> bool:
        try:
            a.relative_to(b)
            return True
        except ValueError:
            return False
    if under(ledger, prod_ledger) or under(prod_ledger, ledger):
        sys.exit(1)
PY
else
    [[ -z "$signer_ledger" ]] ||
        die "authority-ledger-forbidden: production mode refuses --ledger override"
    [[ "$config_authority" == "production" ]] ||
        die "authority-mismatch: production mode requires --config authority 'production', got '$config_authority'"
fi

if ! $loopback_test_mode; then
    [[ "$R2_ACCOUNT_ID" =~ ^[0-9a-f]{32}$ ]] || die "origin-auth-missing: SOLSTONE_R2_ACCOUNT_ID must be lowercase 32-hex"
fi
[[ -n "${AWS_ACCESS_KEY_ID:-}" ]] || die "origin-auth-missing: AWS_ACCESS_KEY_ID is required"
[[ -n "${AWS_SECRET_ACCESS_KEY:-}" ]] || die "origin-auth-missing: AWS_SECRET_ACCESS_KEY is required"
export AWS_EC2_METADATA_DISABLED=true

script_directory="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
tooling_root="$(git -C "$script_directory" rev-parse --show-toplevel 2>/dev/null)" ||
    die "renew helper is not inside a Git worktree"
tooling_commit="$(git -C "$tooling_root" rev-parse HEAD)" ||
    die "tooling commit is unavailable"
[[ -z "$(git -C "$tooling_root" status --porcelain=v1 --untracked-files=all)" ]] ||
    die "tooling-unbound: tooling checkout must be clean"

[[ -f "$pq_signer_bin" && -x "$pq_signer_bin" ]] ||
    die "pq-input-invalid: --pq-signer-bin must be an executable file"
pq_signer_bin="$(realpath "$pq_signer_bin")"

for f in "$package_path" "$package_signature" "$signer_config" "$pq_trust_bundle" "$pq_policy" "$pq_root_pub"; do
    [[ -f "$f" && ! -L "$f" ]] || die "input-invalid: $f must be a regular non-symlink file"
done
package_path="$(realpath "$package_path")"
package_signature="$(realpath "$package_signature")"
signer_config="$(realpath "$signer_config")"
pq_trust_bundle="$(realpath "$pq_trust_bundle")"
pq_policy="$(realpath "$pq_policy")"
pq_root_pub="$(realpath "$pq_root_pub")"
[[ "$(wc -c < "$pq_root_pub" | tr -d ' ')" == "$PQ_ROOT_PUB_BYTES" ]] ||
    die "pq-input-invalid: --pq-root-pub must be exactly $PQ_ROOT_PUB_BYTES bytes"

if [[ -n "$signer_ledger" ]]; then
    [[ -d "$signer_ledger" && ! -L "$signer_ledger" ]] ||
        die "input-invalid: --ledger must be a real directory"
    signer_ledger="$(realpath "$signer_ledger")"
fi

resolved_transitions=()
bundle_transition_args=()
pq_transition_shas=()
for tr_file in "${pq_transitions[@]}"; do
    [[ -f "$tr_file" && ! -L "$tr_file" ]] ||
        die "pq-input-invalid: transition $tr_file must be a regular non-symlink file"
    tr_file="$(realpath "$tr_file")"
    resolved_transitions+=("$tr_file")
    bundle_transition_args+=(--transition "$tr_file")
    pq_transition_shas+=("$(sha256sum "$tr_file" | awk '{print $1}')")
done
pq_transitions=("${resolved_transitions[@]}")

full="Solstone-$version-full.nupkg"
signature_name="$full.minisig"
[[ "${package_path##*/}" == "$full" ]] ||
    die "package-invalid: expected basename $full, got ${package_path##*/}"

stage_root="$(mktemp -d "${TMPDIR:-/tmp}/$PRODUCT-renew-pq.XXXXXX")"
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
            printf 'windows release pq renew: publication lock retained after failure; inspect %s before recovery\n' \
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

release_public_key="$tooling_root/packaging/keys/solstone-release.pub"
[[ -f "$release_public_key" && ! -L "$release_public_key" ]] ||
    die "package-signature-invalid: compiled release public key is missing"
[[ "$(wc -c < "$package_signature")" -le 4096 ]] ||
    die "package-signature-invalid: detached signature exceeds the size limit"
signature_snapshot="$stage_root/$signature_name"
cp -- "$package_signature" "$signature_snapshot"
minisign -V -H -m "$package_path" -x "$signature_snapshot" -p "$release_public_key" \
    >"$stage_root/minisign.log" 2>&1 ||
    die "package-signature-invalid: package did not verify against the compiled release pin"
python3 - "$signature_snapshot" "$full" <<'PY' || die "package-signature-invalid: detached signature trusted comment must equal 'package $full'"
import sys
sig_path, expected_file = sys.argv[1], sys.argv[2]
raw = open(sig_path, "rb").read()
text = raw.decode("utf-8")
lines = text.splitlines()
if len(lines) != 4 or lines[2] != f"trusted comment: package {expected_file}":
    sys.exit(1)
PY

pkg_sha256="$(sha256sum "$package_path" | awk '{print $1}')"
pkg_bytes="$(wc -c < "$package_path" | tr -d ' ')"
pq_policy_sha256="$(sha256sum "$pq_policy" | awk '{print $1}')"

now_args=()
[[ -n "$now_unix" ]] && now_args=(--now "$now_unix")

# Reconstruct trust bundle deterministically and require exact byte equality.
rebuilt_trust="$stage_root/rebuilt-trust.cbor"
"$pq_signer_bin" bundle --policy "$pq_policy" "${bundle_transition_args[@]}" \
    --root-pub "$pq_root_pub" "${now_args[@]}" --out "$rebuilt_trust" \
    >"$stage_root/bundle.json" 2>"$stage_root/bundle.err" ||
    die "pq-bundle-invalid: $(cat "$stage_root/bundle.err")"
cmp -s "$rebuilt_trust" "$pq_trust_bundle" ||
    die "pq-bundle-mismatch: --pq-trust-bundle does not match deterministic bundle of --pq-policy and --pq-transition inputs"

cand_bundle_json="$stage_root/cand-bundle-verify.json"
"$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$pq_trust_bundle" "${now_args[@]}" \
    >"$cand_bundle_json" 2>"$stage_root/cand-bundle-verify.err" ||
    die "pq-bundle-invalid: $(cat "$stage_root/cand-bundle-verify.err")"
cand_root_gen="$(jq -er '.root_generation' "$cand_bundle_json")"
cand_policy_gen="$(jq -er '.policy_generation' "$cand_bundle_json")"
cand_root_kid="$(jq -er '.root_kid' "$cand_bundle_json")"

content_type_for() {
    case "$1" in
        *.cose) echo "application/cose" ;;
        *.cbor) echo "application/cbor" ;;
        *.json) echo "application/json" ;;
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
            remote_get "$key" "$remote" || die "origin-conflict: $key disappeared after concurrent create"
            cmp -s "$remote" "$file" || die "object-immutable: concurrent create committed different bytes at $key"
            printf '  present  %s (concurrent equal create)\n' "$key"
            rm -f "$remote"
            return 0
        fi
        ((create_status == 0)) || die "origin-unreachable: create-only PUT failed for $key"
        remote_get "$key" "$remote" || die "origin-unreachable: $key absent after upload"
        cmp -s "$remote" "$file" || die "digest-mismatch: $key differs after upload"
        printf '  put      %s\n' "$key"
    fi
    rm -f "$remote"
}

checkpoint() {
    [[ "${SOLSTONE_ORIGIN_FAIL_AFTER:-}" == "$1" ]] || return 0
    die "injected-failure $1"
}

version_is_gt() {
    local a="$1" b="$2"
    local -a ap bp
    local i
    IFS='.' read -r -a ap <<<"$a"
    IFS='.' read -r -a bp <<<"$b"
    for i in 0 1 2; do
        ((10#${ap[$i]} > 10#${bp[$i]})) && return 0
        ((10#${ap[$i]} < 10#${bp[$i]})) && return 1
    done
    return 1
}

LIVE_FEED_FILE="$stage_root/live-feed.json"
LIVE_TRUST_FILE="$stage_root/live-trust.cbor"
LIVE_TRUST_ETAG=""
LIVE_LINUX_OFFER_FILE="$stage_root/live-linux-offer.cose"
LIVE_WIN_OFFER_FILE="$stage_root/live-win-offer.cose"
LIVE_OFFER_ETAG=""
LIVE_OFFER_SHA256=""
TRUST_ACTION=""
EFFECTIVE_TRUST=""
EFFECTIVE_ROOT_GEN=""
EFFECTIVE_POLICY_GEN=""

snapshot_and_validate_origin() {
    local phase="$1"
    rm -f "$LIVE_FEED_FILE" "$LIVE_TRUST_FILE" "$LIVE_LINUX_OFFER_FILE" "$LIVE_WIN_OFFER_FILE"

    remote_get "$PREFIX/$FEED" "$LIVE_FEED_FILE" ||
        die "feed-missing: $PREFIX/$FEED is absent on origin ($phase)"
    jq -e --arg version "$version" --arg full "$full" \
        --arg sha "${pkg_sha256^^}" --argjson bytes "$pkg_bytes" '
        ([.Assets[] | select(.Type == "Full" and .Version == $version and .FileName == $full and (.SHA256 | ascii_upcase) == $sha and .Size == $bytes)] | length) == 1
    ' "$LIVE_FEED_FILE" >/dev/null ||
        die "feed-mismatch: live $FEED does not match unchanged release $version ($full)"

    while IFS= read -r fv; do
        [[ "$fv" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
            die "feed-invalid: live $FEED contains non-release Full version '$fv'"
        if version_is_gt "$fv" "$version"; then
            die "feed-newer: live $FEED already offers $fv above requested renewal version $version"
        fi
    done < <(jq -r '.Assets[] | select(.Type == "Full") | .Version' "$LIVE_FEED_FILE")

    local live_pkg="$stage_root/live-pkg-$phase.nupkg"
    local live_sig="$stage_root/live-pkg-$phase.minisig"
    remote_get "$PREFIX/$full" "$live_pkg" ||
        die "package-missing: live $PREFIX/$full is absent on origin ($phase)"
    local live_pkg_sha live_pkg_bytes
    live_pkg_sha="$(sha256sum "$live_pkg" | awk '{print $1}')"
    live_pkg_bytes="$(wc -c < "$live_pkg" | tr -d ' ')"
    rm -f "$live_pkg"
    [[ "$live_pkg_sha" == "$pkg_sha256" && "$live_pkg_bytes" == "$pkg_bytes" ]] ||
        die "digest-mismatch: live $PREFIX/$full differs from local --package ($phase)"
    remote_get "$PREFIX/$signature_name" "$live_sig" ||
        die "signature-missing: live $PREFIX/$signature_name is absent on origin ($phase)"
    cmp -s "$live_sig" "$signature_snapshot" ||
        die "digest-mismatch: live $PREFIX/$signature_name differs from local --package-signature ($phase)"
    rm -f "$live_sig"

    local served_pkg="$stage_root/served-pkg-$phase.nupkg"
    local served_sig="$stage_root/served-pkg-$phase.minisig"
    public_curl_get "$ORIGIN_URL/$PREFIX/$full" "$served_pkg" ||
        die "package-missing: served $ORIGIN_URL/$PREFIX/$full is unavailable ($phase)"
    local served_pkg_sha served_pkg_bytes
    served_pkg_sha="$(sha256sum "$served_pkg" | awk '{print $1}')"
    served_pkg_bytes="$(wc -c < "$served_pkg" | tr -d ' ')"
    rm -f "$served_pkg"
    [[ "$served_pkg_sha" == "$pkg_sha256" && "$served_pkg_bytes" == "$pkg_bytes" ]] ||
        die "digest-mismatch: served $ORIGIN_URL/$PREFIX/$full differs from local --package ($phase)"
    public_curl_get "$ORIGIN_URL/$PREFIX/$signature_name" "$served_sig" ||
        die "signature-missing: served $ORIGIN_URL/$PREFIX/$signature_name is unavailable ($phase)"
    cmp -s "$served_sig" "$signature_snapshot" ||
        die "digest-mismatch: served $ORIGIN_URL/$PREFIX/$signature_name differs from local --package-signature ($phase)"
    rm -f "$served_sig"

    # Shared trust.cbor must already exist alongside an authenticated Linux offer.
    remote_get "$PQ_TRUST_KEY" "$LIVE_TRUST_FILE" ||
        die "pq-linux-not-active: $PQ_TRUST_KEY is absent on origin ($phase)"
    LIVE_TRUST_ETAG="$REMOTE_GET_ETAG"
    remote_get "$PQ_LINUX_OFFER_KEY" "$LIVE_LINUX_OFFER_FILE" ||
        die "pq-linux-not-active: $PQ_LINUX_OFFER_KEY is absent on origin ($phase)"

    local live_linux_json="$stage_root/live-linux-$phase.json"
    "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$LIVE_TRUST_FILE" \
        --offer "$LIVE_LINUX_OFFER_FILE" --product "$PQ_LINUX_PRODUCT" --lane "$PQ_LANE" \
        "${now_args[@]}" >"$live_linux_json" 2>"$stage_root/live-linux-$phase.err" ||
        die "pq-linux-not-active: live origin trust bundle or Linux offer failed verification ($phase): $(cat "$stage_root/live-linux-$phase.err")"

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
        TRUST_ACTION="keep-live"
        EFFECTIVE_TRUST="$LIVE_TRUST_FILE"
        EFFECTIVE_ROOT_GEN="$live_root_gen"
        EFFECTIVE_POLICY_GEN="$live_policy_gen"
    elif (( (cand_root_gen > live_root_gen && cand_policy_gen >= live_policy_gen) ||
            (cand_root_gen >= live_root_gen && cand_policy_gen > live_policy_gen) )); then
        "$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$pq_trust_bundle" \
            --offer "$LIVE_LINUX_OFFER_FILE" --product "$PQ_LINUX_PRODUCT" --lane "$PQ_LANE" \
            "${now_args[@]}" >"$stage_root/linux-under-cand-$phase.json" \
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

    remote_get "$PQ_OFFER_KEY" "$LIVE_WIN_OFFER_FILE" ||
        die "pq-offer-missing: $PQ_OFFER_KEY is absent on origin; renewal requires an existing live offer"
    LIVE_OFFER_ETAG="$REMOTE_GET_ETAG"
    LIVE_OFFER_SHA256="$(sha256sum "$LIVE_WIN_OFFER_FILE" | awk '{print $1}')"
}

acquire_publication_lock() {
    local existing="$stage_root/publication-lock-existing.json"
    local held="$stage_root/publication-lock-held.json"
    local present etag put_status operation_id acquired_at
    operation_id="$(printf '%s\n' "renew" "$tooling_commit" "$version" "$pkg_sha256" "$$" "$stage_root" | sha256sum | awk '{print $1}')"
    acquired_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    jq -n --arg product "$PRODUCT" --arg operation "$operation_id" --arg version "$version" \
        --arg tooling "$tooling_commit" --arg acquired "$acquired_at" \
        '{schema:"solstone.origin-publication-lock.v1",state:"held",product:$product,
          operation_id:$operation,version:$version,operation:"pq-renew",tooling_commit:$tooling,
          acquired_at:$acquired}' > "$held"
    jq -n --arg product "$PRODUCT" --arg operation "$operation_id" \
        '{schema:"solstone.origin-publication-lock.v1",state:"available",product:$product,
          released_operation_id:$operation}' > "$lock_available_file"

    if remote_get "$PUBLICATION_LOCK_KEY" "$existing"; then
        present=1
        etag="$REMOTE_GET_ETAG"
        jq -e --arg product "$PRODUCT" '
            .schema == "solstone.origin-publication-lock.v1" and .product == $product and
            .state == "available"
        ' "$existing" >/dev/null ||
            die "publication-lock-held: another operation owns $PUBLICATION_LOCK_KEY"
    else
        present=0
        etag=""
    fi
    if remote_put_if_snapshot "$PUBLICATION_LOCK_KEY" "$held" "$present" "$etag"; then
        put_status=0
    else
        put_status=$?
    fi
    ((put_status != 3)) || die "publication-lock-raced: another publisher acquired the channel"
    ((put_status == 0)) || die "publication-lock-unreachable: could not acquire publication lock"
    remote_get "$PUBLICATION_LOCK_KEY" "$existing" || die "publication-lock-lost: lock disappeared"
    cmp -s "$existing" "$held" || die "publication-lock-lost: lock changed after acquisition"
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
    ((put_status != 3)) || die "publication-lock-lost: lock changed before release"
    ((put_status == 0)) || die "publication-lock-unreachable: could not release publication lock"
    printf '  unlocked %s\n' "$PUBLICATION_LOCK_KEY"
}

# Preflight BEFORE lock (0 writes on refusal).
snapshot_and_validate_origin "preflight"

acquire_publication_lock
snapshot_and_validate_origin "locked"

# Stage single package + .minisig and generate exact handoff JSON.
pq_staged_dir="$stage_root/pq-staged"
mkdir -p "$pq_staged_dir/$PREFIX"
cp -- "$package_path" "$pq_staged_dir/$PREFIX/$full"
cp -- "$signature_snapshot" "$pq_staged_dir/$PREFIX/$signature_name"

IFS='.' read -r v_maj v_min v_pat <<<"$version"
handoff_file="$stage_root/handoff.json"
jq -n --arg product "$PQ_PRODUCT" --arg lane "$PQ_LANE" --arg coord "$version" \
    --argjson maj "$((10#$v_maj))" --argjson min "$((10#$v_min))" --argjson pat "$((10#$v_pat))" \
    --arg path "$PREFIX/$full" --arg kind "$PQ_KIND" --arg arch "$PQ_ARCH" \
    --argjson length "$pkg_bytes" --arg sha "$pkg_sha256" \
    '{schema:"solpbc-update-handoff/1", product:$product, lane:$lane,
      release:{coordinate:$coord, version:[$maj,$min,$pat], revision:0},
      targets:[{path:$path, kind:$kind, arch:$arch, length:$length, sha256:$sha}]}' > "$handoff_file"

ledger_args=()
[[ -n "$signer_ledger" ]] && ledger_args=(--ledger "$signer_ledger")

renewed_offer="$stage_root/renewed-offer.cose"
"$pq_signer_bin" offer --config "$signer_config" "${ledger_args[@]}" \
    --handoff "$handoff_file" --staged "$pq_staged_dir" \
    --bundle "$EFFECTIVE_TRUST" --published-head "$LIVE_WIN_OFFER_FILE" \
    --out "$renewed_offer" --renew "${now_args[@]}" \
    >"$stage_root/offer-renew.json" 2>"$stage_root/offer-renew.err" ||
    die "pq-renew-failed: $(cat "$stage_root/offer-renew.err")"

verify_json="$stage_root/verify-renewed.json"
"$pq_signer_bin" verify --root-pub "$pq_root_pub" --bundle "$EFFECTIVE_TRUST" \
    --offer "$renewed_offer" --product "$PQ_PRODUCT" --lane "$PQ_LANE" \
    --staged "$pq_staged_dir" "${now_args[@]}" \
    >"$verify_json" 2>"$stage_root/verify-renewed.err" ||
    die "pq-verify-failed: $(cat "$stage_root/verify-renewed.err")"

jq -e --arg version "$version" '
    .result == "accepted" and
    .offer.targets == 1 and
    .offer.coordinate == $version and
    .offer.advisory_sequence == null
' "$verify_json" >/dev/null ||
    die "pq-verify-failed: renewed offer report does not match single-target $version"

python3 - "$renewed_offer" "$version" "$full" "$pkg_bytes" "$pkg_sha256" "$PQ_PRODUCT" "$PQ_LANE" "$PQ_KIND" "$PQ_ARCH" <<'PY' || die "pq-verify-failed: renewed offer CBOR target kind/arch/digest check failed"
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
if t.get("path") != exp_path or t.get("kind") != exp_kind or t.get("arch") != exp_arch or t.get("length") != exp_bytes:
    raise SystemExit("unexpected target metadata")
sha = t.get("sha256")
if not isinstance(sha, (bytes, bytearray)) or sha.hex() != exp_sha:
    raise SystemExit("unexpected target sha256")
PY

promote_json="$stage_root/promote-check.json"
"$pq_signer_bin" promote-check --root-pub "$pq_root_pub" --bundle "$EFFECTIVE_TRUST" \
    --product "$PQ_PRODUCT" --lane "$PQ_LANE" --candidate "$renewed_offer" \
    --current "$LIVE_WIN_OFFER_FILE" "${now_args[@]}" \
    >"$promote_json" 2>"$stage_root/promote-check.err" ||
    die "pq-promote-refused: $(cat "$stage_root/promote-check.err")"

promote_result="$(jq -er '.result' "$promote_json")"
expected_prev="$(jq -er '.expected_previous' "$promote_json")"
[[ "$promote_result" == "promote" ]] ||
    die "pq-promote-refused: expected promote result for renewal, got '$promote_result'"
[[ "$expected_prev" == "$LIVE_OFFER_SHA256" ]] ||
    die "pq-offer-conflict: expected_previous ($expected_prev) differs from snapshotted $PQ_OFFER_KEY ($LIVE_OFFER_SHA256)"

renewed_sha256="$(sha256sum "$renewed_offer" | awk '{print $1}')"
renewed_seq="$(jq -er '.offer.sequence' "$verify_json")"
renewed_expires="$(jq -er '.offer.expires' "$verify_json")"

# Stage immutable PQ objects only (zero native PUTs).
pq_imm_keys=()
pq_imm_files=()
if [[ "$TRUST_ACTION" == "advance" ]]; then
    policy_key="$PQ_PREFIX/policies/$pq_policy_sha256.cose"
    put_immutable "$policy_key" "$pq_policy"
    pq_imm_keys+=("$policy_key")
    pq_imm_files+=("$pq_policy")
    for idx in "${!pq_transitions[@]}"; do
        tr_key="$PQ_PREFIX/transitions/${pq_transition_shas[$idx]}.cbor"
        put_immutable "$tr_key" "${pq_transitions[$idx]}"
        pq_imm_keys+=("$tr_key")
        pq_imm_files+=("${pq_transitions[$idx]}")
    done
fi
offer_imm_key="$PQ_OFFER_PREFIX/offers/$renewed_sha256.cose"
put_immutable "$offer_imm_key" "$renewed_offer"
pq_imm_keys+=("$offer_imm_key")
pq_imm_files+=("$renewed_offer")
checkpoint "pq-immutable"

for idx in "${!pq_imm_keys[@]}"; do
    key="${pq_imm_keys[$idx]}"
    file="${pq_imm_files[$idx]}"
    public_copy="$stage_root/public-imm-$idx"
    public_curl_get "$ORIGIN_URL/$key" "$public_copy" ||
        die "origin-unreachable: public GET failed for $key"
    cmp -s "$public_copy" "$file" ||
        die "digest-mismatch: public GET differs for $key"
done

if [[ "$TRUST_ACTION" == "advance" ]]; then
    if remote_put_if_snapshot "$PQ_TRUST_KEY" "$pq_trust_bundle" 1 "$LIVE_TRUST_ETAG" "no-store, max-age=0"; then
        trust_status=0
    else
        trust_status=$?
    fi
    ((trust_status != 3)) ||
        die "origin-conflict: mutable promotion lost snapshot at $PQ_TRUST_KEY"
    ((trust_status == 0)) ||
        die "origin-unreachable: conditional promotion failed for $PQ_TRUST_KEY"
    public_curl_get "$ORIGIN_URL/$PQ_TRUST_KEY" "$stage_root/public-trust.cbor" ||
        die "origin-unreachable: public GET failed for $PQ_TRUST_KEY"
    cmp -s "$stage_root/public-trust.cbor" "$pq_trust_bundle" ||
        die "digest-mismatch: public GET differs for $PQ_TRUST_KEY"
    printf '  put      %s\n' "$PQ_TRUST_KEY"
fi
checkpoint "pq-trust"

if remote_put_if_snapshot "$PQ_OFFER_KEY" "$renewed_offer" 1 "$LIVE_OFFER_ETAG" "no-store, max-age=0"; then
    offer_status=0
else
    offer_status=$?
fi
((offer_status != 3)) ||
    die "origin-conflict: mutable promotion lost snapshot at $PQ_OFFER_KEY"
((offer_status == 0)) ||
    die "origin-unreachable: conditional promotion failed for $PQ_OFFER_KEY"
remote_get "$PQ_OFFER_KEY" "$stage_root/readback-offer.cose" ||
    die "origin-unreachable: $PQ_OFFER_KEY absent after renewal"
cmp -s "$stage_root/readback-offer.cose" "$renewed_offer" ||
    die "digest-mismatch: $PQ_OFFER_KEY differs after renewal"
public_curl_get "$ORIGIN_URL/$PQ_OFFER_KEY" "$stage_root/public-offer.cose" ||
    die "origin-unreachable: public GET failed for $PQ_OFFER_KEY"
cmp -s "$stage_root/public-offer.cose" "$renewed_offer" ||
    die "digest-mismatch: public GET differs for $PQ_OFFER_KEY"
printf '  put      %s\n' "$PQ_OFFER_KEY"
checkpoint "pq-offer"

# Confirm public releases.win.json remained untouched (0 native PUTs).
public_curl_get "$ORIGIN_URL/$PREFIX/$FEED" "$stage_root/public-feed.json" ||
    die "origin-unreachable: public GET failed for $FEED"
cmp -s "$stage_root/public-feed.json" "$LIVE_FEED_FILE" ||
    die "digest-mismatch: live $FEED changed during quiet renewal"

receipt_parent="$(dirname -- "$receipt_path")"
mkdir -p "$receipt_parent"
receipt_temp="$receipt_parent/.pq-renewal.$$.tmp"
renewed_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
effective_trust_sha256="$(sha256sum "$EFFECTIVE_TRUST" | awk '{print $1}')"
jq -n --arg product "$PQ_PRODUCT" --arg lane "$PQ_LANE" --arg version "$version" \
    --arg tooling "$tooling_commit" --arg origin "$ORIGIN_URL" \
    --arg root_kid "$cand_root_kid" --arg trust_action "$TRUST_ACTION" \
    --arg trust_sha "$effective_trust_sha256" --arg prev_offer_sha "$LIVE_OFFER_SHA256" \
    --arg offer_sha "$renewed_sha256" --arg offer_imm_key "$offer_imm_key" \
    --arg pkg_name "$full" --arg pkg_sha "$pkg_sha256" --arg renewed_at "$renewed_at" \
    --argjson pkg_bytes "$pkg_bytes" --argjson root_gen "$EFFECTIVE_ROOT_GEN" \
    --argjson policy_gen "$EFFECTIVE_POLICY_GEN" --argjson seq "$renewed_seq" \
    --argjson expires "$renewed_expires" \
    '{schema:"solstone.windows.pq-offer-renewal.v1",
      product:$product, lane:$lane, version:$version,
      tooling_commit:$tooling, origin:$origin,
      native_feed_mutated:false,
      package:{filename:$pkg_name, bytes:$pkg_bytes, sha256:$pkg_sha},
      root_kid:$root_kid, root_generation:$root_gen, policy_generation:$policy_gen,
      trust_action:$trust_action, trust_sha256:$trust_sha,
      previous_offer_sha256:$prev_offer_sha,
      offer_sha256:$offer_sha, offer_immutable_key:$offer_imm_key,
      offer_sequence:$seq, offer_expires:$expires,
      public_byte_verification:true, renewed_at:$renewed_at}' > "$receipt_temp" ||
    die "receipt-write-failed: could not render renewal receipt"
mv "$receipt_temp" "$receipt_path" || die "receipt-write-failed: could not promote renewal receipt"
release_publication_lock
printf 'renewed %s %s (sequence %s); receipt: %s\n' "$PQ_PRODUCT" "$version" "$renewed_seq" "$receipt_path"
