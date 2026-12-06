#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

set -euo pipefail

SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
REPO_ROOT="$(CDPATH='' cd -- "$SCRIPT_DIR/../.." && pwd)"
TMP_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/windows-publish-origin-test.XXXXXX")"
trap 'rm -rf "$TMP_ROOT"' EXIT HUP INT TERM
ASSERTIONS=0

fail() {
    echo "publish-origin.test.sh: assertion failed: $1" >&2
    echo "publish-origin.test.sh: failure after $ASSERTIONS assertions" >&2
    exit 1
}

assert() {
    "$@" || fail "$*"
    ASSERTIONS=$((ASSERTIONS + 1))
}

SOURCE="$TMP_ROOT/source"
CANDIDATE="$TMP_ROOT/candidate"
TOOL_REPO="$TMP_ROOT/tool-repo"
FAKE_BIN="$TMP_ROOT/bin"
FAKE_R2="$TMP_ROOT/r2"
WITNESS="$TMP_ROOT/witness"
HEADER_WITNESS="$TMP_ROOT/headers"
TEST_ACCOUNT_ID=00000000000000000000000000000000
LOOPBACK_URL="http://127.0.0.1:18080"
TEST_NOW=1780000000
mkdir -p "$SOURCE" "$CANDIDATE" "$TOOL_REPO/scripts" "$TOOL_REPO/packaging/keys" "$FAKE_BIN" "$FAKE_R2"
: > "$WITNESS"
: > "$HEADER_WITNESS"

cp "$REPO_ROOT/scripts/publish-origin.sh" "$TOOL_REPO/scripts/publish-origin.sh"
cp "$REPO_ROOT/scripts/renew-pq-offer.sh" "$TOOL_REPO/scripts/renew-pq-offer.sh"
chmod +x "$TOOL_REPO/scripts/publish-origin.sh" "$TOOL_REPO/scripts/renew-pq-offer.sh"
cp "$REPO_ROOT/packaging/keys/update-pq-root.pub" "$TOOL_REPO/packaging/keys/update-pq-root.pub"
minisign -G -W -p "$TOOL_REPO/packaging/keys/solstone-release.pub" -s "$TMP_ROOT/test.key" > "$TMP_ROOT/keygen.log" 2>&1
git -C "$TOOL_REPO" init -q
git -C "$TOOL_REPO" add scripts/publish-origin.sh scripts/renew-pq-offer.sh \
    packaging/keys/solstone-release.pub packaging/keys/update-pq-root.pub
git -C "$TOOL_REPO" -c user.name=test -c user.email=test@example.invalid commit -qm publisher
PUBLISHER="$TOOL_REPO/scripts/publish-origin.sh"
RENEWER="$TOOL_REPO/scripts/renew-pq-offer.sh"

# Positively-identified pre-bridge source checkout (contains pre-bridge markers,
# no update-pq-root.pub and no update_auth references).
git -C "$SOURCE" init -q
mkdir -p "$SOURCE/src-tauri/src" "$SOURCE/crates/pl-transport-win/src" "$SOURCE/packaging/keys"
printf '[workspace]\nmembers=[]\n' > "$SOURCE/Cargo.toml"
printf '## [2.0.0] - 2026-01-01\n\n### Changed\n\n- test fixture entry.\n' > "$SOURCE/CHANGELOG.md"
printf '// pre-bridge feed\n' > "$SOURCE/src-tauri/src/update_feed.rs"
printf '// pre-bridge signature\n' > "$SOURCE/crates/pl-transport-win/src/release_signature.rs"
cp "$TOOL_REPO/packaging/keys/solstone-release.pub" "$SOURCE/packaging/keys/solstone-release.pub"
git -C "$SOURCE" add Cargo.toml CHANGELOG.md \
    src-tauri/src/update_feed.rs \
    crates/pl-transport-win/src/release_signature.rs \
    packaging/keys/solstone-release.pub
git -C "$SOURCE" -c user.name=test -c user.email=test@example.invalid commit -qm source
SOURCE_COMMIT="$(git -C "$SOURCE" rev-parse HEAD)"

VERSION=2.0.0
MANIFEST_NAME=solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json
FULL="Solstone-$VERSION-full.nupkg"
DELTA="Solstone-$VERSION-delta.nupkg"
SETUP="solstone-setup-$VERSION.exe"
PORTABLE=Solstone-win-Portable.zip
SIGNATURE="$TMP_ROOT/$FULL.minisig"

build_zip_package() {
    local zip_path="$1" entry_name="$2" payload_file="$3" extra_entry="${4:-}"
    python3 - "$zip_path" "$entry_name" "$payload_file" "$extra_entry" <<'PY'
import sys, zipfile
zp, entry, payload_path, extra = sys.argv[1:]
data = open(payload_path, "rb").read()
with zipfile.ZipFile(zp, "w", compression=zipfile.ZIP_STORED) as zf:
    zi = zipfile.ZipInfo(entry, date_time=(2026, 1, 1, 0, 0, 0))
    zf.writestr(zi, data)
    if extra:
        ei = zipfile.ZipInfo(extra, date_time=(2026, 1, 1, 0, 0, 0))
        zf.writestr(ei, b"<package><metadata><id>Solstone</id></metadata></package>")
PY
}

rebuild_candidate_metadata() {
    local cand_dir="$1" src_commit="$2" exec_file="$3" sig_out="$4" fin_out="$5" clr_out="$6"
    local full_path="$cand_dir/$FULL"
    minisign -S -s "$TMP_ROOT/test.key" -m "$full_path" -x "$sig_out" -t "package $FULL" > "$TMP_ROOT/sign.log" 2>&1
    local full_sha delta_sha full_sha1 full_bytes delta_bytes
    full_sha="$(sha256sum "$full_path" | awk '{print $1}')"
    full_bytes="$(wc -c < "$full_path" | tr -d ' ')"
    delta_sha="$(sha256sum "$cand_dir/$DELTA" | awk '{print $1}')"
    delta_bytes="$(wc -c < "$cand_dir/$DELTA" | tr -d ' ')"
    full_sha1="$(sha1sum "$full_path" | awk '{print toupper($1)}')"
    printf '\357\273\277%s %s %s\n' "$full_sha1" "$FULL" "$full_bytes" > "$cand_dir/RELEASES"
    jq -n --arg version "$VERSION" --arg full "$FULL" --arg delta "$DELTA" \
        --arg full_sha "${full_sha^^}" --arg delta_sha "${delta_sha^^}" \
        --argjson full_bytes "$full_bytes" --argjson delta_bytes "$delta_bytes" \
        '{Assets:[{PackageId:"Solstone",Version:$version,Type:"Full",FileName:$full,SHA256:$full_sha,Size:$full_bytes},{PackageId:"Solstone",Version:$version,Type:"Delta",FileName:$delta,SHA256:$delta_sha,Size:$delta_bytes}]}' > "$cand_dir/releases.win.json"
    printf '[{"RelativeFileName":"%s","Type":"Installer"},{"RelativeFileName":"%s","Type":"Portable"},{"RelativeFileName":"%s","Type":"Delta"},{"RelativeFileName":"%s","Type":"Full"}]\n' "$SETUP" "$PORTABLE" "$DELTA" "$FULL" > "$cand_dir/assets.win.json"
    local artifact_json manifest_sha exec_sha exec_bytes
    artifact_json="$(for name in assets.win.json RELEASES releases.win.json "$DELTA" "$FULL" "$SETUP" "$PORTABLE"; do jq -n --arg path "$name" --arg sha "$(sha256sum "$cand_dir/$name" | awk '{print $1}')" --argjson bytes "$(wc -c < "$cand_dir/$name" | tr -d ' ')" '{path:$path,sha256:$sha,bytes:$bytes}'; done | jq -s .)"
    jq -n --arg version "$VERSION" --arg source "$src_commit" --argjson artifacts "$artifact_json" \
        '{schema_version:1,product:"solstone-windows",version:$version,source_commit:$source,source_dirty:false,
          target:{triple:"x86_64-pc-windows-msvc"},native_tools:{signing_mode:"signed-verified"},artifacts:$artifacts}' > "$cand_dir/$MANIFEST_NAME"
    manifest_sha="$(sha256sum "$cand_dir/$MANIFEST_NAME" | awk '{print $1}')"
    exec_sha="$(sha256sum "$exec_file" | awk '{print $1}')"
    exec_bytes="$(wc -c < "$exec_file" | tr -d ' ')"
    jq -n --arg version "$VERSION" --arg source "$src_commit" --arg manifest "$manifest_sha" \
        --arg executable "$exec_sha" --argjson exec_bytes "$exec_bytes" \
        '{schema:"solstone.rust-release-finalization.v2",product:"solstone-windows",version:$version,target:"x86_64-pc-windows-msvc",
          source_commit:$source,candidate:{file_count:8},signing_mode:"signed-verified",
          companion_manifest:{filename:"solstone-windows-x86_64-pc-windows-msvc.rust-release-manifest.json",sha256:$manifest},
          packaged_executable:{sha256:$executable,bytes:$exec_bytes}}' > "$fin_out"
    jq -n --arg version "$VERSION" --arg source "$src_commit" --arg manifest "$manifest_sha" \
        '{schema:"solstone.windows.origin-clearance.v1",decision:"publish",product:"solstone-windows",channel:"release",
          version:$version,source_commit:$source,companion_manifest_sha256:$manifest,recorded_founder_clearance:"test fixture only"}' > "$clr_out"
}

EXEC_PAYLOAD="$TMP_ROOT/candidate-exe.bin"
printf 'candidate-executable' > "$EXEC_PAYLOAD"
build_zip_package "$CANDIDATE/$FULL" "lib/app/solstone-windows-app.exe" "$EXEC_PAYLOAD" "Solstone.nuspec"
build_zip_package "$CANDIDATE/$PORTABLE" "current/solstone-windows-app.exe" "$EXEC_PAYLOAD"
printf delta > "$CANDIDATE/$DELTA"
printf setup > "$CANDIDATE/$SETUP"
rebuild_candidate_metadata "$CANDIDATE" "$SOURCE_COMMIT" "$EXEC_PAYLOAD" "$SIGNATURE" "$TMP_ROOT/finalization.json" "$TMP_ROOT/clearance.json"

cat > "$FAKE_BIN/cargo" <<'EOF'
#!/usr/bin/env sh
echo 2.0.0
EOF
# Note: real `unzip` runs against the real ZIP fixtures above (no fake unzip stub).
cat > "$FAKE_BIN/aws" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
operation=$2
shift 2
key=""
file=""
destination=""
if_none_match=""
if_match=""
content_type=""
cache_control=""
while (($#)); do
  case "$1" in
    --key) key=$2; shift 2;;
    --body) file=$2; shift 2;;
    --if-none-match) if_none_match=$2; shift 2;;
    --if-match) if_match=$2; shift 2;;
    --content-type) content_type=$2; shift 2;;
    --cache-control) cache_control=$2; shift 2;;
    --endpoint-url|--region|--bucket) shift 2;;
    --*) shift;;
    *) destination=$1; shift;;
  esac
done
if [[ "${EXPECT_ISOLATED_AWS:-}" == "1" ]]; then
  [[ "${AWS_SHARED_CREDENTIALS_FILE:-}" == "/dev/null" ]] || { echo "expected AWS_SHARED_CREDENTIALS_FILE=/dev/null" >&2; exit 99; }
  [[ "${AWS_CONFIG_FILE:-}" == "/dev/null" ]] || { echo "expected AWS_CONFIG_FILE=/dev/null" >&2; exit 99; }
  [[ -z "${AWS_PROFILE:-}" ]] || { echo "expected AWS_PROFILE unset" >&2; exit 99; }
  [[ -z "${SOLSTONE_R2_ACCOUNT_ID:-}" ]] || { echo "expected SOLSTONE_R2_ACCOUNT_ID unset" >&2; exit 99; }
fi
[[ "$operation" == "get-object" ]] && witness_operation=get || witness_operation=put
printf '%s %s\n' "$witness_operation" "$key" >> "$PUBLICATION_WITNESS"
if [[ "$operation" == "put-object" && -n "${PUBLICATION_HEADERS:-}" ]]; then
  printf '%s\t%s\t%s\t%s\t%s\n' "$key" "$content_type" "$cache_control" "$if_match" "$if_none_match" >> "$PUBLICATION_HEADERS"
fi
target="$FAKE_R2/$key"
if [[ "$operation" == get-object ]]; then
  if [[ ! -f "$target" ]]; then echo 'An error occurred (NoSuchKey)' >&2; exit 254; fi
  mkdir -p "$(dirname "$destination")"
  cp "$target" "$destination"
  etag=$(sha256sum "$target" | awk '{print $1}')
  printf '{"ETag":"\\"%s\\""}\n' "$etag"
else
  mkdir -p "$(dirname "$target")"
  if [[ "${FAKE_RACE_KEY:-}" == "$key" && ! -e "$FAKE_R2/.race-fired" ]]; then
    cp "$FAKE_RACE_SOURCE" "$target"
    : > "$FAKE_R2/.race-fired"
  fi
  if [[ "${FAKE_MUTATE_BEFORE_KEY:-}" == "$key" && ! -e "$FAKE_R2/.mutation-fired" ]]; then
    cp "$FAKE_MUTATE_SOURCE" "$target"
    : > "$FAKE_R2/.mutation-fired"
  fi
  if [[ "$if_none_match" == '*' && -f "$target" ]]; then
    echo 'An error occurred (PreconditionFailed): status code: 412' >&2
    exit 255
  fi
  if [[ -n "$if_match" ]]; then
    if [[ ! -f "$target" ]]; then
      echo 'An error occurred (PreconditionFailed): status code: 412' >&2
      exit 255
    fi
    current_etag='"'$(sha256sum "$target" | awk '{print $1}')'"'
    if [[ "$if_match" != "$current_etag" ]]; then
      echo 'An error occurred (PreconditionFailed): status code: 412' >&2
      exit 255
    fi
  fi
  cp "$file" "$target"
  if [[ "${FAKE_NEXT_OWNER_AFTER_RELEASE:-}" == 1 && "$key" == "solstone-windows/.publication-lock.json" ]] &&
      jq -e '.state == "available"' "$file" >/dev/null; then
    cp "$FAKE_NEXT_OWNER_SOURCE" "$target"
  fi
  etag=$(sha256sum "$target" | awk '{print $1}')
  printf '{"ETag":"\\"%s\\""}\n' "$etag"
fi
EOF
cat > "$FAKE_BIN/curl" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
url=""
destination=""
write_out=""
while (($#)); do
  case "$1" in
    -o) destination=$2; shift 2;;
    -w) write_out=$2; shift 2;;
    --proto|--connect-timeout|--max-time) shift 2;;
    http*) url=$1; shift;;
    *) shift;;
  esac
done
key="${url#https://updates.solstone.app/}"
if [[ "$key" == "$url" ]]; then
  key="$(printf '%s' "$url" | sed -E 's#^http://(127\.0\.0\.1|\[::1\]):[0-9]+/##')"
fi
if [[ -n "$write_out" ]]; then
  if [[ -n "${FAKE_PROBE_STATUS:-}" && "$key" == "${FAKE_PROBE_KEY:-$key}" ]]; then
    : > "$destination"
    printf '%s' "$FAKE_PROBE_STATUS"
    exit 0
  fi
  if [[ -f "$FAKE_R2/$key" ]]; then
    cp "$FAKE_R2/$key" "$destination"
    printf '200'
  else
    : > "$destination"
    printf '404'
  fi
  exit 0
fi
if [[ "${MISSING_PUBLIC_KEY:-}" == "$key" ]]; then echo "curl: (22) 404 Not Found: $url" >&2; exit 22; fi
if [[ "${CORRUPT_PUBLIC_KEY:-}" == "$key" ]]; then printf corrupt > "$destination"; exit 0; fi
if [[ ! -f "$FAKE_R2/$key" ]]; then echo "curl: (22) 404 Not Found: $url" >&2; exit 22; fi
cp "$FAKE_R2/$key" "$destination"
EOF
chmod +x "$FAKE_BIN"/*

run_publish() {
    PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" PUBLICATION_HEADERS="$HEADER_WITNESS" FAKE_R2="$FAKE_R2" \
        SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" --finalization-receipt "$TMP_ROOT/finalization.json" \
        --source-checkout "$SOURCE" --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/publication.json" "$@"
}

# ── Existing pre-bridge origin publication invariants ────────────────────────

if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" --finalization-receipt "$TMP_ROOT/finalization.json" \
    --source-checkout "$SOURCE" --clearance "$TMP_ROOT/missing.json" --receipt "$TMP_ROOT/publication.json" >/dev/null 2>&1; then
    fail "missing clearance must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert test ! -s "$WITNESS"

printf dirty > "$TOOL_REPO/uncommitted"
if run_publish >"$TMP_ROOT/tooling-dirty.out" 2>&1; then fail "dirty publisher tooling must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'tooling-unbound' "$TMP_ROOT/tooling-dirty.out"
assert test ! -s "$WITNESS"
rm "$TOOL_REPO/uncommitted"

# Real signature & exact trusted-comment verification must precede every origin request.
cp "$SIGNATURE" "$TMP_ROOT/signature.original"
minisign -G -W -p "$TMP_ROOT/wrong.pub" -s "$TMP_ROOT/wrong.key" > "$TMP_ROOT/wrong-keygen.log" 2>&1
minisign -S -s "$TMP_ROOT/wrong.key" -m "$CANDIDATE/$FULL" -x "$TMP_ROOT/wrong.minisig" -t "package $FULL" > "$TMP_ROOT/wrong-sign.log" 2>&1
printf altered-package > "$TMP_ROOT/altered-package"
minisign -S -s "$TMP_ROOT/test.key" -m "$TMP_ROOT/altered-package" -x "$TMP_ROOT/altered.minisig" -t "package $FULL" > "$TMP_ROOT/altered-sign.log" 2>&1
minisign -S -l -s "$TMP_ROOT/test.key" -m "$CANDIDATE/$FULL" -x "$TMP_ROOT/legacy.minisig" -t "package $FULL" > "$TMP_ROOT/legacy-sign.log" 2>&1
minisign -S -s "$TMP_ROOT/test.key" -m "$CANDIDATE/$FULL" -x "$TMP_ROOT/bad-comment-generic.minisig" -t "trusted comment" > "$TMP_ROOT/badc1.log" 2>&1
minisign -S -s "$TMP_ROOT/test.key" -m "$CANDIDATE/$FULL" -x "$TMP_ROOT/bad-comment-other.minisig" -t "package Solstone-9.9.9-full.nupkg" > "$TMP_ROOT/badc2.log" 2>&1
for invalid_signature in missing malformed wrong altered legacy bad-comment-generic bad-comment-other; do
    case "$invalid_signature" in
        missing) rm -f "$SIGNATURE" ;;
        malformed) printf malformed > "$SIGNATURE" ;;
        *) cp "$TMP_ROOT/$invalid_signature.minisig" "$SIGNATURE" ;;
    esac
    : > "$WITNESS"
    if run_publish > "$TMP_ROOT/signature-$invalid_signature.out" 2>&1; then fail "invalid package signature must fail: $invalid_signature"; fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'package-signature-invalid' "$TMP_ROOT/signature-$invalid_signature.out"
    assert test ! -s "$WITNESS"
done
cp "$TMP_ROOT/signature.original" "$SIGNATURE"

# Rebind fixture digests so malformed metadata reaches semantic validation.
cp "$CANDIDATE/assets.win.json" "$TMP_ROOT/assets.original"
cp "$CANDIDATE/releases.win.json" "$TMP_ROOT/releases.original"
cp "$CANDIDATE/$MANIFEST_NAME" "$TMP_ROOT/manifest.original"
cp "$TMP_ROOT/finalization.json" "$TMP_ROOT/finalization.original"
cp "$TMP_ROOT/clearance.json" "$TMP_ROOT/clearance.original"

# Signed no-delta dry-run (probes public offer.cose; expects 404 for absent).
mv "$CANDIDATE/$DELTA" "$TMP_ROOT/$DELTA"
jq --arg version "$VERSION" '.Assets |= map(select(.Version != $version or .Type != "Delta"))' \
    "$TMP_ROOT/releases.original" > "$CANDIDATE/releases.win.json"
jq 'map(select(.Type != "Delta"))' "$TMP_ROOT/assets.original" > "$CANDIDATE/assets.win.json"
jq --arg delta "$DELTA" \
    --arg assets_sha "$(sha256sum "$CANDIDATE/assets.win.json" | awk '{print $1}')" \
    --argjson assets_bytes "$(wc -c < "$CANDIDATE/assets.win.json" | tr -d ' ')" \
    --arg releases_sha "$(sha256sum "$CANDIDATE/releases.win.json" | awk '{print $1}')" \
    --argjson releases_bytes "$(wc -c < "$CANDIDATE/releases.win.json" | tr -d ' ')" '
    .artifacts |= map(select(.path != $delta)) |
    (.artifacts[] | select(.path == "assets.win.json")) |= (.sha256=$assets_sha | .bytes=$assets_bytes) |
    (.artifacts[] | select(.path == "releases.win.json")) |= (.sha256=$releases_sha | .bytes=$releases_bytes)
' "$TMP_ROOT/manifest.original" > "$CANDIDATE/$MANIFEST_NAME"
no_delta_manifest_sha="$(sha256sum "$CANDIDATE/$MANIFEST_NAME" | awk '{print $1}')"
jq --arg sha "$no_delta_manifest_sha" '.candidate.file_count=7 | .companion_manifest.sha256=$sha' \
    "$TMP_ROOT/finalization.original" > "$TMP_ROOT/finalization.json"
jq --arg sha "$no_delta_manifest_sha" '.companion_manifest_sha256=$sha' \
    "$TMP_ROOT/clearance.original" > "$TMP_ROOT/clearance.json"
PATH="$FAKE_BIN:$PATH" FAKE_R2="$FAKE_R2" "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/no-delta-publication.json" \
    --dry-run > "$TMP_ROOT/no-delta.out"
assert grep -Fq 'dry-run complete; no origin writes and no receipt written' "$TMP_ROOT/no-delta.out"
assert test "$(grep -Fc "$DELTA" "$TMP_ROOT/no-delta.out")" = 0
assert test ! -e "$TMP_ROOT/no-delta-publication.json"

# Non-404 probe status on --dry-run must refuse origin-unreachable.
if PATH="$FAKE_BIN:$PATH" FAKE_R2="$FAKE_R2" FAKE_PROBE_STATUS=500 \
    "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/no-delta-publication.json" \
    --dry-run > "$TMP_ROOT/dry-run-500.out" 2>&1; then
    fail "dry-run HTTP 500 probe must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-unreachable' "$TMP_ROOT/dry-run-500.out"

mv "$TMP_ROOT/$DELTA" "$CANDIDATE/$DELTA"
cp "$TMP_ROOT/releases.original" "$CANDIDATE/releases.win.json"
cp "$TMP_ROOT/assets.original" "$CANDIDATE/assets.win.json"
cp "$TMP_ROOT/manifest.original" "$CANDIDATE/$MANIFEST_NAME"
cp "$TMP_ROOT/finalization.original" "$TMP_ROOT/finalization.json"
cp "$TMP_ROOT/clearance.original" "$TMP_ROOT/clearance.json"

for mutation in '.[2] = .[0]' '.[0].Type = "Full"' '.[0].RelativeFileName = "unexpected.exe"' '.[0:3]' '. + [.[0]]'; do
    jq "$mutation" "$TMP_ROOT/assets.original" > "$CANDIDATE/assets.win.json"
    jq --arg sha "$(sha256sum "$CANDIDATE/assets.win.json" | awk '{print $1}')" \
        --argjson bytes "$(wc -c < "$CANDIDATE/assets.win.json" | tr -d ' ')" \
        '(.artifacts[] | select(.path == "assets.win.json")) |= (.sha256=$sha | .bytes=$bytes)' \
        "$TMP_ROOT/manifest.original" > "$CANDIDATE/$MANIFEST_NAME"
    changed_sha="$(sha256sum "$CANDIDATE/$MANIFEST_NAME" | awk '{print $1}')"
    jq --arg sha "$changed_sha" '.companion_manifest.sha256=$sha' "$TMP_ROOT/finalization.original" > "$TMP_ROOT/finalization.json"
    jq --arg sha "$changed_sha" '.companion_manifest_sha256=$sha' "$TMP_ROOT/clearance.original" > "$TMP_ROOT/clearance.json"
    : > "$WITNESS"
    if run_publish >"$TMP_ROOT/assets-invalid.out" 2>&1; then fail "invalid asset membership must fail: $mutation"; fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'assets.win.json does not name the exact current artifacts' "$TMP_ROOT/assets-invalid.out"
    assert test ! -s "$WITNESS"
done
cp "$TMP_ROOT/assets.original" "$CANDIDATE/assets.win.json"
cp "$TMP_ROOT/manifest.original" "$CANDIDATE/$MANIFEST_NAME"
cp "$TMP_ROOT/finalization.original" "$TMP_ROOT/finalization.json"
cp "$TMP_ROOT/clearance.original" "$TMP_ROOT/clearance.json"

# Global shared trust.cbor alone (without Windows offer.cose) MUST still allow
# a verified pre-bridge Windows publish without PQ inputs.
mkdir -p "$FAKE_R2/solstone/update-auth/v1"
printf 'unrelated-global-trust-placeholder' > "$FAKE_R2/solstone/update-auth/v1/trust.cbor"

: > "$WITNESS"
if CORRUPT_PUBLIC_KEY="solstone-windows/$FULL.minisig" run_publish > "$TMP_ROOT/signature-readback.out" 2>&1; then
    fail "signature readback mismatch must hold feed promotion"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert test -z "$(awk '$1 == "put" && ($2 == "solstone-windows/releases.win.json" || $2 == "solstone-windows/RELEASES") {print}' "$WITNESS")"
assert test ! -f "$TMP_ROOT/publication.json"

run_publish >/dev/null
assert jq -e '.schema == "solstone.windows.origin-publication.v1" and .public_byte_verification == true and (.pq == null)' "$TMP_ROOT/publication.json" >/dev/null
last_put="$(awk '$1 == "put" && $2 != "solstone-windows/.publication-lock.json" {value=$2} END {print value}' "$WITNESS")"
assert test "$last_put" = "solstone-windows/releases.win.json"
assert test -f "$FAKE_R2/solstone-windows/v/$VERSION/rust-release-finalization.json"
assert cmp -s "$FAKE_R2/solstone-windows/$FULL" "$CANDIDATE/$FULL"
assert cmp -s "$FAKE_R2/solstone-windows/$FULL.minisig" "$SIGNATURE"
assert cmp -s "$FAKE_R2/solstone-windows/v/$VERSION/$FULL.minisig" "$SIGNATURE"
assert jq -e --arg signature "$FULL.minisig" --arg sha "$(sha256sum "$SIGNATURE" | awk '{print $1}')" \
    '.package_signature.filename == $signature and .package_signature.sha256 == $sha' "$TMP_ROOT/publication.json" >/dev/null
assert cmp -s "$FAKE_R2/solstone-windows/CHANGELOG.md" "$SOURCE/CHANGELOG.md"
assert test "$(grep -Fxc "put solstone-windows/CHANGELOG.md" "$WITNESS")" = 1
rm -rf "$FAKE_R2/solstone"

jq -n '{schema:"solstone.origin-publication-lock.v1",state:"held",product:"solstone-windows",
  operation_id:"immediate-next-owner",version:"2.0.1",source_commit:"0000000000000000000000000000000000000000",
  tooling_commit:"0000000000000000000000000000000000000000",acquired_at:"2026-09-09T01:50:00Z"}' \
  > "$TMP_ROOT/immediate-next-owner.json"
rm -f "$TMP_ROOT/publication.json"
: > "$WITNESS"
FAKE_NEXT_OWNER_AFTER_RELEASE=1 FAKE_NEXT_OWNER_SOURCE="$TMP_ROOT/immediate-next-owner.json" \
  run_publish > "$TMP_ROOT/immediate-next-owner.out"
assert test -f "$TMP_ROOT/publication.json"
assert cmp -s "$FAKE_R2/solstone-windows/.publication-lock.json" "$TMP_ROOT/immediate-next-owner.json"
assert grep -Fq 'unlocked solstone-windows/.publication-lock.json' "$TMP_ROOT/immediate-next-owner.out"
assert grep -Fq 'published and verified solstone-windows 2.0.0' "$TMP_ROOT/immediate-next-owner.out"
jq -n '{schema:"solstone.origin-publication-lock.v1",state:"available",product:"solstone-windows",
  released_operation_id:"test-reset"}' > "$FAKE_R2/solstone-windows/.publication-lock.json"

race_equal_key="solstone-windows/v/$VERSION/$SETUP"
rm "$FAKE_R2/$race_equal_key" "$FAKE_R2/.race-fired" 2>/dev/null || true
: > "$WITNESS"
FAKE_RACE_KEY="$race_equal_key" FAKE_RACE_SOURCE="$CANDIDATE/$SETUP" run_publish >"$TMP_ROOT/race-equal.out"
assert cmp -s "$FAKE_R2/$race_equal_key" "$CANDIDATE/$SETUP"
assert grep -Fq "present  $race_equal_key (concurrent equal create)" "$TMP_ROOT/race-equal.out"
assert test "$(grep -Fxc "get $race_equal_key" "$WITNESS")" = 2

race_conflict_key="solstone-windows/v/$VERSION/$DELTA"
rm "$FAKE_R2/$race_conflict_key" "$FAKE_R2/.race-fired"
printf concurrent-different > "$TMP_ROOT/concurrent-different"
: > "$WITNESS"
if FAKE_RACE_KEY="$race_conflict_key" FAKE_RACE_SOURCE="$TMP_ROOT/concurrent-different" run_publish >"$TMP_ROOT/race-conflict.out" 2>&1; then
    fail "concurrent different immutable create must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq "concurrent create committed different bytes at $race_conflict_key" "$TMP_ROOT/race-conflict.out"
assert test "$(cat "$FAKE_R2/$race_conflict_key")" = concurrent-different
cp "$CANDIDATE/$DELTA" "$FAKE_R2/$race_conflict_key"
rm "$FAKE_R2/.race-fired"

: > "$WITNESS"
run_publish >/dev/null
assert test -z "$(awk '$1 == "put" && $2 != "solstone-windows/.publication-lock.json" {print}' "$WITNESS")"

jq -n '{schema:"solstone.origin-publication-lock.v1",state:"held",product:"solstone-windows",
  operation_id:"other-publisher",version:"9.9.9",source_commit:"0000000000000000000000000000000000000000",
  tooling_commit:"0000000000000000000000000000000000000000",acquired_at:"2026-09-09T00:00:00Z"}' \
  > "$FAKE_R2/solstone-windows/.publication-lock.json"
: > "$WITNESS"
if run_publish >"$TMP_ROOT/lock-held.out" 2>&1; then fail "held publication lock must block another publisher"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'publication-lock-held' "$TMP_ROOT/lock-held.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
jq -n '{schema:"solstone.origin-publication-lock.v1",state:"available",product:"solstone-windows",
  released_operation_id:"test-reset"}' > "$FAKE_R2/solstone-windows/.publication-lock.json"

mkdir -p "$FAKE_R2/solstone-windows"
printf collision > "$FAKE_R2/solstone-windows/$FULL"
: > "$WITNESS"
if run_publish >"$TMP_ROOT/collision.out" 2>&1; then fail "immutable collision must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq "object-immutable: solstone-windows/$FULL" "$TMP_ROOT/collision.out"
assert test -z "$(awk '$1 == "put" && $2 == "solstone-windows/releases.win.json" {print}' "$WITNESS")"

rm -rf "$FAKE_R2"
mkdir "$FAKE_R2"
: > "$WITNESS"
if SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    SOLSTONE_ORIGIN_FAIL_AFTER=immutable run_publish >"$TMP_ROOT/interrupted.out" 2>&1; then fail "injected interruption must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert test ! -f "$FAKE_R2/solstone-windows/releases.win.json"
run_publish >/dev/null
assert cmp -s "$FAKE_R2/solstone-windows/releases.win.json" "$CANDIDATE/releases.win.json"

jq '(.Assets[].Version) = "1.9.9"' "$CANDIDATE/releases.win.json" > "$FAKE_R2/solstone-windows/releases.win.json"
jq '(.Assets[].Version) = "9.9.9"' "$CANDIDATE/releases.win.json" > "$TMP_ROOT/concurrent-newer-feed.json"
rm -f "$TMP_ROOT/publication.json" "$FAKE_R2/.mutation-fired"
: > "$WITNESS"
if FAKE_MUTATE_BEFORE_KEY="solstone-windows/releases.win.json" \
    FAKE_MUTATE_SOURCE="$TMP_ROOT/concurrent-newer-feed.json" \
    run_publish >"$TMP_ROOT/stale-feed.out" 2>&1; then
    fail "stale concurrent publisher must not regress the feed"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-conflict: mutable promotion lost snapshot at solstone-windows/releases.win.json' "$TMP_ROOT/stale-feed.out"
assert cmp -s "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/concurrent-newer-feed.json"
assert test ! -f "$TMP_ROOT/publication.json"
cp "$CANDIDATE/releases.win.json" "$FAKE_R2/solstone-windows/releases.win.json"
rm -f "$FAKE_R2/.mutation-fired"

rm -f "$TMP_ROOT/publication.json"
if CORRUPT_PUBLIC_KEY="solstone-windows/v/$VERSION/$FULL" run_publish >"$TMP_ROOT/public-mismatch.out" 2>&1; then
    fail "public archive byte mismatch must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq "public GET differs for v/$VERSION/$FULL" "$TMP_ROOT/public-mismatch.out"
assert test ! -f "$TMP_ROOT/publication.json"

cp "$CANDIDATE/$SETUP" "$TMP_ROOT/setup.original"
printf tampered > "$CANDIDATE/$SETUP"
: > "$WITNESS"
if run_publish >"$TMP_ROOT/tamper.out" 2>&1; then fail "candidate tamper must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'digest-mismatch' "$TMP_ROOT/tamper.out"
assert test ! -s "$WITNESS"
mv "$TMP_ROOT/setup.original" "$CANDIDATE/$SETUP"

jq '.version="9.9.9"' "$TMP_ROOT/clearance.json" > "$TMP_ROOT/clearance-bad.json"
mv "$TMP_ROOT/clearance.json" "$TMP_ROOT/clearance-good.json"
mv "$TMP_ROOT/clearance-bad.json" "$TMP_ROOT/clearance.json"
: > "$WITNESS"
if run_publish >"$TMP_ROOT/clearance.out" 2>&1; then fail "mismatched clearance must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'clearance-invalid' "$TMP_ROOT/clearance.out"
assert test ! -s "$WITNESS"

mv "$TMP_ROOT/clearance-good.json" "$TMP_ROOT/clearance.json"
jq '(.Assets[].Version) = "9.9.9"' "$CANDIDATE/releases.win.json" > "$FAKE_R2/solstone-windows/releases.win.json"
: > "$WITNESS"
if run_publish >"$TMP_ROOT/downgrade.out" 2>&1; then fail "live feed downgrade must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'latest-refused: candidate 2.0.0 is older than live 9.9.9' "$TMP_ROOT/downgrade.out"
assert test -z "$(awk '$1 == "put" && $2 != "solstone-windows/.publication-lock.json" {print}' "$WITNESS")"

# ── Positive pre-bridge provenance guards (real AND --dry-run, 0 writes) ─────

test_provenance_refusal() {
    local label="$1" src_dir="$2" cand_dir="$3" sig_file="$4" fin_file="$5" clr_file="$6"
    rm -rf "$FAKE_R2"
    mkdir -p "$FAKE_R2"
    : > "$WITNESS"
    if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$PUBLISHER" --candidate-dir "$cand_dir" --package-signature "$sig_file" \
        --finalization-receipt "$fin_file" --source-checkout "$src_dir" \
        --clearance "$clr_file" --receipt "$TMP_ROOT/prov-$label.json" >"$TMP_ROOT/prov-$label.out" 2>&1; then
        fail "provenance refusal (real) must fail: $label"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'pq-required' "$TMP_ROOT/prov-$label.out"
    assert test ! -s "$WITNESS"

    if PATH="$FAKE_BIN:$PATH" FAKE_R2="$FAKE_R2" \
        "$PUBLISHER" --candidate-dir "$cand_dir" --package-signature "$sig_file" \
        --finalization-receipt "$fin_file" --source-checkout "$src_dir" \
        --clearance "$clr_file" --receipt "$TMP_ROOT/prov-$label.json" --dry-run >"$TMP_ROOT/prov-$label-dry.out" 2>&1; then
        fail "provenance refusal (dry-run) must fail: $label"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'pq-required' "$TMP_ROOT/prov-$label-dry.out"
}

# 1. Source commit containing packaging/keys/update-pq-root.pub.
BRIDGE_SRC_PIN="$TMP_ROOT/src-bridge-pin"
cp -a "$SOURCE" "$BRIDGE_SRC_PIN"
cp "$TOOL_REPO/packaging/keys/update-pq-root.pub" "$BRIDGE_SRC_PIN/packaging/keys/update-pq-root.pub"
git -C "$BRIDGE_SRC_PIN" add packaging/keys/update-pq-root.pub
git -C "$BRIDGE_SRC_PIN" -c user.name=test -c user.email=test@example.invalid commit -qm bridge-pin
BRIDGE_SRC_PIN_HEAD="$(git -C "$BRIDGE_SRC_PIN" rev-parse HEAD)"
CAND_PIN="$TMP_ROOT/cand-bridge-pin"
cp -a "$CANDIDATE" "$CAND_PIN"
rebuild_candidate_metadata "$CAND_PIN" "$BRIDGE_SRC_PIN_HEAD" "$EXEC_PAYLOAD" \
    "$TMP_ROOT/sig-pin.minisig" "$TMP_ROOT/fin-pin.json" "$TMP_ROOT/clr-pin.json"
test_provenance_refusal "source-root-pin" "$BRIDGE_SRC_PIN" "$CAND_PIN" \
    "$TMP_ROOT/sig-pin.minisig" "$TMP_ROOT/fin-pin.json" "$TMP_ROOT/clr-pin.json"

# 2. Source commit referencing update_auth without the key file.
BRIDGE_SRC_REF="$TMP_ROOT/src-bridge-ref"
cp -a "$SOURCE" "$BRIDGE_SRC_REF"
printf 'use pl_transport_win::update_auth;\n' >> "$BRIDGE_SRC_REF/src-tauri/src/update_feed.rs"
git -C "$BRIDGE_SRC_REF" add src-tauri/src/update_feed.rs
git -C "$BRIDGE_SRC_REF" -c user.name=test -c user.email=test@example.invalid commit -qm bridge-ref
BRIDGE_SRC_REF_HEAD="$(git -C "$BRIDGE_SRC_REF" rev-parse HEAD)"
CAND_REF="$TMP_ROOT/cand-bridge-ref"
cp -a "$CANDIDATE" "$CAND_REF"
rebuild_candidate_metadata "$CAND_REF" "$BRIDGE_SRC_REF_HEAD" "$EXEC_PAYLOAD" \
    "$TMP_ROOT/sig-ref.minisig" "$TMP_ROOT/fin-ref.json" "$TMP_ROOT/clr-ref.json"
test_provenance_refusal "source-update-auth" "$BRIDGE_SRC_REF" "$CAND_REF" \
    "$TMP_ROOT/sig-ref.minisig" "$TMP_ROOT/fin-ref.json" "$TMP_ROOT/clr-ref.json"

# 3. Unknown/synthetic source commit lacking pre-bridge markers.
SYNTH_SRC="$TMP_ROOT/src-synthetic"
mkdir -p "$SYNTH_SRC"
git -C "$SYNTH_SRC" init -q
printf '[workspace]\nmembers=[]\n' > "$SYNTH_SRC/Cargo.toml"
cp "$SOURCE/CHANGELOG.md" "$SYNTH_SRC/CHANGELOG.md"
git -C "$SYNTH_SRC" add Cargo.toml CHANGELOG.md
git -C "$SYNTH_SRC" -c user.name=test -c user.email=test@example.invalid commit -qm synth
SYNTH_HEAD="$(git -C "$SYNTH_SRC" rev-parse HEAD)"
CAND_SYNTH="$TMP_ROOT/cand-synth"
cp -a "$CANDIDATE" "$CAND_SYNTH"
rebuild_candidate_metadata "$CAND_SYNTH" "$SYNTH_HEAD" "$EXEC_PAYLOAD" \
    "$TMP_ROOT/sig-synth.minisig" "$TMP_ROOT/fin-synth.json" "$TMP_ROOT/clr-synth.json"
test_provenance_refusal "synthetic-source" "$SYNTH_SRC" "$CAND_SYNTH" \
    "$TMP_ROOT/sig-synth.minisig" "$TMP_ROOT/fin-synth.json" "$TMP_ROOT/clr-synth.json"

# 4. Packaged lib/app/solstone-windows-app.exe embeds the raw 1,952-byte update-pq-root.pub
#    (binary match across NUL/LF bytes even when source looks pre-bridge).
EMBED_EXE="$TMP_ROOT/embedded-pin-exe.bin"
python3 - "$TOOL_REPO/packaging/keys/update-pq-root.pub" "$EMBED_EXE" <<'PY'
import sys
pin = open(sys.argv[1], "rb").read()
assert len(pin) == 1952
with open(sys.argv[2], "wb") as fh:
    fh.write(b"MZ\x00\n" + b"\x90" * 128 + pin + b"\x00\r\nEND")
PY
CAND_EMBED="$TMP_ROOT/cand-embed"
cp -a "$CANDIDATE" "$CAND_EMBED"
build_zip_package "$CAND_EMBED/$FULL" "lib/app/solstone-windows-app.exe" "$EMBED_EXE" "Solstone.nuspec"
build_zip_package "$CAND_EMBED/$PORTABLE" "current/solstone-windows-app.exe" "$EMBED_EXE"
rebuild_candidate_metadata "$CAND_EMBED" "$SOURCE_COMMIT" "$EMBED_EXE" \
    "$TMP_ROOT/sig-embed.minisig" "$TMP_ROOT/fin-embed.json" "$TMP_ROOT/clr-embed.json"
test_provenance_refusal "embedded-root-pin" "$SOURCE" "$CAND_EMBED" \
    "$TMP_ROOT/sig-embed.minisig" "$TMP_ROOT/fin-embed.json" "$TMP_ROOT/clr-embed.json"

# 5. Misplaced executable path (lib/net45/ instead of lib/app/) fails before any origin call.
CAND_NET45="$TMP_ROOT/cand-net45"
cp -a "$CANDIDATE" "$CAND_NET45"
build_zip_package "$CAND_NET45/$FULL" "lib/net45/solstone-windows-app.exe" "$EXEC_PAYLOAD" "Solstone.nuspec"
rebuild_candidate_metadata "$CAND_NET45" "$SOURCE_COMMIT" "$EXEC_PAYLOAD" \
    "$TMP_ROOT/sig-net45.minisig" "$TMP_ROOT/fin-net45.json" "$TMP_ROOT/clr-net45.json"
: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$PUBLISHER" --candidate-dir "$CAND_NET45" --package-signature "$TMP_ROOT/sig-net45.minisig" \
    --finalization-receipt "$TMP_ROOT/fin-net45.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clr-net45.json" --receipt "$TMP_ROOT/prov-net45.json" >"$TMP_ROOT/prov-net45.out" 2>&1; then
    fail "package without lib/app/solstone-windows-app.exe must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'candidate-set-invalid' "$TMP_ROOT/prov-net45.out"
assert test ! -s "$WITNESS"

# ── Post-quantum authority setup (real signer via SOLPBC_UPDATE_SIGN_BIN, or faithful mock) ──

if [[ -n "${SOLPBC_UPDATE_SIGN_BIN:-}" ]]; then
    assert test -x "$SOLPBC_UPDATE_SIGN_BIN"
    SIGNER_BIN="$SOLPBC_UPDATE_SIGN_BIN"
    SIGNER_MODE="real"
else
    SIGNER_BIN="$TMP_ROOT/fake-solpbc-update-sign"
    SIGNER_MODE="mock"
    cat > "$SIGNER_BIN" <<'PY'
#!/usr/bin/env python3
import hashlib, json, os, sys

def cbor_uint(major, n):
    m = major << 5
    if n < 24: return bytes([m | n])
    if n < 256: return bytes([m | 24, n])
    if n < 65536: return bytes([m | 25]) + n.to_bytes(2, "big")
    if n < 2**32: return bytes([m | 26]) + n.to_bytes(4, "big")
    return bytes([m | 27]) + n.to_bytes(8, "big")

def cbor_enc(v):
    if isinstance(v, tuple) and v[0] == "tag":
        return cbor_uint(6, v[1]) + cbor_enc(v[2])
    if isinstance(v, int) and not isinstance(v, bool):
        return cbor_uint(0, v) if v >= 0 else cbor_uint(1, -1 - v)
    if isinstance(v, (bytes, bytearray)):
        return cbor_uint(2, len(v)) + bytes(v)
    if isinstance(v, str):
        b = v.encode("utf-8")
        return cbor_uint(3, len(b)) + b
    if isinstance(v, list):
        return cbor_uint(4, len(v)) + b"".join(cbor_enc(x) for x in v)
    if isinstance(v, dict):
        items = sorted(((cbor_enc(k), cbor_enc(val)) for k, val in v.items()), key=lambda kv: (len(kv[0]), kv[0]))
        return cbor_uint(5, len(items)) + b"".join(k + val for k, val in items)
    raise ValueError(f"unsupported {type(v)}")

class CborReader:
    def __init__(self, buf): self.buf, self.pos = buf, 0
    def take(self, n):
        if self.pos + n > len(self.buf): raise ValueError("eof")
        out = self.buf[self.pos:self.pos+n]; self.pos += n; return out
    def arg(self, info):
        if info < 24: return info
        return int.from_bytes(self.take({24:1,25:2,26:4,27:8}[info]), "big")
    def read(self):
        b = self.take(1)[0]; m, i = b >> 5, b & 0x1f; n = self.arg(i)
        if m == 0: return n
        if m == 1: return -1 - n
        if m == 2: return self.take(n)
        if m == 3: return self.take(n).decode("utf-8")
        if m == 4: return [self.read() for _ in range(n)]
        if m == 5: return {self.read(): self.read() for _ in range(n)}
        if m == 6: return ("tag", n, self.read())
        raise ValueError("bad cbor")

def cbor_dec(buf):
    r = CborReader(buf); v = r.read()
    if r.pos != len(buf): raise ValueError("trailing")
    return v

def parse_args(argv):
    opts, multi, flags = {}, {}, set()
    i = 0
    while i < len(argv):
        tok = argv[i]
        if tok == "--renew":
            flags.add("renew"); i += 1
        elif tok.startswith("--"):
            k = tok[2:]; v = argv[i+1]; i += 2
            multi.setdefault(k, []).append(v)
            opts[k] = v
        else:
            raise SystemExit(f"unexpected arg {tok}")
    return opts, multi, flags

def sha_hex(b): return hashlib.sha256(b).hexdigest()

cmd = sys.argv[1]
opts, multi, flags = parse_args(sys.argv[2:])

if cmd == "keygen":
    d, name = opts["dir"], opts["name"]
    os.makedirs(d, exist_ok=True)
    seed = hashlib.sha256(f"seed:{d}:{name}".encode()).digest()
    pub = b"".join(hashlib.sha256(seed + i.to_bytes(4, "big")).digest() for i in range(61))
    assert len(pub) == 1952
    open(os.path.join(d, f"{name}.seed"), "wb").write(seed)
    open(os.path.join(d, f"{name}.pub"), "wb").write(pub)
    print(json.dumps({"kid": sha_hex(pub)}))
elif cmd == "policy":
    root_seed = open(opts["root"], "rb").read()
    root_pub = b"".join(hashlib.sha256(root_seed + i.to_bytes(4, "big")).digest() for i in range(61))
    spec = json.load(open(opts["spec"]))
    base = os.path.dirname(os.path.abspath(opts["spec"]))
    now = int(opts.get("now", "1780000000"))
    issued = int(spec.get("issued", now))
    expires = issued + int(spec["validity_days"]) * 86400
    signers = []
    for s in spec["signers"]:
        if s["role"] != "release":
            sys.stderr.write(f"refused: signer-role: unknown role {s['role']!r}\n"); sys.exit(1)
        for sc in s["scopes"]:
            if not sc["arches"] or any(a not in ("x86_64", "aarch64") for a in sc["arches"]):
                sys.stderr.write("refused: scope-arch: scope arches must be aarch64 and/or x86_64\n"); sys.exit(1)
        pk = open(os.path.join(base, s["public_key"]), "rb").read()
        signers.append({"kid": sha_hex(pk), "role": s["role"], "scopes": s["scopes"]})
    doc = {
        "root_generation": int(spec["root_generation"]),
        "root_kid": sha_hex(root_pub),
        "generation": int(spec["generation"]),
        "issued": issued,
        "expires": expires,
        "signers": signers,
        "revoked": sorted(spec["revoked"]),
    }
    raw = json.dumps(doc, sort_keys=True).encode()
    open(opts["out"], "wb").write(raw)
    print(json.dumps({"generation": doc["generation"], "sha256": sha_hex(raw)}))
elif cmd == "transition":
    old_seed = open(opts["old-root"], "rb").read()
    new_seed = open(opts["new-root"], "rb").read()
    old_pub = b"".join(hashlib.sha256(old_seed + i.to_bytes(4, "big")).digest() for i in range(61))
    new_pub = b"".join(hashlib.sha256(new_seed + i.to_bytes(4, "big")).digest() for i in range(61))
    fg = int(opts["from-generation"])
    doc = {"from_generation": fg, "to_generation": fg + 1, "old_kid": sha_hex(old_pub), "new_kid": sha_hex(new_pub)}
    open(opts["out"], "wb").write(json.dumps(doc, sort_keys=True).encode())
    print(json.dumps(doc))
elif cmd == "bundle":
    pol = json.loads(open(opts["policy"], "rb").read().decode())
    trs = [json.loads(open(p, "rb").read().decode()) for p in multi.get("transition", [])]
    out = json.dumps({"policy": pol, "transitions": trs}, sort_keys=True).encode()
    open(opts["out"], "wb").write(out)
    print(json.dumps({"sha256": sha_hex(out)}))
elif cmd == "offer":
    cfg = json.load(open(opts["config"]))
    base = os.path.dirname(os.path.abspath(opts["config"]))
    h = json.load(open(opts["handoff"]))
    prod, lane = h["product"], h["lane"]
    pc = cfg["products"][prod]
    leaf_path = pc.get("leaf_seed") or cfg["leaf_seed"]
    leaf_seed = open(os.path.join(base, leaf_path), "rb").read()
    leaf_pub = b"".join(hashlib.sha256(leaf_seed + i.to_bytes(4, "big")).digest() for i in range(61))
    leaf_kid = sha_hex(leaf_pub)
    now = int(opts.get("now", "1780000000"))
    bdoc = json.loads(open(opts["bundle"], "rb").read().decode())
    pol = bdoc["policy"]
    if leaf_kid in pol["revoked"] or not any(s["kid"] == leaf_kid for s in pol["signers"]):
        sys.stderr.write("leaf-not-authorized\n"); sys.exit(1)
    ledger_dir = opts.get("ledger") or os.path.join(base, cfg["ledger"])
    os.makedirs(ledger_dir, exist_ok=True)
    seq_file = os.path.join(ledger_dir, f"{prod}.{lane}.seq")
    seq = max(now, int(open(seq_file).read().strip()) + 1 if os.path.exists(seq_file) else 1)
    if opts["published-head"] != "none":
        prev = cbor_dec(cbor_dec(open(opts["published-head"], "rb").read())[2][2])
        seq = max(seq, prev["sequence"] + 1)
    open(seq_file, "w").write(str(seq))
    targets = []
    for t in h["targets"]:
        staged_p = os.path.join(opts["staged"], t["path"])
        data = open(staged_p, "rb").read()
        if len(data) != t["length"] or sha_hex(data) != t["sha256"]:
            sys.stderr.write("staged-mismatch\n"); sys.exit(1)
        targets.append({
            "path": t["path"], "kind": t["kind"], "arch": t["arch"],
            "length": t["length"], "sha256": bytes.fromhex(t["sha256"]),
        })
    expires = now + 7 * 86400
    payload = {
        "schema": "solpbc-update-auth/1",
        "product": prod, "lane": lane,
        "sequence": seq, "issued": now, "expires": expires,
        "policy_generation": pol["generation"],
        "release": h["release"],
        "targets": targets,
        "advisories": [],
    }
    prot = cbor_enc({4: bytes.fromhex(leaf_kid)})
    cose = cbor_enc(("tag", 18, [prot, {}, cbor_enc(payload), b"mock-sig-" + bytes.fromhex(leaf_kid[:8])]))
    open(opts["out"], "wb").write(cose)
    print(json.dumps({
        "result": "renewed" if "renew" in flags else "issued",
        "sequence": seq, "coordinate": h["release"]["coordinate"],
        "sha256": sha_hex(cose), "expires": expires, "leaf_kid": leaf_kid,
        "policy_generation": pol["generation"],
    }))
elif cmd == "verify":
    root_pub = open(opts["root-pub"], "rb").read()
    cur_gen, cur_kid = 1, sha_hex(root_pub)
    bdoc = json.loads(open(opts["bundle"], "rb").read().decode())
    for tr in bdoc["transitions"]:
        if tr["from_generation"] != cur_gen or tr["old_kid"] != cur_kid:
            sys.stderr.write("bad-transition\n"); sys.exit(1)
        cur_gen, cur_kid = tr["to_generation"], tr["new_kid"]
    pol = bdoc["policy"]
    if pol["root_generation"] != cur_gen or pol["root_kid"] != cur_kid:
        sys.stderr.write("policy-root-mismatch\n"); sys.exit(1)
    now = int(opts.get("now", "1780000000"))
    if now >= pol["expires"]:
        sys.stderr.write("policy-expired\n"); sys.exit(1)
    res = {
        "result": "accepted",
        "root_generation": pol["root_generation"],
        "root_kid": pol["root_kid"],
        "policy_generation": pol["generation"],
        "policy_expires": pol["expires"],
        "signers": len(pol["signers"]),
    }
    if "offer" in opts:
        outer = cbor_dec(open(opts["offer"], "rb").read())
        prot = cbor_dec(outer[2][0])
        kid = prot[4].hex()
        pay = cbor_dec(outer[2][2])
        if pay["product"] != opts["product"] or pay["lane"] != opts["lane"]:
            sys.stderr.write("offer-scope\n"); sys.exit(1)
        if now >= pay["expires"]:
            sys.stderr.write("offer-expired\n"); sys.exit(1)
        if kid in pol["revoked"]:
            sys.stderr.write("leaf-revoked\n"); sys.exit(1)
        matched = [s for s in pol["signers"] if s["kid"] == kid]
        if not matched:
            sys.stderr.write("leaf-unknown\n"); sys.exit(1)
        allowed = any(sc["product"] == opts["product"] and opts["lane"] in sc["lanes"] for sc in matched[0]["scopes"])
        if not allowed:
            sys.stderr.write("leaf-scope\n"); sys.exit(1)
        if "staged" in opts:
            for t in pay["targets"]:
                data = open(os.path.join(opts["staged"], t["path"]), "rb").read()
                if len(data) != t["length"] or data and hashlib.sha256(data).digest() != t["sha256"]:
                    sys.stderr.write("staged-mismatch\n"); sys.exit(1)
        res["offer"] = {
            "sequence": pay["sequence"],
            "coordinate": pay["release"]["coordinate"],
            "expires": pay["expires"],
            "targets": len(pay["targets"]),
            "advisory_sequence": None,
        }
    print(json.dumps(res))
elif cmd == "promote-check":
    cand_bytes = open(opts["candidate"], "rb").read()
    cand_pay = cbor_dec(cbor_dec(cand_bytes)[2][2])
    csha = sha_hex(cand_bytes)
    cur = opts["current"]
    if cur == "none":
        print(json.dumps({"result": "promote", "expected_previous": None, "candidate_sha256": csha, "sequence": cand_pay["sequence"]}))
    else:
        cur_bytes = open(cur, "rb").read()
        cur_sha = sha_hex(cur_bytes)
        if cur_bytes == cand_bytes:
            print(json.dumps({"result": "noop", "expected_previous": cur_sha, "candidate_sha256": csha, "sequence": cand_pay["sequence"]}))
        else:
            cur_pay = cbor_dec(cbor_dec(cur_bytes)[2][2])
            if cand_pay["sequence"] <= cur_pay["sequence"]:
                sys.stderr.write("promotion-backward\n"); sys.exit(1)
            print(json.dumps({"result": "promote", "expected_previous": cur_sha, "candidate_sha256": csha, "sequence": cand_pay["sequence"]}))
else:
    sys.stderr.write(f"unknown cmd {cmd}\n"); sys.exit(2)
PY
    chmod +x "$SIGNER_BIN"
fi

PQ_DIR="$TMP_ROOT/pq"
PQ_KEYS="$PQ_DIR/keys"
PQ_LEDGER="$PQ_DIR/ledger"
mkdir -p "$PQ_KEYS" "$PQ_LEDGER" "$PQ_DIR/linux-staged/solstone-linux-tree" "$PQ_DIR/win-staged/solstone-windows"

ROOT1_KID="$("$SIGNER_BIN" keygen --dir "$PQ_KEYS" --name root1 --authority test | jq -er '.kid')"
"$SIGNER_BIN" keygen --dir "$PQ_KEYS" --name root2 --authority test >/dev/null
LINUX_LEAF_KID="$("$SIGNER_BIN" keygen --dir "$PQ_KEYS" --name linux-leaf --authority test | jq -er '.kid')"
WIN_LEAF_KID="$("$SIGNER_BIN" keygen --dir "$PQ_KEYS" --name win-leaf --authority test | jq -er '.kid')"
WIN_LEAF2_KID="$("$SIGNER_BIN" keygen --dir "$PQ_KEYS" --name win-leaf2 --authority test | jq -er '.kid')"
PQ_ROOT_PUB="$PQ_KEYS/root1.pub"

# Minisign key for Linux fixture target.
minisign -G -W -p "$PQ_KEYS/linux-native.pub" -s "$PQ_KEYS/linux-native.key" > "$PQ_DIR/linux-kg.log" 2>&1
printf 'linux-archive-bytes' > "$PQ_DIR/linux-staged/solstone-linux-tree/solstone-1.0.0.tar.gz"
minisign -S -s "$PQ_KEYS/linux-native.key" \
    -m "$PQ_DIR/linux-staged/solstone-linux-tree/solstone-1.0.0.tar.gz" \
    -x "$PQ_DIR/linux-staged/solstone-linux-tree/solstone-1.0.0.tar.gz.minisig" \
    -t "solstone linux archive 1.0.0" > "$PQ_DIR/linux-sign.log" 2>&1
LINUX_SHA="$(sha256sum "$PQ_DIR/linux-staged/solstone-linux-tree/solstone-1.0.0.tar.gz" | awk '{print $1}')"
LINUX_BYTES="$(wc -c < "$PQ_DIR/linux-staged/solstone-linux-tree/solstone-1.0.0.tar.gz" | tr -d ' ')"

cp "$TOOL_REPO/packaging/keys/solstone-release.pub" "$PQ_KEYS/win-native.pub"
cp "$CANDIDATE/$FULL" "$PQ_DIR/win-staged/solstone-windows/$FULL"
cp "$SIGNATURE" "$PQ_DIR/win-staged/solstone-windows/$FULL.minisig"
WIN_SHA="$(sha256sum "$CANDIDATE/$FULL" | awk '{print $1}')"
WIN_BYTES="$(wc -c < "$CANDIDATE/$FULL" | tr -d ' ')"

cat > "$PQ_DIR/config.json" <<EOF
{
  "schema": "solpbc-update-signer-config/1",
  "authority": "test",
  "root": {"generation": 1, "public_key": "keys/root1.pub", "kid": "$ROOT1_KID"},
  "leaf_seed": "keys/linux-leaf.seed",
  "ledger": "ledger",
  "products": {
    "solstone-linux-tree": {
      "lanes": ["release"],
      "native_keys": {"archive": "keys/linux-native.pub"},
      "required_receipts": {"tarball": "archive"},
      "required_targets": []
    },
    "solstone-windows-x86_64": {
      "leaf_seed": "keys/win-leaf.seed",
      "lanes": ["release"],
      "revision": 0,
      "exact_targets": true,
      "native_keys": {"pkg": "keys/win-native.pub"},
      "required_receipts": {"full-package": "pkg"},
      "required_targets": [
        {
          "path": "solstone-windows/Solstone-{coordinate}-full.nupkg",
          "kind": "full-package",
          "arch": "x86_64",
          "receipt": "pkg",
          "trusted_comment": "package {file}"
        }
      ]
    }
  }
}
EOF

# Policy gen 1 (root 1): linux-leaf only (Linux live before Windows joins).
cat > "$PQ_DIR/policy-g1.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 1,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": []
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g1.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g1.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g1.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g1.cbor" >/dev/null

# Policy gen 2 (root 1): linux-leaf + win-leaf.
cat > "$PQ_DIR/policy-g2.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 2,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": []
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g2.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g2.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g2.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g2.cbor" >/dev/null

# Conflicting policy gen 2 (root 1): different validity_days -> same (1,2), different bytes.
cat > "$PQ_DIR/policy-g2-alt.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 2,
  "validity_days": 89,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": []
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g2-alt.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g2-alt.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g2-alt.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g2-alt.cbor" >/dev/null

# Policy gen 3 (root 1): linux-leaf + win-leaf + win-leaf2 (compatible newer trust).
cat > "$PQ_DIR/policy-g3-compat.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 3,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf2.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": []
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g3-compat.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g3-compat.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g3-compat.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g3-compat.cbor" >/dev/null

# Policy gen 3 (root 1): revokes win-leaf (incompatible newer trust).
cat > "$PQ_DIR/policy-g3-revoke.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 3,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf2.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": ["$WIN_LEAF_KID"]
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g3-revoke.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g3-revoke.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g3-revoke.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g3-revoke.cbor" >/dev/null

# Crossed tuple: root_generation=2, policy_generation=1 (crosses live (1, 2)).
"$SIGNER_BIN" transition --old-root "$PQ_KEYS/root1.seed" --new-root "$PQ_KEYS/root2.seed" \
    --from-generation 1 --now "$TEST_NOW" --out "$PQ_DIR/tr-1-2.cbor" >/dev/null
cat > "$PQ_DIR/policy-r2-g1.spec.json" <<EOF
{
  "root_generation": 2,
  "generation": 1,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/linux-leaf.pub", "role": "release", "scopes": [{"product": "solstone-linux-tree", "lanes": ["release"], "arches": ["x86_64"]}]},
    {"public_key": "keys/win-leaf.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": []
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root2.seed" --spec "$PQ_DIR/policy-r2-g1.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-r2-g1.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-r2-g1.cose" --transition "$PQ_DIR/tr-1-2.cbor" \
    --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-r2-g1.cbor" >/dev/null

# Policy gen 2 that revokes linux-leaf (candidate advance would break Linux!).
cat > "$PQ_DIR/policy-g2-break-linux.spec.json" <<EOF
{
  "root_generation": 1,
  "generation": 2,
  "validity_days": 90,
  "issued": $TEST_NOW,
  "signers": [
    {"public_key": "keys/win-leaf.pub", "role": "release", "scopes": [{"product": "solstone-windows-x86_64", "lanes": ["release"], "arches": ["x86_64"]}]}
  ],
  "revoked": ["$LINUX_LEAF_KID"]
}
EOF
"$SIGNER_BIN" policy --root "$PQ_KEYS/root1.seed" --spec "$PQ_DIR/policy-g2-break-linux.spec.json" --now "$TEST_NOW" --out "$PQ_DIR/policy-g2-break-linux.cose" >/dev/null
"$SIGNER_BIN" bundle --policy "$PQ_DIR/policy-g2-break-linux.cose" --root-pub "$PQ_ROOT_PUB" --now "$TEST_NOW" --out "$PQ_DIR/trust-g2-break-linux.cbor" >/dev/null

# Sign Linux live offer under gen 1.
jq -n --arg sha "$LINUX_SHA" --argjson bytes "$LINUX_BYTES" \
    '{schema:"solpbc-update-handoff/1", product:"solstone-linux-tree", lane:"release",
      release:{coordinate:"1.0.0-r1", version:[1,0,0], revision:1},
      targets:[{path:"solstone-linux-tree/solstone-1.0.0.tar.gz", kind:"tarball", arch:"x86_64", length:$bytes, sha256:$sha}]}' \
    > "$PQ_DIR/linux-handoff.json"
"$SIGNER_BIN" offer --config "$PQ_DIR/config.json" --handoff "$PQ_DIR/linux-handoff.json" \
    --staged "$PQ_DIR/linux-staged" --bundle "$PQ_DIR/trust-g1.cbor" \
    --published-head none --now "$TEST_NOW" --out "$PQ_DIR/linux-offer.cose" >/dev/null

# Sign Windows candidate offer (seq 1) under gen 2.
jq -n --arg path "solstone-windows/$FULL" --arg sha "$WIN_SHA" --argjson bytes "$WIN_BYTES" \
    '{schema:"solpbc-update-handoff/1", product:"solstone-windows-x86_64", lane:"release",
      release:{coordinate:"2.0.0", version:[2,0,0], revision:0},
      targets:[{path:$path, kind:"full-package", arch:"x86_64", length:$bytes, sha256:$sha}]}' \
    > "$PQ_DIR/win-handoff.json"
WIN_OFFER_1_SEQ="$("$SIGNER_BIN" offer --config "$PQ_DIR/config.json" --handoff "$PQ_DIR/win-handoff.json" \
    --staged "$PQ_DIR/win-staged" --bundle "$PQ_DIR/trust-g2.cbor" \
    --published-head none --now "$TEST_NOW" --out "$PQ_DIR/win-offer-1.cose" | jq -er '.sequence')"

run_publish_pq() {
    EXPECT_ISOLATED_AWS=1 AWS_SHARED_CREDENTIALS_FILE="$TMP_ROOT/do-not-read-creds" \
        AWS_CONFIG_FILE="$TMP_ROOT/do-not-read-config" AWS_PROFILE=prod-forbidden \
        SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        run_publish --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" --pq-now "$TEST_NOW" "$@"
}

# ── Fixture/test endpoint & production root-pin gate refusals (0 IO / 0 creds) ──

# Partial/mixed endpoint config (only one loopback env var set) must fail before IO/creds.
for mode in origin-only r2-only; do
    : > "$WITNESS"
    if [[ "$mode" == "origin-only" ]]; then
        env_args=(SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT=)
    else
        env_args=(SOLSTONE_ORIGIN_TEST_URL= SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL")
    fi
    if env "${env_args[@]}" PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
        --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
        --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/part.json" >"$TMP_ROOT/part-$mode.out" 2>&1; then
        fail "partial fixture endpoint ($mode) must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/part-$mode.out"
    assert test ! -s "$WITNESS"

    if env "${env_args[@]}" PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
        --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
        --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/part.json" --dry-run >"$TMP_ROOT/part-$mode-dry.out" 2>&1; then
        fail "partial fixture endpoint ($mode --dry-run) must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/part-$mode-dry.out"
    assert test ! -s "$WITNESS"

    if env "${env_args[@]}" PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
        --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
        --receipt "$TMP_ROOT/part-renew.json" >"$TMP_ROOT/part-renew-$mode.out" 2>&1; then
        fail "renew partial fixture endpoint ($mode) must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/part-renew-$mode.out"
    assert test ! -s "$WITNESS"
done

# Non-loopback or invalid-port test URLs must fail before IO/creds.
for bad_url in "https://updates.example.invalid:443" "http://192.0.2.1:8080" "http://127.0.0.1:0" "http://127.0.0.1:70000" "https://127.0.0.1:18080"; do
    : > "$WITNESS"
    if SOLSTONE_ORIGIN_TEST_URL="$bad_url" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        run_publish --dry-run >"$TMP_ROOT/bad-url-o.out" 2>&1; then
        fail "non-loopback origin test URL must fail: $bad_url"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/bad-url-o.out"
    assert test ! -s "$WITNESS"

    if SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$bad_url" \
        run_publish >"$TMP_ROOT/bad-url-r.out" 2>&1; then
        fail "non-loopback R2 test endpoint must fail: $bad_url"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/bad-url-r.out"
    assert test ! -s "$WITNESS"

    if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        SOLSTONE_ORIGIN_TEST_URL="$bad_url" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
        --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
        --receipt "$TMP_ROOT/bad-renew.json" >"$TMP_ROOT/bad-url-renew.out" 2>&1; then
        fail "renew non-loopback test URL must fail: $bad_url"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/bad-url-renew.out"
    assert test ! -s "$WITNESS"
done

# Missing explicit test credentials in fixture mode must fail before IO (including --dry-run).
for cred_case in no-key no-secret; do
    if [[ "$cred_case" == "no-key" ]]; then
        c_args=(AWS_ACCESS_KEY_ID= AWS_SECRET_ACCESS_KEY=test)
    else
        c_args=(AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=)
    fi
    : > "$WITNESS"
    if env "${c_args[@]}" SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
        --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
        --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/nocred.json" --dry-run >"$TMP_ROOT/nocred-$cred_case.out" 2>&1; then
        fail "fixture mode dry-run without $cred_case must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-auth-missing' "$TMP_ROOT/nocred-$cred_case.out"
    assert test ! -s "$WITNESS"

    if env "${c_args[@]}" SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
        "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
        --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
        --receipt "$TMP_ROOT/nocred-renew.json" >"$TMP_ROOT/nocred-renew-$cred_case.out" 2>&1; then
        fail "renew fixture mode without $cred_case must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'origin-auth-missing' "$TMP_ROOT/nocred-renew-$cred_case.out"
    assert test ! -s "$WITNESS"
done

# SOLSTONE_ORIGIN_FAIL_AFTER without full fixture mode must fail before IO/creds (real & --dry-run, both scripts).
: > "$WITNESS"
if SOLSTONE_ORIGIN_FAIL_AFTER=immutable PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/fa.json" --dry-run >"$TMP_ROOT/fa-pub-dry.out" 2>&1; then
    fail "SOLSTONE_ORIGIN_FAIL_AFTER outside fixture mode (--dry-run) must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/fa-pub-dry.out"
assert test ! -s "$WITNESS"

if SOLSTONE_ORIGIN_FAIL_AFTER=immutable run_publish >"$TMP_ROOT/fa-pub.out" 2>&1; then
    fail "SOLSTONE_ORIGIN_FAIL_AFTER outside fixture mode must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/fa-pub.out"
assert test ! -s "$WITNESS"

if SOLSTONE_ORIGIN_FAIL_AFTER=pq-immutable PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/fa-renew.json" >"$TMP_ROOT/fa-renew.out" 2>&1; then
    fail "renew SOLSTONE_ORIGIN_FAIL_AFTER outside fixture mode must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-config-invalid' "$TMP_ROOT/fa-renew.out"
assert test ! -s "$WITNESS"

# Production mode (fixture mode inactive) MUST refuse any non-production 1,952-byte
# --pq-root-pub BEFORE credential checks, lock, or origin IO (even on --dry-run).
: > "$WITNESS"
if env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u SOLSTONE_R2_ACCOUNT_ID \
    PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/bad-pin.json" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-signer-bin "$SIGNER_BIN" \
    --pq-root-pub "$PQ_ROOT_PUB" >"$TMP_ROOT/prod-bad-pin-real.out" 2>&1; then
    fail "explicit non-production --pq-root-pub in production mode must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-root-pin-mismatch' "$TMP_ROOT/prod-bad-pin-real.out"
assert test ! -s "$WITNESS"

if env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u SOLSTONE_R2_ACCOUNT_ID \
    PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/bad-pin.json" --dry-run \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-signer-bin "$SIGNER_BIN" \
    --pq-root-pub "$PQ_ROOT_PUB" >"$TMP_ROOT/prod-bad-pin-dry.out" 2>&1; then
    fail "explicit non-production --pq-root-pub in production --dry-run must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-root-pin-mismatch' "$TMP_ROOT/prod-bad-pin-dry.out"
assert test ! -s "$WITNESS"

if env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u SOLSTONE_R2_ACCOUNT_ID \
    PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/bad-pin-renew.json" >"$TMP_ROOT/prod-bad-pin-renew.out" 2>&1; then
    fail "renew explicit non-production --pq-root-pub in production mode must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-root-pin-mismatch' "$TMP_ROOT/prod-bad-pin-renew.out"
assert test ! -s "$WITNESS"

# Replaced default packaging/keys/update-pq-root.pub in production mode must also fail pq-root-pin-mismatch.
BAD_TOOL_REPO="$TMP_ROOT/bad-tool-repo"
cp -a "$TOOL_REPO" "$BAD_TOOL_REPO"
cp "$PQ_ROOT_PUB" "$BAD_TOOL_REPO/packaging/keys/update-pq-root.pub"
git -C "$BAD_TOOL_REPO" add packaging/keys/update-pq-root.pub
git -C "$BAD_TOOL_REPO" -c user.name=test -c user.email=test@example.invalid commit -qm bad-pin
: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    "$BAD_TOOL_REPO/scripts/publish-origin.sh" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/bad-default-pin.json" --dry-run >"$TMP_ROOT/prod-bad-default-pin.out" 2>&1; then
    fail "tampered default update-pq-root.pub in production mode must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-root-pin-mismatch' "$TMP_ROOT/prod-bad-default-pin.out"
assert test ! -s "$WITNESS"

# Partial PQ flags & --pq-now without full fixture mode must fail with 0 origin calls.
: > "$WITNESS"
if run_publish --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-partial.out" 2>&1; then
    fail "partial PQ flags must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-flags-incomplete' "$TMP_ROOT/pq-partial.out"
assert test ! -s "$WITNESS"

: > "$WITNESS"
if run_publish --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" --pq-signer-bin "$SIGNER_BIN" \
    --pq-root-pub "$PQ_ROOT_PUB" --pq-now "$TEST_NOW" >"$TMP_ROOT/pq-now-no-loop.out" 2>&1; then
    fail "--pq-now without loopback endpoint must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-now-forbidden' "$TMP_ROOT/pq-now-no-loop.out"
assert test ! -s "$WITNESS"

# Mismatched --pq-trust-bundle vs deterministic bundle of --pq-policy.
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2-alt.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-bundle-mismatch.out" 2>&1; then
    fail "mismatched trust bundle bytes must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-bundle-mismatch' "$TMP_ROOT/pq-bundle-mismatch.out"
assert test ! -s "$WITNESS"

# 1. Empty origin (no trust.cbor) -> pq-linux-not-active, 0 writes (no lock created!).
rm -rf "$FAKE_R2"
mkdir -p "$FAKE_R2"
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-empty-origin.out" 2>&1; then
    fail "empty origin must refuse pq-linux-not-active"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-linux-not-active' "$TMP_ROOT/pq-empty-origin.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

# 2. Trust-only partial Linux bridge (both older gen-1 AND equal-bytes gen-2) -> 0 writes!
mkdir -p "$FAKE_R2/solstone/update-auth/v1"
for trust_only in "$PQ_DIR/trust-g1.cbor" "$PQ_DIR/trust-g2.cbor"; do
    cp "$trust_only" "$FAKE_R2/solstone/update-auth/v1/trust.cbor"
    : > "$WITNESS"
    if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-trust-only.out" 2>&1; then
        fail "trust.cbor without Linux offer.cose must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert grep -Fq 'pq-linux-not-active' "$TMP_ROOT/pq-trust-only.out"
    assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
done

# 3. Seed authenticated Linux live (gen-1 trust.cbor + valid Linux offer).
seed_linux_gen1() {
    rm -rf "$FAKE_R2"
    mkdir -p "$FAKE_R2/solstone/update-auth/v1/solstone-linux-tree/release"
    cp "$PQ_DIR/trust-g1.cbor" "$FAKE_R2/solstone/update-auth/v1/trust.cbor"
    cp "$PQ_DIR/linux-offer.cose" "$FAKE_R2/solstone/update-auth/v1/solstone-linux-tree/release/offer.cose"
}

# Candidate trust advance that revokes live Linux leaf -> pq-linux-regression, 0 writes.
seed_linux_gen1
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2-break-linux.cbor" \
    --pq-policy "$PQ_DIR/policy-g2-break-linux.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-break-linux.out" 2>&1; then
    fail "candidate trust breaking Linux offer must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-linux-regression' "$TMP_ROOT/pq-break-linux.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

# Interruptions at pq-immutable, pq-trust, pq-offer leave releases.win.json untouched.
seed_linux_gen1
for cp_name in pq-immutable pq-trust pq-offer; do
    if SOLSTONE_ORIGIN_FAIL_AFTER="$cp_name" run_publish_pq \
        --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-int-$cp_name.out" 2>&1; then
        fail "injected failure at $cp_name must fail"
    fi
    ASSERTIONS=$((ASSERTIONS + 1))
    assert test ! -f "$FAKE_R2/solstone-windows/releases.win.json"
done

# Fresh first PQ Windows publish advancing trust.cbor (1,1) -> (1,2) and verifying exact PUT order & headers.
seed_linux_gen1
: > "$WITNESS"
: > "$HEADER_WITNESS"
rm -f "$TMP_ROOT/publication.json"
run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-first.out"

assert jq -e --argjson seq "$WIN_OFFER_1_SEQ" '.pq.product == "solstone-windows-x86_64" and .pq.lane == "release" and .pq.arch == "x86_64" and .pq.trust_action == "advance" and .pq.policy_generation == 2 and .pq.offer_action == "promote" and .pq.offer_sequence == $seq' "$TMP_ROOT/publication.json" >/dev/null
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/trust.cbor" "$PQ_DIR/trust-g2.cbor"
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" "$PQ_DIR/win-offer-1.cose"
# Linux live offer still verifies under the advanced gen-2 trust bundle.
"$SIGNER_BIN" verify --root-pub "$PQ_ROOT_PUB" \
    --bundle "$FAKE_R2/solstone/update-auth/v1/trust.cbor" \
    --offer "$FAKE_R2/solstone/update-auth/v1/solstone-linux-tree/release/offer.cose" \
    --product solstone-linux-tree --lane release --now "$TEST_NOW" >/dev/null
ASSERTIONS=$((ASSERTIONS + 1))

# Assert strict wire headers and PUT ordering.
python3 - "$HEADER_WITNESS" "$FULL" <<'PY'
import sys
rows = [line.rstrip("\n").split("\t") for line in open(sys.argv[1]) if line.strip()]
puts = [r[0] for r in rows if r[0] != "solstone-windows/.publication-lock.json"]
headers = {r[0]: (r[1], r[2], r[3], r[4]) for r in rows}
full = sys.argv[2]
idx_arch = puts.index(f"solstone-windows/v/2.0.0/{full}")
idx_flat_imm = puts.index(f"solstone-windows/{full}")
idx_pol_imm = next(i for i, k in enumerate(puts) if k.startswith("solstone/update-auth/v1/policies/"))
idx_off_imm = next(i for i, k in enumerate(puts) if k.startswith("solstone/update-auth/v1/solstone-windows-x86_64/release/offers/"))
idx_trust = puts.index("solstone/update-auth/v1/trust.cbor")
idx_offer = puts.index("solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose")
idx_releases = puts.index("solstone-windows/RELEASES")
idx_changelog = puts.index("solstone-windows/CHANGELOG.md")
idx_feed = puts.index("solstone-windows/releases.win.json")
assert idx_arch < idx_flat_imm < idx_pol_imm < idx_off_imm < idx_trust < idx_offer < idx_releases < idx_changelog < idx_feed, puts
assert idx_feed == len(puts) - 1, puts
assert headers["solstone/update-auth/v1/trust.cbor"][:2] == ("application/cbor", "no-store, max-age=0"), headers["solstone/update-auth/v1/trust.cbor"]
assert headers["solstone/update-auth/v1/trust.cbor"][2] != "", "trust.cbor advance must use If-Match"
assert headers["solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose"][:2] == ("application/cose", "no-store, max-age=0"), headers["solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose"]
assert headers["solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose"][3] == "*", "initial offer.cose must use If-None-Match: *"
assert headers[puts[idx_pol_imm]][:2] == ("application/cose", "public, max-age=31536000, immutable")
assert headers[puts[idx_off_imm]][:2] == ("application/cose", "public, max-age=31536000, immutable")
PY
ASSERTIONS=$((ASSERTIONS + 1))

# Idempotent retry of same PQ release makes 0 non-lock PUTs.
: > "$WITNESS"
run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >/dev/null
assert test -z "$(awk '$1 == "put" && $2 != "solstone-windows/.publication-lock.json" {print}' "$WITNESS")"

# Once Windows offer.cose is live, omitting PQ flags MUST refuse pq-required (real AND --dry-run, 0 writes).
: > "$WITNESS"
if run_publish >"$TMP_ROOT/pq-now-required-real.out" 2>&1; then
    fail "omitting PQ once Windows offer.cose exists must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-required' "$TMP_ROOT/pq-now-required-real.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

if PATH="$FAKE_BIN:$PATH" FAKE_R2="$FAKE_R2" "$PUBLISHER" --candidate-dir "$CANDIDATE" --package-signature "$SIGNATURE" \
    --finalization-receipt "$TMP_ROOT/finalization.json" --source-checkout "$SOURCE" \
    --clearance "$TMP_ROOT/clearance.json" --receipt "$TMP_ROOT/pub-dry.json" --dry-run >"$TMP_ROOT/pq-now-required-dry.out" 2>&1; then
    fail "dry-run omitting PQ once Windows offer.cose exists must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-required' "$TMP_ROOT/pq-now-required-dry.out"

# Same-gen differing-bytes trust.cbor -> policy-conflict, 0 writes.
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2-alt.cbor" --pq-policy "$PQ_DIR/policy-g2-alt.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-policy-conflict.out" 2>&1; then
    fail "conflicting trust.cbor at same generation must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'policy-conflict' "$TMP_ROOT/pq-policy-conflict.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

# Crossed tuple (2, 1) against live (1, 2) -> policy-rollback, 0 writes.
mkdir -p "$PQ_DIR/ledger-crossed"
"$SIGNER_BIN" offer --config "$PQ_DIR/config.json" --ledger "$PQ_DIR/ledger-crossed" \
    --handoff "$PQ_DIR/win-handoff.json" --staged "$PQ_DIR/win-staged" \
    --bundle "$PQ_DIR/trust-r2-g1.cbor" --published-head none --now "$TEST_NOW" \
    --out "$PQ_DIR/win-offer-r2-g1.cose" >/dev/null
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-r2-g1.cbor" --pq-policy "$PQ_DIR/policy-r2-g1.cose" \
    --pq-transition "$PQ_DIR/tr-1-2.cbor" \
    --pq-offer "$PQ_DIR/win-offer-r2-g1.cose" >"$TMP_ROOT/pq-policy-rollback.out" 2>&1; then
    fail "crossed trust generation tuple must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'policy-rollback' "$TMP_ROOT/pq-policy-rollback.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

# Strictly newer live trust.cbor (1, 3) compatible with candidate -> 0 PUTs to trust.cbor (preserved byte-for-byte).
cp "$PQ_DIR/trust-g3-compat.cbor" "$FAKE_R2/solstone/update-auth/v1/trust.cbor"
: > "$WITNESS"
run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-keep-live.out"
assert jq -e '.pq.trust_action == "keep-live" and .pq.policy_generation == 3' "$TMP_ROOT/publication.json" >/dev/null
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/trust.cbor" "$PQ_DIR/trust-g3-compat.cbor"
assert test -z "$(awk '$1 == "put" && $2 == "solstone/update-auth/v1/trust.cbor" {print}' "$WITNESS")"

# Strictly newer live trust.cbor (1, 3) revoking candidate win-leaf -> pq-trust-incompatible, 0 writes.
cp "$PQ_DIR/trust-g3-revoke.cbor" "$FAKE_R2/solstone/update-auth/v1/trust.cbor"
: > "$WITNESS"
if run_publish_pq --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-trust-incompat.out" 2>&1; then
    fail "newer live trust revoking candidate leaf must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-trust-incompatible' "$TMP_ROOT/pq-trust-incompat.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
cp "$PQ_DIR/trust-g2.cbor" "$FAKE_R2/solstone/update-auth/v1/trust.cbor"

# Offer expected_previous mismatch -> pq-offer-conflict, 0 PUTs to offer.cose.
BAD_PREV_SIGNER="$TMP_ROOT/bad-prev-signer"
cat > "$BAD_PREV_SIGNER" <<EOF
#!/usr/bin/env bash
set -euo pipefail
if [[ "\$1" == "promote-check" ]]; then
    "$SIGNER_BIN" "\$@" | jq '.expected_previous = "0000000000000000000000000000000000000000000000000000000000000000"'
else
    exec "$SIGNER_BIN" "\$@"
fi
EOF
chmod +x "$BAD_PREV_SIGNER"
: > "$WITNESS"
if SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    run_publish --pq-signer-bin "$BAD_PREV_SIGNER" --pq-root-pub "$PQ_ROOT_PUB" --pq-now "$TEST_NOW" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" >"$TMP_ROOT/pq-prev-mismatch.out" 2>&1; then
    fail "expected_previous mismatch must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-offer-conflict' "$TMP_ROOT/pq-prev-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"

# Concurrent 412 race on offer.cose -> origin-conflict, releases.win.json untouched.
WIN_OFFER_2_SEQ="$("$SIGNER_BIN" offer --config "$PQ_DIR/config.json" --handoff "$PQ_DIR/win-handoff.json" \
    --staged "$PQ_DIR/win-staged" --bundle "$PQ_DIR/trust-g2.cbor" \
    --published-head "$PQ_DIR/win-offer-1.cose" --renew --now $((TEST_NOW + 60)) \
    --out "$PQ_DIR/win-offer-2.cose" | jq -er '.sequence')"
printf 'concurrent-offer-winner' > "$TMP_ROOT/concurrent-offer.cose"
cp "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/feed-before-offer-race.json"
rm -f "$FAKE_R2/.mutation-fired"
: > "$WITNESS"
if FAKE_MUTATE_BEFORE_KEY="solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" \
    FAKE_MUTATE_SOURCE="$TMP_ROOT/concurrent-offer.cose" \
    SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    run_publish --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" --pq-now $((TEST_NOW + 60)) \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-2.cose" >"$TMP_ROOT/pq-offer-412.out" 2>&1; then
    fail "offer.cose HTTP 412 race must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'origin-conflict: mutable promotion lost snapshot at solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose' "$TMP_ROOT/pq-offer-412.out"
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" "$TMP_ROOT/concurrent-offer.cose"
assert test -z "$(awk '$1 == "put" && $2 == "solstone-windows/releases.win.json" {print}' "$WITNESS")"
assert cmp -s "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/feed-before-offer-race.json"
rm -f "$FAKE_R2/.mutation-fired"
cp "$PQ_DIR/win-offer-2.cose" "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose"

# ── Quiet-lane renewal helper (scripts/renew-pq-offer.sh) ────────────────────

# Pre-sign renewal offer externally (mirrors operator signing wrapper flow).
RENEWED_OFFER="$TMP_ROOT/win-offer-renewed.cose"
"$SIGNER_BIN" offer --config "$PQ_DIR/config.json" --ledger "$PQ_LEDGER" \
    --handoff "$PQ_DIR/win-handoff.json" --staged "$PQ_DIR/win-staged" \
    --bundle "$PQ_DIR/trust-g2.cbor" \
    --published-head "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" \
    --now $((TEST_NOW + 3600)) --renew --out "$RENEWED_OFFER" >/dev/null

run_renew() {
    EXPECT_ISOLATED_AWS=1 AWS_SHARED_CREDENTIALS_FILE="$TMP_ROOT/do-not-read-creds" \
        AWS_CONFIG_FILE="$TMP_ROOT/do-not-read-config" AWS_PROFILE=prod-forbidden \
        PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" PUBLICATION_HEADERS="$HEADER_WITNESS" FAKE_R2="$FAKE_R2" \
        SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
        AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
        "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
        --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
        --pq-offer "$RENEWED_OFFER" \
        --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
        --receipt "$TMP_ROOT/renewal.json" "$@"
}

# --now forbidden without loopback endpoint.
: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$RENEWED_OFFER" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/renewal.json" --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-now-forbid.out" 2>&1; then
    fail "renew --now without loopback must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'now-forbidden' "$TMP_ROOT/renew-now-forbid.out"
assert test ! -s "$WITNESS"

# Snapshot ledger directory deterministically to assert 0 ledger writes on refusal.
ledger_digest() {
    python3 - "$PQ_LEDGER" <<'PY'
import hashlib, os, sys
root = sys.argv[1]
h = hashlib.sha256()
for dirpath, dirnames, filenames in os.walk(root):
    dirnames.sort()
    for name in sorted(filenames):
        p = os.path.join(dirpath, name)
        rel = os.path.relpath(p, root).encode()
        h.update(rel + b"\x00" + open(p, "rb").read() + b"\x00")
print(h.hexdigest())
PY
}

# Live feed mismatch fails preflight with 0 origin writes and 0 ledger writes.
cp "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/feed-good.json"
jq '(.Assets[0].SHA256) = "0000000000000000000000000000000000000000000000000000000000000000"' \
    "$TMP_ROOT/feed-good.json" > "$FAKE_R2/solstone-windows/releases.win.json"
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-feed-mismatch.out" 2>&1; then
    fail "renew must refuse live feed mismatch"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'feed-mismatch' "$TMP_ROOT/renew-feed-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"
cp "$TMP_ROOT/feed-good.json" "$FAKE_R2/solstone-windows/releases.win.json"

# Missing/mismatched R2 and publicly served .minisig or package on renewal ->
# 0 origin writes AND 0 ledger mutations (even when live releases.win.json matches!).
cp "$FAKE_R2/solstone-windows/$FULL" "$TMP_ROOT/r2-pkg-good.nupkg"
cp "$FAKE_R2/solstone-windows/$FULL.minisig" "$TMP_ROOT/r2-sig-good.minisig"

rm -f "$FAKE_R2/solstone-windows/$FULL.minisig"
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-sig-missing.out" 2>&1; then
    fail "renew must refuse missing origin .minisig"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'signature-missing' "$TMP_ROOT/renew-sig-missing.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

printf 'tampered-minisig\n' > "$FAKE_R2/solstone-windows/$FULL.minisig"
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-sig-mismatch.out" 2>&1; then
    fail "renew must refuse mismatched origin .minisig"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'digest-mismatch' "$TMP_ROOT/renew-sig-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"
cp "$TMP_ROOT/r2-sig-good.minisig" "$FAKE_R2/solstone-windows/$FULL.minisig"

ledger_before="$(ledger_digest)"
: > "$WITNESS"
if MISSING_PUBLIC_KEY="solstone-windows/$FULL.minisig" run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-served-sig-missing.out" 2>&1; then
    fail "renew must refuse missing publicly served .minisig"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'signature-missing' "$TMP_ROOT/renew-served-sig-missing.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

ledger_before="$(ledger_digest)"
: > "$WITNESS"
if CORRUPT_PUBLIC_KEY="solstone-windows/$FULL.minisig" run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-served-sig-mismatch.out" 2>&1; then
    fail "renew must refuse mismatched publicly served .minisig"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'digest-mismatch' "$TMP_ROOT/renew-served-sig-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

rm -f "$FAKE_R2/solstone-windows/$FULL"
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-pkg-missing.out" 2>&1; then
    fail "renew must refuse missing origin package"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'package-missing' "$TMP_ROOT/renew-pkg-missing.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

printf 'tampered-package-bytes' > "$FAKE_R2/solstone-windows/$FULL"
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-pkg-mismatch.out" 2>&1; then
    fail "renew must refuse mismatched origin package"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'digest-mismatch' "$TMP_ROOT/renew-pkg-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"
cp "$TMP_ROOT/r2-pkg-good.nupkg" "$FAKE_R2/solstone-windows/$FULL"

ledger_before="$(ledger_digest)"
: > "$WITNESS"
if CORRUPT_PUBLIC_KEY="solstone-windows/$FULL" run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-served-pkg-mismatch.out" 2>&1; then
    fail "renew must refuse mismatched publicly served package"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'digest-mismatch' "$TMP_ROOT/renew-served-pkg-mismatch.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

# Verify IPv6 loopback URL is accepted when both endpoints + explicit test creds are set.
: > "$WITNESS"
SOLSTONE_ORIGIN_TEST_URL="http://[::1]:18080" SOLSTONE_R2_TEST_ENDPOINT="http://[::1]:18080" \
    EXPECT_ISOLATED_AWS=1 run_publish --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --pq-now $((TEST_NOW + 60)) --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" \
    --pq-policy "$PQ_DIR/policy-g2.cose" --pq-offer "$PQ_DIR/win-offer-2.cose" >/dev/null
ASSERTIONS=$((ASSERTIONS + 1))

# Backward/older-sequence offer refuses in preflight with 0 origin writes.
ledger_before="$(ledger_digest)"
: > "$WITNESS"
if EXPECT_ISOLATED_AWS=1 AWS_SHARED_CREDENTIALS_FILE="$TMP_ROOT/do-not-read-creds" \
    AWS_CONFIG_FILE="$TMP_ROOT/do-not-read-config" AWS_PROFILE=prod-forbidden \
    PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$PQ_DIR/win-offer-1.cose" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/renew-backward.json" --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-backward.out" 2>&1; then
    fail "renew with older-sequence offer must refuse"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'pq-promote-refused' "$TMP_ROOT/renew-backward.out"
assert test -z "$(awk '$1 == "put" {print}' "$WITNESS")"
assert test "$(ledger_digest)" = "$ledger_before"

# Interrupted renewal after pq-immutable leaves live offer.cose unchanged; subsequent retry of the SAME
# pre-signed --pq-offer succeeds idempotently with 0 ledger writes.
ledger_before="$(ledger_digest)"
: > "$HEADER_WITNESS"
cp "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" "$TMP_ROOT/offer-before-renew.cose"
if SOLSTONE_ORIGIN_FAIL_AFTER=pq-immutable run_renew --now $((TEST_NOW + 3600)) >"$TMP_ROOT/renew-int.out" 2>&1; then
    fail "injected failure during renew must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" "$TMP_ROOT/offer-before-renew.cose"
assert test "$(ledger_digest)" = "$ledger_before"
python3 - "$HEADER_WITNESS" <<'PY'
import sys
rows = [line.rstrip("\n").split("\t") for line in open(sys.argv[1]) if line.strip()]
non_lock = [r for r in rows if r[0] != "solstone-windows/.publication-lock.json"]
assert len(non_lock) == 1, non_lock
imm = non_lock[0]
assert imm[0].startswith("solstone/update-auth/v1/solstone-windows-x86_64/release/offers/")
assert imm[1:3] == ["application/cose", "public, max-age=31536000, immutable"], imm
PY
ASSERTIONS=$((ASSERTIONS + 1))

# Successful quiet renewal retry: uploads immutable offers/<sha>.cose (skipped if equal) + CAS-updates offer.cose ONLY.
: > "$WITNESS"
: > "$HEADER_WITNESS"
rm -f "$TMP_ROOT/renewal.json"
run_renew --now $((TEST_NOW + 7200)) >"$TMP_ROOT/renew-ok.out"
assert test "$(ledger_digest)" = "$ledger_before"
assert jq -e --argjson prev_seq "$WIN_OFFER_2_SEQ" '.schema == "solstone.windows.pq-offer-renewal.v1" and .offer_action == "promote" and .native_feed_mutated == false and .public_byte_verification == true and .offer_sequence > $prev_seq' "$TMP_ROOT/renewal.json" >/dev/null
assert test -z "$(awk '$1 == "put" && ($2 == "solstone-windows/releases.win.json" || $2 == "solstone-windows/RELEASES" || $2 == "solstone-windows/CHANGELOG.md" || $2 ~ /^solstone-windows\/(v\/|Solstone-|solstone-setup)/) {print}' "$WITNESS")"
python3 - "$HEADER_WITNESS" <<'PY'
import sys
rows = [line.rstrip("\n").split("\t") for line in open(sys.argv[1]) if line.strip()]
non_lock = [r for r in rows if r[0] != "solstone-windows/.publication-lock.json"]
assert len(non_lock) in (1, 2), non_lock
mut = non_lock[-1]
assert mut[0] == "solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose"
assert mut[1:3] == ["application/cose", "no-store, max-age=0"], mut
assert mut[3] != "", "offer.cose renewal must use If-Match"
if len(non_lock) == 2:
    imm = non_lock[0]
    assert imm[0].startswith("solstone/update-auth/v1/solstone-windows-x86_64/release/offers/")
    assert imm[1:3] == ["application/cose", "public, max-age=31536000, immutable"], imm
PY
ASSERTIONS=$((ASSERTIONS + 1))
assert cmp -s "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/feed-good.json"

# Post-CAS receipt-loss retry: re-running with the SAME already-live --pq-offer confirms
# byte-identical live/public state, performs 0 non-lock PUTs (does NOT rewrite offer.cose),
# and emits a valid renewal receipt with offer_action == "noop".
: > "$WITNESS"
: > "$HEADER_WITNESS"
rm -f "$TMP_ROOT/renewal.json"
run_renew --now $((TEST_NOW + 7260)) >"$TMP_ROOT/renew-noop-ok.out"
assert test "$(ledger_digest)" = "$ledger_before"
assert jq -e --arg sha "$(sha256sum "$RENEWED_OFFER" | awk '{print $1}')" \
    '.schema == "solstone.windows.pq-offer-renewal.v1" and .offer_action == "noop" and .offer_sha256 == $sha and .previous_offer_sha256 == $sha and .native_feed_mutated == false and .public_byte_verification == true' \
    "$TMP_ROOT/renewal.json" >/dev/null
assert test -z "$(awk '$1 == "put" && $2 != "solstone-windows/.publication-lock.json" {print}' "$WITNESS")"
assert cmp -s "$FAKE_R2/solstone/update-auth/v1/solstone-windows-x86_64/release/offer.cose" "$RENEWED_OFFER"
assert cmp -s "$FAKE_R2/solstone-windows/releases.win.json" "$TMP_ROOT/feed-good.json"

# Direct inline --config / --ledger signing is disabled in BOTH production and fixture modes
# (0 origin writes, 0 credential access, 0 ledger writes): signing routes exclusively through
# the operator signing wrapper which produces --pq-offer.
printf '{"authority":"production","ledger":"/tmp/unapproved-ledger"}\n' > "$TMP_ROOT/prod-authority.json"
LEDGER_MIX_BEFORE="$(ledger_digest)"

: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_R2_ACCOUNT_ID="$TEST_ACCOUNT_ID" AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --config "$TMP_ROOT/prod-authority.json" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$RENEWED_OFFER" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$TOOL_REPO/packaging/keys/update-pq-root.pub" \
    --receipt "$TMP_ROOT/renew-mix-1.json" >"$TMP_ROOT/renew-mix-1.out" 2>&1; then
    fail "direct production renew with unapproved production-labelled --config must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'authority-signing-external' "$TMP_ROOT/renew-mix-1.out"
assert test ! -s "$WITNESS"

: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --config "$PQ_DIR/config.json" --ledger "$PQ_LEDGER" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$RENEWED_OFFER" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/renew-mix-2.json" >"$TMP_ROOT/renew-mix-2.out" 2>&1; then
    fail "direct fixture renew with --config must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'authority-signing-external' "$TMP_ROOT/renew-mix-2.out"
assert test ! -s "$WITNESS"

: > "$WITNESS"
if PATH="$FAKE_BIN:$PATH" PUBLICATION_WITNESS="$WITNESS" FAKE_R2="$FAKE_R2" \
    SOLSTONE_ORIGIN_TEST_URL="$LOOPBACK_URL" SOLSTONE_R2_TEST_ENDPOINT="$LOOPBACK_URL" \
    AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test \
    "$RENEWER" --version "$VERSION" --package "$CANDIDATE/$FULL" --package-signature "$SIGNATURE" \
    --ledger "$HOME/.local/state/solpbc/update-signer" \
    --pq-trust-bundle "$PQ_DIR/trust-g2.cbor" --pq-policy "$PQ_DIR/policy-g2.cose" \
    --pq-offer "$RENEWED_OFFER" \
    --pq-signer-bin "$SIGNER_BIN" --pq-root-pub "$PQ_ROOT_PUB" \
    --receipt "$TMP_ROOT/renew-mix-3.json" >"$TMP_ROOT/renew-mix-3.out" 2>&1; then
    fail "direct fixture renew with --ledger must fail"
fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'authority-signing-external' "$TMP_ROOT/renew-mix-3.out"
assert test ! -s "$WITNESS"
assert test "$(ledger_digest)" = "$LEDGER_MIX_BEFORE"

# Source HEAD mismatch check (clean checkout).
printf mismatch > "$SOURCE/clean-mismatch"
git -C "$SOURCE" add clean-mismatch
git -C "$SOURCE" -c user.name=test -c user.email=test@example.invalid commit -qm mismatch
: > "$WITNESS"
if run_publish >"$TMP_ROOT/source.out" 2>&1; then fail "different clean source HEAD must fail"; fi
ASSERTIONS=$((ASSERTIONS + 1))
assert grep -Fq 'source checkout HEAD differs' "$TMP_ROOT/source.out"
assert test ! -s "$WITNESS"

echo "publish-origin.test.sh ($SIGNER_MODE signer): $ASSERTIONS assertions passed"
