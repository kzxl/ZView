using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ZView.Core.Models;
using ZView.Core.Utils;

namespace ZView.Core.Services
{
    /// <summary>
    /// Cross-platform P/Invoke bridge to ZeroRust `zero_image` native engine (`zero_image.dll` / `.so` / `.dylib`).
    /// Provides single-pass zero-lock decoding, AVX2 SIMD swizzle, EXIF extraction, histogram,
    /// thumbnailing, directory scanning, and natural sorting with automatic WIC fallback.
    /// </summary>
    public static unsafe class NativeEngineBridge
    {
        private const string LibName = "zero_image";
        private const int ZI_OK = 0;
        private const int ZI_ERR_NEEDS_PLATFORM_CODEC = -10;

        private static readonly Lazy<bool> _isAvailable = new(CheckNativeAvailability);
        private static readonly Lazy<bool> _isSimdSupported = new(() => IsAvailable && NativeMethods.zi_is_simd_supported() != 0);
        private static readonly object _resolverLock = new();
        private static bool _resolverRegistered;

        static NativeEngineBridge()
        {
            EnsureDllResolver();
        }

        public static bool IsAvailable => _isAvailable.Value;
        public static bool IsSimdSupported => _isSimdSupported.Value;
        public static uint Version => IsAvailable ? NativeMethods.zi_version() : 0;

        private static void EnsureDllResolver()
        {
            lock (_resolverLock)
            {
                if (_resolverRegistered) return;
                _resolverRegistered = true;

                NativeLibrary.SetDllImportResolver(typeof(NativeEngineBridge).Assembly, ResolveNativeLibrary);
            }
        }

        private static IntPtr ResolveNativeLibrary(string libraryName, Assembly assembly, DllImportSearchPath? searchPath)
        {
            if (!string.Equals(libraryName, LibName, StringComparison.Ordinal))
                return IntPtr.Zero;

            string fileName = RuntimeInformation.IsOSPlatform(OSPlatform.Windows)
                ? "zero_image.dll"
                : RuntimeInformation.IsOSPlatform(OSPlatform.OSX)
                    ? "libzero_image.dylib"
                    : "libzero_image.so";

            string baseDir = AppContext.BaseDirectory;
            string direct = Path.Combine(baseDir, fileName);
            if (File.Exists(direct) && NativeLibrary.TryLoad(direct, out var handle))
                return handle;

            string ridDir = RuntimeInformation.IsOSPlatform(OSPlatform.Windows)
                ? Path.Combine(baseDir, "runtimes", "win-x64", "native", fileName)
                : RuntimeInformation.IsOSPlatform(OSPlatform.OSX)
                    ? Path.Combine(baseDir, "runtimes", "osx-x64", "native", fileName)
                    : Path.Combine(baseDir, "runtimes", "linux-x64", "native", fileName);
            if (File.Exists(ridDir) && NativeLibrary.TryLoad(ridDir, out handle))
                return handle;

            // Walk up parent directories to locate ZeroRust/target/{release,debug}/zero_image.* during dev/test runs
            var dir = new DirectoryInfo(baseDir);
            for (int i = 0; i < 8 && dir != null; i++)
            {
                string candidateRelease = Path.Combine(dir.FullName, "ZeroRust", "target", "release", fileName);
                if (File.Exists(candidateRelease) && NativeLibrary.TryLoad(candidateRelease, out handle))
                    return handle;

                string candidateDebug = Path.Combine(dir.FullName, "ZeroRust", "target", "debug", fileName);
                if (File.Exists(candidateDebug) && NativeLibrary.TryLoad(candidateDebug, out handle))
                    return handle;

                dir = dir.Parent;
            }

            if (NativeLibrary.TryLoad(libraryName, assembly, searchPath, out handle))
                return handle;

            return IntPtr.Zero;
        }

        private static bool CheckNativeAvailability()
        {
            try
            {
                return NativeMethods.zi_version() >= 200;
            }
            catch
            {
                return false;
            }
        }

        public static bool TryDecodeBundle(
            string filePath,
            bool autoRotate,
            bool includeHistogram,
            out DecodedImageResult? result,
            out bool needsPlatformCodec)
        {
            result = null;
            needsPlatformCodec = false;

            if (!IsAvailable || string.IsNullOrWhiteSpace(filePath))
                return false;

            byte[] pathBytes = Encoding.UTF8.GetBytes(filePath);
            ZiDecodedImage nativeImg = default;

            try
            {
                int rc;
                fixed (byte* pPath = pathBytes)
                {
                    rc = NativeMethods.zi_decode_file(
                        pPath,
                        (nuint)pathBytes.Length,
                        autoRotate ? 1 : 0,
                        includeHistogram ? 1 : 0,
                        &nativeImg);
                }

                if (rc == ZI_ERR_NEEDS_PLATFORM_CODEC)
                {
                    needsPlatformCodec = true;
                    return false;
                }

                if (rc != ZI_OK || nativeImg.Buffer.PixelsPtr == IntPtr.Zero || nativeImg.Buffer.Width == 0 || nativeImg.Buffer.Height == 0)
                    return false;

                double dpiX = nativeImg.DpiX > 1.0 ? nativeImg.DpiX : 96.0;
                double dpiY = nativeImg.DpiY > 1.0 ? nativeImg.DpiY : 96.0;

                var bmp = BitmapSource.Create(
                    (int)nativeImg.Buffer.Width,
                    (int)nativeImg.Buffer.Height,
                    dpiX,
                    dpiY,
                    PixelFormats.Bgra32,
                    null,
                    nativeImg.Buffer.PixelsPtr,
                    checked((int)nativeImg.Buffer.PixelsLen),
                    (int)nativeImg.Buffer.Stride);
                if (bmp.CanFreeze) bmp.Freeze();

                ImageMetadataInfo? meta = null;
                if (nativeImg.MetadataJsonPtr != IntPtr.Zero && (ulong)nativeImg.MetadataJsonLen > 0)
                {
                    string json = Encoding.UTF8.GetString((byte*)nativeImg.MetadataJsonPtr, checked((int)nativeImg.MetadataJsonLen));
                    meta = JsonSerializer.Deserialize<ImageMetadataInfo>(json);
                }

                if (meta != null && File.Exists(filePath))
                {
                    meta.DateModified = new FileInfo(filePath).LastWriteTime;
                }

                PixelAnalysis.ImageHistogramData? hist = null;
                if (nativeImg.HasHistogram != 0)
                {
                    hist = ConvertHistogram(&nativeImg.Histogram);
                }

                result = new DecodedImageResult
                {
                    Bitmap = bmp,
                    Metadata = meta,
                    Histogram = hist
                };
                return true;
            }
            catch
            {
                return false;
            }
            finally
            {
                try
                {
                    NativeMethods.zi_free_decoded_image(&nativeImg);
                }
                catch { }
            }
        }

        public static bool TryDecodeThumbnail(
            string filePath,
            int targetSize,
            out BitmapSource? thumbnail,
            out bool needsPlatformCodec)
        {
            thumbnail = null;
            needsPlatformCodec = false;

            if (!IsAvailable || string.IsNullOrWhiteSpace(filePath))
                return false;

            byte[] pathBytes = Encoding.UTF8.GetBytes(filePath);
            ZiPixelBuffer buf = default;

            try
            {
                int rc;
                fixed (byte* pPath = pathBytes)
                {
                    rc = NativeMethods.zi_decode_thumbnail(pPath, (nuint)pathBytes.Length, (uint)Math.Max(32, targetSize), &buf);
                }

                if (rc == ZI_ERR_NEEDS_PLATFORM_CODEC)
                {
                    needsPlatformCodec = true;
                    return false;
                }

                if (rc != ZI_OK || buf.PixelsPtr == IntPtr.Zero || buf.Width == 0 || buf.Height == 0)
                    return false;

                var bmp = BitmapSource.Create(
                    (int)buf.Width,
                    (int)buf.Height,
                    96.0,
                    96.0,
                    PixelFormats.Bgra32,
                    null,
                    buf.PixelsPtr,
                    checked((int)buf.PixelsLen),
                    (int)buf.Stride);
                if (bmp.CanFreeze) bmp.Freeze();

                thumbnail = bmp;
                return true;
            }
            catch
            {
                return false;
            }
            finally
            {
                try
                {
                    NativeMethods.zi_free_pixel_buffer(&buf);
                }
                catch { }
            }
        }

        public static bool TryExtractMetadata(string filePath, out ImageMetadataInfo? info)
        {
            info = null;
            if (!IsAvailable || string.IsNullOrWhiteSpace(filePath))
                return false;

            byte[] pathBytes = Encoding.UTF8.GetBytes(filePath);
            IntPtr jsonPtr = IntPtr.Zero;
            nuint jsonLen = 0;
            nuint jsonCap = 0;

            try
            {
                int rc;
                fixed (byte* pPath = pathBytes)
                {
                    rc = NativeMethods.zi_extract_metadata_json(pPath, (nuint)pathBytes.Length, &jsonPtr, &jsonLen, &jsonCap);
                }

                if (rc != ZI_OK || jsonPtr == IntPtr.Zero || (ulong)jsonLen == 0)
                    return false;

                string json = Encoding.UTF8.GetString((byte*)jsonPtr, checked((int)jsonLen));
                info = JsonSerializer.Deserialize<ImageMetadataInfo>(json);
                if (info != null && File.Exists(filePath))
                {
                    info.DateModified = new FileInfo(filePath).LastWriteTime;
                }
                return info != null;
            }
            catch
            {
                return false;
            }
            finally
            {
                if (jsonPtr != IntPtr.Zero)
                {
                    try { NativeMethods.zi_free_bytes(jsonPtr, jsonLen, jsonCap); } catch { }
                }
            }
        }

        public static bool TryScanDirectory(
            string directoryPath,
            SortBy sortBy,
            SortDirection sortDirection,
            out List<ImageFileItem>? items)
        {
            items = null;
            if (!IsAvailable || string.IsNullOrWhiteSpace(directoryPath))
                return false;

            byte[] dirBytes = Encoding.UTF8.GetBytes(directoryPath);
            IntPtr jsonPtr = IntPtr.Zero;
            nuint jsonLen = 0;
            nuint jsonCap = 0;

            try
            {
                int rc;
                fixed (byte* pDir = dirBytes)
                {
                    rc = NativeMethods.zi_scan_directory_json(
                        pDir,
                        (nuint)dirBytes.Length,
                        (int)sortBy,
                        (int)sortDirection,
                        &jsonPtr,
                        &jsonLen,
                        &jsonCap);
                }

                if (rc != ZI_OK || jsonPtr == IntPtr.Zero || (ulong)jsonLen == 0)
                    return false;

                string json = Encoding.UTF8.GetString((byte*)jsonPtr, checked((int)jsonLen));
                var rawEntries = JsonSerializer.Deserialize<List<NativeDirEntry>>(json);
                if (rawEntries == null) return false;

                items = new List<ImageFileItem>(rawEntries.Count);
                foreach (var e in rawEntries)
                {
                    var dt = e.DateModifiedUnixMs > 0
                        ? DateTimeOffset.FromUnixTimeMilliseconds(e.DateModifiedUnixMs).LocalDateTime
                        : DateTime.MinValue;
                    items.Add(new ImageFileItem(
                        e.FilePath,
                        e.FileName,
                        e.DirectoryPath,
                        e.FileSizeBytes,
                        dt,
                        e.Extension));
                }
                return true;
            }
            catch
            {
                return false;
            }
            finally
            {
                if (jsonPtr != IntPtr.Zero)
                {
                    try { NativeMethods.zi_free_bytes(jsonPtr, jsonLen, jsonCap); } catch { }
                }
            }
        }

        public static bool TryNaturalCompare(string a, string b, out int result)
        {
            result = 0;
            if (!IsAvailable) return false;

            try
            {
                byte[] ab = Encoding.UTF8.GetBytes(a);
                byte[] bb = Encoding.UTF8.GetBytes(b);
                fixed (byte* pa = ab)
                fixed (byte* pb = bb)
                {
                    result = NativeMethods.zi_natural_compare(pa, (nuint)ab.Length, pb, (nuint)bb.Length);
                    return true;
                }
            }
            catch
            {
                return false;
            }
        }

        private static PixelAnalysis.ImageHistogramData ConvertHistogram(ZiHistogram* src)
        {
            var data = new PixelAnalysis.ImageHistogramData
            {
                TotalSampledPixels = src->TotalSampled,
                AverageLuminance = src->AvgLuminance,
                PerceivedBrightness = src->PerceivedBrightness,
                ShadowClipPercent = src->ShadowClipPercent,
                HighlightClipPercent = src->HighlightClipPercent
            };

            for (int i = 0; i < 256; i++)
            {
                data.RedBins[i] = src->RedBins[i];
                data.GreenBins[i] = src->GreenBins[i];
                data.BlueBins[i] = src->BlueBins[i];
                data.LuminanceBins[i] = src->LumaBins[i];
            }
            return data;
        }

        private class NativeDirEntry
        {
            public string FilePath { get; set; } = string.Empty;
            public string FileName { get; set; } = string.Empty;
            public string DirectoryPath { get; set; } = string.Empty;
            public long FileSizeBytes { get; set; }
            public long DateModifiedUnixMs { get; set; }
            public string Extension { get; set; } = string.Empty;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ZiPixelBuffer
        {
            public uint Width;
            public uint Height;
            public uint Stride;
            public IntPtr PixelsPtr;
            public nuint PixelsLen;
            public nuint PixelsCap;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ZiHistogram
        {
            public fixed int RedBins[256];
            public fixed int GreenBins[256];
            public fixed int BlueBins[256];
            public fixed int LumaBins[256];
            public int TotalSampled;
            public double AvgLuminance;
            public double PerceivedBrightness;
            public double ShadowClipPercent;
            public double HighlightClipPercent;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ZiDecodedImage
        {
            public ZiPixelBuffer Buffer;
            public double DpiX;
            public double DpiY;
            public IntPtr MetadataJsonPtr;
            public nuint MetadataJsonLen;
            public nuint MetadataJsonCap;
            public int HasHistogram;
            public ZiHistogram Histogram;
            public double DecodeLatencyMs;
        }

        private static class NativeMethods
        {
            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern uint zi_version();

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_is_simd_supported();

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_decode_file(
                byte* pathPtr,
                nuint pathLen,
                int autoRotate,
                int includeHistogram,
                ZiDecodedImage* outImg);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_decode_thumbnail(
                byte* pathPtr,
                nuint pathLen,
                uint targetSize,
                ZiPixelBuffer* outBuf);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_extract_metadata_json(
                byte* pathPtr,
                nuint pathLen,
                IntPtr* outPtr,
                nuint* outLen,
                nuint* outCap);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_scan_directory_json(
                byte* dirPtr,
                nuint dirLen,
                int sortBy,
                int sortDir,
                IntPtr* outPtr,
                nuint* outLen,
                nuint* outCap);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern int zi_natural_compare(
                byte* aPtr,
                nuint aLen,
                byte* bPtr,
                nuint bLen);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern void zi_free_pixel_buffer(ZiPixelBuffer* buf);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern void zi_free_decoded_image(ZiDecodedImage* img);

            [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
            public static extern void zi_free_bytes(IntPtr ptr, nuint len, nuint cap);
        }
    }
}
