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
            var data = operation.Data;
            if (data.Contains(StandardDataFormats.StorageItems)) {
                foreach (var item in await data.GetStorageItemsAsync()) {
                    var file = item as StorageFile;
                    string name = item.Name;
                    selection.Add(new Selection(name, async delegate {
                        if (file == null) throw new InvalidDataException();
                        using (var stream = await file.OpenStreamForReadAsync())
                            await Custody.Save(name, stream, stream.Length);
                    }));
                }
            }
            if (selection.Count == 0 && data.Contains(StandardDataFormats.Bitmap)) {
                selection.Add(new Selection(labels["image"], async delegate {
                    var reference = await data.GetBitmapAsync();
                    using (var random = await reference.OpenReadAsync())
                    using (var stream = random.AsStreamForRead()) {
                        byte[] sig = new byte[8];
                        int n = 0;
                        while (n < sig.Length) {
                            int read = await stream.ReadAsync(sig,n,sig.Length-n);
                            if (read == 0) break;
                            n += read;
                        }
                        string ext = BitmapExtension(sig,n);
                        stream.Position = 0;
                        if (ext != null) {
                            await Custody.Save("image." + ext,stream,stream.Length);
                        } else {
                            // The provider chooses the encoding of a Bitmap stream.
                            // Normalize other WIC-supported formats to PNG.
                            random.Seek(0);
                            var decoder = await BitmapDecoder.CreateAsync(random);
                            if ((ulong)decoder.PixelWidth * decoder.PixelHeight > 64UL * 1024 * 1024)
                                throw new InvalidDataException();
                            using (var pixels = await decoder.GetSoftwareBitmapAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied))
                            using (var png = new InMemoryRandomAccessStream()) {
                                var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, png);
                                encoder.SetSoftwareBitmap(pixels);
                                await encoder.FlushAsync();
                                png.Seek(0);
                                using (var encoded = png.AsStreamForRead())
                                    await Custody.Save("image.png", encoded, encoded.Length);
                            }
                        }
                    }
                }));
            }
            if (selection.Count == 0 && data.Contains(StandardDataFormats.Text)) {
                string text = await data.GetTextAsync();
                Uri link;
                bool urlOnly = Uri.TryCreate(text.Trim(),UriKind.Absolute,out link)
                    && (link.Scheme == "https" || link.Scheme == "http") && !text.Trim().Any(Char.IsWhiteSpace);
                if (!urlOnly && !String.IsNullOrWhiteSpace(text)) {
                    selection.Add(new Selection(labels["text"], async delegate {
                        using (var stream = new MemoryStream(Encoding.UTF8.GetBytes(text)))
                            await Custody.Save("text.txt",stream,stream.Length);
                    }));
                }
            }
            if (IsDisposed) return;
            if (selection.Count == 0) { Fail(labels["unsupported"]); return; }
            labels = await Custody.Labels(selection.Count);
            if (IsDisposed) return;
            foreach (var selected in selection) items.Items.Add(selected.Name);
            Height += Math.Min(7, selection.Count - 1) * items.ItemHeight;
            status.Text = labels["title"];
            items.AccessibleName = labels["title"];
            accept.Text = labels["accept"];
            accept.Enabled = true;
            accept.Focus();
        } catch { if (!IsDisposed) Fail(labels == null ? "solstone" : labels["failed"]); }
    }

    private static string BitmapExtension(byte[] s, int n)
    {
        if (n >= 8 && s.SequenceEqual(new byte[]{137,80,78,71,13,10,26,10})) return "png";
        if (n >= 3 && s[0]==255 && s[1]==216 && s[2]==255) return "jpg";
        if (n >= 2 && s[0]==66 && s[1]==77) return "bmp";
        if (n >= 6 && (Encoding.ASCII.GetString(s,0,6)=="GIF89a" || Encoding.ASCII.GetString(s,0,6)=="GIF87a")) return "gif";
        return null;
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
                try { await selected.Save(); saved++; }
                catch (Exception) { failed.Add(selected.Name); }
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
