using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using ZView.Core.Models;
using ZView.ViewModels;

namespace ZView.Views
{
    public partial class MainWindow : Window
    {
        private readonly MainViewModel _vm;
        private WindowState _previousWindowState = WindowState.Normal;
        private WindowStyle _previousWindowStyle = WindowStyle.SingleBorderWindow;

        public MainWindow(MainViewModel vm)
        {
            InitializeComponent();
            _vm = vm ?? throw new ArgumentNullException(nameof(vm));
            DataContext = _vm;

            _vm.PropertyChanged += (s, e) =>
            {
                if (e.PropertyName == nameof(MainViewModel.IsFullScreen))
                {
                    ApplyFullScreenMode(_vm.IsFullScreen);
                }
                else if (e.PropertyName == nameof(MainViewModel.CurrentImageSource))
                {
                    ImageViewer.FitToWindow();
                    if (_vm.CurrentItem != null)
                    {
                        FilmstripList.ScrollIntoView(_vm.CurrentItem);
                    }
                }
                else if (e.PropertyName == nameof(MainViewModel.IsFilterVisible) && _vm.IsFilterVisible)
                {
                    Dispatcher.BeginInvoke(new Action(() =>
                    {
                        FilterSearchBox.Focus();
                        FilterSearchBox.SelectAll();
                    }));
                }
            };
        }

        #region Window Caption Buttons

        private void BtnMinimize_Click(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;

        private void BtnMaximize_Click(object sender, RoutedEventArgs e)
        {
            WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
        }

        private void BtnClose_Click(object sender, RoutedEventArgs e) => Close();

        #endregion

        #region Fullscreen, Drag/Drop & Live Pixel Probe

        private void ApplyFullScreenMode(bool isFullScreen)
        {
            if (isFullScreen)
            {
                _previousWindowState = WindowState;
                _previousWindowStyle = WindowStyle;

                WindowStyle = WindowStyle.None;
                WindowState = WindowState.Maximized;
            }
            else
            {
                WindowStyle = _previousWindowStyle;
                WindowState = _previousWindowState;
            }
        }

        private void Window_DragEnter(object sender, DragEventArgs e)
        {
            if (e.Data.GetDataPresent(DataFormats.FileDrop))
            {
                _vm.IsDragOver = true;
            }
        }

        private void Window_DragOver(object sender, DragEventArgs e)
        {
            if (e.Data.GetDataPresent(DataFormats.FileDrop))
            {
                e.Effects = DragDropEffects.Copy;
                _vm.IsDragOver = true;
            }
            else
            {
                e.Effects = DragDropEffects.None;
            }
            e.Handled = true;
        }

        private void Window_DragLeave(object sender, DragEventArgs e)
        {
            _vm.IsDragOver = false;
        }

        private void Window_Drop(object sender, DragEventArgs e)
        {
            _vm.IsDragOver = false;
            if (e.Data.GetDataPresent(DataFormats.FileDrop))
            {
                var files = (string[])e.Data.GetData(DataFormats.FileDrop);
                if (files != null && files.Length > 0)
                {
                    _ = _vm.OpenFileOrDirectoryAsync(files[0]);
                }
            }
        }

        private void ImageViewer_HoverPixelChanged(object? sender, (int X, int Y, Color Color) e)
        {
            _vm.UpdateHoverPixel(e.X, e.Y, e.Color);
        }

        private void ImageViewer_MouseLeave(object sender, MouseEventArgs e)
        {
            _vm.ClearHoverPixel();
        }

        #endregion

        #region Keyboard Navigation & Shortcuts

        private void Window_KeyDown(object sender, KeyEventArgs e)
        {
            // Protect text input focus (e.g. FilterSearchBox) from single-key shortcuts
            if (Keyboard.FocusedElement is TextBoxBase)
            {
                if (e.Key == Key.Escape)
                {
                    if (!string.IsNullOrEmpty(_vm.SearchQuery))
                    {
                        _vm.SearchQuery = string.Empty;
                    }
                    else
                    {
                        _vm.IsFilterVisible = false;
                        ImageViewer.Focus();
                    }
                    e.Handled = true;
                }
                return;
            }

            if (e.Key == Key.Escape)
            {
                if (_vm.IsUpdateDialogOpen) { _vm.IsUpdateDialogOpen = false; e.Handled = true; return; }
                if (_vm.IsShortcutDialogOpen) { _vm.IsShortcutDialogOpen = false; e.Handled = true; return; }
                if (_vm.IsFilterVisible) { _vm.IsFilterVisible = false; _vm.SearchQuery = string.Empty; e.Handled = true; return; }
                if (_vm.IsMetadataDrawerOpen) { _vm.IsMetadataDrawerOpen = false; e.Handled = true; return; }
                if (_vm.IsSettingsDrawerOpen) { _vm.IsSettingsDrawerOpen = false; e.Handled = true; return; }
                if (_vm.IsFullScreen) { _vm.IsFullScreen = false; e.Handled = true; return; }
                return;
            }

            bool ctrl = Keyboard.Modifiers.HasFlag(ModifierKeys.Control);
            bool shift = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);
            bool alt = Keyboard.Modifiers.HasFlag(ModifierKeys.Alt);

            if (ctrl && !alt)
            {
                switch (e.Key)
                {
                    case Key.O:
                        if (shift) _vm.OpenFolderCommand.Execute(null);
                        else _vm.OpenFileCommand.Execute(null);
                        e.Handled = true;
                        return;
                    case Key.D0:
                    case Key.NumPad0:
                        ImageViewer.FitToWindow();
                        e.Handled = true;
                        return;
                    case Key.D1:
                    case Key.NumPad1:
                        ImageViewer.ActualSize();
                        e.Handled = true;
                        return;
                    case Key.R:
                        if (shift) ImageViewer.RotateCounterClockwise();
                        else ImageViewer.RotateClockwise();
                        e.Handled = true;
                        return;
                    case Key.H:
                        ImageViewer.ToggleFlipHorizontal();
                        e.Handled = true;
                        return;
                    case Key.V:
                        ImageViewer.ToggleFlipVertical();
                        e.Handled = true;
                        return;
                    case Key.C:
                        if (shift) _vm.CopyPathCommand.Execute(null);
                        else _vm.CopyImageCommand.Execute(null);
                        e.Handled = true;
                        return;
                    case Key.P:
                        if (_vm.PrintImageCommand.CanExecute(null))
                            _vm.PrintImageCommand.Execute(null);
                        e.Handled = true;
                        return;
                    case Key.F:
                        _vm.IsFilterVisible = true;
                        e.Handled = true;
                        return;
                }
                return;
            }

            if (ctrl || alt) return;

            switch (e.Key)
            {
                case Key.Right:
                case Key.Space:
                case Key.PageDown:
                    if (_vm.NextCommand.CanExecute(null)) _vm.NextCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.Left:
                case Key.Back:
                case Key.PageUp:
                    if (_vm.PreviousCommand.CanExecute(null)) _vm.PreviousCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.Home:
                    if (_vm.FirstCommand.CanExecute(null)) _vm.FirstCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.End:
                    if (_vm.LastCommand.CanExecute(null)) _vm.LastCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.F:
                    ImageViewer.FitToWindow();
                    e.Handled = true;
                    break;
                case Key.D1:
                case Key.NumPad1:
                    ImageViewer.ActualSize();
                    e.Handled = true;
                    break;
                case Key.R:
                    ImageViewer.RotateClockwise();
                    e.Handled = true;
                    break;
                case Key.L:
                    ImageViewer.RotateCounterClockwise();
                    e.Handled = true;
                    break;
                case Key.H:
                    ImageViewer.ToggleFlipHorizontal();
                    e.Handled = true;
                    break;
                case Key.V:
                    ImageViewer.ToggleFlipVertical();
                    e.Handled = true;
                    break;
                case Key.Z:
                    _vm.ToggleLoupeCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.Oem2:
                    if (shift)
                        _vm.ToggleShortcutDialogCommand.Execute(null);
                    else
                        _vm.IsFilterVisible = true;
                    e.Handled = true;
                    break;
                case Key.F1:
                    _vm.ToggleShortcutDialogCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.I:
                    _vm.ToggleMetadataCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.S:
                    _vm.ToggleSettingsCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.B:
                    _vm.ToggleFilmstripCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.T:
                    _vm.ToggleThemeCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.Delete:
                    if (_vm.DeleteFileCommand.CanExecute(null)) _vm.DeleteFileCommand.Execute(null);
                    e.Handled = true;
                    break;
                case Key.Add:
                case Key.OemPlus:
                    ImageViewer.ZoomIn();
                    e.Handled = true;
                    break;
                case Key.Subtract:
                case Key.OemMinus:
                    ImageViewer.ZoomOut();
                    e.Handled = true;
                    break;
                case Key.F11:
                    _vm.ToggleFullScreenCommand.Execute(null);
                    e.Handled = true;
                    break;
            }
        }

        private void BtnDownloadUpdate_Click(object sender, RoutedEventArgs e)
        {
            if (_vm.AvailableUpdate != null)
            {
                try
                {
                    var update = _vm.AvailableUpdate;
                    string? downloadUrl = !string.IsNullOrEmpty(update.AssetDownloadUrl)
                        ? update.AssetDownloadUrl
                        : update.HtmlUrl;

                    string? zUpdateExe = FindZUpdateExecutable();

                    if (!string.IsNullOrEmpty(zUpdateExe) && File.Exists(zUpdateExe) && !string.IsNullOrEmpty(downloadUrl) && downloadUrl.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
                    {
                        var currentPid = Environment.ProcessId;
                        var targetDir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\', '/');

                        var startInfo = new System.Diagnostics.ProcessStartInfo
                        {
                            FileName = zUpdateExe,
                            Arguments = $"--app \"ZView\" " +
                                        $"--pid {currentPid} " +
                                        $"--target-dir \"{targetDir}\" " +
                                        $"--url \"{downloadUrl}\" " +
                                        $"--restart \"ZView.exe\" " +
                                        $"--version \"{update.LatestVersion}\"",
                            UseShellExecute = true
                        };

                        System.Diagnostics.Process.Start(startInfo);
                        _vm.IsUpdateDialogOpen = false;
                        Application.Current.Shutdown(0);
                        return;
                    }
                    else if (!string.IsNullOrEmpty(downloadUrl))
                    {
                        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(downloadUrl) { UseShellExecute = true });
                    }
                }
                catch (Exception ex)
                {
                    MessageBox.Show($"Unable to start auto-update: {ex.Message}", "Update", MessageBoxButton.OK, MessageBoxImage.Warning);
                }
            }
            _vm.IsUpdateDialogOpen = false;
        }

        private static string? FindZUpdateExecutable()
        {
            var baseDir = AppDomain.CurrentDomain.BaseDirectory;
            var localPath = Path.Combine(baseDir, "ZUpdate.exe");
            if (File.Exists(localPath)) return localPath;

            var devPaths = new[]
            {
                Path.Combine(baseDir, "..", "..", "..", "..", "ZUpdate", "publish", "zupdate-lite", "ZUpdate.exe"),
                Path.Combine(baseDir, "..", "ZUpdate", "publish", "zupdate-lite", "ZUpdate.exe"),
                Path.Combine(baseDir, "..", "ZUpdate", "ZUpdate.exe"),
                Path.Combine(baseDir, "publish", "zupdate-lite", "ZUpdate.exe")
            };

            foreach (var p in devPaths)
            {
                try
                {
                    var full = Path.GetFullPath(p);
                    if (File.Exists(full)) return full;
                }
                catch { }
            }

            return null;
        }

        #endregion

        #region Toolbar Quick Handlers

        private void BtnFitToWindow_Click(object sender, RoutedEventArgs e) => ImageViewer.FitToWindow();
        private void BtnActualSize_Click(object sender, RoutedEventArgs e) => ImageViewer.ActualSize();
        private void BtnZoomIn_Click(object sender, RoutedEventArgs e) => ImageViewer.ZoomIn();
        private void BtnZoomOut_Click(object sender, RoutedEventArgs e) => ImageViewer.ZoomOut();
        private void BtnRotateCW_Click(object sender, RoutedEventArgs e) => ImageViewer.RotateClockwise();
        private void BtnRotateCCW_Click(object sender, RoutedEventArgs e) => ImageViewer.RotateCounterClockwise();
        private void BtnFlipH_Click(object sender, RoutedEventArgs e) => ImageViewer.ToggleFlipHorizontal();
        private void BtnFlipV_Click(object sender, RoutedEventArgs e) => ImageViewer.ToggleFlipVertical();

        private void FilmstripList_SelectionChanged(object sender, SelectionChangedEventArgs e)
        {
            if (FilmstripList.SelectedItem is ImageFileItem item && item != _vm.CurrentItem)
            {
                _vm.SelectItemCommand.Execute(item);
            }
        }

        #endregion
    }
}
