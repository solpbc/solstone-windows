// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! File requests reuse the shared bridge's credit-bounded streaming engine.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use spl_core::bridge::BridgeNames;
use spl_core::http::{self, HttpResponse};
use spl_transport::journal_bridge::{
    self, BootstrapMode, BridgePolicy, CarrierOpener, JournalBridgeConfig,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::ordinary_request::OrdinaryRequest;
use crate::{ObserverClient, RouteError, TransportError};

pub const REQUEST_BODY_LIMIT: u64 = 4 * 1024 * 1024 * 1024 + 1024 * 1024;
pub const UPLOAD_BRIDGE_MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const RESPONSE_CAP: usize = 64 * 1024;
const HEAD_CAP: usize = 16 * 1024;
// A moving upload has no total deadline. A stalled local exchange is bounded.
const IDLE: Duration = Duration::from_secs(300);

struct Opener(Arc<ObserverClient>);

#[cfg(all(test, feature = "spl2"))]
pub(crate) fn check_proxy_headers_for_test(
    client: Arc<ObserverClient>,
) -> Result<Vec<(String, String)>, spl_transport::TransportError> {
    Opener(client).proxy_headers(&[])
}

impl CarrierOpener for Opener {
    fn proxy_headers(
        &self,
        headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, spl_transport::TransportError> {
        if self.0.keyed_relay().is_some() && !self.0.keyed_current() {
            return Err(spl_transport::TransportError::NoEndpoint);
        }
        Ok(self.0.proxy_headers(headers))
    }

    fn dial_carrier(
        &self,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<spl_transport::DialedCarrier, spl_transport::TransportError>>
                + Send
                + '_,
        >,
    > {
        Box::pin(async move {
            if !self.0.gate_open() || self.0.refusal_stop().is_some() {
                return Err(spl_transport::TransportError::NoEndpoint);
            }
            self.0
                .open_carrier(self.0.operation_observer())
                .await
                .map_err(|error| match error {
                    spl_transport::CarrierOpenError::Transport(error) => error,
                    _ => spl_transport::TransportError::NoEndpoint,
                })
        })
    }
}

struct BridgeGuard(Option<journal_bridge::JournalBridgeHandle>);
impl Drop for BridgeGuard {
    fn drop(&mut self) {
        if let Some(bridge) = self.0.take() {
            bridge.begin_shutdown();
        }
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

async fn progress<T>(work: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(IDLE, work)
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "file request stalled"))?
}

/// The reader never advances more than one fixed-size chunk ahead of writes.
async fn upload<W: AsyncWrite + Unpin, R: AsyncRead + Unpin>(
    mut write: W,
    mut body: R,
    length: u64,
    activity: tokio::sync::watch::Sender<()>,
) -> io::Result<()> {
    let mut remaining = length;
    let mut chunk = vec![0u8; 64 * 1024];
    while remaining != 0 {
        let want = usize::try_from(remaining.min(chunk.len() as u64)).expect("bounded chunk");
        let n = progress(body.read(&mut chunk[..want])).await?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "short file request body",
            ));
        }
        let mut pending = &chunk[..n];
        while !pending.is_empty() {
            let written = progress(write.write(pending)).await?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            pending = &pending[written..];
            activity.send_replace(());
        }
        remaining -= n as u64;
    }
    progress(write.flush()).await
}

async fn response<R: AsyncRead + Unpin>(
    mut read: R,
    mut activity: tokio::sync::watch::Receiver<()>,
    cap: usize,
) -> Result<HttpResponse, TransportError> {
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; 8192];
    loop {
        let n = tokio::select! {
            result = read.read(&mut chunk) => result?,
            _ = tokio::time::sleep(IDLE) => return Err(io::Error::new(io::ErrorKind::TimedOut, "file request stalled").into()),
            _ = activity.changed(), if activity.has_changed().is_ok() => continue,
        };
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n]);
        let split = bytes.windows(4).position(|s| s == b"\r\n\r\n");
        if let Some(split) = split {
            if split > HEAD_CAP || bytes.len() - split - 4 > cap {
                return Err(invalid("file response exceeds limit").into());
            }
            let (_, headers) = http::parse_head(&bytes[..split])?;
            if headers.iter().any(|(name, value)| {
                name == "content-length" && value.parse::<usize>().is_ok_and(|n| n > cap)
            }) {
                return Err(invalid("file response exceeds limit").into());
            }
        } else if bytes.len() > HEAD_CAP {
            return Err(invalid("file response head exceeds limit").into());
        }
    }
    let parsed = http::parse_response(&bytes)?;
    if parsed.body.len() > cap {
        return Err(invalid("file response exceeds limit").into());
    }
    Ok(parsed)
}

async fn exchange_request<R: AsyncRead + Unpin>(
    stream: tokio::net::TcpStream,
    head: &[u8],
    body: R,
    length: u64,
) -> Result<HttpResponse, TransportError> {
    exchange(stream, head, body, length, RESPONSE_CAP).await
}

pub(crate) async fn exchange<S: AsyncRead + AsyncWrite + Unpin, R: AsyncRead + Unpin>(
    mut stream: S,
    head: &[u8],
    body: R,
    length: u64,
    cap: usize,
) -> Result<HttpResponse, TransportError> {
    progress(stream.write_all(head)).await?;
    let (read, mut write) = tokio::io::split(stream);
    let (activity, progress_rx) = tokio::sync::watch::channel(());
    // Keep the TCP writer alive while a credit-bound bridge drains queued bytes.
    let send = upload(&mut write, body, length, activity);
    let receive = response(read, progress_rx, cap);
    tokio::pin!(send, receive);
    tokio::select! {
        biased;
        answer = &mut receive => answer,
        sent = &mut send => {
            // An early journal refusal can close the local writer first.
            // Read its bounded answer before judging a broken pipe.
            if let Err(error) = &sent {
                if !matches!(error.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset) {
                    return Err(io::Error::new(error.kind(), "file upload failed").into());
                }
            }
            match receive.await {
                Ok(answer) => Ok(answer),
                Err(error) => { sent?; Err(error) }
            }
        }
    }
}

pub(crate) async fn post<R: AsyncRead + Unpin>(
    client: Arc<ObserverClient>,
    route: OrdinaryRequest,
    content_type: &str,
    body: R,
    length: u64,
) -> Result<HttpResponse, RouteError> {
    if !client.gate_open() {
        return Err(RouteError::AwaitingConfirmation);
    }
    if let Some(stop) = client.refusal_stop() {
        return Err(RouteError::Transport(crate::pairing::map_shared_error(
            stop.error(),
        )));
    }
    if length > REQUEST_BODY_LIMIT {
        return Err(RouteError::Transport(
            invalid("file request exceeds journal limit").into(),
        ));
    }
    let spec = route.spec();
    let allowed_path = spec.path_pattern;
    let bridge = journal_bridge::start(JournalBridgeConfig {
        opener: Arc::new(Opener(client.clone())),
        bridge_names: BridgeNames {
            capability_cookie_name: observer_pl::CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: observer_pl::UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: observer_pl::OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: observer_pl::PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        },
        endpoint_hosts: Vec::new(),
        policy: BridgePolicy {
            bootstrap_mode: BootstrapMode::OneTimeToken,
            max_request_body_bytes: REQUEST_BODY_LIMIT as usize,
            stream_response: Arc::new(|_| true),
            local_response: Arc::new(move |head, _| {
                if head.method == spec.method && head.target == allowed_path {
                    None
                } else {
                    Some(journal_bridge::LocalResponse {
                        status: 403,
                        content_type: "text/plain".into(),
                        body: Vec::new(),
                    })
                }
            }),
            ..Default::default()
        },
    })
    .await
    .map_err(|_| RouteError::Transport(TransportError::NoEndpoint))?;
    let port = bridge.port();
    let cookie = bridge.capability_cookie().expect("capability enabled");
    let cookie = cookie.split(';').next().expect("capability cookie");
    let headers = vec![
        ("Content-Type".into(), content_type.into()),
        ("Cookie".into(), cookie.into()),
    ];
    let head = http::build_request_head_with_host(
        spec.method,
        allowed_path,
        &format!("127.0.0.1:{port}"),
        &headers,
        length as usize,
    );
    let mut guard = BridgeGuard(Some(bridge));
    let exchange = async {
        let stream = progress(tokio::net::TcpStream::connect(("127.0.0.1", port))).await?;
        exchange_request(stream, &head, body, length).await
    }
    .await;
    let bridge = guard.0.take().expect("bridge alive");
    // A local HTTP failure can arrive before the bridge publishes its TLS
    // refusal. Classify the quiescent status after every request task has ended.
    let status = bridge.shutdown_and_wait().await;
    let stop = client.note_streamed_attempt(&status, exchange.is_ok());
    if let Some(stop) = stop {
        return Err(RouteError::Transport(crate::pairing::map_shared_error(
            stop.error(),
        )));
    }
    exchange.map_err(RouteError::Transport)
}

/// One `GET` of a tile package resource larger than an assembled request
/// carries, through the same credit-bounded bridge. The bridge answers only
/// this exact path; the body is bounded by `cap`.
pub(crate) async fn get(
    client: Arc<ObserverClient>,
    path: &str,
    cap: usize,
) -> Result<HttpResponse, RouteError> {
    if !client.gate_open() {
        return Err(RouteError::AwaitingConfirmation);
    }
    if let Some(stop) = client.refusal_stop() {
        return Err(RouteError::Transport(crate::pairing::map_shared_error(
            stop.error(),
        )));
    }
    let allowed_path = path.to_owned();
    if !allowed_path.starts_with("/app/tiles/api/blobs/") {
        return Err(RouteError::Transport(invalid("not a tile resource").into()));
    }
    let bridge = journal_bridge::start(JournalBridgeConfig {
        opener: Arc::new(Opener(client.clone())),
        bridge_names: BridgeNames {
            capability_cookie_name: observer_pl::CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: observer_pl::UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: observer_pl::OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: observer_pl::PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        },
        endpoint_hosts: Vec::new(),
        policy: BridgePolicy {
            bootstrap_mode: BootstrapMode::OneTimeToken,
            stream_response: Arc::new(|_| true),
            local_response: Arc::new(move |head, _| {
                if head.method == "GET" && head.target == allowed_path {
                    None
                } else {
                    Some(journal_bridge::LocalResponse {
                        status: 403,
                        content_type: "text/plain".into(),
                        body: Vec::new(),
                    })
                }
            }),
            ..Default::default()
        },
    })
    .await
    .map_err(|_| RouteError::Transport(TransportError::NoEndpoint))?;
    let port = bridge.port();
    let cookie = bridge.capability_cookie().expect("capability enabled");
    let cookie = cookie.split(';').next().expect("capability cookie");
    let headers = vec![
        ("Accept".into(), "application/octet-stream".into()),
        ("Cookie".into(), cookie.into()),
        ("Connection".into(), "close".into()),
    ];
    let head =
        http::build_request_head_with_host("GET", path, &format!("127.0.0.1:{port}"), &headers, 0);
    let mut guard = BridgeGuard(Some(bridge));
    let exchange = async {
        let mut stream = progress(tokio::net::TcpStream::connect(("127.0.0.1", port))).await?;
        progress(stream.write_all(&head)).await?;
        let (_activity, idle) = tokio::sync::watch::channel(());
        response(stream, idle, cap).await
    }
    .await;
    let bridge = guard.0.take().expect("bridge alive");
    let status = bridge.shutdown_and_wait().await;
    let stop = client.note_streamed_attempt(&status, exchange.is_ok());
    if let Some(stop) = stop {
        return Err(RouteError::Transport(crate::pairing::map_shared_error(
            stop.error(),
        )));
    }
    exchange.map_err(RouteError::Transport)
}

pub(crate) fn is_valid_upload_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn allowed_upload_route(method: &str, target: &str) -> bool {
    if method == "POST" && target == "/app/import/api/uploads" {
        return true;
    }
    let Some(rest) = target.strip_prefix("/app/import/api/uploads/") else {
        return false;
    };
    match method {
        "GET" | "DELETE" => is_valid_upload_id(rest),
        "POST" => rest.strip_suffix("/commit").is_some_and(is_valid_upload_id),
        "PUT" => {
            let Some((id, offset)) = rest.split_once("?offset=") else {
                return false;
            };
            is_valid_upload_id(id)
                && !offset.is_empty()
                && offset.bytes().all(|byte| byte.is_ascii_digit())
                && offset.parse::<u64>().is_ok()
        }
        _ => false,
    }
}

/// Persistent single-carrier bridge for a resumable upload session.
///
/// Reuses one mTLS/relay carrier across session creation, sequential chunks,
/// offset resyncs, commit, and cancellation. Tears down cleanly on drop,
/// network failure, or TLS refusal.
pub(crate) struct UploadSession {
    client: Arc<ObserverClient>,
    port: u16,
    cookie: String,
    guard: BridgeGuard,
    had_ok: bool,
}

impl UploadSession {
    pub(crate) async fn open(client: Arc<ObserverClient>) -> Result<Self, RouteError> {
        if !client.gate_open() {
            return Err(RouteError::AwaitingConfirmation);
        }
        if let Some(stop) = client.refusal_stop() {
            return Err(RouteError::Transport(crate::pairing::map_shared_error(
                stop.error(),
            )));
        }
        let bridge = journal_bridge::start(JournalBridgeConfig {
            opener: Arc::new(Opener(client.clone())),
            bridge_names: BridgeNames {
                capability_cookie_name: observer_pl::CAP_COOKIE_NAME.into(),
                upstream_cookie_prefix: observer_pl::UPSTREAM_COOKIE_PREFIX.into(),
                observer_header_name: observer_pl::OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
                protocol_version_header_name: observer_pl::PROTOCOL_VERSION_HEADER
                    .to_ascii_lowercase(),
            },
            endpoint_hosts: Vec::new(),
            policy: BridgePolicy {
                bootstrap_mode: BootstrapMode::OneTimeToken,
                max_request_body_bytes: UPLOAD_BRIDGE_MAX_BODY_BYTES,
                stream_response: Arc::new(|_| true),
                local_response: Arc::new(|head, _| {
                    if allowed_upload_route(&head.method, &head.target) {
                        None
                    } else {
                        Some(journal_bridge::LocalResponse {
                            status: 403,
                            content_type: "text/plain".into(),
                            body: Vec::new(),
                        })
                    }
                }),
                ..Default::default()
            },
        })
        .await
        .map_err(|_| RouteError::Transport(TransportError::NoEndpoint))?;
        let port = bridge.port();
        let cookie = bridge
            .capability_cookie()
            .expect("capability enabled")
            .split(';')
            .next()
            .expect("capability cookie")
            .to_owned();
        Ok(Self {
            client,
            port,
            cookie,
            guard: BridgeGuard(Some(bridge)),
            had_ok: false,
        })
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.guard.0.is_some()
    }

    pub(crate) async fn send<R: AsyncRead + Unpin>(
        &mut self,
        method: &str,
        target: &str,
        extra_headers: &[(String, String)],
        body: R,
        length: u64,
    ) -> Result<HttpResponse, RouteError> {
        if !self.client.gate_open() {
            return Err(RouteError::AwaitingConfirmation);
        }
        if let Some(stop) = self.client.refusal_stop() {
            return Err(RouteError::Transport(crate::pairing::map_shared_error(
                stop.error(),
            )));
        }
        if !allowed_upload_route(method, target) {
            return Err(RouteError::Transport(
                invalid("disallowed upload route").into(),
            ));
        }
        if length > UPLOAD_BRIDGE_MAX_BODY_BYTES as u64 {
            return Err(RouteError::Transport(
                invalid("upload chunk exceeds bridge limit").into(),
            ));
        }
        if self.guard.0.is_none() {
            return Err(RouteError::Transport(TransportError::NoEndpoint));
        }
        let mut headers = Vec::with_capacity(extra_headers.len() + 1);
        headers.extend(extra_headers.iter().cloned());
        headers.push(("Cookie".into(), self.cookie.clone()));
        let head = http::build_request_head_with_host(
            method,
            target,
            &format!("127.0.0.1:{}", self.port),
            &headers,
            length as usize,
        );
        let exchange = async {
            let stream = progress(tokio::net::TcpStream::connect(("127.0.0.1", self.port)))
                .await
                .map_err(|error| {
                    // A listener timeout occurs before any request bytes can leave the app.
                    if error.kind() == io::ErrorKind::TimedOut {
                        TransportError::NoEndpoint
                    } else {
                        error.into()
                    }
                })?;
            exchange_request(stream, &head, body, length).await
        }
        .await;

        let should_teardown = match &exchange {
            Err(_) => true,
            Ok(resp) if resp.status == 502 => true,
            Ok(_) => self
                .guard
                .0
                .as_ref()
                .is_some_and(|bridge| bridge.status().last_failure.is_some()),
        };
        if should_teardown {
            if let Some(bridge) = self.guard.0.take() {
                let status = bridge.shutdown_and_wait().await;
                let stop = self.client.note_streamed_attempt(
                    &status,
                    exchange.is_ok() && !matches!(&exchange, Ok(r) if r.status == 502),
                );
                if let Some(stop) = stop {
                    return Err(RouteError::Transport(crate::pairing::map_shared_error(
                        stop.error(),
                    )));
                }
            }
            return exchange.map_err(RouteError::Transport);
        }

        self.had_ok = true;
        if let Some(bridge) = self.guard.0.as_ref() {
            let status = bridge.status();
            let _ = self.client.note_streamed_attempt(&status, true);
        }
        exchange.map_err(RouteError::Transport)
    }

    pub(crate) async fn close(mut self) {
        if let Some(bridge) = self.guard.0.take() {
            let status = bridge.shutdown_and_wait().await;
            let _ = self.client.note_streamed_attempt(&status, self.had_ok);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll};
    use tokio::io::ReadBuf;

    #[tokio::test]
    async fn request_writer_stays_open_until_the_response_finishes() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let head = b"POST /app/import/api/save HTTP/1.1\r\nContent-Length: 4\r\n\r\n";
        let server = tokio::spawn(async move {
            let (mut peer, _) = listener.accept().await.unwrap();
            let mut request = vec![0; head.len() + 4];
            peer.read_exact(&mut request).await.unwrap();
            assert_eq!(&request[head.len()..], b"held");
            let mut extra = [0];
            let kept_open = tokio::time::timeout(Duration::from_millis(100), peer.read(&mut extra))
                .await
                .is_err();
            peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .await
                .unwrap();
            kept_open
        });
        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let answer = exchange_request(stream, head, b"held".as_slice(), 4)
            .await
            .unwrap();
        assert_eq!(answer.status, 200);
        assert!(
            server.await.unwrap(),
            "request writer closed before the delayed response"
        );
    }

    struct PatternReader {
        left: usize,
        read: Arc<AtomicUsize>,
    }
    impl AsyncRead for PatternReader {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buffer: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            let count = buffer.remaining().min(self.left);
            let offset = self.read.fetch_add(count, Ordering::SeqCst);
            for i in 0..count {
                buffer.put_slice(&[((offset + i) % 251) as u8]);
            }
            self.left -= count;
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn a_backpressured_upload_reads_only_one_chunk_and_preserves_every_byte() {
        let count = 3 * 1024 * 1024 + 17;
        let read = Arc::new(AtomicUsize::new(0));
        let source = PatternReader {
            left: count,
            read: read.clone(),
        };
        let (write, mut peer) = tokio::io::duplex(64);
        let (activity, _) = tokio::sync::watch::channel(());
        let task = tokio::spawn(upload(write, source, count as u64, activity));
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(read.load(Ordering::SeqCst) <= 64 * 1024);
        let mut bytes = Vec::new();
        peer.read_to_end(&mut bytes).await.unwrap();
        task.await.unwrap().unwrap();
        assert_eq!(bytes.len(), count);
        assert!(bytes.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
    }

    #[tokio::test]
    async fn a_short_body_is_an_error() {
        let (write, mut peer) = tokio::io::duplex(64);
        let (activity, _) = tokio::sync::watch::channel(());
        let (sent, _) = tokio::join!(upload(write, &b"short"[..], 6, activity), async {
            let mut bytes = Vec::new();
            peer.read_to_end(&mut bytes).await.unwrap();
        });
        assert_eq!(sent.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }

    #[tokio::test]
    async fn oversized_declared_and_close_delimited_answers_stop_at_the_cap() {
        for head in [
            "HTTP/1.1 200 OK\r\nContent-Length: 10000000\r\n\r\n",
            "HTTP/1.1 200 OK\r\n\r\n",
        ] {
            let mut bytes = head.as_bytes().to_vec();
            bytes.resize(2 * RESPONSE_CAP, b'x');
            let (_, activity) = tokio::sync::watch::channel(());
            assert!(response(bytes.as_slice(), activity, RESPONSE_CAP)
                .await
                .is_err());
        }
    }

    #[tokio::test]
    async fn a_large_tile_resource_reads_whole_up_to_its_own_cap_and_no_further() {
        let cap = 8 * 1024 * 1024;
        let body = vec![b'z'; 5 * 1024 * 1024];
        let mut bytes =
            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
        bytes.extend_from_slice(&body);
        let (_keep, activity) = tokio::sync::watch::channel(());
        let parsed = response(bytes.as_slice(), activity, cap).await.unwrap();
        assert_eq!(parsed.body, body);
        let (_keep, activity) = tokio::sync::watch::channel(());
        assert!(response(bytes.as_slice(), activity, body.len() - 1)
            .await
            .is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn part_writes_keep_a_backpressured_file_request_moving() {
        let (writer, mut reader) = tokio::io::duplex(16 * 1024);
        let (mut reply, response_reader) = tokio::io::duplex(256);
        let (activity, rx) = tokio::sync::watch::channel(());
        let bytes = vec![b'q'; 64 * 1024];
        let peer = async {
            let mut received = Vec::new();
            let mut chunk = [0; 16 * 1024];
            while received.len() < bytes.len() {
                tokio::time::sleep(Duration::from_secs(110)).await;
                let count = reader.read(&mut chunk).await.unwrap();
                assert!(count > 0);
                received.extend_from_slice(&chunk[..count]);
            }
            reply
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await
                .unwrap();
            drop(reply);
            received
        };
        let start = tokio::time::Instant::now();
        let (sent, answer, received) = tokio::join!(
            upload(writer, &bytes[..], bytes.len() as u64, activity),
            response(response_reader, rx, RESPONSE_CAP),
            peer
        );
        sent.unwrap();
        assert_eq!(answer.unwrap().status, 200);
        assert_eq!(received, bytes);
        assert!(start.elapsed() > IDLE);
    }

    #[tokio::test(start_paused = true)]
    async fn a_stopped_writer_still_expires_at_the_idle_deadline() {
        let (writer, _stopped_reader) = tokio::io::duplex(1);
        let (activity, _) = tokio::sync::watch::channel(());
        let start = tokio::time::Instant::now();
        let failure = upload(writer, &b"xy"[..], 2, activity).await.unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() >= IDLE);
    }

    #[tokio::test(start_paused = true)]
    async fn upload_progress_keeps_a_slow_response_wait_alive() {
        let (mut peer, read) = tokio::io::duplex(1024);
        let (activity, rx) = tokio::sync::watch::channel(());
        let task = tokio::spawn(response(read, rx, RESPONSE_CAP));
        for _ in 0..5 {
            tokio::time::advance(Duration::from_secs(200)).await;
            activity.send_replace(());
            tokio::task::yield_now().await;
            assert!(!task.is_finished());
        }
        peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .await
            .unwrap();
        drop(peer);
        assert_eq!(task.await.unwrap().unwrap().body, b"ok");
    }

    #[test]
    fn allowed_upload_route_enforces_exact_protocol_paths() {
        assert!(allowed_upload_route("POST", "/app/import/api/uploads"));
        assert!(allowed_upload_route(
            "GET",
            "/app/import/api/uploads/550e8400-e29b-41d4-a716-446655440000"
        ));
        assert!(allowed_upload_route(
            "DELETE",
            "/app/import/api/uploads/550e8400-e29b-41d4-a716-446655440000"
        ));
        assert!(allowed_upload_route(
            "POST",
            "/app/import/api/uploads/550e8400-e29b-41d4-a716-446655440000/commit"
        ));
        assert!(allowed_upload_route(
            "PUT",
            "/app/import/api/uploads/550e8400-e29b-41d4-a716-446655440000?offset=4194304"
        ));
        assert!(!allowed_upload_route("GET", "/app/import/api/uploads"));
        assert!(!allowed_upload_route(
            "PUT",
            "/app/import/api/uploads/abc-123"
        ));
        assert!(!allowed_upload_route(
            "PUT",
            "/app/import/api/uploads/abc-123?offset=-1"
        ));
        assert!(!allowed_upload_route(
            "PUT",
            "/app/import/api/uploads/abc-123?offset=0&extra=1"
        ));
        assert!(!allowed_upload_route(
            "GET",
            "/app/import/api/uploads/../status"
        ));
        assert!(!allowed_upload_route("POST", "/app/import/api/start"));
    }

    #[test]
    fn streamed_futures_stay_small_for_windows_stacks() {
        fn assert_small<F: Future>(name: &str, f: F) {
            let size = std::mem::size_of_val(&f);
            assert!(
                size <= 4096,
                "{name} future is {size} bytes; keep large I/O buffers on the heap so Windows 1 MiB stacks cannot overflow"
            );
        }
        let (write, read) = tokio::io::duplex(64);
        let (tx, rx) = tokio::sync::watch::channel(());
        assert_small("upload", upload(write, &b""[..], 0, tx));
        assert_small("response", response(read, rx, RESPONSE_CAP));
    }
}
