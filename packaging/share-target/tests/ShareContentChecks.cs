// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Streams;

internal static class ShareContentChecks
{
    private static void Expect(bool ok, string description)
    {
        if (!ok) throw new InvalidDataException(description);
    }

    internal static async Task Run()
    {
        const string address = "https://example.invalid/book?x=1#note";
        const string caption = "Keep this page for Tuesday.";
        const string fileName = "meeting notes.pdf";
        const string path = @"C:\fixtures\meeting notes.pdf";
        Expect(ShareContent.HttpAddress(new Uri(address)) == address, "preserve literal HTTP link");
        Expect(ShareContent.HttpAddress(new Uri("file:///C:/fixtures/meeting.pdf")) == null, "local URI is not a web link");
        Expect(ShareContent.WithLink(address, address) == address, "duplicated URL");
        Expect(ShareContent.WithLink(caption + " " + address, address) == caption + " " + address, "link inside caption");
        Expect(ShareContent.WithLink(caption, address) == caption + Environment.NewLine + address, "distinct caption and link");
        Expect(ShareContent.IsFileAlternate(fileName, fileName, path), "filename alternate");
        Expect(ShareContent.IsFileAlternate(path, fileName, path), "path alternate");
        Expect(ShareContent.IsFileAlternate(new Uri(path).AbsoluteUri, fileName, path), "file URI alternate");
        Expect(!ShareContent.IsFileAlternate(caption, fileName, path), "independent caption");
        const string rtf = @"{\rtf1\ansi before \b after\b0}";
        Expect(ShareContent.RichTextBytes(rtf).SequenceEqual(Encoding.ASCII.GetBytes(rtf)), "RTF byte preservation");
        await GrantedHtmlResource();
    }

    private static async Task GrantedHtmlResource()
    {
        byte[] original = { 11, 22, 33, 44 };
        var empty = new IStorageItem[0];
        using (var resource = new InMemoryRandomAccessStream()) {
            using (var writer = new DataWriter(resource.GetOutputStreamAt(0))) {
                writer.WriteBytes(original);
                await writer.StoreAsync();
                await writer.FlushAsync();
            }
            var data = new DataPackage();
            const string image = "<img src='ink.png'>";
            data.SetHtmlFormat(HtmlFormatHelper.CreateHtmlFormat("<p>Before " + image + " middle " + image + " after</p>"));
            data.ResourceMap.Add("ink.png", RandomAccessStreamReference.CreateFromStream(resource));
            var view = data.GetView();
            string fragment = HtmlFormatHelper.GetStaticFragment(await view.GetHtmlFormatAsync());
            var grants = await view.GetResourceMapAsync();
            var plan = ShareHtml.Plan(fragment, "Owner note", grants, empty);
            Expect(plan != null, "HTML image supplied through the resource map");
            await plan.Save();

            var bytes = Custody.Bytes;
            Expect(Custody.Name == "Owner note.solnote" && Encoding.ASCII.GetString(bytes, 0, 8) == "SOLNOTE1", "attached note output");
            int length = System.Net.IPAddress.NetworkToHostOrder(BitConverter.ToInt32(bytes, 8));
            var manifest = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(Encoding.UTF8.GetString(bytes, 12, length));
            var members = (System.Collections.IList)manifest["files"];
            var body = (Dictionary<string, object>)members[0];
            var asset = (Dictionary<string, object>)members[1];
            Expect(members.Count == 2 && (string)asset["path"] == "Attachments/ink.png", "one resource for two placements");
            int size = (int)body["size"];
            string text = Encoding.UTF8.GetString(bytes, 12 + length, size);
            string[] spans = text.Split(new[] { "![](Attachments/ink.png)" }, StringSplitOptions.None);
            Expect(spans.Length == 3 && spans[0].Contains("Before") && spans[1].Contains("middle") && spans[2].Contains("after"), "drawing placement");
            Expect(bytes.Skip(12 + length + size).SequenceEqual(original), "original drawing bytes");

            Expect(ShareHtml.Plan("<p>No image.</p>", "Owner note", grants, empty) == null, "ordinary HTML has no package");
            Expect(ShareHtml.Plan("<img src='https://example.invalid/unoffered.png'>", "Owner note", grants, empty) == null, "unoffered resource has no package");
            var partial = ShareHtml.Plan("<p>" + image + "<img src='missing.png'></p>", "Owner note", grants, empty);
            var committed = Custody.Bytes;
            try { await partial.Save(); }
            catch (InvalidDataException) {
                Expect(Object.ReferenceEquals(committed, Custody.Bytes), "incomplete note published bytes");
                return;
            }
            throw new InvalidDataException("Incomplete illustrated note was accepted");
        }
    }
}
