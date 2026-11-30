using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Media.Imaging;
using ZView.Core.Models;
using ZView.Core.Utils;

namespace ZView.Core.Services
{
    /// <summary>
    /// Thread-safe LRU memory cache with memory-budget aware eviction and parallel multi-core pre-fetching.
    /// Stores decoded bitmaps alongside optional metadata and histogram telemetry for 0ms frame stepping.
    /// </summary>
    public class ImageCacheService : IImageCacheService
    {
        private readonly object _syncLock = new();
        private readonly Dictionary<string, LinkedListNode<CacheItem>> _map = new(StringComparer.OrdinalIgnoreCase);
        private readonly LinkedList<CacheItem> _lruList = new();
        private int _capacity;
        private long _maxMemoryBytes;
        private long _currentMemoryBytes;

        private class CacheItem
        {
            public string FilePath { get; set; } = string.Empty;
            public BitmapSource Bitmap { get; set; } = null!;
            public ImageMetadataInfo? Metadata { get; set; }
            public PixelAnalysis.ImageHistogramData? Histogram { get; set; }
            public long SizeBytes { get; set; }
        }

        public int Capacity
        {
            get { lock (_syncLock) return _capacity; }
            set
            {
                lock (_syncLock)
                {
                    _capacity = Math.Max(2, value);
                    TrimToLimits();
                }
            }
        }

        public long MaxMemoryBytes
        {
            get { lock (_syncLock) return _maxMemoryBytes; }
            set
            {
                lock (_syncLock)
                {
                    _maxMemoryBytes = Math.Max(1024, value);
                    TrimToLimits();
                }
            }
        }

        public long MemoryUsageBytes
        {
            get { lock (_syncLock) return _currentMemoryBytes; }
        }

        public int Count
        {
            get { lock (_syncLock) return _map.Count; }
        }

        public ImageCacheService(int capacity = 16, long maxMemoryBytes = 512 * 1024 * 1024)
        {
            _capacity = Math.Max(2, capacity);
            _maxMemoryBytes = Math.Max(1024, maxMemoryBytes);
        }

        public static ImageCacheService CreateAdaptive(int capacity = 24)
        {
            long budget = 512 * 1024 * 1024;
            try
            {
                var mem = ZeroSystem.HardwareTelemetry.GetMemoryInfo();
                if (mem.TotalPhysicalBytes > 0)
                {
                    budget = (long)Math.Min(1536L * 1024 * 1024, mem.TotalPhysicalBytes / 8);
                    budget = Math.Max(128L * 1024 * 1024, budget);
                }
            }
            catch { }
            return new ImageCacheService(capacity, budget);
        }

        public bool TryGet(string filePath, out BitmapSource? bitmap)
        {
            if (TryGetBundle(filePath, out var bundle) && bundle != null)
            {
                bitmap = bundle.Bitmap;
                return bitmap != null;
            }

            bitmap = null;
            return false;
        }

        public bool TryGetBundle(string filePath, out DecodedImageResult? bundle)
        {
            if (string.IsNullOrWhiteSpace(filePath))
            {
                bundle = null;
                return false;
            }

            lock (_syncLock)
            {
                if (_map.TryGetValue(filePath, out var node))
                {
                    _lruList.Remove(node);
                    _lruList.AddFirst(node);
                    bundle = new DecodedImageResult
                    {
                        Bitmap = node.Value.Bitmap,
                        Metadata = node.Value.Metadata,
                        Histogram = node.Value.Histogram
                    };
                    return true;
                }
            }

            bundle = null;
            return false;
        }

        public void Put(string filePath, BitmapSource bitmap)
        {
            if (bitmap == null) return;
            PutInternal(filePath, bitmap, null, null);
        }

        public void PutBundle(string filePath, DecodedImageResult bundle)
        {
            if (bundle?.Bitmap == null) return;
            PutInternal(filePath, bundle.Bitmap, bundle.Metadata, bundle.Histogram);
        }

        private void PutInternal(
            string filePath,
            BitmapSource bitmap,
            ImageMetadataInfo? metadata,
            PixelAnalysis.ImageHistogramData? histogram)
        {
            if (string.IsNullOrWhiteSpace(filePath) || bitmap == null) return;

            long sizeBytes = EstimateBitmapSize(bitmap);

            lock (_syncLock)
            {
                if (_map.TryGetValue(filePath, out var existingNode))
                {
                    _currentMemoryBytes -= existingNode.Value.SizeBytes;
                    existingNode.Value.Bitmap = bitmap;
                    existingNode.Value.Metadata = metadata ?? existingNode.Value.Metadata;
                    existingNode.Value.Histogram = histogram ?? existingNode.Value.Histogram;
                    existingNode.Value.SizeBytes = sizeBytes;
                    _currentMemoryBytes += sizeBytes;

                    _lruList.Remove(existingNode);
                    _lruList.AddFirst(existingNode);
                }
                else
                {
                    var item = new CacheItem
                    {
                        FilePath = filePath,
                        Bitmap = bitmap,
                        Metadata = metadata,
                        Histogram = histogram,
                        SizeBytes = sizeBytes
                    };
                    var newNode = new LinkedListNode<CacheItem>(item);
                    _lruList.AddFirst(newNode);
                    _map[filePath] = newNode;
                    _currentMemoryBytes += sizeBytes;

                    TrimToLimits();
                }
            }
        }

        public void Remove(string filePath)
        {
            if (string.IsNullOrWhiteSpace(filePath)) return;

            lock (_syncLock)
            {
                if (_map.TryGetValue(filePath, out var node))
                {
                    _currentMemoryBytes -= node.Value.SizeBytes;
                    _lruList.Remove(node);
                    _map.Remove(filePath);
                }
            }
        }

        public void Clear()
        {
            lock (_syncLock)
            {
                _lruList.Clear();
                _map.Clear();
                _currentMemoryBytes = 0;
            }
        }

        public async Task PrefetchAsync(IEnumerable<string> filePaths, IImageLoaderService loader, CancellationToken ct = default)
        {
            if (filePaths == null || loader == null) return;

            var missing = new List<string>();
            lock (_syncLock)
            {
                foreach (var path in filePaths)
                {
                    if (!string.IsNullOrWhiteSpace(path) && !_map.ContainsKey(path))
                    {
                        missing.Add(path);
                    }
                }
            }

            if (missing.Count == 0) return;

            int maxWorkers = Math.Clamp(Environment.ProcessorCount / 2, 2, 4);
            using var gate = new SemaphoreSlim(maxWorkers, maxWorkers);

            var tasks = missing.Select(async path =>
            {
                if (ct.IsCancellationRequested) return;
                await gate.WaitAsync(ct).ConfigureAwait(false);
                try
                {
                    if (ct.IsCancellationRequested) return;
                    bool alreadyCached;
                    lock (_syncLock) alreadyCached = _map.ContainsKey(path);
                    if (alreadyCached) return;

                    var bundle = await loader.LoadImageBundleAsync(path, autoRotate: true, includeHistogram: true, ct).ConfigureAwait(false);
                    if (bundle.IsSuccess && !ct.IsCancellationRequested)
                    {
                        PutBundle(path, bundle);
                    }
                }
                catch (OperationCanceledException) { }
                finally
                {
                    gate.Release();
                }
            });

            try
            {
                await Task.WhenAll(tasks).ConfigureAwait(false);
            }
            catch (OperationCanceledException) { }
        }

        private void TrimToLimits()
        {
            while ((_map.Count > _capacity || _currentMemoryBytes > _maxMemoryBytes) && _lruList.Count > 1 && _lruList.Last != null)
            {
                var lruNode = _lruList.Last;
                _currentMemoryBytes -= lruNode.Value.SizeBytes;
                _lruList.RemoveLast();
                _map.Remove(lruNode.Value.FilePath);
            }
        }

        private static long EstimateBitmapSize(BitmapSource bitmap)
        {
            try
            {
                int bpp = bitmap.Format.BitsPerPixel;
                if (bpp <= 0) bpp = 32;
                return (long)bitmap.PixelWidth * bitmap.PixelHeight * bpp / 8;
            }
            catch
            {
                return 4 * 1024 * 1024;
            }
        }
    }
}
