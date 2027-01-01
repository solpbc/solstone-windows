// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Device-side presentation. The OS seam supplies preferences; this pure module
//! negotiates only the locales admitted to the generated production bundle.

#[allow(dead_code, clippy::all)]
#[rustfmt::skip]
mod generated {
    include!("../i18n/generated/rust/windows/api.rs");
}
pub use generated::Value;
use std::sync::OnceLock;

/// Canonical catalog keys for the native Windows `how glow works` first-use guide.
/// Shared with the app crate so every key is checked against the compiled bundle.
pub mod glow_guide_keys {
    pub const TITLE: &str = "windows.glow.guide.desktop.title";
    pub const BODY: &str = "windows.glow.guide.desktop.body";
    pub const BODY_MIC_DENIED: &str = "windows.glow.guide.desktop.body.micdenied";
    pub const CTA: &str = "windows.glow.guide.desktop.cta";
    pub const PAUSE_A11Y: &str = "windows.glow.guide.motion.pause.a11y";
    pub const PLAY_A11Y: &str = "windows.glow.guide.motion.play.a11y";
    pub const TILE_OPEN_TITLE: &str = "windows.glow.guide.tile.open.title";
    pub const TILE_OPEN_CAPTION: &str = "windows.glow.guide.tile.open.caption.windows";
    pub const TILE_TYPE_TITLE: &str = "windows.glow.guide.tile.type.title";
    pub const TILE_TYPE_CAPTION: &str = "windows.glow.guide.tile.type.caption.desktop";
    pub const TILE_VOICE_TITLE: &str = "windows.glow.guide.tile.voice.title";
    pub const TILE_VOICE_CAPTION: &str = "windows.glow.guide.tile.voice.caption.winlinux";
    pub const TILE_FINISH_TITLE: &str = "windows.glow.guide.tile.finish.title";
    pub const TILE_FINISH_CAPTION: &str = "windows.glow.guide.tile.finish.caption.winlinux";
    pub const FOOTER_SHORTCUTS: &str = "windows.glow.guide.footer.shortcuts.desktop";
    pub const FOOTER: &str = "windows.glow.guide.footer.desktop";

    pub const ALL: &[&str] = &[
        TITLE,
        BODY,
        BODY_MIC_DENIED,
        CTA,
        PAUSE_A11Y,
        PLAY_A11Y,
        TILE_OPEN_TITLE,
        TILE_OPEN_CAPTION,
        TILE_TYPE_TITLE,
        TILE_TYPE_CAPTION,
        TILE_VOICE_TITLE,
        TILE_VOICE_CAPTION,
        TILE_FINISH_TITLE,
        TILE_FINISH_CAPTION,
        FOOTER_SHORTCUTS,
        FOOTER,
    ];
}

include!("../i18n/locales.rs");
static LOCALE: OnceLock<String> = OnceLock::new();

fn filter_bare_zh_after_non_hans(
    requested: &[unic_langid::LanguageIdentifier],
) -> Vec<unic_langid::LanguageIdentifier> {
    let mut block_bare_zh = false;
    let mut filtered = Vec::with_capacity(requested.len());
    for id in requested {
        if id.language.as_str() == "zh" {
            let is_bare = id.script.is_none() && id.region.is_none();
            if is_bare && block_bare_zh {
                continue;
            }
            let mut maximized = id.clone();
            maximized.maximize();
            if maximized.script.is_some_and(|s| s.as_str() != "Hans") {
                block_bare_zh = true;
            }
        }
        filtered.push(id.clone());
    }
    filtered
}

pub fn negotiate(preferred: &[String], supported: &[&str]) -> String {
    use fluent_langneg::{negotiate_languages, NegotiationStrategy};
    use unic_langid::LanguageIdentifier;
    let parsed: Vec<LanguageIdentifier> = preferred
        .iter()
        .filter_map(|tag| tag.parse().ok())
        .map(|mut tag: LanguageIdentifier| {
            // Indonesian is `in` in older Java, Android and system settings.
            if tag.language.as_str() == "in" {
                tag.language = "id".parse().expect("Indonesian language");
            }
            tag
        })
        .collect();
    let requested = filter_bare_zh_after_non_hans(&parsed);
    let available: Vec<LanguageIdentifier> = supported
        .iter()
        .filter_map(|tag| tag.parse().ok())
        .collect();
    let fallback: LanguageIdentifier = "en-US".parse().expect("source locale");
    negotiate_languages(
        &requested,
        &available,
        Some(&fallback),
        NegotiationStrategy::Lookup,
    )
    .first()
    .map_or_else(|| fallback.to_string(), |tag| tag.to_string())
}

pub fn initialize(preferred: &[String]) {
    let _ = LOCALE.set(negotiate(preferred, SUPPORTED_LOCALES));
}

pub fn locale() -> &'static str {
    LOCALE.get().map_or("en-US", String::as_str)
}

fn is_rtl_locale(tag: &str) -> bool {
    let Ok(id) = tag.parse::<unic_langid::LanguageIdentifier>() else {
        return false;
    };
    if let Some(script) = id.script {
        return matches!(
            script.as_str(),
            "Arab" | "Hebr" | "Syrc" | "Thaa" | "Nkoo" | "Adlm" | "Rohg" | "Mand" | "Samr"
        );
    }
    matches!(
        id.language.as_str(),
        "ar" | "ckb" | "dv" | "fa" | "he" | "iw" | "ji" | "ps" | "sd" | "ug" | "ur" | "yi"
    )
}

pub fn message(id: &str, args: &[(&str, Value<'_>)]) -> String {
    render_for_locale(locale(), id, args)
}

fn render_for_locale(tag: &str, id: &str, args: &[(&str, Value<'_>)]) -> String {
    generated::render_dotted_with_options(tag, id, args, is_rtl_locale(tag))
        .unwrap_or_else(|error| panic!("invalid compiled message {id}: {error:?}"))
}

#[cfg(test)]
mod tests {
    use super::{generated, is_rtl_locale, negotiate, render_for_locale, Value};
    fn preferences(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_string()).collect()
    }
    #[test]
    fn today_every_preference_falls_back_to_source() {
        for requested in [
            vec![],
            preferences(&["es-MX", "fr-FR"]),
            preferences(&["en-GB"]),
            preferences(&["bad_tag"]),
        ] {
            assert_eq!(negotiate(&requested, &["en-US"]), "en-US");
        }
    }
    #[test]
    fn supported_preferences_are_considered_in_owner_order() {
        let available = &["en-US", "es-419", "fr", "zh-Hans", "zh-Hant"];
        assert_eq!(
            negotiate(&preferences(&["de-DE", "fr-FR", "es-419"]), available),
            "fr"
        );
        assert_eq!(
            negotiate(&preferences(&["es-MX", "fr"]), available),
            "es-419"
        );
        assert_eq!(
            negotiate(&preferences(&["zh-TW", "zh-CN"]), available),
            "zh-Hant"
        );
        assert_eq!(negotiate(&preferences(&["EN-us"]), available), "en-US");
        let ten = &[
            "en-US", "es-419", "de", "it", "te", "th", "hi", "my", "zh-Hans", "fr",
        ];
        for (input, expected) in [
            (&["zh-TW", "zh", "en-US"][..], "en-US"),
            (&["zh-HK", "zh-TW", "zh", "en-US"][..], "en-US"),
            (&["zh-MO", "zh"][..], "en-US"),
            (&["zh-Hant", "zh", "de"][..], "de"),
            (&["zh-Hant-CN", "zh", "fr"][..], "fr"),
            (&["zh-Latn", "zh", "it"][..], "it"),
            (&["zh-TW", "zh-CN"][..], "zh-Hans"),
            (&["zh-CN", "zh", "en-US"][..], "zh-Hans"),
            (&["zh-Hans-TW", "zh", "en-US"][..], "zh-Hans"),
            (&["zh", "en-US"][..], "zh-Hans"),
        ] {
            assert_eq!(negotiate(&preferences(input), ten), expected, "{input:?}");
        }
        assert_eq!(
            negotiate(&preferences(&["zh-TW", "zh", "en-US"]), available),
            "zh-Hant"
        );
    }
    #[test]
    fn any_portuguese_preference_reads_brazilian() {
        for input in [
            &["pt-BR"][..],
            &["pt"][..],
            &["pt-PT"][..],
            &["pt-AO"][..],
            &["pt-PT", "en-US"][..],
        ] {
            assert_eq!(
                negotiate(&preferences(input), super::SUPPORTED_LOCALES),
                "pt-BR",
                "{input:?}"
            );
        }
        assert_eq!(
            negotiate(&preferences(&["de-DE", "pt-PT"]), super::SUPPORTED_LOCALES),
            "de"
        );
    }
    #[test]
    fn indonesian_and_its_old_code_read_indonesian_and_malay_does_not() {
        for (input, expected) in [
            (&["id"][..], "id"),
            (&["id-ID", "en-US"][..], "id"),
            (&["in-ID"][..], "id"),
            (&["ms-MY", "id-ID"][..], "id"),
            (&["ms-MY"][..], "en-US"),
        ] {
            assert_eq!(
                negotiate(&preferences(input), super::SUPPORTED_LOCALES),
                expected,
                "{input:?}"
            );
        }
    }
    #[test]
    fn japanese_and_korean_negotiate_to_packaged_locales() {
        for (input, expected) in [
            (&["ja"][..], "ja"),
            (&["ja-JP", "en-US"][..], "ja"),
            (&["ko"][..], "ko"),
            (&["ko-KR", "en-US"][..], "ko"),
            (&["tr-TR", "ja-JP"][..], "ja"),
            (&["tr-TR", "ko-KR"][..], "ko"),
            (&["tr-TR"][..], "en-US"),
        ] {
            assert_eq!(
                negotiate(&preferences(input), super::SUPPORTED_LOCALES),
                expected,
                "{input:?}"
            );
        }
    }
    #[test]
    fn marathi_negotiates_to_its_packaged_locale() {
        for (input, expected) in [
            (&["mr"][..], "mr"),
            (&["mr-IN", "en-US"][..], "mr"),
            (&["mr-Deva-IN"][..], "mr"),
            (&["tr-TR", "mr-IN"][..], "mr"),
            (&["hi-IN", "mr-IN"][..], "hi"),
        ] {
            assert_eq!(
                negotiate(&preferences(input), super::SUPPORTED_LOCALES),
                expected,
                "{input:?}"
            );
        }
    }
    #[test]
    fn vietnamese_negotiates_to_its_packaged_locale() {
        for (input, expected) in [
            (&["vi"][..], "vi"),
            (&["vi-VN", "en-US"][..], "vi"),
            (&["vi-Latn-VN"][..], "vi"),
            (&["tr-TR", "vi-VN"][..], "vi"),
            (&["fr-FR", "vi-VN"][..], "fr"),
        ] {
            assert_eq!(
                negotiate(&preferences(input), super::SUPPORTED_LOCALES),
                expected,
                "{input:?}"
            );
        }
    }
    #[test]
    fn ltr_and_rtl_locales_control_bidi_isolation() {
        for ltr in [
            "en-US", "en-XA", "es-419", "de", "fr", "hi", "id", "it", "ja", "ko", "mr", "my",
            "pt-BR", "te", "te-IN", "th", "zh-Hans", "ar-Latn", "sd-Deva", "sd-DEVA", "ug-Latn",
            "pa-Guru", "vi", "", "bad_tag",
        ] {
            assert!(!is_rtl_locale(ltr), "expected LTR for {ltr:?}");
        }
        for rtl in [
            "ar", "ar-SA", "ar_EG", "ckb", "dv", "fa", "he", "HE-il", "iw", "ji", "ps", "sd", "ug",
            "ur", "yi", "pa-Arab", "pa-arab", "pa-ARAB", "ms-Arab", "und-Arab", "en-Hebr",
            "en-hebr", "und-Syrc", "und-Thaa", "und-Nkoo", "und-Adlm", "und-Rohg", "und-Mand",
            "und-Samr",
        ] {
            assert!(is_rtl_locale(rtl), "expected RTL for {rtl:?}");
        }
    }
    #[test]
    fn compiled_bundle_isolating_matches_locale_direction() {
        const ID: &str = "windows.tray.theneedspermissioninwindowssettings";
        let args = &[("value", Value::String("audio"))];
        let expected_plain = generated::render_dotted_with_options("en-US", ID, args, false)
            .expect("plain en-US render");
        let rendered = render_for_locale("en-US", ID, args);
        assert_eq!(rendered, expected_plain);
        assert!(!rendered.contains('\u{2068}') && !rendered.contains('\u{2069}'));

        for ltr in ["te", "es-419", "en-XA", "sd-Deva"] {
            let out = generated::render_dotted_with_options("en-US", ID, args, is_rtl_locale(ltr))
                .expect("LTR render");
            assert!(
                !out.contains('\u{2068}') && !out.contains('\u{2069}'),
                "LTR locale {ltr:?} emitted bidi isolate marks: {out:?}"
            );
        }
        for rtl in ["ar", "HE-il", "pa-Arab"] {
            let out = generated::render_dotted_with_options("en-US", ID, args, is_rtl_locale(rtl))
                .expect("RTL render");
            assert!(
                out.contains('\u{2068}') && out.contains('\u{2069}'),
                "RTL locale {rtl:?} omitted bidi isolate marks: {out:?}"
            );
        }
    }
    #[test]
    fn glow_guide_keys_resolve_and_retired_steps_are_absent() {
        for &id in super::glow_guide_keys::ALL {
            let rendered = render_for_locale("en-US", id, &[]);
            assert!(!rendered.trim().is_empty(), "empty message for {id}");
        }
        for retired in [
            "windows.glow.guide.desktop.step1",
            "windows.glow.guide.desktop.step2.focusends",
        ] {
            assert!(
                generated::render_dotted_with_options("en-US", retired, &[], false).is_err(),
                "retired key {retired} still resolved"
            );
        }
    }
}
