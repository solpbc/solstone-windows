// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

internal static class Custody
{
    // External-location registration places the receiver beside the real app,
    // including for an owner who selected a custom Velopack install directory.
    internal static readonly string App = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "solstone-windows-app.exe");
    internal static ProcessStartInfo StartInfo(string args)
    {
        return new ProcessStartInfo(App, args) {
            UseShellExecute = false, CreateNoWindow = true,
            WorkingDirectory = AppDomain.CurrentDomain.BaseDirectory
        };
    }

    internal static async Task<Dictionary<string, string>> Labels(int count)
    {
        var info = StartInfo("--windows-share-labels-v1 " + count.ToString(System.Globalization.CultureInfo.InvariantCulture));
        info.RedirectStandardOutput = true;
        info.StandardOutputEncoding = Encoding.UTF8;
        using (var p = Process.Start(info)) {
            string json = await p.StandardOutput.ReadToEndAsync();
            await Task.Run((Action)p.WaitForExit);
            if (p.ExitCode != 0) throw new IOException();
            return new JavaScriptSerializer().Deserialize<Dictionary<string, string>>(json);
        }
    }

    internal static FileStream Scratch()
    {
        return new FileStream(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString("N")),
            FileMode.CreateNew, FileAccess.ReadWrite, FileShare.None, 65536,
            FileOptions.Asynchronous | FileOptions.DeleteOnClose);
    }

    internal static async Task CopyBounded(Stream source, Stream destination, long limit)
    {
        byte[] buffer = new byte[65536];
        long size = 0;
        int read;
        while ((read = await source.ReadAsync(buffer, 0, buffer.Length)) != 0) {
            size += read;
            if (size > limit) throw new InvalidDataException();
            await destination.WriteAsync(buffer, 0, read);
        }
    }

    internal static async Task SaveStream(string name, Stream input, string caption)
    {
        if (input.CanSeek) {
            await Save(name, input, input.Length - input.Position, caption);
            return;
        }
        using (var scratch = Scratch()) {
            await CopyBounded(input, scratch, 4L << 30);
            scratch.Position = 0;
            await Save(name, scratch, scratch.Length, caption);
        }
    }

    internal static async Task Save(string name, Stream input, long length, string caption = null)
    {
        byte[] encoded = new UTF8Encoding(false, true).GetBytes(name);
        if (encoded.Length == 0 || encoded.Length > 1020 || length < 0 || length > (4L << 30))
            throw new InvalidDataException();
        byte[] captionBytes = caption == null ? null : new UTF8Encoding(false, true).GetBytes(caption);
        if (captionBytes != null && (captionBytes.Length == 0 || captionBytes.Length > 8192))
            throw new InvalidDataException();
        var info = StartInfo("--receive-windows-share-v1");
        info.RedirectStandardInput = true;
        using (var child = Process.Start(info)) {
            // stdout/stderr carry no selected data. BinaryWriter uses the little-
            // endian length fields of the SWS1 frame, never its string encoding.
            using (var output = child.StandardInput.BaseStream) {
                using (var header = new BinaryWriter(output, Encoding.UTF8, true)) {
                    header.Write(Encoding.ASCII.GetBytes(captionBytes == null ? "SWS1" : "SWS2"));
                    header.Write((ushort)encoded.Length);
                    header.Write((ulong)length);
                    if (captionBytes != null) header.Write((uint)captionBytes.Length);
                    header.Write(encoded);
                    if (captionBytes != null) header.Write(captionBytes);
                }
                byte[] buffer = new byte[65536];
                long remaining = length;
                while (remaining > 0) {
                    int n = await input.ReadAsync(buffer, 0, (int)Math.Min(remaining, buffer.Length));
                    if (n == 0) throw new EndOfStreamException();
                    await output.WriteAsync(buffer, 0, n);
                    remaining -= n;
                }
                if (await input.ReadAsync(buffer, 0, 1) != 0) throw new InvalidDataException();
                await output.WriteAsync(new byte[]{1}, 0, 1);
            }
            await Task.Run((Action)child.WaitForExit);
            if (child.ExitCode != 0) throw new IOException();
        }
    }
}
