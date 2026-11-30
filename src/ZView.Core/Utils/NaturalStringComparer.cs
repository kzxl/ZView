using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using ZView.Core.Services;

namespace ZView.Core.Utils
{
    /// <summary>
    /// Cross-platform natural order comparer (e.g., photo1.jpg, photo2.jpg, photo10.jpg).
    /// Uses Rust native engine (`zv_natural_compare`) across Windows/Linux/macOS,
    /// falling back to Win32 StrCmpLogicalW on Windows.
    /// </summary>
    public sealed class NaturalStringComparer : IComparer<string>
    {
        public static NaturalStringComparer Default { get; } = new NaturalStringComparer();

        [DllImport("shlwapi.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
        private static extern int StrCmpLogicalW(string psz1, string psz2);

        public int Compare(string? x, string? y)
        {
            if (ReferenceEquals(x, y)) return 0;
            if (x == null) return -1;
            if (y == null) return 1;

            if (NativeEngineBridge.TryNaturalCompare(x, y, out int nativeResult))
            {
                return nativeResult;
            }

            try
            {
                if (RuntimeInformation.IsOSPlatform(OSPlatform.Windows))
                {
                    return StrCmpLogicalW(x, y);
                }
            }
            catch
            {
                // Fallback to ordinal ignore case
            }

            return string.Compare(x, y, StringComparison.OrdinalIgnoreCase);
        }
    }
}
