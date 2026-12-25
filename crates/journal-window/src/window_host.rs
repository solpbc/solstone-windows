// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What the journal's page and the window around it say to each other: how
//! much room the window's buttons take, which view a number key asks for, and
//! when the page had no use for Escape.

use serde_json::{json, Map, Value};
use std::sync::LazyLock;

pub const CONTRACT: &str =
    include_str!("../../../contracts/journal-web-host/window-host-contract.json");
static WORDS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(CONTRACT).expect("window contract"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// The side menu is drawn. The page can take a number from here on.
    Menu,
    Escape,
}

/// `None` when `kind` is not one of these messages.
pub fn parse(kind: &str, message: &Map<String, Value>) -> Option<Message> {
    if kind == WORDS["escape"] {
        Some(Message::Escape)
    } else if kind == WORDS["menu"] {
        let items = message.get("items")?.as_array()?;
        let named = |item: &Value| item["id"].is_string() && item["label"].is_string();
        (items.len() as u64 <= WORDS["menuMax"].as_u64()? && items.iter().all(named))
            .then_some(Message::Menu)
    } else {
        None
    }
}

/// The strip has buttons at its end only, and they reach to its lower edge.
pub fn room(strip: f64) -> Value {
    json!({"version": WORDS["messageVersion"], "strip": strip, "start": 0, "end": strip})
}

/// Hand the page a new state or a number. Also runs at the start of every
/// document, after the adapter that defines the function.
pub fn script(detail: &Value) -> String {
    format!("if(window===window.top)window.__solstoneWindow?.({detail});")
}

/// Asks an older page, which starts below the strip, for the color it has for
/// this hour.
pub const GROUND: &str =
    "getComputedStyle(document.getElementById('sunarc')||document.body).backgroundColor";

/// `None` for anything but one solid color.
pub fn ground(answer: &str) -> Option<(u8, u8, u8)> {
    let color: String = serde_json::from_str(answer).ok()?;
    let mut parts = color
        .strip_prefix("rgb(")?
        .strip_suffix(')')?
        .split(',')
        .map(|part| part.trim().parse().ok());
    let ground = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(ground)
}

/// Whether a document says it draws under the strip. `None` when the answer
/// carries no type, as a revalidated one doesn't: the kept copy's stands.
fn knows_the_strip(content_type: Option<&str>) -> Option<bool> {
    let parameter = format!(
        "{}={}",
        WORDS["shellParameter"].as_str()?,
        WORDS["shellParameterValue"].as_str()?
    );
    Some(
        content_type?
            .split(';')
            .any(|part| part.trim().eq_ignore_ascii_case(&parameter)),
    )
}

/// What the window knows about the page in it, and the number the owner
/// pressed, held until the page can take it.
#[derive(Debug, Default)]
pub struct Page {
    takes: bool,
    /// What the journal's own documents last said about the strip.
    knows: bool,
    older: bool,
    asked: Option<u8>,
}

impl Page {
    /// Another window. A number pressed on Home may be waiting for it.
    pub fn renew(&mut self) {
        *self = Self {
            asked: self.asked,
            ..Self::default()
        };
    }

    /// Another document starts, or this one's process ended. Nothing there
    /// has drawn a menu.
    pub fn navigation(&mut self) {
        self.takes = false;
    }

    /// Whether the document that comes with this answer draws under the strip.
    /// `None` for a step on the way to one. A status of 0 is no answer at all.
    pub fn document(
        &mut self,
        path: &str,
        status: i32,
        content_type: Option<&str>,
    ) -> Option<bool> {
        if (300..400).contains(&status) && status != 304 {
            return None;
        }
        // The app's own pages and its "can't reach the journal" say nothing
        // about the journal, so what it said before still stands.
        let own = path.starts_with("/_solstone/") || path.starts_with("/_bridge");
        let page = content_type.is_none_or(|value| {
            value
                .split(';')
                .next()
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/html"))
        });
        if own || status == 0 || !page {
            return Some(false);
        }
        if let Some(knows) = knows_the_strip(content_type) {
            self.journal(knows);
        }
        Some(self.knows)
    }

    /// Whether the journal's own document knows the window. One that doesn't
    /// has no menu to number, so a held number ends there.
    fn journal(&mut self, knows: bool) {
        self.knows = knows;
        self.older = !knows;
        if self.older {
            self.asked = None;
        }
    }

    pub fn put_away(&mut self) {
        self.asked = None;
    }

    pub fn menu(&mut self) -> Option<Value> {
        self.takes = true;
        self.journal(true);
        self.take()
    }

    /// `false` when this journal has no numbers to press.
    pub fn ask(&mut self, view: u8) -> bool {
        if !self.older {
            self.asked = Some(view);
        }
        !self.older
    }

    pub fn take(&mut self) -> Option<Value> {
        if !self.takes {
            return None;
        }
        self.asked
            .take()
            .map(|view| json!({"version": WORDS["messageVersion"], "open": view}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_solid_color_of_the_page_reaches_the_strip() {
        assert_eq!(ground("\"rgb(174, 163, 147)\""), Some((0xAE, 0xA3, 0x93)));
        for other in [
            "null",
            "",
            "\"rgba(0, 0, 0, 0)\"",
            "\"rgb(1, 2)\"",
            "\"rgb(1, 2, 3, 4)\"",
            "\"rgb(1, 2, 256)\"",
            "\"transparent\"",
        ] {
            assert_eq!(ground(other), None, "{other}");
        }
    }

    #[test]
    fn a_number_waits_for_the_page_and_only_the_last_one_counts() {
        let mut page = Page::default();
        page.ask(3);
        page.ask(5);
        assert_eq!(page.take(), None);
        assert_eq!(page.menu(), Some(json!({"version": 1, "open": 5})));
        assert_eq!(page.menu(), None);
        page.ask(2);
        assert_eq!(page.take(), Some(json!({"version": 1, "open": 2})));
        page.navigation();
        page.ask(4);
        assert_eq!(page.take(), None);
        page.put_away();
        assert_eq!(page.menu(), None);
    }

    #[test]
    fn an_older_journal_never_gets_a_number_later() {
        let mut page = Page::default();
        page.ask(3);
        page.journal(false);
        page.ask(4);
        page.navigation();
        assert!(!page.ask(5));
        assert_eq!(page.menu(), None);
        // It was updated since.
        page.journal(true);
        assert!(page.ask(6));
        assert_eq!(page.menu(), Some(json!({"version": 1, "open": 6})));
    }

    const OLD: Option<&str> = Some("text/html; charset=utf-8");
    const NEW: Option<&str> = Some("text/html; charset=utf-8; solstone-window=1");

    #[test]
    fn the_apps_own_answers_say_nothing_about_the_journal() {
        let mut page = Page::default();
        assert_eq!(page.document("/app/home", 200, NEW), Some(true));
        page.navigation();
        page.ask(3);
        // The bridge can't reach the journal, or a load got no answer.
        let lost = Some("text/plain; charset=utf-8");
        assert_eq!(page.document("/app/home", 502, lost), Some(false));
        assert_eq!(page.document("/app/home", 0, None), Some(false));
        assert_eq!(page.document("/_solstone/start", 200, OLD), Some(false));
        assert_eq!(page.document("/app/home", 302, None), None);
        // The kept copy is confirmed, without its type.
        assert_eq!(page.document("/app/home", 304, None), Some(true));
        assert_eq!(page.menu(), Some(json!({"version": 1, "open": 3})));
        assert_eq!(page.document("/app/home", 200, OLD), Some(false));
        assert_eq!(page.document("/app/home", 304, None), Some(false));
        assert!(!page.ask(3));
    }

    #[test]
    fn a_new_window_starts_fresh_but_keeps_the_number_pressed_for_it() {
        let mut page = Page::default();
        page.document("/app/home", 200, NEW);
        page.menu();
        page.ask(4);
        page.renew();
        assert_eq!(page.take(), None);
        assert_eq!(page.document("/app/home", 304, None), Some(false));
        assert_eq!(page.menu(), Some(json!({"version": 1, "open": 4})));
    }

    #[test]
    fn a_document_says_whether_it_draws_under_the_strip() {
        let knows = |value| knows_the_strip(Some(value));
        assert_eq!(
            knows("text/html; charset=utf-8; solstone-continuity=1; solstone-window=1"),
            Some(true)
        );
        assert_eq!(
            knows("text/html; charset=utf-8; solstone-continuity=1"),
            Some(false)
        );
        assert_eq!(knows("text/html; solstone-window=10"), Some(false));
        assert_eq!(knows_the_strip(None), None);
    }

    #[test]
    fn a_menu_is_short_and_named() {
        let menu = |items: Value| {
            let message = json!({"items": items});
            parse("window.menu", message.as_object().unwrap())
        };
        assert_eq!(
            menu(json!([{"id": "today", "label": "today"}])),
            Some(Message::Menu)
        );
        assert_eq!(menu(json!([{"id": "today"}])), None);
        assert_eq!(
            menu(json!(vec![json!({"id": "a", "label": "a"}); 10])),
            None
        );
        assert_eq!(parse("window.escape", &Map::new()), Some(Message::Escape));
        assert_eq!(parse("window.other", &Map::new()), None);
    }
}
