// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Mock journal for the native journal-window live validation.
//!
//! Operator-facing harness only: it emits a paired state for the app, accepts real
//! PL/TLS carriers, serves a tiny dashboard, and records request provenance.

use std::collections::HashMap;
use std::error::Error;
use std::fs::{File, OpenOptions};
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use pl_transport_win::credential::{Credential, EndpointAddr, PairedState};
use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_WINDOW};
use spl_core::mux::INITIAL_WINDOW;
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio_rustls::TlsAcceptor;

const DEFAULT_MARKER: &str = "SOLSTONE_JOURNAL_WINDOW_LIVE_MARKER";

#[derive(Debug)]
struct Args {
    pairing_out: PathBuf,
    transcript: PathBuf,
    ready_file: PathBuf,
    marker: String,
}

#[derive(Debug)]
struct RequestHead {
    method: String,
    path: String,
    has_observer_header: bool,
    has_authorization: bool,
    body: Vec<u8>,
}

#[derive(Debug, Default)]
struct MockCustody {
    segment: Option<MockSegment>,
}

#[derive(Debug, Clone)]
struct MockSegment {
    day: String,
    key: String,
    files: Vec<MockFile>,
}

#[derive(Debug, Clone)]
struct MockFile {
    submitted_name: String,
    size: u64,
    sha256: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse()?;
    ensure_parent(&args.pairing_out)?;
    ensure_parent(&args.transcript)?;
    ensure_parent(&args.ready_file)?;

    let transcript = Arc::new(Mutex::new(
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&args.transcript)?,
    ));

    let (cert, key) = self_signed()?;
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)?));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();

    let paired = PairedState {
        credential: Some(observer_credential(pin, port)?),
        ..Default::default()
    };
    paired.save(&args.pairing_out)?;
    let answer_path = pl_transport_win::answer::answer_path(&args.pairing_out);
    let digest = paired
        .credential
        .as_ref()
        .map(|c| pl_transport_win::ack::JournalIdentity::from_credential(c).client_cert_sha256)
        .unwrap_or_default();
    let ans = pl_transport_win::answer::AnswerState {
        confirmed: digest,
        rejected: String::new(),
    };
    pl_transport_win::answer::write_answer(&answer_path, &ans)?;
    write_ready_file(&args.ready_file, port, &args.marker)?;
    println!(
        "MOCK_JOURNAL_READY port={} pairing={} transcript={}",
        port,
        args.pairing_out.display(),
        args.transcript.display()
    );
    std::io::stdout().flush()?;

    let carrier_index = Arc::new(AtomicUsize::new(0));
    let custody = Arc::new(StdMutex::new(MockCustody::default()));
    loop {
        let (tcp, _) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let transcript = transcript.clone();
        let custody = custody.clone();
        let marker = args.marker.clone();
        let index = carrier_index.fetch_add(1, Ordering::SeqCst) + 1;
        tokio::spawn(async move {
            if let Err(error) =
                serve_carrier(index, tcp, acceptor, transcript, custody, marker).await
            {
                eprintln!("mock carrier {index} exited: {error}");
            }
        });
    }
}

async fn serve_carrier(
    carrier_index: usize,
    tcp: tokio::net::TcpStream,
    acceptor: TlsAcceptor,
    transcript: Arc<Mutex<File>>,
    custody: Arc<StdMutex<MockCustody>>,
    marker: String,
) -> Result<(), Box<dyn Error>> {
    let tls = acceptor.accept(tcp).await?;
    let (mut read, mut write) = tokio::io::split(tls);
    let mut decoder = FrameDecoder::new();
    let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
    let mut buf = [0u8; 4096];

    loop {
        let n = read.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain()? {
            if let Some(pong) = frame.control_pong() {
                write.write_all(&pong.encode()?).await?;
                write.flush().await?;
                continue;
            }

            if frame.flags & FLAG_DATA != 0 {
                requests
                    .entry(frame.stream_id)
                    .or_default()
                    .extend_from_slice(&frame.payload);
                write_window(&mut write, frame.stream_id).await?;
            }

            if frame.flags & FLAG_CLOSE != 0 {
                let bytes = requests.remove(&frame.stream_id).unwrap_or_default();
                let request = parse_request(&bytes);
                append_transcript(&transcript, carrier_index, frame.stream_id, &request).await?;
                write_http_response(&mut write, frame.stream_id, &request, &custody, &marker)
                    .await?;
            }
        }
    }

    Ok(())
}

async fn write_window<W>(write: &mut W, stream_id: u32) -> Result<(), Box<dyn Error>>
where
    W: AsyncWrite + Unpin,
{
    let frame = Frame::new(
        stream_id,
        FLAG_WINDOW,
        (INITIAL_WINDOW as u32).to_be_bytes().to_vec(),
    );
    write.write_all(&frame.encode()?).await?;
    write.flush().await?;
    Ok(())
}

async fn write_http_response<W>(
    write: &mut W,
    stream_id: u32,
    request: &RequestHead,
    custody: &Arc<StdMutex<MockCustody>>,
    marker: &str,
) -> Result<(), Box<dyn Error>>
where
    W: AsyncWrite + Unpin,
{
    let (status, content_type, body) = response_body(request, custody, marker);
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    write.write_all(&frame.encode()?).await?;
    write.flush().await?;
    Ok(())
}

fn response_body(
    request: &RequestHead,
    custody: &Arc<StdMutex<MockCustody>>,
    marker: &str,
) -> (&'static str, &'static str, String) {
    let path = request.path.as_str();
    match path {
        "/" => (
            "200 OK",
            "text/html; charset=utf-8",
            format!(
                "<!doctype html><meta charset=\"utf-8\"><title>mock journal</title><link rel=\"stylesheet\" href=\"/asset-a\"><script src=\"/asset-b\"></script><main style=\"font: 28px sans-serif; padding: 48px\">{marker}</main>"
            ),
        ),
        "/asset-a" => (
            "200 OK",
            "text/css; charset=utf-8",
            format!("body::after {{ content: \"{marker}\"; display: none; }}"),
        ),
        "/asset-b" => (
            "200 OK",
            "application/javascript; charset=utf-8",
            format!("window.__SOLSTONE_MOCK_MARKER = {:?};", marker),
        ),
        observer_pl::paths::INGEST => match parse_ingest_multipart(&request.body) {
            Ok(segment) => {
                custody.lock().expect("mock custody lock").segment = Some(segment.clone());
                (
                    "200 OK",
                    "application/json",
                    serde_json::json!({"status": "ok", "segment": segment.key}).to_string(),
                )
            }
            Err(reason) => (
                "400 Bad Request",
                "application/json",
                serde_json::json!({"reason_code": "multipart_malformed", "detail": reason}).to_string(),
            ),
        },
        observer_pl::paths::INGEST_MANIFEST => {
            let guard = custody.lock().expect("mock custody lock");
            let days = guard.segment.as_ref().map_or_else(serde_json::Map::new, |segment| {
                let mut days = serde_json::Map::new();
                days.insert(segment.day.clone(), serde_json::json!({"segments": 1}));
                days
            });
            ("200 OK", "application/json", serde_json::json!({"days": days}).to_string())
        }
        _ if path.starts_with(&format!("{}/", observer_pl::paths::INGEST_MANIFEST)) => {
            let day = path.trim_start_matches(observer_pl::paths::INGEST_MANIFEST).trim_start_matches('/');
            let guard = custody.lock().expect("mock custody lock");
            let Some(segment) = guard.segment.as_ref().filter(|segment| segment.day == day) else {
                return ("404 Not Found", "application/json", "{}".to_string());
            };
            let files = mock_files_json(&segment.files);
            let mut segments = serde_json::Map::new();
            segments.insert(segment.key.clone(), serde_json::json!({"files": files}));
            (
                "200 OK",
                "application/json",
                serde_json::json!({"version": 3, "day": day, "segments": segments}).to_string(),
            )
        }
        _ if path.starts_with(&format!("{}/", observer_pl::paths::INGEST_SEGMENTS)) => {
            let day = path.trim_start_matches(observer_pl::paths::INGEST_SEGMENTS).trim_start_matches('/');
            let guard = custody.lock().expect("mock custody lock");
            let items = guard.segment.as_ref().filter(|segment| segment.day == day).map_or_else(Vec::new, |segment| {
                vec![serde_json::json!({"key": segment.key, "observed": true, "files": mock_files_json(&segment.files)})]
            });
            let total = items.len();
            ("200 OK", "application/json", serde_json::json!({"items": items, "total": total, "protocol_version": 3}).to_string())
        }
        _ => ("200 OK", "text/plain; charset=utf-8", "ok".to_string()),
    }
}

fn mock_files_json(files: &[MockFile]) -> Vec<serde_json::Value> {
    files
        .iter()
        .map(|file| {
            serde_json::json!({
                "name": file.submitted_name.clone(),
                "size": file.size,
                "sha256": file.sha256.clone(),
                "status": "present",
            })
        })
        .collect()
}

#[derive(serde::Deserialize)]
struct UploadEnvelope {
    day: String,
    segment: String,
    files: Vec<UploadEnvelopeFile>,
}

#[derive(serde::Deserialize)]
struct UploadEnvelopeFile {
    submitted: String,
}

fn parse_ingest_multipart(bytes: &[u8]) -> Result<MockSegment, String> {
    let (_, body) = split_once_bytes(bytes, b"\r\n\r\n").ok_or("missing HTTP body")?;
    if !body.starts_with(b"--") {
        return Err("missing multipart opening boundary".to_string());
    }
    let boundary_end = find_bytes(body, b"\r\n").ok_or("missing multipart boundary")?;
    let boundary = body
        .get(2..boundary_end)
        .ok_or("malformed multipart boundary")?;
    let envelope_marker = b"name=\"envelope\"";
    let envelope_at = find_bytes(body, envelope_marker).ok_or("missing envelope part")?;
    let envelope_headers = &body[envelope_at..];
    let envelope_start = split_once_bytes(envelope_headers, b"\r\n\r\n")
        .map(|(_, value)| value)
        .ok_or("missing envelope body")?;
    let next_part = boundary_marker(boundary);
    let envelope_end = find_bytes(envelope_start, &next_part).ok_or("unterminated envelope")?;
    let envelope: UploadEnvelope = serde_json::from_slice(&envelope_start[..envelope_end])
        .map_err(|_| "invalid envelope JSON".to_string())?;
    if envelope.files.is_empty() {
        return Err("empty envelope files".to_string());
    }
    let mut files = Vec::with_capacity(envelope.files.len());
    for declared in envelope.files {
        let marker = format!("name=\"files\"; filename=\"{}\"", declared.submitted);
        let file_at = find_bytes(body, marker.as_bytes()).ok_or("missing declared file")?;
        let file_headers = &body[file_at..];
        let file_start = split_once_bytes(file_headers, b"\r\n\r\n")
            .map(|(_, value)| value)
            .ok_or("missing file body")?;
        let file_end = find_bytes(file_start, &next_part).ok_or("unterminated file")?;
        let data = &file_start[..file_end];
        files.push(MockFile {
            submitted_name: declared.submitted,
            size: data.len() as u64,
            sha256: spl_core::ca::sha256_hex(data),
        });
    }
    Ok(MockSegment {
        day: envelope.day,
        key: envelope.segment,
        files,
    })
}

fn boundary_marker(boundary: &[u8]) -> Vec<u8> {
    let mut marker = b"\r\n--".to_vec();
    marker.extend_from_slice(boundary);
    marker
}

fn split_once_bytes<'a>(bytes: &'a [u8], needle: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    let index = find_bytes(bytes, needle)?;
    Some((&bytes[..index], &bytes[index + needle.len()..]))
}

fn find_bytes(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_request(bytes: &[u8]) -> RequestHead {
    let text = String::from_utf8_lossy(bytes);
    let head = text.split("\r\n\r\n").next().unwrap_or_default();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let path = target
        .split_once('?')
        .map(|(path, _)| path)
        .unwrap_or(target.as_str())
        .to_string();
    let mut has_observer_header = false;
    let mut has_authorization = false;

    for line in lines {
        let Some((name, _)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.eq_ignore_ascii_case(observer_pl::OBSERVER_HANDLE_HEADER) {
            has_observer_header = true;
        }
        if name.eq_ignore_ascii_case("Authorization") {
            has_authorization = true;
        }
    }

    RequestHead {
        method,
        path,
        has_observer_header,
        has_authorization,
        body: bytes.to_vec(),
    }
}

async fn append_transcript(
    transcript: &Arc<Mutex<File>>,
    carrier_index: usize,
    stream_id: u32,
    request: &RequestHead,
) -> Result<(), Box<dyn Error>> {
    let line = serde_json::json!({
        "carrier_index": carrier_index,
        "stream_id": stream_id,
        "method": request.method,
        "path": request.path,
        "has_observer_header": request.has_observer_header,
        "has_authorization": request.has_authorization,
    });
    let mut file = transcript.lock().await;
    writeln!(file, "{line}")?;
    file.flush()?;
    Ok(())
}

fn self_signed() -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), Box<dyn Error>> {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;
    let params = CertificateParams::new(vec!["spl.local".to_string()])?;
    let cert = params.self_signed(&key)?;
    let cert_der = CertificateDer::from(cert.der().to_vec());
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    Ok((cert_der, key_der))
}

fn server_config(
    cert: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
) -> Result<ServerConfig, Box<dyn Error>> {
    let config = ServerConfig::builder_with_provider(Arc::new({
        #[allow(deprecated)]
        {
            rustls::crypto::ring::default_provider()
        }
    }))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)?;
    Ok(config)
}

fn observer_credential(pin: Vec<u8>, port: u16) -> Result<Credential, Box<dyn Error>> {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;
    let params = CertificateParams::new(vec!["observer.test".to_string()])?;
    let cert = params.self_signed(&key)?;
    Ok(Credential {
        client_key_pem: key.serialize_pem(),
        client_cert_pem: cert.pem(),
        ca_chain_pem: vec![cert.pem()],
        ca_fp_prefix: pin,
        instance_id: "mock-instance".into(),
        home_label: "mock journal".into(),
        endpoints: vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port,
        }],
        relay_origin: None,
        device_token: None,
        device_token_expires_at: None,
    })
}

fn write_ready_file(path: &Path, port: u16, marker: &str) -> Result<(), Box<dyn Error>> {
    let ready = serde_json::json!({
        "port": port,
        "marker": marker,
    });
    std::fs::write(path, serde_json::to_vec_pretty(&ready)?)?;
    Ok(())
}

fn ensure_parent(path: &Path) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

impl Args {
    fn parse() -> Result<Self, Box<dyn Error>> {
        let mut pairing_out = None;
        let mut transcript = None;
        let mut ready_file = None;
        let mut marker = DEFAULT_MARKER.to_string();
        let mut args = std::env::args().skip(1);

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--pairing-out" => pairing_out = Some(next_path(&mut args, "--pairing-out")?),
                "--transcript" => transcript = Some(next_path(&mut args, "--transcript")?),
                "--ready-file" => ready_file = Some(next_path(&mut args, "--ready-file")?),
                "--marker" => marker = next_value(&mut args, "--marker")?,
                "--help" | "-h" => return Err(invalid_input(usage()).into()),
                _ => return Err(invalid_input(format!("unknown arg {arg}\n{}", usage())).into()),
            }
        }

        Ok(Self {
            pairing_out: pairing_out.ok_or_else(|| invalid_input(usage()))?,
            transcript: transcript.ok_or_else(|| invalid_input(usage()))?,
            ready_file: ready_file.ok_or_else(|| invalid_input(usage()))?,
            marker,
        })
    }
}

fn next_path(
    args: &mut impl Iterator<Item = String>,
    name: &str,
) -> Result<PathBuf, Box<dyn Error>> {
    Ok(PathBuf::from(next_value(args, name)?))
}

fn next_value(
    args: &mut impl Iterator<Item = String>,
    name: &str,
) -> Result<String, Box<dyn Error>> {
    args.next()
        .ok_or_else(|| invalid_input(format!("missing value for {name}\n{}", usage())).into())
}

fn usage() -> String {
    "usage: mock_journal --pairing-out <path> --transcript <path> --ready-file <path> [--marker <string>]".to_string()
}

fn invalid_input(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
