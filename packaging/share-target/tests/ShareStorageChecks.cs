// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

// Compile the production storage and package handlers with an in-memory final custody sink.
internal static class Custody
{
    internal static FileStream Scratch()
    {
        return new FileStream(Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString("N")),
            FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None,65536,FileOptions.DeleteOnClose);
    }
    internal static string Name;
    internal static byte[] Bytes;
    internal static async Task Save(string name, Stream stream, long length, string caption = null)
    {
        using (var data = new MemoryStream()) {
            await stream.CopyToAsync(data);
            Check.That(length == data.Length);
            Name = name;
            Bytes = data.ToArray();
        }
    }
}
internal static class ShareImages
{
    internal static Task Jpeg(Stream input, Stream output)
    {
        // WIC has its own coverage. A distinct sentinel tests conversion and member linkage.
        byte[] sentinel = new byte[] { 255,216,255,224,42 };
        return output.WriteAsync(sentinel, 0, sentinel.Length);
    }
}

internal static class Check
{
    internal static void That(bool value) { if (!value) throw new Exception("fixture assertion failed"); }
    private static async Task Rejected(Func<Task> action)
    {
        try { await action(); }
        catch (InvalidDataException) { return; }
        throw new Exception("an incomplete selection was accepted");
    }
    private static async Task SaveFile(StorageFile file)
    {
        using (var stream = await file.OpenStreamForReadAsync()) await Custody.Save(file.Name, stream, stream.Length);
    }
    private static async Task<List<StorageSelection>> Selection(params IStorageItem[] items)
    {
        var data = new DataPackage();
        data.SetStorageItems(items);
        var granted = await ShareStorage.GrantedItems(data.GetView());
        return await ShareStorage.Plan(granted, SaveFile);
    }
    private static void VerifyNote(byte[] asset)
    {
        var b = Custody.Bytes;
        That(Encoding.ASCII.GetString(b,0,8) == "SOLNOTE1");
        int header = System.Net.IPAddress.NetworkToHostOrder(BitConverter.ToInt32(b,8));
        var m = new JavaScriptSerializer().DeserializeObject(Encoding.UTF8.GetString(b,12,header)) as Dictionary<string,object>;
        That((string)m["body"] == "Note.md");
        var entries = (object[])m["files"];
        That(entries.Length == 2);
        var first = (Dictionary<string,object>)entries[0];
        var second = (Dictionary<string,object>)entries[1];
        int size = (int)first["size"];
        string text = Encoding.UTF8.GetString(b,12 + header,size);
        That(text.Contains("one\n![ink](Attachments/pen%202.png)\ntwo"));
        That((string)second["path"] == "Attachments/pen 2.png" && b.Skip(12 + header + size).SequenceEqual(asset));
    }
    private static async Task ConflictingAttachmentClaims(string tmp)
    {
        string root = Path.Combine(tmp, "conflicts");
        string sub = Path.Combine(root, "Attachments");
        Directory.CreateDirectory(sub);
        string body = Path.Combine(root, "note.md");
        File.WriteAllText(body, "![first](ink.png) ![second](Attachments/ink.png)");
        string drawing = Path.Combine(sub, "ink.png");
        File.WriteAllBytes(drawing, new byte[] { 1, 2 });
        var markdown = await StorageFile.GetFileFromPathAsync(body);
        var asset = await StorageFile.GetFileFromPathAsync(drawing);
        var folder = await StorageFolder.GetFolderFromPathAsync(sub);
        var whole = await StorageFolder.GetFolderFromPathAsync(root);
        var untouched = Custody.Bytes;
        await Rejected((await Selection(whole)).Single().Save);
        await Rejected((await Selection(markdown,asset)).Single().Save);
        var fromFolder = await Selection(markdown,folder);
        foreach (var item in fromFolder) await Rejected(item.Save);
        string flatPath = Path.Combine(root,"ink.png");
        File.WriteAllBytes(flatPath, new byte[] { 9, 7 });
        var flat = await StorageFile.GetFileFromPathAsync(flatPath);
        await Rejected((await Selection(markdown,flat)).Single().Save);
        That(Object.ReferenceEquals(untouched,Custody.Bytes));

        // Even though the first note has every member, both claim the same folder.
        // A missing asset in the second note cannot make that folder exclusive.
        File.WriteAllText(body, "![one](Attachments/ink.png)");
        string second = Path.Combine(root,"second.md");
        File.WriteAllText(second, "![one](Attachments/ink.png) ![missing](Attachments/missing.png)");
        var other = await StorageFile.GetFileFromPathAsync(second);
        string fileA = Path.Combine(root,"a.pdf"), fileB = Path.Combine(root,"b.pdf");
        File.WriteAllBytes(fileA, new byte[] { 3 });
        File.WriteAllBytes(fileB, new byte[] { 5 });
        var pdfA = await StorageFile.GetFileFromPathAsync(fileA);
        var pdfB = await StorageFile.GetFileFromPathAsync(fileB);
        var plans = await Selection(markdown,pdfA,other,folder,pdfB);
        That(plans.Select(x => x.Name).SequenceEqual(new[]{markdown.Name,pdfA.Name,other.Name,pdfB.Name}));
        await Rejected(plans[0].Save); await Rejected(plans[2].Save);
        That(Object.ReferenceEquals(untouched,Custody.Bytes));
        await plans[1].Save(); That(Custody.Bytes.SequenceEqual(new byte[]{3}));
        await plans[3].Save(); That(Custody.Bytes.SequenceEqual(new byte[]{5}));
    }

    private static async Task Run(string tmp)
    {
        await ShareContentChecks.Run();
        await ConflictingAttachmentClaims(tmp);
        var note = Path.Combine(tmp,"note");
        var a = Path.Combine(note,"Attachments");
        Directory.CreateDirectory(a);
        byte[] ink = { 2, 4, 6, 8 };
        string notePath = Path.Combine(note,"Note.md"), pdfPath = Path.Combine(tmp,"report.pdf"), imagePath = Path.Combine(a,"pen 2.png");
        File.WriteAllText(notePath,"one\n![ink](Attachments/pen%202.png)\ntwo",new UTF8Encoding(false));
        File.WriteAllBytes(imagePath,ink);
        File.WriteAllBytes(pdfPath,new byte[] { 1, 2 });
        var md = await StorageFile.GetFileFromPathAsync(notePath);
        var pdf = await StorageFile.GetFileFromPathAsync(pdfPath);
        var image = await StorageFile.GetFileFromPathAsync(imagePath);
        var plan = await Selection(md,pdf,image);
        That(plan.Count == 2 && plan[1].Name == pdf.Name);
        await plan[0].Save(); VerifyNote(ink);
        await plan[1].Save(); That(Custody.Name == pdf.Name);
        var attachmentGrant = await StorageFolder.GetFolderFromPathAsync(a);
        plan = await Selection(attachmentGrant,md,pdf);
        That(plan.Count == 2 && plan[0].Name == md.Name && plan[1].Name == pdf.Name);
        await plan[0].Save(); VerifyNote(ink);
        await plan[1].Save(); That(Custody.Name == pdf.Name);
        // A concurrent folder edit between review and acceptance cannot split the note.
        string extra = Path.Combine(a,"unrelated.bin");
        File.WriteAllBytes(extra,new byte[] { 50 });
        await Rejected(plan[0].Save);
        plan = await Selection(md,attachmentGrant,pdf);
        That(plan.Count == 3);
        await Rejected(plan[0].Save); await Rejected(plan[1].Save); await plan[2].Save();
        That(Custody.Name == pdf.Name);
        File.Delete(extra);
        plan = await Selection(md,attachmentGrant,image);
        That(plan.Count == 1);
        await plan[0].Save(); VerifyNote(ink);
        var unrelatedPath = Path.Combine(tmp,"elsewhere","Attachments");
        Directory.CreateDirectory(unrelatedPath);
        File.WriteAllBytes(Path.Combine(unrelatedPath,"pen 2.png"),ink);
        var unrelatedFolder = await StorageFolder.GetFolderFromPathAsync(unrelatedPath);
        plan = await Selection(md,unrelatedFolder,pdf);
        That(plan.Count == 3);
        await Rejected(plan[0].Save); await Rejected(plan[1].Save); await plan[2].Save();
        That(Custody.Name == pdf.Name);
        var folder = await StorageFolder.GetFolderFromPathAsync(note);
        await (await Selection(folder)).Single().Save(); VerifyNote(ink);
        File.WriteAllText(notePath,"one\n![ink](pen%202.png)\ntwo",new UTF8Encoding(false));
        string flat = Path.Combine(note,"pen 2.png");
        File.WriteAllBytes(flat,ink);
        var flatImage = await StorageFile.GetFileFromPathAsync(flat);
        await (await Selection(md,flatImage)).Single().Save(); VerifyNote(ink);
        File.Delete(flat);
        File.WriteAllText(notePath,"![missing](Attachments/missing.png)");
        plan = await Selection(md,pdf);
        await Rejected(plan[0].Save); await plan[1].Save(); That(Custody.Name == pdf.Name);
        await Rejected((await Selection(folder)).Single().Save);
        File.WriteAllText(notePath,"```\n![ink](Attachments/pen%202.png)\n```\n");
        That((await Selection(md,image)).Count == 2);
        File.WriteAllText(notePath,"`![ink](Attachments/pen%202.png)`");
        That((await Selection(md,image)).Count == 2);
        File.WriteAllText(notePath,"one\n![ink][Marker]\ntwo\n\n[marker]: Attachments/pen%202.png",new UTF8Encoding(false));
        plan = await Selection(md,image,pdf);
        That(plan.Count == 2);
        await plan[0].Save();
        That(Custody.Name == "Note.solnote" && Encoding.UTF8.GetString(Custody.Bytes).Contains("[marker]: Attachments/pen%202.png"));
        File.WriteAllText(notePath,"a definition only\n\n[unused]: Attachments/pen%202.png",new UTF8Encoding(false));
        That((await Selection(md,image)).Count == 2);
        File.WriteAllText(notePath,"![local](Attachments/pen%202.png) ![outside](https://example.invalid/img.png)",new UTF8Encoding(false));
        await Rejected((await Selection(md,image)).First().Save);
        File.WriteAllText(notePath,"![missing][x]\n\n[x]: Attachments/absent.png",new UTF8Encoding(false));
        await Rejected((await Selection(md)).Single().Save);
        string readme = Path.Combine(note,"README.md");
        File.WriteAllText(readme,"a separate document");
        var other = await StorageFile.GetFileFromPathAsync(readme);
        File.WriteAllText(notePath,"one\n![ink](Attachments/pen%202.png)\ntwo",new UTF8Encoding(false));
        plan = await Selection(md,other,image,pdf);
        That(plan.Count == 3);
        await plan[0].Save(); VerifyNote(ink);
        await plan[1].Save(); That(Custody.Name == "README.md");
        File.WriteAllText(readme,"![same](Attachments/pen%202.png)");
        plan = await Selection(md,other,image,pdf);
        That(plan.Count == 3);
        await Rejected(plan[0].Save); await Rejected(plan[1].Save);
        await plan[2].Save(); That(Custody.Name == pdf.Name);
        string elsewhere = Path.Combine(tmp, "pen 2.png");
        File.WriteAllBytes(elsewhere,new byte[] { 99 });
        var sameName = await StorageFile.GetFileFromPathAsync(elsewhere);
        plan = await Selection(md,image,sameName);
        That(plan.Count == 2);
        await plan[0].Save(); VerifyNote(ink);
        await plan[1].Save(); That(Custody.Bytes.SequenceEqual(new byte[] { 99 }));
        string picture = Path.Combine(a,"camera.heic");
        File.WriteAllBytes(picture,ink);
        var heic = await StorageFile.GetFileFromPathAsync(picture);
        File.WriteAllText(notePath,"before ![camera](Attachments/camera.heic) after",new UTF8Encoding(false));
        await (await Selection(md,heic)).Single().Save();
        That(Encoding.UTF8.GetString(Custody.Bytes).Contains("![camera](Attachments/camera.jpg)"));
        That(Custody.Bytes.Skip(Custody.Bytes.Length - 5).SequenceEqual(new byte[] { 255,216,255,224,42 }));
        var export = Path.Combine(tmp, "AppleJournalEntries");
        Directory.CreateDirectory(Path.Combine(export,"Entries"));
        Directory.CreateDirectory(Path.Combine(export,"Resources"));
        string html = "<div class='pageContainer'><div class='bodyText'><img src='../Resources/photo.jpeg'></div></div>";
        File.WriteAllText(Path.Combine(export,"Entries","note.html"),html,new UTF8Encoding(false));
        byte[] disguised = { 0,0,0,24,102,116,121,112,104,101,105,99,0,0,0,0,104,101,105,99,0,0,0,0 };
        File.WriteAllBytes(Path.Combine(export,"Resources","photo.jpeg"),disguised);
        File.WriteAllBytes(Path.Combine(export,"Resources","song.m4a"),ink);
        File.WriteAllText(Path.Combine(export,"Resources","photo.json"),"{}");
        var apple = await StorageFolder.GetFolderFromPathAsync(export);
        await (await Selection(apple)).Single().Save();
        using (var zip = new ZipArchive(new MemoryStream(Custody.Bytes),ZipArchiveMode.Read)) {
            using (var s = zip.GetEntry("AppleJournalEntries/Entries/note.html").Open())
            using (var reader = new StreamReader(s)) That(reader.ReadToEnd() == html);
            using (var s = zip.GetEntry("AppleJournalEntries/Resources/photo.jpeg").Open()) That(s.ReadByte() == 255);
            That(zip.GetEntry("AppleJournalEntries/Resources/photo.json") != null);
            That(zip.GetEntry("AppleJournalEntries/Resources/song.m4a").Length == ink.Length);
        }
        string archivePath = Path.Combine(tmp,"AppleJournalEntries.zip");
        using (var zipped = new ZipArchive(File.Create(archivePath),ZipArchiveMode.Create)) {
            foreach (var f in Directory.EnumerateFiles(export,"*",SearchOption.AllDirectories)) {
                string path = "AppleJournalEntries/" + f.Substring(export.Length + 1).Replace('\\','/');
                using (var src = File.OpenRead(f))
                using (var dst = zipped.CreateEntry(path).Open()) src.CopyTo(dst);
            }
        }
        var zipFile = await StorageFile.GetFileFromPathAsync(archivePath);
        await (await Selection(zipFile)).Single().Save();
        That(!File.ReadAllBytes(archivePath).SequenceEqual(Custody.Bytes));
        using (var zipped = new ZipArchive(new MemoryStream(Custody.Bytes),ZipArchiveMode.Read)) {
            using (var photo = zipped.GetEntry("AppleJournalEntries/Resources/photo.jpeg").Open()) That(photo.ReadByte() == 255);
        }
        // The sender's unrelated archive remains an ordinary file with identical bytes.
        string ordinary = Path.Combine(tmp,"example.zip");
        using (var archive = new ZipArchive(File.Create(ordinary),ZipArchiveMode.Create)) archive.CreateEntry("hello");
        await (await Selection(await StorageFile.GetFileFromPathAsync(ordinary))).Single().Save();
        That(File.ReadAllBytes(ordinary).SequenceEqual(Custody.Bytes));
        // A selected directory junction must never grant discovery of its target.
        string reparse = Path.Combine(tmp,"linked");
        using (var p = System.Diagnostics.Process.Start("cmd.exe","/d /c mklink /J \"" + reparse + "\" \"" + export + "\"")) {
            p.WaitForExit(); That(p.ExitCode == 0);
        }
        try { await Rejected((await Selection(await StorageFolder.GetFolderFromPathAsync(reparse))).Single().Save); }
        finally { Directory.Delete(reparse); }
    }
    private static int Main()
    {
        string tmp = Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(tmp);
        try { Run(tmp).GetAwaiter().GetResult(); Console.WriteLine("Storage selection fixtures passed"); return 0; }
        catch (Exception e) { Console.Error.WriteLine(e); return 1; }
        finally { Directory.Delete(tmp,true); }
    }
}
