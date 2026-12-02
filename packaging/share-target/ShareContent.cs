// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.IO;
using System.Linq;
using System.Text;

internal static class ShareContent
{
    internal static string HttpAddress(Uri uri)
    {
        return uri != null && uri.IsAbsoluteUri &&
            (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp)
            ? uri.OriginalString : null;
    }

    internal static string WithLink(string text, string link)
    {
        if (String.IsNullOrWhiteSpace(text)) return link;
        if (link == null) return text;
        // A different URL may share the entire prefix of this address.
        foreach (string word in text.Split((char[])null, StringSplitOptions.RemoveEmptyEntries)) {
            string token = word.Trim('<', '>', '"', '\'', '(', ')');
            if (token == link || token.TrimEnd('.', ',') == link) return text;
        }
        Uri standalone;
        if (Uri.TryCreate(text.Trim(), UriKind.Absolute, out standalone) &&
            standalone.AbsoluteUri == new Uri(link).AbsoluteUri) return text;
        return text.TrimEnd() + Environment.NewLine + link;
    }

    // Explorer and several app senders supply the selected path or filename as
    // their Text alternate. Only independent owner content belongs in a caption.
    internal static bool IsFileAlternate(string text, string name, string path)
    {
        if (String.IsNullOrWhiteSpace(text)) return true;
        string value = text.Trim().Trim('"');
        if (String.Equals(value, name, StringComparison.OrdinalIgnoreCase) ||
            String.Equals(value, path, StringComparison.OrdinalIgnoreCase)) return true;
        Uri uri;
        return path != null && Uri.TryCreate(value, UriKind.Absolute, out uri) && uri.IsFile &&
            String.Equals(uri.LocalPath, path, StringComparison.OrdinalIgnoreCase);
    }

    internal static string DocumentName(string title, string extension)
    {
        string fallback = "text." + extension;
        if (String.IsNullOrWhiteSpace(title) || title.Length > 100 ||
            title.Any(c => Char.IsControl(c) || "<>:\"/\\|?*".Contains(c))) return fallback;
        string name = title.Trim().TrimEnd('.', ' ');
        if (name.Length == 0 || name.StartsWith(".")) return fallback;
        return name.EndsWith("." + extension, StringComparison.OrdinalIgnoreCase)
            ? name : name + "." + extension;
    }

    internal static byte[] RichTextBytes(string rtf)
    {
        // WinRT exposes a string; keep original one-byte RTF data and encode
        // other UTF-16 units using the RTF Unicode representation.
        using (var output = new MemoryStream()) {
            foreach (char c in rtf) {
                if (c <= 255) output.WriteByte((byte)c);
                else {
                    byte[] escape = Encoding.ASCII.GetBytes("{\\uc1\\u" +
                        unchecked((short)c).ToString(System.Globalization.CultureInfo.InvariantCulture) + "?}");
                    output.Write(escape, 0, escape.Length);
                }
            }
            return output.ToArray();
        }
    }
}
