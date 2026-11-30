using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;
using ZeroUI.Wpf.Media;
using ZView.Core.Models;
using ZView.Core.Services;
using ZView.Core.Utils;
using ZView.Services;

namespace ZView.ViewModels
{
    /// <summary>
    /// High-performance Image Workstation ViewModel powered by ZView Rust Core + WIC fallback.
    /// Implements First-Frame-First loading, parallel prefetching, configuration persistence, and 4-state UI.
    /// </summary>
    public class MainViewModel : ViewModelBase
    {
        private readonly IImageLoaderService _imageLoader;
        private readonly IFolderNavigationService _navigation;
        private readonly IImageCacheService _cache;
        private readonly IRecentFilesService _recentFiles;
        private readonly IUpdateCheckerService _updateChecker;
        private readonly IConfigurationService _configService;
        private readonly bool _isInitialized;

        private BitmapSource? _currentImageSource;
        private ImageMetadataInfo? _currentMetadata;
        private PixelAnalysis.ImageHistogramData? _currentHistogram;
        private string? _activeDisplayedPath;
        private string? _loadErrorMessage;
        private string? _failedFilePath;
        private bool _isLoading;
        private bool _isDragOver;
        private bool _isFullScreen;
        private bool _isMetadataDrawerOpen;
        private bool _isSettingsDrawerOpen;
        private bool _isFilmstripVisible = true;
        private bool _showThumbnailFileName = true;
        private double _thumbnailCardSize = 78.0;
        private bool _isMiniMapEnabled = true;
        private bool _isPixelGridEnabled = true;
        private bool _isLoupeEnabled;
        private bool _isUpdateDialogOpen;
        private bool _isShortcutDialogOpen;
        private bool _isFilterVisible;
        private string _searchQuery = string.Empty;
        private UpdateInfo? _availableUpdate;
        private double _currentZoom = 1.0;
        private string _statusText = "Ready";
        private string _osdText = string.Empty;
        private bool _isOsdVisible;
        private bool _isDarkMode;
        private bool _isContextMenuRegistered;
        private SortBy _currentSortBy = SortBy.Name;
        private SortDirection _currentSortDirection = SortDirection.Ascending;
        private HistogramChannelMode _histogramMode = HistogramChannelMode.Rgb;

        private bool _hasHoverPixel;
        private string _hoverPixelText = string.Empty;
        private Color _hoverPixelColor = Colors.Transparent;

        private CancellationTokenSource? _loadCts;
        private CancellationTokenSource? _prefetchCts;
        private CancellationTokenSource? _thumbnailCts;

        public ObservableCollection<ImageFileItem> Items { get; } = new();
        public ObservableCollection<ImageFileItem> FilteredItems { get; } = new();
        public ObservableCollection<RecentFileEntry> RecentItems { get; } = new();
        public bool HasRecentItems => RecentItems.Count > 0;
        public bool HasEmptyFilterResults => Items.Count > 0 && FilteredItems.Count == 0;

        public UpdateInfo? AvailableUpdate
        {
            get => _availableUpdate;
            set
            {
                if (SetProperty(ref _availableUpdate, value))
                {
                    OnPropertyChanged(nameof(HasUpdate));
                    OnPropertyChanged(nameof(UpdateBadgeText));
                }
            }
        }

        public bool HasUpdate => _availableUpdate?.HasUpdate == true;
        public string UpdateBadgeText => _availableUpdate != null ? _availableUpdate.LatestVersion : string.Empty;

        public bool IsUpdateDialogOpen
        {
            get => _isUpdateDialogOpen;
            set => SetProperty(ref _isUpdateDialogOpen, value);
        }

        public bool IsShortcutDialogOpen
        {
            get => _isShortcutDialogOpen;
            set => SetProperty(ref _isShortcutDialogOpen, value);
        }

        public bool IsDragOver
        {
            get => _isDragOver;
            set => SetProperty(ref _isDragOver, value);
        }

        public string? LoadErrorMessage
        {
            get => _loadErrorMessage;
            set
            {
                if (SetProperty(ref _loadErrorMessage, value))
                {
                    OnPropertyChanged(nameof(HasLoadError));
                    OnPropertyChanged(nameof(ShowEmptyState));
                }
            }
        }

        public bool HasLoadError => !string.IsNullOrEmpty(_loadErrorMessage) && _currentImageSource == null;
        public bool ShowEmptyState => _currentImageSource == null && string.IsNullOrEmpty(_loadErrorMessage);

        public bool IsLoupeEnabled
        {
            get => _isLoupeEnabled;
            set
            {
                if (SetProperty(ref _isLoupeEnabled, value))
                {
                    ShowOsd(value ? "Loupe HUD: ON" : "Loupe HUD: OFF");
                }
            }
        }

        public bool IsFilterVisible
        {
            get => _isFilterVisible;
            set => SetProperty(ref _isFilterVisible, value);
        }

        public string SearchQuery
        {
            get => _searchQuery;
            set
            {
                if (SetProperty(ref _searchQuery, value))
                {
                    ApplyFilter();
                }
            }
        }

        public bool IsDarkMode
        {
            get => _isDarkMode;
            set
            {
                if (SetProperty(ref _isDarkMode, value))
                {
                    ZeroUI.Wpf.Theme.ZeroWpfTheme.SetTheme(value);
                    SaveConfig();
                    ShowOsd(value ? "Dark Theme" : "Light Theme");
                }
            }
        }

        public ObservableCollection<LanguageItem> SupportedLanguages { get; } = new()
        {
            new LanguageItem { Code = "vi-VN", DisplayName = "Tiếng Việt" },
            new LanguageItem { Code = "en-US", DisplayName = "English" },
            new LanguageItem { Code = "ja-JP", DisplayName = "日本語" }
        };

        private LanguageItem? _selectedLanguage;
        public LanguageItem? SelectedLanguage
        {
            get => _selectedLanguage;
            set
            {
                if (SetProperty(ref _selectedLanguage, value) && value != null)
                {
                    ZeroUI.Core.Localization.LocalizationManager.SetLanguage(value.Code);
                    SaveConfig();
                    ShowOsd(value.DisplayName);
                    OnPropertyChanged(nameof(TitleText));
                }
            }
        }

        public bool HasImage => _currentImageSource != null;
        public bool HasNoImage => _currentImageSource == null;

        public BitmapSource? CurrentImageSource
        {
            get => _currentImageSource;
            set
            {
                if (SetProperty(ref _currentImageSource, value))
                {
                    if (value != null) LoadErrorMessage = null;
                    OnPropertyChanged(nameof(HasImage));
                    OnPropertyChanged(nameof(HasNoImage));
                    OnPropertyChanged(nameof(HasLoadError));
                    OnPropertyChanged(nameof(ShowEmptyState));
                }
            }
        }

        public ImageMetadataInfo? CurrentMetadata
        {
            get => _currentMetadata;
            set => SetProperty(ref _currentMetadata, value);
        }

        public PixelAnalysis.ImageHistogramData? CurrentHistogram
        {
            get => _currentHistogram;
            set => SetProperty(ref _currentHistogram, value);
        }

        public HistogramChannelMode HistogramMode
        {
            get => _histogramMode;
            set => SetProperty(ref _histogramMode, value);
        }

        public bool IsLoading
        {
            get => _isLoading;
            set => SetProperty(ref _isLoading, value);
        }

        public bool IsFullScreen
        {
            get => _isFullScreen;
            set => SetProperty(ref _isFullScreen, value);
        }

        public bool IsMetadataDrawerOpen
        {
            get => _isMetadataDrawerOpen;
            set
            {
                if (SetProperty(ref _isMetadataDrawerOpen, value) && value)
                {
                    IsSettingsDrawerOpen = false;
                }
            }
        }

        public bool IsSettingsDrawerOpen
        {
            get => _isSettingsDrawerOpen;
            set
            {
                if (SetProperty(ref _isSettingsDrawerOpen, value) && value)
                {
                    IsMetadataDrawerOpen = false;
                }
            }
        }

        public bool IsFilmstripVisible
        {
            get => _isFilmstripVisible;
            set
            {
                if (SetProperty(ref _isFilmstripVisible, value))
                    SaveConfig();
            }
        }

        public bool ShowThumbnailFileName
        {
            get => _showThumbnailFileName;
            set
            {
                if (SetProperty(ref _showThumbnailFileName, value))
                    SaveConfig();
            }
        }

        public double ThumbnailCardSize
        {
            get => _thumbnailCardSize;
            set
            {
                double clamped = Math.Clamp(value, 48.0, 140.0);
                if (SetProperty(ref _thumbnailCardSize, clamped))
                    SaveConfig();
            }
        }

        public bool IsMiniMapEnabled
        {
            get => _isMiniMapEnabled;
            set
            {
                if (SetProperty(ref _isMiniMapEnabled, value))
                    SaveConfig();
            }
        }

        public bool IsPixelGridEnabled
        {
            get => _isPixelGridEnabled;
            set
            {
                if (SetProperty(ref _isPixelGridEnabled, value))
                    SaveConfig();
            }
        }

        public bool IsContextMenuRegistered
        {
            get => _isContextMenuRegistered;
            set => SetProperty(ref _isContextMenuRegistered, value);
        }

        public SortBy CurrentSortBy
        {
            get => _currentSortBy;
            set
            {
                if (SetProperty(ref _currentSortBy, value))
                {
                    _navigation.SetSorting(_currentSortBy, _currentSortDirection);
                    SaveConfig();
                }
            }
        }

        public SortDirection CurrentSortDirection
        {
            get => _currentSortDirection;
            set
            {
                if (SetProperty(ref _currentSortDirection, value))
                {
                    _navigation.SetSorting(_currentSortBy, _currentSortDirection);
                    OnPropertyChanged(nameof(IsSortDescending));
                    SaveConfig();
                }
            }
        }

        public bool IsSortDescending => _currentSortDirection == SortDirection.Descending;

        public double CurrentZoom
        {
            get => _currentZoom;
            set
            {
                if (SetProperty(ref _currentZoom, value))
                {
                    OnPropertyChanged(nameof(ZoomPercentageText));
                }
            }
        }

        public string ZoomPercentageText => $"{Math.Round(_currentZoom * 100)}%";

        public string StatusText
        {
            get => _statusText;
            set => SetProperty(ref _statusText, value);
        }

        public string OsdText
        {
            get => _osdText;
            set => SetProperty(ref _osdText, value);
        }

        public bool IsOsdVisible
        {
            get => _isOsdVisible;
            set => SetProperty(ref _isOsdVisible, value);
        }

        public bool HasHoverPixel
        {
            get => _hasHoverPixel;
            set => SetProperty(ref _hasHoverPixel, value);
        }

        public string HoverPixelText
        {
            get => _hoverPixelText;
            set => SetProperty(ref _hoverPixelText, value);
        }

        public Color HoverPixelColor
        {
            get => _hoverPixelColor;
            set => SetProperty(ref _hoverPixelColor, value);
        }

        public string CacheUsageText => $"{_cache.Count} / {_cache.Capacity} · {(_cache.MemoryUsageBytes / (1024.0 * 1024.0)):F1} MB";
        public string EngineBadgeText => NativeEngineBridge.IsAvailable
            ? (NativeEngineBridge.IsSimdSupported ? "ZeroRust AVX2" : "ZeroRust")
            : "WIC";

        public ImageFileItem? CurrentItem => _navigation.CurrentItem;
        public int CurrentIndex => _navigation.CurrentIndex + 1;
        public int TotalCount => _navigation.TotalCount;
        public string TitleText => CurrentItem != null
            ? $"{CurrentItem.FileName} ({CurrentIndex}/{TotalCount}) — ZView"
            : (!string.IsNullOrEmpty(_activeDisplayedPath)
                ? $"{Path.GetFileName(_activeDisplayedPath)} — ZView"
                : "ZView — Image Workstation");

        // Commands
        public ICommand OpenFileCommand { get; }
        public ICommand OpenFolderCommand { get; }
        public ICommand NextCommand { get; }
        public ICommand PreviousCommand { get; }
        public ICommand FirstCommand { get; }
        public ICommand LastCommand { get; }
        public ICommand SelectItemCommand { get; }
        public ICommand ToggleFullScreenCommand { get; }
        public ICommand ToggleMetadataCommand { get; }
        public ICommand ToggleSettingsCommand { get; }
        public ICommand ToggleFilmstripCommand { get; }
        public ICommand ToggleThemeCommand { get; }
        public ICommand ToggleLanguageCommand { get; }
        public ICommand OpenSkinStudioCommand { get; }
        public ICommand PrintImageCommand { get; }
        public ICommand CopyImageCommand { get; }
        public ICommand CopyPathCommand { get; }
        public ICommand DeleteFileCommand { get; }
        public ICommand RefreshCommand { get; }
        public ICommand OpenRecentItemCommand { get; }
        public ICommand RemoveRecentItemCommand { get; }
        public ICommand ClearRecentItemsCommand { get; }
        public ICommand RetryLoadCommand { get; }
        public ICommand ResetFilterCommand { get; }
        public ICommand ToggleLoupeCommand { get; }
        public ICommand ToggleFilterCommand { get; }
        public ICommand ToggleShortcutDialogCommand { get; }
        public ICommand CheckUpdateCommand { get; }
        public ICommand OpenUpdateDialogCommand { get; }
        public ICommand CloseUpdateDialogCommand { get; }
        public ICommand ToggleContextMenuCommand { get; }
        public ICommand RegisterContextMenuCommand { get; }
        public ICommand UnregisterContextMenuCommand { get; }
        public ICommand SetSortByCommand { get; }
        public ICommand ToggleSortDirectionCommand { get; }
        public ICommand SetHistogramModeCommand { get; }

        public MainViewModel(
            IImageLoaderService imageLoader,
            IFolderNavigationService navigation,
            IImageCacheService cache,
            IRecentFilesService? recentFiles = null,
            IUpdateCheckerService? updateChecker = null,
            IConfigurationService? configService = null)
        {
            _imageLoader = imageLoader ?? throw new ArgumentNullException(nameof(imageLoader));
            _navigation = navigation ?? throw new ArgumentNullException(nameof(navigation));
            _cache = cache ?? throw new ArgumentNullException(nameof(cache));
            _recentFiles = recentFiles ?? new RecentFilesService();
            _updateChecker = updateChecker ?? new GitHubUpdateCheckerService();
            _configService = configService ?? new ConfigurationService();

            // Load persisted user configuration
            var cfg = _configService.Load();
            _isDarkMode = cfg.DarkTheme;
            _isFilmstripVisible = cfg.ShowFilmstrip;
            _showThumbnailFileName = cfg.ShowThumbnailFileName;
            _thumbnailCardSize = Math.Clamp(cfg.ThumbnailCardSize, 48.0, 140.0);
            _isMiniMapEnabled = cfg.EnableMiniMap;
            _isPixelGridEnabled = cfg.EnablePixelGrid;
            _currentSortBy = cfg.SortBy;
            _currentSortDirection = cfg.SortDirection;
            _navigation.LoopMode = cfg.LoopMode;
            _navigation.SetSorting(_currentSortBy, _currentSortDirection);

            _selectedLanguage = SupportedLanguages.FirstOrDefault(l =>
                string.Equals(l.Code, cfg.LanguageCode, StringComparison.OrdinalIgnoreCase))
                ?? SupportedLanguages[0];

            _navigation.CurrentItemChanged += OnNavigationCurrentItemChanged;
            _navigation.ItemsListChanged += OnNavigationItemsListChanged;

            OpenFileCommand = new RelayCommand(OpenFile);
            OpenFolderCommand = new RelayCommand(OpenFolder);
            OpenRecentItemCommand = new RelayCommand(param =>
            {
                if (param is RecentFileEntry entry)
                    _ = OpenFileOrDirectoryAsync(entry.Path);
            });
            RemoveRecentItemCommand = new RelayCommand(param =>
            {
                if (param is RecentFileEntry entry)
                {
                    _recentFiles.RemoveRecent(entry.Path);
                    RefreshRecentItems();
                }
            });
            ClearRecentItemsCommand = new RelayCommand(() =>
            {
                _recentFiles.Clear();
                RefreshRecentItems();
            });
            RetryLoadCommand = new RelayCommand(() =>
            {
                if (!string.IsNullOrEmpty(_failedFilePath))
                    _ = LoadAndDisplayFileImmediateAsync(_failedFilePath);
            });
            ResetFilterCommand = new RelayCommand(() => SearchQuery = string.Empty);

            NextCommand = new RelayCommand(() => _navigation.MoveNext(), () => _navigation.HasNext);
            PreviousCommand = new RelayCommand(() => _navigation.MovePrevious(), () => _navigation.HasPrevious);
            FirstCommand = new RelayCommand(() => _navigation.MoveFirst(), () => _navigation.TotalCount > 0);
            LastCommand = new RelayCommand(() => _navigation.MoveLast(), () => _navigation.TotalCount > 0);
            SelectItemCommand = new RelayCommand(param =>
            {
                if (param is ImageFileItem item)
                    _navigation.SelectByPath(item.FilePath);
            });

            ToggleFullScreenCommand = new RelayCommand(() => IsFullScreen = !IsFullScreen);
            ToggleMetadataCommand = new RelayCommand(() => IsMetadataDrawerOpen = !IsMetadataDrawerOpen);
            ToggleSettingsCommand = new RelayCommand(() => IsSettingsDrawerOpen = !IsSettingsDrawerOpen);
            ToggleFilmstripCommand = new RelayCommand(() => IsFilmstripVisible = !IsFilmstripVisible);
            ToggleLoupeCommand = new RelayCommand(() => IsLoupeEnabled = !IsLoupeEnabled);
            ToggleFilterCommand = new RelayCommand(() =>
            {
                IsFilterVisible = !IsFilterVisible;
                if (!IsFilterVisible) SearchQuery = string.Empty;
            });
            ToggleShortcutDialogCommand = new RelayCommand(() => IsShortcutDialogOpen = !IsShortcutDialogOpen);

            SetSortByCommand = new RelayCommand(param =>
            {
                if (param is SortBy sb) CurrentSortBy = sb;
                else if (param is string s && Enum.TryParse<SortBy>(s, true, out var parsed)) CurrentSortBy = parsed;
            });
            ToggleSortDirectionCommand = new RelayCommand(() =>
            {
                CurrentSortDirection = _currentSortDirection == SortDirection.Ascending
                    ? SortDirection.Descending
                    : SortDirection.Ascending;
            });

            SetHistogramModeCommand = new RelayCommand(param =>
            {
                if (param is HistogramChannelMode m) HistogramMode = m;
                else if (param is string s && Enum.TryParse<HistogramChannelMode>(s, true, out var parsed)) HistogramMode = parsed;
            });

            CheckUpdateCommand = new RelayCommand(async () => await CheckForUpdatesAsync());
            OpenUpdateDialogCommand = new RelayCommand(() => IsUpdateDialogOpen = true);
            CloseUpdateDialogCommand = new RelayCommand(() => IsUpdateDialogOpen = false);

            _isContextMenuRegistered = OperatingSystem.IsWindows() && ShellContextMenuService.IsRegistered();

            RegisterContextMenuCommand = new RelayCommand(() =>
            {
                if (!OperatingSystem.IsWindows()) return;
                string fileVerb = ZeroUI.Core.Localization.LocalizationManager.Get("ZView.ContextMenu.FileVerb", "Xem bằng ZView");
                string dirVerb = ZeroUI.Core.Localization.LocalizationManager.Get("ZView.ContextMenu.DirVerb", "Xem ảnh bằng ZView");
                if (ShellContextMenuService.Register(fileVerb: fileVerb, dirVerb: dirVerb))
                {
                    IsContextMenuRegistered = true;
                    string msg = ZeroUI.Core.Localization.LocalizationManager.Get("ZView.ContextMenu.RegisteredSuccess", "Đã đăng ký menu chuột phải Windows Explorer");
                    StatusText = msg;
                    ShowOsd(msg);
                }
            });

            UnregisterContextMenuCommand = new RelayCommand(() =>
            {
                if (!OperatingSystem.IsWindows()) return;
                if (ShellContextMenuService.Unregister())
                {
                    IsContextMenuRegistered = false;
                    string msg = ZeroUI.Core.Localization.LocalizationManager.Get("ZView.ContextMenu.UnregisteredSuccess", "Đã gỡ menu chuột phải Windows Explorer");
                    StatusText = msg;
                    ShowOsd(msg);
                }
            });

            ToggleContextMenuCommand = new RelayCommand(() =>
            {
                if (IsContextMenuRegistered) UnregisterContextMenuCommand.Execute(null);
                else RegisterContextMenuCommand.Execute(null);
            });

            ToggleThemeCommand = new RelayCommand(() => IsDarkMode = !IsDarkMode);
            ToggleLanguageCommand = new RelayCommand(CycleLanguage);
            OpenSkinStudioCommand = new RelayCommand(() =>
            {
                try
                {
                    var dlg = new ZeroUI.Wpf.Theme.SkinStudioDialog();
                    dlg.Owner = Application.Current?.MainWindow;
                    dlg.ShowDialog();
                }
                catch (Exception ex)
                {
                    ShowOsd($"Skin Studio Error: {ex.Message}");
                }
            });

            PrintImageCommand = new RelayCommand(PrintImage, () => CurrentImageSource != null);
            CopyImageCommand = new RelayCommand(CopyImageToClipboard, () => CurrentImageSource != null);
            CopyPathCommand = new RelayCommand(CopyPathToClipboard, () => CurrentItem != null);
            DeleteFileCommand = new RelayCommand(DeleteCurrentFile, () => CurrentItem != null);
            RefreshCommand = new RelayCommand(() => _navigation.Refresh());

            RefreshRecentItems();
            _isInitialized = true;

            // Background update check on startup
            _ = Task.Run(async () =>
            {
                await Task.Delay(2500);
                await CheckForUpdatesAsync();
            });
        }

        private void SaveConfig()
        {
            if (!_isInitialized) return;
            _configService.Save(new ViewerConfiguration
            {
                SortBy = _currentSortBy,
                SortDirection = _currentSortDirection,
                LoopMode = _navigation.LoopMode,
                ShowFilmstrip = _isFilmstripVisible,
                ShowThumbnailFileName = _showThumbnailFileName,
                ThumbnailCardSize = _thumbnailCardSize,
                EnableMiniMap = _isMiniMapEnabled,
                EnablePixelGrid = _isPixelGridEnabled,
                DarkTheme = _isDarkMode,
                LanguageCode = _selectedLanguage?.Code ?? "vi-VN"
            });
        }

        public void UpdateHoverPixel(int x, int y, Color color)
        {
            if (x < 0 || y < 0)
            {
                ClearHoverPixel();
                return;
            }
            HoverPixelColor = color;
            HoverPixelText = $"X:{x} Y:{y}  #{color.R:X2}{color.G:X2}{color.B:X2}  RGB({color.R},{color.G},{color.B})";
            HasHoverPixel = true;
        }

        public void ClearHoverPixel()
        {
            HasHoverPixel = false;
            HoverPixelText = string.Empty;
        }

        public async Task CheckForUpdatesAsync()
        {
            try
            {
                var ver = Assembly.GetExecutingAssembly().GetName().Version;
                string verStr = ver != null ? $"{ver.Major}.{ver.Minor}.{Math.Max(0, ver.Build)}" : "2.0.0";
                var info = await _updateChecker.CheckForUpdateAsync("kzxl", "ZView", verStr).ConfigureAwait(false);
                if (info != null && info.HasUpdate)
                {
                    Application.Current?.Dispatcher.Invoke(() =>
                    {
                        AvailableUpdate = info;
                        ShowOsd($"Update available: {info.LatestVersion}");
                    });
                }
            }
            catch { }
        }

        private void ApplyFilter()
        {
            var dispatcher = Application.Current?.Dispatcher;
            void RunFilter()
            {
                FilteredItems.Clear();
                if (string.IsNullOrWhiteSpace(_searchQuery))
                {
                    foreach (var it in Items) FilteredItems.Add(it);
                }
                else
                {
                    string q = _searchQuery.Trim();
                    foreach (var it in Items)
                    {
                        if (it.FileName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                            it.Extension.Contains(q, StringComparison.OrdinalIgnoreCase))
                        {
                            FilteredItems.Add(it);
                        }
                    }
                }
                OnPropertyChanged(nameof(HasEmptyFilterResults));
            }

            if (dispatcher != null) dispatcher.Invoke(RunFilter);
            else RunFilter();
        }

        public void RefreshRecentItems()
        {
            var dispatcher = Application.Current?.Dispatcher;
            void RunRefresh()
            {
                RecentItems.Clear();
                foreach (var r in _recentFiles.GetRecentItems())
                {
                    RecentItems.Add(r);
                }
                OnPropertyChanged(nameof(HasRecentItems));
            }

            if (dispatcher != null) dispatcher.Invoke(RunRefresh);
            else RunRefresh();
        }

        /// <summary>
        /// First-Frame-First file/directory opening:
        /// Decodes and renders the target file immediately while scanning/sorting the sibling directory in background.
        /// </summary>
        public async Task OpenFileOrDirectoryAsync(string path)
        {
            if (string.IsNullOrWhiteSpace(path)) return;

            LoadErrorMessage = null;
            bool isDir = Directory.Exists(path);
            _recentFiles.AddRecent(path, isDir);
            RefreshRecentItems();

            if (File.Exists(path))
            {
                string? dir = Path.GetDirectoryName(path);

                // First-Frame-First: kick off immediate decode AND parallel directory scan
                var firstFrameTask = LoadAndDisplayFileImmediateAsync(path);
                Task dirTask = !string.IsNullOrEmpty(dir)
                    ? _navigation.LoadDirectoryAsync(dir, path)
                    : Task.Run(() => _navigation.LoadFiles(new[] { path }, path));

                await Task.WhenAll(firstFrameTask, dirTask).ConfigureAwait(false);
            }
            else if (isDir)
            {
                await _navigation.LoadDirectoryAsync(path).ConfigureAwait(false);
            }
        }

        private async Task LoadAndDisplayFileImmediateAsync(string filePath)
        {
            _loadCts?.Cancel();
            _loadCts = new CancellationTokenSource();
            var ct = _loadCts.Token;

            _failedFilePath = filePath;
            LoadErrorMessage = null;

            if (_cache.TryGetBundle(filePath, out var cached) && cached?.Bitmap != null)
            {
                ApplyBundleToUi(filePath, cached);
                return;
            }

            using var delayCts = CancellationTokenSource.CreateLinkedTokenSource(ct);
            _ = ShowLoadingDelayedAsync(delayCts.Token);

            try
            {
                var bundle = await _imageLoader.LoadImageBundleAsync(filePath, autoRotate: true, includeHistogram: true, ct).ConfigureAwait(false);
                delayCts.Cancel();
                if (ct.IsCancellationRequested) return;

                if (bundle.IsSuccess && bundle.Bitmap != null)
                {
                    _cache.PutBundle(filePath, bundle);
                    ApplyBundleToUi(filePath, bundle);
                }
                else
                {
                    void SetError()
                    {
                        CurrentImageSource = null;
                        CurrentMetadata = null;
                        CurrentHistogram = null;
                        _activeDisplayedPath = null;
                        LoadErrorMessage = bundle.ErrorMessage ?? "Unable to decode image.";
                        StatusText = LoadErrorMessage;
                    }
                    var disp = Application.Current?.Dispatcher;
                    if (disp != null && !disp.CheckAccess()) disp.Invoke(SetError);
                    else SetError();
                }
            }
            catch (OperationCanceledException)
            {
                delayCts.Cancel();
            }
            finally
            {
                delayCts.Cancel();
                if (!ct.IsCancellationRequested)
                {
                    var disp = Application.Current?.Dispatcher;
                    if (disp != null && !disp.CheckAccess()) disp.Invoke(() => IsLoading = false);
                    else IsLoading = false;
                }
            }
        }

        private async Task ShowLoadingDelayedAsync(CancellationToken ct)
        {
            try
            {
                await Task.Delay(150, ct).ConfigureAwait(false);
                if (!ct.IsCancellationRequested)
                {
                    var disp = Application.Current?.Dispatcher;
                    if (disp != null && !disp.CheckAccess()) disp.Invoke(() => IsLoading = true);
                    else IsLoading = true;
                }
            }
            catch (OperationCanceledException) { }
        }

        private void ApplyBundleToUi(string filePath, DecodedImageResult bundle)
        {
            void Apply()
            {
                _activeDisplayedPath = filePath;
                _failedFilePath = null;
                LoadErrorMessage = null;
                IsLoading = false;
                CurrentImageSource = bundle.Bitmap;
                CurrentMetadata = bundle.Metadata;
                CurrentHistogram = bundle.Histogram;
                UpdateStatusFromBundle(filePath, bundle);
                OnPropertyChanged(nameof(TitleText));
                OnPropertyChanged(nameof(CacheUsageText));
            }

            var dispatcher = Application.Current?.Dispatcher;
            if (dispatcher != null && !dispatcher.CheckAccess()) dispatcher.Invoke(Apply);
            else Apply();
        }

        private void UpdateStatusFromBundle(string filePath, DecodedImageResult bundle)
        {
            var bmp = bundle.Bitmap;
            if (bmp == null) return;

            var meta = bundle.Metadata;
            string aspect = meta?.AspectRatio ?? string.Empty;
            string mp = meta?.Megapixels ?? string.Empty;
            string sizeStr = meta?.FileSizeFormatted ?? new ImageFileItem(filePath).FormattedSize;
            string ext = Path.GetExtension(filePath).ToUpperInvariant().TrimStart('.');
            string latency = meta != null && meta.DecodeLatencyMs > 0 ? $"  ·  {meta.DecodeLatencyMs:F1} ms" : string.Empty;
            string countPrefix = TotalCount > 0 ? $"{CurrentIndex} / {TotalCount}  ·  " : string.Empty;

            StatusText = $"{countPrefix}{bmp.PixelWidth} × {bmp.PixelHeight} ({aspect})  ·  {mp}  ·  {sizeStr}  ·  {ext}{latency}";
        }

        private void OpenFile()
        {
            var dlg = new OpenFileDialog
            {
                Title = "Open Image — ZView",
                Filter =
                    "All Supported Images|*.jpg;*.jpeg;*.jfif;*.png;*.bmp;*.dib;*.gif;*.ico;*.cur;*.tif;*.tiff;*.webp;*.jxl;*.avif;*.heic;*.heif;*.qoi;*.exr;*.hdr;*.wdp;*.hdp;*.jxr;*.svg;*.svgz;*.psd;*.tga;*.dds;*.pbm;*.pgm;*.ppm;*.pam;*.pnm;*.ff;*.dng;*.cr2;*.cr3;*.nef;*.arw;*.raf;*.orf;*.rw2;*.pef;*.srw;*.raw|" +
                    "Standard & Next-Gen|*.jpg;*.jpeg;*.png;*.webp;*.jxl;*.avif;*.heic;*.gif;*.bmp;*.tiff;*.tif;*.qoi|" +
                    "Vector, Design & HDR|*.svg;*.svgz;*.psd;*.exr;*.hdr;*.tga;*.dds|" +
                    "Camera RAW|*.dng;*.cr2;*.cr3;*.nef;*.arw;*.raf;*.orf;*.rw2;*.pef;*.srw;*.raw|" +
                    "All Files (*.*)|*.*",
                CheckFileExists = true
            };

            if (dlg.ShowDialog() == true)
            {
                _ = OpenFileOrDirectoryAsync(dlg.FileName);
            }
        }

        private void OpenFolder()
        {
            var dlg = new OpenFolderDialog
            {
                Title = "Select Image Folder — ZView"
            };

            if (dlg.ShowDialog() == true)
            {
                _ = OpenFileOrDirectoryAsync(dlg.FolderName);
            }
        }

        private void OnNavigationItemsListChanged(object? sender, EventArgs e)
        {
            var snapshot = _navigation.Items;
            var dispatcher = Application.Current?.Dispatcher;

            void UpdateItems()
            {
                Items.Clear();
                foreach (var item in snapshot) Items.Add(item);
                ApplyFilter();
                OnPropertyChanged(nameof(CurrentItem));
                OnPropertyChanged(nameof(CurrentIndex));
                OnPropertyChanged(nameof(TotalCount));
                OnPropertyChanged(nameof(TitleText));
            }

            if (dispatcher != null) dispatcher.Invoke(UpdateItems);
            else UpdateItems();

            TriggerPriorityThumbnailLoading();
        }

        private void TriggerPriorityThumbnailLoading()
        {
            _thumbnailCts?.Cancel();
            _thumbnailCts = new CancellationTokenSource();
            var ct = _thumbnailCts.Token;

            int curIdx = _navigation.CurrentIndex;
            var allItems = _navigation.Items.ToList();
            if (allItems.Count == 0) return;

            _ = Task.Run(async () =>
            {
                var priorityList = new List<ImageFileItem>(allItems.Count);
                var seen = new HashSet<ImageFileItem>();

                int start = Math.Max(0, curIdx - 3);
                int end = Math.Min(allItems.Count - 1, curIdx + 18);
                for (int i = start; i <= end; i++)
                {
                    if (seen.Add(allItems[i])) priorityList.Add(allItems[i]);
                }
                foreach (var it in allItems)
                {
                    if (seen.Add(it)) priorityList.Add(it);
                }

                int workers = Math.Clamp(Environment.ProcessorCount, 2, 6);
                using var gate = new SemaphoreSlim(workers, workers);

                var tasks = priorityList.Select(async item =>
                {
                    if (ct.IsCancellationRequested || item.Thumbnail != null) return;
                    await gate.WaitAsync(ct).ConfigureAwait(false);
                    try
                    {
                        if (ct.IsCancellationRequested || item.Thumbnail != null) return;
                        var thumb = await _imageLoader.LoadThumbnailAsync(item.FilePath, targetSize: 160, ct).ConfigureAwait(false);
                        if (thumb != null && !ct.IsCancellationRequested)
                        {
                            var disp = Application.Current?.Dispatcher;
                            if (disp != null)
                            {
                                _ = disp.InvokeAsync(() => item.Thumbnail = thumb, DispatcherPriority.Background);
                            }
                            else
                            {
                                item.Thumbnail = thumb;
                            }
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
            }, ct);
        }

        private async void OnNavigationCurrentItemChanged(object? sender, EventArgs e)
        {
            void UpdateNavProps()
            {
                OnPropertyChanged(nameof(CurrentItem));
                OnPropertyChanged(nameof(CurrentIndex));
                OnPropertyChanged(nameof(TotalCount));
                OnPropertyChanged(nameof(TitleText));
            }

            var disp = Application.Current?.Dispatcher;
            if (disp != null && !disp.CheckAccess()) disp.Invoke(UpdateNavProps);
            else UpdateNavProps();

            var item = CurrentItem;
            if (item == null)
            {
                void ClearView()
                {
                    CurrentImageSource = null;
                    CurrentMetadata = null;
                    CurrentHistogram = null;
                    _activeDisplayedPath = null;
                    StatusText = "No images found";
                }
                if (disp != null && !disp.CheckAccess()) disp.Invoke(ClearView);
                else ClearView();
                return;
            }

            // If First-Frame-First already loaded and presented this exact file, skip redundant decode
            if (string.Equals(_activeDisplayedPath, item.FilePath, StringComparison.OrdinalIgnoreCase) && CurrentImageSource != null)
            {
                if (_cache.TryGetBundle(item.FilePath, out var existingBundle) && existingBundle != null)
                {
                    void RefreshStatus() => UpdateStatusFromBundle(item.FilePath, existingBundle);
                    if (disp != null && !disp.CheckAccess()) disp.Invoke(RefreshStatus);
                    else RefreshStatus();
                }
                PrefetchNeighbors();
                return;
            }

            ShowOsd($"{item.FileName}  [{CurrentIndex} / {TotalCount}]");
            await LoadAndDisplayFileImmediateAsync(item.FilePath).ConfigureAwait(false);
            PrefetchNeighbors();
        }

        private void PrefetchNeighbors()
        {
            _prefetchCts?.Cancel();
            _prefetchCts = new CancellationTokenSource();
            var ct = _prefetchCts.Token;

            var neighbors = _navigation.GetNeighborPaths(forwardCount: 3, backwardCount: 2);
            _ = Task.Run(async () =>
            {
                await _cache.PrefetchAsync(neighbors, _imageLoader, ct).ConfigureAwait(false);
                if (!ct.IsCancellationRequested)
                {
                    Application.Current?.Dispatcher.InvokeAsync(
                        () => OnPropertyChanged(nameof(CacheUsageText)),
                        DispatcherPriority.Background);
                }
            }, ct);
        }

        private void CopyImageToClipboard()
        {
            if (CurrentImageSource != null)
            {
                try
                {
                    Clipboard.SetImage(CurrentImageSource);
                    ShowOsd("Image copied to clipboard");
                }
                catch { }
            }
        }

        private void CopyPathToClipboard()
        {
            if (CurrentItem != null)
            {
                try
                {
                    Clipboard.SetText(CurrentItem.FilePath);
                    ShowOsd("File path copied");
                }
                catch { }
            }
        }

        private void DeleteCurrentFile()
        {
            if (CurrentItem == null) return;

            var result = MessageBox.Show(
                $"Move this file to Recycle Bin?\n\n{CurrentItem.FileName}",
                "Confirm Delete — ZView",
                MessageBoxButton.YesNo,
                MessageBoxImage.Question);

            if (result == MessageBoxResult.Yes)
            {
                try
                {
                    string pathToDelete = CurrentItem.FilePath;
                    Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(
                        pathToDelete,
                        Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs,
                        Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);

                    _cache.Remove(pathToDelete);
                    _activeDisplayedPath = null;
                    _navigation.Refresh();
                    ShowOsd("Moved to Recycle Bin");
                }
                catch (Exception ex)
                {
                    MessageBox.Show($"Failed to delete file: {ex.Message}", "Delete Error", MessageBoxButton.OK, MessageBoxImage.Error);
                }
            }
        }

        private void PrintImage()
        {
            if (CurrentImageSource == null) return;

            try
            {
                var printDlg = new System.Windows.Controls.PrintDialog();
                if (printDlg.ShowDialog() == true)
                {
                    double printableWidth = printDlg.PrintableAreaWidth;
                    double printableHeight = printDlg.PrintableAreaHeight;

                    var bitmap = CurrentImageSource;
                    double imgWidth = bitmap.PixelWidth;
                    double imgHeight = bitmap.PixelHeight;

                    if (imgWidth <= 0 || imgHeight <= 0) return;

                    double scale = Math.Min(printableWidth / imgWidth, printableHeight / imgHeight);
                    double targetWidth = imgWidth * scale;
                    double targetHeight = imgHeight * scale;

                    double offsetX = (printableWidth - targetWidth) / 2.0;
                    double offsetY = (printableHeight - targetHeight) / 2.0;

                    var visual = new System.Windows.Media.DrawingVisual();
                    using (var dc = visual.RenderOpen())
                    {
                        dc.DrawImage(bitmap, new Rect(offsetX, offsetY, targetWidth, targetHeight));
                    }

                    string title = CurrentItem != null ? $"ZView — {CurrentItem.FileName}" : "ZView Image";
                    printDlg.PrintVisual(visual, title);
                    ShowOsd("Sent to printer");
                }
            }
            catch (Exception ex)
            {
                MessageBox.Show($"Unable to print image: {ex.Message}", "Print Error — ZView", MessageBoxButton.OK, MessageBoxImage.Error);
            }
        }

        public void CycleLanguage()
        {
            int currentIndex = SupportedLanguages.IndexOf(_selectedLanguage ?? SupportedLanguages[0]);
            int nextIndex = (currentIndex + 1) % SupportedLanguages.Count;
            SelectedLanguage = SupportedLanguages[nextIndex];
        }

        public void ShowOsd(string text)
        {
            void SetOsd()
            {
                OsdText = text;
                IsOsdVisible = true;
            }

            var disp = Application.Current?.Dispatcher;
            if (disp != null && !disp.CheckAccess()) disp.Invoke(SetOsd);
            else SetOsd();

            _ = Task.Run(async () =>
            {
                await Task.Delay(1800).ConfigureAwait(false);
                Application.Current?.Dispatcher.InvokeAsync(() =>
                {
                    if (OsdText == text) IsOsdVisible = false;
                }, DispatcherPriority.Background);
            });
        }
    }

    public class LanguageItem
    {
        public string Code { get; set; } = string.Empty;
        public string DisplayName { get; set; } = string.Empty;
        public override string ToString() => DisplayName;
    }
}
