using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Xunit;
using ZView.Core.Models;
using ZView.Core.Services;

namespace ZView.Tests
{
    public class NativeEngineBridgeTests : IDisposable
    {
        private readonly string _tempDir;

        public NativeEngineBridgeTests()
        {
            _tempDir = Path.Combine(Path.GetTempPath(), "ZView_NativeTest_" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(_tempDir);
        }

        [Fact]
        public void NativeBridge_ShouldBeAvailableWithVersion200Plus()
        {
            Assert.True(NativeEngineBridge.IsAvailable);
            Assert.True(NativeEngineBridge.Version >= 200u);
        }

        [Fact]
        public async Task LoadImageBundleAsync_ShouldDecodePngAndSvgWithMetadataAndHistogram()
        {
            // 1. Real PNG via WPF encoder
            string pngPath = Path.Combine(_tempDir, "test_red.png");
            var wb = new WriteableBitmap(16, 12, 96, 96, PixelFormats.Bgra32, null);
            byte[] pixels = new byte[16 * 12 * 4];
            for (int i = 0; i < pixels.Length; i += 4)
            {
                pixels[i] = 0;
                pixels[i + 1] = 0;
                pixels[i + 2] = 255;
                pixels[i + 3] = 255;
            }
            wb.WritePixels(new System.Windows.Int32Rect(0, 0, 16, 12), pixels, 16 * 4, 0);
            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(wb));
            using (var fs = File.Create(pngPath)) encoder.Save(fs);

            var loader = new ImageLoaderService();
            var pngBundle = await loader.LoadImageBundleAsync(pngPath, autoRotate: true, includeHistogram: true);
            Assert.True(pngBundle.IsSuccess);
            Assert.NotNull(pngBundle.Bitmap);
            Assert.Equal(16, pngBundle.Bitmap!.PixelWidth);
            Assert.Equal(12, pngBundle.Bitmap.PixelHeight);
            Assert.NotNull(pngBundle.Metadata);
            Assert.Contains("ZeroRust", pngBundle.Metadata!.DecodeEngineInfo);
            Assert.NotNull(pngBundle.Histogram);
            Assert.Equal(192, pngBundle.Histogram!.TotalSampledPixels);
            Assert.Equal(192, pngBundle.Histogram.RedBins[255]);

            // 2. Vector SVG decoded natively by Rust resvg
            string svgPath = Path.Combine(_tempDir, "vector_logo.svg");
            File.WriteAllText(svgPath, @"<svg xmlns=""http://www.w3.org/2000/svg"" width=""100"" height=""50""><rect width=""100"" height=""50"" fill=""#10b981""/></svg>");

            var svgBundle = await loader.LoadImageBundleAsync(svgPath);
            Assert.True(svgBundle.IsSuccess);
            Assert.NotNull(svgBundle.Bitmap);
            Assert.True(svgBundle.Bitmap!.PixelWidth >= 512);
            Assert.Equal(svgBundle.Bitmap.PixelWidth, svgBundle.Bitmap.PixelHeight * 2);

            // 3. Fast thumbnail
            var thumb = await loader.LoadThumbnailAsync(pngPath, targetSize: 160);
            Assert.NotNull(thumb);
            Assert.Equal(16, thumb!.PixelWidth);
        }

        [Fact]
        public void TryScanDirectory_AndNaturalCompare_ShouldWorkViaRust()
        {
            File.WriteAllBytes(Path.Combine(_tempDir, "img10.png"), new byte[] { 1 });
            File.WriteAllBytes(Path.Combine(_tempDir, "img2.jpg"), new byte[] { 1 });
            File.WriteAllBytes(Path.Combine(_tempDir, "img1.dng"), new byte[] { 1 });
            File.WriteAllText(Path.Combine(_tempDir, "notes.txt"), "skip");

            bool ok = NativeEngineBridge.TryScanDirectory(_tempDir, SortBy.Name, SortDirection.Ascending, out var items);
            Assert.True(ok);
            Assert.NotNull(items);
            Assert.Equal(3, items!.Count);
            Assert.Equal("img1.dng", items[0].FileName);
            Assert.Equal("img2.jpg", items[1].FileName);
            Assert.Equal("img10.png", items[2].FileName);

            Assert.True(NativeEngineBridge.TryNaturalCompare("photo2.jpg", "photo10.jpg", out int cmp));
            Assert.True(cmp < 0);
        }

        public void Dispose()
        {
            if (Directory.Exists(_tempDir))
            {
                try { Directory.Delete(_tempDir, true); } catch { }
            }
        }
    }
}
