// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

// The journal's SOLNOTE1 contract. Resolve only explicit Markdown destinations.
// A supplied name is an identifier in this selection, never a location to open.
internal sealed class ShareNote
{
    internal const int BodyLimit = 4 * 1024 * 1024, PackageLimit = 128 * 1024 * 1024;
    internal static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);
    private readonly string markdown;
    private readonly List<Link> links = new List<Link>();
    private sealed class Link { internal int At, Length; internal string Leaf; }
    [Flags]
    private enum SourceLocation { Sibling = 1, Attachments = 2 }
    private readonly Dictionary<string,SourceLocation> sources = new Dictionary<string,SourceLocation>(StringComparer.Ordinal);
    internal IEnumerable<string> Names { get { return sources.Keys; } }

    internal static bool ValidLeaf(string s)
    {
        return !String.IsNullOrEmpty(s) && !s.StartsWith(".", StringComparison.Ordinal)
            && !s.Any(c => Char.IsControl(c) || "/\\:?#%".Contains(c)) && Utf8.GetByteCount(s) <= 1012;
    }

    internal bool UsesAttachmentFolder(string name)
    {
        return (sources[name] & SourceLocation.Attachments) != 0;
    }
    internal bool UsesSibling(string name) { return (sources[name] & SourceLocation.Sibling) != 0; }
    internal bool UnsupportedReference { get; private set; }
    internal bool HasImageReference { get; private set; }

    private sealed class Definition
    {
        internal string Destination;
        internal int At;
    }
    private sealed class Reference
    {
        internal string Id;
        internal bool Image, Explicit;
    }
    private static string Id(string label)
    {
        return System.Text.RegularExpressions.Regex.Replace(label.Trim(), @"\s+", " ");
    }
    private void AddDestination(string dest, int at, bool image)
    {
        HasImageReference |= image;
        if (dest.StartsWith("#", StringComparison.Ordinal) || dest.StartsWith("http://", StringComparison.Ordinal)
            || dest.StartsWith("https://", StringComparison.Ordinal) || dest.StartsWith("mailto:", StringComparison.Ordinal)) {
            if (image) UnsupportedReference = true;
            return;
        }
        string path = Uri.UnescapeDataString(dest);
        bool inFolder = path.StartsWith("Attachments/", StringComparison.Ordinal);
        string name = inFolder ? path.Substring(12) : path.StartsWith("./", StringComparison.Ordinal) ? path.Substring(2) : path;
        if (!ValidLeaf(name) || links.Count >= 8192) throw new InvalidDataException();
        SourceLocation previous;
        sources.TryGetValue(name, out previous);
        var location = inFolder ? SourceLocation.Attachments : SourceLocation.Sibling;
        // SOLNOTE1 has one namespace under Attachments/. Distinct source paths
        // with the same basename cannot both occupy that member.
        if (previous != 0 && previous != location) UnsupportedReference = true;
        sources[name] = previous | location;
        links.Add(new Link { At = at, Length = dest.Length, Leaf = name });
    }

    internal bool Matches(string current) { return String.Equals(markdown, current, StringComparison.Ordinal); }
    private ShareNote(string body) { markdown = body; }
    private static int Run(string s, int i)
    {
        int j = i + 1;
        while (j < s.Length && s[j] == s[i]) ++j;
        return j - i;
    }

    // Accept the unambiguous inline-link export shape. Code spans, fenced blocks and
    // escaped examples cannot establish relationships. Other markup that could hide
    // relationships is refused when constructing a package.
    internal static ShareNote Parse(string body)
    {
        if (Utf8.GetByteCount(body) > BodyLimit) throw new InvalidDataException();
        var note = new ShareNote(body);
        var definitions = new Dictionary<string, Definition>(StringComparer.OrdinalIgnoreCase);
        var references = new List<Reference>();
        int fence = 0, ticks = 0, bracket = 0, labelStart = 0;
        char marker = '\0';
        for (int i = 0; i < body.Length;) {
            if (i == 0 || body[i - 1] == '\n') {
                int j = i;
                while (j < body.Length && body[j] == ' ') ++j;
                bool indented = j - i >= 4 || (j < body.Length && body[j] == '\t');
                bool atFence = !indented && j < body.Length && (body[j] == '~' || body[j] == '`')
                    && Run(body, j) >= 3;
                if (fence != 0 || (ticks == 0 && (atFence || indented))) {
                    int end = body.IndexOf('\n', i);
                    if (end < 0) end = body.Length;
                    if (atFence) {
                        int width = Run(body, j);
                        if (fence == 0) { fence = width; marker = body[j]; }
                        else if (body[j] == marker && width >= fence && String.IsNullOrWhiteSpace(body.Substring(j + width, end - j - width))) fence = 0;
                    }
                    bracket = 0;
                    i = end + 1;
                    continue;
                }
            }
            char c = body[i++];
            if (c == '`') {
                int width = Run(body, i - 1);
                if (ticks == 0) ticks = width;
                else if (ticks == width) ticks = 0;
                i += width - 1;
                continue;
            }
            if (ticks != 0) continue;
            if (c == '\\') { if (i < body.Length) ++i; continue; }
            if (c == '<' && i < body.Length && (Char.IsLetter(body[i]) || "/!?".Contains(body[i]))) throw new InvalidDataException();
            if (c == '[') {
                if (bracket == 0) labelStart = i;
                ++bracket;
                continue;
            }
            if (c != ']' || bracket == 0) continue;
            --bracket;
            if (bracket != 0) {
                if (i < body.Length && (body[i] == '(' || body[i] == '[')) throw new InvalidDataException();
                continue;
            }
            bool image = labelStart >= 2 && body[labelStart - 2] == '!';
            string label = body.Substring(labelStart, i - 1 - labelStart);
            if (i < body.Length && body[i] == ':') {
                int line = body.LastIndexOf('\n', labelStart - 1) + 1;
                if (labelStart - 1 - line <= 3 && body.Substring(line, labelStart - 1 - line).All(ch => ch == ' ')) {
                    ++i;
                    while (i < body.Length && (body[i] == ' ' || body[i] == '\t')) ++i;
                    bool angled = i < body.Length && body[i] == '<';
                    if (angled) ++i;
                    int atDefinition = i;
                    while (i < body.Length && (angled ? body[i] != '>' && body[i] != '\n' && body[i] != '\r' : !Char.IsWhiteSpace(body[i]))) ++i;
                    if (i == atDefinition || (angled && (i >= body.Length || body[i] != '>'))) throw new InvalidDataException();
                    string id = Id(label);
                    if (definitions.Count >= 8192 || definitions.ContainsKey(id)) throw new InvalidDataException();
                    definitions.Add(id, new Definition { At = atDefinition, Destination = body.Substring(atDefinition, i - atDefinition) });
                    int end = body.IndexOf('\n', i);
                    i = end < 0 ? body.Length : end + 1;
                    continue;
                }
            }
            if (i >= body.Length || body[i] != '(') {
                bool explicitId = i < body.Length && body[i] == '[';
                string reference = label;
                if (explicitId) {
                    int close = body.IndexOf(']', i + 1);
                    if (close < 0) throw new InvalidDataException();
                    if (close > i + 1) reference = body.Substring(i + 1, close - i - 1);
                    i = close + 1;
                }
                if (references.Count >= 8192) throw new InvalidDataException();
                references.Add(new Reference { Id = Id(reference), Image = image, Explicit = explicitId });
                continue;
            }
            int at = ++i;
            while (at < body.Length && (body[at] == ' ' || body[at] == '\t')) ++at;
            bool angle = at < body.Length && body[at] == '<';
            if (angle) ++at;
            int to = at, depth = 0;
            while (to < body.Length) {
                char d = body[to];
                if (d == '\\' || d == '\r' || d == '\n') throw new InvalidDataException();
                if (angle ? d == '>' : Char.IsWhiteSpace(d) || (d == ')' && depth == 0)) break;
                if (!angle && d == '(') ++depth;
                if (!angle && d == ')') --depth;
                ++to;
            }
            if (to >= body.Length || to == at) throw new InvalidDataException();
            i = angle ? to + 1 : to;
            while (i < body.Length && (body[i] == ' ' || body[i] == '\t')) ++i;
            // Accept an optional quoted Markdown title but never interpret its contents as links.
            if (i < body.Length && (body[i] == '"' || body[i] == '\'')) {
                char quote = body[i++];
                while (i < body.Length && body[i] != quote) {
                    if (body[i] == '\\') ++i;
                    ++i;
                }
                if (i >= body.Length) throw new InvalidDataException();
                ++i;
                while (i < body.Length && (body[i] == ' ' || body[i] == '\t')) ++i;
            }
            if (i >= body.Length || body[i++] != ')') throw new InvalidDataException();
            note.AddDestination(body.Substring(at, to - at), at, image);
        }
        if (ticks != 0) throw new InvalidDataException();
        var used = new HashSet<int>();
        foreach (var reference in references) {
            Definition definition;
            if (!definitions.TryGetValue(reference.Id, out definition)) {
                if (reference.Image && reference.Explicit) throw new InvalidDataException();
                continue;
            }
            // A reference definition can serve a link and an image. Every use must
            // meet the image rule, even if its destination was already scheduled.
            if (used.Add(definition.At)) note.AddDestination(definition.Destination, definition.At, reference.Image);
            else if (reference.Image) {
                note.HasImageReference = true;
                if (!note.links.Any(l => l.At == definition.At)) note.UnsupportedReference = true;
            }
        }
        note.links.Sort((a,b) => a.At.CompareTo(b.At));
        return note;
    }

    internal sealed class Asset
    {
        internal string Name;
        internal Func<Task<Stream>> Open;
    }

    internal async Task Write(Stream output, string name, IList<Asset> assets)
    {
        if (UnsupportedReference || !ValidLeaf(name) || assets.Count < 1 || assets.Count > 255) throw new InvalidDataException();
        var byName = assets.ToDictionary(x => x.Name, StringComparer.Ordinal);
        var expected = new HashSet<string>(Names, StringComparer.Ordinal);
        if (!expected.SetEquals(byName.Keys) || assets.Any(x => !ValidLeaf(x.Name))
            || assets.Select(x => x.Name.Normalize().ToLowerInvariant()).Distinct().Count() != assets.Count)
            throw new InvalidDataException();
        // The journal renders native image formats inline. Convert eligible native
        // photo attachments once, retain original bytes when WIC has no rendition.
        var originals = new HashSet<string>(assets.Select(a => a.Name.Normalize()), StringComparer.OrdinalIgnoreCase);
        var names = assets.ToDictionary(a => a.Name, a => a.Name, StringComparer.Ordinal);
        var converted = new Dictionary<string,FileStream>(StringComparer.Ordinal);
        try {
            long staged = 0;
            foreach (var a in assets) {
                string ext = Path.GetExtension(a.Name).ToLowerInvariant();
                if (ext != ".heic" && ext != ".heif" && ext != ".tif" && ext != ".tiff") continue;
                var jpeg = Custody.Scratch();
                try {
                    using (var original = await a.Open()) {
                        if (original.Length == 0 || original.Length > PackageLimit - staged) throw new InvalidDataException();
                        try { await ShareImages.Jpeg(original, jpeg); }
                        catch (Exception) { jpeg.SetLength(0); }
                    }
                    if (jpeg.Length == 0 || jpeg.Length > PackageLimit - staged) continue;
                    string stem = Path.GetFileNameWithoutExtension(a.Name), candidate = stem + ".jpg";
                    for (int i = 2; !originals.Add(candidate.Normalize()); ++i)
                        candidate = stem + "-" + i + ".jpg";
                    if (!ValidLeaf(candidate)) continue;
                    staged += jpeg.Length;
                    names[a.Name] = candidate;
                    converted.Add(a.Name,jpeg);
                    jpeg = null;
                } finally { if (jpeg != null) jpeg.Dispose(); }
            }
            await WriteFiles(output,name,assets,names,converted);
        } finally { foreach (var temp in converted.Values) temp.Dispose(); }
    }

    private async Task WriteFiles(Stream output, string name, IList<Asset> assets,
        Dictionary<string,string> names, Dictionary<string,FileStream> converted)
    {
        var rendered = new StringBuilder();
        int cursor = 0;
        foreach (var link in links) {
            rendered.Append(markdown, cursor, link.At - cursor);
            rendered.Append("Attachments/").Append(Uri.EscapeDataString(names[link.Leaf]));
            cursor = link.At + link.Length;
        }
        rendered.Append(markdown, cursor, markdown.Length - cursor);
        byte[] body = Utf8.GetBytes(rendered.ToString());
        if (body.Length == 0 || body.Length > BodyLimit) throw new InvalidDataException();

        // File lengths belong to the grant-backed streams. Reopen for the body copy and
        // check its length again. One active provider stream suffices for even large notes.
        var sorted = assets.OrderBy(x => BitConverter.ToString(Utf8.GetBytes(names[x.Name])), StringComparer.Ordinal).ToList();
        var files = new List<object> { new { path = name, size = body.Length } };
        var lengths = new List<long>();
        long total = body.Length;
        foreach (var asset in sorted) {
            FileStream temp;
            long length;
            if (converted.TryGetValue(asset.Name,out temp)) length = temp.Length;
            else using (var input = await asset.Open()) length = input.Length;
            if (length <= 0 || length > PackageLimit - total) throw new InvalidDataException();
            total += length;
            lengths.Add(length);
            files.Add(new { path = "Attachments/" + names[asset.Name], size = length });
        }
        byte[] manifest = Utf8.GetBytes(new JavaScriptSerializer().Serialize(new { body = name, files = files }));
        if (manifest.Length > 1024 * 1024 || total + manifest.Length + 12 > PackageLimit) throw new InvalidDataException();
        byte[] header = Encoding.ASCII.GetBytes("SOLNOTE1");
        await output.WriteAsync(header, 0, header.Length);
        byte[] lengthBytes = BitConverter.GetBytes(System.Net.IPAddress.HostToNetworkOrder(manifest.Length));
        await output.WriteAsync(lengthBytes, 0, 4);
        await output.WriteAsync(manifest, 0, manifest.Length);
        await output.WriteAsync(body, 0, body.Length);
        for (int i = 0; i < sorted.Count; ++i) {
            FileStream temp;
            if (converted.TryGetValue(sorted[i].Name,out temp)) {
                temp.Position = 0;
                await CopyExact(temp,output,lengths[i]);
            } else using (var source = await sorted[i].Open()) await CopyExact(source, output, lengths[i]);
        }
    }

    internal static async Task CopyExact(Stream source, Stream target, long expected)
    {
        byte[] buffer = new byte[65536];
        while (expected > 0) {
            int count = await source.ReadAsync(buffer, 0, (int)Math.Min(expected, buffer.Length));
            if (count == 0) throw new EndOfStreamException();
            await target.WriteAsync(buffer, 0, count);
            expected -= count;
        }
        if (await source.ReadAsync(buffer, 0, 1) != 0) throw new InvalidDataException();
    }
}
