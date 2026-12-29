// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Same-user local named-pipe endpoints (browser native host, health, control,
//! and the local journal client).
//!
//! The trust boundary is the OS user (and, for per-session app pipes, the
//! Windows logon session). Every server pipe carries an explicit owner SID and
//! protected DACL granting `GENERIC_ALL` exclusively to that user, rejects
//! remote clients, and claims `first_pipe_instance(true)` on bind so a squatter
//! is a collision the app refuses rather than shares. Every client opens with
//! `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` and verifies the server's
//! owner SID (and session id for [`PipeScope::UserSession`]) before writing a
//! single byte.

use std::io;

/// Trust scope of a same-user named pipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeScope {
    /// Same OS user and same Windows logon session (`<prefix><SID>-<session>`).
    UserSession,
    /// Same OS user across any Windows logon session (`<prefix><SID>`).
    UserAccount,
}

#[cfg(windows)]
pub(crate) use imp::current_user_sid;

#[cfg(windows)]
pub use imp::{
    account_pipe_name, client_is_current_session, connect, connect_scoped, connect_sync,
    create_server, pipe_exists, pipe_name, session_pipe_name, PipeListener, SyncPipeStream,
};

/// Whether `name` is structurally safe to pass as a Win32 wide pipe name.
pub fn validate_pipe_name(name: &str) -> io::Result<()> {
    if name.is_empty() || name.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pipe name must be non-empty without NUL bytes",
        ));
    }
    Ok(())
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io::{self, Read, Write};
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::time::{Duration, Instant};

    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, PipeMode, ServerOptions,
    };
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND,
        ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED,
        ERROR_SEM_TIMEOUT, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL, WAIT_TIMEOUT, WIN32_ERROR,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_OVERLAPPED,
        FILE_SHARE_NONE, OPEN_EXISTING, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    };
    use windows::Win32::System::Pipes::{
        GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, GetNamedPipeServerSessionId,
        WaitNamedPipeW,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
        ResetEvent, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::System::IO::{
        CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
    };

    use super::{validate_pipe_name, PipeScope};

    const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
    const SQOS_FLAGS: u32 = SECURITY_SQOS_PRESENT.0 | SECURITY_IDENTIFICATION.0;

    fn wait_timeout_hresult() -> windows::core::HRESULT {
        WIN32_ERROR(WAIT_TIMEOUT.0).to_hresult()
    }

    fn win_err(e: windows::core::Error) -> io::Error {
        let code = e.code();
        if code == ERROR_SEM_TIMEOUT.to_hresult() || code == wait_timeout_hresult() {
            return io::Error::new(io::ErrorKind::TimedOut, e);
        }
        let raw = code.0 as u32;
        if (raw & 0xFFFF_0000) == 0x8007_0000 {
            return io::Error::from_raw_os_error((raw & 0xFFFF) as i32);
        }
        io::Error::other(e)
    }

    fn encode_wide_nul(text: &str) -> io::Result<Vec<u16>> {
        validate_pipe_name(text)?;
        Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
    }

    fn clamp_timeout_ms(timeout: Duration) -> u32 {
        timeout.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32
    }

    /// The string SID of the user `token` belongs to.
    fn token_user_sid(token: HANDLE) -> io::Result<String> {
        let mut needed = 0u32;
        // First call sizes the buffer; it fails by design.
        let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
        if needed == 0 || (needed as usize) < size_of::<TOKEN_USER>() {
            return Err(io::Error::last_os_error());
        }
        // Align storage to u64 so the cast to `*const TOKEN_USER` satisfies pointer alignment.
        let mut buf = vec![0u64; (needed as usize).div_ceil(size_of::<u64>())];
        unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                needed,
                &mut needed,
            )
        }
        .map_err(win_err)?;
        let user = unsafe { &*buf.as_ptr().cast::<TOKEN_USER>() };
        let mut text = PWSTR::null();
        unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }.map_err(win_err)?;
        let sid = unsafe { text.to_string() }.map_err(|e| io::Error::other(e.to_string()));
        unsafe {
            let _ = LocalFree(HLOCAL(text.0.cast::<c_void>()));
        }
        sid
    }

    fn process_user_sid(process: HANDLE) -> io::Result<String> {
        let mut token = HANDLE::default();
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(win_err)?;
        let sid = token_user_sid(token);
        unsafe {
            let _ = CloseHandle(token);
        }
        sid
    }

    pub(crate) fn current_user_sid() -> io::Result<&'static str> {
        static CURRENT_USER_SID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        if let Some(sid) = CURRENT_USER_SID.get() {
            return Ok(sid.as_str());
        }
        let sid = process_user_sid(unsafe { GetCurrentProcess() })?;
        Ok(CURRENT_USER_SID.get_or_init(|| sid).as_str())
    }

    pub(super) fn current_session() -> io::Result<u32> {
        let mut session = 0u32;
        unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }.map_err(win_err)?;
        Ok(session)
    }

    /// `<prefix><user SID>-<session>`.
    pub fn session_pipe_name(prefix: &str) -> io::Result<String> {
        Ok(format!(
            "{prefix}{}-{}",
            current_user_sid()?,
            current_session()?
        ))
    }

    /// `<prefix><user SID>` (account-scoped across Windows logon sessions).
    pub fn account_pipe_name(prefix: &str) -> io::Result<String> {
        Ok(format!("{prefix}{}", current_user_sid()?))
    }

    /// `\\.\pipe\solstone-browser-host-<user SID>-<session>`.
    pub fn pipe_name() -> io::Result<String> {
        session_pipe_name(r"\\.\pipe\solstone-browser-host-")
    }

    /// Whether a named pipe exists at `name`, without consuming a server accept slot.
    ///
    /// Uses `WaitNamedPipeW(..., 1)` (`FSCTL_PIPE_WAIT`) rather than
    /// `GetFileAttributesW`, because `GetFileAttributesW` opens and closes NPFS
    /// pipes and wakes a pending `ConnectNamedPipe` with a zero-byte client.
    /// Returns `false` only on `ERROR_FILE_NOT_FOUND` (or an invalid pipe name).
    /// Busy, pre-listen, or access-denied pipes return `true` so callers fail
    /// closed through verified connect rather than treating a live or squatted
    /// endpoint as absent.
    pub fn pipe_exists(name: &str) -> bool {
        let Ok(wide) = encode_wide_nul(name) else {
            return false;
        };
        if unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), 1) }.as_bool() {
            return true;
        }
        let last = unsafe { GetLastError() };
        last != ERROR_FILE_NOT_FOUND
    }

    /// Whether the connected client end of a server pipe belongs to the current
    /// Windows logon session. Refuses cross-session callers (such as Session 0
    /// SSH processes under the same account).
    pub fn client_is_current_session(server: &NamedPipeServer) -> bool {
        let Ok(expected) = current_session() else {
            return false;
        };
        let mut client_session = 0u32;
        unsafe { GetNamedPipeClientSessionId(HANDLE(server.as_raw_handle()), &mut client_session) }
            .is_ok()
            && client_session == expected
    }

    pub(super) fn verify_server_handle(
        handle: HANDLE,
        scope: PipeScope,
        expected_sid: &str,
        expected_session: u32,
    ) -> io::Result<()> {
        let mut pid = 0u32;
        unsafe { GetNamedPipeServerProcessId(handle, &mut pid) }.map_err(win_err)?;
        if pid == 0 || pid == 4 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "endpoint_other_user",
            ));
        }
        if scope == PipeScope::UserSession {
            let mut session = 0u32;
            unsafe { GetNamedPipeServerSessionId(handle, &mut session) }.map_err(win_err)?;
            if session != expected_session {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "endpoint_other_session",
                ));
            }
        }
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            .map_err(|_| io::Error::new(io::ErrorKind::PermissionDenied, "endpoint_other_user"))?;
        let owner = process_user_sid(process);
        unsafe {
            let _ = CloseHandle(process);
        }
        if owner? != expected_sid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "endpoint_other_user",
            ));
        }
        Ok(())
    }

    /// Create one server instance with explicit owner SID and protected DACL
    /// granting only the current user (`O:{sid}D:P(A;;GA;;;{sid})`).
    /// `first` makes creation fail if any instance of the name already exists.
    pub fn create_server(name: &str, first: bool) -> io::Result<NamedPipeServer> {
        validate_pipe_name(name)?;
        let sid = current_user_sid()?;
        let sddl: Vec<u16> = format!("O:{sid}D:P(A;;GA;;;{sid})")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .map_err(win_err)?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let server = unsafe {
            ServerOptions::new()
                .first_pipe_instance(first)
                .reject_remote_clients(true)
                .pipe_mode(PipeMode::Byte)
                .create_with_security_attributes_raw(name, (&raw mut attributes).cast::<c_void>())
        };
        unsafe {
            let _ = LocalFree(HLOCAL(descriptor.0));
        }
        server
    }

    /// Async same-user named pipe listener that replaces its listening instance
    /// before returning on every `accept()`, including failed connects.
    pub struct PipeListener {
        name: String,
        next: NamedPipeServer,
    }

    impl PipeListener {
        /// Claim `name` with `first_pipe_instance(true)`. Fails on collision.
        pub fn bind(name: impl Into<String>) -> io::Result<Self> {
            let name = name.into();
            let next = create_server(&name, true)?;
            Ok(Self { name, next })
        }

        fn finish_accept(&mut self, connected: io::Result<()>) -> io::Result<NamedPipeServer> {
            let fresh = create_server(&self.name, false)?;
            let instance = std::mem::replace(&mut self.next, fresh);
            connected.map(|()| instance)
        }

        /// Wait for the next client. Always replaces `self.next` before returning
        /// so a failed connect cannot leave a broken or disconnected instance behind.
        pub async fn accept(&mut self) -> io::Result<NamedPipeServer> {
            let connected = self.next.connect().await;
            self.finish_accept(connected)
        }

        #[cfg(test)]
        pub(super) fn next_raw_handle(&self) -> HANDLE {
            HANDLE(self.next.as_raw_handle())
        }

        #[cfg(test)]
        pub(super) fn finish_accept_for_test(
            &mut self,
            connected: io::Result<()>,
        ) -> io::Result<NamedPipeServer> {
            self.finish_accept(connected)
        }
    }

    /// Connect asynchronously to a per-session app endpoint. `Ok(None)` when
    /// absent. Refuses an endpoint whose server is not this user in this session.
    pub async fn connect(name: &str) -> io::Result<Option<NamedPipeClient>> {
        connect_scoped(name, PipeScope::UserSession, DEFAULT_CONNECT_TIMEOUT).await
    }

    /// Connect asynchronously to `name` with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`
    /// and pre-write server owner verification for `scope`.
    pub async fn connect_scoped(
        name: &str,
        scope: PipeScope,
        timeout: Duration,
    ) -> io::Result<Option<NamedPipeClient>> {
        let sid = current_user_sid()?;
        let session = if scope == PipeScope::UserSession {
            current_session()?
        } else {
            0
        };
        connect_scoped_expected(name, scope, timeout, sid, session).await
    }

    pub(super) async fn connect_scoped_expected(
        name: &str,
        scope: PipeScope,
        timeout: Duration,
        expected_sid: &str,
        expected_session: u32,
    ) -> io::Result<Option<NamedPipeClient>> {
        validate_pipe_name(name)?;
        let deadline = Instant::now() + timeout;
        let client = loop {
            let mut opts = ClientOptions::new();
            opts.security_qos_flags(SQOS_FLAGS);
            match opts.open(name) {
                Ok(client) => break client,
                Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.0 as i32) => {
                    return Ok(None);
                }
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "named pipe busy timed out",
                        ));
                    };
                    if remaining.is_zero() {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "named pipe busy timed out",
                        ));
                    }
                    tokio::time::sleep(remaining.min(Duration::from_millis(25))).await;
                }
                Err(e) => return Err(e),
            }
        };
        verify_server_handle(
            HANDLE(client.as_raw_handle()),
            scope,
            expected_sid,
            expected_session,
        )?;
        Ok(Some(client))
    }

    /// Synchronous overlapped client handle safe both inside and outside Tokio
    /// runtimes, supporting per-call bounded I/O via `GetOverlappedResultEx` +
    /// `CancelIoEx` + blocking `GetOverlappedResult`.
    #[derive(Debug)]
    pub struct SyncPipeStream {
        // Declared first so the pipe handle closes before its manual-reset event.
        handle: OwnedHandle,
        event: OwnedHandle,
        default_timeout: Option<Duration>,
    }

    impl SyncPipeStream {
        /// Set the default per-call timeout used by [`Read`] and [`Write`].
        pub fn set_io_timeout(&mut self, timeout: Option<Duration>) {
            self.default_timeout = timeout;
        }

        fn raw_handle(&self) -> HANDLE {
            HANDLE(self.handle.as_raw_handle())
        }

        fn raw_event(&self) -> HANDLE {
            HANDLE(self.event.as_raw_handle())
        }

        fn finish_overlapped(
            &self,
            overlapped: &mut OVERLAPPED,
            timeout_ms: u32,
            eof_on_broken_pipe: bool,
        ) -> io::Result<usize> {
            let mut transferred = 0u32;
            match unsafe {
                GetOverlappedResultEx(
                    self.raw_handle(),
                    overlapped,
                    &mut transferred,
                    timeout_ms,
                    false,
                )
            } {
                Ok(()) => Ok(transferred as usize),
                Err(e)
                    if eof_on_broken_pipe
                        && (e.code() == ERROR_BROKEN_PIPE.to_hresult()
                            || e.code() == ERROR_PIPE_NOT_CONNECTED.to_hresult()) =>
                {
                    Ok(0)
                }
                Err(e) if e.code() == wait_timeout_hresult() => {
                    let _ = unsafe { CancelIoEx(self.raw_handle(), Some(overlapped)) };
                    // Wait unconditionally so the kernel stops referencing `overlapped`
                    // and the caller's stack/heap buffer before returning.
                    match unsafe {
                        GetOverlappedResult(self.raw_handle(), overlapped, &mut transferred, true)
                    } {
                        Ok(()) => Ok(transferred as usize),
                        Err(cancel_err)
                            if eof_on_broken_pipe
                                && (cancel_err.code() == ERROR_BROKEN_PIPE.to_hresult()
                                    || cancel_err.code()
                                        == ERROR_PIPE_NOT_CONNECTED.to_hresult()) =>
                        {
                            Ok(0)
                        }
                        Err(cancel_err)
                            if cancel_err.code() == ERROR_OPERATION_ABORTED.to_hresult() =>
                        {
                            Err(io::Error::new(
                                io::ErrorKind::TimedOut,
                                "named pipe I/O timed out",
                            ))
                        }
                        Err(cancel_err) => Err(win_err(cancel_err)),
                    }
                }
                Err(e) => Err(win_err(e)),
            }
        }

        /// Overlapped read with an explicit timeout (`None` means `INFINITE`).
        /// A `Some(Duration::ZERO)` timeout fails immediately with `TimedOut`.
        pub fn read_with_timeout(
            &mut self,
            buf: &mut [u8],
            timeout: Option<Duration>,
        ) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let timeout_ms = match timeout {
                None => INFINITE,
                Some(d) if d.is_zero() => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "named pipe read deadline expired",
                    ));
                }
                Some(d) => clamp_timeout_ms(d),
            };
            let chunk_len = buf.len().min(u32::MAX as usize);
            unsafe { ResetEvent(self.raw_event()) }.map_err(win_err)?;
            let mut overlapped: OVERLAPPED = unsafe { zeroed() };
            overlapped.hEvent = self.raw_event();
            let mut transferred = 0u32;
            match unsafe {
                ReadFile(
                    self.raw_handle(),
                    Some(&mut buf[..chunk_len]),
                    Some(&mut transferred),
                    Some(&mut overlapped),
                )
            } {
                Ok(()) => Ok(transferred as usize),
                Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                    self.finish_overlapped(&mut overlapped, timeout_ms, true)
                }
                Err(e)
                    if e.code() == ERROR_BROKEN_PIPE.to_hresult()
                        || e.code() == ERROR_PIPE_NOT_CONNECTED.to_hresult() =>
                {
                    Ok(0)
                }
                Err(e) => Err(win_err(e)),
            }
        }

        /// Overlapped write of a single chunk with an explicit timeout (`None` means `INFINITE`).
        pub fn write_with_timeout(
            &mut self,
            buf: &[u8],
            timeout: Option<Duration>,
        ) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let timeout_ms = match timeout {
                None => INFINITE,
                Some(d) if d.is_zero() => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "named pipe write deadline expired",
                    ));
                }
                Some(d) => clamp_timeout_ms(d),
            };
            let chunk_len = buf.len().min(u32::MAX as usize);
            unsafe { ResetEvent(self.raw_event()) }.map_err(win_err)?;
            let mut overlapped: OVERLAPPED = unsafe { zeroed() };
            overlapped.hEvent = self.raw_event();
            let mut transferred = 0u32;
            match unsafe {
                WriteFile(
                    self.raw_handle(),
                    Some(&buf[..chunk_len]),
                    Some(&mut transferred),
                    Some(&mut overlapped),
                )
            } {
                Ok(()) => Ok(transferred as usize),
                Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                    self.finish_overlapped(&mut overlapped, timeout_ms, false)
                }
                Err(e) => Err(win_err(e)),
            }
        }

        /// Loop partial writes until all bytes of `buf` are sent, shrinking the
        /// remaining timeout against a single monotonic deadline.
        pub fn write_all_with_timeout(
            &mut self,
            mut buf: &[u8],
            timeout: Option<Duration>,
        ) -> io::Result<()> {
            let deadline = timeout.map(|d| Instant::now() + d);
            while !buf.is_empty() {
                let remaining = match deadline {
                    None => None,
                    Some(end) => {
                        let left = end.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            return Err(io::Error::new(
                                io::ErrorKind::TimedOut,
                                "named pipe write timed out",
                            ));
                        }
                        Some(left)
                    }
                };
                let n = self.write_with_timeout(buf, remaining)?;
                if n == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "failed to write whole buffer to named pipe",
                    ));
                }
                buf = &buf[n..];
            }
            Ok(())
        }
    }

    impl Read for SyncPipeStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.read_with_timeout(buf, self.default_timeout)
        }
    }

    impl Write for SyncPipeStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.write_with_timeout(buf, self.default_timeout)
        }

        fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
            self.write_all_with_timeout(buf, self.default_timeout)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Connect synchronously with `FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`
    /// and verify the server owner SID (plus session id for [`PipeScope::UserSession`])
    /// before returning the handle. Returns `Ok(None)` on `ERROR_FILE_NOT_FOUND`.
    pub fn connect_sync(
        name: &str,
        scope: PipeScope,
        connect_timeout: Duration,
    ) -> io::Result<Option<SyncPipeStream>> {
        let sid = current_user_sid()?;
        let session = if scope == PipeScope::UserSession {
            current_session()?
        } else {
            0
        };
        connect_sync_expected(name, scope, connect_timeout, sid, session)
    }

    pub(super) fn connect_sync_expected(
        name: &str,
        scope: PipeScope,
        connect_timeout: Duration,
        expected_sid: &str,
        expected_session: u32,
    ) -> io::Result<Option<SyncPipeStream>> {
        let wide = encode_wide_nul(name)?;
        let deadline = Instant::now() + connect_timeout;
        let flags = FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_OVERLAPPED.0 | SQOS_FLAGS);
        let handle = loop {
            match unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    GENERIC_READ.0 | GENERIC_WRITE.0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    flags,
                    None,
                )
            } {
                Ok(raw) => break unsafe { OwnedHandle::from_raw_handle(raw.0) },
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(None),
                Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "named pipe busy timed out",
                        ));
                    }
                    let wait_ms = clamp_timeout_ms(remaining);
                    if !unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), wait_ms) }.as_bool() {
                        let last = unsafe { GetLastError() };
                        if last == ERROR_FILE_NOT_FOUND {
                            return Ok(None);
                        }
                        if last == ERROR_SEM_TIMEOUT {
                            return Err(io::Error::new(
                                io::ErrorKind::TimedOut,
                                "named pipe wait timed out",
                            ));
                        }
                        return Err(io::Error::from_raw_os_error(last.0 as i32));
                    }
                }
                Err(e) => return Err(win_err(e)),
            }
        };
        verify_server_handle(
            HANDLE(handle.as_raw_handle()),
            scope,
            expected_sid,
            expected_session,
        )?;
        let event_raw =
            unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(win_err)?;
        let event = unsafe { OwnedHandle::from_raw_handle(event_raw.0) };
        Ok(Some(SyncPipeStream {
            handle,
            event,
            default_timeout: None,
        }))
    }
}

/// Whether `error` from [`create_server`] with `first` means another
/// instance already holds the name (an app already running, or a squatter).
pub fn is_collision(error: &io::Error) -> bool {
    // ERROR_ACCESS_DENIED (5) for a first-instance clash; ERROR_PIPE_BUSY (231).
    matches!(error.raw_os_error(), Some(5) | Some(231))
        || error.kind() == io::ErrorKind::PermissionDenied
}

#[cfg(test)]
mod common_tests {
    use super::*;

    #[test]
    fn rejects_empty_and_embedded_nul_pipe_names() {
        assert_eq!(
            validate_pipe_name("").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_pipe_name(r"\\.\pipe\solstone-bad\0name")
                .err()
                .map(|e| e.kind()),
            None // raw literal `\0` is two ASCII characters, not NUL
        );
        assert_eq!(
            validate_pipe_name("\\\\.\\pipe\\solstone-\0bad")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, RevertToSelf, SecurityIdentification, TokenImpersonationLevel,
        SECURITY_IMPERSONATION_LEVEL, TOKEN_QUERY,
    };
    use windows::Win32::System::Pipes::ImpersonateNamedPipeClient;
    use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn test_name(tag: &str) -> String {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        format!(
            "{}-test-{tag}-{}-{n}",
            pipe_name().unwrap(),
            std::process::id()
        )
    }

    fn client_impersonation_level(
        server: &tokio::net::windows::named_pipe::NamedPipeServer,
    ) -> SECURITY_IMPERSONATION_LEVEL {
        unsafe { ImpersonateNamedPipeClient(HANDLE(server.as_raw_handle())) }.unwrap();
        let mut token = HANDLE::default();
        let opened = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token) };
        let mut level = SECURITY_IMPERSONATION_LEVEL(0);
        let mut returned = 0u32;
        if opened.is_ok() {
            let _ = unsafe {
                GetTokenInformation(
                    token,
                    TokenImpersonationLevel,
                    Some((&raw mut level).cast()),
                    std::mem::size_of::<SECURITY_IMPERSONATION_LEVEL>() as u32,
                    &mut returned,
                )
            };
            unsafe {
                let _ = CloseHandle(token);
            }
        }
        unsafe { RevertToSelf() }.unwrap();
        opened.unwrap();
        level
    }

    #[tokio::test]
    async fn a_same_user_client_reaches_the_server_both_ways_with_identification_sqos() {
        let name = test_name("roundtrip");
        let mut listener = PipeListener::bind(&name).unwrap();
        let accept = tokio::spawn(async move {
            let mut server = listener.accept().await.unwrap();
            assert!(client_is_current_session(&server));
            let mut buf = [0u8; 5];
            server.read_exact(&mut buf).await.unwrap();
            // ImpersonateNamedPipeClient requires reading at least one byte first.
            assert_eq!(client_impersonation_level(&server), SecurityIdentification);
            server.write_all(b"pong!").await.unwrap();
            buf
        });
        let mut client = connect(&name).await.unwrap().expect("endpoint present");
        client.write_all(b"ping!").await.unwrap();
        let mut reply = [0u8; 5];
        client.read_exact(&mut reply).await.unwrap();
        assert_eq!(&reply, b"pong!");
        assert_eq!(&accept.await.unwrap(), b"ping!");
    }

    #[tokio::test]
    async fn sync_client_presents_identification_sqos_and_honors_timeout() {
        let name = test_name("sync-sqos");
        let mut listener = PipeListener::bind(&name).unwrap();
        assert!(pipe_exists(&name));
        let server_task = tokio::spawn(async move {
            let mut server = listener.accept().await.unwrap();
            let mut buf = [0u8; 4];
            server.read_exact(&mut buf).await.unwrap();
            // ImpersonateNamedPipeClient requires reading at least one byte first.
            assert_eq!(client_impersonation_level(&server), SecurityIdentification);
            assert_eq!(&buf, b"ping");
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = server.write_all(b"late").await;
        });

        let name_clone = name.clone();
        tokio::task::spawn_blocking(move || {
            let mut client =
                connect_sync(&name_clone, PipeScope::UserAccount, Duration::from_secs(1))
                    .unwrap()
                    .expect("pipe present");
            client.set_io_timeout(Some(Duration::from_millis(80)));
            client.write_all(b"ping").unwrap();
            let mut out = [0u8; 4];
            let err = client.read(&mut out).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::TimedOut);
            // Zero duration fails immediately without hanging.
            let zero = client
                .read_with_timeout(&mut out, Some(Duration::ZERO))
                .unwrap_err();
            assert_eq!(zero.kind(), io::ErrorKind::TimedOut);
        })
        .await
        .unwrap();
        server_task.await.unwrap();
    }

    #[tokio::test]
    async fn mismatched_sid_and_session_refuse_before_any_byte_is_written() {
        let name = test_name("mismatch");
        let mut listener = PipeListener::bind(&name).unwrap();
        let observed_bytes = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&observed_bytes);
        let server_task = tokio::spawn(async move {
            for _ in 0..3 {
                let mut server = listener.accept().await.unwrap();
                let mut buf = [0u8; 32];
                let n = server.read(&mut buf).await.unwrap_or(0);
                seen.fetch_add(n, Ordering::SeqCst);
            }
        });
        let real_sid = imp::current_user_sid().unwrap();
        let real_session = imp::current_session().unwrap();
        let other_session = real_session ^ 1;

        // Async wrong SID -> PermissionDenied
        let err = imp::connect_scoped_expected(
            &name,
            PipeScope::UserSession,
            Duration::from_secs(1),
            "S-1-5-18",
            real_session,
        )
        .await
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);

        // Sync wrong SID -> PermissionDenied
        let name2 = name.clone();
        let err = tokio::task::spawn_blocking(move || {
            imp::connect_sync_expected(
                &name2,
                PipeScope::UserAccount,
                Duration::from_secs(1),
                "S-1-5-18",
                real_session,
            )
        })
        .await
        .unwrap()
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);

        // UserSession wrong session -> PermissionDenied
        let name3 = name.clone();
        let err = tokio::task::spawn_blocking(move || {
            imp::connect_sync_expected(
                &name3,
                PipeScope::UserSession,
                Duration::from_secs(1),
                real_sid,
                other_session,
            )
        })
        .await
        .unwrap()
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);

        server_task.await.unwrap();
        assert_eq!(observed_bytes.load(Ordering::SeqCst), 0);

        // UserAccount ignores mismatched session id.
        let acct_name = test_name("acct-cross-session");
        let mut acct_listener = PipeListener::bind(&acct_name).unwrap();
        let accept = tokio::spawn(async move { acct_listener.accept().await.unwrap() });
        let client = tokio::task::spawn_blocking(move || {
            imp::connect_sync_expected(
                &acct_name,
                PipeScope::UserAccount,
                Duration::from_secs(1),
                real_sid,
                other_session,
            )
        })
        .await
        .unwrap()
        .unwrap();
        assert!(client.is_some());
        let _ = accept.await.unwrap();
    }

    #[tokio::test]
    async fn pipe_listener_replaces_next_instance_after_failed_connect() {
        let name = test_name("replace-on-err");
        let mut listener = PipeListener::bind(&name).unwrap();
        let before = listener.next_raw_handle();
        let failed = listener.finish_accept_for_test(Err(io::Error::other("connect failed")));
        assert!(failed.is_err());
        let after_err = listener.next_raw_handle();
        assert_ne!(
            after_err.0, before.0,
            "listener must replace its instance even after failed connect"
        );
        // Connect and immediately drop before accept(), then verify a real client still connects.
        let transient = connect(&name).await.unwrap().expect("endpoint present");
        drop(transient);
        let _ = tokio::time::timeout(Duration::from_secs(2), listener.accept())
            .await
            .expect("accept should not hang after transient disconnect");
        assert_ne!(listener.next_raw_handle().0, after_err.0);
        let accept = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(2), listener.accept())
                .await
                .expect("accept timed out")
                .unwrap()
        });
        let client = connect(&name).await.unwrap();
        assert!(client.is_some());
        let _ = accept.await.unwrap();
    }

    #[tokio::test]
    async fn a_second_first_instance_is_a_collision() {
        let name = test_name("collision");
        let _held = create_server(&name, true).unwrap();
        let err = create_server(&name, true).unwrap_err();
        assert!(is_collision(&err), "{err:?}");
    }

    #[tokio::test]
    async fn no_endpoint_is_absent_not_an_error() {
        let name = test_name("absent");
        assert!(!pipe_exists(&name));
        assert!(connect(&name).await.unwrap().is_none());
        let sync = tokio::task::spawn_blocking(move || {
            connect_sync(&name, PipeScope::UserSession, Duration::from_millis(100))
        })
        .await
        .unwrap()
        .unwrap();
        assert!(sync.is_none());
    }

    #[test]
    fn current_user_sid_reuses_static_cache() {
        let first = imp::current_user_sid().unwrap();
        let second = imp::current_user_sid().unwrap();
        assert!(!first.is_empty());
        assert!(std::ptr::eq(first, second));
    }
}
