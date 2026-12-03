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

include!("../i18n/locales.rs");
static LOCALE: OnceLock<String> = OnceLock::new();

pub fn negotiate(preferred: &[String], supported: &[&str]) -> String {
    use fluent_langneg::{negotiate_languages, NegotiationStrategy};
    use unic_langid::LanguageIdentifier;
    let requested: Vec<LanguageIdentifier> = preferred
        .iter()
        .filter_map(|tag| tag.parse().ok())
        .collect();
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
    }
    #[test]
    fn ltr_and_rtl_locales_control_bidi_isolation() {
        for ltr in [
            "en-US", "en-XA", "es-419", "de", "fr", "hi", "it", "my", "te", "te-IN", "th",
            "zh-Hans", "ja", "ar-Latn", "sd-Deva", "sd-DEVA", "ug-Latn", "pa-Guru", "", "bad_tag",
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
}
