// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;
using Windows.ApplicationModel.Activation;
using Windows.ApplicationModel.DataTransfer;
using Windows.ApplicationModel.DataTransfer.ShareTarget;
using Windows.Storage;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

internal sealed class Receiver : Form
{
    private readonly ShareOperation operation;
    private readonly ListBox items = new ListBox { Dock = DockStyle.Fill, HorizontalScrollbar = true };
    private readonly Label status = new Label { AutoSize = true, Dock = DockStyle.Top, Padding = new Padding(0, 0, 0, 6) };
    private readonly Button accept = new Button { AutoSize = true, Enabled = false };
    private readonly Button cancel = new Button { AutoSize = true };
    private readonly List<Selection> selection = new List<Selection>();
    private Dictionary<string,string> labels;
    private bool saving, terminal;

    private sealed class Selection
    {
        internal string Name;
        internal Func<Task> Save;
        internal string Caption;
        internal string Preview;
        internal Selection(string name, Func<Task> save) { Name = name; Save = save; }
    }

    private Receiver(ShareOperation share)
    {
        operation = share;
        Text = "solstone";
        Icon = System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        Font = SystemFonts.MessageBoxFont;
        MinimizeBox = MaximizeBox = false;
        AutoScaleMode = AutoScaleMode.Dpi;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(460,148);
        MinimumSize = new Size(350,175);
        Padding = new Padding(16);
        var buttons = new FlowLayoutPanel { Dock = DockStyle.Bottom, AutoSize = true, Padding = new Padding(0, 6, 0, 0), FlowDirection = FlowDirection.RightToLeft };
        buttons.Controls.Add(accept);
        buttons.Controls.Add(cancel);
        Controls.Add(items);
        Controls.Add(status);
        Controls.Add(buttons);
        CancelButton = cancel;
        AcceptButton = accept;
        cancel.Click += delegate { Close(); };
        accept.Click += async delegate { await SaveSelection(); };
        Shown += async delegate { await LoadSelection(); };
        FormClosing += delegate(object sender, FormClosingEventArgs e) {
            if (saving) { e.Cancel = true; return; }
            if (!terminal) { terminal = true; operation.DismissUI(); }
        };
    }

    private async Task LoadSelection()
    {
        try {
            labels = await Custody.Labels(1);
            if (IsDisposed) return;
            cancel.Text = labels["cancel"];
            await ReadSelection(operation.Data);
            if (IsDisposed) return;
            if (selection.Count == 0) { Fail(labels["unsupported"]); return; }
            labels = await Custody.Labels(selection.Count);
            if (IsDisposed) return;
            foreach (var selected in selection) {
                items.Items.Add(selected.Name);
                string preview = selected.Caption ?? selected.Preview;
                if (!String.IsNullOrWhiteSpace(preview)) {
                    string line = preview.Trim().Replace('\r', ' ').Replace('\n', ' ');
                    items.Items.Add(line.Length <= 200 ? line : line.Substring(0, 200) + "…");
                }
            }
            Height += Math.Min(7, items.Items.Count - 1) * items.ItemHeight;
            status.Text = labels["title"];
            items.AccessibleName = labels["title"];
            accept.Text = labels["accept"];
            accept.Enabled = true;
            accept.Focus();
        } catch { if (!IsDisposed) Fail(labels == null ? "solstone" : labels["failed"]); }
    }

    // Alternate representations may be provided lazily and fail independently.
    private static async Task<T> Optional<T>(Func<Task<T>> read) where T : class
    {
        try { return await read(); }
        catch (Exception) { return null; }
    }

    private static async Task SaveMemory(string name, byte[] bytes)
    {
        using (var stream = new MemoryStream(bytes, false)) await Custody.Save(name, stream, bytes.Length);
    }

    private static Task SaveText(string name, string value)
    {
        return SaveMemory(name, new UTF8Encoding(false, true).GetBytes(value));
    }

    private async Task ReadSelection(DataPackageView data)
    {
        string title = data.Properties.Title;
        string text = null;
        if (data.Contains(StandardDataFormats.Text))
            text = await Optional(async () => await data.GetTextAsync());
        string link = null;
        if (data.Contains(StandardDataFormats.WebLink))
            link = ShareContent.HttpAddress(await Optional(async () => await data.GetWebLinkAsync()));
        string source = ShareContent.HttpAddress(data.Properties.ContentSourceWebLink);
        string textName = ShareContent.DocumentName(title, "txt");

        IReadOnlyList<IStorageItem> files = null;
        if (data.Contains(StandardDataFormats.StorageItems))
            files = await Optional(async () => await data.GetStorageItemsAsync());
        string html = null;
        if (data.Contains(StandardDataFormats.Html) && link == null)
            html = await Optional(async () => HtmlFormatHelper.GetStaticFragment(await data.GetHtmlFormatAsync()));
        if (html != null && html.IndexOf("<img", StringComparison.OrdinalIgnoreCase) >= 0) {
            var resources = await Optional(async () => await data.GetResourceMapAsync());
            ShareHtml note = null;
            try { note = ShareHtml.Plan(html, title, resources, files ?? new IStorageItem[0]); }
            catch (Exception) {
                string failedName = ShareContent.DocumentName(title, "html");
                selection.Add(new Selection(failedName, delegate { throw new InvalidDataException(); }));
                if (files == null || files.Count == 0) return;
                text = null;
            }
            if (note != null) {
                selection.Add(new Selection(note.Name, note.Save));
                if (note.Complete && files != null) files = files.Where(f => !note.Files.Contains(f)).ToList();
                if (files == null || files.Count == 0) return;
                text = null; // the HTML already carries the text alternate
            }
        }

        if (files != null && files.Count != 0) {
            string caption = text;
            // Compare against every supplied path, including Explorer's multi-file text form.
            if (!String.IsNullOrWhiteSpace(caption) && caption.Split(new[]{'\r','\n'},
                StringSplitOptions.RemoveEmptyEntries).All(line => files.Any(f =>
                    ShareContent.IsFileAlternate(line, f.Name, f.Path)))) caption = null;
            caption = ShareContent.WithLink(caption, link ?? source);
            string attached = files.Count == 1 && files[0] is StorageFile &&
                caption != null && Encoding.UTF8.GetByteCount(caption) <= 8192 ? caption : null;
            var planned = await ShareStorage.Plan(files, f => ShareImages.SaveFile(f, attached), attached);
            foreach (var item in planned) {
                if (attached != null) selection.Add(new Selection(item.Name, item.Save) { Caption = attached });
                else selection.Add(new Selection(item.Name, item.Save));
            }
            if (caption != null && attached == null)
                selection.Add(new Selection(textName, () => SaveText(textName, caption)) { Preview = caption });
            if (selection.Count != 0) return;
        }

        // A typed sharing URL identifies a browser link. A bitmap offered beside
        // it can be a preview. ContentSourceWebLink alone is provenance, as on a screenshot.
        if (link == null && data.Contains(StandardDataFormats.Bitmap)) {
            var bitmap = await Optional(async () => await data.GetBitmapAsync());
            if (bitmap != null) {
                string caption = ShareContent.WithLink(text, source);
                string attached = caption != null && Encoding.UTF8.GetByteCount(caption) <= 8192 ? caption : null;
                selection.Add(new Selection(labels["image"], () => ShareImages.SaveBitmap(bitmap, attached)) { Caption = attached });
                if (caption != null && attached == null)
                    selection.Add(new Selection(textName, () => SaveText(textName, caption)) { Preview = caption });
                return;
            }
        }

        // An editor can supply several renderings of the very same selection.
        // Read one usable representation. Keep its content inert until journal import.
        if (link == null) {
            if (data.Contains(StandardDataFormats.Rtf)) {
                var rtf = await Optional(async () => await data.GetRtfAsync());
                if (rtf != null && rtf.TrimStart().StartsWith(@"{\rtf", StringComparison.Ordinal)) {
                    string name = ShareContent.DocumentName(title, "rtf");
                    selection.Add(new Selection(name, () => SaveMemory(name, ShareContent.RichTextBytes(rtf))));
                    return;
                }
            }
            if (!String.IsNullOrWhiteSpace(html)) {
                string name = ShareContent.DocumentName(title, "html");
                selection.Add(new Selection(name, () => SaveText(name, html)));
                return;
            }
        }
        string body = ShareContent.WithLink(text, link);
        if (!String.IsNullOrWhiteSpace(body))
            selection.Add(new Selection(textName, () => SaveText(textName, body)) { Preview = body });
    }

    private async Task SaveSelection()
    {
        if (saving || terminal) return;
        saving = true;
        accept.Enabled = cancel.Enabled = false;
        int saved = 0;
        var failed = new List<string>();
        try {
            operation.ReportStarted();
            // Start the normal import service on confirmation. If the receiver
            // closes during a later copy, accepted siblings still reach it.
            using (Process.Start(Custody.StartInfo("--windows-share-ready"))) { }
            for (int index = 0; index < selection.Count; ++index) {
                var selected = selection[index];
                status.Text = labels["progress"].Replace("{current}",(index+1).ToString());
                try { await selected.Save(); saved++; continue; }
                catch (Exception) { failed.Add(selected.Name); }
                if (selected.Caption != null) {
                    try { await SaveText("text.txt", selected.Caption); saved++; }
                    catch (Exception) { failed.Add(labels["text"]); }
                }
            }
            operation.ReportDataRetrieved();
            // Wake a stopped app even for a partial share. The full app already
            // holds accepted items and can recover them on any subsequent start.
            if (saved != 0) using (Process.Start(Custody.StartInfo("--windows-share-ready"))) { }
            string receipt = labels["saved"].Replace("{saved}",saved.ToString());
            if (failed.Count == 0) {
                terminal = true;
                status.Text = receipt;
                accept.Visible = false;
                cancel.Enabled = true;
                cancel.Text = labels["close"];
                cancel.Focus();
                operation.ReportCompleted();
            } else {
                items.Items.Clear();
                foreach (string name in failed) items.Items.Add(name);
                Fail(receipt + Environment.NewLine + labels["uncertain"]);
            }
        } catch { Fail(labels["uncertain"]); }
        finally { saving = false; }
    }

    private void Fail(string message)
    {
        status.Text = message;
        accept.Visible = false;
        cancel.Enabled = true;
        cancel.Text = labels == null ? "×" : labels["close"];
        // Keep partial results and failed filenames visible until dismissed.
        if (!terminal) {
            terminal = true;
            FormClosed += delegate { operation.ReportError(message); };
        }
        cancel.Focus();
    }

    [STAThread]
    private static int Main()
    {
        try {
            var args = Windows.ApplicationModel.AppInstance.GetActivatedEventArgs() as ShareTargetActivatedEventArgs;
            if (args == null) return 0;
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new Receiver(args.ShareOperation));
            return 0;
        } catch { return 1; }
    }
}
