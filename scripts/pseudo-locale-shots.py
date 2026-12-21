# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Optional headless Chromium visual verification for the en-XA UI bundle."""

import json
import os
import sys
from pathlib import Path
from playwright.sync_api import sync_playwright

BASE_URL = os.environ["PSEUDO_LOCALE_URL"]
SHOTS_DIR = Path(os.environ["PSEUDO_LOCALE_SHOTS_DIR"])
EXECUTABLE = os.environ.get("PLAYWRIGHT_CHROMIUM_EXECUTABLE") or None

SYNTH_MARK = {
    "icon1": {
        "name": "FixtureIconA",
        "svg": '<circle cx="12" cy="12" r="8" />',
        "color": {"name": "FixtureCobalt", "hex": "#3b82f6"},
        "rot": 45,
    },
    "icon2": {
        "name": "FixtureIconB",
        "svg": '<rect x="5" y="5" width="14" height="14" rx="2" />',
        "color": {"name": "FixtureAmber", "hex": "#d97706"},
        "rot": 0,
    },
    "words": ["FixtureAlpha", "FixtureBeta"],
}

def base_health(phase="paired", link="connected", app_state="observing", waiting=0, syncing=False):
    return {
        "app_state": app_state,
        "sources": [
            {"kind": "screen", "status": "active", "device": "FixtureDisplay1"},
            {"kind": "system_audio", "status": "active", "device": "FixtureSpeakers1"},
            {"kind": "mic", "status": "active", "device": "FixtureMic1"},
        ],
        "frame_rate": None,
        "segment_dir": None,
        "segment_seconds_remaining": None,
        "engine_ready": True,
        "version": "2.0.99-fx",
        "sync": {
            "pairing": {
                "phase": phase,
                "journal_label": "FixtureJournal",
                "detail": "keyed_connected" if phase == "paired" else None,
                "mark": SYNTH_MARK if phase == "paired" else None,
            },
            "journal_link": link if phase == "paired" else None,
            "actively_transferring": syncing,
            "syncing_lingers": False,
            "imports_waiting": 0,
            "imports_ready_to_review": 0,
            "other_waiting": 0,
            "waiting_primary_sources": ["screen"] if waiting > 0 else [],
            "upload": {
                "pending_segments": waiting,
                "uploaded_segments": 4 if phase == "paired" else 0,
                "failed_segments": 0,
                "quarantined_segments": 0,
                "refused_segments": 0,
                "last_uploaded_segment": None,
                "last_error": None,
            },
            "journal_version": "2.0.116",
            "journal_version_fresh": True,
            "journal_display_line": "journal 2.0.116",
            "journal_base_line": "journal 2.0.116",
            "journal_seen_at_epoch_secs": 1766200000,
            "about_app_line": "windows app 2.0.99-fx · windows 11 26100 · x86_64",
            "about_block": "windows app 2.0.99-fx · windows 11 26100 · x86_64\njournal 2.0.116",
        },
        "setup": {
            "sequence_enabled": True,
            "mic": False,
            "system_audio": False,
            "screen": False,
            "start_at_login": False,
            "wizard": "done",
            "notice_dismissed": True,
            "desktop_activity": True,
            "desktop_activity_allowed": True,
            "desktop_activity_through_pause": False,
            "desktop_activity_window_titles": True,
            "desktop_activity_page_addresses": True,
        },
        "screen_encoder": None,
        "exclusions": None,
        "pause": {"reason": "operator", "seconds_remaining": 900} if app_state == "paused" else None,
        "views": {},
    }

SCENARIOS = [
    {
        "name": "welcome-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: {**base_health(phase="not_paired", link=None, app_state="idle"), "setup": {**base_health()["setup"], "wizard": "mic"}},
    },
    {
        "name": "unpaired-home-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="not_paired", link=None, app_state="idle"),
    },
    {
        "name": "unpaired-home-420",
        "width": 420,
        "height": 640,
        "route": "home",
        "health": lambda: base_health(phase="not_paired", link=None, app_state="idle"),
    },
    {
        "name": "connect-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="not_paired", link=None, app_state="idle"),
        "click": '[data-automation-id="local.connect"], button',
        "click_text_bracket": True,
    },
    {
        "name": "paired-home-syncing-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing", waiting=3, syncing=True),
    },
    {
        "name": "paired-home-paused-760",
        "width": 760,
        "height": 720,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="paused", waiting=2, syncing=False),
    },
    {
        "name": "paired-updates-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "click_shelf": "úúpdáátéés",
        "expect_progress": "42%",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
        "update_view": {
            "display": "downloading",
            "activity": "downloading",
            "last_checked_at": 1766200000,
            "available_version": "2.1.0-fx",
            "downloaded_version": None,
            "downloaded": False,
            "cost_deferral": None,
            "installs_next_start": False,
            "recovery": None,
            "notes": None,
            "download_pct": 42,
            "prefs": {"auto_check": True, "interval": "day", "auto_download": True},
            "actions": {
                "can_check_now": False,
                "can_cancel": True,
                "can_download": False,
                "can_install": False,
                "can_retry": False,
                "can_dismiss": False,
                "frequency_enabled": True,
            },
        },
    },
    {
        "name": "paired-import-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
        "open_tile": "import",
    },
    {
        "name": "paired-add-more-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
        "open_tile": "addMore",
    },
    {
        "name": "paired-audio-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
        "open_tile": "audio",
    },
    {
        "name": "paired-screen-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
        "open_tile": "screen",
    },
    {
        "name": "paired-journal-1280",
        "width": 1280,
        "height": 800,
        "route": "home",
        "click_shelf": "jóóúúrnáál",
        "health": lambda: base_health(phase="paired", link="connected", app_state="observing"),
    },
]

def tauri_shim(health, update_view=None):
    upd = update_view or {
        "display": "up_to_date",
        "activity": "idle",
        "last_checked_at": 1766200000,
        "available_version": None,
        "downloaded_version": None,
        "downloaded": False,
        "cost_deferral": None,
        "installs_next_start": False,
        "recovery": None,
        "notes": None,
        "download_pct": None,
        "prefs": {"auto_check": True, "interval": "day", "auto_download": True},
        "actions": {
            "can_check_now": True,
            "can_cancel": False,
            "can_download": False,
            "can_install": False,
            "can_retry": False,
            "can_dismiss": False,
            "frequency_enabled": True,
        },
    }
    return f"""
    window.__SOLSTONE_LOCALE__ = {{ locale: "en-US", formatLocale: "en-US" }};
    window.__TAURI_INTERNALS__ = {{
      metadata: {{
        currentWindow: {{ label: "settings" }},
        currentWebview: {{ label: "settings" }},
      }},
      transformCallback: () => 1,
      invoke: async (cmd, args) => {{
        switch (cmd) {{
          case "get_health": return {json.dumps(health)};
          case "update_get": return {json.dumps(upd)};
          case "list_running_apps": return [];
          case "get_exclusions": return {{ excluded_exes: ["fixture-app.exe"], title_patterns: ["FixturePattern"], exclude_private_browsing: true }};
          case "get_mic_config": return {{ config: {{ priority: ["fx-mic"], disabled: [], gain: 4 }}, active_id: "fx-mic" }};
          case "list_mic_devices": return [{{ id: "fx-mic", name: "FixtureMic1" }}];
          case "get_hotkey_config": return {{ key: "KeyG", ctrl: true, alt: false, shift: false, win: false }};
          case "dashboard_hello_status": return {{ availability: "available", enabled: false }};
          case "notices_door": return {{ state: "off", alerts_on: false, os: "allowed", pending_device: [], device_older_journal: false }};
          case "import_status": return {{
            available: true,
            waiting: 1,
            refused: 0,
            ready_to_review: 1,
            needs_owner: true,
            interrupted: false,
            intake: null,
            rows: [
              {{ id: "fx-imp-1", name: "fixture-alpha.zip", state: "ready_to_review", resumable: false, bytes_sent: 0, bytes_total: 1024, kind: "generic" }}
            ],
            recent: "",
            recent_receipts: [],
          }};
          case "import_discovery_state": return {{
            one_time: null, repeat_check: null, unseen: 0, issue: null,
            confirmation: null, capability_issue: null,
            default_location: "C:\\\\Users\\\\FixtureOwner\\\\Downloads",
            default_unavailable_reason: null, stopped: false, locked: false,
          }};
          case "takeout_photos_state": return {{
            contract_version: 1, service_available: true, availability: "ready",
            phase: {{ kind: "idle" }}, can_cancel: false,
          }};
          case "browser_status": return {{
            capture: "permitted",
            delivery: "idle",
            custody: {{ held_bytes: 0, limit_bytes: 104857600, full: false, failed: false }},
            local_io_failed: false,
            configured: true,
            connected: [{{ brand: "chrome", version: "153" }}],
            installed: ["chrome", "edge"],
          }};
          case "obsidian_status": return {{ state: "off", vault: null, found_count: 0, waiting: 0, refusal: null }};
          case "obsidian_found_vaults": return [];
          case "screenshots_status": return {{ state: "not_set_up", folder_name: null, waiting: 0, confirmed: false, windows_folder: true, count_failed: false }};
          case "folders_status": return {{ v: 1, folders: [], facets: [], facets_state: "ready", computer_paused: false, paired: true, offline: false, journal_lists: true, journal_lists_folder_photos: true }};
          case "agent_sessions_status": return {{
            terminal_available: false,
            claude_code: {{ detected: false, enabled: false, pending: 0, busy: false, error: false }},
            codex: {{ detected: false, enabled: false, pending: 0, busy: false, error: false }},
          }};
          case "sources_catalog": return {{ status: "ready", self_cid: "fx-self", syncs: [], categories: [], importers: [], devices: [], devices_unavailable: false, device_sources: [] }};
          case "glow_status": return {{ available: true, ready: true, failure: null, waiting: 0 }};
          case "tiles_view": return {{ binding: "", availability: {{ state: "off" }}, refused: false, pins: [] }};
          case "known_sources": return {{ binding: "", devices: [] }};
          case "pairing_migration_state": return {{ migration: null, issue: null }};
          case "list_quarantined_segments": return [];
          default: return null;
        }}
      }},
    }};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {{
      unregisterListener: () => {{}},
    }};
    """

def main():
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)
    report = []
    errors = []
    with sync_playwright() as p:
        launch_args = {"headless": True}
        if EXECUTABLE:
            launch_args["executable_path"] = EXECUTABLE
        browser = p.chromium.launch(**launch_args)
        try:
            for sc in SCENARIOS:
                page = browser.new_page(viewport={"width": sc["width"], "height": sc["height"]})
                page_errors = []
                page.on("pageerror", lambda e, pe=page_errors: pe.append(getattr(e, "stack", None) or str(e)))
                page.add_init_script(tauri_shim(sc["health"](), sc.get("update_view")))
                page.goto(f"{BASE_URL}?route={sc['route']}", wait_until="domcontentloaded")
                page.wait_for_timeout(450)
                if sc.get("click_shelf"):
                    navs = page.locator(".settings-nav-item")
                    for i in range(navs.count()):
                        txt = (navs.nth(i).text_content() or "").strip()
                        if sc["click_shelf"] in txt:
                            navs.nth(i).click()
                            page.wait_for_timeout(350)
                            break
                if sc.get("open_tile"):
                    sel = f'.desk-tile[data-tile="{sc["open_tile"]}"] .desk-tile-open'
                    loc = page.locator(sel)
                    if loc.count() > 0:
                        loc.first.click()
                        page.wait_for_timeout(350)
                    else:
                        errors.append(f"{sc['name']}: tile selector not found: {sel}")
                if sc.get("name") == "connect-1280":
                    btns = page.locator("button")
                    for i in range(btns.count()):
                        txt = (btns.nth(i).text_content() or "").strip()
                        if "áálrééáády" in txt:
                            btns.nth(i).click()
                            page.wait_for_timeout(300)
                            break
                metrics = page.evaluate("""() => {
                  const doc = document.documentElement;
                  const body = document.body;
                  const overflowX = doc.scrollWidth > doc.clientWidth + 2 || body.scrollWidth > body.clientWidth + 2;
                  const text = (body.innerText || "").slice(0, 200);
                  const fill = Array.from(document.querySelectorAll("div")).find(
                    (el) => el.style.background === "var(--accent)" && el.style.position === "absolute" && el.style.width,
                  );
                  return {
                    scrollWidth: doc.scrollWidth,
                    clientWidth: doc.clientWidth,
                    overflowX,
                    hasPseudo: (body.innerText || "").includes("\u27E6"),
                    textSample: text,
                    progressFillWidth: fill ? fill.style.width : null,
                  };
                }""")
                shot_path = SHOTS_DIR / f"{sc['name']}.png"
                page.screenshot(path=str(shot_path), full_page=False)
                entry = {"name": sc["name"], "shot": str(shot_path), "pageErrors": page_errors, **metrics}
                report.append(entry)
                if page_errors:
                    errors.append(f"{sc['name']}: page errors: {page_errors}")
                if sc.get("expect_progress") and metrics["progressFillWidth"] != sc["expect_progress"]:
                    errors.append(f"{sc['name']}: expected progressFillWidth={sc['expect_progress']!r}, got {metrics['progressFillWidth']!r}")
                if not metrics["hasPseudo"]:
                    errors.append(f"{sc['name']}: missing en-XA pseudo markers")
                page.close()
        finally:
            browser.close()
    (SHOTS_DIR / "report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    for row in report:
        print(
            f"shot {row['name']}: overflowX={row['overflowX']} "
            f"({row['scrollWidth']}/{row['clientWidth']}) pseudo={row['hasPseudo']} "
            f"progressFillWidth={row['progressFillWidth']!r} -> {row['shot']}"
        )
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        sys.exit(1)

if __name__ == "__main__":
    main()
