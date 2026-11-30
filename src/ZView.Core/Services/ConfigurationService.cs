using System;
using System.IO;
using System.Text.Json;
using ZView.Core.Models;

namespace ZView.Core.Services
{
    public class ConfigurationService : IConfigurationService
    {
        private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };
        private readonly string _storagePath;
        private readonly object _lock = new();

        public ConfigurationService(string? storagePath = null)
        {
            if (!string.IsNullOrWhiteSpace(storagePath))
            {
                _storagePath = storagePath;
            }
            else
            {
                string appData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                string dir = Path.Combine(appData, "ZeroUniverse", "ZView");
                Directory.CreateDirectory(dir);
                _storagePath = Path.Combine(dir, "settings.json");
            }
        }

        public ViewerConfiguration Load()
        {
            lock (_lock)
            {
                try
                {
                    if (File.Exists(_storagePath))
                    {
                        string json = File.ReadAllText(_storagePath);
                        var loaded = JsonSerializer.Deserialize<ViewerConfiguration>(json);
                        if (loaded != null) return loaded;
                    }
                }
                catch
                {
                    // Fallback to defaults on corrupt config
                }
                return new ViewerConfiguration();
            }
        }

        public void Save(ViewerConfiguration configuration)
        {
            if (configuration == null) return;

            lock (_lock)
            {
                try
                {
                    string? dir = Path.GetDirectoryName(_storagePath);
                    if (!string.IsNullOrEmpty(dir))
                    {
                        Directory.CreateDirectory(dir);
                    }
                    string json = JsonSerializer.Serialize(configuration, JsonOptions);
                    File.WriteAllText(_storagePath, json);
                }
                catch
                {
                    // Non-fatal persistence failure
                }
            }
        }
    }
}
