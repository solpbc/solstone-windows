// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Desktop notifications for the unpackaged app.
//!
//! Windows shows a toast only for an AppUserModelID it knows. The installer
//! sets the process id at startup; this module registers that id per user
//! under `HKCU\Software\Classes\AppUserModelId`, the documented route for an
//! unpackaged app (no elevation, no extra runtime), with the name and icon the
//! toast header shows, and removes it again on uninstall.
//!
//! Caller-directed: which state changes earn a toast is decided in
//! `observer_model::notice`.

use std::io;
use std::path::Path;

pub use crate::autostart::EnsureOutcome;

#[cfg_attr(not(windows), allow(dead_code))]
const AUMID_PARENT_SUBKEY: &str = r"Software\Classes\AppUserModelId";
#[cfg_attr(not(windows), allow(dead_code))]
const DISPLAY_NAME_VAL: &str = "DisplayName";
#[cfg_attr(not(windows), allow(dead_code))]
const ICON_URI_VAL: &str = "IconUri";
/// Every state toast carries the same tag, so a newer one replaces the older
/// in the notification center rather than piling up.
pub const STATE_TAG: &str = "state";
/// Distinct tag for notice-open recovery toasts (<= 16 chars for WinRT SetTag)
/// so they never overwrite an active `STATE_TAG` problem/recovery toast.
pub const NOTICE_RECOVERY_TAG: &str = "notice-recovery";

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\u{00}'..='\u{08}' | '\u{0B}' | '\u{0C}' | '\u{0E}'..='\u{1F}' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// The toast document: a title line and a body line. Recovery toasts use this
/// document and carry no launch attribute.
pub fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\" lang=\"{}\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml(observer_model::i18n::locale()),
        escape_xml(title),
        escape_xml(body)
    )
}

/// Register `aumid` for this user with `display_name` and the image file at
/// `icon`. Reads first and only writes when missing or stale.
#[cfg(windows)]
pub fn ensure_identity(aumid: &str, display_name: &str, icon: &Path) -> io::Result<EnsureOutcome> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let icon = icon.to_string_lossy().into_owned();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (parent, _) = hkcu.create_subkey(AUMID_PARENT_SUBKEY)?;
    if let Ok(existing) = parent.open_subkey(aumid) {
        let current = |name: &str, want: &str| {
            existing.get_value::<String, _>(name).ok().as_deref() == Some(want)
        };
        if current(DISPLAY_NAME_VAL, display_name) && current(ICON_URI_VAL, &icon) {
            return Ok(EnsureOutcome::AlreadyCurrent);
        }
    }
    let (key, _) = parent.create_subkey(aumid)?;
    key.set_value(DISPLAY_NAME_VAL, &display_name)?;
    key.set_value(ICON_URI_VAL, &icon)?;
    Ok(EnsureOutcome::Registered)
}

/// Remove the registration for `aumid`. Idempotent: `Ok(false)` when absent.
#[cfg(windows)]
pub fn remove_identity(aumid: &str) -> io::Result<bool> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let parent = match hkcu.open_subkey(AUMID_PARENT_SUBKEY) {
        Ok(parent) => parent,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match parent.delete_subkey_all(aumid) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// What `LoadXml`, `SetTag`, and `SetGroup` receive for one journal notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalToast {
    pub xml: String,
    pub tag: String,
    pub group: String,
}

/// Protocol activation lives in the XML. Tag and group are separate properties.
pub fn journal_toast(
    title: &str,
    body: &str,
    tag: &str,
    group: &str,
    launch: &str,
) -> JournalToast {
    JournalToast {
        xml: format!(
            "<toast activationType=\"protocol\" launch=\"{}\"><visual><binding template=\"ToastGeneric\" lang=\"{}\"><text>{}</text><text>{}</text></binding></visual></toast>",
            escape_xml(launch),
            escape_xml(observer_model::i18n::locale()),
            escape_xml(title),
            escape_xml(body)
        ),
        tag: tag.to_owned(),
        group: group.to_owned(),
    }
}

/// Tag and group of one selective removal. Never the recovery tag, and never a group-wide remove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalRemoval {
    pub tag: String,
    pub group: String,
}

pub fn journal_removal(tag: &str, group: &str) -> JournalRemoval {
    JournalRemoval {
        tag: tag.to_owned(),
        group: group.to_owned(),
    }
}

/// Validate a selective journal removal request. Rejects `STATE_TAG`,
/// `NOTICE_RECOVERY_TAG`, and empty tag/group on every platform.
pub fn validate_journal_removal(tag: &str, group: &str) -> Result<JournalRemoval, String> {
    if tag.is_empty() || group.is_empty() {
        return Err("journal removal requires non-empty tag and group".to_owned());
    }
    if tag == STATE_TAG || tag == NOTICE_RECOVERY_TAG {
        return Err("state and recovery toasts are not journal notices".to_owned());
    }
    Ok(journal_removal(tag, group))
}

#[cfg(windows)]
fn show_tagged(aumid: &str, tag: &str, title: &str, body: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    let show = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(toast_xml(title, body)))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        toast.SetTag(&HSTRING::from(tag))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(aumid))?.Show(&toast)
    };
    show().map_err(|error| error.to_string())
}

/// Show a state toast under `aumid`. Blocking; call off the UI thread.
#[cfg(windows)]
pub fn show(aumid: &str, title: &str, body: &str) -> Result<(), String> {
    show_tagged(aumid, STATE_TAG, title, body)
}

/// Show a notice-open recovery toast under `aumid` with its own tag so it never
/// replaces an active `STATE_TAG` toast. Blocking; call off the UI thread.
#[cfg(windows)]
pub fn show_notice_recovery(aumid: &str, title: &str, body: &str) -> Result<(), String> {
    show_tagged(aumid, NOTICE_RECOVERY_TAG, title, body)
}

/// Show one journal notice. The launch attribute is in the XML `LoadXml` receives.
#[cfg(windows)]
pub fn show_journal(
    aumid: &str,
    title: &str,
    body: &str,
    tag: &str,
    group: &str,
    launch: &str,
) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    let parts = journal_toast(title, body, tag, group, launch);
    let show = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(&parts.xml))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        toast.SetTag(&HSTRING::from(&parts.tag))?;
        toast.SetGroup(&HSTRING::from(&parts.group))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(aumid))?.Show(&toast)
    };
    show().map_err(|error| error.to_string())
}

/// Remove one journal notice by its tag and group. Does not remove `STATE_TAG`
/// or `NOTICE_RECOVERY_TAG` and does not remove a whole group.
#[cfg(windows)]
pub fn remove_journal(aumid: &str, tag: &str, group: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::UI::Notifications::ToastNotificationManager;

    let removal = validate_journal_removal(tag, group)?;
    let remove = || -> windows::core::Result<()> {
        ToastNotificationManager::History()?.RemoveGroupedTagWithId(
            &HSTRING::from(&removal.tag),
            &HSTRING::from(&removal.group),
            &HSTRING::from(aumid),
        )
    };
    remove().map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub fn show_journal(
    _aumid: &str,
    _title: &str,
    _body: &str,
    _tag: &str,
    _group: &str,
    _launch: &str,
) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn remove_journal(_aumid: &str, tag: &str, group: &str) -> Result<(), String> {
    let _ = validate_journal_removal(tag, group)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn show_notice_recovery(_aumid: &str, _title: &str, _body: &str) -> Result<(), String> {
    Ok(())
}

// Off-Windows honest no-op stubs so the platform crate compiles on Linux dev hosts.
#[cfg(not(windows))]
pub fn ensure_identity(
    _aumid: &str,
    _display_name: &str,
    _icon: &Path,
) -> io::Result<EnsureOutcome> {
    Ok(EnsureOutcome::AlreadyCurrent)
}

#[cfg(not(windows))]
pub fn remove_identity(_aumid: &str) -> io::Result<bool> {
    Ok(false)
}

#[cfg(not(windows))]
pub fn show(_aumid: &str, _title: &str, _body: &str) -> Result<(), String> {
    Ok(())
}

/// What Windows reports for this app's toasts. A failed query is not a denial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsAlerts {
    Allowed,
    Denied,
    Unknown,
}

#[cfg(windows)]
pub fn os_alerts(aumid: &str) -> OsAlerts {
    use windows::core::HSTRING;
    use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};

    let Ok(notifier) = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(aumid))
    else {
        return OsAlerts::Unknown;
    };
    match notifier.Setting() {
        Ok(NotificationSetting::Enabled) => OsAlerts::Allowed,
        Ok(
            NotificationSetting::DisabledForApplication
            | NotificationSetting::DisabledForUser
            | NotificationSetting::DisabledByGroupPolicy
            | NotificationSetting::DisabledByManifest,
        ) => OsAlerts::Denied,
        _ => OsAlerts::Unknown,
    }
}

#[cfg(not(windows))]
pub fn os_alerts(_aumid: &str) -> OsAlerts {
    OsAlerts::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_text_is_escaped_into_the_document() {
        let xml = toast_xml("a & b", "<c> \"d\" 'e'");
        assert!(xml.contains("<text>a &amp; b</text>"));
        assert!(xml.contains("<text>&lt;c&gt; &quot;d&quot; &apos;e&apos;</text>"));
        assert!(!xml.contains("launch="));
        assert!(!xml.contains("activationType"));
    }

    #[test]
    fn toast_xml_strips_illegal_xml10_control_chars() {
        let xml = toast_xml("hi\u{00}\u{07}\u{0B}there", "ok\t\n\r\u{0C}\u{1F}end");
        assert!(xml.contains("<text>hithere</text>"));
        assert!(xml.contains("<text>ok\t\n\rend</text>"));
    }

    #[test]
    fn journal_toast_sets_protocol_launch_apart_from_the_recovery_tag() {
        let launch = "solstone://notice/v1/0123456789abcdef0123456789abcdef?s=0123456789abcdef";
        let toast = journal_toast(
            "Title",
            "Body",
            "aabbccddeeff0011",
            "1122334455667788",
            launch,
        );
        assert!(toast.xml.contains("activationType=\"protocol\""));
        assert!(toast.xml.contains(&format!("launch=\"{launch}\"")));
        assert!(!toast.xml.contains("client_cert_sha256"));
        assert_eq!(toast.tag, "aabbccddeeff0011");
        assert_eq!(toast.group, "1122334455667788");
        assert_ne!(toast.tag, STATE_TAG);
        let removal = validate_journal_removal(&toast.tag, &toast.group).unwrap();
        assert_eq!(removal.tag, toast.tag);
        assert_eq!(removal.group, toast.group);
        assert_ne!(STATE_TAG, NOTICE_RECOVERY_TAG);
        assert!(STATE_TAG.len() <= 16);
        assert!(NOTICE_RECOVERY_TAG.len() <= 16);
        assert!(validate_journal_removal(STATE_TAG, "group").is_err());
        assert!(validate_journal_removal(NOTICE_RECOVERY_TAG, "group").is_err());
        assert!(validate_journal_removal("", "group").is_err());
        assert!(validate_journal_removal("tag", "").is_err());
        #[cfg(not(windows))]
        {
            assert!(remove_journal("solstone", STATE_TAG, "group").is_err());
            assert!(remove_journal("solstone", NOTICE_RECOVERY_TAG, "group").is_err());
            assert!(remove_journal("solstone", &toast.tag, &toast.group).is_ok());
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn a_missing_os_setting_is_not_a_denial() {
        assert_eq!(os_alerts("solstone"), OsAlerts::Unknown);
    }
}
