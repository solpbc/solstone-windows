// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply<'a> {
    jid: &'a str,
    fragment: &'a str,
}

fn invitation(bytes: &[u8], expected: &str) -> Result<Invitation, Error> {
    let reply: Reply<'_> = serde_json::from_slice(bytes).map_err(|_| Error::BadInvitation)?;
    if reply.jid != expected {
        return Err(Error::DifferentJournal);
    }
    let link = parse(reply.fragment).ok_or(Error::BadInvitation)?;
    match link.route() {
        Route::Direct { addresses, .. } if addresses == &[Ipv4Addr::LOCALHOST] => Ok(link),
        _ => Err(Error::BadInvitation),
    }
}

/// Only an explicit connect may request a window. Approval still requires
/// a separate answer to the comparison returned by the pending session.
#[cfg(windows)]
pub async fn enroll_local(
    expected: &str,
    label: &str,
    deadline: Instant,
) -> Result<Pending, Error> {
    let slot = Slot::local()?;
    start(slot, expected, label, deadline, async {
        let jid = expected.to_owned();
        tokio::task::spawn_blocking(move || {
            crate::local_journal::LocalJournalDoor::request_local_invitation(&jid, deadline)
        })
        .await
        .map_err(|_| Error::Unavailable)?
    })
    .await
}

async fn start(
    slot: Slot,
    expected: &str,
    label: &str,
    deadline: Instant,
    reply: impl std::future::Future<Output = Result<Zeroizing<Vec<u8>>, Error>>,
) -> Result<Pending, Error> {
    if expected.len() != 36
        || !expected.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit() && !b.is_ascii_uppercase(),
        })
    {
        return Err(Error::BadInvitation);
    }
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    if Instant::now() >= deadline {
        return Err(Error::Unavailable);
    }
    let bytes = timeout_at(deadline, reply)
        .await
        .map_err(|_| Error::Unavailable)??;
    let link = invitation(&bytes, expected)?;
    drop(bytes);
    if !slot.current(&empty) {
        return Err(Error::Storage);
    }
    let Route::Direct { port, .. } = link.route() else {
        return Err(Error::BadInvitation);
    };
    let stream = connect(Ipv4Addr::LOCALHOST, *port, deadline)
        .await
        .ok_or(Error::Unavailable)?;
    let leg = keyed::pair_home(stream, &link, deadline)
        .await
        .map_err(|_| Error::Unavailable)?;
    if leg.jid() != expected {
        return Err(Error::DifferentJournal);
    }
    if !slot.current(&empty) {
        return Err(Error::Storage);
    }
    issue(slot, empty, link.route(), leg, label, deadline, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credential::keyed::slot::tests::{direct, profile};
    use spl_core::pairlink::{v2::encode, DEFAULT_RELAY_ORIGIN};
    use std::time::Duration;
    use tokio::net::TcpListener;

    const JID: &str = "01984d90-3210-7143-b97e-201a446a1661";

    fn response(route: &Route) -> Zeroizing<Vec<u8>> {
        let fragment = encode(route, [1; 16], &[2; 32]).unwrap();
        Zeroizing::new(
            serde_json::to_vec(&serde_json::json!({
                "jid": JID, "fragment": fragment.expose()
            }))
            .unwrap(),
        )
    }

    fn local(port: u16) -> Route {
        Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port,
        }
    }

    #[test]
    fn require_the_offered_journal_and_exact_loopback_route() {
        let bytes = response(&local(21000));
        assert!(invitation(&bytes, JID).is_ok());
        assert_eq!(
            invitation(&bytes, "01984d90-3210-7143-b97e-201a446a1662").err(),
            Some(Error::DifferentJournal)
        );
        for route in [
            Route::Direct {
                addresses: vec![Ipv4Addr::new(127, 0, 0, 2)],
                port: 21000,
            },
            Route::Direct {
                addresses: vec![Ipv4Addr::LOCALHOST, Ipv4Addr::new(192, 168, 1, 2)],
                port: 21000,
            },
            Route::Relay(DEFAULT_RELAY_ORIGIN.into()),
        ] {
            assert_eq!(
                invitation(&response(&route), JID).err(),
                Some(Error::BadInvitation)
            );
        }
        assert_eq!(invitation(b"{}", JID).err(), Some(Error::BadInvitation));
    }

    #[tokio::test]
    async fn no_mint_until_vacant_and_no_dial_if_vacancy_changes() {
        let root = profile();
        let slot = || Slot::at(root.path()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let change = async {
            let mut writer = slot();
            let saved = writer.stage(writer.load().unwrap(), direct(2)).unwrap();
            let session = Session::from_snapshot(writer, saved).unwrap();
            assert!(!session.snapshot.is_local());
            let occupied = start(slot(), JID, "test", deadline, async { panic!("occupied") }).await;
            assert_eq!(occupied.err(), Some(Error::Occupied));
            session.abandon().unwrap();
            Ok(response(&local(port)))
        };
        assert_eq!(
            start(slot(), JID, "test", deadline, change).await.err(),
            Some(Error::Storage)
        );
        assert_eq!(
            start(slot(), "bad", "test", deadline, async {
                panic!("invalid jid")
            })
            .await
            .err(),
            Some(Error::BadInvitation)
        );
        assert_eq!(
            start(slot(), JID, "test", Instant::now(), async {
                panic!("expired")
            })
            .await
            .err(),
            Some(Error::Unavailable)
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(30), listener.accept())
                .await
                .is_err()
        );
    }

    #[test]
    fn only_local_records_reopen_with_local_comparison() {
        for local in [true, false] {
            let root = profile();
            let mut writer = Slot::at(root.path()).unwrap();
            let mut data = direct(5);
            data.local = local;
            writer.stage(writer.load().unwrap(), data).unwrap();
            let session = Session::reopen(Slot::at(root.path()).unwrap())
                .unwrap()
                .unwrap();
            assert!(session.state() == State::Unconfirmed);
            assert_eq!(session.compare().unwrap().is_local(), local);
        }
    }
}
