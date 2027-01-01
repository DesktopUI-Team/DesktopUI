// ============================================================
// DesktopUI - Advanced Windows Window Watcher
//
// Responsibilities:
// - Monitor Windows application-window events.
// - Debounce event bursts.
// - Enumerate windows using Windows Alt-Tab conventions.
// - Detect UWP / packaged application processes.
// - Filter hidden, cloaked, shell and tool windows.
// - Publish snapshots through the application event bus.
// ============================================================

use crate::{bus::Event, types::*};

use std::{
    collections::{HashMap, HashSet},
    ffi::{c_void, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{mpsc, Arc, OnceLock},
    time::{Duration, Instant},
};

use tokio::sync::broadcast::Sender;

use windows::{
    core::PWSTR,
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST},
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        },
        System::Threading::*,
        UI::{
            Accessibility::*,
            Shell::{IVirtualDesktopManager, VirtualDesktopManager},
            WindowsAndMessaging::*,
        },
    },
};

// ============================================================
// GLOBAL EVENT SIGNAL
// ============================================================

static WAKE: OnceLock<mpsc::SyncSender<()>> = OnceLock::new();
static MINIMIZING: OnceLock<Sender<Event>> = OnceLock::new();
static RESET_DESKTOPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// A separate bounded lane prevents an ordinary title/foreground wake from
// swallowing the native caption button edge. It uses the existing watcher.
static MOTION_WAKE: OnceLock<mpsc::SyncSender<NativeMotionHint>> = OnceLock::new();
static MOTION_REPAINT: OnceLock<eframe::egui::Context> = OnceLock::new();
static MOTION_TRACKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub(crate) fn set_motion_tracking_enabled(enabled: bool) {
    use std::sync::atomic::Ordering;
    if MOTION_TRACKING.load(Ordering::Relaxed) == enabled {
        return;
    }
    let old = MOTION_TRACKING.swap(enabled, Ordering::Relaxed);
    if enabled != old {
        if let Some(sender) = WAKE.get() {
            let _ = sender.try_send(());
        }
    }
}

pub(crate) fn wake_motion_policy() {
    if let Some(sender) = WAKE.get() {
        let _ = sender.try_send(());
    }
}

pub(crate) fn request_motion_repaint() {
    if let Some(ctx) = MOTION_REPAINT.get() {
        ctx.request_repaint();
    }
}

pub(crate) fn set_motion_repaint_context(ctx: eframe::egui::Context) {
    let _ = MOTION_REPAINT.set(ctx);
}

const DEBOUNCE_MS: u64 = 45;
const MOTION_RETRY: Duration = Duration::from_millis(8);
const MOTION_HINT_TTL: Duration = Duration::from_millis(180);
const MOTION_TRACK_LIMIT: usize = 256;
const MOTION_PENDING_LIMIT: usize = 8;

#[derive(Clone, Copy, Debug)]
struct NativeMotionHint {
    identity: WindowIdentity,
    minimized: bool,
    observed_at: Instant,
    // Taken only while the ordinary window still has real on-screen bounds.
    visible_bounds: Option<[i32; 4]>,
}

#[derive(Clone, Copy, Debug)]
struct MotionRecord {
    minimized: bool,
    bounds: Option<[i32; 4]>,
    monitor: isize,
    seen: bool,
}

#[derive(Default)]
struct MotionTracker {
    known: HashMap<WindowIdentity, MotionRecord>,
    pending: Vec<NativeMotionHint>,
}

impl MotionTracker {
    fn clear(&mut self) {
        self.known.clear();
        self.pending.clear();
    }

    fn queue(&mut self, mut hint: NativeMotionHint, now: Instant) {
        if now.saturating_duration_since(hint.observed_at) > MOTION_HINT_TTL
            || !self.known.contains_key(&hint.identity)
        {
            return;
        }
        if let Some(at) = self
            .pending
            .iter()
            .position(|old| old.identity == hint.identity)
        {
            if self.pending[at].observed_at > hint.observed_at {
                return;
            }
            let old = self.pending.remove(at);
            if old.minimized == hint.minimized {
                // Duplicate native notifications must not discard pre-minimize
                // geometry or stretch the short confirmation deadline.
                hint.visible_bounds = hint.visible_bounds.or(old.visible_bounds);
                hint.observed_at = old.observed_at;
            }
        }
        if self.pending.len() == MOTION_PENDING_LIMIT {
            self.pending.remove(0);
        }
        self.pending.push(hint);
    }

    // Only a changed, actual IsIconic state can produce a visual event.
    // Updating this record also deduplicates the later full enumeration.
    fn confirm(
        &mut self,
        identity: WindowIdentity,
        minimized: bool,
        monitor: isize,
        frame: Option<[i32; 4]>,
        observed_at: Instant,
    ) -> Option<WindowTransition> {
        let record = self.known.get_mut(&identity)?;
        if record.minimized == minimized {
            return None;
        }
        record.minimized = minimized;
        record.monitor = monitor;
        let bounds = if minimized {
            frame.or(record.bounds)
        } else {
            // A restored window may now be maximized or on a different
            // display. Never animate toward an old minimized position.
            frame
        };
        record.bounds = bounds;
        bounds.map(|bounds| WindowTransition {
            identity,
            monitor,
            minimized,
            bounds,
            observed_at,
        })
    }
}

fn publish_motion(bus: &Sender<Event>, transition: WindowTransition) {
    if !super::motion_policy::preview_allowed() {
        return;
    }
    // If the exclusive mode is active, recheck the actual native flag at the
    // confirmed edge; a Windows settings change must not create double motion.
    super::motion_policy::service(bus, true);
    if !super::motion_policy::preview_allowed() {
        return;
    }
    // Transient motion is intentionally not replayed by the state cache.
    if bus.send(Event::WindowMotion(transition)).is_ok() {
        if let Some(ctx) = MOTION_REPAINT.get() {
            ctx.request_repaint();
        }
    }
}
const PROCESS_PATH_BUFFER: usize = 32_768;

// ============================================================
// PUBLIC ENTRY POINT
// ============================================================

/// Starts the Windows window-monitoring system.
///
/// This creates:
/// 1. A worker thread for snapshot enumeration.
/// 2. A WinEventHook message-loop thread.
///
/// Window events are debounced before snapshots are published.
pub fn refresh() {
    RESET_DESKTOPS.store(true, std::sync::atomic::Ordering::Release);
    super::compatibility::refresh();
    if let Some(sender) = WAKE.get() {
        let _ = sender.try_send(());
    }
}

pub fn spawn(bus: Sender<Event>) {
    let (tx, rx) = mpsc::sync_channel::<()>(1);

    if WAKE.set(tx.clone()).is_err() {
        return;
    }

    let (motion_tx, motion_rx) = mpsc::sync_channel::<NativeMotionHint>(16);
    let _ = MOTION_WAKE.set(motion_tx);
    super::compatibility::spawn(bus.clone());

    // --------------------------------------------------------
    // Snapshot worker
    // --------------------------------------------------------

    std::thread::Builder::new()
        .name("desktopui-window-worker".into())
        .spawn(move || {
            let own_pid = std::process::id();
            // COM stays on the read-only enumeration worker, never the UI thread.
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();

            let mut previous: Option<Snapshot> = None;
            let mut motion = MotionTracker::default();
            let mut tracked = HashMap::<u32, TrackedProcess>::new();
            let mut desktops: Option<IVirtualDesktopManager> = None;
            let mut desktops_at = Instant::now();
            let mut full_at = Instant::now();
            loop {
                super::motion_policy::service(&bus, false);
                let interval = super::resource_poll(5, 8, 15);
                // Background apps can exit without generating a window event.
                // Probe only the already-owned synchronization handles between
                // full enumerations; no process-list scan, injection or hot loop.
                let check_exit = previous
                    .as_ref()
                    .is_some_and(|s| !s.background_apps.is_empty());
                let wait = if check_exit {
                    super::resource_poll(1, 2, 4).min(interval)
                } else {
                    interval
                };
                let wait = if motion.pending.is_empty() {
                    wait
                } else {
                    wait.min(MOTION_RETRY)
                };
                match rx.recv_timeout(wait) {
                    Ok(()) => {
                        super::motion_policy::service(&bus, false);
                        // At most one pending signal; don't let a noisy application
                        // postpone a refresh forever.
                        let deadline = Instant::now() + Duration::from_millis(100);
                        let mut quiet_until = Instant::now() + Duration::from_millis(DEBOUNCE_MS);
                        loop {
                            // Native minimize/restore notifications arrive before
                            // IsIconic necessarily changes. Sample only those
                            // specific HWNDs during the existing debounce, not
                            // the entire process/window catalogue.
                            motion.service(&motion_rx, &bus);
                            let now = Instant::now();
                            if now >= deadline || (motion.pending.is_empty() && now >= quiet_until)
                            {
                                break;
                            }
                            let wait = deadline.saturating_duration_since(now).min(
                                if motion.pending.is_empty() {
                                    quiet_until.saturating_duration_since(now)
                                } else {
                                    MOTION_RETRY
                                },
                            );
                            match rx.recv_timeout(wait) {
                                Ok(()) => {
                                    quiet_until =
                                        Instant::now() + Duration::from_millis(DEBOUNCE_MS)
                                }
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if !motion.pending.is_empty() {
                            motion.service(&motion_rx, &bus);
                            // A hint can race the final enumeration. Finish its
                            // short retry window, then reconcile the model.
                            if !motion.pending.is_empty() {
                                continue;
                            }
                        } else if check_exit
                            && full_at.elapsed() < interval
                            && tracked.values().all(TrackedProcess::alive)
                        {
                            continue;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                let reset = RESET_DESKTOPS.swap(false, std::sync::atomic::Ordering::AcqRel);
                if com
                    && (reset
                        || desktops.is_none()
                        || desktops_at.elapsed() >= Duration::from_secs(20))
                {
                    desktops = unsafe {
                        CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER)
                    }
                    .ok();
                    desktops_at = Instant::now();
                }
                let snapshot = enumerate(own_pid, desktops.clone(), &mut tracked);
                full_at = Instant::now();
                // Confirm events that raced the debounce and use enumeration
                // as the fallback when Windows drops or coalesces a hook.
                motion.service(&motion_rx, &bus);
                if MOTION_TRACKING.load(std::sync::atomic::Ordering::Relaxed) {
                    if let Some(edge) = motion.observe_snapshot(&snapshot, previous.as_ref()) {
                        publish_motion(&bus, edge);
                    }
                } else {
                    motion.clear();
                }
                if previous.as_ref() != Some(&snapshot) {
                    previous = Some(snapshot.clone());
                    let _ = bus.send(Event::Windows(Arc::new(snapshot)));
                }
            }
            drop(desktops);
            if com {
                unsafe { CoUninitialize() };
            }
        })
        .expect("Failed to start DesktopUI window worker");

    // Initial snapshot.
    let _ = tx.try_send(());

    // --------------------------------------------------------
    // WinEventHook thread
    // --------------------------------------------------------

    std::thread::Builder::new()
        .name("desktopui-winevent-monitor".into())
        .spawn(|| unsafe {
            run_event_monitor();
        })
        .expect("Failed to start DesktopUI WinEvent monitor");
}

// ============================================================
// WINDOWS EVENT MONITOR
// ============================================================

unsafe fn run_event_monitor() {
    let events = [
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MINIMIZEEND,
        EVENT_OBJECT_CREATE,
        EVENT_OBJECT_DESTROY,
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_HIDE,
        EVENT_OBJECT_NAMECHANGE,
        EVENT_OBJECT_CLOAKED,
        EVENT_OBJECT_UNCLOAKED,
        EVENT_SYSTEM_MOVESIZEEND,
    ];

    let mut hooks: Vec<HWINEVENTHOOK> = Vec::with_capacity(events.len());

    for event in events {
        let hook_handle = SetWinEventHook(
            event,
            event,
            None,
            Some(win_event_callback),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        if !hook_handle.0.is_null() {
            hooks.push(hook_handle);
        }
    }

    // Continue even if some hooks fail.
    // The message loop keeps the successfully installed hooks alive.
    if hooks.is_empty() {
        eprintln!("DesktopUI: Unable to install Windows event hooks.");
        return;
    }

    let mut message = MSG::default();

    loop {
        let status = GetMessageW(&mut message, None, 0, 0).0;
        if status <= 0 {
            if status < 0 {
                tracing::warn!(
                    "Windows event message loop failed; periodic window polling remains active"
                );
            }
            break;
        }
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }

    // Release all installed hooks when the thread exits.
    for hook_handle in hooks {
        let _ = UnhookWinEvent(hook_handle);
    }
}

// ============================================================
// EVENT CALLBACK
// ============================================================

unsafe extern "system" fn win_event_callback(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object_id: i32,
    child_id: i32,
    _thread_id: u32,
    event_time: u32,
) {
    // We only care about top-level window objects.
    if object_id != OBJID_WINDOW.0 || child_id != 0 {
        return;
    }

    if hwnd.0.is_null() {
        return;
    }

    if matches!(
        event,
        EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED
    ) {
        super::taskbar_visibility::window_shown(hwnd);
    }

    // Ignore child-control events (such as changing text in a browser).
    // Destroyed handles no longer have an ancestor; retain those signals.
    if event != EVENT_OBJECT_DESTROY && GetAncestor(hwnd, GA_ROOT) != hwnd {
        return;
    }
    if event == EVENT_OBJECT_NAMECHANGE && !IsWindowVisible(hwnd).as_bool() {
        return;
    }
    if matches!(event, EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND)
        && MOTION_TRACKING.load(std::sync::atomic::Ordering::Relaxed)
    {
        // GetTickCount and WinEvent's event timestamp use the same wrapping
        // millisecond clock; skip old callbacks rather than replaying them.
        let age =
            windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(event_time);
        if u64::from(age) <= MOTION_HINT_TTL.as_millis() as u64 {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if thread != 0 && pid != 0 && pid != std::process::id() {
                let minimized = event == EVENT_SYSTEM_MINIMIZESTART;
                // Capture only read-only window geometry before the caption
                // button moves it offscreen, never pixels or protected data.
                let visible_bounds = if minimized {
                    visible_motion_frame(hwnd)
                } else {
                    None
                };
                let now = Instant::now();
                let hint = NativeMotionHint {
                    identity: WindowIdentity(hwnd.0 as isize, pid, thread),
                    minimized,
                    observed_at: now
                        .checked_sub(Duration::from_millis(u64::from(age)))
                        .unwrap_or(now),
                    visible_bounds,
                };
                if let Some(sender) = MOTION_WAKE.get() {
                    let _ = sender.try_send(hint);
                }
            }
        }
    }
    // Signal the worker instead of enumerating inside the callback.
    if let Some(sender) = WAKE.get() {
        let _ = sender.try_send(());
    }
}

// ============================================================
// ENUMERATION CONTEXT
// ============================================================

struct EnumContext {
    own_pid: u32,
    desktops: Option<IVirtualDesktopManager>,
    windows: Vec<AppWindow>,
    handles: HashSet<isize>,
    process_paths: HashMap<u32, Option<PathBuf>>,
    process_app_ids: HashMap<u32, Option<String>>,
    observed: HashMap<u32, BackgroundApp>,
}

// ============================================================
// WINDOW ENUMERATION
// ============================================================

struct TrackedProcess {
    handle: HANDLE,
    app: BackgroundApp,
}
impl Drop for TrackedProcess {
    fn drop(&mut self) {
        // Own exactly one non-inheritable query/synchronization handle.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}
impl TrackedProcess {
    fn alive(&self) -> bool {
        // Zero timeout: check the original kernel object, not a recycled PID.
        unsafe { WaitForSingleObject(self.handle, 0) == WAIT_TIMEOUT }
    }
}

fn trackable(app: &BackgroundApp) -> bool {
    // Explorer and frame hosts service unrelated applications even when their
    // last GUI window closes. They must not become permanent running icons.
    !app.exe.file_name().is_some_and(|name| {
        [
            "explorer.exe",
            "ApplicationFrameHost.exe",
            "RuntimeBroker.exe",
            "ShellExperienceHost.exe",
            "StartMenuExperienceHost.exe",
            "dllhost.exe",
        ]
        .iter()
        .any(|host| name.eq_ignore_ascii_case(host))
    })
}

fn enumerate(
    own_pid: u32,
    desktops: Option<IVirtualDesktopManager>,
    tracked: &mut HashMap<u32, TrackedProcess>,
) -> Snapshot {
    let mut context = EnumContext {
        own_pid,
        desktops,
        windows: Vec::new(),
        handles: HashSet::new(),
        process_paths: HashMap::new(),
        process_app_ids: HashMap::new(),
        observed: HashMap::new(),
    };

    unsafe {
        let _ = EnumWindows(
            Some(enum_window_callback),
            LPARAM(&mut context as *mut EnumContext as isize),
        );

        let foreground = GetForegroundWindow().0 as isize;

        tracked.retain(|_, process| process.alive());
        for (pid, app) in context.observed {
            if let Some(process) = tracked.get_mut(&pid) {
                process.app = app;
                continue;
            }
            if tracked.len() >= 512 || !trackable(&app) {
                continue;
            }
            if let Ok(handle) = OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            ) {
                // Verify the executable through the very handle we retain.
                let mut buffer = vec![0u16; PROCESS_PATH_BUFFER];
                let mut length = buffer.len() as u32;
                let same = QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &mut length,
                )
                .is_ok()
                    && length > 0
                    && length as usize <= buffer.len()
                    && key_of(&PathBuf::from(OsString::from_wide(
                        &buffer[..length as usize],
                    ))) == key_of(&app.exe);
                let process = TrackedProcess { handle, app };
                if same && process.alive() {
                    tracked.insert(pid, process);
                }
            }
        }
        let mut background_apps: Vec<_> = tracked
            .values()
            .filter(|p| {
                !context.windows.iter().any(|w| {
                    w.matches_app(&p.app.exe)
                        || p.app
                            .app_id
                            .as_ref()
                            .is_some_and(|id| w.app_id.as_ref() == Some(id))
                })
            })
            .map(|p| p.app.clone())
            .collect();
        background_apps.sort_by(|a, b| {
            key_of(&a.exe)
                .cmp(&key_of(&b.exe))
                .then_with(|| a.app_id.cmp(&b.app_id))
                .then_with(|| a.monitor_handle.cmp(&b.monitor_handle))
        });
        background_apps.dedup_by(|a, b| a.exe == b.exe && a.app_id == b.app_id);
        Snapshot {
            windows: context.windows,
            foreground,
            background_apps,
        }
    }
}

/// Bounds only; never use GetWindowRect's offscreen minimized coordinates.
fn visible_motion_frame(hwnd: HWND) -> Option<[i32; 4]> {
    let mut rect = RECT::default();
    unsafe {
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(hwnd, &mut rect).ok()?;
        }
        // The state may have changed during the DWM query.
        if IsIconic(hwnd).as_bool() {
            return None;
        }
    }
    let width = i64::from(rect.right) - i64::from(rect.left);
    let height = i64::from(rect.bottom) - i64::from(rect.top);
    (width > 8 && height > 8 && width <= 32768 && height <= 32768).then_some([
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
    ])
}

fn motion_frame(window: &AppWindow) -> Option<[i32; 4]> {
    if !window.current_desktop || window.minimized || !super::shell::can_activate_window(window) {
        return None;
    }
    visible_motion_frame(HWND(window.hwnd as *mut c_void))
}

/// Re-check the HWND/process/thread and visibility without a compositor call
/// while waiting for a caption notification to become an actual state edge.
fn native_motion_state(identity: WindowIdentity) -> Option<bool> {
    let hwnd = HWND(identity.0 as *mut c_void);
    unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if thread == 0
            || thread != identity.2
            || pid != identity.1
            || !IsWindow(hwnd).as_bool()
            || !IsWindowVisible(hwnd).as_bool()
        {
            return None;
        }
        Some(IsIconic(hwnd).as_bool())
    }
}

/// Only confirmed transitions need to query compositor cloak and monitor
/// state. The rendering path validates the window again before exposing it.
fn native_motion_monitor(identity: WindowIdentity) -> Option<isize> {
    let hwnd = HWND(identity.0 as *mut c_void);
    unsafe {
        let mut cloak = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloak as *mut u32).cast(), 4).ok()?;
        if cloak != 0 {
            return None;
        }
        Some(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize)
    }
}

pub(crate) fn motion_still_current(transition: WindowTransition) -> bool {
    native_motion_state(transition.identity) == Some(transition.minimized)
}

impl MotionTracker {
    fn service(&mut self, rx: &mpsc::Receiver<NativeMotionHint>, bus: &Sender<Event>) {
        if !MOTION_TRACKING.load(std::sync::atomic::Ordering::Relaxed) {
            self.clear();
            for _ in 0..16 {
                if rx.try_recv().is_err() {
                    break;
                }
            }
            return;
        }
        let now = Instant::now();
        for _ in 0..16 {
            let Ok(hint) = rx.try_recv() else {
                break;
            };
            self.queue(hint, now);
        }
        let mut i = 0;
        let mut newest = None;
        while i < self.pending.len() {
            let hint = self.pending[i];
            if now.saturating_duration_since(hint.observed_at) > MOTION_HINT_TTL {
                self.pending.remove(i);
                continue;
            }
            if self
                .known
                .get(&hint.identity)
                .map_or(true, |record| record.minimized == hint.minimized)
            {
                self.pending.remove(i);
                continue;
            }
            let Some(minimized) = native_motion_state(hint.identity) else {
                self.pending.remove(i);
                continue;
            };
            if minimized != hint.minimized {
                // The hint retains its pre-minimize bounds until the actual
                // state is confirmed, or until its short deadline expires.
                i += 1;
                continue;
            }
            let Some(monitor) = native_motion_monitor(hint.identity) else {
                self.pending.remove(i);
                continue;
            };
            let monitor = if monitor != 0 {
                monitor
            } else {
                self.known.get(&hint.identity).map_or(0, |r| r.monitor)
            };
            let frame = if minimized {
                hint.visible_bounds
            } else {
                visible_motion_frame(HWND(hint.identity.0 as *mut c_void))
            };
            if !minimized && frame.is_none() {
                // Restore may still be laying out the actual window. Retry
                // only within the bounded native-event window.
                i += 1;
                continue;
            }
            self.pending.remove(i);
            if let Some(transition) = self.confirm(hint.identity, minimized, monitor, frame, now) {
                newest = Some(transition);
            }
        }
        // Show at most one flight for a burst (e.g. Show Desktop), while
        // remembering every confirmed state so none is replayed later.
        if let Some(transition) = newest {
            publish_motion(bus, transition);
        }
    }

    fn observe_snapshot(
        &mut self,
        snapshot: &Snapshot,
        previous: Option<&Snapshot>,
    ) -> Option<WindowTransition> {
        let now = Instant::now();
        let mut transition = None;
        // A single optional animation for a batch; prioritize the foreground.
        // No fresh per-window map allocation on ordinary title/Z-order changes.
        let mut candidates: Vec<_> = snapshot
            .windows
            .iter()
            .filter(|w| {
                w.current_desktop
                    && self
                        .known
                        .get(&WindowIdentity::from(*w))
                        .is_some_and(|r| r.minimized != w.minimized)
            })
            .take(MOTION_TRACK_LIMIT)
            .collect();
        candidates.sort_by_key(|w| {
            w.hwnd != snapshot.foreground && !previous.is_some_and(|old| old.foreground == w.hwnd)
        });
        for (index, window) in candidates.into_iter().enumerate() {
            let identity = WindowIdentity::from(window);
            // Enumeration may have been overtaken by a rapid reversal.
            if native_motion_state(identity) != Some(window.minimized) {
                continue;
            }
            if index >= MOTION_PENDING_LIMIT {
                // Large multi-window changes must not replay a sequence of
                // stale flights on future refreshes. Reconcile state only.
                if let Some(record) = self.known.get_mut(&identity) {
                    record.minimized = window.minimized;
                    if !window.minimized {
                        record.bounds = None;
                    }
                }
                continue;
            }
            if native_motion_monitor(identity).is_none() {
                continue;
            }
            let frame = if window.minimized {
                self.pending
                    .iter()
                    .find(|hint| hint.identity == identity && hint.minimized)
                    .and_then(|hint| hint.visible_bounds)
            } else {
                motion_frame(window)
            };
            if !window.minimized && frame.is_none() {
                continue;
            }
            if let Some(edge) = self.confirm(
                identity,
                window.minimized,
                window.monitor_handle,
                frame,
                now,
            ) {
                if transition.is_none() {
                    transition = Some(edge);
                }
            }
        }
        // Preserve the last known state after a priority notification if this
        // enumeration began before that notification changed the HWND.
        for record in self.known.values_mut() {
            record.seen = false;
        }
        for window in snapshot.windows.iter().filter(|w| w.current_desktop) {
            if let Some(record) = self.known.get_mut(&WindowIdentity::from(window)) {
                record.seen = true;
            }
        }
        self.known.retain(|_, record| record.seen);
        for window in snapshot
            .windows
            .iter()
            .filter(|w| w.current_desktop)
            .take(MOTION_TRACK_LIMIT)
        {
            let id = WindowIdentity::from(window);
            if self.known.len() >= MOTION_TRACK_LIMIT && !self.known.contains_key(&id) {
                continue;
            }
            let record = self.known.entry(id).or_insert_with(|| MotionRecord {
                minimized: window.minimized,
                bounds: None,
                monitor: window.monitor_handle,
                seen: true,
            });
            record.monitor = window.monitor_handle;
            if !window.minimized
                && !record.minimized
                && (window.hwnd == snapshot.foreground || record.bounds.is_none())
            {
                if let Some(bounds) = motion_frame(window) {
                    record.bounds = Some(bounds);
                }
            }
        }
        self.pending
            .retain(|hint| self.known.contains_key(&hint.identity));
        transition
    }
}

// ============================================================
// WINDOW CLASS
// ============================================================

unsafe fn window_class(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];

    let length = GetClassNameW(hwnd, &mut buffer);

    if length <= 0 {
        return String::new();
    }

    String::from_utf16_lossy(&buffer[..length as usize])
}

// ============================================================
// PROCESS IDENTIFICATION
// ============================================================

unsafe fn process_id(hwnd: HWND) -> u32 {
    let mut pid = 0u32;

    GetWindowThreadProcessId(hwnd, Some(&mut pid));

    pid
}

// ============================================================
// PROCESS EXECUTABLE PATH
// ============================================================

pub(super) unsafe fn executable_path(pid: u32) -> Option<PathBuf> {
    if pid == 0 {
        return None;
    }

    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;

    let mut buffer = vec![0u16; PROCESS_PATH_BUFFER];
    let mut length = buffer.len() as u32;

    let result = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(buffer.as_mut_ptr()),
        &mut length,
    );

    // Always close the process handle.
    let _ = CloseHandle(process);

    result.ok()?;

    if length == 0 || length as usize > buffer.len() {
        return None;
    }

    Some(PathBuf::from(OsString::from_wide(
        &buffer[..length as usize],
    )))
}

// Documented Win32 package query; classic applications without an application
// ID simply return no result. No elevated process rights are requested.
#[link(name = "kernel32")]
extern "system" {
    fn GetApplicationUserModelId(process: HANDLE, length: *mut u32, id: PWSTR) -> i32;
}
unsafe fn application_id(pid: u32) -> Option<String> {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buffer = [0u16; 512];
    let mut length = buffer.len() as u32;
    let result = GetApplicationUserModelId(process, &mut length, PWSTR(buffer.as_mut_ptr()));
    let _ = CloseHandle(process);
    if result != 0 || length < 2 || length as usize > buffer.len() {
        return None;
    }
    let value = String::from_utf16_lossy(&buffer[..length as usize - 1]).to_lowercase();
    (!value.is_empty()).then_some(value)
}

// ============================================================
// UWP / APPLICATION FRAME DETECTION
// ============================================================

struct ChildProcessContext {
    frame_pid: u32,
    discovered_pid: Option<u32>,
}

unsafe extern "system" fn child_window_callback(hwnd: HWND, parameter: LPARAM) -> BOOL {
    let context = &mut *(parameter.0 as *mut ChildProcessContext);

    if hwnd.0.is_null() {
        return BOOL(1);
    }

    let child_pid = process_id(hwnd);

    if child_pid != 0 && child_pid != context.frame_pid {
        context.discovered_pid = Some(child_pid);

        // Stop enumeration after finding a different process.
        return BOOL(0);
    }

    BOOL(1)
}

/// Resolves the application process behind ApplicationFrameWindow.
unsafe fn resolve_application_pid(hwnd: HWND, frame_pid: u32) -> u32 {
    let mut context = ChildProcessContext {
        frame_pid,
        discovered_pid: None,
    };

    let _ = EnumChildWindows(
        hwnd,
        Some(child_window_callback),
        LPARAM(&mut context as *mut ChildProcessContext as isize),
    );

    context.discovered_pid.unwrap_or(frame_pid)
}

/// Resolves a shell attention event to the same executable identity used by
/// the dock window list. No process memory or window contents are read.
pub(super) fn attention_key(hwnd: HWND) -> Option<String> {
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return None;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let hwnd = if root.0.is_null() { hwnd } else { root };
        let class = window_class(hwnd);
        if is_shell_class(&class) {
            return None;
        }
        let mut pid = process_id(hwnd);
        if class == "ApplicationFrameWindow" {
            pid = resolve_application_pid(hwnd, pid);
        }
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        executable_path(pid).map(|path| key_of(&path))
    }
}

// ============================================================
// CLOAKED WINDOW DETECTION
// ============================================================

unsafe fn cloak_flags(hwnd: HWND) -> u32 {
    let mut cloaked = 0u32;

    let result = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    );

    // Do not reject a window solely because DWM querying failed.
    if result.is_ok() {
        cloaked
    } else {
        0
    }
}

// ============================================================
// SHELL WINDOW FILTERING
// ============================================================

fn is_shell_class(class: &str) -> bool {
    matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Shell_NotifyIconOverflowWindow"
            | "NotifyIconOverflowWindow"
            | "Windows.UI.Core.CoreWindow"
    )
}

// ============================================================
// WINDOW TITLE
// ============================================================

pub(super) unsafe fn window_title(hwnd: HWND) -> Option<String> {
    let length = GetWindowTextLengthW(hwnd);

    if length <= 0 {
        return None;
    }

    let mut buffer = vec![0u16; length as usize + 1];

    let copied = GetWindowTextW(hwnd, &mut buffer);

    if copied <= 0 {
        return None;
    }

    let title = String::from_utf16_lossy(&buffer[..copied as usize])
        .trim()
        .to_string();

    if title.is_empty() {
        None
    } else {
        Some(title)
    }
}

// ============================================================
// ALT-TAB WINDOW FILTERING
// ============================================================

unsafe fn should_include_window(hwnd: HWND, other_desktop: bool) -> bool {
    if hwnd.0.is_null() {
        return false;
    }

    if !IsWindow(hwnd).as_bool() {
        return false;
    }

    if !IsWindowVisible(hwnd).as_bool() {
        return false;
    }

    // DWM_CLOAKED_SHELL (2) is expected when another virtual desktop is active.
    // Retain only confirmed off-desktop entries, not app/inherited cloaking.
    let flags = cloak_flags(hwnd);
    if flags != 0 && !(other_desktop && flags == 2) {
        return false;
    }

    let extended_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;

    let is_app_window = extended_style & WS_EX_APPWINDOW.0 != 0;
    let is_tool_window = extended_style & WS_EX_TOOLWINDOW.0 != 0;

    // Tool windows are not normally shown in Alt-Tab.
    if is_tool_window && !is_app_window {
        return false;
    }

    // Owned popup windows are generally excluded unless explicitly
    // marked as application windows.
    let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();

    !(!owner.0.is_null() && !is_app_window)
}

// ============================================================
// ENUMWINDOWS CALLBACK
// ============================================================

unsafe extern "system" fn enum_window_callback(hwnd: HWND, parameter: LPARAM) -> BOOL {
    let context = &mut *(parameter.0 as *mut EnumContext);

    // Query only shell-cloaked candidates, avoiding a COM call for ordinary windows.
    let other_desktop = cloak_flags(hwnd) == 2
        && context
            .desktops
            .as_ref()
            .and_then(|manager| manager.IsWindowOnCurrentVirtualDesktop(hwnd).ok())
            .is_some_and(|current| !current.as_bool());
    if !should_include_window(hwnd, other_desktop) {
        return BOOL(1);
    }

    let handle = hwnd.0 as isize;

    // Prevent duplicate entries.
    if !context.handles.insert(handle) {
        return BOOL(1);
    }

    let mut owner_pid = 0;
    let owner_thread = GetWindowThreadProcessId(hwnd, Some(&mut owner_pid));
    let mut pid = owner_pid;

    if owner_thread == 0 || pid == 0 || pid == context.own_pid {
        return BOOL(1);
    }

    let class = window_class(hwnd);

    if is_shell_class(&class) {
        return BOOL(1);
    }
    let Some(title) = window_title(hwnd) else {
        return BOOL(1);
    };

    // Resolve UWP application process where possible.
    if class == "ApplicationFrameWindow" {
        pid = resolve_application_pid(hwnd, pid);
    }

    if pid == 0 || pid == context.own_pid {
        return BOOL(1);
    }

    let Some(exe) = context
        .process_paths
        .entry(pid)
        .or_insert_with(|| executable_path(pid))
        .clone()
    else {
        return BOOL(1);
    };

    let minimized = IsIconic(hwnd).as_bool();

    let app_id = context
        .process_app_ids
        .entry(pid)
        .or_insert_with(|| application_id(pid))
        .clone();
    let monitor_handle = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
    context
        .observed
        .entry(pid)
        .or_insert_with(|| BackgroundApp {
            exe: exe.clone(),
            app_id: app_id.clone(),
            monitor_handle,
        });
    context.windows.push(AppWindow {
        hwnd: handle,
        owner_pid,
        owner_thread,
        monitor_handle,
        current_desktop: !other_desktop,
        title,
        exe,
        app_id,
        minimized,
    });

    // Continue enumerating.
    BOOL(1)
}
#[cfg(test)]
mod motion_tests {
    use super::*;

    fn record(minimized: bool, bounds: Option<[i32; 4]>) -> MotionRecord {
        MotionRecord {
            minimized,
            bounds,
            monitor: 3,
            seen: true,
        }
    }

    #[test]
    fn native_motion_confirmations_are_one_shot_and_reversible() {
        let now = Instant::now();
        let id = WindowIdentity(10, 20, 30);
        let mut tracker = MotionTracker::default();
        let original = [-600, 100, 500, 800];
        let moved = [-400, 50, 800, 900];
        tracker.known.insert(id, record(false, Some(original)));
        // A repeated visible state (title changes, maximize, refresh) is not
        // a minimize event. The real minimize uses the newest valid frame.
        assert!(tracker.confirm(id, false, 3, Some(original), now).is_none());
        let min = tracker.confirm(id, true, 3, Some(moved), now).unwrap();
        assert!(min.minimized);
        assert_eq!(min.bounds, moved);
        assert!(tracker.confirm(id, true, 3, None, now).is_none());
        let restored = [0, 0, 1920, 1040];
        let back = tracker
            .confirm(id, false, 4, Some(restored), now + MOTION_RETRY)
            .unwrap();
        assert!(!back.minimized);
        assert_eq!(back.bounds, restored);
        assert_eq!(back.monitor, 4);
        assert!(tracker
            .confirm(id, false, 4, Some(restored), now + MOTION_RETRY)
            .is_none());
        // An unknown/reused native handle must not produce feedback.
        assert!(tracker
            .confirm(WindowIdentity(10, 99, 30), true, 3, Some(original), now)
            .is_none());
        assert!(tracker.confirm(id, true, 4, None, now).is_some());
        // Never use stale bounds as the destination of a restore.
        assert!(tracker.confirm(id, false, 4, None, now).is_none());
    }

    #[test]
    fn native_motion_hints_preserve_geometry_and_expire() {
        let now = Instant::now();
        let id = WindowIdentity(10, 20, 30);
        let mut tracker = MotionTracker::default();
        tracker.known.insert(id, record(false, None));
        let bounds = [5, 10, 500, 600];
        let first = NativeMotionHint {
            identity: id,
            minimized: true,
            observed_at: now,
            visible_bounds: Some(bounds),
        };
        tracker.queue(first, now);
        let later = now + MOTION_RETRY;
        tracker.queue(
            NativeMotionHint {
                observed_at: later,
                visible_bounds: None,
                ..first
            },
            later,
        );
        assert_eq!(tracker.pending.len(), 1);
        assert_eq!(tracker.pending[0].visible_bounds, Some(bounds));
        assert_eq!(tracker.pending[0].observed_at, now);
        tracker.queue(
            NativeMotionHint {
                minimized: false,
                observed_at: later,
                visible_bounds: None,
                ..first
            },
            later,
        );
        assert_eq!(tracker.pending.len(), 1);
        assert!(!tracker.pending[0].minimized);
        tracker.clear();
        tracker.known.insert(id, record(false, None));
        tracker.queue(first, now + MOTION_HINT_TTL + MOTION_RETRY);
        assert!(tracker.pending.is_empty());
        for index in 0..30 {
            let identity = WindowIdentity(100 + index, 20, 30);
            tracker.known.insert(identity, record(false, None));
            tracker.queue(NativeMotionHint { identity, ..first }, now);
        }
        assert_eq!(tracker.pending.len(), MOTION_PENDING_LIMIT);
    }
}
