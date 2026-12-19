//! Display DPI helpers shared by the WinRust programs that draw their own windows.

/// Makes the calling process per-monitor DPI aware (V2): Windows then sends `WM_DPICHANGED` when the display scale
/// changes and does not bitmap-stretch the windows. Call it before any window is created.
pub fn per_monitor_aware_v2() -> bool {
    unsafe { windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0 }
}
