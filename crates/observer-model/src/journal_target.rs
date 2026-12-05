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
    Target(&'a str),
    /// The journal path that asks the owner to join the invited space.
    Join(String),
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
}
