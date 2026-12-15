// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The way this app reaches a journal running on this computer, in one place.
//!
//! On Windows, the app speaks HTTP/1.1 over the account-scoped local journal
//! named pipe (`\\.\pipe\solstone-journal-<SID>`), passing
//! `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` and verifying the server's
//! owner SID before writing any byte. Nothing read here is trusted for more
//! than an offer: the connect verifies the journal over the pinned,
//! authenticated connection in [`crate::session::connect_found_journal`]. This
//! module sends the journal nothing of the owner's beyond the device label.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use observer_model::MarkRenderSpec;
use serde::Serialize;

use crate::client::{accept_link_identity, parse_link_identity, LinkIdentity};
use crate::TransportError;

/// The port a journal listens on unless it publishes another.
pub const DEFAULT_JOURNAL_PORT: u16 = 5015;

/// Account-scoped named pipe prefix served by the local Windows journal.
pub const JOURNAL_PIPE_PREFIX: &str = r"\\.\pipe\solstone-journal-";

/// Optional environment override for the local journal endpoint (empty disables).
pub const JOURNAL_SOCKET_ENV: &str = "SOLSTONE_JOURNAL_SOCKET";

const PAIR_START_PATH: &str = "/app/network/pair-start";
const READ_BOUND: Duration = Duration::from_secs(3);
const MINT_BOUND: Duration = Duration::from_secs(10);
const RESPONSE_CAP: u64 = 256 * 1024;

static LAST_FOUND: Mutex<Option<FoundJournal>> = Mutex::new(None);

/// A committed journal answering on this computer: what the offer shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundJournal {
    pub instance_id: String,
    pub mark: MarkRenderSpec,
}

/// A same-computer link minted for one connect press. Never logged or saved.
#[derive(Clone, PartialEq, Eq)]
pub struct MintedLink {
    pub pair_link: String,
    pub ca_fingerprint: String,
}

pub struct LocalJournalDoor {
    base: String,
    agent: ureq::Agent,
}

impl LocalJournalDoor {
    /// Resolve an explicit `SOLSTONE_JOURNAL_SOCKET` environment value.
    ///
    /// Empty disables the pipe (`Ok(None)`). Non-UTF-8 or interior NUL bytes
    /// fail closed with `InvalidInput`.
    pub fn validate_socket_override(raw: &OsStr) -> io::Result<Option<String>> {
        if raw.is_empty() {
            return Ok(None);
        }
        let text = raw.to_str().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "journal socket path must be valid UTF-8",
            )
        })?;
        if text.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "journal socket path must not contain NUL bytes",
            ));
        }
        Ok(Some(text.to_owned()))
    }

    /// Resolve the local journal pipe name from `SOLSTONE_JOURNAL_SOCKET` or the
    /// default account-scoped `\\.\pipe\solstone-journal-<SID>`.
    #[cfg(windows)]
    pub fn default_pipe_name() -> io::Result<Option<String>> {
        if let Some(raw) = std::env::var_os(JOURNAL_SOCKET_ENV) {
            return Self::validate_socket_override(&raw);
        }
        platform_win::browser_pipe::account_pipe_name(JOURNAL_PIPE_PREFIX).map(Some)
    }

    /// Build a door over the Windows local journal named pipe.
    ///
    /// Every request opens a fresh handle (`is_open() == false`) with
    /// `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` and verifies the server
    /// owner SID (account-scoped, across Windows logon sessions) before writing.
    #[cfg(windows)]
    pub fn at_pipe(pipe_name: impl Into<String>) -> Self {
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_idle_connections(0)
            .http_status_as_error(false)
            .timeout_global(Some(READ_BOUND))
            .build();
        let agent = ureq::Agent::with_parts(
            config,
            win_pipe::JournalPipeConnector {
                pipe_name: pipe_name.into(),
            },
            ureq::unversioned::resolver::DefaultResolver::default(),
        );
        Self {
            base: "http://localhost".to_string(),
            agent,
        }
    }

    #[cfg(all(windows, feature = "spl2"))]
    pub(crate) fn request_local_invitation(
        expected: &str,
        deadline: tokio::time::Instant,
    ) -> Result<zeroize::Zeroizing<Vec<u8>>, crate::enrollment::Error> {
        use crate::enrollment::Error;
        let name = Self::default_pipe_name()
            .ok()
            .flatten()
            .ok_or(Error::Unavailable)?;
        if !name.strip_prefix(r"\\.\pipe\").is_some_and(|leaf| {
            !leaf.is_empty() && !leaf.contains(['/', '\\', '\0']) && !matches!(leaf, "." | "..")
        }) {
            return Err(Error::Unavailable);
        }
        let door = Self::at_pipe(name);
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(Error::Unavailable);
        }
        let mut response = door
            .agent
            .post("http://localhost/app/network/spl-local")
            .config()
            .timeout_global(Some(remaining.min(MINT_BOUND)))
            .build()
            .header("Connection", "close")
            .header("Accept-Encoding", "identity")
            .send(expected.as_bytes())
            .map_err(|_| Error::Unavailable)?;
        match response.status().as_u16() {
            200 => read_invitation(response.body_mut()),
            409 => Err(Error::DifferentJournal),
            _ => Err(Error::Unavailable),
        }
    }

    pub fn at_port(port: u16) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_idle_connections(0)
            .http_status_as_error(false)
            .timeout_global(Some(READ_BOUND))
            .build()
            .into();
        Self {
            base: format!("http://127.0.0.1:{port}"),
            agent,
        }
    }

    /// The committed journal answering here, or `None` for anything else: nothing
    /// listening, a journal still in first run, or something that isn't a journal.
    pub fn identify(&self) -> Option<FoundJournal> {
        let identity = self.read_identity().ok()?;
        let instance_id = identity.instance_id.clone()?;
        // Deriving a mark is the costly part of a look, and the journal rarely changes
        // between looks. A connect always derives it again.
        let mut last = LAST_FOUND.lock().ok()?;
        if let Some(found) = last.as_ref() {
            if identity.committed
                && found.instance_id == instance_id
                && identity.mark.as_ref() == Some(&found.mark)
            {
                return Some(found.clone());
            }
        }
        let mark = accept_link_identity(&identity, &instance_id).ok()?;
        let found = FoundJournal { instance_id, mark };
        *last = Some(found.clone());
        Some(found)
    }

    /// Have the journal mint a same-computer link, while it stays the instance the
    /// owner was offered on both sides of the mint.
    pub fn mint_link(
        &self,
        expected_instance_id: &str,
        device_label: &str,
    ) -> Result<MintedLink, TransportError> {
        self.require_instance(expected_instance_id)?;
        let minted = self.post_pair_start(device_label)?;
        self.require_instance(expected_instance_id)?;
        Ok(minted)
    }

    fn require_instance(&self, expected_instance_id: &str) -> Result<(), TransportError> {
        accept_link_identity(&self.read_identity()?, expected_instance_id).map(|_| ())
    }

    fn read_identity(&self) -> Result<LinkIdentity, TransportError> {
        let url = format!("{}{}", self.base, observer_contract::IDENTITY_PATH);
        let response = self
            .agent
            .get(&url)
            .header("Accept", "application/json")
            .call();
        parse_link_identity(&success_body(response)?)
    }

    fn post_pair_start(&self, device_label: &str) -> Result<MintedLink, TransportError> {
        let url = format!("{}{PAIR_START_PATH}", self.base);
        let body = serde_json::json!({ "same_machine": true, "device_label": device_label });
        let response = self
            .agent
            .post(&url)
            .config()
            .timeout_global(Some(MINT_BOUND))
            .build()
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .send(body.to_string());
        let answer: serde_json::Value = serde_json::from_slice(&success_body(response)?)?;
        let field = |name: &str| {
            answer
                .get(name)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| TransportError::Pairing(format!("pair-start answered no {name}")))
        };
        Ok(MintedLink {
            pair_link: field("pair_link")?,
            ca_fingerprint: field("ca_fingerprint")?,
        })
    }
}

#[cfg(all(feature = "spl2", any(windows, test)))]
fn read_invitation(
    body: &mut ureq::Body,
) -> Result<zeroize::Zeroizing<Vec<u8>>, crate::enrollment::Error> {
    use crate::enrollment::Error;
    use std::io::Read;
    const LIMIT: usize = 1024;
    // ureq limits the wire bytes before decoding. Bound both, allowing
    // one extra byte to distinguish an exact fit from a truncated reply.
    let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(LIMIT + 1));
    let bound = (LIMIT + 1) as u64;
    body.with_config()
        .limit(bound)
        .reader()
        .take(bound)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::BadInvitation)?;
    if bytes.len() > LIMIT {
        return Err(Error::BadInvitation);
    }
    Ok(bytes)
}

fn success_body(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Vec<u8>, TransportError> {
    let mut response = response.map_err(door_error)?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(TransportError::Pairing(format!(
            "local journal answered {status}"
        )));
    }
    response
        .body_mut()
        .with_config()
        .limit(RESPONSE_CAP)
        .read_to_vec()
        .map_err(door_error)
}

fn door_error(error: ureq::Error) -> TransportError {
    TransportError::Io(std::io::Error::other(error.to_string()))
}

#[cfg(windows)]
mod win_pipe {
    use std::io;
    use std::time::Duration;

    use platform_win::browser_pipe::{connect_sync, validate_pipe_name, PipeScope, SyncPipeStream};
    use ureq::unversioned::transport::time::Duration as TransportDuration;
    use ureq::unversioned::transport::{
        Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, Transport,
    };
    use ureq::Error;

    const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

    #[derive(Debug)]
    pub(super) struct JournalPipeConnector {
        pub(super) pipe_name: String,
    }

    fn timeout_option(timeout: NextTimeout) -> Result<Option<Duration>, Error> {
        match timeout.after {
            TransportDuration::NotHappening => Ok(None),
            TransportDuration::Exact(d) if d.is_zero() => Err(Error::Timeout(timeout.reason)),
            TransportDuration::Exact(d) => Ok(Some(d)),
        }
    }

    fn map_io(error: io::Error, timeout: NextTimeout) -> Error {
        match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Error::Timeout(timeout.reason),
            _ => error.into(),
        }
    }

    impl<In: Transport> Connector<In> for JournalPipeConnector {
        type Out = JournalPipeTransport;

        fn connect(
            &self,
            details: &ConnectionDetails,
            _: Option<In>,
        ) -> Result<Option<Self::Out>, Error> {
            if details.uri.scheme_str() != Some("http") || details.uri.host() != Some("localhost") {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "named pipe transport requires http://localhost",
                )
                .into());
            }
            validate_pipe_name(&self.pipe_name)?;
            let connect_timeout =
                timeout_option(details.timeout)?.unwrap_or(DEFAULT_CONNECT_TIMEOUT);
            let stream = connect_sync(&self.pipe_name, PipeScope::UserAccount, connect_timeout)
                .map_err(|e| map_io(e, details.timeout))?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "journal pipe not found"))?;
            Ok(Some(JournalPipeTransport {
                stream,
                buffers: LazyBuffers::new(
                    details.config.input_buffer_size(),
                    details.config.output_buffer_size(),
                ),
            }))
        }
    }

    #[derive(Debug)]
    pub(super) struct JournalPipeTransport {
        stream: SyncPipeStream,
        buffers: LazyBuffers,
    }

    impl Transport for JournalPipeTransport {
        fn buffers(&mut self) -> &mut dyn Buffers {
            &mut self.buffers
        }

        fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
            let bound = timeout_option(timeout)?;
            self.stream
                .write_all_with_timeout(&self.buffers.output()[..amount], bound)
                .map_err(|e| map_io(e, timeout))
        }

        fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
            let bound = timeout_option(timeout)?;
            let n = self
                .stream
                .read_with_timeout(self.buffers.input_append_buf(), bound)
                .map_err(|e| map_io(e, timeout))?;
            self.buffers.input_appended(n);
            Ok(n > 0)
        }

        fn is_open(&mut self) -> bool {
            false
        }
    }
}

/// The port the journal under this home directory publishes, or the default.
/// A journal's setup records its folder in the user config, and a running journal
/// records its port in that folder. Either can be absent; the identity check
/// decides what the answer on the port is.
pub fn published_port(home: &Path) -> u16 {
    read_published_port(home).unwrap_or(DEFAULT_JOURNAL_PORT)
}

fn read_published_port(home: &Path) -> Option<u16> {
    let journal = journal_folder(home);
    let text = std::fs::read_to_string(journal.join("health").join("convey.port")).ok()?;
    text.trim().parse().ok().filter(|port| *port != 0)
}

fn journal_folder(home: &Path) -> PathBuf {
    std::fs::read_to_string(home.join(".config").join("solstone").join("config.toml"))
        .ok()
        .and_then(|config| journal_from_config(&config))
        .unwrap_or_else(|| home.join("journal"))
}

/// Reads the top-level journal folder written by setup.
fn journal_from_config(config: &str) -> Option<PathBuf> {
    let document = config.parse::<toml_edit::Document<_>>().ok()?;
    let path = document.get("journal")?.as_str()?;
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "spl2")]
    #[test]
    fn local_reply_limit_includes_the_last_byte_and_bounds_decoded_data() {
        use std::io::{BufRead, BufReader, Write};
        let mut exact = ureq::Body::builder().data(vec![b'x'; 1024]);
        assert_eq!(read_invitation(&mut exact).unwrap().len(), 1024);
        let mut over = ureq::Body::builder().data(vec![b'x'; 1025]);
        assert!(read_invitation(&mut over).is_err());

        // A gzip member containing 1,025 copies of x.
        let gzip = [
            31, 139, 8, 0, 0, 0, 0, 0, 2, 3, 171, 168, 24, 5, 163, 96, 20, 140, 88, 0, 0, 145, 241,
            47, 88, 1, 4, 0, 0,
        ];
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let door = LocalJournalDoor::at_port(listener.local_addr().unwrap().port());
        let responder = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let reader = BufReader::new(&stream);
            for line in reader.lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",gzip.len()).unwrap();
            stream.write_all(&gzip).unwrap();
        });
        let mut response = door.agent.get(&door.base).call().unwrap();
        assert!(read_invitation(response.body_mut()).is_err());
        responder.join().unwrap();
    }

    #[test]
    fn a_published_port_is_read_through_the_setup_config() {
        let home = tempfile::tempdir().unwrap();
        let journal = home.path().join("a chosen folder");
        std::fs::create_dir_all(journal.join("health")).unwrap();
        std::fs::write(journal.join("health").join("convey.port"), "5016\n").unwrap();
        let config = home.path().join(".config").join("solstone");
        std::fs::create_dir_all(&config).unwrap();
        let path = journal.to_str().unwrap();
        let legacy_path = path.replace('\\', "\\\\").replace('"', "\\\"");
        for contents in [
            format!("journal = '{path}'\r\n"),
            format!("journal = \"{legacy_path}\"\n"),
        ] {
            std::fs::write(config.join("config.toml"), &contents).unwrap();
            assert_eq!(published_port(home.path()), 5016, "{contents:?}");
        }
    }

    #[test]
    fn the_setup_config_reads_the_top_level_journal_string() {
        assert_eq!(
            journal_from_config("journal = \"D:\\\\my \\\"journal\\\"\"\n"),
            Some(PathBuf::from("D:\\my \"journal\""))
        );
        assert_eq!(
            journal_from_config(
                "journal = 'D:\\my journal' # chosen folder\n[other]\njournal = 'ignored'\n"
            ),
            Some(PathBuf::from("D:\\my journal"))
        );
        assert_eq!(journal_from_config("[other]\njournal = 'ignored'\n"), None);
        assert_eq!(journal_from_config("journal = 'unterminated\n"), None);
        assert_eq!(journal_from_config("journal = ''\n"), None);
        assert_eq!(journal_from_config("journal = 5016\n"), None);
        assert_eq!(journal_from_config("other = \"x\"\n"), None);
    }

    #[test]
    fn the_default_folder_and_the_default_port_stand_in_for_what_is_missing() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(published_port(home.path()), DEFAULT_JOURNAL_PORT);
        let health = home.path().join("journal").join("health");
        std::fs::create_dir_all(&health).unwrap();
        std::fs::write(health.join("convey.port"), "5017").unwrap();
        assert_eq!(published_port(home.path()), 5017);
        std::fs::write(health.join("convey.port"), "not a port").unwrap();
        assert_eq!(published_port(home.path()), DEFAULT_JOURNAL_PORT);
    }

    #[test]
    fn socket_override_rejects_embedded_nul_and_non_utf8() {
        assert_eq!(
            LocalJournalDoor::validate_socket_override(OsStr::new("")).unwrap(),
            None
        );
        assert_eq!(
            LocalJournalDoor::validate_socket_override(OsStr::new(r"\\.\pipe\custom")).unwrap(),
            Some(r"\\.\pipe\custom".to_string())
        );
        assert_eq!(
            LocalJournalDoor::validate_socket_override(OsStr::new("\\\\.\\pipe\\bad\0pipe"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let invalid = OsStr::from_bytes(b"\\\\.\\pipe\\\xff");
            assert_eq!(
                LocalJournalDoor::validate_socket_override(invalid)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidInput
            );
        }
        #[cfg(windows)]
        {
            use std::ffi::OsString;
            use std::os::windows::ffi::OsStringExt;
            let invalid = OsString::from_wide(&[0xD800]);
            assert_eq!(
                LocalJournalDoor::validate_socket_override(&invalid)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }
}

#[cfg(all(test, feature = "transport-tests"))]
mod door_tests {
    use super::*;
    use crate::unknown_journals::mark_spec_for_jid;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    const INSTANCE: &str = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";
    const OTHER_INSTANCE: &str = "5dda9388-857e-41a7-b89e-dd990a9ee026";

    struct Fixture {
        port: u16,
        requests: Arc<Mutex<Vec<String>>>,
    }

    /// Answers each request in turn with `(status, head extras, body)`.
    fn serve(answers: Vec<(u16, String)>) -> Fixture {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for (status, body) in answers {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let n = stream.read(&mut chunk).unwrap_or(0);
                    request.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    let complete = text.find("\r\n\r\n").is_some_and(|end| {
                        let length = text[..end]
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().ok())?
                            })
                            .unwrap_or(0);
                        request.len() >= end + 4 + length
                    });
                    if n == 0 || complete {
                        break;
                    }
                }
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&request).to_string());
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        Fixture { port, requests }
    }

    fn identity_body(instance: &str) -> String {
        serde_json::json!({
            "committed": true,
            "instance_id": instance,
            "mark": mark_spec_for_jid(instance),
        })
        .to_string()
    }

    fn minted_body() -> String {
        serde_json::json!({
            "pair_link": "https://go.solstone.app/p#fixture",
            "ca_fingerprint": "ab".repeat(32),
        })
        .to_string()
    }

    #[test]
    fn a_committed_journal_is_found_with_its_own_mark() {
        let fixture = serve(vec![(200, identity_body(INSTANCE))]);
        let found = LocalJournalDoor::at_port(fixture.port).identify().unwrap();
        assert_eq!(found.instance_id, INSTANCE);
        assert_eq!(Some(found.mark), mark_spec_for_jid(INSTANCE));
    }

    #[test]
    fn anything_but_a_committed_journal_gets_no_offer() {
        let mut wrong_mark =
            serde_json::from_str::<serde_json::Value>(&identity_body(INSTANCE)).unwrap();
        wrong_mark["mark"]["words"][0] = "wrong".into();
        let cases = [
            (200, serde_json::json!({ "committed": false }).to_string()),
            (
                200,
                serde_json::json!({ "committed": false, "instance_id": INSTANCE, "mark": mark_spec_for_jid(INSTANCE) })
                    .to_string(),
            ),
            (200, wrong_mark.to_string()),
            (200, "<html>first run</html>".to_string()),
            (200, "{}".to_string()),
            (302, String::new()),
            (404, identity_body(INSTANCE)),
        ];
        for (status, body) in cases {
            let fixture = serve(vec![(status, body.clone())]);
            assert_eq!(
                LocalJournalDoor::at_port(fixture.port).identify(),
                None,
                "{status} {body}"
            );
        }
    }

    #[test]
    fn a_journal_found_once_still_gets_no_offer_when_its_answer_goes_wrong() {
        let good = serve(vec![(200, identity_body(INSTANCE))]);
        assert!(LocalJournalDoor::at_port(good.port).identify().is_some());
        let mut wrong_mark =
            serde_json::from_str::<serde_json::Value>(&identity_body(INSTANCE)).unwrap();
        wrong_mark["mark"]["words"][0] = "wrong".into();
        let bad = serve(vec![(200, wrong_mark.to_string())]);
        assert_eq!(LocalJournalDoor::at_port(bad.port).identify(), None);
        let uncommitted = serve(vec![(
            200,
            serde_json::json!({ "committed": false, "instance_id": INSTANCE, "mark": mark_spec_for_jid(INSTANCE) })
                .to_string(),
        )]);
        assert_eq!(LocalJournalDoor::at_port(uncommitted.port).identify(), None);
    }

    #[test]
    fn nothing_listening_gets_no_offer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert_eq!(LocalJournalDoor::at_port(port).identify(), None);
    }

    #[test]
    fn the_configured_journal_is_offered_and_mints_a_same_computer_link() {
        let fixture = serve(vec![
            (200, identity_body(INSTANCE)),
            (200, identity_body(INSTANCE)),
            (200, minted_body()),
            (200, identity_body(INSTANCE)),
        ]);
        let home = tempfile::tempdir().unwrap();
        let journal = home.path().join("chosen journal");
        let health = journal.join("health");
        let config = home.path().join(".config").join("solstone");
        std::fs::create_dir_all(&health).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(health.join("convey.port"), fixture.port.to_string()).unwrap();
        std::fs::write(
            config.join("config.toml"),
            format!("journal = '{}'\n", journal.display()),
        )
        .unwrap();

        let port = published_port(home.path());
        assert_eq!(port, fixture.port);
        let door = LocalJournalDoor::at_port(port);
        let found = door.identify().unwrap();
        assert_eq!(found.instance_id, INSTANCE);
        let minted = door.mint_link(&found.instance_id, "this pc").unwrap();
        assert_eq!(minted.ca_fingerprint, "ab".repeat(32));
        let requests = fixture.requests.lock().unwrap();
        assert!(requests[2].starts_with("POST /app/network/pair-start "));
        let (_, body) = requests[2].split_once("\r\n\r\n").unwrap();
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["same_machine"], true);
        assert_eq!(body["device_label"], "this pc");
    }

    #[test]
    fn a_different_journal_is_never_asked_to_mint() {
        let fixture = serve(vec![(200, identity_body(OTHER_INSTANCE))]);
        assert!(LocalJournalDoor::at_port(fixture.port)
            .mint_link(INSTANCE, "this pc")
            .is_err());
        assert_eq!(fixture.requests.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_journal_that_changed_during_the_mint_is_refused() {
        let fixture = serve(vec![
            (200, identity_body(INSTANCE)),
            (200, minted_body()),
            (200, identity_body(OTHER_INSTANCE)),
        ]);
        assert!(LocalJournalDoor::at_port(fixture.port)
            .mint_link(INSTANCE, "this pc")
            .is_err());
    }

    #[test]
    fn a_refused_mint_is_an_error() {
        let fixture = serve(vec![
            (200, identity_body(INSTANCE)),
            (409, serde_json::json!({"reason_code": "x"}).to_string()),
        ]);
        assert!(LocalJournalDoor::at_port(fixture.port)
            .mint_link(INSTANCE, "this pc")
            .is_err());
    }

    #[cfg(windows)]
    #[test]
    fn pipe_door_identifies_mints_and_honors_per_call_timeout_bounds() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        static PIPE_SEQ: AtomicU64 = AtomicU64::new(0);
        let pipe_name = format!(
            "{}test-door-{}-{}",
            platform_win::browser_pipe::account_pipe_name(JOURNAL_PIPE_PREFIX).unwrap(),
            std::process::id(),
            PIPE_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let answers = vec![
            (Duration::ZERO, 200u16, identity_body(INSTANCE)),
            (Duration::ZERO, 200u16, identity_body(INSTANCE)),
            // Slower than READ_BOUND (3 s), faster than MINT_BOUND (10 s) -> proves per-call timeout!
            (Duration::from_millis(3300), 200u16, minted_body()),
            (Duration::ZERO, 200u16, identity_body(INSTANCE)),
        ];
        let server_pipe = pipe_name.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let server_thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let mut listener = platform_win::browser_pipe::PipeListener::bind(&server_pipe).unwrap();
                ready_tx.send(()).unwrap();
                for (delay, status, body) in answers {
                    let mut stream = listener.accept().await.unwrap();
                    let mut req = Vec::new();
                    let mut chunk = [0u8; 4096];
                    loop {
                        let n = stream.read(&mut chunk).await.unwrap_or(0);
                        req.extend_from_slice(&chunk[..n]);
                        let text = String::from_utf8_lossy(&req);
                        let done = text.find("\r\n\r\n").is_some_and(|end| {
                            let len = text[..end]
                                .lines()
                                .find_map(|line| {
                                    let (k, v) = line.split_once(':')?;
                                    k.eq_ignore_ascii_case("content-length")
                                        .then(|| v.trim().parse::<usize>().ok())?
                                })
                                .unwrap_or(0);
                            req.len() >= end + 4 + len
                        });
                        if n == 0 || done {
                            break;
                        }
                    }
                    if !delay.is_zero() {
                        tokio::time::sleep(delay).await;
                    }
                    let head = format!(
                        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(body.as_bytes()).await;
                    let _ = stream.flush().await;
                }
            });
        });
        ready_rx.recv().unwrap();

        let door = LocalJournalDoor::at_pipe(&pipe_name);
        let found = door.identify().expect("journal identified over pipe");
        assert_eq!(found.instance_id, INSTANCE);
        let minted = door
            .mint_link(&found.instance_id, "this pc")
            .expect("mint_link should honor 10 s MINT_BOUND beyond 3 s READ_BOUND");
        assert_eq!(minted.ca_fingerprint, "ab".repeat(32));
        server_thread.join().unwrap();

        // Absent pipe maps cleanly to no offer (NotFound).
        let absent = format!("{pipe_name}-absent");
        assert_eq!(LocalJournalDoor::at_pipe(absent).identify(), None);

        // Embedded NUL fails closed with InvalidInput.
        let invalid = format!("{pipe_name}\0bad");
        assert!(LocalJournalDoor::at_pipe(invalid).read_identity().is_err());
    }
}
