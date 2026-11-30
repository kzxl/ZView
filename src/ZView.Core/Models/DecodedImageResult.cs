using System.Windows.Media.Imaging;
using ZView.Core.Utils;

namespace ZView.Core.Models
{
    /// <summary>
    /// Single-pass decoded image bundle containing pixels, metadata, histogram, and error state.
    /// </summary>
    public class DecodedImageResult
    {
        public BitmapSource? Bitmap { get; set; }
        public ImageMetadataInfo? Metadata { get; set; }
        public PixelAnalysis.ImageHistogramData? Histogram { get; set; }
        public string? ErrorMessage { get; set; }
        public bool IsSuccess => Bitmap != null;
    }
}
