// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Support probe. A non-protocol journal stops. A transport miss retries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    /// List and ready document are both protocol 1.
    Ready,
    /// The list answered and is not protocol 1. Do not follow with list or changes.
    Older,
    /// The list is protocol 1 and the ready document is not. Do not follow.
    ApiOnly,
    /// Offline or transport error. Probe again later.
    Retry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProbeHttp {
    pub transport_ok: bool,
    pub protocol_version: Option<u64>,
}

pub fn classify_probe(list: ProbeHttp, ready: ProbeHttp) -> Probe {
    if !list.transport_ok || !ready.transport_ok {
        return Probe::Retry;
    }
    if list.protocol_version == Some(1) && ready.protocol_version == Some(1) {
        return Probe::Ready;
    }
    if list.protocol_version == Some(1) {
        Probe::ApiOnly
    } else {
        Probe::Older
    }
}

/// A stopped older or API-only door stays until the binding changes or the
/// owner asks once. A timer does not probe again.
pub fn holds_without_probe(same_binding: bool, explicit_retry: bool) -> bool {
    same_binding && !explicit_retry
}

/// Requests the subscriber may issue after this probe, not counting the probe itself.
pub fn follow_on(probe: Probe) -> &'static [&'static str] {
    match probe {
        Probe::Older | Probe::ApiOnly | Probe::Retry => &[],
        Probe::Ready => &["list", "changes"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(version: u64) -> ProbeHttp {
        ProbeHttp {
            transport_ok: true,
            protocol_version: Some(version),
        }
    }

    #[test]
    fn unsupported_and_missing_ready_issue_nothing_further() {
        assert_eq!(
            classify_probe(
                ok(1),
                ProbeHttp {
                    transport_ok: true,
                    protocol_version: None
                }
            ),
            Probe::ApiOnly
        );
        assert_eq!(classify_probe(ok(0), ok(1)), Probe::Older);
        assert!(follow_on(Probe::ApiOnly).is_empty());
        assert!(follow_on(Probe::Older).is_empty());
    }

    #[test]
    fn offline_retries_and_both_protocol_one_continues() {
        let offline = ProbeHttp {
            transport_ok: false,
            protocol_version: None,
        };
        assert_eq!(classify_probe(offline, ok(1)), Probe::Retry);
        assert_eq!(classify_probe(ok(1), ok(1)), Probe::Ready);
        assert_eq!(follow_on(Probe::Ready), &["list", "changes"]);
    }

    #[test]
    fn an_explicit_retry_probes_once_and_a_timer_does_not() {
        assert!(holds_without_probe(true, false));
        assert!(!holds_without_probe(true, true));
        assert!(!holds_without_probe(false, false));
        assert!(!holds_without_probe(false, true));
    }
}
