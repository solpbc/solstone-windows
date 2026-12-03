// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using Microsoft.Win32.SafeHandles;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

internal sealed class StorageSelection
{
    internal readonly string Name;
    internal readonly Func<Task> Save;
    internal StorageSelection(string name, Func<Task> save) { Name = name; Save = save; }
}

internal static class ShareStorage
{
    // WinRT may return a fresh managed wrapper each time the same grant is read.
    // Keep one object per offered position for HTML and Markdown attachment claims.
    internal static async Task<List<IStorageItem>> GrantedItems(DataPackageView data)
    {
        return (await data.GetStorageItemsAsync()).ToList();
    }

    internal static async Task<List<StorageSelection>> Plan(IReadOnlyList<IStorageItem> items, Func<StorageFile, Task> saveFile, string caption = null)
    {
        var selected = new List<StorageSelection>();
        foreach (var item in items) {
            var file = item as StorageFile;
            var folder = item as StorageFolder;
            if (folder != null) selected.Add(new StorageSelection(folder.Name, () => SaveFolder(folder)));
            else if (file != null) selected.Add(new StorageSelection(file.Name, async delegate {
                if (file.Name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase)
                    && await AppleJournalShare.AdaptArchive(file, caption)) return;
                await saveFile(file);
            }));
            else selected.Add(Refused(item.Name));
        }
        var files = items.OfType<StorageFile>().ToList();
        var indices = items.Select((item, index) => new {item,index}).ToList();
        var notes = new List<Candidate>();
        long plannedBytes = 0;
        foreach (var entry in indices) {
            var body = entry.item as StorageFile;
            if (body == null || !IsMarkdown(body)) continue;
            try {
                var size = await body.GetBasicPropertiesAsync();
                if (size.Size > ShareNote.BodyLimit) continue;
                byte[] bytes;
                using (var source = await body.OpenStreamForReadAsync()) bytes = await Read(source, ShareNote.BodyLimit);
                string text = ShareNote.Utf8.GetString(bytes);
                if (text.IndexOf('[') < 0) continue;
                ShareNote note;
                try { note = ShareNote.Parse(text); }
                catch (InvalidDataException) {
                    if (text.Contains("Attachments/") || (files.Count > 1 && text.Contains("![")))
                        selected[entry.index] = Refused(body.Name);
                    continue;
                }
                var names = note.Names.ToList();
                if (names.Count == 0) {
                    if (note.UnsupportedReference && files.Count > 1) selected[entry.index] = Refused(body.Name);
                    continue;
                }
                var assets = files.Where(f => f != body && names.Contains(f.Name) && Related(body,note,f)).ToList();
                if (assets.Count == 0 && !names.Any(note.UsesAttachmentFolder) && !note.HasImageReference) continue;
                if (bytes.Length > ShareNote.PackageLimit - plannedBytes) {
                    selected[entry.index] = Refused(body.Name);
                    continue;
                }
                plannedBytes += bytes.Length;
                var candidate = new Candidate { Index = entry.index, Name = body.Name, Body = body, Note = note, Assets = assets };
                candidate.Complete = !note.UnsupportedReference && names.Count <= 255 && names.All(n => assets.Count(f => f.Name == n) == 1)
                    && assets.Select(f => f.Name.Normalize().ToLowerInvariant()).Distinct().Count() == assets.Count;
                notes.Add(candidate);
                // Explorer can grant the Markdown file and its Attachments directory as
                // two selected items. A path from the note alone never opens that directory.
                if (names.Any(note.UsesAttachmentFolder) && !String.IsNullOrEmpty(body.Path)) {
                    string expected = Path.Combine(Path.GetDirectoryName(body.Path), "Attachments");
                    var folders = items.OfType<StorageFolder>().Where(f => String.Equals(f.Path,expected,StringComparison.OrdinalIgnoreCase)).ToList();
                    if (folders.Count != 1) continue;
                    candidate.ClaimedFolder = folders[0];
                    if (!note.UnsupportedReference && names.Count <= 255 && names.All(note.UsesAttachmentFolder)) {
                        using (var tree = new Tree(candidate.ClaimedFolder,null)) {
                            var children = await tree.Children(255);
                            if (children.All(x => x is StorageFile) && children.Count == names.Count
                                && new HashSet<string>(names,StringComparer.Ordinal).SetEquals(children.Select(x => x.Name))) {
                                candidate.Folder = candidate.ClaimedFolder;
                                candidate.Complete = true;
                            }
                        }
                    }
                }
            } catch { selected[entry.index] = Refused(body.Name); }
        }
        // Resolve ownership across the whole gesture. Two bodies referencing the same
        // asset, or one note trying to adopt another note, are ambiguous.
        var claims = notes.SelectMany(c => c.Assets).GroupBy(f => f).ToDictionary(g => g.Key,g => g.Count());
        var bodies = new HashSet<StorageFile>(notes.Select(c => c.Body));
        var folderClaims = notes.Where(c => c.ClaimedFolder != null).GroupBy(c => c.ClaimedFolder).ToDictionary(g => g.Key,g => g.Count());
        var consumed = new HashSet<IStorageItem>();
        foreach (var c in notes) {
            bool complete = c.Complete && !claims.ContainsKey(c.Body)
                && c.Assets.All(f => claims[f] == 1 && !bodies.Contains(f))
                && (c.ClaimedFolder == null || folderClaims[c.ClaimedFolder] == 1);
            var inputs = c.Assets.Select(f => new ShareNote.Asset { Name = f.Name, Open = () => f.OpenStreamForReadAsync() }).ToList();
            selected[c.Index] = complete ? new StorageSelection(c.Name, async delegate {
                using (var stream = await c.Body.OpenStreamForReadAsync()) {
                    var current = ShareNote.Utf8.GetString(await Read(stream, ShareNote.BodyLimit));
                    if (!c.Note.Matches(current)) throw new InvalidDataException();
                }
                if (c.Folder == null) await SaveNote(c.Name,c.Note,inputs);
                else using (var tree = new Tree(c.Folder,null)) {
                    await SaveFolderNote(tree,c.Body,c.Note,await tree.Children(255));
                }
            }) : Refused(c.Name);
            if (c.Folder != null) consumed.Add(c.Folder);
            foreach (var f in c.Assets)
                if (!bodies.Contains(f) && c.Assets.Count(x => x.Name == f.Name) == 1) consumed.Add(f);
        }
        return selected.Where((s,i) => !consumed.Contains(items[i])).ToList();
    }

    private sealed class Candidate
    {
        internal int Index;
        internal string Name;
        internal StorageFile Body;
        // Eligibility to claim a folder and successfully matching its entire inventory
        // are distinct. An incomplete competing note still makes ownership ambiguous.
        internal StorageFolder ClaimedFolder;
        internal StorageFolder Folder;
        internal ShareNote Note;
        internal List<StorageFile> Assets;
        internal bool Complete;
    }

    // When both grants have filesystem paths, the relative source relationship must
    // agree. Names alone cannot turn an unrelated, same-named selection into an asset.
    private static bool Related(StorageFile body, ShareNote note, StorageFile file)
    {
        if (String.IsNullOrEmpty(body.Path) || String.IsNullOrEmpty(file.Path)) return true;
        string dir = Path.GetDirectoryName(body.Path);
        return (note.UsesAttachmentFolder(file.Name) && String.Equals(
            Path.Combine(dir, "Attachments", file.Name), file.Path, StringComparison.OrdinalIgnoreCase))
            || (note.UsesSibling(file.Name) && String.Equals(
                Path.Combine(dir, file.Name), file.Path, StringComparison.OrdinalIgnoreCase));
    }

    private static StorageSelection Refused(string name)
    {
        return new StorageSelection(name, delegate { throw new InvalidDataException(); });
    }
    private static bool IsMarkdown(StorageFile file)
    {
        string extension = Path.GetExtension(file.Name);
        return extension.Equals(".md", StringComparison.OrdinalIgnoreCase)
            || extension.Equals(".markdown", StringComparison.OrdinalIgnoreCase);
    }
    internal static async Task<byte[]> Read(Stream input, int limit)
    {
        if (input.Length < 0 || input.Length > limit) throw new InvalidDataException();
        using (var output = new MemoryStream((int)input.Length)) {
            await ShareNote.CopyExact(input, output, input.Length);
            return output.ToArray();
        }
    }

    private static async Task SaveNote(string name, ShareNote note, List<ShareNote.Asset> assets)
    {
        using (var output = Custody.Scratch()) {
            await note.Write(output, Path.ChangeExtension(name, ".md"), assets);
            output.Position = 0;
            await Custody.Save(Path.ChangeExtension(name, ".solnote"), output, output.Length);
        }
    }

    // Directory traversal accepts actual granted child objects, one level at a time.
    // Pin local directories without following reparse points and deny rename/write
    // while descendants are copied. Refuse providers that cannot establish containment.
    private const uint Reparse = 0x400, Directory = 0x10;
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern SafeFileHandle CreateFile(string path, uint access, uint share, IntPtr security,
        uint creation, uint flags, IntPtr template);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern uint GetFinalPathNameByHandle(SafeFileHandle handle, StringBuilder path, uint count, uint flags);
    [StructLayout(LayoutKind.Sequential)]
    private struct AttributeTag { internal uint Attributes, Tag; }
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetFileInformationByHandleEx(SafeFileHandle handle, int info, out AttributeTag tag, uint size);

    private static SafeFileHandle Pin(IStorageItem item, StorageFolder parent, bool directory)
    {
        string path = item.Path;
        // Folder exports must be local, with verifiable filesystem semantics.
        if (String.IsNullOrEmpty(path) || path.Length < 3 || path[1] != ':' || path[2] != '\\'
            || (parent != null && (!ShareNote.ValidLeaf(item.Name)
                || !String.Equals(Path.Combine(parent.Path, item.Name), path, StringComparison.OrdinalIgnoreCase))))
            throw new InvalidDataException();
        var handle = CreateFile(path, 0x80, 1, IntPtr.Zero, 3, 0x02200000, IntPtr.Zero);
        try {
            AttributeTag tag;
            if (handle.IsInvalid || !GetFileInformationByHandleEx(handle, 9, out tag, 8)
                || (tag.Attributes & Reparse) != 0 || ((tag.Attributes & Directory) != 0) != directory)
                throw new InvalidDataException();
            var final = new StringBuilder(32768);
            uint length = GetFinalPathNameByHandle(handle, final, (uint)final.Capacity, 0);
            if (length == 0 || length >= final.Capacity
                || !String.Equals(final.ToString(), @"\\?\" + path, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException();
            return handle;
        } catch { handle.Dispose(); throw; }
    }

    internal sealed class Tree : IDisposable
    {
        internal readonly StorageFolder Folder;
        private readonly SafeFileHandle pin;
        internal Tree(StorageFolder folder, StorageFolder parent)
        {
            Folder = folder;
            pin = Pin(folder, parent, true);
        }
        internal async Task<IReadOnlyList<IStorageItem>> Children(uint maximum)
        {
            var items = await Folder.GetItemsAsync(0, maximum + 1);
            if (items.Count > maximum) throw new InvalidDataException();
            return items.ToList();
        }
        internal async Task<ulong> Length(StorageFile file)
        {
            using (Pin(file, Folder, false)) return (await file.GetBasicPropertiesAsync()).Size;
        }
        internal async Task<Stream> Open(StorageFile file)
        {
            // Keep the pin until the broker returns an open read stream to the same object.
            using (Pin(file, Folder, false)) return await file.OpenStreamForReadAsync();
        }
        public void Dispose() { pin.Dispose(); }
    }

    private static async Task SaveFolder(StorageFolder folder)
    {
        using (var root = new Tree(folder, null)) {
            var top = await root.Children(257);
            if (await AppleJournalShare.SaveFolder(root, top)) return;
            var bodies = top.OfType<StorageFile>().Where(IsMarkdown).ToList();
            if (bodies.Count != 1) throw new InvalidDataException();
            var body = bodies[0];
            byte[] bytes;
            using (var source = await root.Open(body)) bytes = await Read(source, ShareNote.BodyLimit);
            if (top.Count == 1) {
                string text = ShareNote.Utf8.GetString(bytes);
                if (text.Contains("Attachments/") || text.Contains("![")) {
                    var declared = ShareNote.Parse(text);
                    if (declared.Names.Any()) throw new InvalidDataException();
                }
                using (var source = new MemoryStream(bytes, false)) await Custody.Save(body.Name, source, bytes.Length);
                return;
            }
            var note = ShareNote.Parse(ShareNote.Utf8.GetString(bytes));
            if (top.Count == 2 && top.OfType<StorageFolder>().Any(f => f.Name == "Attachments")) {
                using (var sub = new Tree(top.OfType<StorageFolder>().Single(), folder)) {
                    var children = await sub.Children(255);
                    await SaveFolderNote(sub, body, note, children);
                }
            } else {
                await SaveFolderNote(root, body, note, top.Where(x => x != body).ToList());
            }
        }
    }
    private static async Task SaveFolderNote(Tree parent, StorageFile body, ShareNote note, IReadOnlyList<IStorageItem> children)
    {
        if (children.Count > 255 || children.Any(x => !(x is StorageFile))) throw new InvalidDataException();
        var assets = children.Cast<StorageFile>()
            .Select(f => new ShareNote.Asset { Name = f.Name, Open = () => parent.Open(f) }).ToList();
        await SaveNote(body.Name, note, assets);
    }
}
