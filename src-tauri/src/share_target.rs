// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use observer_model::i18n::{message, Value};
use std::process::ExitCode;

/// Only counts cross the command line. The helper renders the main app's
/// negotiated catalog and receives no settings, pairing material or journal data.
pub fn labels(count: &str) -> ExitCode {
    let Ok(number) = count.parse::<u32>() else {
        return ExitCode::FAILURE;
    };
    let get = |id| message(id, &[]);
    let text = serde_json::json!({
        "title": get(if number == 1 { "windows.share.one" } else { "windows.share.many" }),
        "accept": if number == 1 { get("windows.folders.bringinone") } else {
            message("windows.folders.bringinmany", &[("count", Value::String(count))])
        },
        "cancel": get("windows.import.cancelaction"),
        "close": get("windows.share.close"),
        "text": get("windows.share.text"),
        "image": get("windows.share.image"),
        "unsupported": get("windows.share.unsupported"),
        "uncertain": get("windows.share.uncertain"),
        "failed": get("windows.ui.thiscouldntbereadadditagain"),
        "progress": message("windows.ui.savingonthisdevicearg0ofarg1", &[("arg0", Value::String("{current}")), ("arg1", Value::String(count))]),
        "saved": message("windows.ui.savedonthisdevicearg0", &[("arg0", Value::String("{saved}"))]),
    });
    println!("{text}");
    ExitCode::SUCCESS
}

pub enum Registration {
    Install,
    Repair,
    Remove,
}

pub fn register(action: Registration) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else { return };
    let script = dir.join("solstone-share-registration.ps1");
    if !script.is_file() {
        return;
    }
    let Some(windows) = std::env::var_os("SystemRoot") else {
        return;
    };
    let status = Command::new(
        std::path::PathBuf::from(windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    )
    .args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(script)
    .arg(match action {
        Registration::Install => "Register",
        Registration::Repair => "Repair",
        Registration::Remove => "Remove",
    })
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .creation_flags(0x08000000)
    .status();
    if !status.is_ok_and(|s| s.success()) {
        tracing::warn!(target: "setup", "Windows Share registration unavailable");
    }
}
