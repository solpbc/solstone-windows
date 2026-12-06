# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

# ASCII-only by policy: Windows PowerShell 5.1 reads non-BOM .ps1 in the system
# codepage, so smart punctuation can corrupt and break parsing.
#
# Per-user, per-session Windows named-pipe health client for PowerShell 5.1.
# Uses PipeOptions.Asynchronous + TokenImpersonationLevel.Identification, verifies
# the server's Windows logon session id and owner SID before writing any byte,
# enforces async timeouts via Task.WhenAny + CancelIoEx/Dispose (because .NET 4.8
# NamedPipeClientStream has CanTimeout == false under PipeOptions.None), and
# frames HTTP Content-Length strictly on raw bytes before UTF-8 decoding.

if (-not ('SolstoneHealthPipeClient' -as [type])) {
    Add-Type -Language CSharp -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading.Tasks;

public sealed class SolstoneHealthPipeResult
{
    public string Content;
    public int ServerPid;
    public string PipeName;
}

public static class SolstoneHealthPipeClient
{
    private const int MaxResponseBytes = 4 * 1024 * 1024;
    private const uint ProcessQueryLimitedInformation = 0x1000;
    private const uint TokenQuery = 0x0008;
    private const int TokenUserClass = 1;
    private const string PipeDevicePrefix = "\\\\.\\pipe\\";

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetNamedPipeServerProcessId(SafeHandle pipe, out uint serverProcessId);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetNamedPipeServerSessionId(SafeHandle pipe, out uint serverSessionId);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern IntPtr OpenProcess(uint desiredAccess, bool inheritHandle, uint processId);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool OpenProcessToken(IntPtr processHandle, uint desiredAccess, out IntPtr tokenHandle);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool GetTokenInformation(IntPtr tokenHandle, int tokenInformationClass, IntPtr tokenInformation, uint tokenInformationLength, out uint returnLength);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool CancelIoEx(SafeHandle handle, IntPtr lpOverlapped);

    public static string ResolveSessionPipeName(string pipePrefix)
    {
        if (string.IsNullOrEmpty(pipePrefix) || !pipePrefix.StartsWith(PipeDevicePrefix, StringComparison.OrdinalIgnoreCase))
        {
            throw new ArgumentException("pipePrefix must start with \\\\.\\pipe\\");
        }
        SecurityIdentifier user = WindowsIdentity.GetCurrent().User;
        if (user == null)
        {
            throw new InvalidOperationException("could not determine current user SID");
        }
        int sessionId = Process.GetCurrentProcess().SessionId;
        return pipePrefix + user.Value + "-" + sessionId.ToString(CultureInfo.InvariantCulture);
    }

    public static SolstoneHealthPipeResult Get(string fullPipeName, string path, int timeoutMs)
    {
        if (string.IsNullOrEmpty(fullPipeName) || !fullPipeName.StartsWith(PipeDevicePrefix, StringComparison.OrdinalIgnoreCase))
        {
            throw new ArgumentException("fullPipeName must start with \\\\.\\pipe\\");
        }
        string shortName = fullPipeName.Substring(PipeDevicePrefix.Length);
        if (string.IsNullOrEmpty(shortName) || shortName.IndexOf('\0') >= 0)
        {
            throw new ArgumentException("invalid named pipe name");
        }
        if (string.IsNullOrEmpty(path) || path[0] != '/')
        {
            throw new ArgumentException("path must start with /");
        }
        if (timeoutMs <= 0)
        {
            timeoutMs = 2000;
        }
        SecurityIdentifier expectedSid = WindowsIdentity.GetCurrent().User;
        if (expectedSid == null)
        {
            throw new InvalidOperationException("could not determine current user SID");
        }
        uint expectedSession = (uint)Process.GetCurrentProcess().SessionId;
        Stopwatch sw = Stopwatch.StartNew();

        using (NamedPipeClientStream client = new NamedPipeClientStream(
            ".",
            shortName,
            PipeDirection.InOut,
            PipeOptions.Asynchronous,
            TokenImpersonationLevel.Identification))
        {
            client.Connect(timeoutMs);
            uint serverPid;
            if (!VerifyServer(client.SafePipeHandle, expectedSid, expectedSession, out serverPid))
            {
                throw new UnauthorizedAccessException("named pipe server identity check failed");
            }
            byte[] reqBytes = Encoding.ASCII.GetBytes(
                "GET " + path + " HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
            WaitBounded(client.WriteAsync(reqBytes, 0, reqBytes.Length), client, sw, timeoutMs);

            MemoryStream raw = new MemoryStream();
            byte[] buf = new byte[8192];
            int headerEnd = -1;
            int contentLength = -1;
            while (true)
            {
                Task<int> readTask = client.ReadAsync(buf, 0, buf.Length);
                WaitBounded(readTask, client, sw, timeoutMs);
                int n = readTask.Result;
                if (n == 0)
                {
                    break;
                }
                if (raw.Length + n > MaxResponseBytes)
                {
                    throw new InvalidDataException("health response exceeds 4 MiB");
                }
                raw.Write(buf, 0, n);
                if (headerEnd < 0)
                {
                    byte[] snap = raw.GetBuffer();
                    int len = (int)raw.Length;
                    headerEnd = FindHeaderEnd(snap, len);
                    if (headerEnd >= 0)
                    {
                        contentLength = ParseContentLength(snap, headerEnd);
                    }
                }
                if (headerEnd >= 0 && contentLength >= 0 && raw.Length >= headerEnd + 4 + contentLength)
                {
                    break;
                }
            }
            string body = ParseHttpBodyBytes(raw.ToArray());
            SolstoneHealthPipeResult result = new SolstoneHealthPipeResult();
            result.Content = body;
            result.ServerPid = (int)serverPid;
            result.PipeName = fullPipeName;
            return result;
        }
    }

    private static void WaitBounded(Task ioTask, NamedPipeClientStream client, Stopwatch sw, int timeoutMs)
    {
        int remaining = timeoutMs - (int)sw.ElapsedMilliseconds;
        if (remaining <= 0 || Task.WhenAny(ioTask, Task.Delay(remaining)).GetAwaiter().GetResult() != ioTask)
        {
            try { CancelIoEx(client.SafePipeHandle, IntPtr.Zero); } catch { }
            try { client.Dispose(); } catch { }
            ioTask.ContinueWith(delegate(Task t) { Exception ignored = t.Exception; }, TaskContinuationOptions.OnlyOnFaulted);
            throw new TimeoutException("named pipe health I/O timed out");
        }
        ioTask.GetAwaiter().GetResult();
    }

    private static bool VerifyServer(SafeHandle pipeHandle, SecurityIdentifier expectedSid, uint expectedSession, out uint serverPid)
    {
        serverPid = 0;
        uint serverSession;
        if (!GetNamedPipeServerSessionId(pipeHandle, out serverSession) || serverSession != expectedSession)
        {
            return false;
        }
        if (!GetNamedPipeServerProcessId(pipeHandle, out serverPid) || serverPid == 0 || serverPid == 4)
        {
            return false;
        }
        IntPtr proc = OpenProcess(ProcessQueryLimitedInformation, false, serverPid);
        if (proc == IntPtr.Zero)
        {
            return false;
        }
        IntPtr token = IntPtr.Zero;
        IntPtr buf = IntPtr.Zero;
        try
        {
            if (!OpenProcessToken(proc, TokenQuery, out token) || token == IntPtr.Zero)
            {
                return false;
            }
            uint needed;
            GetTokenInformation(token, TokenUserClass, IntPtr.Zero, 0, out needed);
            if (needed == 0)
            {
                return false;
            }
            buf = Marshal.AllocHGlobal((int)needed);
            if (!GetTokenInformation(token, TokenUserClass, buf, needed, out needed))
            {
                return false;
            }
            IntPtr sidPtr = Marshal.ReadIntPtr(buf);
            if (sidPtr == IntPtr.Zero)
            {
                return false;
            }
            return new SecurityIdentifier(sidPtr).Equals(expectedSid);
        }
        finally
        {
            if (buf != IntPtr.Zero) { Marshal.FreeHGlobal(buf); }
            if (token != IntPtr.Zero) { CloseHandle(token); }
            CloseHandle(proc);
        }
    }

    private static int FindHeaderEnd(byte[] bytes, int len)
    {
        for (int i = 0; i <= len - 4; i++)
        {
            if (bytes[i] == 13 && bytes[i + 1] == 10 && bytes[i + 2] == 13 && bytes[i + 3] == 10)
            {
                return i;
            }
        }
        return -1;
    }

    private static int ParseContentLength(byte[] bytes, int headerEnd)
    {
        string head = Encoding.ASCII.GetString(bytes, 0, headerEnd);
        string[] lines = head.Split(new string[] { "\r\n" }, StringSplitOptions.None);
        for (int i = 1; i < lines.Length; i++)
        {
            int sep = lines[i].IndexOf(':');
            if (sep <= 0)
            {
                continue;
            }
            string key = lines[i].Substring(0, sep).Trim();
            if (key.Equals("Content-Length", StringComparison.OrdinalIgnoreCase))
            {
                int n;
                if (int.TryParse(lines[i].Substring(sep + 1).Trim(), NumberStyles.None, CultureInfo.InvariantCulture, out n))
                {
                    return n;
                }
                return -2;
            }
        }
        return -1;
    }

    public static string ParseHttpBodyBytes(byte[] raw)
    {
        if (raw == null || raw.Length == 0 || raw.Length > MaxResponseBytes)
        {
            throw new InvalidDataException("empty or oversized HTTP health response");
        }
        int headerEnd = FindHeaderEnd(raw, raw.Length);
        if (headerEnd < 0)
        {
            throw new InvalidDataException("missing HTTP header terminator");
        }
        string head = Encoding.ASCII.GetString(raw, 0, headerEnd);
        int nl = head.IndexOf("\r\n", StringComparison.Ordinal);
        string statusLine = nl >= 0 ? head.Substring(0, nl) : head;
        string[] parts = statusLine.Split(new char[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
        if (parts.Length < 2 || (parts[0] != "HTTP/1.1" && parts[0] != "HTTP/1.0") || parts[1] != "200")
        {
            throw new InvalidDataException("unexpected HTTP status line: " + statusLine);
        }
        int contentLength = ParseContentLength(raw, headerEnd);
        if (contentLength == -2)
        {
            throw new InvalidDataException("invalid Content-Length header");
        }
        int bodyOffset = headerEnd + 4;
        int available = raw.Length - bodyOffset;
        if (contentLength >= 0)
        {
            if (available < contentLength)
            {
                throw new EndOfStreamException("truncated HTTP health body");
            }
            return Encoding.UTF8.GetString(raw, bodyOffset, contentLength);
        }
        return Encoding.UTF8.GetString(raw, bodyOffset, available);
    }
}
'@
}

function Resolve-SolstoneHealthEndpoint([object]$HealthEndpoint) {
    if ($null -eq $HealthEndpoint) {
        throw "automation contract is missing the health endpoint"
    }
    if ($HealthEndpoint.transport -eq 'named_pipe') {
        $prefix = [string]$HealthEndpoint.pipe_prefix
        $scope = [string]$HealthEndpoint.scope
        $path = [string]$HealthEndpoint.path
        if ([string]::IsNullOrWhiteSpace($prefix) -or -not $prefix.StartsWith('\\.\pipe\', [StringComparison]::OrdinalIgnoreCase)) {
            throw "automation contract has invalid health pipe_prefix"
        }
        if ($scope -ne 'user_session') {
            throw "automation contract has unsupported health pipe scope: $scope"
        }
        if ($path -ne '/healthz') {
            throw "automation contract has unsupported health path: $path"
        }
        return [pscustomobject]@{
            Transport  = 'named_pipe'
            PipePrefix = $prefix
            PipeName   = [SolstoneHealthPipeClient]::ResolveSessionPipeName($prefix)
            Path       = $path
            Url        = $null
            Port       = $null
        }
    }
    if (-not $HealthEndpoint.host -or -not $HealthEndpoint.port -or -not $HealthEndpoint.path) {
        throw "automation contract is missing the health endpoint"
    }
    return [pscustomobject]@{
        Transport  = 'tcp'
        PipePrefix = $null
        PipeName   = $null
        Path       = [string]$HealthEndpoint.path
        Url        = "http://$($HealthEndpoint.host):$($HealthEndpoint.port)$($HealthEndpoint.path)"
        Port       = [int]$HealthEndpoint.port
    }
}

function Invoke-SolstoneHealthPipe {
    param(
        [Parameter(Mandatory = $true)][string]$PipePrefix,
        [string]$Path = '/healthz',
        [int]$TimeoutMs = 2000,
        [int]$ExpectedPid = 0
    )
    $pipeName = [SolstoneHealthPipeClient]::ResolveSessionPipeName($PipePrefix)
    $res = [SolstoneHealthPipeClient]::Get($pipeName, $Path, $TimeoutMs)
    if ($ExpectedPid -gt 0 -and $res.ServerPid -ne $ExpectedPid) {
        throw "health named pipe server pid $($res.ServerPid) does not match expected pid $ExpectedPid"
    }
    return [pscustomobject]@{
        Content   = $res.Content
        ServerPid = $res.ServerPid
        PipeName  = $res.PipeName
    }
}

function Invoke-SolstoneHealthRequest {
    param(
        [Parameter(Mandatory = $true)][object]$Endpoint,
        [int]$TimeoutMs = 5000,
        [int]$ExpectedPid = 0
    )
    if ($Endpoint.Transport -eq 'named_pipe') {
        $res = [SolstoneHealthPipeClient]::Get($Endpoint.PipeName, $Endpoint.Path, $TimeoutMs)
        if ($ExpectedPid -gt 0 -and $res.ServerPid -ne $ExpectedPid) {
            throw "health named pipe server pid $($res.ServerPid) does not match expected pid $ExpectedPid"
        }
        return [pscustomobject]@{
            Content   = $res.Content
            ServerPid = $res.ServerPid
            PipeName  = $res.PipeName
        }
    }
    $timeoutSec = [Math]::Max(1, [int][Math]::Ceiling($TimeoutMs / 1000.0))
    $resp = Invoke-WebRequest -UseBasicParsing -Uri $Endpoint.Url -TimeoutSec $timeoutSec
    return [pscustomobject]@{
        Content   = [string]$resp.Content
        ServerPid = $null
        PipeName  = $null
    }
}
