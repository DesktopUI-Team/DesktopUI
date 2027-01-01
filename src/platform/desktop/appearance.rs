//! Window chrome the way real docks do it: tool-window + no-activate + topmost, DWM blur-behind on the panel
//! region only, and a window region so transparent areas don't eat desktop clicks.
use crate::geometry::HitRegion;
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

/// Stop Windows painting a classic title bar over the borderless root window
/// when another surface (for example Win+Shift+S) takes focus. The window region
/// turns off DWM frame rendering, so the default handler would draw it with GDI.
unsafe extern "system" fn frame_guard(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // Undocumented themed-caption paint messages (WM_NCUAHDRAW*).
    const NCUAHDRAWCAPTION: u32 = 0x00AE;
    const NCUAHDRAWFRAME: u32 = 0x00AF;
    match m {
        WM_NCPAINT | NCUAHDRAWCAPTION | NCUAHDRAWFRAME => LRESULT(0),
        // Still forward, so winit tracks focus; -1 means "do not repaint".
        WM_NCACTIVATE => DefSubclassProc(h, m, w, LPARAM(-1)),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(h, Some(frame_guard), id);
            DefSubclassProc(h, m, w, l)
        }
        _ => DefSubclassProc(h, m, w, l),
    }
}

pub fn style_window(hwnd: HWND) {
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(frame_guard), 0x4446, 0);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize,
        );
    }
}

/// Use a black color key for the TopBar only. Its artwork is non-black.
/// Keep the existing no-activate style and roll back on failure.
pub fn enable_topbar_alpha(hwnd: HWND) -> bool {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
        if SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_COLORKEY).is_ok() {
            true
        } else {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
            false
        }
    }
}

/// Constant opacity for the compact notch renderer, combined with its
/// existing black color key. Only a verified current-process window can
/// be changed. The shaped native region remains the input boundary.
pub(crate) fn ensure_notch_opacity(hwnd: HWND, alpha: u8) -> bool {
    // SAFETY: borrowed HWND verified against our process, and initialized
    // storage for Win32's output parameters. No foreign window is modified.
    unsafe {
        let mut owner = 0;
        if GetWindowThreadProcessId(hwnd, Some(&mut owner)) == 0 || owner != std::process::id() {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flags = LWA_COLORKEY | LWA_ALPHA;
        if ex & WS_EX_LAYERED.0 as isize != 0 {
            let (mut key, mut current, mut actual) =
                (COLORREF(0), 0u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            if GetLayeredWindowAttributes(
                hwnd,
                Some(&mut key),
                Some(&mut current),
                Some(&mut actual),
            )
            .is_ok()
                && key == COLORREF(0)
                && current == alpha
                && actual.contains(flags)
            {
                return true;
            }
        } else {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
        }
        if SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, flags).is_ok() {
            true
        } else {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
            // Preserve the old, opaque color-key path when the compositor
            // rejects constant alpha; leave the real input region intact.
            let _ = enable_topbar_alpha(hwnd);
            false
        }
    }
}

/// Verify that the compositor still has the key after a viewport update.
pub fn topbar_color_key_active(hwnd: HWND) -> bool {
    unsafe {
        if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize == 0 {
            return false;
        }
        let mut key = COLORREF(0);
        let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
        GetLayeredWindowAttributes(hwnd, Some(&mut key), None, Some(&mut flags)).is_ok()
            && key == COLORREF(0)
            && flags.contains(LWA_COLORKEY)
    }
}

pub fn show_topbar_without_activation(hwnd: HWND) {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

/// Position a TopBar popup before revealing its first complete frame.
pub fn prepare_topbar_popup(hwnd: HWND, desired: RECT, ready: bool) -> bool {
    place_if_changed(hwnd, desired);
    let mut actual = RECT::default();
    // The HWND is a borrowed current-process viewport validated by the caller.
    let placed = unsafe { GetWindowRect(hwnd, &mut actual) }.is_ok() && actual == desired;
    if ready && placed {
        ensure_topmost(hwnd);
        show_topbar_without_activation(hwnd);
        true
    } else {
        hide_topbar_popup(hwnd);
        false
    }
}

/// Hide a known DesktopUI popup immediately while eframe retires its viewport.
pub fn hide_topbar_popup(hwnd: HWND) {
    // The caller resolved the current-process HWND by its exact popup title.
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn refresh_topbar(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

pub fn place(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) -> bool {
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE).is_ok() }
}

pub fn cursor_position() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt) }.ok().map(|_| (pt.x, pt.y))
}

pub fn ensure_topmost(hwnd: HWND) {
    if unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } & WS_EX_TOPMOST.0 as isize == 0 {
        keep_topmost(hwnd);
    }
}

pub fn lower_launcher(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn keep_topmost(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
/// A read-only, bounded occlusion check for a foreground app that changes
/// its topmost state without switching focus. Do not raise against unrelated
/// windows (for example shell menus or another program's popup).
pub fn foreground_covers_notch(own: HWND, foreground: isize, x: i32, y: i32) -> bool {
    let foreground = HWND(foreground as *mut std::ffi::c_void);
    unsafe {
        let hit = WindowFromPoint(POINT { x, y });
        foreground != own
            && !hit.0.is_null()
            && hit != own
            && (hit == foreground || GetAncestor(hit, GA_ROOT) == foreground)
    }
}

pub fn set_interactive(hwnd: HWND, active: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style = if active {
            ex & !(WS_EX_NOACTIVATE.0 as isize)
        } else {
            ex | WS_EX_NOACTIVATE.0 as isize
        };
        if style != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        if active {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn set_hit_regions(hwnd: HWND, rects: &[HitRegion]) -> bool {
    apply_hit_regions(hwnd, rects, true)
}

pub fn set_topbar_hit_regions(hwnd: HWND, rects: &[HitRegion]) -> bool {
    apply_hit_regions(hwnd, rects, false)
}

fn apply_hit_regions(hwnd: HWND, rects: &[HitRegion], redraw: bool) -> bool {
    unsafe {
        let out = CreateRectRgn(0, 0, 0, 0);
        if out.0.is_null() {
            return false;
        }
        for region in rects {
            let (l, t, r, b) = region.bounds;
            if !region.is_positive() {
                continue;
            }
            let diameter = region.diameter.clamp(0, (r - l).min(b - t));
            let part = if diameter > 0 {
                CreateRoundRectRgn(l, t, r, b, diameter, diameter)
            } else {
                CreateRectRgn(l, t, r, b)
            };
            if part.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(out.0));
                return false;
            }
            let ok = CombineRgn(out, out, part, RGN_OR).0 != 0;
            let _ = DeleteObject(HGDIOBJ(part.0));
            if !ok {
                let _ = DeleteObject(HGDIOBJ(out.0));
                return false;
            }
        }
        if SetWindowRgn(hwnd, out, redraw) == 0 {
            let _ = DeleteObject(HGDIOBJ(out.0));
            false
        } else {
            true
        }
    }
}

/// Shell surfaces are not real return-to-app targets. In particular, restoring
/// the native Start host on the second Win tap can bring Windows Start back
/// even though the keyboard hook consumed both taps.
unsafe fn native_start_surface(hwnd: HWND) -> bool {
    let root = GetAncestor(hwnd, GA_ROOT);
    let root = if root.0.is_null() { hwnd } else { root };
    let mut class = [0u16; 128];
    let n = GetClassNameW(root, &mut class);
    if n > 0
        && matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Start"
        )
    {
        return true;
    }

    let mut pid = 0;
    GetWindowThreadProcessId(root, Some(&mut pid));
    if pid == 0 {
        return false;
    }
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    let result = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(path.as_mut_ptr()),
        &mut len,
    );
    let _ = CloseHandle(process);
    if result.is_err() || len == 0 || len as usize > path.len() {
        return false;
    }
    let path = String::from_utf16_lossy(&path[..len as usize]);
    let executable = path.rsplit(['\\', '/']).next().unwrap_or_default();
    matches!(
        executable.to_ascii_lowercase().as_str(),
        "startmenuexperiencehost.exe" | "searchhost.exe" | "searchapp.exe"
    )
}

/// Remember the app which had focus before a global launcher tap, without
/// saving native Start or taskbar windows as a return target.
pub fn foreground_window() -> Option<isize> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() || unsafe { native_start_surface(hwnd) } {
        None
    } else {
        Some(hwnd.0 as isize)
    }
}

/// Only restore focus if the dock still owns it; never steal focus from
/// an app the user has subsequently clicked or reopen a native Start surface.
pub fn restore_foreground(dock: HWND, previous: isize) {
    unsafe {
        let target = HWND(previous as *mut std::ffi::c_void);
        if target != dock
            && GetForegroundWindow() == dock
            && IsWindow(target).as_bool()
            && !native_start_surface(target)
        {
            let _ = SetForegroundWindow(target);
        }
    }
}

/// True only for the Explorer desktop itself or the explicitly authorized
/// DesktopUI TopBar flyout. Do not treat arbitrary Explorer windows (including
/// File Explorer) or other DesktopUI windows as the desktop.
pub fn desktop_or_topbar_panel_foreground(panel_title: Option<&str>) -> bool {
    // All HWNDs are borrowed from the OS, never dereferenced or retained here.
    // No focus, shell, or taskbar state is changed by this read-only check.
    unsafe {
        let foreground = GetForegroundWindow();
        // Show Desktop and minimizing the last window can temporarily leave
        // no foreground window. Do not require a click on Explorer.
        if foreground.0.is_null() || IsIconic(foreground).as_bool() {
            return true;
        }
        if panel_title.and_then(owned_viewport) == Some(foreground) {
            return true;
        }
        // Clicking a status button can temporarily activate its own viewport.
        // Treat that viewport as desktop UI, not as an external application.
        let mut pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut pid));
        if pid == std::process::id() {
            let mut title = [0u16; 256];
            let len = GetWindowTextW(foreground, &mut title).max(0) as usize;
            if String::from_utf16_lossy(&title[..len]).starts_with("DesktopUI TopBar ") {
                return true;
            }
        }
        let shell = GetShellWindow();
        if shell.0.is_null() {
            return false;
        }
        if foreground == shell {
            return true;
        }
        // Explorer can use WorkerW to host another desktop surface. Require
        // the Shell desktop's process as well as its desktop window class.
        let root = GetAncestor(foreground, GA_ROOT);
        let foreground = if root.0.is_null() { foreground } else { root };
        if foreground == shell {
            return true;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(foreground, &mut class);
        if len <= 0
            || !matches!(
                String::from_utf16_lossy(&class[..len as usize]).as_str(),
                "Progman" | "WorkerW"
            )
        {
            return false;
        }
        let mut shell_pid = 0;
        let mut foreground_pid = 0;
        GetWindowThreadProcessId(shell, Some(&mut shell_pid));
        GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        shell_pid != 0 && shell_pid == foreground_pid
    }
}

/// Read only the foreground application's visible bounds. Never resize or
/// relocate another process's windows, and ignore the desktop and shell bars.
/// Sample the foreground once. The third value identifies a genuinely
/// borderless window (including one that Windows reports as maximized).
/// Other dock policies continue to use the original bounds/zoomed pair.
pub fn foreground_bounds(own: HWND) -> Option<(RECT, bool, bool)> {
    let hwnd = unsafe { GetForegroundWindow() };
    let (bounds, zoomed) = window_bounds(hwnd, own)?;
    // SAFETY: hwnd is a borrowed OS window validated by window_bounds.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    let borderless =
        style != 0 && style & WS_CAPTION.0 as isize == 0 && style & WS_THICKFRAME.0 as isize == 0;
    Some((bounds, zoomed, borderless))
}

pub fn window_bounds(h: HWND, own: HWND) -> Option<(RECT, bool)> {
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    unsafe {
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4).is_ok()
            && cloaked != 0
        {
            return None;
        }
        if h.0.is_null()
            || h == own
            || !IsWindowVisible(h).as_bool()
            || IsIconic(h).as_bool()
            || native_start_surface(h)
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(h, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "MultitaskingViewFrame"
                | "TaskSwitcherWnd"
                | "XamlExplorerHostIslandWindow"
        ) {
            return None;
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(h, &mut r).ok()?;
        }
        (r.right > r.left && r.bottom > r.top).then(|| (r, IsZoomed(h).as_bool()))
    }
}

// A narrow, separate non-activating native surface for Control Center only.
// DWM system backdrop (Desktop Acrylic) is documented on Win11 22H2+.
// Keeping it separate avoids applying DWM frame changes to the transparent
// eframe renderer or the shell. Older builds and failed HRESULTs use tint.
#[derive(Default)]
pub struct AcrylicBackdrop {
    hwnd: Option<HWND>,
    active: bool,
    unsupported: bool,
    last: Option<(i32, i32, i32, i32, i32, bool)>,
    configured_light: Option<bool>,
    configured_region: Option<Vec<HitRegion>>,
    retry_after: Option<std::time::Instant>,
}

unsafe extern "system" fn acrylic_wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, w, l),
    }
}

impl AcrylicBackdrop {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn support_status(&self) -> Option<bool> {
        if self.unsupported {
            Some(false)
        } else if self.hwnd.is_some() {
            Some(true)
        } else {
            None
        }
    }

    fn create() -> Option<HWND> {
        use windows::{
            core::w,
            Win32::{
                Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW, UI::Controls::MARGINS,
            },
        };
        static CLASS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        unsafe {
            if !DwmIsCompositionEnabled().ok()?.as_bool() {
                return None;
            }
            let module = GetModuleHandleW(None).ok()?;
            let instance = HINSTANCE(module.0);
            let class = w!("DesktopUI.ControlCenterAcrylic");
            if !*CLASS.get_or_init(|| {
                let wc = WNDCLASSW {
                    hInstance: instance,
                    lpszClassName: class,
                    lpfnWndProc: Some(acrylic_wndproc),
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    ..Default::default()
                };
                RegisterClassW(&wc) != 0
            }) {
                return None;
            }

            // No owner: an owned window would always be above the dock.
            // Begin hidden and disabled; never subscribe to input.
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST,
                class,
                w!("DesktopUI Control Center backdrop"),
                WS_POPUP | WS_DISABLED,
                0,
                0,
                1,
                1,
                None,
                None,
                instance,
                None,
            )
            .ok()?;
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let kind = DWMSBT_TRANSIENTWINDOW;
            let accepted = DwmSetWindowAttribute(
                h,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&kind as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            )
            .is_ok()
                && DwmExtendFrameIntoClientArea(h, &margins).is_ok();
            if !accepted {
                let _ = DestroyWindow(h);
                return None;
            }
            Some(h)
        }
    }

    /// Show behind the existing native renderer, restricted to exactly the
    /// popup bounds and matching the visual corner radius.
    pub fn show(
        &mut self,
        dock: HWND,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        diameter: i32,
        light: bool,
    ) -> bool {
        let region = HitRegion {
            bounds: (0, 0, w, h),
            diameter: diameter.clamp(0, w.min(h).max(0)),
        };
        self.show_region(dock, x, y, w, h, diameter, &[region], light)
    }

    /// Match the Activity Hub's cutout exactly. Only used after the reveal
    /// settles; no backdrop is repositioned on animation frames.
    pub fn show_shaped(
        &mut self,
        dock: HWND,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        regions: &[HitRegion],
        light: bool,
    ) -> bool {
        self.show_region(dock, x, y, w, h, 0, regions, light)
    }

    fn show_region(
        &mut self,
        dock: HWND,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        diameter: i32,
        regions: &[HitRegion],
        light: bool,
    ) -> bool {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
        if self.unsupported || w < 1 || h < 1 || regions.is_empty() {
            self.hide();
            return false;
        }
        if self
            .retry_after
            .is_some_and(|at| std::time::Instant::now() < at)
        {
            return false;
        }
        if self.hwnd.is_none() {
            self.hwnd = Self::create();
            if self.hwnd.is_none() {
                self.unsupported = true;
                return false;
            }
        }
        let Some(backdrop) = self.hwnd else {
            return false;
        };
        let signature = (x, y, w, h, diameter, light);
        // Never compete for z-order with another window. If the small surface
        // is not immediately behind our renderer, fall back to tint.
        if self.active
            && self.last == Some(signature)
            && self.configured_region.as_deref() == Some(regions)
        {
            if unsafe { GetWindow(dock, GW_HWNDNEXT) }.ok() == Some(backdrop) {
                return true;
            }
            self.hide();
            self.retry_after =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(500));
            return false;
        }
        // Hide before changing region/position so no old strip remains.
        self.hide();
        if self.configured_light != Some(light) {
            let dark = BOOL::from(!light);
            let accepted = unsafe {
                DwmSetWindowAttribute(
                    backdrop,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&dark as *const BOOL).cast(),
                    std::mem::size_of::<BOOL>() as u32,
                )
                .is_ok()
            };
            if accepted {
                self.configured_light = Some(light);
            } else {
                self.configured_light = None;
            }
        }
        if self.configured_region.as_deref() != Some(regions) {
            self.configured_region = set_hit_regions(backdrop, regions).then(|| regions.to_vec());
        }
        if self.configured_light != Some(light)
            || self.configured_region.as_deref() != Some(regions)
            || unsafe { SetWindowPos(backdrop, dock, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
                .is_err()
            || unsafe { GetWindow(dock, GW_HWNDNEXT) }.ok() != Some(backdrop)
        {
            self.hide();
            self.retry_after = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            return false;
        }
        self.retry_after = None;
        self.active = true;
        self.last = Some(signature);
        true
    }

    pub fn hide(&mut self) {
        if let Some(h) = self.hwnd {
            // Hide also on error paths even if the active flag was never set.
            if self.active || unsafe { IsWindowVisible(h).as_bool() } {
                unsafe {
                    let _ = ShowWindow(h, SW_HIDE);
                }
            }
        }
        self.active = false;
        self.last = None;
    }
}

impl Drop for AcrylicBackdrop {
    fn drop(&mut self) {
        self.hide();
        if let Some(h) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
}

/// Locate only a viewport belonging to this process. Titles are private to
/// DesktopUI; never move a similarly titled window belonging to another app.
pub fn owned_viewport(title: &str) -> Option<HWND> {
    use windows::core::PCWSTR;
    let title = crate::platform::wide(title);
    unsafe {
        let hwnd = FindWindowW(None, PCWSTR(title.as_ptr())).ok()?;
        let mut pid = 0;
        if hwnd.0.is_null()
            || GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0
            || pid != std::process::id()
        {
            return None;
        }
        Some(hwnd)
    }
}

pub fn place_if_changed(hwnd: HWND, desired: RECT) {
    // Cache successful geometry for a short interval, then verify against
    // Windows again to recover from external movement or an HWND reuse.
    thread_local! {
        static GEOMETRY: std::cell::RefCell<std::collections::HashMap<isize, (RECT, std::time::Instant)>> = Default::default();
    }
    let key = hwnd.0 as isize;
    if GEOMETRY.with(|cache| {
        cache.borrow().get(&key).is_some_and(|(rect, at)| {
            *rect == desired && at.elapsed() < std::time::Duration::from_millis(250)
        })
    }) {
        return;
    }
    let mut current = RECT::default();
    let same = unsafe { GetWindowRect(hwnd, &mut current) }.is_ok() && current == desired;
    if same
        || place(
            hwnd,
            desired.left,
            desired.top,
            desired.right - desired.left,
            desired.bottom - desired.top,
        )
    {
        GEOMETRY.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(key, (desired, std::time::Instant::now()));
        });
    } else {
        GEOMETRY.with(|cache| {
            cache.borrow_mut().remove(&key);
        });
    }
}
/// Bounded DWM relationships to one actual application window. The compositor
/// owns the source pixels; we only vary the documented source/destination
/// rectangles. No desktop capture, texture readback or synthetic silhouette.
struct MotionThumbnail {
    handles: Vec<isize>,
    identity: crate::types::WindowIdentity,
    size: SIZE,
}
impl MotionThumbnail {
    fn source_valid(identity: crate::types::WindowIdentity) -> bool {
        let source = HWND(identity.0 as *mut std::ffi::c_void);
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(source, Some(&mut pid));
            if thread == 0
                || pid == std::process::id()
                || pid != identity.1
                || thread != identity.2
                || !IsWindow(source).as_bool()
                || !IsWindowVisible(source).as_bool()
            {
                return false;
            }
            // Never display a cloaked window (e.g. from a different
            // virtual desktop). Fail closed if the state is not known.
            use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(source, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4)
                .is_ok()
                && cloaked == 0
        }
    }

    fn new(
        destination: HWND,
        identity: crate::types::WindowIdentity,
        window: [i32; 4],
        icon: [i32; 4],
        edge: crate::settings::DockEdge,
        budget: usize,
    ) -> Option<Self> {
        use windows::Win32::Graphics::Dwm::*;
        if !Self::source_valid(identity) {
            return None;
        }
        unsafe {
            if !DwmIsCompositionEnabled().ok()?.as_bool() {
                return None;
            }
            let source = HWND(identity.0 as *mut std::ffi::c_void);
            let first = DwmRegisterThumbnail(destination, source).ok()?;
            let mut thumb = Self {
                handles: vec![first],
                identity,
                size: SIZE::default(),
            };
            thumb.size = DwmQueryThumbnailSourceSize(first).ok()?;
            if thumb.size.cx <= 0 || thumb.size.cy <= 0 {
                return None;
            }
            let count = crate::dock_features::genie_band_count(
                window,
                icon,
                [thumb.size.cx, thumb.size.cy],
                edge,
                budget,
            );
            for _ in 1..count {
                match DwmRegisterThumbnail(destination, source) {
                    Ok(handle) if !thumb.handles.contains(&handle) => thumb.handles.push(handle),
                    Ok(_) | Err(_) => {
                        // Some compositor configurations may reject multiple
                        // relationships. Retain one real preview, not a dummy.
                        thumb.single();
                        break;
                    }
                }
            }
            Some(thumb)
        }
    }

    fn single(&mut self) {
        for handle in self.handles.drain(1..) {
            unsafe {
                let _ = windows::Win32::Graphics::Dwm::DwmUnregisterThumbnail(handle);
            }
        }
    }

    fn update(
        &self,
        edge: crate::settings::DockEdge,
        frame: &crate::dock_features::GenieFrame,
        canvas: [i32; 4],
        previous: Option<(&crate::dock_features::GenieFrame, [i32; 4])>,
    ) -> bool {
        use windows::Win32::Graphics::Dwm::*;
        if frame.count != self.handles.len() {
            return false;
        }
        let initial = !previous.is_some_and(|(old, _)| old.count == frame.count);
        for (i, &handle) in self.handles.iter().enumerate() {
            let [left, top, right, bottom] = frame.band_in(i, canvas);
            let same = previous.is_some_and(|(old, old_canvas)| {
                old.count == frame.count && old.band_in(i, old_canvas) == [left, top, right, bottom]
            });
            if same {
                continue;
            }
            let rc_source = if initial {
                let [sl, st, sr, sb] = crate::dock_features::genie_source_band(
                    [self.size.cx, self.size.cy],
                    edge,
                    i,
                    frame.count,
                );
                RECT {
                    left: sl,
                    top: st,
                    right: sr,
                    bottom: sb,
                }
            } else {
                RECT::default()
            };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: if initial {
                    DWM_TNP_RECTDESTINATION
                        | DWM_TNP_RECTSOURCE
                        | DWM_TNP_VISIBLE
                        | DWM_TNP_OPACITY
                        | DWM_TNP_SOURCECLIENTAREAONLY
                } else {
                    DWM_TNP_RECTDESTINATION
                },
                rcDestination: RECT {
                    left,
                    top,
                    right,
                    bottom,
                },
                rcSource: rc_source,
                opacity: 255,
                fVisible: BOOL(1),
                fSourceClientAreaOnly: BOOL(0),
                ..Default::default()
            };
            if unsafe { DwmUpdateThumbnailProperties(handle, &props) }.is_err() {
                return false;
            }
        }
        true
    }
}
impl Drop for MotionThumbnail {
    fn drop(&mut self) {
        for handle in self.handles.drain(..) {
            unsafe {
                let _ = windows::Win32::Graphics::Dwm::DwmUnregisterThumbnail(handle);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct MotionFlight {
    window: [i32; 4],
    icon: [i32; 4],
    edge: crate::settings::DockEdge,
    style: crate::settings::WindowMotionStyle,
    path: crate::dock_features::GeniePath,
    started: std::time::Instant,
    duration: f32,
    from: f32,
    to: f32,
}

#[derive(Default)]
pub struct WindowMotion {
    hwnd: Option<HWND>,
    thumbnail: Option<MotionThumbnail>,
    flight: Option<MotionFlight>,
    last_frame: Option<crate::dock_features::GenieFrame>,
    last_progress: Option<f32>,
    canvas: Option<[i32; 4]>,
    last_canvas: Option<[i32; 4]>,
    next_tick: Option<std::time::Instant>,
    slow_frames: u8,
    shaped: bool,
}

impl WindowMotion {
    fn create() -> Option<HWND> {
        use windows::{core::w, Win32::System::LibraryLoader::GetModuleHandleW};
        static CLASS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        // DWM thumbnails need an ordinary composed top-level destination.
        // The disabled tool window does not take focus; its existing
        // HTTRANSPARENT handler also requests transparent hit testing.
        unsafe {
            let module = GetModuleHandleW(None).ok()?;
            let instance = HINSTANCE(module.0);
            let class = w!("DesktopUI.WindowMotion");
            if !*CLASS.get_or_init(|| {
                RegisterClassW(&WNDCLASSW {
                    hInstance: instance,
                    lpfnWndProc: Some(acrylic_wndproc),
                    lpszClassName: class,
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    ..Default::default()
                }) != 0
            }) {
                return None;
            }
            CreateWindowExW(
                WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class,
                w!("DesktopUI Window Motion"),
                WS_POPUP | WS_DISABLED,
                0,
                0,
                1,
                1,
                None,
                None,
                instance,
                None,
            )
            .ok()
        }
    }

    pub fn begin(
        &mut self,
        identity: crate::types::WindowIdentity,
        source: RECT,
        target: RECT,
        seconds: f32,
        restoring: bool,
        edge: crate::settings::DockEdge,
        band_budget: usize,
        style: crate::settings::WindowMotionStyle,
        observed_at: std::time::Instant,
    ) -> bool {
        let arr = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let (window, icon) = if restoring {
            (arr(target), arr(source))
        } else {
            (arr(source), arr(target))
        };
        if [window, icon].iter().any(|r| r[2] <= r[0] || r[3] <= r[1]) {
            self.hide();
            return false;
        }
        let to = if restoring { 0.0 } else { 1.0 };
        // Reverse the last *rendered* deformation, not a newly synthesized
        // rectangle. When the actual destination changed, start a new path.
        if let Some(old) = self.flight.filter(|f| {
            f.to != to
                && f.edge == edge
                && f.style == style
                && (if restoring {
                    f.window == window
                } else {
                    f.icon == icon
                })
                && self.thumbnail.as_ref().is_some_and(|thumb| {
                    thumb.identity == identity && thumb.handles.len() <= band_budget
                })
        }) {
            let from = self.last_progress.unwrap_or(old.from);
            self.flight = Some(MotionFlight {
                from,
                to,
                started: std::time::Instant::now(),
                duration: (seconds * (to - from).abs().sqrt()).clamp(0.12, 0.52),
                ..old
            });
            self.next_tick = None;
            return self.tick(std::time::Duration::ZERO);
        }
        self.hide();
        if self.hwnd.is_none() {
            self.hwnd = Self::create();
        }
        let Some(h) = self.hwnd else { return false };
        self.thumbnail = MotionThumbnail::new(h, identity, window, icon, edge, band_budget);
        let Some(thumb) = self.thumbnail.as_ref() else {
            return false;
        };
        if thumb.handles.len() > 1 {
            self.canvas =
                crate::dock_features::genie_canvas(window, icon, [thumb.size.cx, thumb.size.cy]);
        }
        let duration = seconds.clamp(0.20, 0.52);
        let started = crate::dock_features::genie_start_time(
            std::time::Instant::now(),
            observed_at,
            std::time::Duration::from_secs_f32(duration),
        );
        self.flight = Some(MotionFlight {
            window,
            icon,
            edge,
            style,
            path: crate::dock_features::GeniePath::new(
                window,
                icon,
                [thumb.size.cx, thumb.size.cy],
                edge,
                thumb.handles.len(),
            ),
            started,
            duration,
            from: 1.0 - to,
            to,
        });
        self.tick(std::time::Duration::ZERO)
    }

    fn clear_shape(&mut self) -> bool {
        if !self.shaped {
            return true;
        }
        let Some(hwnd) = self.hwnd else {
            self.shaped = false;
            return true;
        };
        // Windows owns the existing region. Removing it frees that region.
        if unsafe { SetWindowRgn(hwnd, HRGN::default(), false) } == 0 {
            return false;
        }
        self.shaped = false;
        true
    }

    fn update_shape(
        &mut self,
        frame: &crate::dock_features::GenieFrame,
        canvas: [i32; 4],
        edge: crate::settings::DockEdge,
    ) -> bool {
        if frame.count == 1 {
            return self.clear_shape();
        }
        let Some(hwnd) = self.hwnd else { return false };
        if self.shaped
            && self
                .last_frame
                .as_ref()
                .zip(self.last_canvas)
                .is_some_and(|(old, old_canvas)| {
                    old.count == frame.count
                        && (0..frame.count)
                            .all(|i| old.band_in(i, old_canvas) == frame.band_in(i, canvas))
                })
        {
            return true;
        }
        // A single exact orthogonal polygon is cheaper than repeatedly
        // creating and combining one GDI region for every thumbnail strip.
        let (outline, n) = crate::dock_features::genie_outline(frame, canvas, edge);
        let mut points = [POINT::default(); crate::dock_features::GENIE_OUTLINE_MAX];
        for (point, xy) in points[..n].iter_mut().zip(&outline[..n]) {
            *point = POINT { x: xy[0], y: xy[1] };
        }
        let mut applied = false;
        if n >= 4 {
            // SetWindowRgn owns the handle after success. Otherwise delete it.
            unsafe {
                let region = CreatePolygonRgn(&points[..n], WINDING);
                if !region.0.is_null() {
                    if SetWindowRgn(hwnd, region, false) != 0 {
                        applied = true;
                    } else {
                        let _ = DeleteObject(HGDIOBJ(region.0));
                    }
                }
            }
        }
        if !applied {
            let mut regions =
                [HitRegion::rect((0, 0, 0, 0)); crate::dock_features::GENIE_MAX_BANDS];
            for (i, region) in regions[..frame.count].iter_mut().enumerate() {
                let [l, t, r, b] = frame.band_in(i, canvas);
                *region = HitRegion::rect((l, t, r, b));
            }
            if !apply_hit_regions(hwnd, &regions[..frame.count], false) {
                return false;
            }
        }
        self.shaped = true;
        true
    }

    pub fn next_delay(&self, interval: std::time::Duration) -> std::time::Duration {
        use std::time::{Duration, Instant};
        let delay = self
            .next_tick
            .map_or(interval, |at| at.saturating_duration_since(Instant::now()));
        let remaining = self.flight.map_or(delay, |f| {
            Duration::from_secs_f32(f.duration).saturating_sub(f.started.elapsed())
        });
        delay.min(remaining).max(Duration::from_millis(1))
    }

    pub fn tick(&mut self, interval: std::time::Duration) -> bool {
        use std::time::{Duration, Instant};
        let (Some(h), Some(flight), Some(thumb)) =
            (self.hwnd, self.flight, self.thumbnail.as_ref())
        else {
            return false;
        };
        let now = Instant::now();
        let progress =
            now.saturating_duration_since(flight.started).as_secs_f32() / flight.duration;
        if progress >= 1.0 {
            self.hide();
            return false;
        }
        if !interval.is_zero()
            && self
                .next_tick
                .is_some_and(|at| !crate::dock_features::genie_frame_due(now, at))
        {
            return true;
        }
        // Keep the requested cadence instead of drifting with each UI wake.
        // Never run multiple native frames to catch up after a late wake.
        let paced = crate::dock_features::genie_paced_interval(interval, self.slow_frames);
        self.next_tick = if interval.is_zero() {
            None
        } else {
            Some(crate::dock_features::genie_next_deadline(
                now,
                self.next_tick,
                paced,
            ))
        };
        if !MotionThumbnail::source_valid(thumb.identity) {
            self.hide();
            return false;
        }
        let q = crate::dock_features::window_motion_progress(
            flight.style,
            flight.from,
            flight.to,
            progress,
        );
        let frame = flight.path.frame(q);
        let canvas = self
            .canvas
            .filter(|c| {
                frame.bounds[0] >= c[0]
                    && frame.bounds[1] >= c[1]
                    && frame.bounds[2] <= c[2]
                    && frame.bounds[3] <= c[3]
            })
            .unwrap_or(frame.bounds);
        if self.last_frame == Some(frame) && self.last_canvas == Some(canvas) {
            return true;
        }
        let first = self.last_frame.is_none();
        let [left, top, right, bottom] = canvas;
        let width = i64::from(right) - i64::from(left);
        let height = i64::from(bottom) - i64::from(top);
        let source_area = i64::from(thumb.size.cx) * i64::from(thumb.size.cy);
        let max_area = source_area.saturating_mul(2).clamp(2_073_600, 16_777_216);
        let within_budget = width > 0
            && height > 0
            && (frame.count == 1
                || (width <= 8192 && height <= 8192 && width.saturating_mul(height) <= max_area));
        // The bounded canvas normally stays fixed from start to finish.
        // This avoids recreating the redirected surface as the taper shrinks.
        let move_ok = within_budget
            && (self.last_canvas == Some(canvas)
                || unsafe {
                    SetWindowPos(
                        h,
                        HWND_TOPMOST,
                        left,
                        top,
                        right - left,
                        bottom - top,
                        SWP_NOACTIVATE,
                    )
                    .is_ok()
                });
        let update_ok = move_ok
            && self.update_shape(&frame, canvas, flight.edge)
            && self.thumbnail.as_ref().is_some_and(|thumb| {
                thumb.update(
                    flight.edge,
                    &frame,
                    canvas,
                    self.last_frame.as_ref().zip(self.last_canvas),
                )
            });
        if update_ok {
            if first {
                unsafe {
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
            self.last_frame = Some(frame);
            self.last_canvas = Some(canvas);
            self.last_progress = Some(q);
            // Adapt to measured synchronous API cost, not hardware guesses.
            // Hold the slower cadence for a few frames to avoid oscillations.
            if now.elapsed()
                > (interval / 2).clamp(Duration::from_millis(5), Duration::from_millis(10))
            {
                self.slow_frames = self.slow_frames.saturating_add(2).min(6);
            } else {
                self.slow_frames = self.slow_frames.saturating_sub(1);
            }
            let new_paced = crate::dock_features::genie_paced_interval(interval, self.slow_frames);
            if !interval.is_zero() && new_paced != paced {
                self.next_tick = Some(now + new_paced);
            }
            return true;
        }
        // If the compositor refuses a crop or region, make the existing
        // preview whole again, without blocking the real Windows action.
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
        let can_fallback = self.thumbnail.as_ref().is_some_and(|t| t.handles.len() > 1);
        if can_fallback && self.clear_shape() {
            if let Some(thumb) = self.thumbnail.as_mut() {
                thumb.single();
            }
            if let Some(flight) = self.flight.as_mut() {
                flight.path = flight.path.single();
            }
            self.last_frame = None;
            self.last_canvas = None;
            self.canvas = None;
            self.next_tick = None;
            return self.tick(Duration::ZERO);
        }
        self.hide();
        super::motion_policy::preview_failed();
        false
    }

    pub fn hide(&mut self) {
        let was_active = self.flight.take().is_some() || self.thumbnail.is_some() || self.shaped;
        self.last_frame = None;
        self.last_progress = None;
        self.canvas = None;
        self.last_canvas = None;
        self.next_tick = None;
        self.slow_frames = 0;
        if was_active {
            if let Some(h) = self.hwnd {
                unsafe {
                    let _ = ShowWindow(h, SW_HIDE);
                }
            }
        }
        self.thumbnail = None;
        let shape_ok = self.clear_shape();
        // Retain only a tiny reusable HWND, never a full-size redirected
        // compositor backing surface after the short transition completes.
        let size_ok = !was_active
            || self.hwnd.is_none_or(|h| unsafe {
                SetWindowPos(
                    h,
                    HWND::default(),
                    0,
                    0,
                    1,
                    1,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
                .is_ok()
            });
        if !shape_ok || !size_ok {
            if let Some(h) = self.hwnd.take() {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
            self.shaped = false;
        }
    }
}
impl Drop for WindowMotion {
    fn drop(&mut self) {
        self.hide();
        if let Some(h) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
}

/// Read the system-managed glass color. Windows may derive it from wallpaper;
/// no wallpaper file or display pixels are accessed by DesktopUI.
pub fn system_glass_color() -> Option<[u8; 3]> {
    use windows::Win32::Graphics::Dwm::DwmGetColorizationColor;
    let mut color = 0u32;
    let mut opaque = BOOL::default();
    unsafe {
        DwmGetColorizationColor(&mut color, &mut opaque).ok()?;
    }
    Some([(color >> 16) as u8, (color >> 8) as u8, color as u8])
}
