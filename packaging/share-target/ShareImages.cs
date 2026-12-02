// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using Windows.Graphics.Imaging;
using Windows.Storage;
using Windows.Storage.Streams;

internal static class ShareImages
{
    private static void CheckDimensions(BitmapDecoder decoder)
    {
        if ((ulong)decoder.PixelWidth * decoder.PixelHeight > 64UL * 1024 * 1024)
            throw new InvalidDataException();
    }

    private static async Task Encode(BitmapDecoder decoder, Guid codec, IRandomAccessStream output)
    {
        CheckDimensions(decoder);
        using (var pixels = await decoder.GetSoftwareBitmapAsync(BitmapPixelFormat.Bgra8,
            codec == BitmapEncoder.JpegEncoderId ? BitmapAlphaMode.Ignore : BitmapAlphaMode.Premultiplied,
            new BitmapTransform(), ExifOrientationMode.RespectExifOrientation, ColorManagementMode.ColorManageToSRgb)) {
            var encoder = await BitmapEncoder.CreateAsync(codec, output);
            encoder.SetSoftwareBitmap(pixels);
            // Carry the source photo date across a JPEG conversion when the
            // decoder and encoder both expose the Windows photo property.
            if (codec == BitmapEncoder.JpegEncoderId) {
                const string key = "System.Photo.DateTaken";
                try {
                    var props = await decoder.BitmapProperties.GetPropertiesAsync(new[]{key});
                    if (props.ContainsKey(key) && props[key].Value != null)
                        await encoder.BitmapProperties.SetPropertiesAsync(new BitmapPropertySet { {key, props[key]} });
                } catch (Exception) { /* Metadata support varies by codec. */ }
            }
            await encoder.FlushAsync();
        }
    }

    internal static async Task Jpeg(IRandomAccessStream input, Stream output)
    {
        var decoder = await BitmapDecoder.CreateAsync(input);
        if (decoder.FrameCount != 1) throw new InvalidDataException();
        using (var encoded = new InMemoryRandomAccessStream()) {
            await Encode(decoder, BitmapEncoder.JpegEncoderId, encoded);
            encoded.Seek(0);
            using (var stream = encoded.AsStreamForRead()) await stream.CopyToAsync(output);
        }
    }

    internal static async Task Jpeg(Stream input, Stream output)
    {
        // ZIP entry streams cannot seek. WIC needs a seekable source.
        using (var backing = Custody.Scratch()) {
            await Custody.CopyBounded(input, backing, 128L << 20);
            backing.Position = 0;
            using (var random = backing.AsRandomAccessStream()) await Jpeg(random, output);
        }
    }

    internal static async Task SaveFile(StorageFile file, string caption)
    {
        string ext = Path.GetExtension(file.Name).ToLowerInvariant();
        if (ext == ".tif" || ext == ".tiff" || ext == ".bmp") {
            using (var random = await file.OpenReadAsync()) {
                var decoder = await BitmapDecoder.CreateAsync(random);
                if (decoder.FrameCount == 1) {
                    using (var encoded = new InMemoryRandomAccessStream()) {
                        bool lossless = ext == ".bmp";
                        await Encode(decoder, lossless ? BitmapEncoder.PngEncoderId : BitmapEncoder.JpegEncoderId, encoded);
                        encoded.Seek(0);
                        using (var stream = encoded.AsStreamForRead())
                            await Custody.Save(Path.ChangeExtension(file.Name, lossless ? "png" : "jpg"), stream, stream.Length, caption);
                    }
                    return;
                }
            }
        }
        using (var stream = await file.OpenStreamForReadAsync())
            await Custody.SaveStream(file.Name, stream, caption);
    }

    internal static async Task SaveBitmap(RandomAccessStreamReference bitmap, string caption)
    {
        using (var random = await bitmap.OpenReadAsync())
        using (var stream = random.AsStreamForRead()) {
            byte[] sig = new byte[12];
            int used = 0;
            while (used < sig.Length) {
                int n = await stream.ReadAsync(sig, used, sig.Length - used);
                if (n == 0) break;
                used += n;
            }
            string ext = null;
            if (used >= 8 && sig.Take(8).SequenceEqual(new byte[]{137,80,78,71,13,10,26,10})) ext = "png";
            else if (used >= 3 && sig[0] == 255 && sig[1] == 216 && sig[2] == 255) ext = "jpg";
            else if (used >= 6 && (Encoding.ASCII.GetString(sig,0,6) == "GIF89a" || Encoding.ASCII.GetString(sig,0,6) == "GIF87a")) ext = "gif";
            else if (used >= 12 && Encoding.ASCII.GetString(sig,0,4) == "RIFF" && Encoding.ASCII.GetString(sig,8,4) == "WEBP") ext = "webp";
            if (ext != null) {
                stream.Position = 0;
                await Custody.Save("image." + ext, stream, stream.Length, caption);
                return;
            }
            random.Seek(0);
            var decoder = await BitmapDecoder.CreateAsync(random);
            if (decoder.FrameCount != 1) throw new InvalidDataException();
            using (var png = new InMemoryRandomAccessStream()) {
                await Encode(decoder, BitmapEncoder.PngEncoderId, png);
                png.Seek(0);
                using (var encoded = png.AsStreamForRead()) await Custody.Save("image.png", encoded, encoded.Length, caption);
            }
        }
    }
}
