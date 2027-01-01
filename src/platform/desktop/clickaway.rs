//! Click-away handling. The mouse hook is installed ONLY while a flyout is open;
//! it observes button-down coordinates to dismiss the flyout and never stores input.
use crate::bus::Event;
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        OnceLock,
    },
};
use tokio::sync::broadcast::Sender;
use windows::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};

static DOCK: AtomicIsize = AtomicIsize::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static HUB: AtomicIsize = AtomicIsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
static TX: OnceLock<Sender<Event>> = OnceLock::new();
const SYNC_HOOK: u32 = WM_APP + 0x42;

pub fn set_dock(h: HWND) {
    DOCK.store(h.0 as isize, Ordering::Relaxed);
}
fn sync_hook() {
    let id = THREAD.load(Ordering::Acquire);
    if id != 0 {
        unsafe {
            let _ = PostThreadMessageW(id, SYNC_HOOK, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn set_active(on: bool) {
    if ACTIVE.swap(on, Ordering::AcqRel) != on {
        sync_hook();
    }
}

/// Reuse the existing transient click-away hook for the TopBar popup. No
/// mouse hook remains installed solely for an idle Activity Hub.
pub fn set_hub(h: Option<HWND>) {
    let candidate = h.map_or(0, |h| h.0 as isize);
    // This is called from the rendering path. Validate only a new handle,
    // and validate again on an actual button-down before emitting an event.
    if HUB.load(Ordering::Acquire) == candidate {
        return;
    }
    let value = h
        .filter(|h| {
            let mut pid = 0;
            // SAFETY: this is a borrowed HWND, used only to query its owner.
            (unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) != 0 })
                && pid == std::process::id()
        })
        .map_or(0, |h| h.0 as isize);
    if HUB.swap(value, Ordering::AcqRel) != value {
        sync_hook();
    }
}

fn needed() -> bool {
    ACTIVE.load(Ordering::Acquire) || HUB.load(Ordering::Acquire) != 0
}

unsafe extern "system" fn proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && l.0 != 0 && needed() {
        let m = w.0 as u32;
        if m == WM_LBUTTONDOWN || m == WM_RBUTTONDOWN || m == WM_MBUTTONDOWN {
            let s = &*(l.0 as *const MSLLHOOKSTRUCT);
            let h = HWND(DOCK.load(Ordering::Relaxed) as *mut c_void);
            let target = WindowFromPoint(s.pt);
            if ACTIVE.load(Ordering::Relaxed) && target != h && GetAncestor(target, GA_ROOT) != h {
                if let Some(tx) = TX.get() {
                    let _ = tx.send(Event::ClickAway);
                }
            }
            let hub = HUB.load(Ordering::Relaxed);
            if hub != 0 {
                let mut owner = 0;
                let valid = GetWindowThreadProcessId(HWND(hub as *mut c_void), Some(&mut owner))
                    != 0
                    && owner == std::process::id();
                if !valid {
                    // A closing/recycled handle cannot keep the global
                    // hook installed or dismiss a different app's window.
                    if HUB
                        .compare_exchange(hub, 0, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                    {
                        sync_hook();
                    }
                } else if !target.0.is_null() {
                    let mut pid = 0;
                    let known = GetWindowThreadProcessId(target, Some(&mut pid)) != 0;
                    // Our own windows and permission dialogs receive their
                    // normal click without emitting a click-away event.
                    if known && pid != std::process::id() {
                        if let Some(tx) = TX.get() {
                            let _ = tx.send(Event::HubClickAway(hub));
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}

pub fn spawn(tx: Sender<Event>) {
    let _ = TX.set(tx);
    std::thread::spawn(|| unsafe {
        let mut msg = MSG::default();
        // Create the queue before publishing the thread ID.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Ordering::Release);
        let mut hook: Option<HHOOK> = None;
        loop {
            if needed() && hook.is_none() {
                let module = GetModuleHandleW(None)
                    .ok()
                    .map(|h| HINSTANCE(h.0))
                    .unwrap_or_default();
                hook = SetWindowsHookExW(WH_MOUSE_LL, Some(proc), module, 0).ok();
            } else if !needed() {
                if let Some(h) = hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                break;
            }
            if msg.message != SYNC_HOOK {
                DispatchMessageW(&msg);
            }
        }
        if let Some(h) = hook {
            let _ = UnhookWindowsHookEx(h);
        }
        THREAD.store(0, Ordering::Release);
    });
}
