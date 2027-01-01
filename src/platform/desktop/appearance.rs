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

/// Let the alpha painted by an extra viewport reach the desktop.
///
/// eframe drops the transparency of every window after the first when the OpenGL
/// driver reports no "transparent" pixel format, even though DWM can still blend
/// them. Such a window is solid black behind its translucent fill, which also
/// hides the glass below it. The empty region asks DWM for alpha without a blur.
pub fn enable_transparency(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{
        DwmEnableBlurBehindWindow, DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BLURBEHIND,
    };
    // SAFETY: `hwnd` is a live window of this process, and the region is owned
    // here and freed after the call, which copies it.
    unsafe {
        let region = CreateRectRgn(0, 0, -1, -1);
        let result = DwmEnableBlurBehindWindow(
            hwnd,
            &DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                fEnable: BOOL::from(true),
                hRgnBlur: region,
                fTransitionOnMaximized: BOOL::from(false),
            },
        );
        let _ = DeleteObject(HGDIOBJ(region.0));
        if let Err(e) = &result {
            tracing::warn!("Could not make a window transparent: {e}");
        }
        result.is_ok()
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

/// Tell the renderer where a resting pointer is after its window moved. It only
/// learns positions from mouse messages, so a click without moving the mouse
/// would otherwise land on the old spot.
pub fn sync_pointer(hwnd: HWND) {
    let Some((x, y)) = cursor_position() else {
        return;
    };
    let mut p = POINT { x, y };
    // SAFETY: plain queries about this process's live window; the posted
    // message carries only coordinates packed the way WM_MOUSEMOVE expects.
    unsafe {
        if WindowFromPoint(p) != hwnd
            || !windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p).as_bool()
        {
            return;
        }
        let packed = ((p.y as u16 as u32) << 16) | p.x as u16 as u32;
        let _ = PostMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), LPARAM(packed as isize));
    }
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

/// The foreground window as an opaque handle.
pub fn foreground_handle() -> isize {
    // SAFETY: takes no arguments and only reads window-manager state.
    unsafe { GetForegroundWindow().0 as isize }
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
mod gaussian {
    use windows::core::{implement, Interface, Result, GUID, HSTRING, PCWSTR};
    use windows::Foundation::{IPropertyValue, PropertyValue};
    use windows::Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
    };
    use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG};
    use windows::Win32::System::WinRT::Graphics::Direct2D::{
        IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
        GRAPHICS_EFFECT_PROPERTY_MAPPING,
    };
    use windows::UI::Composition::{
        CompositionEffectBrush, CompositionEffectSourceParameter, Compositor,
    };
    // From d2d1effects.h; the crate feature that has them is not enabled.
    const GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);
    const COLOR_MATRIX: GUID = GUID::from_u128(0x921f03d6_641c_47df_852d_b4bb6153ae11);
    const BLEND: GUID = GUID::from_u128(0x81c5b77b_13f8_4cdd_ad20_c890547ac65d);
    const BLEND_MULTIPLY: u32 = 0;
    const BLEND_SCREEN: u32 = 1;
    const ALPHA_PREMULTIPLIED: u32 = 1;

    #[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
    struct Effect {
        id: GUID,
        properties: Vec<IPropertyValue>,
        sources: Vec<IGraphicsEffectSource>,
    }
    impl IGraphicsEffectSource_Impl for Effect_Impl {}
    impl IGraphicsEffect_Impl for Effect_Impl {
        fn Name(&self) -> Result<HSTRING> {
            Ok(HSTRING::new())
        }
        fn SetName(&self, _name: &HSTRING) -> Result<()> {
            Ok(())
        }
    }
    impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
        fn GetEffectId(&self) -> Result<GUID> {
            Ok(self.id)
        }
        fn GetNamedPropertyMapping(
            &self,
            _name: &PCWSTR,
            _index: *mut u32,
            _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
        ) -> Result<()> {
            Err(E_INVALIDARG.into())
        }
        fn GetPropertyCount(&self) -> Result<u32> {
            Ok(self.properties.len() as u32)
        }
        fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
            self.properties
                .get(index as usize)
                .cloned()
                .ok_or_else(|| E_BOUNDS.into())
        }
        fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
            self.sources
                .get(index as usize)
                .cloned()
                .ok_or_else(|| E_BOUNDS.into())
        }
        fn GetSourceCount(&self) -> Result<u32> {
            Ok(self.sources.len() as u32)
        }
    }
    fn effect(
        id: GUID,
        properties: Vec<IPropertyValue>,
        sources: Vec<IGraphicsEffectSource>,
    ) -> Result<IGraphicsEffectSource> {
        let effect: IGraphicsEffect = Effect {
            id,
            properties,
            sources,
        }
        .into();
        effect.cast()
    }

    fn number(value: u32) -> Result<IPropertyValue> {
        PropertyValue::CreateUInt32(value)?.cast()
    }

    /// The blurred windows, held back at the end that would drown the text.
    pub(super) fn backdrop(
        compositor: &Compositor,
        sigma: f32,
        light: bool,
    ) -> Result<CompositionEffectBrush> {
        let name = windows::core::h!("backdrop");
        // Composition only accepts trees, so every use needs a blur of its own.
        let blur = || {
            effect(
                GAUSSIAN_BLUR,
                vec![
                    PropertyValue::CreateSingle(sigma)?.cast()?,
                    number(1)?,
                    number(0)?,
                ],
                vec![CompositionEffectSourceParameter::Create(name)?.cast()?],
            )
        };
        // Dark glass multiplies the blur by `1 - k * blur`; light glass does the
        // mirror image with a screen blend. Both keep the result opaque.
        let k = crate::dock_features::GLASS_KNEE;
        let (offset, mode) = if light {
            (k, BLEND_SCREEN)
        } else {
            (1.0, BLEND_MULTIPLY)
        };
        #[rustfmt::skip]
        let matrix = [
            -k, 0.0, 0.0, 0.0,
            0.0, -k, 0.0, 0.0,
            0.0, 0.0, -k, 0.0,
            0.0, 0.0, 0.0, 1.0,
            offset, offset, offset, 0.0,
        ];
        let limit = effect(
            COLOR_MATRIX,
            vec![
                PropertyValue::CreateSingleArray(&matrix)?.cast()?,
                number(ALPHA_PREMULTIPLIED)?,
                PropertyValue::CreateBoolean(true)?.cast()?,
            ],
            vec![blur()?],
        )?;
        let limited = effect(BLEND, vec![number(mode)?], vec![blur()?, limit])?;
        let brush = |graph: &IGraphicsEffectSource| -> Result<CompositionEffectBrush> {
            let effect: IGraphicsEffect = graph.cast()?;
            let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
            brush.SetSourceParameter(name, &compositor.CreateHostBackdropBrush()?)?;
            Ok(brush)
        };
        brush(&limited).or_else(|e| {
            tracing::warn!("Glass without its brightness limit: {e}");
            brush(&blur()?)
        })
    }
}
/// Blurred backdrop drawn with Windows.UI.Composition. Unlike the DWM system
/// backdrop, which only follows a window region's bounding box, this one is
/// clipped to the real rounded shape with smooth edges.
struct CompositionGlass {
    // Dropping the target detaches the visuals from the window.
    _target: windows::UI::Composition::Desktop::DesktopWindowTarget,
    root: windows::UI::Composition::ContainerVisual,
    shape: windows::UI::Composition::CompositionRoundedRectangleGeometry,
    tint: windows::UI::Composition::CompositionColorBrush,
    compositor: windows::UI::Composition::Compositor,
    blur: windows::UI::Composition::SpriteVisual,
    blur_sigma: Option<f32>,
}

impl CompositionGlass {
    fn attach(
        h: HWND,
        wallpaper_share: f32,
        blur_sigma: Option<f32>,
    ) -> windows::core::Result<Self> {
        use windows::{
            core::Interface,
            Foundation::Numerics::Vector2,
            Win32::{
                Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH},
                System::WinRT::{
                    Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
                    DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
                },
            },
            UI::Composition::Compositor,
        };
        thread_local! {
            // A compositor needs a dispatcher queue on its thread for as long as
            // it lives. The window's existing message loop services it.
            static QUEUE: Option<windows::System::DispatcherQueueController> = unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })
            }
            .ok();
        }
        // An error here can mean the thread already has a queue, which is fine;
        // creating the compositor below is the real test.
        QUEUE.with(|_| {});
        let enable = BOOL::from(true);
        // SAFETY: `h` is a live window owned by this thread and `enable`
        // outlives the call.
        unsafe {
            DwmSetWindowAttribute(
                h,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                (&enable as *const BOOL).cast(),
                std::mem::size_of::<BOOL>() as u32,
            )?;
        }
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: same window as above; the target is released before it.
        let target = unsafe { interop.CreateDesktopWindowTarget(h, false)? };
        let root = compositor.CreateContainerVisual()?;
        let shape = compositor.CreateRoundedRectangleGeometry()?;
        root.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        let tint = compositor.CreateColorBrush()?;
        let fill = Vector2 { X: 1.0, Y: 1.0 };
        let blur = compositor.CreateSpriteVisual()?;
        blur.SetRelativeSizeAdjustment(fill)?;
        if let Some(sigma) = blur_sigma {
            // `set_tint` replaces it when the theme is known to be light.
            blur.SetBrush(&gaussian::backdrop(&compositor, sigma, false)?)?;
        } else {
            blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
        }
        let shade = compositor.CreateSpriteVisual()?;
        shade.SetRelativeSizeAdjustment(fill)?;
        shade.SetBrush(&tint)?;
        root.Children()?.InsertAtTop(&blur)?;
        // Not every setup offers the wallpaper; the glass works without it.
        if wallpaper_share > 0.0 {
            if let Ok(brush) = compositor.TryCreateBlurredWallpaperBackdropBrush() {
                let wallpaper = compositor.CreateSpriteVisual()?;
                wallpaper.SetRelativeSizeAdjustment(fill)?;
                wallpaper.SetBrush(&brush)?;
                wallpaper.SetOpacity(wallpaper_share)?;
                root.Children()?.InsertAtTop(&wallpaper)?;
            }
        }
        root.Children()?.InsertAtTop(&shade)?;
        target.SetRoot(&root)?;
        Ok(Self {
            _target: target,
            root,
            shape,
            tint,
            compositor,
            blur,
            blur_sigma,
        })
    }

    fn set_tint(&self, light: bool, strength: u8) -> windows::core::Result<()> {
        if let Some(sigma) = self.blur_sigma {
            self.blur
                .SetBrush(&gaussian::backdrop(&self.compositor, sigma, light)?)?;
        }
        let (r, g, b) = if light { (243, 246, 250) } else { (16, 18, 24) };
        self.tint.SetColor(windows::UI::Color {
            A: strength,
            R: r,
            G: g,
            B: b,
        })
    }

    fn set_opacity(&self, opacity: f32) -> windows::core::Result<()> {
        self.root.SetOpacity(opacity)
    }

    /// `shape` is the rounded rectangle (x, y, w, h) relative to the window. It
    /// may reach past the `w` by `h` window, which then cuts it off straight.
    fn set_shape(
        &self,
        w: i32,
        h: i32,
        shape: (i32, i32, i32, i32),
        diameter: i32,
    ) -> windows::core::Result<()> {
        use windows::Foundation::Numerics::Vector2;
        // Half a pixel inside, under the antialiased rim drawn by the renderer.
        let inset = 0.5;
        self.root.SetSize(Vector2 {
            X: w as f32,
            Y: h as f32,
        })?;
        self.shape.SetOffset(Vector2 {
            X: shape.0 as f32 + inset,
            Y: shape.1 as f32 + inset,
        })?;
        self.shape.SetSize(Vector2 {
            X: (shape.2 as f32 - 2.0 * inset).max(1.0),
            Y: (shape.3 as f32 - 2.0 * inset).max(1.0),
        })?;
        let radius = (diameter as f32 / 2.0 - inset).max(0.0);
        self.shape.SetCornerRadius(Vector2 {
            X: radius,
            Y: radius,
        })
    }
}

/// How much of the blurred wallpaper is mixed into the glass. A blurred dark app
/// is just dark, so without this the glass looked like a solid bar over one.
const WALLPAPER_SHARE: f32 = 0.5;

/// The dock and Control Center show only the windows behind them. Any wallpaper
/// mixed in tints neutral glass with its colour, whatever is behind.
pub const PANEL_WALLPAPER_SHARE: f32 = 0.0;

/// Tint over the blur behind panels, strong enough for small text.
pub const PANEL_TINT: u8 = 120;

/// x, y, width and height in physical pixels.
type Bounds = (i32, i32, i32, i32);

// A narrow, separate non-activating native surface for the dock and popups.
// DWM system backdrop (Desktop Acrylic) is documented on Win11 22H2+.
// Keeping it separate avoids applying DWM frame changes to the transparent
// eframe renderer or the shell. Older builds and failed HRESULTs use tint.
#[derive(Default)]
pub struct AcrylicBackdrop {
    /// Share of blurred wallpaper in the glass; unset means `WALLPAPER_SHARE`.
    wallpaper_share: Option<f32>,
    blur_sigma: Option<f32>,
    glass: Option<CompositionGlass>,
    hwnd: Option<HWND>,
    active: bool,
    unsupported: bool,
    last: Option<(Bounds, Bounds, i32, bool)>,
    tint: Option<u8>,
    opacity: Option<f32>,
    configured_light: Option<(bool, u8)>,
    configured_opacity: Option<u32>,
    configured_region: Option<Vec<HitRegion>>,
    retry_after: Option<std::time::Instant>,
}

unsafe extern "system" fn acrylic_wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // DWM paints an inactive window's acrylic as a flat colour. This one is
        // never activated, so always report the active frame state.
        WM_NCACTIVATE => DefWindowProcW(h, m, WPARAM(1), l),
        _ => DefWindowProcW(h, m, w, l),
    }
}

impl AcrylicBackdrop {
    /// Glass whose blur of the windows behind it holds `share` of wallpaper.
    pub fn with_wallpaper(share: f32) -> Self {
        let mut backdrop = Self::default();
        backdrop.wallpaper_share = Some(share.clamp(0.0, 1.0));
        backdrop
    }
    pub fn set_blur_sigma(&mut self, sigma: Option<f32>) {
        let sigma = sigma.map(|s| s.clamp(0.0, 250.0));
        if self.blur_sigma != sigma {
            self.hide();
            self.glass = None;
            if let Some(h) = self.hwnd.take() {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
            self.configured_opacity = None;
            self.configured_light = None;
            self.configured_region = None;
            self.retry_after = None;
            self.blur_sigma = sigma;
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    /// Whether the glass can fade. The DWM fallback is only ever on or off.
    pub fn can_fade(&self) -> bool {
        self.glass.is_some()
    }
    /// Takes effect at the next `show`, together with its placement.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = Some(opacity.clamp(0.0, 1.0));
    }
    /// Takes effect at the next `show`. Lower values show more behind the glass.
    pub fn set_tint(&mut self, strength: u8) {
        if self.tint != Some(strength) {
            self.tint = Some(strength);
            self.last = None;
        }
    }
    /// The renderer moved: place the glass behind it again at the next `show`
    /// instead of hiding it in between, which made it blink.
    pub fn restack(&mut self) {
        self.last = None;
    }
    /// Window another backdrop should sit under so both stay directly behind
    /// `renderer`: this surface when it is next in z-order, else `renderer`.
    pub fn stack_under(&self, renderer: HWND) -> HWND {
        self.hwnd
            .filter(|h| unsafe { GetWindow(renderer, GW_HWNDNEXT) }.ok() == Some(*h))
            .unwrap_or(renderer)
    }
    pub fn window(&self) -> Option<HWND> {
        self.hwnd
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

    /// `composed` windows have no bitmap of their own, only visuals.
    fn create(composed: bool) -> Option<HWND> {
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
                WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | if composed {
                        WS_EX_NOREDIRECTIONBITMAP
                    } else {
                        WINDOW_EX_STYLE(0)
                    },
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
            if composed {
                return Some(h);
            }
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
        self.show_region(
            dock,
            (x, y, w, h),
            (x, y, w, h),
            region.diameter,
            &[region],
            light,
        )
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
        self.show_region(dock, (x, y, w, h), (x, y, w, h), 0, regions, light)
    }

    /// Show only the visible part of a larger rounded rectangle. The
    /// composition clip retains the original corners when the dock slides.
    pub fn show_clipped(
        &mut self,
        dock: HWND,
        visible: Bounds,
        full: Bounds,
        diameter: i32,
        light: bool,
    ) -> bool {
        if visible.2 <= 0 || visible.3 <= 0 || full.2 <= 0 || full.3 <= 0 {
            self.hide();
            return false;
        }
        let x = full.0 - visible.0;
        let y = full.1 - visible.1;
        let region = HitRegion {
            bounds: (x, y, x + full.2, y + full.3),
            diameter: diameter.clamp(0, full.2.min(full.3)),
        };
        self.show_region(dock, visible, full, region.diameter, &[region], light)
    }

    fn show_region(
        &mut self,
        dock: HWND,
        visible: Bounds,
        full: Bounds,
        diameter: i32,
        regions: &[HitRegion],
        light: bool,
    ) -> bool {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
        let (x, y, w, h) = visible;
        let opacity = self.opacity.unwrap_or(1.0);
        if self.unsupported || w < 1 || h < 1 || regions.is_empty() || opacity <= 0.001 {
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
            if let Some(h) = Self::create(true) {
                match CompositionGlass::attach(
                    h,
                    self.wallpaper_share.unwrap_or(WALLPAPER_SHARE),
                    self.blur_sigma,
                ) {
                    Ok(glass) => {
                        self.glass = Some(glass);
                        self.hwnd = Some(h);
                    }
                    Err(e) => {
                        tracing::warn!("Composition backdrop unavailable, using DWM acrylic: {e}");
                        let _ = unsafe { DestroyWindow(h) };
                    }
                }
            }
            if self.hwnd.is_none() {
                self.hwnd = Self::create(false);
            }
            if self.hwnd.is_none() {
                self.unsupported = true;
                return false;
            }
        }
        let Some(backdrop) = self.hwnd else {
            return false;
        };
        let signature = (visible, full, diameter, light);
        let tint = self.tint.unwrap_or(PANEL_TINT);
        let opacity_bits = opacity.to_bits();
        // Keep a stable surface when geometry, region, material and z-order
        // are unchanged. A changing opacity deliberately bypasses this cache.
        if self.active
            && self.last == Some(signature)
            && self.configured_region.as_deref() == Some(regions)
            && self.configured_light == Some((light, tint))
            && self.configured_opacity == Some(opacity_bits)
            && unsafe { GetWindow(dock, GW_HWNDNEXT) }.ok() == Some(backdrop)
        {
            return true;
        }
        // Move a visible backdrop in place. Hiding it for every step made the
        // glass flicker while the dock was magnifying or sliding.
        if self.configured_light != Some((light, tint)) {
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
            let accepted = match &self.glass {
                Some(glass) => glass.set_tint(light, tint).is_ok(),
                None => accepted,
            };
            if accepted {
                self.configured_light = Some((light, tint));
            } else {
                self.configured_light = None;
            }
        }
        let shape_ready = self.glass.as_ref().is_none_or(|glass| {
            self.last == Some(signature)
                || glass
                    .set_shape(w, h, (full.0 - x, full.1 - y, full.2, full.3), diameter)
                    .is_ok()
        });
        if self.configured_opacity != Some(opacity_bits) {
            let ready = self
                .glass
                .as_ref()
                .is_none_or(|glass| glass.set_opacity(opacity).is_ok());
            self.configured_opacity = ready.then_some(opacity_bits);
        }
        if self.configured_region.as_deref() != Some(regions) {
            self.configured_region = set_hit_regions(backdrop, regions).then(|| regions.to_vec());
        }
        if !shape_ready
            || self.configured_opacity != Some(opacity_bits)
            || self.configured_light != Some((light, tint))
            || self.configured_region.as_deref() != Some(regions)
            || unsafe { SetWindowPos(backdrop, dock, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
                .is_err()
            || unsafe { GetWindow(dock, GW_HWNDNEXT) }.ok() != Some(backdrop)
        {
            self.hide();
            self.retry_after = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            return false;
        }
        if !self.active {
            unsafe {
                let _ = SendMessageW(backdrop, WM_NCACTIVATE, WPARAM(1), LPARAM(0));
            }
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
        self.glass = None;
        if let Some(h) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
}

/// Glass behind one of the normal windows, such as Settings. The window keeps
/// its place among other applications and its glass follows right below it.
pub struct WindowGlass {
    backdrop: AcrylicBackdrop,
    prepared: Option<HWND>,
    rounded: Option<HWND>,
}

impl Default for WindowGlass {
    fn default() -> Self {
        Self {
            backdrop: AcrylicBackdrop::with_wallpaper(PANEL_WALLPAPER_SHARE),
            prepared: None,
            rounded: None,
        }
    }
}

impl WindowGlass {
    pub fn active(&self) -> bool {
        self.backdrop.active()
    }

    pub fn hide(&mut self) {
        self.backdrop.hide();
        self.prepared = None;
        self.rounded = None;
    }

    /// Returns whether the glass appeared or disappeared, so the owner repaints.
    pub fn follow(&mut self, title: &str, allowed: bool, light: bool) -> bool {
        let was_active = self.active();
        let window = owned_viewport(title);
        if window != self.rounded {
            if let Some(hwnd) = window {
                round_corners(hwnd);
            }
            self.rounded = window;
        }
        match window
            .filter(|_| allowed)
            .and_then(|h| Some((h, client_on_screen(h)?)))
        {
            Some((hwnd, r)) => {
                if self.prepared != Some(hwnd) {
                    enable_transparency(hwnd);
                    self.prepared = Some(hwnd);
                }
                self.backdrop.set_tint(crate::controls::QUICK_TINT);
                self.backdrop.set_opacity(crate::controls::QUICK_BLUR);
                self.backdrop
                    .set_blur_sigma(Some(crate::controls::QUICK_BLUR_SIGMA));
                // SAFETY: `hwnd` is a live window of this process.
                let (maximized, dpi) = unsafe {
                    (
                        IsZoomed(hwnd).as_bool(),
                        windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd),
                    )
                };
                // Windows rounds its windows by 8 DIPs unless they are maximized.
                let diameter = if maximized { 0 } else { (dpi * 16 / 96) as i32 };
                let visible = (r.left, r.top, r.right - r.left, r.bottom - r.top);
                // SAFETY: as above; `frame` is written before it is read.
                let mut frame = RECT::default();
                let captioned = unsafe { GetWindowRect(hwnd, &mut frame) }.is_ok()
                    && r.top - frame.top > diameter;
                // Below a caption the top corners of the client area are square.
                let above = if captioned { diameter } else { 0 };
                let full = (visible.0, visible.1 - above, visible.2, visible.3 + above);
                self.backdrop
                    .show_clipped(hwnd, visible, full, diameter, light);
            }
            None => self.backdrop.hide(),
        }
        was_active != self.active()
    }
}

/// Windows leaves a window without its own frame square unless it is asked.
fn round_corners(hwnd: HWND) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DWM_WINDOW_CORNER_PREFERENCE,
    };
    let round = DWMWCP_ROUND;
    // SAFETY: `hwnd` is a live window of this process and the attribute is read
    // from a local of the size that is passed.
    if let Err(e) = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&round as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
    } {
        tracing::warn!("Could not round a window's corners: {e}");
    }
}

/// Client area in screen pixels, if the window can be seen on this desktop.
fn client_on_screen(hwnd: HWND) -> Option<RECT> {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    // SAFETY: `hwnd` is a live window of this process and every out pointer
    // refers to a local of the size that is passed.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let mut r = RECT::default();
        if cloaked != 0 || GetClientRect(hwnd, &mut r).is_err() {
            return None;
        }
        let mut origin = POINT::default();
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        Some(RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + r.right,
            bottom: origin.y + r.bottom,
        })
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
    /// Enough for "minimize all" without filling the screen with pictures.
    const MOST: usize = 6;
    /// Keep the finished picture until the restored window has painted.
    const HOLD: f32 = 0.09;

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
            .ok()?;
            // Black pixels are see-through, so only the pictures show.
            enable_transparency(h);
            if SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA).is_err() {
                let _ = DestroyWindow(h);
                return None;
            }
            Some(h)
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
            // SAFETY: the overlay belongs to this object and is destroyed once.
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

#[cfg(test)]
#[path = "glass_tests.rs"]
pub(crate) mod glass_tests;
