using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using ZView.Core.Models;
using ZView.Core.Utils;

namespace ZView.Core.Services
{
    public class FolderNavigationService : IFolderNavigationService
    {
        private readonly IImageLoaderService _imageLoader;
        private readonly List<ImageFileItem> _items = new();
        private readonly object _syncLock = new();
        private FileSystemWatcher? _watcher;
        private int _currentIndex = -1;
        private bool _isDisposed;
        private long _loadGeneration;

        public string? CurrentDirectory { get; private set; }
        public SortBy CurrentSortBy { get; private set; } = SortBy.Name;
        public SortDirection CurrentSortDirection { get; private set; } = SortDirection.Ascending;
        public LoopMode LoopMode { get; set; } = LoopMode.Loop;

        public event EventHandler? CurrentItemChanged;
        public event EventHandler? ItemsListChanged;

        public IReadOnlyList<ImageFileItem> Items
        {
            get
            {
                lock (_syncLock)
                {
                    return _items.ToList();
                }
            }
        }

        public int TotalCount
        {
            get
            {
                lock (_syncLock)
                {
                    return _items.Count;
                }
            }
        }

        public int CurrentIndex
        {
            get
            {
                lock (_syncLock) return _currentIndex;
            }
            set
            {
                bool fireEvent = false;
                lock (_syncLock)
                {
                    if (_items.Count == 0)
                    {
                        _currentIndex = -1;
                        fireEvent = true;
                    }
                    else
                    {
                        int clamped = Math.Clamp(value, 0, _items.Count - 1);
                        if (_currentIndex != clamped)
                        {
                            _currentIndex = clamped;
                            fireEvent = true;
                        }
                    }
                }

                if (fireEvent)
                {
                    CurrentItemChanged?.Invoke(this, EventArgs.Empty);
                }
            }
        }

        public ImageFileItem? CurrentItem
        {
            get
            {
                lock (_syncLock)
                {
                    return _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex] : null;
                }
            }
        }

        public bool HasNext
        {
            get
            {
                lock (_syncLock)
                {
                    return _items.Count > 1 && (LoopMode == LoopMode.Loop || _currentIndex < _items.Count - 1);
                }
            }
        }

        public bool HasPrevious
        {
            get
            {
                lock (_syncLock)
                {
                    return _items.Count > 1 && (LoopMode == LoopMode.Loop || _currentIndex > 0);
                }
            }
        }

        public FolderNavigationService(IImageLoaderService imageLoader)
        {
            _imageLoader = imageLoader ?? throw new ArgumentNullException(nameof(imageLoader));
        }

        public void LoadDirectory(string directoryPath, string? selectedFilePath = null)
        {
            long gen = Interlocked.Increment(ref _loadGeneration);
            if (string.IsNullOrWhiteSpace(directoryPath) || !Directory.Exists(directoryPath))
            {
                lock (_syncLock)
                {
                    _items.Clear();
                    CurrentDirectory = null;
                    _currentIndex = -1;
                }
                StopWatcher();
                CurrentItemChanged?.Invoke(this, EventArgs.Empty);
                ItemsListChanged?.Invoke(this, EventArgs.Empty);
                return;
            }

            List<ImageFileItem> files = ScanDirectoryInternal(directoryPath, CurrentSortBy, CurrentSortDirection);
            if (gen != Interlocked.Read(ref _loadGeneration)) return;

            ApplyLoadedItems(directoryPath, files, selectedFilePath, setupWatcher: true);
        }

        public async Task LoadDirectoryAsync(string directoryPath, string? selectedFilePath = null, CancellationToken ct = default)
        {
            long gen = Interlocked.Increment(ref _loadGeneration);
            if (string.IsNullOrWhiteSpace(directoryPath) || !Directory.Exists(directoryPath))
            {
                lock (_syncLock)
                {
                    _items.Clear();
                    CurrentDirectory = null;
                    _currentIndex = -1;
                }
                StopWatcher();
                CurrentItemChanged?.Invoke(this, EventArgs.Empty);
                ItemsListChanged?.Invoke(this, EventArgs.Empty);
                return;
            }

            SortBy sortBy;
            SortDirection sortDir;
            lock (_syncLock)
            {
                sortBy = CurrentSortBy;
                sortDir = CurrentSortDirection;
            }

            List<ImageFileItem> files = await Task.Run(() =>
            {
                ct.ThrowIfCancellationRequested();
                return ScanDirectoryInternal(directoryPath, sortBy, sortDir);
            }, ct).ConfigureAwait(false);

            if (ct.IsCancellationRequested || gen != Interlocked.Read(ref _loadGeneration))
                return;

            ApplyLoadedItems(directoryPath, files, selectedFilePath, setupWatcher: true);
        }

        private List<ImageFileItem> ScanDirectoryInternal(string directoryPath, SortBy sortBy, SortDirection sortDir)
        {
            // Note: Only use NativeEngineBridge if the injected IImageLoaderService matches the canonical set,
            // or filter native results with _imageLoader.IsSupportedExtension so custom loaders still work.
            if (NativeEngineBridge.TryScanDirectory(directoryPath, sortBy, sortDir, out var nativeItems) && nativeItems != null)
            {
                return nativeItems.Where(i => _imageLoader.IsSupportedExtension(i.Extension)).ToList();
            }

            var dir = new DirectoryInfo(directoryPath);
            var files = dir.EnumerateFiles()
                .Where(f => _imageLoader.IsSupportedExtension(f.Extension))
                .Select(f => new ImageFileItem(f))
                .ToList();

            ApplySorting(files, sortBy, sortDir);
            return files;
        }

        private void ApplyLoadedItems(string? directoryPath, List<ImageFileItem> files, string? selectedFilePath, bool setupWatcher)
        {
            bool itemChanged = false;
            lock (_syncLock)
            {
                CurrentDirectory = directoryPath;
                _items.Clear();
                _items.AddRange(files);

                int newIndex = -1;
                if (!string.IsNullOrWhiteSpace(selectedFilePath))
                {
                    newIndex = _items.FindIndex(i => string.Equals(i.FilePath, selectedFilePath, StringComparison.OrdinalIgnoreCase));
                }
                if (newIndex < 0 && _items.Count > 0)
                {
                    newIndex = 0;
                }

                if (_currentIndex != newIndex || _items.Count == 0)
                {
                    _currentIndex = newIndex;
                    itemChanged = true;
                }
                else
                {
                    itemChanged = true;
                }
            }

            if (setupWatcher && !string.IsNullOrWhiteSpace(directoryPath))
            {
                SetupWatcher(directoryPath);
            }
            else
            {
                StopWatcher();
            }

            if (itemChanged)
            {
                CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            }
            ItemsListChanged?.Invoke(this, EventArgs.Empty);
        }

        public void LoadFiles(IEnumerable<string> filePaths, string? selectedFilePath = null)
        {
            Interlocked.Increment(ref _loadGeneration);
            var items = filePaths
                .Where(File.Exists)
                .Where(p => _imageLoader.IsSupportedExtension(Path.GetExtension(p)))
                .Select(p => new ImageFileItem(p))
                .ToList();

            ApplySorting(items, CurrentSortBy, CurrentSortDirection);
            ApplyLoadedItems(null, items, selectedFilePath, setupWatcher: false);
        }

        public ImageFileItem? MoveNext()
        {
            bool changed = false;
            ImageFileItem? current;
            lock (_syncLock)
            {
                if (_items.Count == 0) return null;

                if (_currentIndex < _items.Count - 1)
                {
                    _currentIndex++;
                    changed = true;
                }
                else if (LoopMode == LoopMode.Loop && _currentIndex != 0)
                {
                    _currentIndex = 0;
                    changed = true;
                }
                current = _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex] : null;
            }

            if (changed) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            return current;
        }

        public ImageFileItem? MovePrevious()
        {
            bool changed = false;
            ImageFileItem? current;
            lock (_syncLock)
            {
                if (_items.Count == 0) return null;

                if (_currentIndex > 0)
                {
                    _currentIndex--;
                    changed = true;
                }
                else if (LoopMode == LoopMode.Loop && _items.Count - 1 != _currentIndex)
                {
                    _currentIndex = _items.Count - 1;
                    changed = true;
                }
                current = _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex] : null;
            }

            if (changed) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            return current;
        }

        public ImageFileItem? MoveFirst()
        {
            bool changed = false;
            ImageFileItem? current;
            lock (_syncLock)
            {
                if (_items.Count == 0) return null;
                if (_currentIndex != 0)
                {
                    _currentIndex = 0;
                    changed = true;
                }
                current = _items[0];
            }

            if (changed) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            return current;
        }

        public ImageFileItem? MoveLast()
        {
            bool changed = false;
            ImageFileItem? current;
            lock (_syncLock)
            {
                if (_items.Count == 0) return null;
                int last = _items.Count - 1;
                if (_currentIndex != last)
                {
                    _currentIndex = last;
                    changed = true;
                }
                current = _items[last];
            }

            if (changed) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            return current;
        }

        public bool SelectByPath(string filePath)
        {
            if (string.IsNullOrWhiteSpace(filePath)) return false;

            bool found = false;
            bool changed = false;
            lock (_syncLock)
            {
                int index = _items.FindIndex(i => string.Equals(i.FilePath, filePath, StringComparison.OrdinalIgnoreCase));
                if (index >= 0)
                {
                    found = true;
                    if (_currentIndex != index)
                    {
                        _currentIndex = index;
                        changed = true;
                    }
                }
            }

            if (changed) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            return found;
        }

        public void SetSorting(SortBy sortBy, SortDirection direction)
        {
            bool itemChanged = false;
            lock (_syncLock)
            {
                CurrentSortBy = sortBy;
                CurrentSortDirection = direction;
                string? currentSelectedPath = _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex].FilePath : null;

                ApplySorting(_items, sortBy, direction);

                if (!string.IsNullOrWhiteSpace(currentSelectedPath))
                {
                    int newIdx = _items.FindIndex(i => string.Equals(i.FilePath, currentSelectedPath, StringComparison.OrdinalIgnoreCase));
                    if (newIdx >= 0 && newIdx != _currentIndex)
                    {
                        _currentIndex = newIdx;
                        itemChanged = true;
                    }
                }
            }

            if (itemChanged) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            ItemsListChanged?.Invoke(this, EventArgs.Empty);
        }

        public void Refresh()
        {
            string? dir;
            string? currentSelected;
            lock (_syncLock)
            {
                dir = CurrentDirectory;
                currentSelected = _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex].FilePath : null;
            }

            if (!string.IsNullOrWhiteSpace(dir) && Directory.Exists(dir))
            {
                LoadDirectory(dir, currentSelected);
            }
        }

        public List<string> GetNeighborPaths(int forwardCount = 2, int backwardCount = 2)
        {
            var neighbors = new List<string>();
            lock (_syncLock)
            {
                if (_items.Count <= 1 || _currentIndex < 0) return neighbors;

                for (int i = 1; i <= forwardCount; i++)
                {
                    int nextIndex = _currentIndex + i;
                    if (nextIndex < _items.Count)
                    {
                        neighbors.Add(_items[nextIndex].FilePath);
                    }
                    else if (LoopMode == LoopMode.Loop)
                    {
                        int wrapped = nextIndex % _items.Count;
                        if (wrapped != _currentIndex && !neighbors.Contains(_items[wrapped].FilePath))
                            neighbors.Add(_items[wrapped].FilePath);
                    }
                }

                for (int i = 1; i <= backwardCount; i++)
                {
                    int prevIndex = _currentIndex - i;
                    if (prevIndex >= 0)
                    {
                        if (!neighbors.Contains(_items[prevIndex].FilePath))
                            neighbors.Add(_items[prevIndex].FilePath);
                    }
                    else if (LoopMode == LoopMode.Loop)
                    {
                        int wrapped = (_items.Count + (prevIndex % _items.Count)) % _items.Count;
                        if (wrapped != _currentIndex && !neighbors.Contains(_items[wrapped].FilePath))
                        {
                            neighbors.Add(_items[wrapped].FilePath);
                        }
                    }
                }
            }

            return neighbors;
        }

        private static void ApplySorting(List<ImageFileItem> list, SortBy sortBy, SortDirection direction)
        {
            switch (sortBy)
            {
                case SortBy.Name:
                    list.Sort((a, b) => NaturalStringComparer.Default.Compare(a.FileName, b.FileName));
                    break;
                case SortBy.DateModified:
                    list.Sort((a, b) => a.DateModified.CompareTo(b.DateModified));
                    break;
                case SortBy.FileSize:
                    list.Sort((a, b) => a.FileSizeBytes.CompareTo(b.FileSizeBytes));
                    break;
                case SortBy.Extension:
                    list.Sort((a, b) =>
                    {
                        int extCmp = string.Compare(a.Extension, b.Extension, StringComparison.OrdinalIgnoreCase);
                        return extCmp != 0 ? extCmp : NaturalStringComparer.Default.Compare(a.FileName, b.FileName);
                    });
                    break;
            }

            if (direction == SortDirection.Descending)
            {
                list.Reverse();
            }
        }

        private void SetupWatcher(string directoryPath)
        {
            StopWatcher();
            try
            {
                _watcher = new FileSystemWatcher(directoryPath)
                {
                    NotifyFilter = NotifyFilters.FileName | NotifyFilters.LastWrite | NotifyFilters.Size,
                    EnableRaisingEvents = true
                };

                _watcher.Created += (s, e) => OnFileCreatedOrDeleted(e.FullPath, isCreated: true);
                _watcher.Deleted += (s, e) => OnFileCreatedOrDeleted(e.FullPath, isCreated: false);
                _watcher.Renamed += (s, e) => OnFileRenamed(e.OldFullPath, e.FullPath);
            }
            catch
            {
                // FileSystemWatcher might fail on some network/virtual drives
            }
        }

        private void StopWatcher()
        {
            if (_watcher != null)
            {
                _watcher.EnableRaisingEvents = false;
                _watcher.Dispose();
                _watcher = null;
            }
        }

        private void OnFileCreatedOrDeleted(string fullPath, bool isCreated)
        {
            if (!_imageLoader.IsSupportedExtension(Path.GetExtension(fullPath))) return;

            bool currentChanged = false;
            lock (_syncLock)
            {
                string? selectedPath = _currentIndex >= 0 && _currentIndex < _items.Count ? _items[_currentIndex].FilePath : null;
                if (isCreated)
                {
                    if (!_items.Any(i => string.Equals(i.FilePath, fullPath, StringComparison.OrdinalIgnoreCase)))
                    {
                        _items.Add(new ImageFileItem(fullPath));
                        ApplySorting(_items, CurrentSortBy, CurrentSortDirection);
                        if (selectedPath != null)
                        {
                            _currentIndex = _items.FindIndex(i => string.Equals(i.FilePath, selectedPath, StringComparison.OrdinalIgnoreCase));
                        }
                    }
                }
                else
                {
                    int index = _items.FindIndex(i => string.Equals(i.FilePath, fullPath, StringComparison.OrdinalIgnoreCase));
                    if (index >= 0)
                    {
                        _items.RemoveAt(index);
                        if (_items.Count == 0)
                        {
                            _currentIndex = -1;
                            currentChanged = true;
                        }
                        else if (_currentIndex >= _items.Count)
                        {
                            _currentIndex = _items.Count - 1;
                            currentChanged = true;
                        }
                        else if (index == _currentIndex)
                        {
                            currentChanged = true;
                        }
                    }
                }
            }

            if (currentChanged) CurrentItemChanged?.Invoke(this, EventArgs.Empty);
            ItemsListChanged?.Invoke(this, EventArgs.Empty);
        }

        private void OnFileRenamed(string oldFullPath, string newFullPath)
        {
            lock (_syncLock)
            {
                int index = _items.FindIndex(i => string.Equals(i.FilePath, oldFullPath, StringComparison.OrdinalIgnoreCase));
                if (index >= 0)
                {
                    if (_imageLoader.IsSupportedExtension(Path.GetExtension(newFullPath)))
                    {
                        _items[index] = new ImageFileItem(newFullPath);
                        ApplySorting(_items, CurrentSortBy, CurrentSortDirection);
                    }
                    else
                    {
                        _items.RemoveAt(index);
                    }
                }
                else if (_imageLoader.IsSupportedExtension(Path.GetExtension(newFullPath)))
                {
                    _items.Add(new ImageFileItem(newFullPath));
                    ApplySorting(_items, CurrentSortBy, CurrentSortDirection);
                }
            }

            ItemsListChanged?.Invoke(this, EventArgs.Empty);
        }

        public void Dispose()
        {
            if (!_isDisposed)
            {
                StopWatcher();
                _isDisposed = true;
            }
        }
    }
}
