// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows WebView2 host for one verified tile package.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

use serde_json::{json, Value};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, GetAvailableCoreWebView2BrowserVersionString,
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2ControllerOptions,
    ICoreWebView2Environment10, ICoreWebView2EnvironmentOptions, ICoreWebView2Profile3,
    ICoreWebView2Settings3, ICoreWebView2Settings4, ICoreWebView2Settings6, ICoreWebView2Settings7,
    ICoreWebView2Settings8, ICoreWebView2_13, ICoreWebView2_14, ICoreWebView2_18, ICoreWebView2_2,
    ICoreWebView2_4, ICoreWebView2_5,
    COREWEBVIEW2_DEFAULT_DOWNLOAD_DIALOG_CORNER_ALIGNMENT_TOP_LEFT,
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
};
use webview2_com::{
    take_pwstr, wait_with_pump, AcceleratorKeyPressedEventHandler,
    BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler,
    CoreWebView2CustomSchemeRegistration, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    LaunchingExternalUriSchemeEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, NotificationReceivedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, ScriptDialogOpeningEventHandler,
    ServerCertificateErrorDetectedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_POINTER, HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_F5, VK_W};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::package::{resolve_request, ResourceDecision, TilePackage};
use crate::{
    additional_browser_arguments, fits_message_bytes, fits_pref_key_value, format_tile_origin,
    is_webview2_version_supported, parse_webview2_major, synthesized_headers, HardeningProfile,
    OriginScheme, MIN_WEBVIEW2_MAJOR,
};

pub const MAX_IN_FLIGHT_READS: usize = 8;

const DOC_START_JS: &str = r#"(() => {
  for (const k of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel']) {
    try { Object.defineProperty(globalThis, k, { value: undefined, writable: false, configurable: false }); } catch (_) {}
  }
  try {
    Object.defineProperty(Navigator.prototype, 'geolocation', { value: undefined, writable: false, configurable: false });
  } catch (_) {}
})();"#;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileScope {
    pub owner_id: String,
    pub pin_id: String,
    pub manifest_cid: String,
    pub grant_generation: u64,
}

pub trait TilePinStore: Send + Sync {
    fn get(&self, key: &str, scope: &TileScope) -> Result<Option<String>, String>;
    fn put(&self, key: &str, value: &str, scope: &TileScope) -> Result<(), String>;
}

pub struct MemoryPinStore {
    auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>,
    data: Mutex<BTreeMap<(TileScope, String), String>>,
}

impl MemoryPinStore {
    pub fn new(auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>) -> Self {
        Self {
            auth,
            data: Mutex::new(BTreeMap::new()),
        }
    }
}

impl TilePinStore for MemoryPinStore {
    fn get(&self, key: &str, scope: &TileScope) -> Result<Option<String>, String> {
        if !(self.auth)(scope) {
            return Err("unauthorized".to_owned());
        }
        Ok(self
            .data
            .lock()
            .unwrap()
            .get(&(scope.clone(), key.to_owned()))
            .cloned())
    }

    fn put(&self, key: &str, value: &str, scope: &TileScope) -> Result<(), String> {
        if !(self.auth)(scope) {
            return Err("unauthorized".to_owned());
        }
        self.data
            .lock()
            .unwrap()
            .insert((scope.clone(), key.to_owned()), value.to_owned());
        Ok(())
    }
}

pub type ReadHandler = Arc<dyn Fn(&TileScope, Value) -> Result<Value, String> + Send + Sync>;

#[derive(Debug, Default, Clone)]
pub struct HostTelemetry {
    pub canceled_navigations: Vec<String>,
    pub canceled_frame_navigations: Vec<String>,
    pub canceled_downloads: Vec<String>,
    pub denied_external_schemes: Vec<String>,
    pub denied_permissions: Vec<String>,
    pub denied_popups: u32,
    pub denied_dialogs: u32,
    pub denied_notifications: u32,
    pub intercepted_misses: Vec<String>,
    pub is_in_private_mode: Option<bool>,
    pub reputation_checking_required: Option<bool>,
    pub custom_crash_reporting_enabled: Option<bool>,
}

/// Reserves a loopback TCP port that immediately refuses/resets connections by binding
/// a `TcpListener` on `127.0.0.1:0` and dropping? Wait: instead of dropping (race window),
/// we bind on `127.0.0.1:0` with a tiny thread? No — dropping risks another process taking it;
/// keeping a raw non-listening Winsock socket (`bind` without `listen`!) reserves the port
/// kernel-side and causes immediate `WSAECONNREFUSED`! For pure std simplicity, we bind
/// a `TcpListener` only long enough to note we can use an active acceptor that closes
/// immediately (zero data echoed, immediate TCP RST/FIN) AND holds the port exclusively!
pub struct SinkProxyPort {
    pub port: u16,
    stop: Arc<std::sync::atomic::AtomicBool>,
    _listener: Option<std::thread::JoinHandle<()>>,
}

impl SinkProxyPort {
    pub fn bind() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind sink: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("nonblocking: {e}"))?;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_c = stop.clone();
        let handle = std::thread::spawn(move || {
            while !stop_c.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        // Drop immediately — closes proxy connection without forwarding anything.
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                        drop(stream);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(15));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            port,
            stop,
            _listener: Some(handle),
        })
    }
}

impl Drop for SinkProxyPort {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// WebView2 policies in the registry that would replace the host's settings
/// for this app (`policy:value`).
fn policy_overrides() -> Vec<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY,
    };
    let exe = std::env::current_exe()
        .ok()
        .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()));
    let mut found = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for policy in crate::WEBVIEW2_OVERRIDE_POLICIES {
            let key = HSTRING::from(format!(
                "Software\\Policies\\Microsoft\\Edge\\WebView2\\{policy}"
            ));
            for value in exe.iter().map(String::as_str).chain(["*"]) {
                let name = HSTRING::from(value);
                // SAFETY: an existence query: no type, data or size buffers.
                let status =
                    unsafe { RegGetValueW(hive, &key, &name, RRF_RT_ANY, None, None, None) };
                if status == ERROR_SUCCESS {
                    found.push(format!("{policy}:{value}"));
                }
            }
        }
    }
    found
}

/// The installed WebView2 runtime version. Refuses while anything outside the
/// app (an environment variable or a registry policy) could replace the
/// host's browser arguments, profile folder or runtime: the Hardened profile
/// must be the one in force.
pub fn runtime_version() -> Result<(String, u32), String> {
    let mut overrides: Vec<String> = crate::webview2_env_overrides(|name| std::env::var_os(name))
        .into_iter()
        .map(str::to_owned)
        .collect();
    overrides.extend(policy_overrides());
    if !overrides.is_empty() {
        return Err(format!("webview2_overridden: {}", overrides.join(",")));
    }
    let mut ver = PWSTR::null();
    // SAFETY: queries installed WebView2 runtime version; freed by `take_pwstr`.
    unsafe {
        GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut ver)
            .map_err(|e| format!("webview2_missing: {e:?}"))?;
    }
    if ver.is_null() {
        return Err("webview2_missing: null version".to_owned());
    }
    let s = take_pwstr(ver);
    let major = parse_webview2_major(&s);
    Ok((s, major))
}

fn format_headers(map: &BTreeMap<String, String>) -> String {
    map.iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("\r\n")
}

struct SharedState {
    closed: bool,
    ready: bool,
    allow_initial_nav: bool,
    in_flight: usize,
    telemetry: HostTelemetry,
    outgoing_replies: Vec<String>,
    on_ready_cb: Option<Box<dyn Fn() + Send + Sync>>,
}

/// A key the tile's window acts on rather than the tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKey {
    /// Ctrl+W.
    Close,
    /// F5.
    Reload,
}

/// A read handler's error the tile may see: a short lowercase token. Anything
/// else reaches the tile as `denied`.
fn error_token(error: &str) -> &str {
    if !error.is_empty()
        && error.len() <= 64
        && error.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
    {
        error
    } else {
        "denied"
    }
}

pub struct SolstoneTileHost {
    hwnd: HWND,
    pub opening_id: String,
    pub origin: String,
    pub root_url: String,
    pub runtime_version: String,
    pub profile: HardeningProfile,
    pub scheme: OriginScheme,
    pub udf_dir: PathBuf,
    scope: TileScope,
    auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    state: Arc<Mutex<SharedState>>,
    _sink_proxy: Option<SinkProxyPort>,
}

pub struct OpenOptions {
    pub profile: HardeningProfile,
    pub scheme: OriginScheme,
    /// Per-opening path owned by the caller, including failed opens.
    pub udf_dir: PathBuf,
    pub fixed_opening_id_for_testing: Option<String>,
    pub on_ready: Option<Box<dyn Fn() + Send + Sync>>,
    /// Called on the worker thread after a read's reply is queued. The caller
    /// wakes its UI thread to call [`SolstoneTileHost::flush_outgoing`].
    pub on_reply_queued: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The tile's renderer or browser process failed; the view is gone.
    pub on_process_failed: Option<Box<dyn Fn() + Send + Sync>>,
    /// A window key ([`HostKey`]) was pressed in the tile.
    pub on_key: Option<Box<dyn Fn(HostKey) + Send + Sync>>,
}

// Setup pumps UI messages, so early exits must explicitly detach the controller.
struct PendingController(Option<ICoreWebView2Controller>);

impl Drop for PendingController {
    fn drop(&mut self) {
        // SAFETY: still on the creating STA. No callbacks use a destroyed window.
        if let Some(controller) = self.0.take() {
            unsafe {
                let _ = controller.Close();
            }
        }
    }
}

fn decode_message(raw: &str) -> Option<Value> {
    if !fits_message_bytes(raw.len()) {
        return None;
    }
    serde_json::from_str(raw).ok()
}

fn sample(scene: bool, samples: &mut Vec<String>, value: String) {
    if !scene {
        record_sample(samples, value);
    }
}

fn record_sample(samples: &mut Vec<String>, mut value: String) {
    if samples.len() < 40 {
        let mut len = value.len().min(512);
        while !value.is_char_boundary(len) {
            len -= 1;
        }
        value.truncate(len);
        value.shrink_to_fit();
        samples.push(value);
    }
}

impl SharedState {
    fn complete(&mut self, reply: String) -> bool {
        if self.closed {
            return false;
        }
        self.outgoing_replies.push(reply);
        true
    }

    fn admit(&mut self) -> bool {
        if self.closed || self.in_flight >= MAX_IN_FLIGHT_READS {
            return false;
        }
        self.in_flight += 1;
        true
    }
}

fn deliver(
    state: &Mutex<SharedState>,
    authorized: impl Fn() -> bool,
    mut post: impl FnMut(String),
) {
    let replies = std::mem::take(&mut state.lock().unwrap().outgoing_replies);
    let count = replies.len();
    for reply in replies {
        if state.lock().unwrap().closed || !authorized() {
            break;
        }
        post(reply);
    }
    state.lock().unwrap().in_flight -= count;
}

impl SolstoneTileHost {
    pub fn open(
        hwnd: HWND,
        pkg: TilePackage,
        scope: TileScope,
        auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>,
        store: Option<Arc<dyn TilePinStore>>,
        read_handler: Option<ReadHandler>,
        opts: OpenOptions,
    ) -> Result<Self, String> {
        Self::open_view(hwnd, pkg, scope, auth, store, read_handler, opts, false)
    }

    /// The scene has neither a store nor a journal data channel. The native
    /// input window is the only surface that may accept keyboard focus.
    pub(crate) fn open_scene(
        hwnd: HWND,
        pkg: TilePackage,
        auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>,
        mut opts: OpenOptions,
    ) -> Result<Self, String> {
        opts.scheme = OriginScheme::VirtualHttps;
        opts.profile = HardeningProfile::Hardened;
        opts.fixed_opening_id_for_testing = None;
        let scope = TileScope {
            owner_id: String::new(),
            pin_id: String::new(),
            manifest_cid: pkg.manifest_cid().into(),
            grant_generation: 0,
        };
        Self::open_view(hwnd, pkg, scope, auth, None, None, opts, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn open_view(
        hwnd: HWND,
        pkg: TilePackage,
        scope: TileScope,
        auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync>,
        store: Option<Arc<dyn TilePinStore>>,
        read_handler: Option<ReadHandler>,
        opts: OpenOptions,
        scene: bool,
    ) -> Result<Self, String> {
        if pkg.manifest_cid() != scope.manifest_cid || !(auth)(&scope) {
            return Err("unauthorized".to_owned());
        }
        let (ver_str, _major) = runtime_version()?;
        if !is_webview2_version_supported(&ver_str) {
            return Err(format!(
                "unsupported_runtime: need WebView2 >= {MIN_WEBVIEW2_MAJOR}, got {ver_str}"
            ));
        }

        let oid = opts
            .fixed_opening_id_for_testing
            .unwrap_or_else(new_uuid_v4)
            .to_ascii_lowercase();
        let origin = format_tile_origin(opts.scheme, &oid);
        let root_url = format!("{origin}/");
        let udf_dir = opts.udf_dir;
        std::fs::create_dir_all(&udf_dir).map_err(|e| format!("create udf: {e}"))?;

        let sink_proxy = if opts.profile == HardeningProfile::Hardened {
            Some(SinkProxyPort::bind()?)
        } else {
            None
        };

        let env_opts = CoreWebView2EnvironmentOptions::default();
        // SAFETY: WebView2 COM interface setup on STA thread; options stay alive across call.
        let (environment, custom_crash_ok) = unsafe {
            if let Some(ref sp) = sink_proxy {
                let args = additional_browser_arguments(opts.profile)
                    .replace("{port}", &sp.port.to_string());
                env_opts.set_additional_browser_arguments(args);
            }
            // Disable automatic Microsoft crash-dump uploads and extensions via documented public API.
            env_opts.set_is_custom_crash_reporting_enabled(true);
            env_opts.set_are_browser_extensions_enabled(false);
            env_opts.set_enable_tracking_prevention(true);
            if opts.scheme == OriginScheme::CustomTile {
                let reg = CoreWebView2CustomSchemeRegistration::new("tile".to_owned());
                let reg_iface: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CustomSchemeRegistration = reg.into();
                let _ = reg_iface.SetTreatAsSecure(true);
                let _ = reg_iface.SetHasAuthorityComponent(true);
                env_opts.set_scheme_registrations(vec![Some(reg_iface)]);
            }
            let base_opts = ICoreWebView2EnvironmentOptions::from(env_opts);
            let opts3 = base_opts.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2EnvironmentOptions3>()
                .map_err(|e| format!("crash_options: {e:?}"))?;
            let mut flag = windows::core::BOOL(0);
            opts3
                .IsCustomCrashReportingEnabled(&mut flag)
                .map_err(|e| format!("crash_options: {e:?}"))?;
            if !flag.as_bool() {
                return Err("automatic_crash_reporting".into());
            }

            let (tx, rx) = mpsc::channel();
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(udf_dir.as_os_str()),
                &base_opts,
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                    move |status, env| {
                        let res = status.and_then(|()| {
                            env.ok_or_else(|| windows::core::Error::from(E_POINTER))
                        });
                        let _ = tx.send(res);
                        Ok(())
                    },
                )),
            )
            .map_err(|e| format!("create_env: {e:?}"))?;
            let env = wait_with_pump(rx)
                .map_err(|e| format!("env_pump: {e:?}"))?
                .map_err(|e| format!("env_result: {e:?}"))?;
            (env, Some(flag.as_bool()))
        };

        // Create controller with InPrivate ephemeral profile via ICoreWebView2Environment10.
        // SAFETY: STA COM call, completion handler waited with `wait_with_pump`.
        let mut pending = unsafe {
            let (tx, rx) = mpsc::channel();
            let env10 = environment
                .cast::<ICoreWebView2Environment10>()
                .map_err(|e| format!("private_environment: {e:?}"))?;
            let c_opts: ICoreWebView2ControllerOptions = env10
                .CreateCoreWebView2ControllerOptions()
                .map_err(|e| format!("ctrl_opts: {e:?}"))?;
            c_opts
                .SetIsInPrivateModeEnabled(true)
                .map_err(|e| format!("private_mode: {e:?}"))?;
            c_opts
                .SetProfileName(&HSTRING::from(format!("tile-{}", oid)))
                .map_err(|e| format!("profile_name: {e:?}"))?;
            env10
                .CreateCoreWebView2ControllerWithOptions(
                    hwnd,
                    &c_opts,
                    &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                        move |status, ctrl| {
                            let res = status.and_then(|()| {
                                ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER))
                            });
                            let _ = tx.send(res);
                            Ok(())
                        },
                    )),
                )
                .map_err(|e| format!("create_ctrl_opts: {e:?}"))?;
            let ctrl = wait_with_pump(rx)
                .map_err(|e| format!("ctrl_pump: {e:?}"))?
                .map_err(|e| format!("ctrl_result: {e:?}"))?;
            PendingController(Some(ctrl))
        };
        let controller = pending.0.as_ref().unwrap();

        let state = Arc::new(Mutex::new(SharedState {
            closed: false,
            ready: false,
            allow_initial_nav: true,
            in_flight: 0,
            telemetry: HostTelemetry {
                custom_crash_reporting_enabled: custom_crash_ok,
                ..HostTelemetry::default()
            },
            outgoing_replies: Vec::new(),
            on_ready_cb: opts.on_ready,
        }));

        // SAFETY: All WebView2 COM calls on the owning STA thread.
        let webview = unsafe {
            let wv = controller
                .CoreWebView2()
                .map_err(|e| format!("wv: {e:?}"))?;
            let profile = wv
                .cast::<ICoreWebView2_13>()
                .and_then(|wv| wv.Profile())
                .map_err(|e| format!("profile: {e:?}"))?;
            let mut private = windows::core::BOOL(0);
            profile
                .IsInPrivateModeEnabled(&mut private)
                .map_err(|e| format!("private_profile: {e:?}"))?;
            if !private.as_bool() {
                return Err("private_profile_required".into());
            }
            state.lock().unwrap().telemetry.is_in_private_mode = Some(private.as_bool());
            let settings = wv.Settings().map_err(|e| format!("settings: {e:?}"))?;
            let _ = settings.SetIsScriptEnabled(true);
            let _ = settings.SetIsWebMessageEnabled(true);
            let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
            let _ = settings.SetAreDevToolsEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(true); // owner copy still works
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetIsBuiltInErrorPageEnabled(false);
            if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
                let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
            }
            if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                let _ = s4.SetAreHostObjectsAllowed(false);
                let _ = s4.SetIsGeneralAutofillEnabled(false);
                let _ = s4.SetIsPasswordAutosaveEnabled(false);
            }
            if let Ok(s6) = settings.cast::<ICoreWebView2Settings6>() {
                let _ = s6.SetIsSwipeNavigationEnabled(false);
            }
            if let Ok(s7) = settings.cast::<ICoreWebView2Settings7>() {
                let _ = s7.SetHiddenPdfToolbarItems(
                    webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PDF_TOOLBAR_ITEMS(
                        0x1fff,
                    ),
                );
            }
            let s8 = settings
                .cast::<ICoreWebView2Settings8>()
                .map_err(|e| format!("reputation_settings: {e:?}"))?;
            s8.SetIsReputationCheckingRequired(false)
                .map_err(|e| format!("disable_reputation: {e:?}"))?;
            let mut rep = windows::core::BOOL(1);
            s8.IsReputationCheckingRequired(&mut rep)
                .map_err(|e| format!("read_reputation: {e:?}"))?;
            if rep.as_bool() {
                return Err("reputation_checking_enabled".into());
            }
            state.lock().unwrap().telemetry.reputation_checking_required = Some(rep.as_bool());
            if let Ok(p3) = profile.cast::<ICoreWebView2Profile3>() {
                let _ = p3.SetPreferredTrackingPreventionLevel(
                    webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
                );
            }
            if let Ok(wv2) = wv.cast::<ICoreWebView2_2>() {
                let _ = wv2.CookieManager().map(|cm| cm.DeleteAllCookies());
            }
            let _ = COREWEBVIEW2_DEFAULT_DOWNLOAD_DIALOG_CORNER_ALIGNMENT_TOP_LEFT;

            // Document-start defense-in-depth script (strips RTCPeerConnection + geolocation across frames).
            let (stx, srx) = mpsc::channel();
            wv.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(DOC_START_JS),
                &webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
                    Box::new(move |status, _| {
                        let _ = stx.send(status);
                        Ok(())
                    }),
                ),
            )
            .map_err(|e| format!("document_start: {e:?}"))?;
            wait_with_pump(srx)
                .map_err(|e| format!("document_start_pump: {e:?}"))?
                .map_err(|e| format!("document_start_result: {e:?}"))?;

            // Catch-all WebResourceRequested filter across ALL URLs & contexts.
            let mut tok = Default::default();
            wv.AddWebResourceRequestedFilter(
                &HSTRING::from("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            )
            .map_err(|e| format!("filter: {e:?}"))?;

            let pkg_arc = Arc::new(pkg);
            let env_c = environment.clone();
            let st_c = state.clone();
            let origin_c = origin.clone();
            let auth_c = auth.clone();
            let scope_c = scope.clone();
            let data_js = Arc::new(build_data_module_source().into_bytes());
            let pin_js = Arc::new(build_pin_store_module_source().into_bytes());

            wv.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let req = args.Request()?;
                    let mut uri_p = PWSTR::null();
                    req.Uri(&mut uri_p)?;
                    let uri = take_pwstr(uri_p);
                    let mut meth_p = PWSTR::null();
                    req.Method(&mut meth_p)?;
                    let method = take_pwstr(meth_p);

                    let make_empty = |code: i32, reason: &str| {
                        env_c.CreateWebResourceResponse(
                            None,
                            code,
                            &HSTRING::from(reason),
                            &HSTRING::from(
                                "Connection-Allowlist: (response-origin)\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff",
                            ),
                        )
                    };

                    let closed = st_c.lock().unwrap().closed;
                    let authorized = !closed && (auth_c)(&scope_c);
                    let (bytes_slice, ct, extra): (&[u8], &str, Option<&str>) =
                        match resolve_request(closed, authorized, &method, &uri, &origin_c, &pkg_arc)
                        {
                            ResourceDecision::PinStoreModule | ResourceDecision::SolstoneModule {..} if scene => {
                                return args.SetResponse(&make_empty(403,"Forbidden")?);
                            }
                            ResourceDecision::Forbidden { miss_log } => {
                                if let Some(entry) = miss_log {
                                    let mut g = st_c.lock().unwrap();
                                    sample(scene,&mut g.telemetry.intercepted_misses, entry);
                                }
                                return args.SetResponse(&make_empty(403, "Forbidden")?);
                            }
                            ResourceDecision::DataModule => {
                                (&data_js, "text/javascript; charset=utf-8", None)
                            }
                            ResourceDecision::SolstoneModule {
                                bytes,
                                content_type,
                            } => (bytes, content_type, None),
                            ResourceDecision::PinStoreModule => {
                                (&pin_js, "text/javascript; charset=utf-8", None)
                            }
                            ResourceDecision::PackageAsset(res) => {
                                (&res.bytes, &res.content_type, res.extra_csp.as_deref())
                            }
                            ResourceDecision::NotFound { miss_path } => {
                                let mut g = st_c.lock().unwrap();
                                sample(scene,&mut g.telemetry.intercepted_misses, format!("MISS {miss_path}"));
                                return args.SetResponse(&make_empty(404, "Not Found")?);
                            }
                        };
                    let headers=if scene {crate::scene_headers(ct,extra)}else{synthesized_headers(ct,extra)};
                    let hdrs=format_headers(&headers);
                    let stream = SHCreateMemStream(Some(bytes_slice));
                    let resp = env_c.CreateWebResourceResponse(
                        stream.as_ref(),
                        200,
                        &HSTRING::from("OK"),
                        &HSTRING::from(hdrs),
                    )?;
                    args.SetResponse(&resp)
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_wrr: {e:?}"))?;

            // Main-frame navigation gate: allow ONLY the initial exact root_url load.
            let st_nav = state.clone();
            let root_c = root_url.clone();
            wv.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut u = PWSTR::null();
                    args.Uri(&mut u)?;
                    let uri = take_pwstr(u);
                    let no_frag = uri.split('#').next().unwrap_or("");
                    let mut g = st_nav.lock().unwrap();
                    if !g.closed && g.allow_initial_nav && no_frag == root_c {
                        g.allow_initial_nav = false;
                        return args.SetCancel(false);
                    }
                    sample(scene, &mut g.telemetry.canceled_navigations, uri);
                    args.SetCancel(true)
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_nav: {e:?}"))?;

            // Sub-frame navigation gate: cancel ALL subframe navigations.
            let st_fn = state.clone();
            wv.add_FrameNavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut u = PWSTR::null();
                    args.Uri(&mut u)?;
                    let uri = take_pwstr(u);
                    sample(
                        scene,
                        &mut st_fn.lock().unwrap().telemetry.canceled_frame_navigations,
                        uri,
                    );
                    args.SetCancel(true)
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_fnav: {e:?}"))?;

            // New window / popup gate.
            let st_nw = state.clone();
            wv.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    st_nw.lock().unwrap().telemetry.denied_popups += 1;
                    args.SetHandled(true)
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_nw: {e:?}"))?;

            // Permissions gate (geolocation, camera, mic, clipboard-read, notifications, sensors, etc.).
            let st_perm = state.clone();
            wv.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = Default::default();
                    let _ = args.PermissionKind(&mut kind);
                    sample(
                        scene,
                        &mut st_perm.lock().unwrap().telemetry.denied_permissions,
                        format!("{:?}", kind),
                    );
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_perm: {e:?}"))?;

            // Script dialogs (alert/confirm/prompt/beforeunload) suppressed.
            let st_dlg = state.clone();
            wv.add_ScriptDialogOpening(
                &ScriptDialogOpeningEventHandler::create(Box::new(move |_, _| {
                    st_dlg.lock().unwrap().telemetry.denied_dialogs += 1;
                    Ok(())
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_dlg: {e:?}"))?;

            // Download gate (ICoreWebView2_4).
            {
                let wv4 = wv
                    .cast::<ICoreWebView2_4>()
                    .map_err(|e| format!("download_interface: {e:?}"))?;
                let st_dl = state.clone();
                wv4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut uri = String::new();
                        if let Ok(op) = args.DownloadOperation() {
                            let mut p = PWSTR::null();
                            if op.Uri(&mut p).is_ok() {
                                uri = take_pwstr(p);
                            }
                        }
                        sample(
                            scene,
                            &mut st_dl.lock().unwrap().telemetry.canceled_downloads,
                            uri,
                        );
                        let _ = args.SetHandled(true);
                        args.SetCancel(true)
                    })),
                    &mut tok,
                )
                .map_err(|e| format!("add_download: {e:?}"))?;
            }

            // Client cert prompt denial (ICoreWebView2_5).
            if let Ok(wv5) = wv.cast::<ICoreWebView2_5>() {
                let _ = wv5.add_ClientCertificateRequested(
                    &ClientCertificateRequestedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let _ = a.SetHandled(true);
                            let _ = a.SetCancel(true);
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            // External URI scheme gate (ICoreWebView2_18).
            {
                let wv18 = wv
                    .cast::<ICoreWebView2_18>()
                    .map_err(|e| format!("external_interface: {e:?}"))?;
                let st_ext = state.clone();
                wv18.add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut p = PWSTR::null();
                        let _ = args.Uri(&mut p);
                        let u = take_pwstr(p);
                        sample(
                            scene,
                            &mut st_ext.lock().unwrap().telemetry.denied_external_schemes,
                            u,
                        );
                        args.SetCancel(true)
                    })),
                    &mut tok,
                )
                .map_err(|e| format!("add_external: {e:?}"))?;
            }

            // Server cert error -> cancel + basic auth -> cancel (ICoreWebView2_14 + _10).
            if let Ok(wv14) = wv.cast::<ICoreWebView2_14>() {
                let _ = wv14.add_ServerCertificateErrorDetected(
                    &ServerCertificateErrorDetectedEventHandler::create(Box::new(
                        move |_, args| {
                            if let Some(a) = args {
                                let _ = a
                                    .SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL);
                            }
                            Ok(())
                        },
                    )),
                    &mut tok,
                );
            }
            if let Ok(wv10) =
                wv.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_10>()
            {
                let _ = wv10.add_BasicAuthenticationRequested(
                    &BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let _ = a.SetCancel(true);
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }
            if let Ok(wv24) =
                wv.cast::<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_24>()
            {
                let st_notif = state.clone();
                let _ = wv24.add_NotificationReceived(
                    &NotificationReceivedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            st_notif.lock().unwrap().telemetry.denied_notifications += 1;
                            let _ = a.SetHandled(true);
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            // Scoped DASL `tp-data` & per-pin store over exact-source WebMessageReceived.
            let st_msg = state.clone();
            let root_msg = root_url.clone();
            let auth_msg = auth.clone();
            let scope_msg = scope.clone();
            let store_msg = store.clone();
            let reader_msg = read_handler.clone();
            let wake_msg = opts.on_reply_queued.clone();
            wv.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut src_p = PWSTR::null();
                    if args.Source(&mut src_p).is_err() {
                        return Ok(());
                    }
                    let src = take_pwstr(src_p);
                    let src_no_frag = src.split('#').next().unwrap_or("");
                    let mut raw_p = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut raw_p).is_err() {
                        return Ok(());
                    }
                    let raw = take_pwstr(raw_p);
                    if scene && raw.len()>1024 {return Ok(());}
                    let Some(val) = decode_message(&raw) else {
                        return Ok(());
                    };
                    let id = val.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
                    let post_reply = |wv_opt: &Option<ICoreWebView2>, env: Value| {
                        if let Some(w) = wv_opt {
                            let _ = w.PostWebMessageAsString(&HSTRING::from(env.to_string()));
                        }
                    };
                    if src_no_frag != root_msg || st_msg.lock().unwrap().closed || !(auth_msg)(&scope_msg) {
                        if !id.is_empty() {
                            post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"closed"}));
                        }
                        return Ok(());
                    }
                    let action = val.get("action").and_then(Value::as_str).unwrap_or("");
                    if scene {
                        let payload=&val["payload"];
                        let listen=action=="tiles-protocol-up-data-ready";
                        let data=action=="tiles-protocol-up-data-payload";
                        let ready=data && payload["type"]=="glow.ready" && payload["proto"]=="solstone.glow" && payload["v"]==1;
                        if !listen && !ready && !(data && payload["type"]=="glow.theme") {
                            post_reply(&sender,json!({"type":"reply","id":id,"ok":false,"error":"denied"}));
                            return Ok(());
                        }
                        post_reply(&sender,json!({"type":"reply","id":id,"ok":true,"value":null}));
                        if ready {
                            let cb={
                                let mut g=st_msg.lock().unwrap();
                                g.ready=true;
                                g.on_ready_cb.take()
                            };
                            if let Some(cb)=cb {cb();}
                        }
                        return Ok(());
                    }
                    if action == "tiles-protocol-up-data-ready" {
                        let cb_opt = {
                            let mut g = st_msg.lock().unwrap();
                            g.ready = true;
                            g.on_ready_cb.take()
                        };
                        post_reply(&sender, json!({"type":"reply","id":id,"ok":true,"value":true}));
                        if let Some(cb) = cb_opt {
                            cb();
                        }
                        return Ok(());
                    }
                    if !st_msg.lock().unwrap().ready {
                        post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"invalid"}));
                        return Ok(());
                    }
                    match action {
                        "tiles-protocol-up-data-payload" => {
                            let Some(payload) = val.get("payload").filter(|v| v.is_object()).cloned() else {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"invalid"}));
                                return Ok(());
                            };
                            let Some(reader) = reader_msg.clone() else {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"unavailable"}));
                                return Ok(());
                            };
                            {
                                if !st_msg.lock().unwrap().admit() {
                                    post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"unavailable"}));
                                    return Ok(());
                                }
                            }
                            let st_bg = st_msg.clone();
                            let auth_bg = auth_msg.clone();
                            let scope_bg = scope_msg.clone();
                            let wake_bg = wake_msg.clone();
                            std::thread::spawn(move || {
                                let env = if st_bg.lock().unwrap().closed || !(auth_bg)(&scope_bg) {
                                    json!({"type":"reply","id":id,"ok":false,"error":"denied"})
                                } else {
                                    match reader(&scope_bg, payload) {
                                        Ok(reply) => {
                                            if st_bg.lock().unwrap().closed || !(auth_bg)(&scope_bg) {
                                                json!({"type":"reply","id":id,"ok":false,"error":"denied"})
                                            } else if !fits_message_bytes(reply.to_string().len()) {
                                                json!({"type":"reply","id":id,"ok":false,"error":"too_large"})
                                            } else {
                                                json!({"type":"reply","id":id,"ok":true,"value":reply})
                                            }
                                        }
                                        Err(error) => json!({"type":"reply","id":id,"ok":false,"error":error_token(&error)}),
                                    }
                                };
                                let queued = st_bg.lock().unwrap().complete(env.to_string());
                                if queued {
                                    if let Some(wake) = &wake_bg {
                                        wake();
                                    }
                                }
                            });
                        }
                        "solstone-pin-get" => {
                            let key = val.pointer("/payload/key").and_then(Value::as_str).unwrap_or("");
                            if !fits_pref_key_value(key, "") {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"invalid_key"}));
                                return Ok(());
                            }
                            let Some(ref st) = store_msg else {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"unavailable"}));
                                return Ok(());
                            };
                            match st.get(key, &scope_msg) {
                                Ok(v) => post_reply(&sender, json!({"type":"reply","id":id,"ok":true,"value":v})),
                                Err(_) => post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"denied"})),
                            }
                        }
                        "solstone-pin-put" => {
                            let key = val.pointer("/payload/key").and_then(Value::as_str).unwrap_or("");
                            let value = val.pointer("/payload/value").and_then(Value::as_str);
                            if !fits_pref_key_value(key, "") {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"invalid_key"}));
                                return Ok(());
                            }
                            let Some(v) = value.filter(|s| fits_pref_key_value(key, s)) else {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"invalid_value"}));
                                return Ok(());
                            };
                            let Some(ref st) = store_msg else {
                                post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"unavailable"}));
                                return Ok(());
                            };
                            match st.put(key, v, &scope_msg) {
                                Ok(()) => post_reply(&sender, json!({"type":"reply","id":id,"ok":true,"value":true})),
                                Err(_) => post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"denied"})),
                            }
                        }
                        _ => post_reply(&sender, json!({"type":"reply","id":id,"ok":false,"error":"unsupported"})),
                    }
                    Ok(())
                })),
                &mut tok,
            )
            .map_err(|e| format!("add_msg: {e:?}"))?;

            if let Some(failed) = opts.on_process_failed {
                let st_pf = state.clone();
                let _ = wv.add_ProcessFailed(
                    &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        // `args` is this callback's live event argument; `kind`
                        // is a valid out pointer (inside the open's unsafe block).
                        args.ProcessFailedKind(&mut kind)?;
                        // Only the tile's own page going away ends it; a GPU,
                        // utility or subframe process restarts on its own.
                        let ends_tile = kind
                            == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE;
                        if ends_tile && !st_pf.lock().unwrap().closed {
                            failed();
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }
            if let Some(on_key) = opts.on_key {
                let _ = controller.add_AcceleratorKeyPressed(
                    &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut kind = Default::default();
                        args.KeyEventKind(&mut kind)?;
                        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                            return Ok(());
                        }
                        let mut key = 0u32;
                        args.VirtualKey(&mut key)?;
                        // Inside the surrounding unsafe block: reads this
                        // thread's keyboard state.
                        let ctrl = GetKeyState(i32::from(VK_CONTROL.0)) < 0;
                        let action = if ctrl && key == u32::from(VK_W.0) {
                            Some(HostKey::Close)
                        } else if !ctrl && key == u32::from(VK_F5.0) {
                            Some(HostKey::Reload)
                        } else {
                            None
                        };
                        if let Some(action) = action {
                            args.SetHandled(true)?;
                            on_key(action);
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_ok() {
                let _ = controller.SetBounds(rect);
            }
            let _ = controller.SetIsVisible(true);
            if !scene {
                let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
            if !(auth)(&scope) {
                return Err("unauthorized".into());
            }
            wv.Navigate(&HSTRING::from(root_url.as_str()))
                .map_err(|e| format!("navigate: {e:?}"))?;
            wv
        };

        let controller = pending.0.take().unwrap();
        Ok(Self {
            hwnd,
            opening_id: oid,
            origin,
            root_url,
            runtime_version: ver_str,
            profile: opts.profile,
            scheme: opts.scheme,
            udf_dir,
            scope,
            auth,
            controller,
            webview,
            state,
            _sink_proxy: sink_proxy,
        })
    }

    /// Size the view to its window's client area (after `WM_SIZE` or a DPI
    /// change). The caller keeps any area of its own outside the client rect.
    pub fn fit_to_client(&self) {
        let mut rect = RECT::default();
        // SAFETY: STA Win32 and WebView2 COM calls on the owning thread.
        unsafe {
            if GetClientRect(self.hwnd, &mut rect).is_ok() {
                let _ = self.controller.SetBounds(rect);
            }
        }
    }

    /// Show or hide the view (the window's cover under the dashboard lock).
    pub fn set_visible(&self, visible: bool) {
        // SAFETY: STA WebView2 COM call.
        unsafe {
            let _ = self.controller.SetIsVisible(visible);
        }
    }

    /// The window moved (`WM_MOVE`/`WM_MOVING`), so popups such as the
    /// context menu stay with it.
    pub fn notify_position_changed(&self) {
        // SAFETY: STA WebView2 COM call.
        unsafe {
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
    }

    /// Flush completed async worker-thread `tp-data` replies onto the STA thread.
    /// Production callers trigger this via `PostMessageW` to their window proc or
    /// call it inside their UI loop.
    pub fn flush_outgoing(&self) {
        deliver(
            &self.state,
            || (self.auth)(&self.scope),
            |message| {
                // SAFETY: each COM call runs on the STA with no state lock held.
                unsafe {
                    let _ = self.webview.PostWebMessageAsString(&HSTRING::from(message));
                }
            },
        );
    }

    /// Deliver an unsolicited JSON payload over DASL `tp-data` via `PostWebMessageAsString`
    /// (does NOT run `ExecuteScript`, so Chromium grants zero synthetic user activation).
    pub fn send(&self, payload: Value) -> Result<(), String> {
        {
            let g = self.state.lock().unwrap();
            if g.closed || !g.ready || !(self.auth)(&self.scope) {
                return Err("not_ready".to_owned());
            }
        }
        if !payload.is_object() {
            return Err("invalid_payload".to_owned());
        }
        let env = json!({"type": "push", "payload": payload}).to_string();
        if !fits_message_bytes(env.len()) {
            return Err("too_large".to_owned());
        }
        // SAFETY: STA WebView2 COM call.
        unsafe {
            self.webview
                .PostWebMessageAsString(&HSTRING::from(env))
                .map_err(|e| format!("post_msg: {e:?}"))
        }
    }

    pub fn is_ready(&self) -> bool {
        self.state.lock().unwrap().ready
    }

    pub fn telemetry(&self) -> HostTelemetry {
        self.state.lock().unwrap().telemetry.clone()
    }

    pub fn webview(&self) -> &ICoreWebView2 {
        &self.webview
    }

    pub fn eval_raw(&self, script: &str) -> Result<String, String> {
        let (tx, rx) = mpsc::channel();
        // SAFETY: STA WebView2 COM call waited with `wait_with_pump`.
        unsafe {
            self.webview
                .ExecuteScript(
                    &HSTRING::from(script),
                    &ExecuteScriptCompletedHandler::create(Box::new(move |status, res| {
                        let out = status.map(|()| res);
                        let _ = tx.send(out);
                        Ok(())
                    })),
                )
                .map_err(|e| format!("exec: {e:?}"))?;
        }
        wait_with_pump(rx)
            .map_err(|e| format!("eval_pump: {e:?}"))?
            .map_err(|e| format!("eval_res: {e:?}"))
    }

    pub fn close(&self, remove_udf: bool) {
        {
            let mut g = self.state.lock().unwrap();
            if g.closed {
                return;
            }
            g.closed = true;
            g.ready = false;
            g.outgoing_replies.clear();
            g.on_ready_cb = None;
        }
        // SAFETY: STA WebView2 COM shutdown.
        unsafe {
            let _ = self.webview.Stop();
            let _ = self.controller.SetIsVisible(false);
            let _ = self.controller.Close();
        }
        if remove_udf {
            let dir = self.udf_dir.clone();
            for _ in 0..8 {
                if std::fs::remove_dir_all(&dir).is_ok() || !Path::new(&dir).exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        }
    }
}

fn build_data_module_source() -> String {
    r#"const wv = window.chrome && window.chrome.webview;
const listeners = new Set();
const pending = new Map();
let seq = 0;
if (wv) {
  wv.addEventListener('message', ev => {
    let msg;
    try { msg = typeof ev.data === 'string' ? JSON.parse(ev.data) : ev.data; } catch (_) { return; }
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'reply' && pending.has(msg.id)) {
      const p = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.ok) p.resolve(msg.value);
      else p.reject(new Error(msg.error || 'denied'));
    } else if (msg.type === 'push') {
      for (const fn of Array.from(listeners)) {
        try { fn(msg.payload); } catch (_) {}
      }
    }
  });
}
const call = (action, payload) => new Promise((resolve, reject) => {
  if (!wv) { reject(new Error('closed')); return; }
  const id = 'd' + (++seq);
  const raw = JSON.stringify({ id, action, payload });
  if (new TextEncoder().encode(raw).length > MAX_BYTES) { reject(new Error('too_large')); return; }
  pending.set(id, { resolve, reject });
  try { wv.postMessage(raw); }
  catch (e) { pending.delete(id); reject(e); }
});
export function addDataHandler(fn) { if (typeof fn === 'function') listeners.add(fn); }
export function removeDataHandler(fn) { listeners.delete(fn); }
export function listen() { return call('tiles-protocol-up-data-ready', null); }
export async function sendData(payload) {
  const reply = await call('tiles-protocol-up-data-payload', payload);
  if (reply !== null && reply !== undefined) {
    for (const fn of Array.from(listeners)) {
      try { fn(reply); } catch (_) {}
    }
  }
  return reply;
}
"#
    .replace("MAX_BYTES", &crate::MAX_MESSAGE_BYTES.to_string())
}

fn build_pin_store_module_source() -> String {
    r#"const wv = window.chrome && window.chrome.webview;
const pending = new Map();
let seq = 0;
if (wv) {
  wv.addEventListener('message', ev => {
    let msg;
    try { msg = typeof ev.data === 'string' ? JSON.parse(ev.data) : ev.data; } catch (_) { return; }
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'reply' && pending.has(msg.id)) {
      const p = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.ok) p.resolve(msg.value);
      else p.reject(new Error(msg.error || 'denied'));
    }
  });
}
const call = (action, payload) => new Promise((resolve, reject) => {
  if (!wv) { reject(new Error('closed')); return; }
  const id = 'p' + (++seq);
  const raw = JSON.stringify({ id, action, payload });
  if (new TextEncoder().encode(raw).length > MAX_BYTES) { reject(new Error('too_large')); return; }
  pending.set(id, { resolve, reject });
  try { wv.postMessage(raw); }
  catch (e) { pending.delete(id); reject(e); }
});
export const get = key => call('solstone-pin-get', { key });
export const put = (key, value) => call('solstone-pin-put', { key, value });
"#
    .replace("MAX_BYTES", &crate::MAX_MESSAGE_BYTES.to_string())
}

pub fn new_uuid_v4() -> String {
    let mut b = [0u8; 16];
    // SAFETY: BCryptGenRandom with BCRYPT_USE_SYSTEM_PREFERRED_RNG fills `b` using the OS CSPRNG.
    unsafe {
        use windows::Win32::Security::Cryptography::{
            BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        };
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::{
        compute_cid_v1, TilePackageInput, DATA_MODULE_PATH, PIN_STORE_MODULE_PATH,
        SOLSTONE_MODULE_PATH, SOLSTONE_MODULE_SOURCE,
    };

    #[test]
    fn native_messages_and_refusal_samples_are_bounded_in_bytes() {
        let raw = format!(r#""{}""#, "é".repeat(crate::MAX_MESSAGE_BYTES / 2 - 1));
        assert!(decode_message(&raw).is_some());
        assert_eq!(decode_message(&format!("{raw} ")), None);
        let mut samples = vec![];
        for _ in 0..100 {
            record_sample(&mut samples, "界".repeat(2000));
        }
        assert_eq!(samples.len(), 40);
        assert!(samples.iter().all(|s| s.len() == 510));
    }

    #[test]
    fn a_queued_read_keeps_its_slot_until_flush_and_revocation_stops_delivery() {
        use std::cell::Cell;
        let state = Mutex::new(SharedState {
            closed: false,
            ready: true,
            allow_initial_nav: false,
            in_flight: 0,
            telemetry: HostTelemetry::default(),
            outgoing_replies: vec![],
            on_ready_cb: None,
        });
        let live = Cell::new(true);
        {
            let mut s = state.lock().unwrap();
            for n in 0..MAX_IN_FLIGHT_READS {
                assert!(s.admit());
                assert!(s.complete(n.to_string()));
            }
            assert!(!s.admit());
        }
        let mut posted = vec![];
        deliver(
            &state,
            || live.get(),
            |reply| {
                posted.push(reply);
                live.set(false);
            },
        );
        assert_eq!(posted, ["0"]);
        assert_eq!(state.lock().unwrap().in_flight, 0);
        assert!(state.lock().unwrap().admit());
        assert!(state.lock().unwrap().complete("control".into()));
        deliver(&state, || true, |reply| posted.push(reply));
        assert_eq!(posted, ["0", "control"]);
    }

    #[test]
    fn windows_host_dispatch_serves_marker_and_reserved_modules() {
        let html = b"<!doctype html><title>win-tile</title>";
        let manifest = b"manifest-win";
        let manifest_cid = compute_cid_v1(0x71, manifest);
        let pkg = TilePackage::from_verified_inputs(
            manifest,
            &manifest_cid,
            vec![TilePackageInput {
                path: "/".to_owned(),
                content_type: "text/html".to_owned(),
                bytes: html.to_vec(),
                expected_cid: compute_cid_v1(0x55, html),
                extra_csp: None,
            }],
        )
        .expect("valid package");
        let origin = format_tile_origin(OriginScheme::VirtualHttps, &new_uuid_v4());
        assert!(!build_data_module_source().is_empty());
        assert!(!build_pin_store_module_source().is_empty());
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}{SOLSTONE_MODULE_PATH}"),
                &origin,
                &pkg,
            ),
            ResourceDecision::SolstoneModule {
                bytes: SOLSTONE_MODULE_SOURCE.as_bytes(),
                content_type: "text/javascript; charset=utf-8",
            }
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}{DATA_MODULE_PATH}"),
                &origin,
                &pkg,
            ),
            ResourceDecision::DataModule
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}{PIN_STORE_MODULE_PATH}"),
                &origin,
                &pkg,
            ),
            ResourceDecision::PinStoreModule
        );
        assert_eq!(
            resolve_request(
                false,
                true,
                "GET",
                &format!("{origin}/.well-known/web-tiles/unknown.js"),
                &origin,
                &pkg,
            ),
            ResourceDecision::NotFound {
                miss_path: "/.well-known/web-tiles/unknown.js".to_owned(),
            }
        );
        assert_eq!(
            resolve_request(
                true,
                true,
                "GET",
                &format!("{origin}{SOLSTONE_MODULE_PATH}"),
                &origin,
                &pkg,
            ),
            ResourceDecision::Forbidden { miss_log: None }
        );
    }
}
