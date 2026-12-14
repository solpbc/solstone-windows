// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! History door. The click is never `OpenIntent::Normal`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorState {
    Unpaired,
    Offline,
    /// The list is reachable and is not protocol 1.
    Older,
    /// The list is protocol 1 and the ready document is not.
    ApiOnly,
    Ready,
    /// The journal window is locked or covered. The click waits.
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryDoor {
    pub show_control: bool,
    /// Path to open now. Only the ready door has one.
    pub open_path: Option<&'static str>,
    /// Path kept for a later retry or uncover. Not a navigation.
    pub pending_path: Option<&'static str>,
    pub uses_normal_intent: bool,
}

const HISTORY: &str = "/app/notifications/";

pub fn history_door(state: DoorState, _alerts_on: bool) -> HistoryDoor {
    match state {
        DoorState::Ready => HistoryDoor {
            show_control: true,
            open_path: Some(HISTORY),
            pending_path: None,
            uses_normal_intent: false,
        },
        DoorState::Offline | DoorState::Locked => HistoryDoor {
            show_control: true,
            open_path: None,
            pending_path: Some(HISTORY),
            uses_normal_intent: false,
        },
        DoorState::Unpaired | DoorState::Older | DoorState::ApiOnly => HistoryDoor {
            show_control: true,
            open_path: None,
            pending_path: None,
            uses_normal_intent: false,
        },
    }
}

/// After the dashboard is uncovered, a stored history click opens the list.
pub fn uncover(door: HistoryDoor) -> Option<&'static str> {
    door.pending_path
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryClick {
    /// The history list can open.
    Open,
    /// Probe once. This is not navigation.
    Retry,
    /// No action.
    None,
}

/// Older and API-only use the same explicit retry as offline.
/// The saved alert switch does not change the click.
pub fn history_click(state: DoorState) -> HistoryClick {
    match state {
        DoorState::Ready | DoorState::Locked => HistoryClick::Open,
        DoorState::Offline | DoorState::Older | DoorState::ApiOnly => HistoryClick::Retry,
        DoorState::Unpaired => HistoryClick::None,
    }
}

pub fn named_door(name: &str) -> Option<DoorState> {
    match name {
        "unpaired" => Some(DoorState::Unpaired),
        "offline" => Some(DoorState::Offline),
        "older" => Some(DoorState::Older),
        "api_only" => Some(DoorState::ApiOnly),
        "ready" => Some(DoorState::Ready),
        "locked" => Some(DoorState::Locked),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ready_names_the_history_path_and_no_click_is_normal() {
        for alerts in [true, false] {
            for state in [
                DoorState::Unpaired,
                DoorState::Offline,
                DoorState::Older,
                DoorState::ApiOnly,
                DoorState::Ready,
                DoorState::Locked,
            ] {
                let door = history_door(state, alerts);
                assert!(door.show_control);
                assert!(!door.uses_normal_intent);
            }
        }
        assert_eq!(
            history_door(DoorState::Ready, false).open_path,
            Some("/app/notifications/")
        );
        let offline = history_door(DoorState::Offline, true);
        assert!(offline.open_path.is_none());
        assert_eq!(offline.pending_path, Some("/app/notifications/"));
        let locked = history_door(DoorState::Locked, true);
        assert!(locked.open_path.is_none());
        assert_eq!(uncover(locked), Some("/app/notifications/"));
        assert!(history_door(DoorState::Older, true).open_path.is_none());
        assert!(history_door(DoorState::ApiOnly, true)
            .pending_path
            .is_none());
        assert!(history_door(DoorState::Unpaired, true)
            .pending_path
            .is_none());
    }

    #[test]
    fn an_upgrade_retry_does_not_navigate_and_alerts_stay_off() {
        for alerts in [true, false] {
            for state in [DoorState::Offline, DoorState::Older, DoorState::ApiOnly] {
                assert_eq!(history_click(state), HistoryClick::Retry);
                let door = history_door(state, alerts);
                assert!(door.open_path.is_none());
            }
            assert!(history_door(DoorState::Older, alerts)
                .pending_path
                .is_none());
            assert!(history_door(DoorState::ApiOnly, alerts)
                .pending_path
                .is_none());
            assert_eq!(
                history_door(DoorState::Ready, alerts).open_path,
                Some("/app/notifications/")
            );
        }
        assert_eq!(history_click(DoorState::Ready), HistoryClick::Open);
        assert_eq!(history_click(DoorState::Locked), HistoryClick::Open);
        assert_eq!(history_click(DoorState::Unpaired), HistoryClick::None);
        assert_eq!(named_door("older"), Some(DoorState::Older));
        assert_eq!(named_door("api_only"), Some(DoorState::ApiOnly));
        assert_eq!(named_door("ready"), Some(DoorState::Ready));
        assert!(named_door("elsewhere").is_none());
    }
}
