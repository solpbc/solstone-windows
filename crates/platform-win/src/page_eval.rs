// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Read one script result from the journal webview. The script is fixed.

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;

fn begin_fixed_read(
    controller: &ICoreWebView2Controller,
    script: &'static str,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    use std::sync::{Arc, Mutex};

    use webview2_com::ExecuteScriptCompletedHandler;
    use windows_core::HSTRING;

    // The start error and the completion handler can both run. Only one calls `done`.
    let slot = Arc::new(Mutex::new(Some(done)));
    let Ok(webview) = (unsafe { controller.CoreWebView2() }) else {
        if let Some(done) = slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
        {
            done(None);
        }
        return;
    };
    let slot_for_handler = Arc::clone(&slot);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |status, res| {
        if let Some(done) = slot_for_handler
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
        {
            // A failed or late script is a missing read. It never retires a tap or suppresses an alert.
            done(status.ok().map(|()| res));
        }
        Ok(())
    }));
    let script = HSTRING::from(script);
    if unsafe { webview.ExecuteScript(&script, &handler) }.is_err() {
        if let Some(done) = slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
        {
            done(None);
        }
    }
}

pub fn begin_selection_read(
    controller: &ICoreWebView2Controller,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    begin_fixed_read(
        controller,
        "window.__solstoneNoticeSelection==null?null:window.__solstoneNoticeSelection",
        done,
    );
}

pub fn begin_visible_notice_read(
    controller: &ICoreWebView2Controller,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    begin_fixed_read(
        controller,
        "typeof window.__solstoneVisibleNoticeId===\"function\"?window.__solstoneVisibleNoticeId():null",
        done,
    );
}
