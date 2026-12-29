// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Capture-exclusion policy — the trust-critical core.
//!
//! This is the **pure tier**: no platform dependency, no `unsafe`, fully
//! host-testable. It owns three things:
//!
//! 1. [`ExclusionRules`] — the owner-configured policy (excluded apps,
//!    window-title patterns, auto-exclude private-browsing), persisted to
//!    `exclusions.json` and edited over IPC.
//! 2. [`evaluate`] — given the rules and the windows present on the captured
//!    display *at frame time* (enumerated by the platform tier), decides whether
//!    the frame passes through, has regions redacted, or must be dropped whole.
//! 3. [`apply_redaction`] — blacks out the excluded regions in a frame buffer.
//!
//! **Why software redaction.** Unlike macOS (ScreenCaptureKit's
//! `SCContentFilter` excludes windows structurally at the compositor), Windows
//! WGC has no per-window exclude on a monitor capture, and
//! `SetWindowDisplayAffinity` only governs a process's *own* windows. So the
//! excluded surface lands in the composited monitor frame and we remove it here,
//! post-capture, before the frame is encoded into a segment.
//!
//! **Fail closed, never silently.** The guarantee is that an excluded surface
//! never enters a segment. When the platform tier can identify an excluded
//! window but cannot give us reliable geometry to redact it — or cannot read a
//! window's identity at all while a content-dependent rule is active — the only
//! honest move is to drop the whole frame ([`ExclusionDecision::Drop`]) rather
//! than risk a leak. The caller surfaces drop/redaction counts in health so the
//! owner sees that exclusion is doing its job.

#![forbid(unsafe_code)]

use observer_model::ScreenPixelFormat;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// Owner-configured capture-exclusion policy. Persisted to `exclusions.json` and
/// surfaced/edited via the IPC command surface. The default excludes the
/// password manager apps in [`PASSWORD_MANAGER_EXES`] and auto-excludes
/// private-browsing (matching the macOS observer's defaults), the trust-forward
/// choice: a fresh install errs toward *not* capturing them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExclusionRules {
    /// Executable file names (e.g. `"slack.exe"`), matched **case-insensitively
    /// and exactly** against a window's owning process image name — never a
    /// substring. This is the robust-process-identity key that avoids the macOS
    /// audit's fuzzy-name failure mode: the owner picks from the live running-app
    /// list, so the value is always a real running process's exe.
    #[serde(default)]
    pub excluded_exes: Vec<String>,
    /// Window-title keywords. A window is excluded when its title **contains**
    /// any of these (case-insensitive substring), matching the macOS
    /// title-pattern model. Plain substrings, not glob/regex.
    #[serde(default)]
    pub title_patterns: Vec<String>,
    /// Auto-exclude private browser windows. Detection reads the window title,
    /// keyed on the browser's exe, and recognizes only the browsers whose private
    /// mode reaches their own title (see [`is_private_window`]: Edge and Firefox).
    /// Owner copy must say the rest are not recognized: a browser that doesn't
    /// mark its title, or one not in the table, is not auto-detected.
    #[serde(default = "default_true")]
    pub exclude_private_browsing: bool,
}

/// Password manager apps excluded by default, by the image name of the process
/// that draws each one's windows, read from each app's own installer. A password
/// manager used inside a browser is drawn by the browser's process, so it is not
/// matched by these.
pub const PASSWORD_MANAGER_EXES: &[&str] = &[
    "1password.exe",
    "bitwarden.exe",
    "keepass.exe",
    "keepassxc.exe",
    "keeperpasswordmanager.exe",
    "lastpass for desktop.exe",
    "protonpass.exe",
];

impl Default for ExclusionRules {
    fn default() -> Self {
        Self {
            excluded_exes: PASSWORD_MANAGER_EXES
                .iter()
                .map(|exe| exe.to_string())
                .collect(),
            title_patterns: Vec::new(),
            exclude_private_browsing: true,
        }
    }
}

impl ExclusionRules {
    /// Whether any rule is configured. The capture hot path skips window
    /// enumeration entirely when this is false — no rules, no per-frame cost.
    pub fn is_active(&self) -> bool {
        !self.excluded_exes.is_empty()
            || !self.title_patterns.is_empty()
            || self.exclude_private_browsing
    }

    /// These rules with every [`PASSWORD_MANAGER_EXES`] entry they lack added
    /// after the owner's own, for an install set up before the defaults had them.
    pub fn with_password_managers(&self) -> Self {
        let mut rules = self.clone();
        rules
            .excluded_exes
            .extend(PASSWORD_MANAGER_EXES.iter().map(|exe| exe.to_string()));
        rules.normalized()
    }

    /// Canonical form for storage and matching: trimmed, exe names lowercased,
    /// title patterns lowercased, empties dropped, de-duplicated (order-stable).
    /// Applied when the owner sets rules so the stored form is the matched form.
    pub fn normalized(&self) -> Self {
        Self {
            excluded_exes: dedupe_lower(&self.excluded_exes, str::to_ascii_lowercase),
            title_patterns: dedupe_lower(&self.title_patterns, str::to_lowercase),
            exclude_private_browsing: self.exclude_private_browsing,
        }
    }
}

fn dedupe_lower(values: &[String], lower: fn(&str) -> String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let v = lower(v.trim());
        if v.is_empty() || out.contains(&v) {
            continue;
        }
        out.push(v);
    }
    out
}

/// A rectangle in the captured monitor's physical-pixel space (origin at the
/// monitor's top-left). `x`/`y` may be negative when a window straddles the
/// monitor's top/left edge; [`apply_redaction`] clamps to the frame bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One top-level window present on the captured display at frame time, as the
/// platform enumerator (`capture-wgc`) reports it. Geometry is already mapped
/// into the captured monitor's physical-pixel space. `Serialize` so the
/// `--dump-windows` diagnostic can emit the enumerator's view as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowInfo {
    /// Owning process image file name, lowercased (e.g. `"chrome.exe"`). Empty
    /// when it could not be read (see `identity_uncertain`).
    pub exe_name: String,
    /// Window title. Empty when the window has no title or it could not be read.
    pub title: String,
    /// Visible bounds in monitor-relative physical pixels, or `None` when the
    /// enumerator could not determine them with confidence (a failed geometry
    /// call, an un-mappable coordinate, a DPI mismatch). A `None` here on an
    /// *excluded* window forces a whole-frame drop — we will not encode a frame
    /// we can't redact safely.
    pub bounds: Option<Rect>,
    /// The enumerator could not read this window's identity (exe and/or title)
    /// with confidence — e.g. a higher-integrity process not queryable from the
    /// medium-integrity observer. With a content-dependent rule active, this
    /// forces a drop (we can't prove the window isn't an excluded surface).
    pub identity_uncertain: bool,
}

/// A distinct running application offered to the owner in the exclusion picker.
/// The owner picks one of these so the stored exclusion key is always a real
/// running process's exe — the robust-identity path that avoids guessable
/// free-text and the macOS fuzzy-name failure mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningApp {
    /// Lowercased exe file name (the value stored in [`ExclusionRules`]).
    pub exe_name: String,
    /// A human-friendly label (a representative window title), for display only.
    pub display_name: String,
}

/// The verdict for one captured frame. Adjacently tagged so the `Redact` rects
/// serialize (an internally-tagged enum cannot hold a newtype-of-sequence) — this
/// shape is only used by the `--dump-windows` diagnostic; the capture path matches
/// the value directly and never serializes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "verdict", content = "rects", rename_all = "snake_case")]
pub enum ExclusionDecision {
    /// No excluded surface present — encode the frame unchanged.
    Pass,
    /// Black out these regions, then encode.
    Redact(Vec<Rect>),
    /// An excluded surface is present that we cannot safely redact (unknown
    /// geometry, or an unreadable window while a content rule is active). Drop
    /// the whole frame — fail closed, never leak.
    Drop,
}

/// Browser exe → the trailing form its own native window title takes for a
/// private window, lowercased. Only a browser that writes its private mode
/// into that title can be recognized this way, and a row belongs here only when a real
/// private window of the browser's current stable build was read on Windows 11
/// (2026-09-19) and the exclusion policy excluded it:
///
/// - Edge 153.0.4234.48: `Example Domain - [InPrivate] - Microsoft\u{200b} Edge`.
///   Edge puts a zero-width space inside its own name.
/// - Firefox 156.0: `Example Domain — Mozilla Firefox Private Browsing`.
///
/// Chrome 153.0.8010.53 and Brave 153.1.95.104 have no row: their private
/// windows read exactly like ordinary ones (`Example Domain - Google Chrome`,
/// `Example Domain - Brave`), and so does a Brave Tor window. Chromium writes
/// the private annotation into the accessibility name only, not the caption.
/// A marker for a browser that shows none would read as protection it does not
/// give, so none is kept; the owner-facing copy says these browsers are not recognized.
///
/// The form is anchored to the *end* of the title, where the browser writes it.
/// A page's own title is at the front, so a page that talks about private
/// browsing cannot make an ordinary window match. Add a row only from a
/// measured title, anchored the same way.
fn private_title_suffix(exe_name: &str) -> Option<&'static str> {
    if exe_name.eq_ignore_ascii_case("msedge.exe") {
        Some("[inprivate] - microsoft\u{200b} edge")
    } else if exe_name.eq_ignore_ascii_case("firefox.exe") {
        Some("mozilla firefox private browsing")
    } else {
        None
    }
}

/// Whether a window is a private browser window, by the trailing form its
/// browser's title takes (see [`private_title_suffix`]). A browser with no row
/// is never matched. Public so the running-app picker and tests can reuse the
/// exact production logic.
pub fn is_private_window(exe_name: &str, title: &str) -> bool {
    let Some(suffix) = private_title_suffix(exe_name) else {
        return false;
    };
    let title_bytes = title.as_bytes();
    let suffix_bytes = suffix.as_bytes();
    title_bytes.len() >= suffix_bytes.len()
        && title_bytes[title_bytes.len() - suffix_bytes.len()..].eq_ignore_ascii_case(suffix_bytes)
}

fn exe_excluded(exe_name: &str, excluded: &[String]) -> bool {
    if exe_name.is_empty() {
        return false;
    }
    // Exact, case-insensitive — NOT substring. "slack.exe" must not match
    // "slackbot.exe". This is the anti-fuzzy-match invariant.
    excluded.iter().any(|x| x.eq_ignore_ascii_case(exe_name))
}

fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

fn fold_sigma(s: &str) -> String {
    let lower = s.to_lowercase();
    if lower.contains('ς') {
        lower.replace('ς', "σ")
    } else {
        lower
    }
}

fn title_excluded(title: &str, patterns: &[String]) -> bool {
    if title.is_empty() || patterns.is_empty() {
        return false;
    }
    if title.is_ascii() && patterns.iter().all(|p| p.is_ascii()) {
        return patterns
            .iter()
            .any(|p| contains_ascii_case_insensitive(title, p));
    }
    // A final sigma can change form at a substring boundary.
    let folded_title = fold_sigma(title);
    patterns.iter().any(|p| {
        if p.is_empty() {
            return false;
        }
        if p.bytes().all(|b| b.is_ascii() && !b.is_ascii_uppercase()) {
            folded_title.contains(p.as_str())
        } else {
            folded_title.contains(&fold_sigma(p))
        }
    })
}

/// Match a foreground window against exclusion rules (exe, title substring, and private browsing).
pub fn foreground_excluded(rules: &ExclusionRules, exe_name: &str, title: &str) -> bool {
    exe_excluded(exe_name, &rules.excluded_exes)
        || title_excluded(title, &rules.title_patterns)
        || (rules.exclude_private_browsing && is_private_window(exe_name, title))
}

fn window_excluded(rules: &ExclusionRules, window: &WindowInfo) -> bool {
    foreground_excluded(rules, &window.exe_name, &window.title)
}

/// Decide what to do with a captured frame given the rules and the windows
/// present on the display at frame time. The caller (the WGC source) applies the
/// verdict to the owned frame buffer before emitting it to the encoder.
///
/// Fail-closed order matters: an unreadable-identity real window (while any rule
/// is active) or a known-excluded window with no geometry both short-circuit to
/// [`ExclusionDecision::Drop`] before any redaction is assembled.
pub fn evaluate(rules: &ExclusionRules, windows: &[WindowInfo]) -> ExclusionDecision {
    if !rules.is_active() {
        return ExclusionDecision::Pass;
    }
    let mut rects: Vec<Rect> = Vec::new();
    for window in windows {
        if window.identity_uncertain {
            // A real on-screen surface whose identity the platform tier could not
            // read, while exclusion is active. We cannot prove it is *not* an
            // excluded surface — an excluded app could be running elevated under a
            // name we can't query. Fail closed; the drop is counted into health,
            // so the owner sees it rather than a silent leak. (The enumerator only
            // marks a window uncertain when it is a real, visible, on-monitor
            // surface — cloaked/zero-area windows are filtered out, so a
            // normal desktop produces none of these.)
            return ExclusionDecision::Drop;
        }
        if window_excluded(rules, window) {
            match window.bounds {
                Some(rect) => rects.push(rect),
                // Known-excluded but un-redactable: drop rather than leak.
                None => return ExclusionDecision::Drop,
            }
        }
    }
    if rects.is_empty() {
        ExclusionDecision::Pass
    } else {
        ExclusionDecision::Redact(rects)
    }
}

/// Black out `rects` in a packed 4-byte-per-pixel frame buffer (RGBA8 or BGRA8).
/// Opaque black is `[0, 0, 0, 255]` in both layouts (R=G=B=0; alpha is the 4th
/// byte either way), so the pixel format does not change the bytes written.
/// Rectangles are clamped to the frame; out-of-bounds and zero-area rects are
/// no-ops. A buffer shorter than `width*height*4` is tolerated (per-pixel bounds
/// check) rather than panicking — validate-at-boundary, never crash capture.
pub fn apply_redaction(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    _format: ScreenPixelFormat,
    rects: &[Rect],
) {
    if width == 0 || height == 0 || rects.is_empty() {
        return;
    }
    let stride = width as usize * 4;
    let frame_w = width as i64;
    let frame_h = height as i64;
    for rect in rects {
        let x0 = rect.x.max(0) as usize;
        let y0 = rect.y.max(0) as usize;
        let x1 = (rect.x as i64 + rect.width as i64).clamp(0, frame_w) as usize;
        let y1 = (rect.y as i64 + rect.height as i64).clamp(0, frame_h) as usize;
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        for y in y0..y1 {
            let row = y * stride;
            for x in x0..x1 {
                let i = row + x * 4;
                if i + 4 <= pixels.len() {
                    pixels[i] = 0;
                    pixels[i + 1] = 0;
                    pixels[i + 2] = 0;
                    pixels[i + 3] = 255;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::{normalize_even, ScreenFrame};
    use std::sync::Arc;

    fn win(exe: &str, title: &str, bounds: Option<Rect>) -> WindowInfo {
        WindowInfo {
            exe_name: exe.to_string(),
            title: title.to_string(),
            bounds,
            identity_uncertain: false,
        }
    }

    fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    // ── rules ────────────────────────────────────────────────────────────────

    #[test]
    fn default_excludes_password_managers_and_private_browsing() {
        let r = ExclusionRules::default();
        assert_eq!(r.excluded_exes, PASSWORD_MANAGER_EXES);
        assert!(r.title_patterns.is_empty());
        assert!(r.exclude_private_browsing);
        assert!(r.is_active());
    }

    #[test]
    fn with_password_managers_keeps_the_owners_rules_and_adds_once() {
        let owner = ExclusionRules {
            excluded_exes: vec!["Slack.exe".into(), PASSWORD_MANAGER_EXES[0].into()],
            title_patterns: vec!["bank".into()],
            exclude_private_browsing: false,
        };
        let merged = owner.with_password_managers();
        assert_eq!(
            merged.excluded_exes[..2],
            ["slack.exe", PASSWORD_MANAGER_EXES[0]]
        );
        assert_eq!(merged.excluded_exes.len(), 1 + PASSWORD_MANAGER_EXES.len());
        assert_eq!(merged.title_patterns, ["bank"]);
        assert!(!merged.exclude_private_browsing);
        assert_eq!(merged.with_password_managers(), merged);
    }

    #[test]
    fn empty_rules_are_inactive() {
        let r = ExclusionRules {
            excluded_exes: vec![],
            title_patterns: vec![],
            exclude_private_browsing: false,
        };
        assert!(!r.is_active());
    }

    #[test]
    fn normalized_lowercases_trims_dedupes_drops_empty() {
        let r = ExclusionRules {
            excluded_exes: vec![
                " Slack.exe ".into(),
                "SLACK.EXE".into(),
                "".into(),
                "  ".into(),
            ],
            title_patterns: vec!["Reddit".into(), "reddit".into(), "Facebook".into()],
            exclude_private_browsing: true,
        };
        let n = r.normalized();
        assert_eq!(n.excluded_exes, vec!["slack.exe"]);
        assert_eq!(n.title_patterns, vec!["reddit", "facebook"]);
        assert!(n.exclude_private_browsing);
    }

    // ── exe matching (exact, case-insensitive, never substring) ───────────────

    #[test]
    fn exe_match_is_exact_case_insensitive() {
        let rules = ExclusionRules {
            excluded_exes: vec!["slack.exe".into()],
            title_patterns: vec![],
            exclude_private_browsing: false,
        };
        // exact, any case
        assert_eq!(
            evaluate(
                &rules,
                &[win("SLACK.EXE", "Slack", Some(rect(0, 0, 10, 10)))]
            ),
            ExclusionDecision::Redact(vec![rect(0, 0, 10, 10)])
        );
        // NOT a substring victim — the anti-fuzzy invariant
        assert_eq!(
            evaluate(
                &rules,
                &[win("slackbot.exe", "Bot", Some(rect(0, 0, 10, 10)))]
            ),
            ExclusionDecision::Pass
        );
        // unrelated app passes
        assert_eq!(
            evaluate(&rules, &[win("notepad.exe", "x", Some(rect(0, 0, 10, 10)))]),
            ExclusionDecision::Pass
        );
    }

    // ── title-pattern matching (substring, case-insensitive) ──────────────────

    #[test]
    fn title_pattern_substring_case_insensitive() {
        let rules = ExclusionRules {
            excluded_exes: vec![],
            title_patterns: vec!["reddit".into()],
            exclude_private_browsing: false,
        };
        assert_eq!(
            evaluate(
                &rules,
                &[win(
                    "chrome.exe",
                    "REDDIT - dive in",
                    Some(rect(1, 2, 3, 4))
                )]
            ),
            ExclusionDecision::Redact(vec![rect(1, 2, 3, 4)])
        );
        assert_eq!(
            evaluate(
                &rules,
                &[win("chrome.exe", "news site", Some(rect(0, 0, 1, 1)))]
            ),
            ExclusionDecision::Pass
        );
        // empty title never matches
        assert_eq!(
            evaluate(&rules, &[win("chrome.exe", "", Some(rect(0, 0, 1, 1)))]),
            ExclusionDecision::Pass
        );
    }

    // ── private-browsing detection ────────────────────────────────────────────

    // Edge stable 153.0.4234.48 and Firefox stable 156.0, each read from a real
    // private window on Windows 11 (2026-09-19) navigated to a real page.
    const EDGE_PRIVATE: &str = "Example Domain - [InPrivate] - Microsoft\u{200b} Edge";
    const FIREFOX_PRIVATE: &str = "Example Domain \u{2014} Mozilla Firefox Private Browsing";

    #[test]
    fn private_windows_are_recognized_by_their_measured_titles() {
        assert!(is_private_window("msedge.exe", EDGE_PRIVATE));
        assert!(is_private_window("firefox.exe", FIREFOX_PRIVATE));
        // exe names are matched case-insensitively, like the excluded-app list
        assert!(is_private_window("MSEdge.exe", EDGE_PRIVATE));
    }

    #[test]
    fn ordinary_windows_are_never_taken_for_private_ones_by_a_word_in_the_page_title() {
        // The first two of each are ordinary windows read live; the shape is the
        // browser's own ordinary form (Edge adds the profile name, Firefox the
        // brand after an em dash). Page titles carry the very words the markers
        // use, and one carries the marker's whole form.
        for title in [
            "Private equity - Wikipedia - Profile 1 - Microsoft\u{200b} Edge",
            "Private browsing - Wikipedia - Profile 1 - Microsoft\u{200b} Edge",
            "Incognito mode - Wikipedia - Personal - Microsoft\u{200b} Edge",
            "InPrivate browsing - Microsoft Support - Personal - Microsoft\u{200b} Edge",
            "Using [InPrivate] windows - Personal - Microsoft\u{200b} Edge",
            "Save the [InPrivate] - Microsoft\u{200b} Edge docs - Personal - Microsoft\u{200b} Edge",
        ] {
            assert!(
                !is_private_window("msedge.exe", title),
                "ordinary Edge window taken for private: {title:?}"
            );
        }
        for title in [
            "Private equity - Wikipedia \u{2014} Mozilla Firefox",
            "Private browsing - Wikipedia \u{2014} Mozilla Firefox",
            "Incognito mode - Wikipedia \u{2014} Mozilla Firefox",
            "Private Browsing - Use Firefox without saving history \u{2014} Mozilla Firefox",
            "Mozilla Firefox Private Browsing tips \u{2014} Mozilla Firefox",
            "Mozilla Firefox",
        ] {
            assert!(
                !is_private_window("firefox.exe", title),
                "ordinary Firefox window taken for private: {title:?}"
            );
        }
    }

    #[test]
    fn a_browser_whose_private_window_shows_no_marker_is_not_recognized() {
        // Measured 2026-09-19 on Windows 11: a private window of each of these,
        // navigated to a real page, reads exactly like an ordinary one, so there
        // is no title to match. Chrome 153.0.8010.53 (`--incognito`) and Brave
        // 153.1.95.104 (`--incognito` and `--tor`). Owner copy says so; no marker
        // stands in for one that has not been observed.
        assert!(!is_private_window(
            "chrome.exe",
            "Example Domain - Google Chrome"
        ));
        assert!(!is_private_window("brave.exe", "Example Domain - Brave"));
        // and a Chrome or Brave title that happens to say the words is ordinary
        assert!(!is_private_window(
            "chrome.exe",
            "Incognito mode - Wikipedia - Google Chrome"
        ));
        assert!(!is_private_window("brave.exe", "Private Equity - Brave"));
        // non-browser with a marker word in the title is NOT a private-browser match
        assert!(!is_private_window("notepad.exe", "incognito notes.txt"));
    }

    #[test]
    fn private_rule_excludes_only_when_enabled() {
        let on = ExclusionRules {
            excluded_exes: vec![],
            title_patterns: vec![],
            exclude_private_browsing: true,
        };
        let off = ExclusionRules {
            exclude_private_browsing: false,
            ..on.clone()
        };
        let w = win("msedge.exe", EDGE_PRIVATE, Some(rect(0, 0, 5, 5)));
        assert_eq!(
            evaluate(&on, std::slice::from_ref(&w)),
            ExclusionDecision::Redact(vec![rect(0, 0, 5, 5)])
        );
        assert_eq!(
            evaluate(&off, std::slice::from_ref(&w)),
            ExclusionDecision::Pass
        );
    }

    // ── decision assembly + fail-closed ───────────────────────────────────────

    #[test]
    fn no_rules_passes_without_inspecting_windows() {
        let rules = ExclusionRules {
            excluded_exes: vec![],
            title_patterns: vec![],
            exclude_private_browsing: false,
        };
        assert_eq!(
            evaluate(&rules, &[win("slack.exe", "Incognito", None)]),
            ExclusionDecision::Pass
        );
    }

    #[test]
    fn multiple_excluded_windows_accumulate_rects() {
        let rules = ExclusionRules {
            excluded_exes: vec!["slack.exe".into()],
            title_patterns: vec!["secret".into()],
            exclude_private_browsing: false,
        };
        let decision = evaluate(
            &rules,
            &[
                win("slack.exe", "Slack", Some(rect(0, 0, 10, 10))),
                win("notepad.exe", "ok", Some(rect(20, 20, 5, 5))),
                win("chrome.exe", "my secret doc", Some(rect(40, 40, 8, 8))),
            ],
        );
        assert_eq!(
            decision,
            ExclusionDecision::Redact(vec![rect(0, 0, 10, 10), rect(40, 40, 8, 8)])
        );
    }

    #[test]
    fn excluded_window_without_geometry_drops_whole_frame() {
        let rules = ExclusionRules {
            excluded_exes: vec!["slack.exe".into()],
            title_patterns: vec![],
            exclude_private_browsing: false,
        };
        assert_eq!(
            evaluate(&rules, &[win("slack.exe", "Slack", None)]),
            ExclusionDecision::Drop
        );
    }

    #[test]
    fn identity_uncertain_drops_when_any_rule_active() {
        let mut w = win("", "", Some(rect(0, 0, 10, 10)));
        w.identity_uncertain = true;
        // Every active rule type fails closed on an unreadable real window —
        // including exe-only (an excluded app could run elevated under a name we
        // can't query).
        for rules in [
            ExclusionRules {
                excluded_exes: vec!["slack.exe".into()],
                title_patterns: vec![],
                exclude_private_browsing: false,
            },
            ExclusionRules {
                excluded_exes: vec![],
                title_patterns: vec!["secret".into()],
                exclude_private_browsing: false,
            },
            ExclusionRules {
                excluded_exes: vec![],
                title_patterns: vec![],
                exclude_private_browsing: true,
            },
        ] {
            assert_eq!(
                evaluate(&rules, std::slice::from_ref(&w)),
                ExclusionDecision::Drop,
                "uncertain window must drop under {rules:?}"
            );
        }
    }

    #[test]
    fn identity_uncertain_ignored_when_no_rules_active() {
        // With nothing configured, an uncertain window is irrelevant — we never
        // even enumerate in production, and evaluate passes.
        let mut w = win("", "", Some(rect(0, 0, 10, 10)));
        w.identity_uncertain = true;
        let none = ExclusionRules {
            excluded_exes: vec![],
            title_patterns: vec![],
            exclude_private_browsing: false,
        };
        assert_eq!(evaluate(&none, &[w]), ExclusionDecision::Pass);
    }

    // ── redaction ──────────────────────────────────────────────────────────────

    fn solid(w: usize, h: usize, byte: u8) -> Vec<u8> {
        vec![byte; w * h * 4]
    }

    fn px(buf: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * w + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    fn source_px(x: usize, y: usize) -> [u8; 4] {
        [
            x as u8,
            y as u8,
            (x as u8).wrapping_mul(31).wrapping_add(y as u8),
            255,
        ]
    }

    #[test]
    fn redaction_blacks_out_rect_only() {
        let (w, h) = (8usize, 6usize);
        let mut buf = solid(w, h, 200);
        apply_redaction(
            &mut buf,
            w as u32,
            h as u32,
            ScreenPixelFormat::Rgba8,
            &[rect(2, 1, 3, 2)],
        );
        // inside the rect -> opaque black
        for y in 1..3 {
            for x in 2..5 {
                assert_eq!(
                    px(&buf, w, x, y),
                    [0, 0, 0, 255],
                    "({x},{y}) should be black"
                );
            }
        }
        // outside untouched
        assert_eq!(px(&buf, w, 0, 0), [200, 200, 200, 200]);
        assert_eq!(px(&buf, w, 5, 1), [200, 200, 200, 200]);
        assert_eq!(px(&buf, w, 2, 3), [200, 200, 200, 200]);
    }

    #[test]
    fn redaction_clamps_offscreen_and_negative_rects() {
        let (w, h) = (4usize, 4usize);
        let mut buf = solid(w, h, 100);
        // straddles top-left and extends past bottom-right; clamps to the frame
        apply_redaction(
            &mut buf,
            w as u32,
            h as u32,
            ScreenPixelFormat::Bgra8,
            &[rect(-2, -2, 100, 100)],
        );
        for y in 0..h {
            for x in 0..w {
                assert_eq!(px(&buf, w, x, y), [0, 0, 0, 255]);
            }
        }
    }

    #[test]
    fn redaction_ignores_zero_area_and_fully_offscreen() {
        let (w, h) = (4usize, 4usize);
        let mut buf = solid(w, h, 77);
        apply_redaction(
            &mut buf,
            w as u32,
            h as u32,
            ScreenPixelFormat::Rgba8,
            &[rect(0, 0, 0, 0), rect(10, 10, 5, 5), rect(-50, -50, 10, 10)],
        );
        assert!(buf.iter().all(|&b| b == 77), "no pixel should change");
    }

    #[test]
    fn redaction_tolerates_short_buffer_without_panic() {
        let mut buf = vec![50u8; 4 * 4 * 4 - 10]; // 10 bytes short
        apply_redaction(
            &mut buf,
            4,
            4,
            ScreenPixelFormat::Rgba8,
            &[rect(0, 0, 4, 4)],
        );
        // no panic; the in-bounds prefix is blacked, trailing short row left alone
        assert_eq!(&buf[0..4], &[0, 0, 0, 255]);
    }

    #[test]
    fn redaction_then_crop_keeps_redacted_offsets() {
        // AC3 host-test path (D2 path (a)): redact at full capture dimensions, then crop.
        let (w, h) = (5usize, 3usize);
        let mut data = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                data.extend_from_slice(&source_px(x, y));
            }
        }
        let redacted = rect(1, 0, 2, 2);

        apply_redaction(
            &mut data,
            w as u32,
            h as u32,
            ScreenPixelFormat::Rgba8,
            &[redacted],
        );
        let frame = ScreenFrame {
            seq: 0,
            arrival_100ns: 0,
            width: w as u32,
            height: h as u32,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(data),
        };
        let cropped = normalize_even(&frame);

        assert_eq!((cropped.width, cropped.height), (4, 2));
        for y in 0..cropped.height as usize {
            for x in 0..cropped.width as usize {
                let expected = if (1..3).contains(&x) && y < 2 {
                    [0, 0, 0, 255]
                } else {
                    source_px(x, y)
                };
                assert_eq!(
                    px(&cropped.pixels, cropped.width as usize, x, y),
                    expected,
                    "pixel ({x},{y})"
                );
            }
        }
    }

    // ── serde ──────────────────────────────────────────────────────────────────

    #[test]
    fn rules_round_trip_json() {
        let r = ExclusionRules {
            excluded_exes: vec!["slack.exe".into()],
            title_patterns: vec!["reddit".into()],
            exclude_private_browsing: false,
        };
        let json = serde_json::to_string(&r).unwrap();
        let back: ExclusionRules = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn missing_private_key_defaults_true() {
        // A persisted file written before the field existed (or hand-edited)
        // deserializes private-browsing to the trust-forward default.
        let back: ExclusionRules = serde_json::from_str(r#"{"excluded_exes":[]}"#).unwrap();
        assert!(back.exclude_private_browsing);
        assert!(back.title_patterns.is_empty());
    }

    #[test]
    fn unicode_title_keywords_exclude_foreground_and_pixels() {
        for (pattern, title) in [("école", "École"), ("ΟΣ", "ΟΣΑ"), ("ABC", "abc")] {
            let rules = ExclusionRules {
                title_patterns: vec![pattern.to_string()],
                ..Default::default()
            }
            .normalized();
            assert!(foreground_excluded(&rules, "test.exe", title));
            let bounds = rect(0, 0, 2, 2);
            let window = win("test.exe", title, Some(bounds));
            assert_eq!(
                evaluate(&rules, &[window]),
                ExclusionDecision::Redact(vec![bounds])
            );
        }
    }

    #[test]
    fn is_private_window_zero_alloc_parity_across_unicode_and_short_titles() {
        let ref_private = |exe: &str, title: &str| -> bool {
            let suffix = match exe.to_ascii_lowercase().as_str() {
                "msedge.exe" => "[inprivate] - microsoft\u{200b} edge",
                "firefox.exe" => "mozilla firefox private browsing",
                _ => return false,
            };
            title.to_ascii_lowercase().ends_with(suffix)
        };

        let cases = [
            ("msedge.exe", "Page - [InPrivate] - Microsoft\u{200b} Edge"),
            ("MSEDGE.EXE", "日本語[InPrivate] - MICROSOFT\u{200b} EDGE"),
            ("msedge.exe", "Short"),
            ("msedge.exe", "Normal - Microsoft\u{200b} Edge"),
            ("firefox.exe", "Café — Mozilla Firefox Private Browsing"),
            ("FIREFOX.EXE", "éMOZILLA FIREFOX PRIVATE BROWSING"),
            ("firefox.exe", "Too short"),
            (
                "firefox.exe",
                "Mozilla Firefox Private Browsing — Blog Post",
            ),
            ("chrome.exe", "Page - [InPrivate] - Microsoft\u{200b} Edge"),
            ("brave.exe", "Page — Mozilla Firefox Private Browsing"),
            ("", ""),
        ];
        for (exe, title) in cases {
            assert_eq!(
                is_private_window(exe, title),
                ref_private(exe, title),
                "exe={exe:?} title={title:?}"
            );
        }
    }

    #[test]
    fn title_excluded_fast_paths_match_reference_and_guard_empty_patterns() {
        let ref_excluded = |title: &str, patterns: &[String]| -> bool {
            if title.is_empty() || patterns.is_empty() {
                return false;
            }
            let fold = |s: &str| s.to_lowercase().replace('ς', "σ");
            let t = fold(title);
            patterns
                .iter()
                .any(|p| !p.is_empty() && t.contains(&fold(p)))
        };

        let cases: &[(&str, &[&str])] = &[
            ("Bank Statement", &[""]),
            ("Bank Statement", &["", "bank"]),
            ("Bank Statement", &["", "secret"]),
            ("Short", &["much longer pattern"]),
            ("", &["anything"]),
            ("500K", &["\u{212A}"]),
            ("500\u{212A}", &["k"]),
            ("İstanbul", &["i"]),
            ("Straße", &["SS"]),
            ("Page - Microsoft\u{200b} Edge", &["page"]),
            ("Page - Microsoft\u{200b} Edge", &["PRIVATE"]),
            ("Page — Mozilla Firefox", &["firefox"]),
            ("ΟΣΑ", &["ος"]),
            ("αβς", &["Σ"]),
            ("Ordinary Window", &["banking", "payroll"]),
        ];
        for (title, raw_patterns) in cases {
            let patterns: Vec<String> = raw_patterns.iter().map(|s| (*s).to_owned()).collect();
            assert_eq!(
                title_excluded(title, &patterns),
                ref_excluded(title, &patterns),
                "title={title:?} patterns={patterns:?}"
            );
        }
    }
}
