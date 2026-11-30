using System;
using System.Collections.Generic;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ZeroPrimitives.Diagnostics;
using ZeroSystem;
using ZView.Core.Models;
using ZView.Core.Utils;

namespace ZView.Core.Services
{
    /// <summary>
    /// Multi-tiered hybrid image loader:
    /// Tier 1: ZView Rust Native SIMD engine (`zview_native`) for 36+ formats + single-pass EXIF/Histogram.
    /// Tier 2: WIC Hardware acceleration via ZeroSystem permissive streams (for AVIF/HEIC/WDP or fallback).
    /// </summary>
    public class ImageLoaderService : IImageLoaderService
    {
        public static readonly string[] CanonicalExtensions =
        {
            ".jpg", ".jpeg", ".jfif", ".png", ".bmp", ".dib", ".gif", ".ico", ".cur", ".tif", ".tiff", ".webp",
            ".jxl", ".avif", ".heic", ".heif", ".qoi", ".exr", ".hdr", ".wdp", ".hdp", ".jxr",
            ".svg", ".svgz", ".psd", ".tga", ".dds", ".pbm", ".pgm", ".ppm", ".pam", ".pnm", ".ff",
            ".dng", ".cr2", ".cr3", ".nef", ".arw", ".raf", ".orf", ".rw2", ".pef", ".srw", ".raw"
        };

        private static readonly HashSet<string> DefaultExtensions = new(CanonicalExtensions, StringComparer.OrdinalIgnoreCase);

        public IReadOnlySet<string> SupportedExtensions => DefaultExtensions;

        public bool IsSupportedExtension(string extension)
        {
            if (string.IsNullOrWhiteSpace(extension)) return false;
            string clean = extension.Trim();
            if (!clean.StartsWith('.')) clean = "." + clean;
            return DefaultExtensions.Contains(clean);
        }

        public async Task<BitmapSource?> LoadImageAsync(string filePath, bool autoRotate = true, CancellationToken ct = default)
        {
            var bundle = await LoadImageBundleAsync(filePath, autoRotate, includeHistogram: false, ct).ConfigureAwait(false);
            return bundle.Bitmap;
        }

        public async Task<DecodedImageResult> LoadImageBundleAsync(
            string filePath,
            bool autoRotate = true,
            bool includeHistogram = true,
            CancellationToken ct = default)
        {
            if (string.IsNullOrWhiteSpace(filePath) || !File.Exists(filePath))
            {
                return new DecodedImageResult { ErrorMessage = "File not found." };
            }

            return await Task.Run(() =>
            {
                var sw = ValueStopwatch.StartNew();
                try
                {
                    ct.ThrowIfCancellationRequested();

                    // Tier 1: ZView Rust SIMD Single-Pass Engine (pixels + EXIF + histogram in 1 read)
                    if (NativeEngineBridge.TryDecodeBundle(filePath, autoRotate, includeHistogram, out var nativeBundle, out bool needsPlatformCodec)
                        && nativeBundle?.Bitmap != null)
                    {
                        return nativeBundle;
                    }

                    ct.ThrowIfCancellationRequested();

                    // Tier 2: WIC Hardware Pipeline via ZeroSystem Permissive Stream
                    using var fileStream = UnsafeFileStreamFactory.OpenPermissiveReadStream(filePath, bufferSize: 64 * 1024);
                    using var memoryStream = new MemoryStream((int)Math.Min(fileStream.Length, int.MaxValue));
                    fileStream.CopyTo(memoryStream);
                    memoryStream.Position = 0;

                    ct.ThrowIfCancellationRequested();

                    var decoder = BitmapDecoder.Create(
                        memoryStream,
                        BitmapCreateOptions.PreservePixelFormat | BitmapCreateOptions.IgnoreColorProfile,
                        BitmapCacheOption.OnLoad);

                    if (decoder.Frames.Count == 0)
                    {
                        return new DecodedImageResult
                        {
                            ErrorMessage = needsPlatformCodec
                                ? "Missing Windows codec for this format (install HEIF/AVIF Video Extension from Microsoft Store)."
                                : "Image contains no readable frames."
                        };
                    }

                    BitmapFrame frame = decoder.Frames[0];
                    BitmapSource result = frame;

                    if (autoRotate && frame.Metadata is BitmapMetadata meta)
                    {
                        var orientObj = meta.GetQuery("/app1/ifd/{ushort=274}");
                        int orientation = 1;
                        if (orientObj is ushort u) orientation = u;
                        else if (orientObj is int i) orientation = i;

                        result = ApplyOrientation(result, orientation);
                    }

                    if (result.CanFreeze && !result.IsFrozen)
                    {
                        result.Freeze();
                    }

                    var info = ExifMetadataReader.ReadMetadata(filePath, frame);
                    info.PixelWidth = result.PixelWidth;
                    info.PixelHeight = result.PixelHeight;
                    info.DecodeLatencyMs = Math.Round(sw.GetElapsedTime().TotalMilliseconds, 2);
                    info.DecodeEngineInfo = "WIC Hardware · ZeroSystem I/O";

                    PixelAnalysis.ImageHistogramData? hist = includeHistogram
                        ? PixelAnalysis.CalculateHistogram(result)
                        : null;

                    return new DecodedImageResult
                    {
                        Bitmap = result,
                        Metadata = info,
                        Histogram = hist
                    };
                }
                catch (OperationCanceledException)
                {
                    return new DecodedImageResult { ErrorMessage = "Cancelled" };
                }
                catch (Exception ex)
                {
                    // Fallback to simple BitmapImage if decoder fails
                    try
                    {
                        var bi = new BitmapImage();
                        bi.BeginInit();
                        bi.CacheOption = BitmapCacheOption.OnLoad;
                        bi.UriSource = new Uri(filePath, UriKind.Absolute);
                        bi.EndInit();
                        if (bi.CanFreeze) bi.Freeze();

                        var info = ExifMetadataReader.ReadMetadata(filePath, null);
                        info.PixelWidth = bi.PixelWidth;
                        info.PixelHeight = bi.PixelHeight;
                        info.DecodeLatencyMs = Math.Round(sw.GetElapsedTime().TotalMilliseconds, 2);
                        info.DecodeEngineInfo = "WIC Fallback";

                        return new DecodedImageResult
                        {
                            Bitmap = bi,
                            Metadata = info,
                            Histogram = includeHistogram ? PixelAnalysis.CalculateHistogram(bi) : null
                        };
                    }
                    catch
                    {
                        return new DecodedImageResult
                        {
                            ErrorMessage = $"Unable to decode image: {ex.Message}"
                        };
                    }
                }
            }, ct).ConfigureAwait(false);
        }

        public async Task<BitmapSource?> LoadThumbnailAsync(string filePath, int targetSize = 160, CancellationToken ct = default)
        {
            if (string.IsNullOrWhiteSpace(filePath) || !File.Exists(filePath))
                return null;

            return await Task.Run(() =>
            {
                try
                {
                    ct.ThrowIfCancellationRequested();

                    if (NativeEngineBridge.TryDecodeThumbnail(filePath, targetSize, out var nativeThumb, out bool needsPlatformCodec)
                        && nativeThumb != null)
                    {
                        return nativeThumb;
                    }

                    ct.ThrowIfCancellationRequested();

                    using var fileStream = UnsafeFileStreamFactory.OpenPermissiveReadStream(filePath, bufferSize: 16 * 1024);
                    using var memoryStream = new MemoryStream();
                    fileStream.CopyTo(memoryStream);
                    memoryStream.Position = 0;

                    var bi = new BitmapImage();
                    bi.BeginInit();
                    bi.StreamSource = memoryStream;
                    bi.DecodePixelWidth = targetSize;
                    bi.CacheOption = BitmapCacheOption.OnLoad;
                    bi.EndInit();

                    if (bi.CanFreeze) bi.Freeze();
                    return (BitmapSource)bi;
                }
                catch
                {
                    return null;
                }
            }, ct).ConfigureAwait(false);
        }

        public ImageMetadataInfo ExtractMetadata(string filePath)
        {
            var sw = ValueStopwatch.StartNew();
            if (NativeEngineBridge.TryExtractMetadata(filePath, out var nativeMeta) && nativeMeta != null)
            {
                return nativeMeta;
            }

            try
            {
                using var stream = UnsafeFileStreamFactory.OpenPermissiveReadStream(filePath, bufferSize: 16 * 1024);
                var decoder = BitmapDecoder.Create(stream, BitmapCreateOptions.None, BitmapCacheOption.None);
                var frame = decoder.Frames.Count > 0 ? decoder.Frames[0] : null;
                var info = ExifMetadataReader.ReadMetadata(filePath, frame);
                info.DecodeLatencyMs = Math.Round(sw.GetElapsedTime().TotalMilliseconds, 2);
                return info;
            }
            catch
            {
                var info = ExifMetadataReader.ReadMetadata(filePath, null);
                info.DecodeLatencyMs = Math.Round(sw.GetElapsedTime().TotalMilliseconds, 2);
                return info;
            }
        }

        private static BitmapSource ApplyOrientation(BitmapSource source, int orientation)
        {
            Transform? transform = orientation switch
            {
                2 => new ScaleTransform(-1, 1),
                3 => new RotateTransform(180),
                4 => new ScaleTransform(1, -1),
                5 => new TransformGroup { Children = { new RotateTransform(90), new ScaleTransform(-1, 1) } },
                6 => new RotateTransform(90),
                7 => new TransformGroup { Children = { new RotateTransform(270), new ScaleTransform(-1, 1) } },
                8 => new RotateTransform(270),
                _ => null
            };

            if (transform == null) return source;

            var transformed = new TransformedBitmap(source, transform);
            if (transformed.CanFreeze) transformed.Freeze();
            return transformed;
        }
    }
}
