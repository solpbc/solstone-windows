// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Net;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Windows.ApplicationModel.DataTransfer;
using Windows.Data.Html;
using Windows.Storage;
using Windows.Storage.Streams;

// Convert sender-supplied inline drawings into the journal's attached-note format.
// Resolve against grants in this operation only. Never open an address from HTML.
internal sealed class ShareHtml
{
    internal string Name;
    internal readonly HashSet<IStorageItem> Files = new HashSet<IStorageItem>();
    private readonly List<ShareNote.Asset> assets = new List<ShareNote.Asset>();
    private string markdown;
    private string bodyName;
    internal bool Complete { get { return !incomplete; } }
    private bool incomplete;
    private static readonly Regex Tags = new Regex(@"<!--.*?-->|<(?:[^>'""]|'[^']*'|""[^""]*"")*>",
        RegexOptions.Singleline, TimeSpan.FromSeconds(1));
    private static readonly Regex Image = new Regex(@"^<img(?=[\s/>])", RegexOptions.IgnoreCase);
    private static readonly Regex Attributes = new Regex(@"\s+([^\s=/'"">]+)\s*=\s*(?:""([^""]*)""|'([^']*)'|([^\s>]+))",
        RegexOptions.Singleline, TimeSpan.FromSeconds(1));

    internal static ShareHtml Plan(string html, string title,
        IReadOnlyDictionary<string, RandomAccessStreamReference> resources, IReadOnlyList<IStorageItem> files)
    {
        if (String.IsNullOrEmpty(html) || html.IndexOf("<img", StringComparison.OrdinalIgnoreCase) < 0)
            return null;
        if (Encoding.UTF8.GetByteCount(html) > ShareNote.BodyLimit) throw new InvalidDataException();
        var plan = new ShareHtml();
        plan.bodyName = ShareContent.DocumentName(title, "md");
        if (!ShareNote.ValidLeaf(plan.bodyName)) plan.bodyName = "note.md";
        plan.Name = Path.ChangeExtension(plan.bodyName, "solnote");
        var replacements = new List<string>();
        string marker = Guid.NewGuid().ToString("N");
        var bySource = new Dictionary<string,string>(StringComparer.Ordinal);
        string tokenized = Tags.Replace(html, tag => {
            if (!Image.IsMatch(tag.Value)) return tag.Value;
            if (replacements.Count >= 8192) throw new InvalidDataException();
            var src = Attributes.Matches(tag.Value).Cast<Match>()
                .FirstOrDefault(m => m.Groups[1].Value.Equals("src", StringComparison.OrdinalIgnoreCase));
            if (src == null) { plan.incomplete = true; return ""; }
            string key = WebUtility.HtmlDecode(src.Groups.Cast<Group>().Skip(2).First(g => g.Success).Value);
            string leaf;
            if (!bySource.TryGetValue(key, out leaf)) {
                var matching = files.OfType<StorageFile>().Where(f => key == f.Name ||
                    key == "Attachments/" + f.Name || key == Uri.EscapeDataString(f.Name) ||
                    key == "Attachments/" + Uri.EscapeDataString(f.Name)).ToList();
                RandomAccessStreamReference reference;
                Func<Task<Stream>> open;
                if (matching.Count == 1) {
                    var f = matching[0];
                    leaf = f.Name;
                    open = () => f.OpenStreamForReadAsync();
                    plan.Files.Add(f);
                } else if (matching.Count == 0 && resources != null && resources.TryGetValue(key, out reference)) {
                    int slash = key.LastIndexOf('/');
                    leaf = key.Substring(slash + 1);
                    if (leaf.StartsWith("cid:", StringComparison.OrdinalIgnoreCase)) leaf = leaf.Substring(4);
                    if (!ShareNote.ValidLeaf(leaf)) leaf = "drawing-" + (plan.assets.Count + 1);
                    open = async () => (await reference.OpenReadAsync()).AsStreamForRead();
                } else { plan.incomplete = true; return ""; }
                if (!ShareNote.ValidLeaf(leaf) || plan.assets.Any(a => String.Equals(a.Name, leaf, StringComparison.OrdinalIgnoreCase)))
                    plan.incomplete = true;
                plan.assets.Add(new ShareNote.Asset {Name = leaf, Open = open});
                if (plan.assets.Count > 255) throw new InvalidDataException();
                bySource.Add(key, leaf);
            }
            replacements.Add("![](Attachments/" + Uri.EscapeDataString(leaf) + ")");
            return marker + (replacements.Count - 1) + marker;
        });
        if (plan.assets.Count == 0) return null;
        string plain = HtmlUtilities.ConvertToText(tokenized);
        // Escape body punctuation before inserting our own Markdown image destinations.
        var rendered = new StringBuilder();
        foreach (char c in plain) {
            if ("\\`*_{}[]<>#!|~".IndexOf(c) >= 0) rendered.Append('\\');
            rendered.Append(c);
        }
        string escaped = rendered.ToString();
        int visible = 0;
        plan.markdown = Regex.Replace(escaped, marker + @"([0-9]+)" + marker, m => {
            int index = Int32.Parse(m.Groups[1].Value);
            ++visible;
            return replacements[index];
        });
        if (visible != replacements.Count) plan.incomplete = true;
        return plan;
    }

    internal async Task Save()
    {
        if (incomplete) throw new InvalidDataException();
        using (var output = Custody.Scratch()) {
            await ShareNote.Parse(markdown).Write(output, bodyName, assets);
            output.Position = 0;
            await Custody.Save(Name, output, output.Length);
        }
    }
}
