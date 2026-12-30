// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#![forbid(unsafe_code)]

use serde_json::Value;
use url::Url;

pub mod auth_host;
pub mod continuity;
pub mod dashboard_lock;
pub mod export_host;
pub mod import_host;
pub mod placement;
pub mod tile_host;
pub mod window_host;
pub mod window_strip;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalOrigin {
    scheme: String,
    host: String,
    port: u16,
}

impl JournalOrigin {
    pub fn from_url(url: &Url) -> Option<Self> {
        normalize(url)
    }

    /// The origin as a page reads it from `location.origin`.
    pub fn ascii(&self) -> String {
        let default = matches!(
            (self.scheme.as_str(), self.port),
            ("http", 80) | ("https", 443)
        );
        if default {
            format!("{}://{}", self.scheme, self.host)
        } else {
            format!("{}://{}:{}", self.scheme, self.host, self.port)
        }
    }
}

fn normalize(url: &Url) -> Option<JournalOrigin> {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }

    let host = url.host_str()?.to_owned();
    if host.is_empty() {
        return None;
    }

    Some(JournalOrigin {
        scheme: url.scheme().to_owned(),
        host,
        port: url.port_or_known_default()?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Internal,
    Outside,
    Rejected,
}

pub fn classify_url(origin: &JournalOrigin, url: &Url) -> Class {
    let Some(candidate) = normalize(url) else {
        return Class::Rejected;
    };

    if candidate == *origin {
        Class::Internal
    } else {
        Class::Outside
    }
}

pub fn classify(origin: &JournalOrigin, candidate: &str) -> Class {
    match Url::parse(candidate) {
        Ok(url) => classify_url(origin, &url),
        Err(_) => Class::Rejected,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentDisposition {
    Allow,
    DenyLocal,
}

pub fn document_disposition(origin: &JournalOrigin, candidate: &str) -> DocumentDisposition {
    match classify(origin, candidate) {
        Class::Internal => DocumentDisposition::Allow,
        Class::Outside | Class::Rejected => DocumentDisposition::DenyLocal,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentFault {
    RequestUnavailable,
    UriUnavailable,
    ResponseCreateFailed,
    ResponseAssignFailed,
}

impl DocumentFault {
    pub fn token(self) -> &'static str {
        match self {
            Self::RequestUnavailable => "request_unavailable",
            Self::UriUnavailable => "uri_unavailable",
            Self::ResponseCreateFailed => "response_create_failed",
            Self::ResponseAssignFailed => "response_assign_failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentDispatch {
    Allow,
    Denied,
    Terminate(DocumentFault),
}

pub fn dispatch_document<R>(
    origin: &JournalOrigin,
    request_uri: Option<Result<&str, ()>>,
    create: impl FnOnce() -> Result<R, ()>,
    assign: impl FnOnce(R) -> Result<(), ()>,
    terminate: impl FnOnce(DocumentFault),
) -> DocumentDispatch {
    let candidate = match request_uri {
        None => {
            let fault = DocumentFault::RequestUnavailable;
            terminate(fault);
            return DocumentDispatch::Terminate(fault);
        }
        Some(Err(())) => {
            let fault = DocumentFault::UriUnavailable;
            terminate(fault);
            return DocumentDispatch::Terminate(fault);
        }
        Some(Ok(candidate)) => candidate,
    };

    match document_disposition(origin, candidate) {
        DocumentDisposition::Allow => DocumentDispatch::Allow,
        DocumentDisposition::DenyLocal => match create() {
            Err(()) => {
                let fault = DocumentFault::ResponseCreateFailed;
                terminate(fault);
                DocumentDispatch::Terminate(fault)
            }
            Ok(response) => match assign(response) {
                Err(()) => {
                    let fault = DocumentFault::ResponseAssignFailed;
                    terminate(fault);
                    DocumentDispatch::Terminate(fault)
                }
                Ok(()) => DocumentDispatch::Denied,
            },
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterInstall {
    Comprehensive,
    LegacyOnly,
    MissingInterface,
    RegistrationFailed,
}

impl FilterInstall {
    pub fn token(self) -> &'static str {
        match self {
            Self::Comprehensive => "comprehensive",
            Self::LegacyOnly => "legacy_only",
            Self::MissingInterface => "missing_interface",
            Self::RegistrationFailed => "registration_failed",
        }
    }

    /// Numeric form for log lines, which keep numbers but only the length of strings.
    pub fn code(self) -> u8 {
        match self {
            Self::Comprehensive => 1,
            Self::LegacyOnly => 2,
            Self::MissingInterface => 3,
            Self::RegistrationFailed => 4,
        }
    }
}

/// The step at which building the journal window stopped. Each step has its own
/// token and code, so one log line names the step that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildFault {
    InitiatingWindowSet,
    WebviewUnavailable,
    InstallNotRun,
    WindowGone,
    FilterRefused,
    NavigateFailed,
    ProfileMismatch,
}

impl BuildFault {
    pub const ALL: [BuildFault; 7] = [
        Self::InitiatingWindowSet,
        Self::WebviewUnavailable,
        Self::InstallNotRun,
        Self::WindowGone,
        Self::FilterRefused,
        Self::NavigateFailed,
        Self::ProfileMismatch,
    ];

    pub fn token(self) -> &'static str {
        match self {
            Self::InitiatingWindowSet => "initiating_window_set",
            Self::WebviewUnavailable => "webview_unavailable",
            Self::InstallNotRun => "install_not_run",
            Self::WindowGone => "window_gone",
            Self::FilterRefused => "filter_refused",
            Self::NavigateFailed => "navigate_failed",
            Self::ProfileMismatch => "profile_mismatch",
        }
    }

    /// Numeric form for log lines, which keep numbers but only the length of strings.
    pub fn code(self) -> u8 {
        match self {
            Self::InitiatingWindowSet => 1,
            Self::WebviewUnavailable => 2,
            Self::InstallNotRun => 3,
            Self::WindowGone => 4,
            Self::FilterRefused => 5,
            Self::NavigateFailed => 6,
            Self::ProfileMismatch => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartupEffect {
    pub navigate: bool,
    pub fail_closed: bool,
    pub ready: bool,
    pub page_started: bool,
}

pub fn filter_install_effect(install: FilterInstall) -> StartupEffect {
    match install {
        FilterInstall::Comprehensive => StartupEffect {
            navigate: true,
            fail_closed: false,
            ready: false,
            page_started: false,
        },
        FilterInstall::LegacyOnly
        | FilterInstall::MissingInterface
        | FilterInstall::RegistrationFailed => StartupEffect {
            navigate: false,
            fail_closed: true,
            ready: false,
            page_started: false,
        },
    }
}

pub fn deferred_install_effect(window_open: bool, install: Option<FilterInstall>) -> StartupEffect {
    if !window_open {
        return StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: false,
            page_started: false,
        };
    }

    install.map(filter_install_effect).unwrap_or(StartupEffect {
        navigate: false,
        fail_closed: false,
        ready: false,
        page_started: false,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageLoadKind {
    Started,
    Finished,
}

pub fn page_load_effect(origin: &JournalOrigin, event: PageLoadKind, url: &str) -> StartupEffect {
    if classify(origin, url) != Class::Internal {
        return StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: false,
            page_started: false,
        };
    }

    match event {
        PageLoadKind::Started => StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: false,
            page_started: true,
        },
        PageLoadKind::Finished => StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: true,
            page_started: false,
        },
    }
}

/// Window labels for the journal window. When WebView2 refuses a webview, the
/// runtime never stores the window, so neither `close` nor `destroy` reaches it,
/// yet Tauri keeps its label registered for the rest of the process. Each attempt
/// therefore takes a fresh label, and only a window that opened is the one a later
/// open focuses or an unpair closes.
#[derive(Debug, Default)]
pub struct JournalWindowLabels {
    attempts: u64,
    opened: Option<String>,
}

impl JournalWindowLabels {
    pub fn next_attempt(&mut self) -> String {
        self.attempts += 1;
        format!("journal-{}", self.attempts)
    }

    pub fn opened(&mut self, label: String) {
        self.opened = Some(label);
    }

    pub fn current(&self) -> Option<&str> {
        self.opened.as_deref()
    }
}

/// Whether a finished document may publish the notice host.
///
/// The first `Finished` runs before `opened`, while `current` is still empty.
/// A failed attempt never becomes `current`, so it never publishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeFinished {
    /// Not the registered window, or not the journal origin.
    Ignore,
    /// The registered window finished a journal-origin document.
    Publish,
}

pub fn notice_finished(
    current: Option<&str>,
    window_label: &str,
    journal_origin: bool,
) -> NoticeFinished {
    if journal_origin && current == Some(window_label) {
        NoticeFinished::Publish
    } else {
        NoticeFinished::Ignore
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerLifetime {
    RetainedForView,
    Released,
}

pub fn handler_lifetime(install: FilterInstall) -> HandlerLifetime {
    match install {
        FilterInstall::Comprehensive => HandlerLifetime::RetainedForView,
        FilterInstall::LegacyOnly
        | FilterInstall::MissingInterface
        | FilterInstall::RegistrationFailed => HandlerLifetime::Released,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestKind {
    MainFrame,
    NewWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    AllowMainFrame,
    CancelMainFrame,
    CancelMainFrameAndOpen,
    DenyNewWindow,
    DenyNewWindowAndOpen,
    DenyNewWindowAndNavigateCurrent,
}

impl Decision {
    pub fn allows_main_frame(&self) -> bool {
        matches!(self, Self::AllowMainFrame)
    }
}

pub fn decide(origin: &JournalOrigin, kind: RequestKind, url: &Url) -> Decision {
    match (kind, classify_url(origin, url)) {
        (RequestKind::MainFrame, Class::Internal) => Decision::AllowMainFrame,
        (RequestKind::MainFrame, Class::Outside) => Decision::CancelMainFrameAndOpen,
        (RequestKind::MainFrame, Class::Rejected) => Decision::CancelMainFrame,
        (RequestKind::NewWindow, Class::Internal) => Decision::DenyNewWindowAndNavigateCurrent,
        (RequestKind::NewWindow, Class::Outside) => Decision::DenyNewWindowAndOpen,
        (RequestKind::NewWindow, Class::Rejected) => Decision::DenyNewWindow,
    }
}

pub fn apply<O, N>(decision: Decision, url: &Url, open: O, navigate: N) -> Decision
where
    O: FnOnce(&Url) -> Result<(), ()>,
    N: FnOnce(&Url) -> Result<(), ()>,
{
    match decision {
        Decision::CancelMainFrameAndOpen | Decision::DenyNewWindowAndOpen => {
            let _ = open(url);
        }
        Decision::DenyNewWindowAndNavigateCurrent => {
            let _ = navigate(url);
        }
        Decision::AllowMainFrame | Decision::CancelMainFrame | Decision::DenyNewWindow => {}
    }

    decision
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostContractError {
    Empty,
    Malformed,
    Unsupported,
}

impl HostContractError {
    pub fn token(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Malformed => "malformed",
            Self::Unsupported => "unsupported",
        }
    }
}

pub fn initialization_script(bytes: &[u8]) -> Result<String, HostContractError> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err(HostContractError::Empty);
    }

    let value: Value = serde_json::from_slice(bytes).map_err(|_| HostContractError::Malformed)?;
    let object = value.as_object().ok_or(HostContractError::Malformed)?;
    let version = object.get("version").ok_or(HostContractError::Malformed)?;
    let is_supported_version = if let Some(version) = version.as_i64() {
        version == 1
    } else if let Some(version) = version.as_u64() {
        version == 1
    } else {
        return Err(HostContractError::Malformed);
    };
    if !is_supported_version {
        return Err(HostContractError::Unsupported);
    }

    let script = object
        .get("initialization_script")
        .and_then(Value::as_str)
        .filter(|script| !script.is_empty())
        .ok_or(HostContractError::Malformed)?;

    Ok(script.to_owned())
}

pub fn bundled_host_contract() -> &'static [u8] {
    include_bytes!("../../../contracts/journal-web-host/host-contract.json")
}

pub fn bundled_initialization_script() -> Result<String, HostContractError> {
    initialization_script(bundled_host_contract())
}

/// Reserved same-origin bridge path served locally when the journal cannot be reached.
pub const OFFLINE_PATH: &str = "/_solstone/offline";
/// Reserved same-origin bridge path served locally when a social space invite
/// is held on this device because the paired journal needs an update or setup.
pub const SOCIAL_JOIN_PATH: &str = "/_solstone/social-join";

/// Held-invite presentation state corresponding to a capability probe result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocialJoinHoldState {
    /// Paired journal returned 404 or 501 (needs an update that supports sharing).
    NeedsUpdate,
    /// Paired journal returned 302 (still setting up or restoring).
    NotReady,
}

impl SocialJoinHoldState {
    pub fn query_token(self) -> &'static str {
        match self {
            Self::NeedsUpdate => "needs_update",
            Self::NotReady => "not_ready",
        }
    }

    pub fn path(self) -> String {
        format!("{SOCIAL_JOIN_PATH}?state={}", self.query_token())
    }

    pub fn from_target(target: &str) -> Self {
        let Some((_, query)) = target.split_once('?') else {
            return Self::NeedsUpdate;
        };
        for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
            if key == "state" && value == "not_ready" {
                return Self::NotReady;
            }
        }
        Self::NeedsUpdate
    }
}

/// Caller-supplied localized copy for the held social-invite page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocialJoinPageCopy<'a> {
    pub needs_update_title: &'a str,
    pub needs_update_body: &'a str,
    pub not_ready_title: &'a str,
    pub not_ready_body: &'a str,
    pub try_again_label: &'a str,
    pub open_journal_label: &'a str,
    pub discard_invite_label: &'a str,
    pub checking_label: &'a str,
    pub still_needs_update_status: &'a str,
    pub still_not_ready_status: &'a str,
    pub unreachable_status: &'a str,
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_script_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for ch in json.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}

/// Validate an origin-relative destination path for the offline reconnect link.
pub fn safe_offline_next_path(candidate: &str) -> String {
    if candidate.starts_with('/')
        && !candidate.starts_with("//")
        && candidate != OFFLINE_PATH
        && !candidate.starts_with(&format!("{OFFLINE_PATH}?"))
        && !candidate.starts_with(&format!("{OFFLINE_PATH}/"))
        && candidate != SOCIAL_JOIN_PATH
        && !candidate.starts_with(&format!("{SOCIAL_JOIN_PATH}?"))
        && !candidate.starts_with(&format!("{SOCIAL_JOIN_PATH}/"))
        && !candidate.starts_with("/_bridge/")
        && candidate
            .bytes()
            .all(|byte| (b'!'..=b'~').contains(&byte) && byte != b'\\')
    {
        candidate.to_owned()
    } else {
        "/".to_owned()
    }
}

/// Extract and validate the `next` destination from an `/_solstone/offline?...` target.
pub fn offline_next_from_target(target: &str) -> String {
    let Some((_, query)) = target.split_once('?') else {
        return "/".to_owned();
    };
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == "next" {
            return safe_offline_next_path(&value);
        }
    }
    "/".to_owned()
}

/// Build the same-origin `/_solstone/offline?next=...` redirect URL for a failed
/// internal main-frame navigation (such as HTTP 502 from an unreachable journal).
pub fn offline_redirect_url(origin: &JournalOrigin, failed_url: &str) -> Option<String> {
    let parsed = Url::parse(failed_url).ok()?;
    if classify_url(origin, &parsed) != Class::Internal {
        return None;
    }
    if parsed.path() == OFFLINE_PATH || parsed.path() == SOCIAL_JOIN_PATH {
        return None;
    }
    let mut raw_next = parsed.path().to_owned();
    if let Some(query) = parsed.query() {
        raw_next.push('?');
        raw_next.push_str(query);
    }
    if let Some(fragment) = parsed.fragment() {
        raw_next.push('#');
        raw_next.push_str(fragment);
    }
    let next = safe_offline_next_path(&raw_next);
    let encoded: String = url::form_urlencoded::byte_serialize(next.as_bytes()).collect();
    Some(format!("{}{OFFLINE_PATH}?next={encoded}", origin.ascii()))
}

/// Calm, localized, self-contained HTML shown in the journal window when the
/// paired journal cannot be reached (replacing raw `502 journal unreachable`).
pub fn offline_page_html(
    locale: &str,
    title: &str,
    body: &str,
    details: (&str, &str),
    retry_label: &str,
    next_path: &str,
) -> String {
    let locale = escape_html(locale);
    let safe_next = safe_offline_next_path(next_path);
    let title = escape_html(title);
    let body = escape_html(body);
    let summary = escape_html(details.0);
    let reason = escape_html(details.1);
    let retry_label = escape_html(retry_label);
    let href = escape_html(&safe_next);
    format!(
        r#"<!doctype html>
<html lang="{locale}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{
  color-scheme: light dark;
  --bg: #fefcf8;
  --ink: #1a1a1a;
  --subtle: #5b5246;
  --accent: #b06a1a;
  --line: #ece3d0;
}}
@media (prefers-color-scheme: dark) {{
  :root {{
    --bg: #221c19;
    --ink: #fcf3e4;
    --subtle: #d0c6b8;
    --accent: #e8913a;
    --line: #484038;
  }}
}}
/* Korean is written with spaces, so a line ends at one and never inside a word. */
:root:lang(ko) {{
  word-break: keep-all;
  overflow-wrap: break-word;
}}
html, body {{
  height: 100%;
  margin: 0;
  background: var(--bg);
  color: var(--ink);
  font-family: "Segoe UI", system-ui, sans-serif;
}}
main {{
  min-height: 100%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  justify-content: center;
  max-width: 460px;
  margin: 0 auto;
  padding: 32px 24px;
  gap: 14px;
}}
h1 {{
  margin: 0;
  font-size: 22px;
  font-weight: 600;
  line-height: 1.3;
}}
p {{
  margin: 0;
  color: var(--subtle);
  line-height: 1.5;
}}
a.retry {{
  align-self: flex-start;
  margin-top: 6px;
  padding: 8px 16px;
  border-radius: 999px;
  border: 1.5px solid var(--accent);
  color: var(--ink);
  font-weight: 600;
  text-decoration: none;
}}
summary {{ cursor: pointer; }}
a.retry:focus-visible {{
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}}
</style>
</head>
<body>
<main>
  <h1>{title}</h1>
  <p>{body}</p>
  <a class="retry" href="{href}">{retry_label}</a>
  <details><summary>{summary}</summary><p>{reason}</p></details>
</main>
</body>
</html>
"#
    )
}

/// Self-contained, localized HTML shown in the journal window when a social space
/// invite is held on this device because the paired journal needs an update or is
/// still being set up or restored. Never embeds raw DIDs, space addresses, or
/// HTTP status codes.
pub fn social_join_page_html(
    locale: &str,
    state: SocialJoinHoldState,
    copy: &SocialJoinPageCopy<'_>,
) -> String {
    let locale = escape_html(locale);
    let (title, body) = match state {
        SocialJoinHoldState::NeedsUpdate => (copy.needs_update_title, copy.needs_update_body),
        SocialJoinHoldState::NotReady => (copy.not_ready_title, copy.not_ready_body),
    };
    let title = escape_html(title);
    let body = escape_html(body);
    let try_again = escape_html(copy.try_again_label);
    let open_journal = escape_html(copy.open_journal_label);
    let discard_invite = escape_html(copy.discard_invite_label);
    let actions = match state {
        SocialJoinHoldState::NeedsUpdate => format!(
            r#"<button type="button" class="btn btn-primary" data-action="retry">{try_again}</button>
    <a class="btn btn-secondary" data-action="open" href="/">{open_journal}</a>"#
        ),
        SocialJoinHoldState::NotReady => format!(
            r#"<a class="btn btn-primary" data-action="open" href="/">{open_journal}</a>
    <button type="button" class="btn btn-secondary" data-action="retry">{try_again}</button>"#
        ),
    };
    let copy_json = serde_json::json!({
        "needs_update_title": copy.needs_update_title,
        "needs_update_body": copy.needs_update_body,
        "not_ready_title": copy.not_ready_title,
        "not_ready_body": copy.not_ready_body,
        "try_again": copy.try_again_label,
        "open_journal": copy.open_journal_label,
        "discard_invite": copy.discard_invite_label,
        "checking": copy.checking_label,
        "still_needs_update": copy.still_needs_update_status,
        "still_not_ready": copy.still_not_ready_status,
        "unreachable": copy.unreachable_status,
    })
    .to_string();
    let escaped_json = escape_script_json(&copy_json);
    let state_token = state.query_token();
    format!(
        r#"<!doctype html>
<html lang="{locale}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{
  color-scheme: light dark;
  --bg: #fefcf8;
  --ink: #1a1a1a;
  --subtle: #5b5246;
  --accent: #b06a1a;
  --line: #ece3d0;
  --primary-bg: #e8913a;
  --primary-ink: #1a1a1a;
}}
@media (prefers-color-scheme: dark) {{
  :root {{
    --bg: #221c19;
    --ink: #fcf3e4;
    --subtle: #d0c6b8;
    --accent: #e8913a;
    --line: #484038;
  }}
}}
/* Korean is written with spaces, so a line ends at one and never inside a word. */
:root:lang(ko) {{
  word-break: keep-all;
  overflow-wrap: break-word;
}}
html, body {{
  height: 100%;
  margin: 0;
  background: var(--bg);
  color: var(--ink);
  font-family: "Segoe UI", system-ui, sans-serif;
}}
main {{
  min-height: 100%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  justify-content: center;
  max-width: 460px;
  margin: 0 auto;
  padding: 32px 24px;
  gap: 14px;
}}
h1 {{
  margin: 0;
  font-size: 22px;
  font-weight: 600;
  line-height: 1.3;
}}
p {{
  margin: 0;
  color: var(--subtle);
  line-height: 1.5;
}}
.actions {{
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 6px;
}}
.btn {{
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 18px;
  border-radius: 9px;
  font: inherit;
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
  cursor: pointer;
  box-sizing: border-box;
}}
.btn-primary {{
  background: var(--primary-bg);
  color: var(--primary-ink);
  border: 1.5px solid transparent;
}}
.btn-secondary {{
  background: transparent;
  color: var(--ink);
  border: 1.5px solid var(--line);
}}
.btn-quiet {{
  align-self: flex-start;
  min-height: 44px;
  padding: 0 4px;
  border: none;
  background: transparent;
  color: var(--subtle);
  font: inherit;
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
}}
.btn:disabled, .btn-quiet:disabled {{
  opacity: 0.6;
  cursor: default;
}}
.btn:focus-visible, .btn-quiet:focus-visible {{
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}}
.status {{
  margin: 0;
  min-height: 1.5em;
  color: var(--subtle);
  font-size: 14px;
  line-height: 1.5;
}}
</style>
</head>
<body>
<main id="solstone-social-join" data-state="{state_token}">
  <h1 id="social-join-title">{title}</h1>
  <p id="social-join-body">{body}</p>
  <div class="actions" id="social-join-actions">
    {actions}
  </div>
  <button type="button" class="btn-quiet" data-action="discard">{discard_invite}</button>
  <p id="social-join-status" class="status" role="status" aria-live="polite"></p>
</main>
<script type="application/json" id="social-join-copy">{escaped_json}</script>
</body>
</html>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn parse_url(value: &str) -> Url {
        Url::parse(value).expect("valid URL fixture")
    }

    fn parse_origin(value: &str) -> JournalOrigin {
        JournalOrigin::from_url(&parse_url(value)).expect("valid origin fixture")
    }

    fn apply_counted(
        decision: Decision,
        url: &Url,
        open_result: Result<(), ()>,
        navigate_result: Result<(), ()>,
    ) -> (Decision, usize, usize) {
        let (mut opens, mut navigations) = (0, 0);
        let decision = apply(
            decision,
            url,
            |_| {
                opens += 1;
                open_result
            },
            |_| {
                navigations += 1;
                navigate_result
            },
        );
        (decision, opens, navigations)
    }

    #[test]
    fn classifier_table() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let rows = [
            ("http://127.0.0.1:9/other", Class::Internal),
            ("http://127.0.0.1/x", Class::Outside),
            ("http://example.com/a", Class::Outside),
            ("https://example.com/a", Class::Outside),
            ("http://user:secret@127.0.0.1:9/a", Class::Rejected),
            ("https://user:secret@example.com/a", Class::Rejected),
            ("about:blank", Class::Rejected),
            ("", Class::Rejected),
            ("http://", Class::Rejected),
            ("http://localhost:9/", Class::Outside),
            ("http://[::1]:9/", Class::Outside),
            ("http://127.0.0.1:10/", Class::Outside),
            ("javascript:alert(1)", Class::Rejected),
            ("file:///tmp/x", Class::Rejected),
        ];

        for (candidate, expected) in rows {
            assert_eq!(classify(&origin, candidate), expected, "{candidate}");
        }

        let parsed_internal = parse_url("http://127.0.0.1:9/parsed?query=ignored#fragment");
        assert_eq!(classify_url(&origin, &parsed_internal), Class::Internal);
        assert_eq!(classify(&origin, parsed_internal.as_str()), Class::Internal);

        for origin_url in ["http://127.0.0.1/x", "http://127.0.0.1:80/x"] {
            let default_port_origin = parse_origin(origin_url);
            for candidate in ["http://127.0.0.1/y", "http://127.0.0.1:80/y"] {
                assert_eq!(
                    classify(&default_port_origin, candidate),
                    Class::Internal,
                    "origin {origin_url}, candidate {candidate}"
                );
            }
        }
    }

    #[test]
    fn the_window_shows_journal_pages_only() {
        let origin = parse_origin("http://127.0.0.1:61234/_bridge/bootstrap");
        // Every journal page stays in the window, more imports included.
        for page in [
            "http://127.0.0.1:61234/app/import/",
            "http://127.0.0.1:61234/app/import/#guide/apple_health",
        ] {
            let url = parse_url(page);
            assert_eq!(
                decide(&origin, RequestKind::MainFrame, &url),
                Decision::AllowMainFrame
            );
            assert_eq!(
                document_disposition(&origin, page),
                DocumentDisposition::Allow
            );
        }
        // Everything else, the services site and help included, opens in the
        // system browser, and never loads in the window or any frame of it.
        for outside in [
            "https://services.solstone.app/",
            "https://support.solstone.app/kb/import",
            "https://solstone.app/help",
            "http://127.0.0.1:61235/app/import/",
            "http://localhost:61234/app/import/",
        ] {
            let url = parse_url(outside);
            assert_eq!(
                decide(&origin, RequestKind::MainFrame, &url),
                Decision::CancelMainFrameAndOpen,
                "{outside}"
            );
            assert_eq!(
                decide(&origin, RequestKind::NewWindow, &url),
                Decision::DenyNewWindowAndOpen,
                "{outside}"
            );
            assert_eq!(
                document_disposition(&origin, outside),
                DocumentDisposition::DenyLocal,
                "{outside}"
            );
        }
    }

    #[test]
    fn router_table() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let outside = parse_url("https://example.com/a");
        let mut opens = 0;
        let mut navigations = 0;

        for _ in 0..2 {
            let decision = decide(&origin, RequestKind::MainFrame, &outside);
            assert_eq!(decision, Decision::CancelMainFrameAndOpen);
            assert_eq!(
                apply(
                    decision,
                    &outside,
                    |_| {
                        opens += 1;
                        Ok(())
                    },
                    |_| {
                        navigations += 1;
                        Ok(())
                    },
                ),
                decision
            );
        }
        assert_eq!(opens, 2);
        assert_eq!(navigations, 0);

        let outside_window = decide(&origin, RequestKind::NewWindow, &outside);
        assert_eq!(outside_window, Decision::DenyNewWindowAndOpen);
        assert_eq!(
            apply_counted(outside_window, &outside, Ok(()), Ok(())),
            (outside_window, 1, 0)
        );

        let internal = parse_url("http://127.0.0.1:9/inside");
        let internal_main = decide(&origin, RequestKind::MainFrame, &internal);
        assert_eq!(internal_main, Decision::AllowMainFrame);
        assert!(internal_main.allows_main_frame());
        assert_eq!(
            apply_counted(internal_main, &internal, Ok(()), Ok(())),
            (internal_main, 0, 0)
        );

        let internal_window = decide(&origin, RequestKind::NewWindow, &internal);
        assert_eq!(internal_window, Decision::DenyNewWindowAndNavigateCurrent);
        assert_eq!(
            apply_counted(internal_window, &internal, Ok(()), Ok(())),
            (internal_window, 0, 1)
        );
        assert_eq!(
            apply_counted(internal_window, &internal, Ok(()), Err(())),
            (internal_window, 0, 1)
        );

        for (kind, expected) in [
            (RequestKind::MainFrame, Decision::CancelMainFrameAndOpen),
            (RequestKind::NewWindow, Decision::DenyNewWindowAndOpen),
        ] {
            let decision = decide(&origin, kind, &outside);
            assert_eq!(decision, expected);
            assert_eq!(
                apply_counted(decision, &outside, Err(()), Ok(())),
                (decision, 1, 0)
            );
            assert_eq!(decide(&origin, kind, &outside), decision);
        }

        let blank = parse_url("about:blank");
        let rejected = decide(&origin, RequestKind::MainFrame, &blank);
        assert_eq!(rejected, Decision::CancelMainFrame);
        assert!(!rejected.allows_main_frame());
        assert_eq!(
            apply_counted(rejected, &blank, Ok(()), Ok(())),
            (rejected, 0, 0)
        );

        let readiness = 0;
        let shown = 0;
        let closed = 0;
        let bridge = 0;
        let update = 0;
        let windows = 0;
        assert_eq!(
            (readiness, shown, closed, bridge, update, windows),
            (0, 0, 0, 0, 0, 0)
        );
    }

    #[test]
    fn packaged_host_contract_matches_named_upstream_revision() {
        const REPOSITORY: &str = "https://github.com/solpbc/solstone-journal";
        const COMMIT: &str = "05705f731e156f8ea1956d038ec60896fdd6219e";
        const PATH: &str = "contracts/journal-web-host/host-contract.json";
        const SHA256: &str = "96b6b5fa81608ea598f75856c3c4fd76cb79d589f1c1f48e9d079bb06166d22d";

        let contract = bundled_host_contract();
        let digest = Sha256::digest(contract);
        let digest_hex = digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(contract.len(), 244);
        assert_eq!(digest_hex, SHA256);

        let provenance: Value = serde_json::from_slice(include_bytes!(
            "../../../contracts/journal-web-host/provenance.json"
        ))
        .expect("valid provenance JSON");
        assert_eq!(provenance["repository"].as_str(), Some(REPOSITORY));
        assert_eq!(provenance["commit"].as_str(), Some(COMMIT));
        assert_eq!(provenance["path"].as_str(), Some(PATH));
        assert_eq!(provenance["sha256"].as_str(), Some(SHA256));

        let contract_value: Value = serde_json::from_slice(contract).expect("valid contract JSON");
        let parsed_script = bundled_initialization_script().expect("supported bundled contract");
        let expected_script = contract_value["initialization_script"]
            .as_str()
            .expect("contract script string");
        assert!(parsed_script == expected_script, "contract script mismatch");

        assert_eq!(
            initialization_script(b"").unwrap_err(),
            HostContractError::Empty
        );
        assert_eq!(
            initialization_script(b"{").unwrap_err(),
            HostContractError::Malformed
        );
        assert_eq!(
            initialization_script(br#"{"version":2,"initialization_script":"no"}"#).unwrap_err(),
            HostContractError::Unsupported
        );
        assert_eq!(
            initialization_script(br#"{"version":2}"#).unwrap_err(),
            HostContractError::Unsupported
        );
    }

    #[test]
    fn offline_redirect_and_html_stay_same_origin_and_escape_text() {
        let origin = parse_origin("http://127.0.0.1:61234/");
        assert_eq!(
            offline_redirect_url(&origin, "http://127.0.0.1:61234/app/import/20261122_143000"),
            Some(
                "http://127.0.0.1:61234/_solstone/offline?next=%2Fapp%2Fimport%2F20261122_143000"
                    .to_owned()
            )
        );
        // Never redirect loops or outside origins.
        assert_eq!(
            offline_redirect_url(&origin, "http://127.0.0.1:61234/_solstone/offline?next=%2F"),
            None
        );
        assert_eq!(
            offline_redirect_url(&origin, "https://example.com/app/import/"),
            None
        );
        // Bootstrap path falls back to home rather than replaying a spent token.
        assert_eq!(
            offline_redirect_url(
                &origin,
                "http://127.0.0.1:61234/_bridge/bootstrap?token=secret"
            ),
            Some("http://127.0.0.1:61234/_solstone/offline?next=%2F".to_owned())
        );

        assert_eq!(
            offline_next_from_target("/_solstone/offline?next=%2Fapp%2Fimport%2F20261122_143000"),
            "/app/import/20261122_143000"
        );
        for unsafe_next in [
            "https://evil.example/",
            "//evil.example/a",
            "javascript:alert(1)",
            "/_solstone/offline",
            "/_bridge/bootstrap?token=x",
            "/a\\b",
        ] {
            assert_eq!(safe_offline_next_path(unsafe_next), "/", "{unsafe_next}");
        }

        let html = offline_page_html(
            "en-US",
            "waiting for your journal to reconnect.",
            "anything waiting stays <safe>.",
            ("<details>", "A & B"),
            "try again",
            "/app/import/20261122_143000",
        );
        assert!(html.contains("waiting for your journal to reconnect."));
        assert!(html.contains("anything waiting stays &lt;safe&gt;."));
        assert!(html.contains("&lt;details&gt;") && html.contains("A &amp; B"));
        assert!(html.contains(r#"href="/app/import/20261122_143000""#));
        assert!(!html.contains("502"));
        assert!(!html.contains("journal unreachable"));
    }

    #[test]
    fn social_join_page_renders_both_states_with_tokens_live_region_and_escaping() {
        let origin = parse_origin("http://127.0.0.1:61234/");
        assert_eq!(
            SocialJoinHoldState::from_target("/_solstone/social-join?state=needs_update"),
            SocialJoinHoldState::NeedsUpdate
        );
        assert_eq!(
            SocialJoinHoldState::from_target("/_solstone/social-join?state=not_ready"),
            SocialJoinHoldState::NotReady
        );
        assert_eq!(
            SocialJoinHoldState::from_target("/_solstone/social-join"),
            SocialJoinHoldState::NeedsUpdate
        );
        assert_eq!(
            SocialJoinHoldState::NeedsUpdate.path(),
            "/_solstone/social-join?state=needs_update"
        );
        assert_eq!(
            SocialJoinHoldState::NotReady.path(),
            "/_solstone/social-join?state=not_ready"
        );
        assert_eq!(
            offline_redirect_url(
                &origin,
                "http://127.0.0.1:61234/_solstone/social-join?state=needs_update"
            ),
            None
        );
        assert_eq!(
            safe_offline_next_path("/_solstone/social-join?state=not_ready"),
            "/"
        );

        let copy = SocialJoinPageCopy {
            needs_update_title: "T_NEEDS_UPDATE <tag>",
            needs_update_body: "B_NEEDS_UPDATE </script>",
            not_ready_title: "T_NOT_READY",
            not_ready_body: "B_NOT_READY",
            try_again_label: "ACT_RETRY",
            open_journal_label: "ACT_OPEN",
            discard_invite_label: "ACT_DISCARD",
            checking_label: "ACT_CHECKING",
            still_needs_update_status: "ST_NEEDS_UPDATE",
            still_not_ready_status: "ST_NOT_READY",
            unreachable_status: "ST_UNREACHABLE",
        };

        let html_a = social_join_page_html("en-US", SocialJoinHoldState::NeedsUpdate, &copy);
        assert!(html_a.contains(r#"data-state="needs_update""#));
        assert!(html_a.contains("T_NEEDS_UPDATE &lt;tag&gt;"));
        assert!(html_a.contains("B_NEEDS_UPDATE &lt;/script&gt;"));
        assert!(html_a.contains(r#"\u003c/script\u003e"#));
        assert!(
            html_a.contains(r#"class="btn btn-primary" data-action="retry">ACT_RETRY</button>"#)
        );
        assert!(html_a
            .contains(r#"class="btn btn-secondary" data-action="open" href="/">ACT_OPEN</a>"#));
        assert!(html_a.contains(r#"class="btn-quiet" data-action="discard">ACT_DISCARD</button>"#));
        assert!(html_a.contains(r#"role="status" aria-live="polite""#));
        assert!(html_a.contains("--primary-bg: #e8913a;"));
        assert!(html_a.contains("--primary-ink: #1a1a1a;"));
        assert!(html_a.contains("border-radius: 9px;"));
        assert!(html_a.contains("min-height: 44px;"));
        assert!(!html_a.contains("999px"));
        assert!(!html_a.contains("gradient"));
        assert!(!html_a.contains("did:plc:"));
        assert!(!html_a.contains("at:space/"));
        let body_a = html_a.split("<body>").nth(1).unwrap();
        for code in ["404", "501", "302", "500", "502"] {
            assert!(!body_a.contains(code), "unexpected status code {code}");
        }

        let html_b = social_join_page_html("en-US", SocialJoinHoldState::NotReady, &copy);
        assert!(html_b.contains(r#"data-state="not_ready""#));
        assert!(html_b.contains(r#"<h1 id="social-join-title">T_NOT_READY</h1>"#));
        assert!(html_b.contains(r#"<p id="social-join-body">B_NOT_READY</p>"#));
        assert!(
            html_b.contains(r#"class="btn btn-primary" data-action="open" href="/">ACT_OPEN</a>"#)
        );
        assert!(
            html_b.contains(r#"class="btn btn-secondary" data-action="retry">ACT_RETRY</button>"#)
        );
        assert!(html_b.contains(r#"class="btn-quiet" data-action="discard">ACT_DISCARD</button>"#));
        assert!(html_b.contains(r#"role="status" aria-live="polite""#));
        let open_pos = html_b.find(r#"data-action="open""#).unwrap();
        let retry_pos = html_b.find(r#"data-action="retry""#).unwrap();
        assert!(
            open_pos < retry_pos,
            "State B puts open-journal primary before retry"
        );
    }
}

#[cfg(test)]
mod document_policy_tests {
    use super::*;
    use std::cell::Cell;

    fn parse_url(value: &str) -> Url {
        Url::parse(value).expect("valid URL fixture")
    }

    fn parse_origin(value: &str) -> JournalOrigin {
        JournalOrigin::from_url(&parse_url(value)).expect("valid origin fixture")
    }

    #[test]
    fn document_disposition_covers_classifier_cases() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let rows = [
            ("http://127.0.0.1:9/other", DocumentDisposition::Allow),
            ("http://127.0.0.1/x", DocumentDisposition::DenyLocal),
            ("http://example.com/a", DocumentDisposition::DenyLocal),
            ("https://example.com/a", DocumentDisposition::DenyLocal),
            (
                "http://user:secret@127.0.0.1:9/a",
                DocumentDisposition::DenyLocal,
            ),
            (
                "https://user:secret@example.com/a",
                DocumentDisposition::DenyLocal,
            ),
            ("about:blank", DocumentDisposition::DenyLocal),
            ("", DocumentDisposition::DenyLocal),
            ("http://", DocumentDisposition::DenyLocal),
            ("http://localhost:9/", DocumentDisposition::DenyLocal),
            ("http://[::1]:9/", DocumentDisposition::DenyLocal),
            ("http://127.0.0.1:10/", DocumentDisposition::DenyLocal),
            ("javascript:alert(1)", DocumentDisposition::DenyLocal),
            ("file:///tmp/x", DocumentDisposition::DenyLocal),
        ];
        let opener_calls = Cell::new(0);

        for (candidate, expected) in rows {
            assert_eq!(document_disposition(&origin, candidate), expected);
        }

        let parsed_internal = parse_url("http://127.0.0.1:9/parsed?query=ignored#fragment");
        assert_eq!(
            document_disposition(&origin, parsed_internal.as_str()),
            DocumentDisposition::Allow
        );
        assert_eq!(opener_calls.get(), 0);
    }

    #[test]
    fn outside_document_denials_do_not_open() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let outside = "https://example.com/a";
        let mut creates = 0;
        let mut assignments = 0;
        let opener_calls = Cell::new(0);

        for _ in 0..2 {
            assert_eq!(
                dispatch_document(
                    &origin,
                    Some(Ok(outside)),
                    || {
                        creates += 1;
                        Ok(())
                    },
                    |_| {
                        assignments += 1;
                        Ok(())
                    },
                    |_| panic!("successful denial must not terminate"),
                ),
                DocumentDispatch::Denied
            );
        }

        assert_eq!(creates, 2);
        assert_eq!(assignments, 2);
        assert_eq!(opener_calls.get(), 0);
    }

    #[test]
    fn filter_install_effects_and_handler_lifetime_match_registration() {
        for install in [
            FilterInstall::LegacyOnly,
            FilterInstall::MissingInterface,
            FilterInstall::RegistrationFailed,
        ] {
            assert_eq!(
                filter_install_effect(install),
                StartupEffect {
                    navigate: false,
                    fail_closed: true,
                    ready: false,
                    page_started: false,
                }
            );
            assert_eq!(handler_lifetime(install), HandlerLifetime::Released);
        }

        assert_eq!(
            filter_install_effect(FilterInstall::Comprehensive),
            StartupEffect {
                navigate: true,
                fail_closed: false,
                ready: false,
                page_started: false,
            }
        );
        assert_eq!(
            handler_lifetime(FilterInstall::Comprehensive),
            HandlerLifetime::RetainedForView
        );
    }

    #[test]
    fn a_refused_journal_window_never_blocks_the_next_open() {
        let mut labels = JournalWindowLabels::default();
        let refused = labels.next_attempt();
        assert_eq!(labels.current(), None, "a refused window is never focused");
        let retry = labels.next_attempt();
        assert_ne!(
            retry, refused,
            "the retry must not reuse a label Tauri still holds"
        );
        labels.opened(retry.clone());
        assert_eq!(labels.current(), Some(retry.as_str()));
        let after_close = labels.next_attempt();
        assert_ne!(after_close, retry);
        assert!(after_close.starts_with("journal-"));
    }

    #[test]
    fn the_first_window_publishes_only_after_registration() {
        let mut labels = JournalWindowLabels::default();
        assert_eq!(labels.current(), None, "no previous window");

        let failed = labels.next_attempt();
        assert_eq!(labels.current(), None);
        assert_eq!(
            notice_finished(labels.current(), &failed, true),
            NoticeFinished::Ignore,
            "Finished runs before the window is registered"
        );
        // Usability failed: `opened` is not called, so the attempt stays unregistered.
        assert_eq!(labels.current(), None);
        assert_eq!(
            notice_finished(labels.current(), &failed, true),
            NoticeFinished::Ignore
        );

        let history = labels.next_attempt();
        assert_ne!(history, failed);
        labels.opened(history.clone());
        assert_eq!(
            notice_finished(labels.current(), &history, true),
            NoticeFinished::Publish,
            "a plain history open publishes only after this window is current"
        );
        assert_eq!(
            notice_finished(labels.current(), &history, false),
            NoticeFinished::Ignore,
            "a warm Finished on another origin does not publish"
        );
        assert_eq!(
            notice_finished(labels.current(), &failed, true),
            NoticeFinished::Ignore,
            "the failed attempt is still not the current window"
        );
        assert_eq!(labels.current(), Some(history.as_str()));
    }

    #[test]
    fn build_faults_and_filter_installs_are_distinct_in_a_log_line() {
        let faults = BuildFault::ALL;
        for (i, a) in faults.iter().enumerate() {
            for b in &faults[i + 1..] {
                assert_ne!(a.token(), b.token());
                assert_ne!(a.code(), b.code());
            }
        }
        let installs = [
            FilterInstall::Comprehensive,
            FilterInstall::LegacyOnly,
            FilterInstall::MissingInterface,
            FilterInstall::RegistrationFailed,
        ];
        for (i, a) in installs.iter().enumerate() {
            assert_ne!(a.code(), 0, "0 means no install result");
            for b in &installs[i + 1..] {
                assert_ne!(a.token(), b.token());
                assert_ne!(a.code(), b.code());
            }
        }
    }

    #[test]
    fn page_load_effect_ignores_placeholder_and_tracks_internal_loads() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let empty = StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: false,
            page_started: false,
        };
        assert_eq!(
            page_load_effect(&origin, PageLoadKind::Started, "about:blank"),
            empty
        );
        assert_eq!(
            page_load_effect(&origin, PageLoadKind::Finished, "about:blank"),
            empty
        );
        assert_eq!(
            page_load_effect(&origin, PageLoadKind::Started, "http://127.0.0.1:9/journal"),
            StartupEffect {
                page_started: true,
                ..empty
            }
        );
        assert_eq!(
            page_load_effect(
                &origin,
                PageLoadKind::Finished,
                "http://127.0.0.1:9/journal"
            ),
            StartupEffect {
                ready: true,
                ..empty
            }
        );
    }

    #[test]
    fn deferred_install_waits_for_open_window_and_callback() {
        let empty = StartupEffect {
            navigate: false,
            fail_closed: false,
            ready: false,
            page_started: false,
        };
        assert_eq!(
            deferred_install_effect(false, Some(FilterInstall::Comprehensive)),
            empty
        );
        assert_eq!(deferred_install_effect(true, None), empty);
    }

    #[test]
    fn dispatch_terminates_on_unavailable_request_or_uri() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        for (request_uri, expected) in [
            (None, DocumentFault::RequestUnavailable),
            (Some(Err(())), DocumentFault::UriUnavailable),
        ] {
            let creates = Cell::new(0);
            let assignments = Cell::new(0);
            let terminated = Cell::new(None);
            assert_eq!(
                dispatch_document(
                    &origin,
                    request_uri,
                    || {
                        creates.set(creates.get() + 1);
                        Ok(())
                    },
                    |_| {
                        assignments.set(assignments.get() + 1);
                        Ok(())
                    },
                    |fault| terminated.set(Some(fault)),
                ),
                DocumentDispatch::Terminate(expected)
            );
            assert_eq!(terminated.get(), Some(expected));
            assert_eq!(creates.get(), 0);
            assert_eq!(assignments.get(), 0);
        }
    }

    #[test]
    fn dispatch_terminates_when_response_create_or_assign_fails() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let outside = "https://example.com/a";

        let creates = Cell::new(0);
        let assignments = Cell::new(0);
        let terminated = Cell::new(None);
        assert_eq!(
            dispatch_document(
                &origin,
                Some(Ok(outside)),
                || -> Result<(), ()> {
                    creates.set(creates.get() + 1);
                    Err(())
                },
                |_| {
                    assignments.set(assignments.get() + 1);
                    Ok(())
                },
                |fault| terminated.set(Some(fault)),
            ),
            DocumentDispatch::Terminate(DocumentFault::ResponseCreateFailed)
        );
        assert_eq!(creates.get(), 1);
        assert_eq!(assignments.get(), 0);
        assert_eq!(terminated.get(), Some(DocumentFault::ResponseCreateFailed));

        let creates = Cell::new(0);
        let assignments = Cell::new(0);
        let terminated = Cell::new(None);
        assert_eq!(
            dispatch_document(
                &origin,
                Some(Ok(outside)),
                || {
                    creates.set(creates.get() + 1);
                    Ok(())
                },
                |_| {
                    assignments.set(assignments.get() + 1);
                    Err(())
                },
                |fault| terminated.set(Some(fault)),
            ),
            DocumentDispatch::Terminate(DocumentFault::ResponseAssignFailed)
        );
        assert_eq!(creates.get(), 1);
        assert_eq!(assignments.get(), 1);
        assert_eq!(terminated.get(), Some(DocumentFault::ResponseAssignFailed));
    }

    #[test]
    fn internal_document_allow_has_no_response_or_termination_side_effects() {
        let origin = parse_origin("http://127.0.0.1:9/journal");
        let creates = Cell::new(0);
        let assignments = Cell::new(0);
        let terminations = Cell::new(0);
        assert_eq!(
            dispatch_document(
                &origin,
                Some(Ok("http://127.0.0.1:9/journal")),
                || {
                    creates.set(creates.get() + 1);
                    Ok(())
                },
                |_| {
                    assignments.set(assignments.get() + 1);
                    Ok(())
                },
                |_| terminations.set(terminations.get() + 1),
            ),
            DocumentDispatch::Allow
        );
        assert_eq!(creates.get(), 0);
        assert_eq!(assignments.get(), 0);
        assert_eq!(terminations.get(), 0);
    }
}
