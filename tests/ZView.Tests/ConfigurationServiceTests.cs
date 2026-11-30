using System;
using System.IO;
using Xunit;
using ZView.Core.Models;
using ZView.Core.Services;

namespace ZView.Tests
{
    public class ConfigurationServiceTests : IDisposable
    {
        private readonly string _configPath;

        public ConfigurationServiceTests()
        {
            _configPath = Path.Combine(Path.GetTempPath(), $"zview_cfg_{Guid.NewGuid():N}.json");
        }

        [Fact]
        public void SaveAndLoad_ShouldRoundTripSettings()
        {
            var svc = new ConfigurationService(_configPath);
            var cfg = new ViewerConfiguration
            {
                DarkTheme = true,
                LanguageCode = "en-US",
                ShowFilmstrip = false,
                ShowThumbnailFileName = false,
                ThumbnailCardSize = 112.0,
                EnableMiniMap = false,
                EnablePixelGrid = true,
                SortBy = SortBy.FileSize,
                SortDirection = SortDirection.Descending
            };

            svc.Save(cfg);
            var loaded = svc.Load();

            Assert.True(loaded.DarkTheme);
            Assert.Equal("en-US", loaded.LanguageCode);
            Assert.False(loaded.ShowFilmstrip);
            Assert.False(loaded.ShowThumbnailFileName);
            Assert.Equal(112.0, loaded.ThumbnailCardSize);
            Assert.False(loaded.EnableMiniMap);
            Assert.True(loaded.EnablePixelGrid);
            Assert.Equal(SortBy.FileSize, loaded.SortBy);
            Assert.Equal(SortDirection.Descending, loaded.SortDirection);
        }

        public void Dispose()
        {
            if (File.Exists(_configPath))
            {
                try { File.Delete(_configPath); } catch { }
            }
        }
    }
}
