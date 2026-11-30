using System;
using System.Collections.Generic;
using ZeroUI.Core.Localization;

namespace ZView.Services
{
    /// <summary>
    /// Centralized localization dictionary registration for ZView Image Workstation.
    /// </summary>
    public static class ZViewLocalization
    {
        private static bool _isInitialized;

        public static void Initialize()
        {
            if (_isInitialized) return;
            _isInitialized = true;

            var viDict = new Dictionary<string, string>(StringComparer.Ordinal)
            {
                ["ZView.Title"] = "ZView — Trạm Quan Sát & Phân Tích Ảnh",
                ["ZView.Brand"] = "ZVIEW",
                ["ZView.NoImage"] = "Chưa nạp ảnh",
                ["ZView.Empty.DragDrop"] = "Kéo thả ảnh hoặc thư mục vào đây để xem ngay",
                ["ZView.Empty.DropReady"] = "Thả tệp hoặc thư mục để mở",
                ["ZView.Empty.SupportedFormats"] = "Hỗ trợ 36+ định dạng: PNG, JPG, WEBP, JXL, AVIF, HEIC, SVG, PSD, EXR, HDR, QOI, TIFF, TGA, DDS, DNG, CR2, CR3, NEF, ARW...",
                ["ZView.Empty.BrowseButton"] = "Chọn ảnh",
                ["ZView.Empty.BrowseFolderButton"] = "Mở thư mục",
                ["ZView.Empty.RecentFiles"] = "MỞ GẦN ĐÂY",
                ["ZView.Empty.ClearRecent"] = "Xóa tất cả",

                ["ZView.Error.Title"] = "Không thể giải mã tệp ảnh",
                ["ZView.Error.Retry"] = "Thử lại",
                ["ZView.Error.OpenOther"] = "Chọn tệp khác",

                ["ZView.Nav.Open"] = "Mở tệp ảnh (Ctrl+O)",
                ["ZView.Nav.OpenBtn"] = "Mở ảnh",
                ["ZView.Nav.OpenFolder"] = "Mở thư mục (Ctrl+Shift+O)",
                ["ZView.Nav.OpenFolderBtn"] = "Thư mục",
                ["ZView.Nav.Prev"] = "Ảnh trước (← / PageUp)",
                ["ZView.Nav.Next"] = "Ảnh sau (→ / PageDown)",
                ["ZView.Nav.Info"] = "Thông số & EXIF (I)",
                ["ZView.Nav.Fit"] = "Vừa khung (F / Ctrl+0)",
                ["ZView.Nav.ActualSize"] = "Tỉ lệ 1:1 (1 / Ctrl+1)",
                ["ZView.Nav.ZoomIn"] = "Phóng to (+)",
                ["ZView.Nav.ZoomOut"] = "Thu nhỏ (-)",
                ["ZView.Nav.RotateLeft"] = "Xoay trái 90° (L)",
                ["ZView.Nav.RotateRight"] = "Xoay phải 90° (R)",
                ["ZView.Nav.FlipH"] = "Lật ngang (H)",
                ["ZView.Nav.FlipV"] = "Lật dọc (V)",
                ["ZView.Nav.Filmstrip"] = "Dải phim (B)",
                ["ZView.Nav.Filter"] = "Tìm kiếm & Lọc (/ / Ctrl+F)",
                ["ZView.Nav.Loupe"] = "Kính lúp nổi (Z)",
                ["ZView.Nav.Print"] = "In ảnh (Ctrl+P)",
                ["ZView.Nav.Copy"] = "Sao chép ảnh (Ctrl+C)",
                ["ZView.Nav.Delete"] = "Chuyển vào Thùng rác (Delete)",
                ["ZView.Nav.Fullscreen"] = "Toàn màn hình (F11)",
                ["ZView.Nav.Theme"] = "Giao diện Sáng / Tối (T)",
                ["ZView.Nav.SkinStudio"] = "Bảng màu Skin Studio",
                ["ZView.Nav.Language"] = "Ngôn ngữ hiển thị",
                ["ZView.Nav.Settings"] = "Cài đặt hiển thị (S)",
                ["ZView.Nav.Help"] = "Phím tắt (? / F1)",

                ["ZView.Filter.Placeholder"] = "Lọc theo tên tệp hoặc phần mở rộng...",
                ["ZView.Filter.Empty"] = "Không tìm thấy ảnh phù hợp bộ lọc",
                ["ZView.Filter.Reset"] = "Xóa bộ lọc",
                ["ZView.Sort.Name"] = "Tên",
                ["ZView.Sort.Date"] = "Ngày",
                ["ZView.Sort.Size"] = "Dung lượng",
                ["ZView.Sort.Ext"] = "Đuôi",
                ["ZView.Sort.DirectionTip"] = "Đảo chiều sắp xếp",

                ["ZView.Settings.Title"] = "CÀI ĐẶT HIỂN THỊ",
                ["ZView.Settings.FilmstripGroup"] = "DẢI PHIM THUMBNAIL",
                ["ZView.Settings.ShowFilmstrip"] = "Hiển thị thanh dải phim (B)",
                ["ZView.Settings.ShowFileName"] = "Hiển thị tên tệp dưới thumbnail",
                ["ZView.Settings.ThumbnailSize"] = "Kích thước thẻ:",
                ["ZView.Settings.HudGroup"] = "LỚP PHỦ TRỰC QUAN (HUD)",
                ["ZView.Settings.MiniMap"] = "Bản đồ radar (MiniMap)",
                ["ZView.Settings.PixelGrid"] = "Lưới điểm ảnh (Pixel Grid)",
                ["ZView.Settings.ThemeGroup"] = "GIAO DIỆN & NGÔN NGỮ",
                ["ZView.Settings.DarkMode"] = "Giao diện tối",
                ["ZView.Settings.LanguageLabel"] = "Ngôn ngữ:",
                ["ZView.Settings.SystemGroup"] = "TÍCH HỢP WINDOWS",
                ["ZView.Settings.ContextMenu"] = "Menu chuột phải Explorer",
                ["ZView.Settings.ContextMenuDesc"] = "Thêm tùy chọn mở nhanh ZView vào menu chuột phải cho 36+ định dạng ảnh và thư mục.",
                ["ZView.Settings.ContextMenuRegister"] = "Đăng ký",
                ["ZView.Settings.ContextMenuUnregister"] = "Hủy đăng ký",
                ["ZView.ContextMenu.FileVerb"] = "Xem bằng ZView",
                ["ZView.ContextMenu.DirVerb"] = "Xem ảnh bằng ZView",
                ["ZView.ContextMenu.RegisteredSuccess"] = "Đã đăng ký menu chuột phải Windows Explorer",
                ["ZView.ContextMenu.UnregisteredSuccess"] = "Đã gỡ menu chuột phải Windows Explorer",

                ["ZView.Drawer.Title"] = "SIÊU DỮ LIỆU & PHÂN TÍCH",
                ["ZView.Drawer.BasicInfo"] = "THÔNG TIN TỆP",
                ["ZView.Drawer.ExifData"] = "THÔNG SỐ MÁY ẢNH (EXIF)",
                ["ZView.Drawer.Camera"] = "Thiết bị:",
                ["ZView.Drawer.Lens"] = "Ống kính:",
                ["ZView.Drawer.DateTaken"] = "Ngày chụp:",
                ["ZView.Drawer.Histogram"] = "BIỂU ĐỒ SẮC ĐỘ (HISTOGRAM)",
                ["ZView.Drawer.Engine"] = "HIỆU NĂNG & BỘ NHỚ ĐỆM",

                ["ZView.Status.Ready"] = "Sẵn sàng",
                ["ZView.Status.Loading"] = "Đang giải mã...",
                ["ZView.Status.Dimensions"] = "KÍCH THƯỚC & MÀU SẮC"
            };

            var enDict = new Dictionary<string, string>(StringComparer.Ordinal)
            {
                ["ZView.Title"] = "ZView — Image Workstation & Telemetry Inspector",
                ["ZView.Brand"] = "ZVIEW",
                ["ZView.NoImage"] = "No Image Loaded",
                ["ZView.Empty.DragDrop"] = "Drag & drop an image or folder here to inspect",
                ["ZView.Empty.DropReady"] = "Drop file or folder to open",
                ["ZView.Empty.SupportedFormats"] = "Supports 36+ formats: PNG, JPG, WEBP, JXL, AVIF, HEIC, SVG, PSD, EXR, HDR, QOI, TIFF, TGA, DDS, DNG, CR2, CR3, NEF, ARW...",
                ["ZView.Empty.BrowseButton"] = "Open Image",
                ["ZView.Empty.BrowseFolderButton"] = "Open Folder",
                ["ZView.Empty.RecentFiles"] = "RECENT ITEMS",
                ["ZView.Empty.ClearRecent"] = "Clear All",

                ["ZView.Error.Title"] = "Failed to decode image",
                ["ZView.Error.Retry"] = "Retry",
                ["ZView.Error.OpenOther"] = "Open Another",

                ["ZView.Nav.Open"] = "Open Image (Ctrl+O)",
                ["ZView.Nav.OpenBtn"] = "Open",
                ["ZView.Nav.OpenFolder"] = "Open Folder (Ctrl+Shift+O)",
                ["ZView.Nav.OpenFolderBtn"] = "Folder",
                ["ZView.Nav.Prev"] = "Previous Image (← / PageUp)",
                ["ZView.Nav.Next"] = "Next Image (→ / PageDown)",
                ["ZView.Nav.Info"] = "Telemetry & EXIF (I)",
                ["ZView.Nav.Fit"] = "Fit Viewport (F / Ctrl+0)",
                ["ZView.Nav.ActualSize"] = "Actual Size 100% (1 / Ctrl+1)",
                ["ZView.Nav.ZoomIn"] = "Zoom In (+)",
                ["ZView.Nav.ZoomOut"] = "Zoom Out (-)",
                ["ZView.Nav.RotateLeft"] = "Rotate 90° Left (L)",
                ["ZView.Nav.RotateRight"] = "Rotate 90° Right (R)",
                ["ZView.Nav.FlipH"] = "Flip Horizontal (H)",
                ["ZView.Nav.FlipV"] = "Flip Vertical (V)",
                ["ZView.Nav.Filmstrip"] = "Toggle Filmstrip (B)",
                ["ZView.Nav.Filter"] = "Search & Filter (/ / Ctrl+F)",
                ["ZView.Nav.Loupe"] = "Floating Loupe (Z)",
                ["ZView.Nav.Print"] = "Print Image (Ctrl+P)",
                ["ZView.Nav.Copy"] = "Copy Image (Ctrl+C)",
                ["ZView.Nav.Delete"] = "Move to Recycle Bin (Delete)",
                ["ZView.Nav.Fullscreen"] = "Fullscreen (F11)",
                ["ZView.Nav.Theme"] = "Toggle Theme (T)",
                ["ZView.Nav.SkinStudio"] = "Skin Studio Palette",
                ["ZView.Nav.Language"] = "Display Language",
                ["ZView.Nav.Settings"] = "Display Settings (S)",
                ["ZView.Nav.Help"] = "Shortcuts (? / F1)",

                ["ZView.Filter.Placeholder"] = "Filter by filename or extension...",
                ["ZView.Filter.Empty"] = "No images match the active filter",
                ["ZView.Filter.Reset"] = "Clear Filter",
                ["ZView.Sort.Name"] = "Name",
                ["ZView.Sort.Date"] = "Date",
                ["ZView.Sort.Size"] = "Size",
                ["ZView.Sort.Ext"] = "Type",
                ["ZView.Sort.DirectionTip"] = "Reverse sort direction",

                ["ZView.Settings.Title"] = "DISPLAY SETTINGS",
                ["ZView.Settings.FilmstripGroup"] = "BOTTOM FILMSTRIP",
                ["ZView.Settings.ShowFilmstrip"] = "Show Filmstrip Bar (B)",
                ["ZView.Settings.ShowFileName"] = "Show filenames under thumbnails",
                ["ZView.Settings.ThumbnailSize"] = "Thumbnail Size:",
                ["ZView.Settings.HudGroup"] = "VIEWPORT OVERLAYS (HUD)",
                ["ZView.Settings.MiniMap"] = "MiniMap Navigator",
                ["ZView.Settings.PixelGrid"] = "Forensic Pixel Grid",
                ["ZView.Settings.ThemeGroup"] = "APPEARANCE & LANGUAGE",
                ["ZView.Settings.DarkMode"] = "Dark Theme",
                ["ZView.Settings.LanguageLabel"] = "Language:",
                ["ZView.Settings.SystemGroup"] = "WINDOWS INTEGRATION",
                ["ZView.Settings.ContextMenu"] = "Explorer Context Menu",
                ["ZView.Settings.ContextMenuDesc"] = "Add ZView quick-open entry to Windows Explorer right-click menu for 36+ formats and folders.",
                ["ZView.Settings.ContextMenuRegister"] = "Register",
                ["ZView.Settings.ContextMenuUnregister"] = "Unregister",
                ["ZView.ContextMenu.FileVerb"] = "Open with ZView",
                ["ZView.ContextMenu.DirVerb"] = "Open folder in ZView",
                ["ZView.ContextMenu.RegisteredSuccess"] = "Registered Windows Explorer context menu",
                ["ZView.ContextMenu.UnregisteredSuccess"] = "Removed Windows Explorer context menu",

                ["ZView.Drawer.Title"] = "METADATA & TELEMETRY",
                ["ZView.Drawer.BasicInfo"] = "FILE DETAILS",
                ["ZView.Drawer.ExifData"] = "CAMERA TELEMETRY (EXIF)",
                ["ZView.Drawer.Camera"] = "Camera:",
                ["ZView.Drawer.Lens"] = "Lens:",
                ["ZView.Drawer.DateTaken"] = "Date Taken:",
                ["ZView.Drawer.Histogram"] = "HISTOGRAM SCOPE",
                ["ZView.Drawer.Engine"] = "ENGINE & CACHE",

                ["ZView.Status.Ready"] = "Ready",
                ["ZView.Status.Loading"] = "Decoding...",
                ["ZView.Status.Dimensions"] = "DIMENSIONS & FORMAT"
            };

            LocalizationManager.RegisterTable("vi-VN", viDict);
            LocalizationManager.RegisterTable("vi", viDict);
            LocalizationManager.RegisterTable("en-US", enDict);
            LocalizationManager.RegisterTable("en", enDict);

            try
            {
                string appDir = AppDomain.CurrentDomain.BaseDirectory;
                string langDir = System.IO.Path.Combine(appDir, "Languages");
                if (System.IO.Directory.Exists(langDir))
                {
                    LocalizationManager.LoadFromDirectory(langDir, "*.json");
                }
            }
            catch { }
        }
    }
}
