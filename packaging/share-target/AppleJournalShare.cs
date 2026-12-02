// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using Windows.Storage;

// Recognize Apple's exporter from its entry HTML. All input names below are inventory
// keys; HTML never supplies a filesystem path or URL to open.
internal static class AppleJournalShare
{
    private const int MaxEntries = 65534, HtmlLimit = 4 << 20;
    private const long ExpandedLimit = 4L << 30, ArchiveLimit = 2L << 30;
    private const string Prefix = "AppleJournalEntries/";
    private sealed class Member
    {
        internal string Path;
        internal long Size;
        internal Func<Task<Stream>> Open;
    }
    private static bool Html(string name) { return name.EndsWith(".html", StringComparison.OrdinalIgnoreCase); }

    internal static async Task<bool> SaveFolder(ShareStorage.Tree root, IReadOnlyList<IStorageItem> top)
    {
        if (top.Count == 1 && top[0] is StorageFolder && top[0].Name == "AppleJournalEntries") {
            using (var nested = new ShareStorage.Tree((StorageFolder)top[0], root.Folder))
                return await SaveRoot(nested, await nested.Children(3));
        }
        return await SaveRoot(root, top);
    }

    private static async Task<bool> SaveRoot(ShareStorage.Tree root, IReadOnlyList<IStorageItem> top)
    {
        var folder = top.OfType<StorageFolder>().SingleOrDefault(f => f.Name == "Entries");
        if (folder == null) return false;
        if (top.Any(x => !(x is StorageFolder && (x.Name == "Entries" || x.Name == "Resources")) && !(x is StorageFile && x.Name == "index.html")))
            throw new InvalidDataException();
        var resources = top.OfType<StorageFolder>().SingleOrDefault(f => f.Name == "Resources");
        using (var entries = new ShareStorage.Tree(folder, root.Folder))
        using (var assets = resources == null ? null : new ShareStorage.Tree(resources, root.Folder)) {
            var members = new List<Member>();
            foreach (var i in top.OfType<StorageFile>()) members.Add(await MemberOf(root, i, ""));
            foreach (var item in await entries.Children(MaxEntries)) {
                var file = item as StorageFile;
                if (file == null || !Html(file.Name)) throw new InvalidDataException();
                members.Add(await MemberOf(entries, file, "Entries/"));
            }
            if (members.Count > MaxEntries || !await Claimed(members)) throw new InvalidDataException();
            if (assets != null) {
                foreach (var item in await assets.Children((uint)(MaxEntries - members.Count))) {
                    var file = item as StorageFile;
                    if (file == null) throw new InvalidDataException();
                    members.Add(await MemberOf(assets, file, "Resources/"));
                }
            }
            await Package(members, "AppleJournalEntries.zip", false);
            return true;
        }
    }

    private static async Task<Member> MemberOf(ShareStorage.Tree tree, StorageFile file, string dir)
    {
        if (!ShareNote.ValidLeaf(file.Name)) throw new InvalidDataException();
        ulong size = await tree.Length(file);
        if (size > ExpandedLimit) throw new InvalidDataException();
        return new Member { Path = dir + file.Name, Size = (long)size, Open = () => tree.Open(file) };
    }

    private static bool OrdinaryCentralDirectory(Stream input)
    {
        // ZipArchive materializes the central directory when Entries is first accessed.
        // Bound its byte size before asking the framework to allocate it.
        if (!input.CanSeek || input.Length < 22 || input.Length > ArchiveLimit) return false;
        int count = (int)Math.Min(input.Length, 65557);
        byte[] tail = new byte[count];
        input.Position = input.Length - count;
        for (int n = 0; n < count;) {
            int got = input.Read(tail, n, count - n);
            if (got == 0) return false;
            n += got;
        }
        input.Position = 0;
        for (int i = count - 22; i >= 0; --i) {
            if (BitConverter.ToUInt32(tail, i) != 0x06054b50
                || i + 22 + BitConverter.ToUInt16(tail, i + 20) != count) continue;
            var directorySize = BitConverter.ToUInt32(tail, i + 12);
            long offset = BitConverter.ToUInt32(tail, i + 16);
            return BitConverter.ToUInt32(tail, i + 4) == 0 && BitConverter.ToUInt16(tail, i + 10) <= MaxEntries
                && directorySize <= (16 << 20) && offset + directorySize == input.Length - count + i;
        }
        return false;
    }

    internal static async Task<bool> AdaptArchive(StorageFile file, string caption)
    {
        using (var input = await file.OpenStreamForReadAsync())
            return await AdaptArchive(input, file.Name, caption);
    }
    internal static async Task<bool> AdaptArchive(Stream input, string name, string caption = null)
    {
        if (!OrdinaryCentralDirectory(input)) return false;
        bool claimed = false;
        try {
            using (var archive = new ZipArchive(input, ZipArchiveMode.Read, true)) {
                if (archive.Entries.Count > MaxEntries) return false;
                var members = new List<Member>();
                bool wrapped = archive.Entries.Any(e => e.FullName.StartsWith(Prefix + "Entries/", StringComparison.Ordinal));
                foreach (var entry in archive.Entries) {
                    string path = entry.FullName;
                    if (wrapped) {
                        if (!path.StartsWith(Prefix, StringComparison.Ordinal)) return false;
                        path = path.Substring(Prefix.Length);
                    }
                    if (path == "" || path == "Resources/" || path == "Entries/") continue;
                    var parts = path.Split('/');
                    if (path != "index.html" && !(parts.Length == 2 && ShareNote.ValidLeaf(parts[1])
                        && ((parts[0] == "Entries" && Html(parts[1])) || parts[0] == "Resources"))) return false;
                    // A link archived under an attachment name is not that attachment.
                    if (((entry.ExternalAttributes >> 16) & 0xf000) == 0xa000 || (entry.ExternalAttributes & 0x400) != 0)
                        return false;
                    members.Add(new Member { Path = path, Size = entry.Length, Open = () => Task.FromResult(entry.Open()) });
                }
                if (!await Claimed(members)) return false;
                claimed = true;
                return await Package(members, name, true, caption);
            }
        } catch (InvalidDataException) { if (claimed) throw; return false; }
    }

    private static async Task<bool> Claimed(List<Member> members)
    {
        var entries = members.Where(m => m.Path.StartsWith("Entries/", StringComparison.Ordinal))
            .OrderBy(m => m.Path, StringComparer.Ordinal).Take(4);
        foreach (var entry in entries) {
            if (entry.Size <= 0 || entry.Size > HtmlLimit) continue;
            byte[] b;
            using (var src = await entry.Open()) b = await PrefixBytes(src, 65536);
            string text = Encoding.UTF8.GetString(b);
            if ((text.Contains("class=\"pageContainer\"") || text.Contains("class='pageContainer'"))
                && (text.Contains("pageHeader") || text.Contains("bodyText") || text.Contains("assetGrid") || text.Contains("reflectionPrompt")))
                return true;
        }
        return false;
    }

    private static async Task<byte[]> PrefixBytes(Stream source, int limit)
    {
        byte[] block = new byte[limit];
        int at = 0;
        while (at < limit) {
            int count = await source.ReadAsync(block, at, limit - at);
            if (count == 0) break;
            at += count;
        }
        return at == limit ? block : block.Take(at).ToArray();
    }

    private static bool Heic(byte[] head)
    {
        if (head.Length < 12 || Encoding.ASCII.GetString(head, 4, 4) != "ftyp") return false;
        int length = head[0] * 16777216 + head[1] * 65536 + head[2] * 256 + head[3];
        var end = Math.Min(head.Length, length);
        for (int i = 8; i + 4 <= end; i += 4) {
            if (i == 12) continue;
            switch (Encoding.ASCII.GetString(head, i, 4)) {
                case "heic": case "heix": case "hevc": case "hevx": case "heim": case "heis": case "mif1": case "msf1": return true;
            }
        }
        return false;
    }

    // For this export the journal resolves referenced photos from their actual bytes
    // before considering the suffix. Preserve member names and all HTML links verbatim,
    // including Apple's common case of a HEIC photo already named .jpeg.
    private static async Task<bool> Package(List<Member> members, string name, bool onlyIfConverted, string caption = null)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        long total = 0;
        foreach (var m in members) {
            if (!seen.Add(m.Path.Normalize()) || m.Size < 0 || m.Size > ExpandedLimit - total
                || (m.Path.StartsWith("Entries/", StringComparison.Ordinal) && m.Size > HtmlLimit)) throw new InvalidDataException();
            total += m.Size;
        }
        var convertible = new HashSet<Member>();
        foreach (var m in members.Where(IsPhotoCandidate)) {
            if (m.Size < 12 || m.Size > (50 << 20)) continue;
            using (var source = await m.Open())
                if (Heic(await PrefixBytes(source, 128))) convertible.Add(m);
        }
        if (onlyIfConverted && convertible.Count == 0) return false;
        using (var temp = Custody.Scratch()) {
            bool converted = false;
            using (var zip = new ZipArchive(temp, ZipArchiveMode.Create, true)) {
                foreach (var m in members) {
                    var entry = zip.CreateEntry(Prefix + m.Path, CompressionLevel.Fastest);
                    using (var output = entry.Open()) {
                        if (convertible.Contains(m)) {
                            using (var raw = Custody.Scratch())
                            using (var jpeg = Custody.Scratch()) {
                                using (var source = await m.Open()) await ShareNote.CopyExact(source, raw, m.Size);
                                raw.Position = 0;
                                try { await ShareImages.Jpeg(raw, jpeg); }
                                catch (Exception) { jpeg.SetLength(0); }
                                if (jpeg.Length > 0 && jpeg.Length <= (25 << 20)) {
                                    jpeg.Position = 0;
                                    await jpeg.CopyToAsync(output);
                                    converted = true;
                                } else {
                                    raw.Position = 0;
                                    await raw.CopyToAsync(output);
                                }
                            }
                        } else using (var source = await m.Open()) await ShareNote.CopyExact(source, output, m.Size);
                    }
                    if (temp.Length > ArchiveLimit) throw new InvalidDataException();
                }
            }
            if (onlyIfConverted && !converted) return false;
            if (temp.Length > ArchiveLimit) throw new InvalidDataException();
            temp.Position = 0;
            await Custody.Save(name, temp, temp.Length, caption);
            return true;
        }
    }

    private static bool IsPhotoCandidate(Member member)
    {
        if (!member.Path.StartsWith("Resources/", StringComparison.Ordinal)) return false;
        switch (Path.GetFileName(member.Path).ToLowerInvariant()) {
            case "photos_icon.heic": case "quotebubble.heic": case "audioplaybutton.heic":
            case "mediaplayicon.heic": case "podcasticon.heic": return false;
        }
        switch (Path.GetExtension(member.Path).ToLowerInvariant()) {
            case ".heic": case ".heif": case ".jpeg": case ".jpg": return true;
            default: return false;
        }
    }
}
