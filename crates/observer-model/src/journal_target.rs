// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Opaque journal-link ingress. The journal alone interprets the sealed text.
//!
//! A space invite (`solstone://social/join?space=<ref>`) is held the same way, as
//! the journal path of its join screen. Neither ever enters diagnostics.

use std::fmt::Write as _;

/// The journal's join screen. The space ref follows, percent-encoded.
const JOIN_PATH: &str = "/app/experiences/?join=";
const SPACE_PREFIX: &str = "at:space/";
const SPACE_COLLECTION: &str = "app.solstone.memory.shared";
const SPACE_MAX: usize = 2048;

#[derive(Debug, PartialEq, Eq)]
pub enum Ingress<'a> {
    Other,
    Invalid,
    /// `solstone://journal` (optional trailing `/`): bring the installed app or journal forward.
    Journal,
    Target(&'a str),
    /// The journal path that asks the owner to join the invited space.
    Join(String),
    /// `solstone://tile/<tile id>`: open a tile the owner already added.
    Tile(&'a str),
    /// `solstone://notice/v1/<id>?s=<digest>`.
    Notice(&'a str),
    /// A `solstone://notice/…` URL that is not the v1 shape. Not a setup link.
    RejectedNotice,
}

pub fn valid_target(target: &str) -> bool {
    let (sealed, moment) = match target.split_once('~') {
        Some((sealed, moment)) => (sealed, Some(moment)),
        None => (target, None),
    };
    !sealed.is_empty()
        && sealed.len() <= 512
        && sealed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && moment.is_none_or(|m| m.len() == 6 && m.bytes().all(|b| b.is_ascii_digit()))
}

pub fn classify(url: &str) -> Ingress<'_> {
    if let Some(journal) = classify_journal(url) {
        return journal;
    }
    let Some(scheme) = url.get(..11) else {
        return Ingress::Other;
    };
    if !scheme.eq_ignore_ascii_case("solstone://") {
        return Ingress::Other;
    }
    let rest = &url[11..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    if host.eq_ignore_ascii_case("notice") {
        return if journal_notices::parse_launch(url).is_some() {
            Ingress::Notice(url)
        } else {
            Ingress::RejectedNotice
        };
    }
    if host.eq_ignore_ascii_case("tile") {
        return classify_tile(authority, &rest[authority.len()..]);
    }
    if host.eq_ignore_ascii_case("social")
        || rest
            .get(..6)
            .is_some_and(|s| s.eq_ignore_ascii_case("social"))
    {
        return classify_social(authority, &rest[authority.len()..]);
    }
    if !host.eq_ignore_ascii_case("open")
        && !rest
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case("open"))
    {
        return Ingress::Other;
    }
    match rest
        .get(..4)
        .filter(|s| s.eq_ignore_ascii_case("open"))
        .and_then(|_| {
            let suffix = &rest[4..];
            // Edge inserts a root slash when handing the URL to Windows.
            suffix
                .strip_prefix('#')
                .or_else(|| suffix.strip_prefix("/#"))
        }) {
        Some(target) if valid_target(target) => Ingress::Target(target),
        _ => Ingress::Invalid,
    }
}

/// `solstone://journal` (with optional single trailing `/`) brings the journal forward.
/// Any other input whose trimmed form targets `solstone://` with host `journal` is invalid.
fn classify_journal(url: &str) -> Option<Ingress<'static>> {
    if url.eq_ignore_ascii_case("solstone://journal")
        || url.eq_ignore_ascii_case("solstone://journal/")
    {
        return Some(Ingress::Journal);
    }
    let trimmed = url.trim();
    let prefix = trimmed.get(..11)?;
    if !prefix.eq_ignore_ascii_case("solstone://") {
        return None;
    }
    let rest = &trimmed[11..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    host.eq_ignore_ascii_case("journal")
        .then_some(Ingress::Invalid)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgIngressStep {
    Tile(String),
    Target(String),
    SocialJoin(String),
    JournalRoot,
    InvalidJournalLink,
    SetupLinkCandidate(String),
    SetupHandoff,
    /// Valid notice URL. The bytes of the control verb carry the id and digest.
    Notice(String),
}

/// Pure launch-ingress plan derived from CLI arguments (excluding argv[0]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LaunchIngressPlan {
    pub open_journal_cli: bool,
    pub open_journal_deep_link: bool,
    pub journal_link: bool,
    pub social_join: bool,
    pub web_tile: Option<String>,
    /// Validated notice URL. Does not set `journal_link`.
    pub notice: Option<String>,
    pub reload_setup_handoff: bool,
    pub steps: Vec<ArgIngressStep>,
}

impl LaunchIngressPlan {
    pub fn open_journal(&self) -> bool {
        self.open_journal_cli || self.open_journal_deep_link
    }

    /// A root URI has no stored page, but is still an explicit click.
    pub fn warm_journal_verb(&self) -> &'static [u8] {
        if self.journal_link || self.open_journal_deep_link {
            crate::OPEN_JOURNAL_LINK_VERB
        } else {
            crate::OPEN_JOURNAL_VERB
        }
    }

    /// Whether an unacknowledged warm second-instance handoff should display a
    /// modal failure notice. Interactive deep links do; CLI `--open-journal`
    /// stays non-blocking so headless automation gets a nonzero exit cleanly.
    pub fn show_failure_on_unacknowledged(&self) -> bool {
        self.journal_link || self.social_join || self.open_journal_deep_link
    }
}

pub fn plan_launch_ingress<S: AsRef<str>>(args: &[S]) -> LaunchIngressPlan {
    let mut plan = LaunchIngressPlan::default();
    for raw in args {
        let arg = raw.as_ref();
        if arg == "--open-journal" {
            plan.open_journal_cli = true;
            continue;
        }
        match classify(arg) {
            Ingress::Other => {}
            Ingress::Notice(url) => {
                plan.notice = Some(url.to_owned());
                plan.steps.push(ArgIngressStep::Notice(url.to_owned()));
                continue;
            }
            Ingress::RejectedNotice => {
                continue;
            }
            Ingress::Tile(tile_id) => {
                plan.web_tile = Some(tile_id.to_owned());
                plan.steps.push(ArgIngressStep::Tile(tile_id.to_owned()));
                continue;
            }
            Ingress::Journal => {
                plan.open_journal_deep_link = true;
                plan.journal_link = false;
                plan.social_join = false;
                plan.steps.push(ArgIngressStep::JournalRoot);
                continue;
            }
            Ingress::Target(target) => {
                plan.journal_link = true;
                plan.social_join = false;
                plan.open_journal_deep_link = false;
                plan.steps.push(ArgIngressStep::Target(target.to_owned()));
                continue;
            }
            Ingress::Join(join_path) => {
                if let Some(space_ref) = space_from_join_path(&join_path) {
                    plan.social_join = true;
                    plan.journal_link = false;
                    plan.open_journal_deep_link = false;
                    plan.steps.push(ArgIngressStep::SocialJoin(space_ref));
                } else {
                    plan.journal_link = true;
                    plan.social_join = false;
                    plan.open_journal_deep_link = false;
                    plan.steps.push(ArgIngressStep::InvalidJournalLink);
                }
                continue;
            }
            Ingress::Invalid => {
                plan.journal_link = true;
                plan.social_join = false;
                plan.open_journal_deep_link = false;
                plan.steps.push(ArgIngressStep::InvalidJournalLink);
                continue;
            }
        }
        let trimmed = arg.trim();
        if trimmed
            .get(..11)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("solstone://"))
        {
            plan.steps
                .push(ArgIngressStep::SetupLinkCandidate(trimmed.to_owned()));
        } else if trimmed == crate::SETUP_HANDOFF_ARG {
            plan.reload_setup_handoff = true;
            plan.steps.push(ArgIngressStep::SetupHandoff);
        }
    }
    plan
}

pub fn path(target: &str) -> String {
    format!("/app/open/{target}")
}

/// A held link is an open target or a join path.
pub fn valid_held(held: &str) -> bool {
    valid_target(held) || valid_join_path(held)
}

/// The journal path a held link opens.
pub fn held_path(held: &str) -> String {
    if valid_join_path(held) {
        held.to_owned()
    } else {
        path(held)
    }
}

/// Point a journal window URL at a journal path, keeping any query and fragment.
pub fn set_journal_path(url: &mut url::Url, path: &str) {
    let (before_fragment, fragment) = match path.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (path, None),
    };
    let (path, query) = match before_fragment.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (before_fragment, None),
    };
    url.set_path(path);
    url.set_query(query);
    url.set_fragment(fragment);
}

/// Validate a canonical 1-hop journal destination for the sources and import flows.
///
/// Kept separate from untrusted `solstone://` ingress validators (`classify`, `valid_held`).
pub fn is_valid_sources_or_import_path(path: &str) -> bool {
    if matches!(
        path,
        "/app/sources/" | "/app/sources/#add" | "/app/import/" | "/app/import/?action=drop"
    ) {
        return true;
    }
    if is_valid_journal_folder_detail_path(path) {
        return true;
    }
    if let Some(slug) = path.strip_prefix("/app/sources/") {
        return is_valid_catalog_slug(slug);
    }
    if let Some(slug) = path.strip_prefix("/app/import/#guide/") {
        return is_valid_catalog_slug(slug);
    }
    if let Some(import_id) = path.strip_prefix("/app/import/") {
        return crate::import_id::is_valid_import_id(import_id);
    }
    false
}

const MAX_JOURNAL_FOLDER_DETAIL_PATH_BYTES: usize = 512;
const MAX_JOURNAL_DEVICE_CID_BYTES: usize = 256;

fn is_valid_journal_device_cid(cid: &str) -> bool {
    !cid.is_empty()
        && cid.len() <= MAX_JOURNAL_DEVICE_CID_BYTES
        && !cid.contains("..")
        && cid
            .bytes()
            .all(|b| b > 0x20 && b < 0x7f && !matches!(b, b'#' | b'/' | b'\\'))
}

fn is_rfc3986_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

fn strict_percent_decode_unreserved_query(encoded: &str) -> Option<String> {
    if encoded.is_empty() || encoded.len() > MAX_JOURNAL_FOLDER_DETAIL_PATH_BYTES {
        return None;
    }
    let hex = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut rest = encoded.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        if byte == b'%' {
            let high = hex(*rest.first()?)?;
            let low = hex(*rest.get(1)?)?;
            bytes.push((high << 4) | low);
            rest = &rest[2..];
        } else if is_rfc3986_unreserved(byte) {
            bytes.push(byte);
        } else {
            return None;
        }
    }
    String::from_utf8(bytes).ok()
}

/// Strictly validate a watched-folder detail/history review deep link:
/// `/app/sources/folders/<folder_id>?device_cid=<encoded_cid>[&action=history]`.
///
/// Mirrors `solstone_folder_sync::photo_contract::is_valid_journal_folder_detail_path`
/// without pulling non-pure dependencies into `observer-model`.
#[must_use]
pub fn is_valid_journal_folder_detail_path(path: &str) -> bool {
    if path.len() > MAX_JOURNAL_FOLDER_DETAIL_PATH_BYTES || path.contains('#') {
        return false;
    }
    let Some(rest) = path.strip_prefix("/app/sources/folders/") else {
        return false;
    };
    let Some((folder_id, query)) = rest.split_once('?') else {
        return false;
    };
    if !is_valid_catalog_slug(folder_id) {
        return false;
    }
    let Some(after_key) = query.strip_prefix("device_cid=") else {
        return false;
    };
    let encoded_cid = match after_key.split_once('&') {
        Some((cid_part, tail)) => {
            if tail != "action=history" {
                return false;
            }
            cid_part
        }
        None => after_key,
    };
    strict_percent_decode_unreserved_query(encoded_cid)
        .is_some_and(|decoded| is_valid_journal_device_cid(&decoded))
}

fn is_valid_catalog_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !matches!(bytes[0], b'a'..=b'z' | b'0'..=b'9') {
        return false;
    }
    bytes
        .iter()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}

/// The journal join path for a validated space reference.
pub fn join_path(space: &str) -> String {
    format!("{JOIN_PATH}{}", encode_component(space))
}

/// Extract and validate the canonical space reference from a join path.
pub fn space_from_join_path(path: &str) -> Option<String> {
    let encoded = path.strip_prefix(JOIN_PATH)?;
    let space = percent_decode(encoded)?;
    (valid_space(&space) && encode_component(&space) == encoded).then_some(space)
}

/// `solstone://social/join?space=<space ref>`, with `authority` the URL's whole
/// authority and `after` everything that follows it.
fn classify_social<'a>(authority: &str, after: &str) -> Ingress<'a> {
    if !authority.eq_ignore_ascii_case("social") {
        return Ingress::Invalid;
    }
    after
        .strip_prefix("/join?space=")
        .filter(|value| !value.contains(['&', '#']))
        .and_then(percent_decode)
        .filter(|space| valid_space(space))
        .map_or(Ingress::Invalid, |space| Ingress::Join(join_path(&space)))
}

/// `solstone://tile/<tile id>` and nothing else: no query, no fragment, no
/// further path (one trailing slash, which browsers may add, is allowed). The
/// id is `tl_` and 24 lowercase hex digits.
/// Anything under `tile` that isn't exactly one tile id stays `Other`, what
/// every `solstone://tile/` link was before the app opened tiles: the app
/// comes forward and nothing else happens.
fn classify_tile<'a>(authority: &str, after: &'a str) -> Ingress<'a> {
    if !authority.eq_ignore_ascii_case("tile") {
        return Ingress::Other;
    }
    let id = after.strip_prefix('/');
    match id.map(|id| id.strip_suffix('/').unwrap_or(id)) {
        Some(id) if is_tile_id(id) => Ingress::Tile(id),
        _ => Ingress::Other,
    }
}

/// A tile id: `tl_` and 24 lowercase hex digits.
pub fn is_tile_id(id: &str) -> bool {
    id.len() == 27
        && id.starts_with("tl_")
        && id.as_bytes()[3..]
            .iter()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A journal record path a tile asked the app to open (`host_action`): one
/// `/app/` path of plain path characters, then an optional query and
/// fragment. Never a scheme, `//`, `..`, a backslash or a control character.
pub fn is_valid_tile_record_path(path: &str) -> bool {
    if path.len() > 2048
        || !path.starts_with("/app/")
        || path.contains("//")
        || path.contains("..")
        || path
            .bytes()
            .any(|b| b < 0x20 || b == 0x7f || b == b'\\' || !b.is_ascii())
    {
        return false;
    }
    let before_fragment = path.split('#').next().unwrap_or("");
    let route = before_fragment.split('?').next().unwrap_or("");
    route
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.' | b'~' | b'-'))
}

pub fn valid_join_path(path: &str) -> bool {
    space_from_join_path(path).is_some()
}

/// `at:space/<did>/app.solstone.memory.shared/<record key>`.
pub fn valid_space(space: &str) -> bool {
    let Some(rest) = space
        .strip_prefix(SPACE_PREFIX)
        .filter(|_| space.len() <= SPACE_MAX)
    else {
        return false;
    };
    let mut parts = rest.split('/');
    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(did), Some(SPACE_COLLECTION), Some(key), None) if valid_did(did) && valid_record_key(key)
    )
}

fn valid_did(did: &str) -> bool {
    if let Some(id) = did.strip_prefix("did:plc:") {
        return id.len() == 24 && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7'));
    }
    // A port is written `%3A` inside the host.
    did.strip_prefix("did:web:").is_some_and(|host| {
        !host.is_empty()
            && !host.starts_with("%3A")
            && host.split("%3A").all(|piece| {
                piece
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            })
    })
}

/// atproto record-key syntax: also never `.` or `..`.
fn valid_record_key(key: &str) -> bool {
    (1..=512).contains(&key.len())
        && key != "."
        && key != ".."
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b':' | b'-'))
}

/// Strict percent-decoding to UTF-8. A stray `%` refuses the whole value.
fn percent_decode(value: &str) -> Option<String> {
    if value.len() > 3 * SPACE_MAX {
        return None;
    }
    let hex = |b: &u8| char::from(*b).to_digit(16);
    let mut bytes = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        if byte == b'%' {
            let (high, low) = (hex(rest.first()?)?, hex(rest.get(1)?)?);
            bytes.push((high * 16 + low) as u8);
            rest = &rest[2..];
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// `encodeURIComponent`: everything but `A-Z a-z 0-9 - _ . ! ~ * ' ( )` as `%XX`.
fn encode_component(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingress_preserves_opaque_bytes_and_checks_only_grammar() {
        for target in [
            "a-_Z09".to_string(),
            "A".repeat(512),
            format!("{}~256199", "A".repeat(512)),
        ] {
            let url = format!("solstone://open#{target}");
            assert_eq!(classify(&url), Ingress::Target(target.as_str()));
            assert_eq!(path(&target), format!("/app/open/{target}"));
        }
        assert_eq!(classify("SOLSTONE://OPEN#a"), Ingress::Target("a"));
        assert_eq!(classify("solstone://pair#abc"), Ingress::Other);
    }

    #[test]
    fn browser_root_slash_preserves_the_original_fragment() {
        for target in [
            "Ae-dnDlBpuNhZ_rn9mI0iIC-_riM4eorcuYY".to_string(),
            "Aa-_~090020".to_string(),
            format!("{}~256199", "A".repeat(512)),
        ] {
            let received = format!("solstone://open/#{target}");
            assert_eq!(classify(&received), Ingress::Target(target.as_str()));
            assert_eq!(path(&target), format!("/app/open/{target}"));
        }
        assert_eq!(classify("SOLSTONE://OPEN/#a"), Ingress::Target("a"));
    }

    #[test]
    fn malformed_open_never_enters_pairing() {
        for suffix in [
            "",
            "#",
            "/path#a",
            "//#a",
            "/../#a",
            "/%2F#a",
            "/?x#a",
            "?x#a",
            "@evil#a",
            "#a=",
            "#a%2Db",
            "#a/b",
            "#a?b",
            "#a#b",
            "#a~1234",
            "#a~1234567",
            "#a~12345é",
            "#a~123456~123456",
            "#a ",
            "#é",
        ] {
            assert_eq!(
                classify(&format!("solstone://open{suffix}")),
                Ingress::Invalid
            );
        }
        assert_eq!(
            classify(&format!("solstone://open#{}", "A".repeat(513))),
            Ingress::Invalid
        );
    }

    const PLC: &str = "did:plc:abcdefghijklmnopqrstuvwx";
    const KEY: &str = "3lbtb5mvqxk2c";
    const SHARED: &str = "app.solstone.memory.shared";

    fn space(did: &str, key: &str) -> String {
        format!("at:space/{did}/{SHARED}/{key}")
    }

    fn invite(query: &str) -> String {
        format!("solstone://social/join?{query}")
    }

    fn joins(url: &str) -> Option<String> {
        match classify(url) {
            Ingress::Join(path) => Some(path),
            Ingress::Invalid => None,
            other => panic!("unexpected ingress {other:?}"),
        }
    }

    #[test]
    fn space_invites_open_the_join_screen_with_the_encoded_ref() {
        let plc = space(PLC, KEY);
        let plc_encoded = "at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2F3lbtb5mvqxk2c";
        let web = space("did:web:journal.example.com%3A8443", KEY);
        let web_encoded = "at%3Aspace%2Fdid%3Aweb%3Ajournal.example.com%253A8443%2Fapp.solstone.memory.shared%2F3lbtb5mvqxk2c";
        let every_key_byte_encoded = "at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2FAz09._~%3A-";
        let longest = space(
            &format!(
                "did:web:{}",
                "a".repeat(2048 - space("did:web:", KEY).len())
            ),
            KEY,
        );
        assert_eq!(longest.len(), 2048);
        let all_escaped: String = plc.bytes().map(|b| format!("%{b:02X}")).collect();
        for (url, encoded) in [
            (invite(&format!("space={plc_encoded}")), plc_encoded.to_owned()),
            (invite(&format!("space={web_encoded}")), web_encoded.to_owned()),
            (format!("SOLSTONE://SOCIAL/join?space={plc_encoded}"), plc_encoded.to_owned()),
            (invite(&format!("space={plc}")), plc_encoded.to_owned()),
            (invite(&format!("space={}", web.replace('%', "%25"))), web_encoded.to_owned()),
            (invite(&format!("space={}", plc_encoded.replace("%3A", "%3a").replace("%2F", "%2f"))), plc_encoded.to_owned()),
            (invite(&format!("space={all_escaped}")), plc_encoded.to_owned()),
            (invite(&format!("space={}", space(PLC, "Az09._~:-"))), every_key_byte_encoded.to_owned()),
            (invite(&format!("space={}", space(PLC, "..."))), plc_encoded.replace("3lbtb5mvqxk2c", "...")),
            (invite(&format!("space={}", space(PLC, ".a"))), plc_encoded.replace("3lbtb5mvqxk2c", ".a")),
            (invite(&format!("space={}", space(PLC, &"k".repeat(512)))), format!("at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2F{}", "k".repeat(512))),
            (invite(&format!("space={}", longest.replace(':', "%3A").replace('/', "%2F"))), longest.replace(':', "%3A").replace('/', "%2F")),
        ] {
            let path = joins(&url).expect("valid invite refused");
            assert_eq!(path, format!("/app/experiences/?join={encoded}"));
            assert!(valid_held(&path));
            assert_eq!(held_path(&path), path);
        }
        assert_eq!(held_path("Aa-_~090020"), "/app/open/Aa-_~090020");
    }

    #[test]
    fn malformed_space_invites_request_the_notice() {
        let ok = "at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2F3lbtb5mvqxk2c";
        let overlong = space(
            &format!(
                "did:web:{}",
                "a".repeat(2049 - space("did:web:", KEY).len())
            ),
            KEY,
        );
        assert_eq!(overlong.len(), 2049);
        let mut refused = vec![
            format!("solstone://socials/join?space={ok}"),
            format!("solstone://user@social/join?space={ok}"),
            format!("solstone://social:80/join?space={ok}"),
            format!("solstone://social/joins?space={ok}"),
            format!("solstone://social/Join?space={ok}"),
            format!("solstone://social/join/?space={ok}"),
            format!("solstone://social?space={ok}"),
            format!("solstone://social/?space={ok}"),
            format!("solstone://social/join#{ok}"),
            "solstone://social".to_owned(),
            "solstone://social/join".to_owned(),
            invite(""),
            invite(&format!("ref={ok}")),
            invite("space"),
            invite("space="),
            invite(&format!("Space={ok}")),
            invite(&format!("space={ok}&utm_source=chat")),
            invite(&format!("utm_source=chat&space={ok}")),
            invite(&format!("space={ok}&")),
            invite(&format!("space={ok}&space={ok}")),
            invite(&format!("space={ok}#x")),
            invite(&format!("space={ok}#")),
            invite(&format!("space={ok}+")),
            invite(&format!("space={ok}%00")),
            invite(&format!("space={ok}%0A")),
            invite(&format!("space={ok}\n")),
            invite(&format!("space={ok}%7F")),
            invite(&format!("space={ok}%3")),
            invite(&format!("space={ok}%G1")),
            invite(&format!("space={ok}%+3")),
            invite(&format!("space={ok}%FF")),
            invite(&format!("space={}", ok.replace('%', "%25"))),
            invite(&format!(
                "space=at%3A%2F%2F{}",
                &ok["at%3Aspace%2F".len()..]
            )),
            invite(&format!("space={}", &ok["at%3Aspace%2F".len()..])),
            invite(&format!("space={ok}%2Fmore")),
            invite(&format!("space={}", ok.replace("shared", "experience"))),
        ];
        for did in [
            "did:plc:abcdefghijklmnopqrstuvw",
            "did:plc:abcdefghijklmnopqrstuvwxy",
            "did:plc:ABCDEFGHIJKLMNOPQRSTUVWX",
            "did:plc:abcdefghijklmnopqrstuvw1",
            "did:key:abcdefghijklmnopqrstuvwx",
            "did:web:",
            "did:web:%3A8443",
            "did:web:bad_host.example",
            "did:web:example.com:8443",
        ] {
            refused.push(invite(&format!(
                "space={}",
                space(did, KEY).replace('%', "%25")
            )));
        }
        for key in [
            String::new(),
            ".".into(),
            "..".into(),
            "k".repeat(513),
            "a/b".into(),
            "a b".into(),
            "é".into(),
        ] {
            refused.push(invite(&format!(
                "space={}",
                space(PLC, &key).replace('/', "%2F")
            )));
        }
        refused.push(invite(&format!(
            "space={}",
            overlong.replace(':', "%3A").replace('/', "%2F")
        )));
        for url in &refused {
            assert_eq!(classify(url), Ingress::Invalid);
        }
        for path in [
            "/app/experiences/?join=".to_owned(),
            format!("/app/experiences/?join={}", ok.replace("%2F", "%2f")),
            format!("/app/experiences/?join={ok}&x=1"),
            format!("/app/experiences/?join={ok}#x"),
            format!("/app/experiences?join={ok}"),
            format!("/app/open/?join={ok}"),
        ] {
            assert!(!valid_held(&path));
        }
    }

    #[test]
    fn a_join_path_keeps_its_query_in_the_journal_window() {
        let path = "/app/experiences/?join=at%3Aspace%2Fdid%3Aplc%3Aabcdefghijklmnopqrstuvwx%2Fapp.solstone.memory.shared%2F3l~a%3Ab";
        let mut url = url::Url::parse("http://127.0.0.1:9/app/activities/?facet=x#y").unwrap();
        set_journal_path(&mut url, path);
        assert_eq!(url.as_str(), format!("http://127.0.0.1:9{path}"));
        set_journal_path(&mut url, "/app/open/Aa-_~090020");
        assert_eq!(url.as_str(), "http://127.0.0.1:9/app/open/Aa-_~090020");
    }

    #[test]
    fn space_ref_round_trips_through_join_path() {
        let plc = space(PLC, KEY);
        assert!(valid_space(&plc));
        let path = join_path(&plc);
        assert!(valid_join_path(&path));
        assert_eq!(space_from_join_path(&path).as_deref(), Some(plc.as_str()));

        let web = space("did:web:journal.example.com%3A8443", KEY);
        assert!(valid_space(&web));
        let web_path = join_path(&web);
        assert!(valid_join_path(&web_path));
        assert_eq!(
            space_from_join_path(&web_path).as_deref(),
            Some(web.as_str())
        );

        assert!(!valid_space("not-a-space"));
        assert_eq!(space_from_join_path("/app/open/Aa-_~090020"), None);
    }

    #[test]
    fn malformed_open_authorities_request_the_notice() {
        for url in [
            "solstone://user@open#Aa",
            "solstone://user:password@open#Aa",
            "solstone://open:80#Aa",
            "solstone://open@elsewhere#Aa",
        ] {
            assert_eq!(classify(url), Ingress::Invalid);
        }
    }

    #[test]
    fn set_journal_path_preserves_fragments_and_queries_for_warm_window_navigation() {
        let mut url = url::Url::parse("http://127.0.0.1:9/app/activities/?facet=x#old").unwrap();

        set_journal_path(&mut url, "/app/import/#guide/day_one");
        assert_eq!(url.as_str(), "http://127.0.0.1:9/app/import/#guide/day_one");
        assert_eq!(url.path(), "/app/import/");
        assert_eq!(url.query(), None);
        assert_eq!(url.fragment(), Some("guide/day_one"));

        set_journal_path(&mut url, "/app/sources/#add");
        assert_eq!(url.as_str(), "http://127.0.0.1:9/app/sources/#add");
        assert_eq!(url.path(), "/app/sources/");
        assert_eq!(url.query(), None);
        assert_eq!(url.fragment(), Some("add"));

        set_journal_path(&mut url, "/app/import/?action=drop");
        assert_eq!(url.as_str(), "http://127.0.0.1:9/app/import/?action=drop");
        assert_eq!(url.path(), "/app/import/");
        assert_eq!(url.query(), Some("action=drop"));
        assert_eq!(url.fragment(), None);

        set_journal_path(&mut url, "/app/sources/email");
        assert_eq!(url.as_str(), "http://127.0.0.1:9/app/sources/email");
        assert_eq!(url.query(), None);
        assert_eq!(url.fragment(), None);
    }

    #[test]
    fn validates_canonical_sources_and_import_paths_strictly() {
        for ok in [
            "/app/sources/",
            "/app/sources/#add",
            "/app/sources/email",
            "/app/sources/google-calendar",
            "/app/sources/apple_photos",
            "/app/sources/folders/photos-1?device_cid=sha256%3A0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "/app/sources/folders/photos-1?device_cid=sha256%3A0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef&action=history",
            "/app/import/",
            "/app/import/?action=drop",
            "/app/import/#guide/day_one",
            "/app/import/#guide/old_blogs",
            "/app/import/#guide/apple-notes",
            "/app/import/20261204_120000",
        ] {
            assert!(is_valid_sources_or_import_path(ok), "expected valid: {ok}");
        }

        let too_long = format!("/app/sources/{}", "a".repeat(65));
        let max_len = format!("/app/sources/{}", "a".repeat(64));
        assert!(is_valid_sources_or_import_path(&max_len));

        for bad in [
            "",
            "/",
            "/app/settings/",
            "//evil.example/app/sources/",
            "http://127.0.0.1:9/app/sources/",
            "/app/sources/../settings",
            "/app/sources/-bad",
            "/app/sources/_bad",
            "/app/sources/Email",
            "/app/sources/email/",
            "/app/sources/email?x=1",
            "/app/sources/email#x",
            "/app/sources/?add=calendar",
            "/app/sources/#other",
            "/app/sources/folders/photos-1",
            "/app/sources/folders/photos-1?device_cid=",
            "/app/sources/folders/photos-1?device_cid=sha256:rawcolon",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=other",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=history&x=1",
            "/app/sources/folders/photos-1?device_cid=dev-1#frag",
            "/app/sources/folders/photos-1?device_cid=..%2Fbad",
            "/app/sources/folders/photos-1?device_cid=dev%201",
            "/app/sources/folders/photos-1?device_cid=%ZZ",
            "/app/sources/folders/../x?device_cid=dev-1",
            "/app/import/#guide/",
            "/app/import/#guide/-bad",
            "/app/import/#guide/day_one/extra",
            "/app/import/#guide/day%20one",
            "/app/import/?action=other",
            "/app/import/?action=drop#frag",
            "/app/import/20261204_120000#frag",
            "/app/import/20261204_120000?x=1",
            "/app/import/not-an-id",
            "/app/import/٢٠٢٦١٢٠٤_١٢٠٠٠٠",
            &too_long,
        ] {
            assert!(
                !is_valid_sources_or_import_path(bad),
                "expected rejected: {bad}"
            );
        }
    }

    #[test]
    fn a_tile_link_is_exactly_one_tile_id_with_no_query_or_fragment() {
        let id = "tl_0123456789abcdef01234567";
        assert_eq!(
            classify(&format!("solstone://tile/{id}")),
            Ingress::Tile(id)
        );
        assert_eq!(
            classify(&format!("SOLSTONE://TILE/{id}")),
            Ingress::Tile(id)
        );
        // A browser may hand the link over with one trailing slash.
        assert_eq!(
            classify(&format!("solstone://tile/{id}/")),
            Ingress::Tile(id)
        );
        for bad in [
            "solstone://tile/",
            "solstone://tile",
            "solstone://tile/tl_0123456789ABCDEF01234567",
            "solstone://tile/tl_0123456789abcdef0123456",
            "solstone://tile/tl_0123456789abcdef012345678",
            "solstone://tile/tx_0123456789abcdef01234567",
            "solstone://tile/tl_0123456789abcdef01234567//",
            "solstone://tile//tl_0123456789abcdef01234567",
            "solstone://tile/tl_0123456789abcdef01234567?x=1",
            "solstone://tile/tl_0123456789abcdef01234567#x",
            "solstone://tile/tl_0123456789abcdef01234567/package",
            "solstone://tile/../tl_0123456789abcdef01234567",
            "solstone://tile#tl_0123456789abcdef01234567",
            "solstone://user@tile/tl_0123456789abcdef01234567",
            "solstone://tile:80/tl_0123456789abcdef01234567",
            "solstone://tile/tl_0123456789abcdef0123456%37",
            "solstone://tile/%74l_0123456789abcdef01234567",
        ] {
            assert_eq!(classify(bad), Ingress::Other, "{bad}");
        }
        assert!(is_tile_id(id));
        assert!(!is_tile_id("tl_0123456789abcdef0123456g"));
    }

    #[test]
    fn a_tile_record_path_is_one_app_path_with_an_optional_query_and_fragment() {
        for good in [
            "/app/transcripts/20261206?stream=_default#120000_60",
            "/app/",
            "/app/people/p_1",
            "/app/days/20261206#top",
            "/app/x?a=b&c=d",
            "/app/activities/20261206?facet=work#facet/id",
            "/app/entities/#id",
        ] {
            assert!(is_valid_tile_record_path(good), "{good}");
        }
        for bad in [
            "",
            "/",
            "/apps/x",
            "app/x",
            "//evil.example/app/",
            "/app//x",
            "/app/../settings",
            "/app/x/..",
            "/app\\x",
            "/app/x\\y",
            "/app/x\ny",
            "/app/x\u{7f}",
            "/app/x y",
            "/app/x\u{e9}",
            "https://evil.example/app/",
            "/app/x%2F..",
            "/app/x?q=a//b",
        ] {
            assert!(!is_valid_tile_record_path(bad), "{bad:?}");
        }
    }

    #[test]
    fn journal_root_deep_link_grammar_is_strict_ascii() {
        for valid in [
            "solstone://journal",
            "solstone://journal/",
            "SOLSTONE://JOURNAL",
            "SolStone://Journal/",
        ] {
            assert_eq!(classify(valid), Ingress::Journal, "{valid}");
        }
        for invalid in [
            "solstone://journal/open",
            "solstone://journal/agents",
            "solstone://journal//",
            "solstone://journal?x=1",
            "solstone://journal?",
            "solstone://journal#frag",
            "solstone://journal#",
            "solstone://user@journal",
            "solstone://user:pass@journal",
            "solstone://pair@journal",
            "solstone://journal:443",
            " solstone://journal",
            "solstone://journal ",
            "solstone://journal\n",
            "\u{00A0}solstone://journal",
        ] {
            assert_eq!(classify(invalid), Ingress::Invalid, "{invalid}");
        }
        for other in [
            "solstone://journals",
            "solstone://pair#abc",
            "https://go.solstone.app/journal#a",
            "ſolstone://journal",
            "solſtone://journal",
        ] {
            assert_eq!(classify(other), Ingress::Other, "{other}");
        }
    }

    #[test]
    fn launch_ingress_planner_separates_deep_link_from_cli_open_journal_and_pairing() {
        // Interactive solstone://journal deep link: opens journal, shows failure on nack, never emits setup candidate.
        let deep = plan_launch_ingress(&["solstone://journal"]);
        assert!(deep.open_journal());
        assert!(deep.open_journal_deep_link);
        assert!(!deep.open_journal_cli);
        assert!(!deep.journal_link);
        assert!(!deep.social_join);
        assert!(!deep.reload_setup_handoff);
        assert!(deep.show_failure_on_unacknowledged());
        assert_eq!(deep.steps, vec![ArgIngressStep::JournalRoot]);

        // Trailing slash variant plans identically.
        let deep_slash = plan_launch_ingress(&["SOLSTONE://JOURNAL/"]);
        assert_eq!(deep_slash, deep);

        // CLI --open-journal opens journal but stays non-blocking (no modal failure on nack).
        let cli = plan_launch_ingress(&["--open-journal"]);
        assert!(cli.open_journal());
        assert!(cli.open_journal_cli);
        assert!(!cli.open_journal_deep_link);
        assert!(!cli.show_failure_on_unacknowledged());
        assert!(cli.steps.is_empty());

        // Malformed solstone://journal/... sets invalid journal link notice and never opens journal or pairing.
        let bad = plan_launch_ingress(&["solstone://journal/open"]);
        assert!(!bad.open_journal());
        assert!(bad.journal_link);
        assert!(bad.show_failure_on_unacknowledged());
        assert_eq!(bad.steps, vec![ArgIngressStep::InvalidJournalLink]);

        let id = "0123456789abcdef0123456789abcdef";
        let digest = "0123456789abcdef";
        let notice_url = format!("solstone://notice/v1/{id}?s={digest}");
        let notice = plan_launch_ingress(&[notice_url.as_str()]);
        assert!(!notice.journal_link);
        assert!(!notice.social_join);
        assert!(!notice.open_journal_deep_link);
        assert_eq!(notice.notice.as_deref(), Some(notice_url.as_str()));
        assert_eq!(
            notice.steps,
            vec![ArgIngressStep::Notice(notice_url.clone())]
        );
        let rejected = plan_launch_ingress(&["solstone://notice/nope"]);
        assert!(rejected.steps.is_empty());
        assert!(rejected.notice.is_none());
        assert!(!rejected.journal_link);

        // Pairing link still emits SetupLinkCandidate.
        let pair = plan_launch_ingress(&["solstone://pair#payload"]);
        assert!(!pair.open_journal());
        assert!(!pair.journal_link);
        assert_eq!(
            pair.steps,
            vec![ArgIngressStep::SetupLinkCandidate(
                "solstone://pair#payload".into()
            )]
        );
    }
}
