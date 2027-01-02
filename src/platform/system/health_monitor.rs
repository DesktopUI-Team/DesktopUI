//! Low-frequency local watchdog; user input inactivity is not a UI freeze.
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant},
};
static COMPLETE: AtomicU64 = AtomicU64::new(0);
static RECOVER: AtomicBool = AtomicBool::new(false);
static MISSED: AtomicU64 = AtomicU64::new(0);
static EXIT_ALLOWED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static MODAL: AtomicU64 = AtomicU64::new(0);
pub(crate) struct Modal;
pub(crate) fn modal() -> Modal {
    MODAL.fetch_add(1, Ordering::AcqRel);
    Modal
}
impl Drop for Modal {
    fn drop(&mut self) {
        MODAL.fetch_sub(1, Ordering::AcqRel);
        completed();
    }
}

pub(crate) fn completed() {
    COMPLETE.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn take_recovery() -> bool {
    RECOVER.swap(false, Ordering::AcqRel)
}
pub(crate) fn missed() -> u64 {
    MISSED.load(Ordering::Relaxed)
}
pub(crate) fn allow_exit(allowed: bool) {
    EXIT_ALLOWED.store(allowed, Ordering::Release);
}
pub(crate) fn start(ctx: eframe::egui::Context, hwnd: isize) {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        // A sleeping renderer is healthy until a requested repaint fails.
        // Only one wake is requested in each sample, never a render loop.
        let interval = Duration::from_secs(15);
        let mut previous = COMPLETE.load(Ordering::Acquire);
        let mut missed = 0u64;
        let mut probe = false;
        let mut announced_armed = false;
        loop {
            let modal = MODAL.load(Ordering::Acquire) > 0;
            let armed = EXIT_ALLOWED.load(Ordering::Acquire) && !modal;
            if armed || announced_armed {
                let sent = super::taskbar::heartbeat(armed, hwnd, COMPLETE.load(Ordering::Acquire));
                // Retry disarming if the bounded pipe queue was full.
                // Remember an attempted arm even if this particular pulse fails.
                if armed || sent {
                    announced_armed = armed;
                }
            }
            let before = Instant::now();
            let wall = std::time::SystemTime::now();
            std::thread::sleep(interval);
            let current = COMPLETE.load(Ordering::Acquire);
            let delayed = before.elapsed() > interval + Duration::from_secs(10)
                || std::time::SystemTime::now()
                    .duration_since(wall)
                    .map_or(true, |gap| gap > interval + Duration::from_secs(10));
            let visible = unsafe {
                use windows::Win32::{
                    Foundation::HWND,
                    UI::WindowsAndMessaging::{IsIconic, IsWindowVisible},
                };
                let window = HWND(hwnd as *mut _);
                IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool()
            };
            if !visible
                || modal
                || MODAL.load(Ordering::Acquire) > 0
                || delayed
                || current != previous
            {
                missed = 0;
                probe = false;
            } else if probe {
                missed = missed.saturating_add(1);
            }
            let idle = current == previous;
            previous = current;
            MISSED.store(missed, Ordering::Release);
            if visible
                && !modal
                && MODAL.load(Ordering::Acquire) == 0
                && !delayed
                && idle
                && current == COMPLETE.load(Ordering::Acquire)
            {
                ctx.request_repaint();
                probe = true;
            }
            if missed >= 2 {
                RECOVER.store(true, Ordering::Release);
                ctx.request_repaint();
            }
            // The separate watcher corroborates a true native freeze. For an
            // egui-only stall, the existing self-exit is also opt-in, and is
            // prohibited until an independent recovery watcher accepts a pulse.
            if missed >= 4
                && EXIT_ALLOWED.load(Ordering::Acquire)
                && MODAL.load(Ordering::Acquire) == 0
                && current == COMPLETE.load(Ordering::Acquire)
                && super::taskbar::probe_failed(
                    windows::Win32::Foundation::HWND(hwnd as *mut _),
                    std::process::id(),
                )
                && EXIT_ALLOWED.load(Ordering::Acquire)
                && MODAL.load(Ordering::Acquire) == 0
                && current == COMPLETE.load(Ordering::Acquire)
                && super::taskbar::heartbeat(true, hwnd, current)
            {
                tracing::warn!(
                    "DesktopUI failed four requested repaint probes; exiting for recovery"
                );
                std::process::exit(70);
            }
        }
    });
}
