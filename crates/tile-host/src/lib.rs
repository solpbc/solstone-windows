// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Reusable locked-down Windows WebView2 host for DASL Web Tiles.
//! Matches `solstone-windows` and `solstone-core-journal-app` (`webview2-com = "=0.38.2"`,
//! `windows = "=0.61.3"`).
//!
//! Two explicit containment profiles so callers & audits can compare public WebView2
//! APIs alone against added Chromium browser-process hardening flags:
//!   - [`HardeningProfile::ApiOnly`]: ONLY documented WebView2 COM APIs (runtime
//!     major version >= 152 gate, dedicated ephemeral UDF + InPrivate mode,
//!     `Connection-Allowlist: (response-origin)`, strict CSP + `Permissions-Policy`,
//!     catch-all `WebResourceRequested` (`*`, all contexts) returning 403 on misses,
//!     strict navigation/frame/new-window/download/external-URI/permission/notification/
//!     save-as/auth/cert handlers, `IsReputationCheckingRequired = false`,
//!     `IsCustomCrashReportingEnabled = true`, dev tools / host objects / autofill /
//!     password autosave / accelerator keys / built-in error pages disabled,
//!     exact-source `WebMessageReceived` implementing DASL `tp-data` over virtual
//!     HTTPS origin `https://<uuid>.tile.invalid` or custom `tile://<uuid>`).
//!   - [`HardeningProfile::Hardened`] (**recommended**): Everything in `ApiOnly`, PLUS
//!     `AdditionalBrowserArguments` binding a dead reserved loopback HTTP proxy
//!     (`127.0.0.1:<dead_port>`), `--proxy-bypass-list=<-loopback>`,
//!     `--host-resolver-rules="MAP * ~NOTFOUND"`,
//!     `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`,
//!     `--disable-background-networking`, `--dns-prefetch-disable`, and
//!     `--disable-features=msSmartScreenProtection`.

//!
//! QUALIFIED_BASELINE: Windows 11 Pro 10.0.26200, WebView2 158.0.4370.61.
//! Reference `lib.rs` SHA-256 `d8d9882148cafe9c435dd37e10483693420a3ff8c643483304df8d70bc57581b`.
//! Reference `package.rs` SHA-256 `af0c4a469299b910c5050ceff322d34f498d62f9bb59f9fe928ea62aaf015fd8`.
//! [`HardeningProfile::Hardened`] is the qualified browser boundary: Chromium
//! passthrough switches on the WebView2 process, not a kernel network namespace.

#![cfg_attr(not(windows), forbid(unsafe_code))]

use std::collections::BTreeMap;

pub mod cache;
pub mod descriptor;
pub mod glow_guide;
pub mod glow_layout;
pub mod package;
pub mod plan;
pub mod scene;

#[cfg(windows)]
#[allow(unsafe_code)]
mod host;

#[cfg(windows)]
#[allow(unsafe_code)]
pub mod window;

pub use package::{
    compute_cid_v1, decode_base64, resolve_request, verify_cid_v1, ResourceDecision, TilePackage,
    TilePackageInput, TileResource, DATA_MODULE_PATH, PIN_STORE_MODULE_PATH, SOLSTONE_MODULE_PATH,
    SOLSTONE_MODULE_SOURCE,
};

#[cfg(windows)]
pub use host::{
    new_uuid_v4, runtime_version, HostKey, HostTelemetry, MemoryPinStore, OpenOptions, ReadHandler,
    SinkProxyPort, SolstoneTileHost, TilePinStore, TileScope, MAX_IN_FLIGHT_READS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardeningProfile {
    /// Documented public WebView2 COM APIs only — zero Chromium CLI flags.
    ApiOnly,
    /// Documented public WebView2 COM APIs + Chromium network/proxy/resolver/WebRTC flags.
    Hardened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginScheme {
    /// Virtual HTTPS origin `https://<uuid>.tile.invalid` (full Chromium Connection-Allowlist parity).
    VirtualHttps,
    /// Custom scheme `tile://<uuid>` registered with `TreatAsSecure = true`, `HasAuthorityComponent = true`.
    CustomTile,
}

pub const MIN_WEBVIEW2_MAJOR: u32 = 152;
pub const MAX_MESSAGE_BYTES: usize = 256 * 1024;
pub const MAX_PREF_KEY_BYTES: usize = 128;
pub const MAX_PREF_VALUE_BYTES: usize = 4096;
pub const HOST_CSP: &str = "default-src 'none'; \
    script-src 'self' 'unsafe-inline'; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; \
    media-src 'self' data: blob:; \
    font-src 'self' data:; \
    connect-src 'self'; \
    frame-src 'none'; \
    worker-src 'none'; \
    child-src 'none'; \
    form-action 'none'; \
    object-src 'none'; \
    base-uri 'none'; \
    manifest-src 'none'; \
    sandbox allow-scripts allow-same-origin; \
    webrtc 'block'";
pub const PERMISSIONS_POLICY: &str = "geolocation=(), camera=(), microphone=(), \
    display-capture=(), clipboard-read=(), clipboard-write=(), web-share=(), payment=(), \
    publickey-credentials-get=(), publickey-credentials-create=(), fullscreen=(), \
    usb=(), serial=(), bluetooth=(), browsing-topics=()";

/// Environment variables through which WebView2 lets something outside the
/// app replace what the tile host sets: its browser arguments (the Hardened
/// switches), its profile folder, its runtime, or a script debugger.
pub const WEBVIEW2_OVERRIDE_VARS: &[&str] = &[
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    "WEBVIEW2_USER_DATA_FOLDER",
    "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
    "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
    "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER",
    "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER",
];

/// The same overrides as policies, under
/// `Software\Policies\Microsoft\Edge\WebView2\<policy>` (value: the app's
/// executable name, or `*`).
pub const WEBVIEW2_OVERRIDE_POLICIES: &[&str] = &[
    "AdditionalBrowserArguments",
    "UserDataFolder",
    "BrowserExecutableFolder",
    "ReleaseChannelPreference",
];

/// The override variables set (non-empty) in an environment. A tile never
/// opens while any is set: the host's own settings must be the ones in force.
pub fn webview2_env_overrides(
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Vec<&'static str> {
    WEBVIEW2_OVERRIDE_VARS
        .iter()
        .copied()
        .filter(|name| get(name).is_some_and(|value| !value.is_empty()))
        .collect()
}

pub fn parse_webview2_major(version: &str) -> u32 {
    version
        .split('.')
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .unwrap_or(0)
}

pub fn is_webview2_version_supported(version: &str) -> bool {
    parse_webview2_major(version) >= MIN_WEBVIEW2_MAJOR
}

pub fn additional_browser_arguments(profile: HardeningProfile) -> String {
    match profile {
        HardeningProfile::ApiOnly => String::new(),
        HardeningProfile::Hardened => "--proxy-server=http://127.0.0.1:{port} \
             --proxy-bypass-list=<-loopback> \
             --host-resolver-rules=\"MAP * ~NOTFOUND\" \
             --force-webrtc-ip-handling-policy=disable_non_proxied_udp \
             --disable-background-networking \
             --dns-prefetch-disable \
             --disable-features=msSmartScreenProtection"
            .to_owned(),
    }
}

pub fn format_tile_origin(scheme: OriginScheme, uuid: &str) -> String {
    match scheme {
        OriginScheme::VirtualHttps => format!("https://{uuid}.tile.invalid"),
        OriginScheme::CustomTile => format!("tile://{uuid}"),
    }
}

pub fn fits_message_bytes(len: usize) -> bool {
    len <= MAX_MESSAGE_BYTES
}

/// Both sides of a preference write. An empty key does not fit. A caller that
/// is checking only the key passes an empty value, which is within the value bound.
pub fn fits_pref_key_value(key: &str, value: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_PREF_KEY_BYTES && value.len() <= MAX_PREF_VALUE_BYTES
}

pub fn synthesized_headers(
    content_type: &str,
    extra_csp: Option<&str>,
) -> BTreeMap<String, String> {
    let csp = match extra_csp {
        Some(extra) => format!("{HOST_CSP}, {extra}"),
        None => HOST_CSP.to_owned(),
    };
    let mut m = BTreeMap::new();
    m.insert("Content-Type".to_owned(), content_type.to_owned());
    m.insert("Content-Security-Policy".to_owned(), csp);
    m.insert(
        "Connection-Allowlist".to_owned(),
        "(response-origin)".to_owned(),
    );
    m.insert(
        "Permissions-Policy".to_owned(),
        PERMISSIONS_POLICY.to_owned(),
    );
    m.insert("X-DNS-Prefetch-Control".to_owned(), "off".to_owned());
    m.insert("Referrer-Policy".to_owned(), "no-referrer".to_owned());
    m.insert("X-Content-Type-Options".to_owned(), "nosniff".to_owned());
    m.insert("Cache-Control".to_owned(), "no-store".to_owned());
    m.insert(
        "Cross-Origin-Opener-Policy".to_owned(),
        "same-origin".to_owned(),
    );
    m.insert(
        "Cross-Origin-Resource-Policy".to_owned(),
        "same-origin".to_owned(),
    );
    m
}

/// Opaque origin for the private scene. The only cross-origin reads are
/// static JavaScript modules served by the local package handler.
#[cfg(any(windows, test))]
fn scene_headers(content_type: &str, extra: Option<&str>) -> BTreeMap<String, String> {
    let mut response = synthesized_headers(content_type, extra);
    let csp = response.get_mut("Content-Security-Policy").unwrap();
    *csp = csp
        .replace(
            "sandbox allow-scripts allow-same-origin",
            "sandbox allow-scripts",
        )
        .replace("connect-src 'self'", "connect-src 'none'");
    if content_type.split(';').next() == Some("text/javascript") {
        response.insert("Access-Control-Allow-Origin".into(), "null".into());
    }
    response
}

#[cfg(test)]
mod tests {
    #[test]
    fn scene_origin_is_opaque_and_only_modules_allow_null_origin() {
        let page = super::scene_headers("text/html", None);
        let policy = &page["Content-Security-Policy"];
        assert!(policy.contains("sandbox allow-scripts;"));
        assert!(!policy.contains("allow-same-origin"));
        assert!(policy.contains("connect-src 'none'"));
        assert!(!page.contains_key("Access-Control-Allow-Origin"));
        assert_eq!(
            super::scene_headers("text/javascript; charset=utf-8", None)
                ["Access-Control-Allow-Origin"],
            "null"
        );
        assert!(
            super::synthesized_headers("text/html", None)["Content-Security-Policy"]
                .contains("allow-same-origin")
        );
    }

    use super::*;
    use package::{
        compute_cid_v1, sha256, validate_extra_csp, validate_path, verify_cid_v1, TilePackage,
        TilePackageInput,
    };

    #[test]
    fn sha256_matches_fips_180_4_vectors() {
        assert_eq!(
            sha256(b""),
            [
                0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
                0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
                0x78, 0x52, 0xb8, 0x55,
            ]
        );
        assert_eq!(
            sha256(b"abc"),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad,
            ]
        );
    }

    fn root_input(body: &[u8], codec: u8) -> TilePackageInput {
        TilePackageInput {
            path: "/".to_owned(),
            content_type: "text/html".to_owned(),
            bytes: body.to_vec(),
            expected_cid: compute_cid_v1(codec, body),
            extra_csp: None,
        }
    }

    #[test]
    fn cid_v1_raw_and_drisl_accept_valid_bytes_and_reject_tampering() {
        let body = b"<!doctype html><title>tile</title>";
        let raw = compute_cid_v1(0x55, body);
        let drisl = compute_cid_v1(0x71, body);
        assert!(raw.starts_with('b'));
        assert!(verify_cid_v1(&raw, body, false));
        assert!(verify_cid_v1(&raw, body, true));
        assert!(verify_cid_v1(&drisl, body, true));
        assert!(!verify_cid_v1(&drisl, body, false));

        let mut tampered = body.to_vec();
        tampered[0] ^= 0x01;
        assert!(!verify_cid_v1(&raw, &tampered, true));
        assert!(!verify_cid_v1(&drisl, &tampered, true));

        let manifest = b"manifest-v1";
        let manifest_cid = compute_cid_v1(0x55, manifest);
        let package = TilePackage::from_verified_inputs(
            manifest,
            &manifest_cid,
            vec![root_input(body, 0x55)],
        )
        .expect("valid package");
        assert_eq!(package.manifest_cid(), manifest_cid);
        assert!(package.get("/").is_some());

        let mismatch = TilePackage::from_verified_inputs(
            manifest,
            &compute_cid_v1(0x55, b"other-manifest"),
            vec![root_input(body, 0x55)],
        );
        assert!(mismatch.expect_err("manifest").contains("bad_manifest_cid"));

        let mut bad = root_input(body, 0x55);
        bad.bytes.push(b'x');
        let bad_blob = TilePackage::from_verified_inputs(manifest, &manifest_cid, vec![bad]);
        assert!(bad_blob.expect_err("blob").contains("bad_blob_cid"));

        // Manifest CIDs may be raw or DRISL. Resource CIDs stay raw.
        let drisl_manifest = TilePackage::from_verified_inputs(
            manifest,
            &compute_cid_v1(0x71, manifest),
            vec![root_input(body, 0x55)],
        );
        assert!(drisl_manifest.is_ok(), "{drisl_manifest:?}");
        let rejected_blob = TilePackage::from_verified_inputs(
            manifest,
            &manifest_cid,
            vec![root_input(body, 0x71)],
        );
        assert!(rejected_blob
            .expect_err("drisl blob")
            .contains("bad_blob_cid"));
    }

    #[test]
    fn paths_reject_traversal_malformed_and_reserved_assets() {
        assert!(validate_path("/index.html").is_ok());
        for path in [
            "/foo/../bar",
            "/../x",
            "/foo/..",
            "/a/../../etc/passwd",
            "relative",
            "/foo\\bar",
            "/a?b",
            "/a#b",
            "/has\0nul",
            "/foo//bar",
            "/./x",
            "/.well-known/web-tiles/data.js",
            "/.well-known/web-tiles/solstone.js",
            "/.Well-Known/Web-Tiles/solstone.js",
            "/.Well-Known/Web-Tiles/secret.html",
        ] {
            assert!(validate_path(path).is_err(), "{path}");
        }
    }

    #[test]
    fn extra_csp_follows_the_reference_rules_and_host_csp_stays_closed() {
        assert!(validate_extra_csp(None).unwrap().is_none());
        assert!(validate_extra_csp(Some("   ")).unwrap().is_none());
        assert_eq!(
            validate_extra_csp(Some("  img-src 'self'  "))
                .unwrap()
                .as_deref(),
            Some("img-src 'self'")
        );
        assert!(validate_extra_csp(Some("style-src 'self'")).is_ok());
        // A longer token that merely contains the letters is not the directive.
        assert!(validate_extra_csp(Some("notreport-uri")).is_ok());
        for bad in [
            "has\rcarriage",
            "has\nline",
            "has\0nul",
            "report-uri https://example.invalid",
            "script-src 'self'; report-to ep",
        ] {
            assert!(validate_extra_csp(Some(bad)).is_err(), "{bad:?}");
        }
        assert!(HOST_CSP.contains("script-src 'self' 'unsafe-inline'"));
        assert!(HOST_CSP.contains("worker-src 'none'"));
    }

    #[test]
    fn response_headers_carry_the_qualified_policy_and_omit_reporting() {
        let headers = synthesized_headers("text/html; charset=utf-8", Some("img-src 'self'"));
        assert_eq!(
            headers.get("Connection-Allowlist").map(String::as_str),
            Some("(response-origin)")
        );
        assert_eq!(
            headers.get("Referrer-Policy").map(String::as_str),
            Some("no-referrer")
        );
        assert_eq!(
            headers.get("X-DNS-Prefetch-Control").map(String::as_str),
            Some("off")
        );
        assert_eq!(
            headers.get("Cache-Control").map(String::as_str),
            Some("no-store")
        );
        let policy = headers.get("Permissions-Policy").expect("permissions");
        for directive in [
            "geolocation=()",
            "camera=()",
            "microphone=()",
            "clipboard-read=()",
            "clipboard-write=()",
            "web-share=()",
            "payment=()",
            "publickey-credentials-get=()",
            "publickey-credentials-create=()",
        ] {
            assert!(policy.contains(directive), "{directive}");
        }
        let csp = headers.get("Content-Security-Policy").expect("csp");
        assert!(csp.contains("script-src 'self' 'unsafe-inline'"));
        assert!(csp.contains("worker-src 'none'"));
        assert!(csp.contains("img-src 'self'"));
        for absent in ["Report-To", "Reporting-Endpoints", "NEL"] {
            assert!(!headers.keys().any(|key| key.eq_ignore_ascii_case(absent)));
        }
    }

    #[test]
    fn webview2_gate_refuses_below_152_and_accepts_the_qualified_runtime() {
        for version in ["151.0.9999.0", "", "nope", "151"] {
            assert!(!is_webview2_version_supported(version), "{version}");
        }
        assert_eq!(parse_webview2_major("151.0.9999.0"), 151);
        assert_eq!(parse_webview2_major(""), 0);
        assert_eq!(parse_webview2_major("nope"), 0);
        assert!(is_webview2_version_supported("152.0.0.0"));
        assert!(is_webview2_version_supported("158.0.4370.61"));
        assert_eq!(parse_webview2_major("158.0.4370.61"), 158);
        assert_eq!(
            format_tile_origin(OriginScheme::VirtualHttps, "abc"),
            "https://abc.tile.invalid"
        );
        assert_eq!(
            format_tile_origin(OriginScheme::CustomTile, "abc"),
            "tile://abc"
        );
    }

    #[test]
    fn hardened_browser_arguments_name_the_dead_proxy_and_api_only_is_empty() {
        let hardened =
            additional_browser_arguments(HardeningProfile::Hardened).replace("{port}", "9");
        assert_eq!(
            hardened,
            "--proxy-server=http://127.0.0.1:9 \
             --proxy-bypass-list=<-loopback> \
             --host-resolver-rules=\"MAP * ~NOTFOUND\" \
             --force-webrtc-ip-handling-policy=disable_non_proxied_udp \
             --disable-background-networking \
             --dns-prefetch-disable \
             --disable-features=msSmartScreenProtection"
        );
        assert!(hardened.contains("127.0.0.1:9"));
        assert!(hardened.contains("MAP * ~NOTFOUND"));
        assert!(hardened.contains("disable_non_proxied_udp"));
        assert!(hardened.contains("msSmartScreenProtection"));
        assert!(!hardened.contains("{port}"));
        assert!(additional_browser_arguments(HardeningProfile::ApiOnly).is_empty());
    }

    #[test]
    fn message_and_preference_bounds_use_the_existing_ceilings() {
        assert!(fits_message_bytes(0));
        assert!(fits_message_bytes(MAX_MESSAGE_BYTES));
        assert!(!fits_message_bytes(MAX_MESSAGE_BYTES + 1));
        let key = "k".repeat(MAX_PREF_KEY_BYTES);
        let value = "v".repeat(MAX_PREF_VALUE_BYTES);
        assert!(fits_pref_key_value(&key, &value));
        assert!(!fits_pref_key_value("", &value));
        assert!(!fits_pref_key_value(&format!("{key}x"), "v"));
        assert!(!fits_pref_key_value("k", &format!("{value}x")));
    }

    #[test]
    fn any_webview2_override_variable_is_found_and_an_empty_one_is_not() {
        use std::ffi::OsString;
        assert!(webview2_env_overrides(|_| None).is_empty());
        let set = |name: &str| {
            (name == "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
                .then(|| OsString::from("--remote-debugging-port=9222"))
        };
        assert_eq!(
            webview2_env_overrides(set),
            ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"]
        );
        let empty = |name: &str| (name == "WEBVIEW2_USER_DATA_FOLDER").then(OsString::new);
        assert!(webview2_env_overrides(empty).is_empty());
        assert_eq!(
            webview2_env_overrides(|_| Some(OsString::from("x"))).len(),
            WEBVIEW2_OVERRIDE_VARS.len()
        );
    }

    #[test]
    fn resolve_request_serves_solstone_marker_and_rejects_closed_without_404() {
        let body = b"<!doctype html><title>tile</title>";
        let manifest = b"manifest-marker";
        let manifest_cid = compute_cid_v1(0x71, manifest);
        let pkg = TilePackage::from_verified_inputs(
            manifest,
            &manifest_cid,
            vec![root_input(body, 0x55)],
        )
        .expect("valid package");
        let origin = "https://11111111-2222-4333-8444-555555555555.tile.invalid";
        let marker_uri = format!("{origin}{SOLSTONE_MODULE_PATH}");
        let expected_src = "export const proto = 'solstone.journal.tile'\nexport const v = 1\n";

        assert_eq!(SOLSTONE_MODULE_PATH, "/.well-known/web-tiles/solstone.js");
        assert_eq!(SOLSTONE_MODULE_SOURCE, expected_src);
        assert_eq!(
            resolve_request(false, true, "GET", &marker_uri, origin, &pkg),
            ResourceDecision::SolstoneModule {
                bytes: expected_src.as_bytes(),
                content_type: "text/javascript; charset=utf-8",
            }
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{marker_uri}#frag"),
                origin,
                &pkg
            ),
            ResourceDecision::SolstoneModule {
                bytes: expected_src.as_bytes(),
                content_type: "text/javascript; charset=utf-8",
            }
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}{DATA_MODULE_PATH}"),
                origin,
                &pkg
            ),
            ResourceDecision::DataModule
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}{PIN_STORE_MODULE_PATH}"),
                origin,
                &pkg
            ),
            ResourceDecision::PinStoreModule
        );
        assert!(matches!(
            resolve_request(false, true, "GET", &format!("{origin}/"), origin, &pkg),
            ResourceDecision::PackageAsset(res) if res.path == "/"
        ));
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}/.well-known/web-tiles/unknown.js"),
                origin,
                &pkg
            ),
            ResourceDecision::NotFound {
                miss_path: "/.well-known/web-tiles/unknown.js".to_owned(),
            }
        );

        // Closed, deauthorized, query-string, non-GET, or wrong-origin requests return 403, never 404.
        assert_eq!(
            resolve_request(true, true, "GET", &marker_uri, origin, &pkg),
            ResourceDecision::Forbidden { miss_log: None }
        );
        assert_eq!(
            resolve_request(false, false, "GET", &marker_uri, origin, &pkg),
            ResourceDecision::Forbidden { miss_log: None }
        );
        assert!(matches!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{marker_uri}?x=1"),
                origin,
                &pkg
            ),
            ResourceDecision::Forbidden { miss_log: Some(_) }
        ));
        assert!(matches!(
            resolve_request(false, true, "POST", &marker_uri, origin, &pkg),
            ResourceDecision::Forbidden { miss_log: Some(_) }
        ));
        assert!(matches!(
            resolve_request(
                false,
                true,
                "GET",
                "https://other.tile.invalid/.well-known/web-tiles/solstone.js",
                origin,
                &pkg
            ),
            ResourceDecision::Forbidden { miss_log: Some(_) }
        ));
    }
}

#[cfg(windows)]
pub use window::glow as glow_window;
