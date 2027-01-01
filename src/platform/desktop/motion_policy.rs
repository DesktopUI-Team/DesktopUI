//! Optional session-only replacement of Windows minimize/restore animation.
//! No registry edits, no SPIF_UPDATEINIFILE, no process injection. All normal
//! changes are made on the existing window worker, never the frame loop.
use crate::{bus::Event, protected_storage as storage};
use anyhow::{ensure, Context, Result};
use std::{
    ffi::c_void,
    mem::size_of,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::broadcast::Sender;
use windows::Win32::{
    Foundation::HANDLE,
    System::RemoteDesktop::{ProcessIdToSessionId, WTSSessionInfo, WTSINFOW},
};

// Documented ANIMATIONINFO/SPI_GETANIMATION/SPI_SETANIMATION ABI.
const SPI_GETANIMATION: u32 = 0x0048;
const SPI_SETANIMATION: u32 = 0x0049;
#[repr(C)]
struct AnimationInfo {
    size: u32,
    minimize: i32,
}
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, flags: u32) -> i32;
}
// Use the local session's real logon time, not a guessed boot timestamp.
// A journal from another sign-in cannot change the current preference.
#[link(name = "wtsapi32")]
extern "system" {
    fn WTSQuerySessionInformationW(
        server: HANDLE,
        session: u32,
        class: i32,
        buffer: *mut *mut c_void,
        bytes: *mut u32,
    ) -> i32;
    fn WTSFreeMemory(buffer: *mut c_void);
}

const CONSENT: u8 = 1;
const ACTIVE: u8 = 2;
const CHECK_INTERVAL: Duration = Duration::from_secs(2);
const OFF: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;
const PAUSED: u8 = 3;
const BLOCKED: u8 = 4;
static REQUEST: AtomicU8 = AtomicU8::new(0);
static STATUS: AtomicU8 = AtomicU8::new(OFF);
static STOPPED: AtomicBool = AtomicBool::new(false);
static PREVIEW_FAILED: AtomicBool = AtomicBool::new(false);

struct State {
    request: u8,
    checked: Option<Instant>,
    owned: bool,
    confirmed: bool,
    discard_only: bool,
    blocked: bool,
}
static STATE: Mutex<State> = Mutex::new(State {
    request: 0,
    checked: None,
    owned: false,
    confirmed: false,
    discard_only: false,
    blocked: false,
});

fn session_id() -> Result<u32> {
    let mut id = 0;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut id) }?;
    ensure!(id != 0, "Interactive Windows session unavailable");
    Ok(id)
}

fn journal_path(id: u32) -> PathBuf {
    crate::settings::dir().join(format!("window-motion-session-{id}.txt"))
}

fn logon_stamp(id: u32) -> Result<i64> {
    let mut buffer: *mut c_void = std::ptr::null_mut();
    let mut bytes = 0;
    // SAFETY: WTS owns this allocation; only read the documented structure
    // after checking its size, then always release the returned allocation.
    unsafe {
        let ok = WTSQuerySessionInformationW(
            HANDLE::default(),
            id,
            WTSSessionInfo.0,
            &mut buffer,
            &mut bytes,
        );
        let stamp = if ok != 0 && !buffer.is_null() && bytes as usize >= size_of::<WTSINFOW>() {
            let info = &*(buffer.cast::<WTSINFOW>());
            (info.SessionId == id && info.LogonTime > 0).then_some(info.LogonTime)
        } else {
            None
        };
        if !buffer.is_null() {
            WTSFreeMemory(buffer);
        }
        stamp.context("Could not verify the current Windows logon session")
    }
}

fn native_enabled() -> Result<bool> {
    let size = size_of::<AnimationInfo>() as u32;
    let mut info = AnimationInfo { size, minimize: 0 };
    // SAFETY: the repr(C) structure matches ANIMATIONINFO and is writable.
    ensure!(
        unsafe {
            SystemParametersInfoW(
                SPI_GETANIMATION,
                size,
                (&mut info as *mut AnimationInfo).cast(),
                0,
            )
        } != 0,
        "Windows did not return the minimize/restore animation preference"
    );
    Ok(info.minimize != 0)
}

fn set_native(enabled: bool) -> Result<()> {
    let size = size_of::<AnimationInfo>() as u32;
    let mut info = AnimationInfo {
        size,
        minimize: if enabled { 1 } else { 0 },
    };
    // Flags deliberately remain zero: do not persist a change to the profile
    // or broadcast a setting change to unrelated applications.
    ensure!(
        unsafe {
            SystemParametersInfoW(
                SPI_SETANIMATION,
                size,
                (&mut info as *mut AnimationInfo).cast(),
                0,
            )
        } != 0,
        "Windows did not accept the temporary minimize/restore setting"
    );
    ensure!(
        native_enabled()? == enabled,
        "Windows did not confirm the animation setting"
    );
    Ok(())
}

fn remove_journal(path: &std::path::Path) -> Result<()> {
    match storage::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// A journal is written only when the original native preference was on.
/// The only permitted recovery is turning that one temporary preference back
/// on, and only within the same interactive logon.
fn decode_journal(raw: &str) -> Result<i64> {
    let mut parts = raw.split_whitespace();
    ensure!(
        parts.next() == Some("v1"),
        "Invalid window-animation recovery journal"
    );
    let stamp: i64 = parts.next().context("Missing logon time")?.parse()?;
    ensure!(
        stamp > 0 && parts.next().is_none(),
        "Invalid window-animation recovery journal"
    );
    Ok(stamp)
}

fn restore_journal() -> Result<()> {
    let id = session_id()?;
    let path = journal_path(id);
    let raw = match storage::read_text(&path, 64) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let original_logon = decode_journal(&raw)?;
    if original_logon != logon_stamp(id)? {
        // The original setting was never written to the user profile. Never
        // carry an old session's recovery intent into a new sign-in.
        return remove_journal(&path);
    }
    if !native_enabled()? {
        set_native(true)?;
    }
    remove_journal(&path)
}

fn release(state: &mut State) -> Result<()> {
    if state.discard_only {
        remove_journal(&journal_path(session_id()?))?;
    } else {
        restore_journal()?;
    }
    state.owned = false;
    state.confirmed = false;
    state.discard_only = false;
    Ok(())
}

pub(crate) fn recover() -> Result<()> {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    release(&mut state)
}

pub(crate) fn stop() {
    STOPPED.store(true, Ordering::Release);
    REQUEST.store(0, Ordering::Release);
    STATUS.store(OFF, Ordering::Release);
}

pub(crate) fn shutdown() -> Result<()> {
    stop();
    recover()
}

/// A UI preference change only updates an atomic and signals the existing
/// worker. No SPI, storage, or process creation happens on the render thread.
pub(crate) fn request(consent: bool, active: bool) {
    if STOPPED.load(Ordering::Acquire) {
        return;
    }
    if !consent {
        PREVIEW_FAILED.store(false, Ordering::Release);
    }
    let next = u8::from(consent) | (u8::from(consent && active) << 1);
    if REQUEST.load(Ordering::Acquire) != next {
        STATUS.store(
            if !consent {
                OFF
            } else if active {
                WAITING
            } else {
                PAUSED
            },
            Ordering::Release,
        );
        REQUEST.store(next, Ordering::Release);
        super::winwatch::wake_motion_policy();
    }
}

pub(crate) fn exclusive_ready() -> bool {
    REQUEST.load(Ordering::Acquire) & ACTIVE != 0
        && STATUS.load(Ordering::Acquire) == READY
        && !PREVIEW_FAILED.load(Ordering::Acquire)
        && !STOPPED.load(Ordering::Acquire)
}
pub(crate) fn preview_allowed() -> bool {
    !STOPPED.load(Ordering::Acquire)
        && (REQUEST.load(Ordering::Acquire) & CONSENT == 0 || exclusive_ready())
}

/// A compositor failure requests release on the existing worker. Do not
/// retry or overwrite the system preference in the middle of a flight.
pub(crate) fn preview_failed() {
    if REQUEST.load(Ordering::Acquire) & CONSENT != 0
        && !PREVIEW_FAILED.swap(true, Ordering::AcqRel)
    {
        super::winwatch::wake_motion_policy();
        super::winwatch::request_motion_repaint();
    }
}

fn set_status(status: u8) {
    if STATUS.swap(status, Ordering::AcqRel) != status {
        super::winwatch::request_motion_repaint();
    }
}

pub(crate) fn status_text() -> &'static str {
    match STATUS.load(Ordering::Acquire) {
        READY => "Active · Windows minimize/restore animation is off for this session.",
        BLOCKED => "Not active · Preview or Windows recovery unavailable, or preference changed outside DesktopUI. Turn this option off and on to retry.",
        PAUSED => "Paused by current animation or desktop preferences.",
        _ => "Waiting for Windows confirmation.",
    }
}

fn apply_override(state: &mut State) -> Result<()> {
    // Never capture a second original setting over an unresolved journal.
    restore_journal()?;
    if !native_enabled()? {
        // Windows was already configured this way: no write or recovery lease.
        state.confirmed = true;
        return Ok(());
    }
    let id = session_id()?;
    let stamp = logon_stamp(id)?;
    let path = journal_path(id);
    // Require the existing out-of-process recovery watcher before changing
    // a preference, even in floating dock mode.
    super::taskbar::start_watcher()?;
    storage::write_new(&path, format!("v1 {stamp}\n").as_bytes())?;
    state.owned = true;
    if !native_enabled()? {
        // An external change raced setup. It is not our setting to restore.
        state.discard_only = true;
        release(state)?;
        state.confirmed = true;
        return Ok(());
    }
    set_native(false)?;
    state.confirmed = true;
    Ok(())
}

fn block(state: &mut State, bus: &Sender<Event>, message: String) {
    let first = !state.blocked;
    state.blocked = true;
    state.confirmed = false;
    set_status(BLOCKED);
    if first {
        tracing::warn!("{message}");
        let _ = bus.send(Event::Notice(message));
    }
}

/// Run on the existing watcher, at most once per interval while unchanged.
/// Confirmed native edges may also ask for one cheap SPI read immediately.
pub(crate) fn service(bus: &Sender<Event>, verify_edge: bool) {
    let requested = if STOPPED.load(Ordering::Acquire) {
        0
    } else {
        REQUEST.load(Ordering::Acquire)
    };
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let previous_request = state.request;
    let changed = requested != previous_request;
    if !changed && !state.owned && requested & ACTIVE == 0 {
        return;
    }
    let now = Instant::now();
    let due = state.checked.map_or(true, |at| {
        now.saturating_duration_since(at) >= CHECK_INTERVAL
    });
    let failed = requested & CONSENT != 0 && PREVIEW_FAILED.load(Ordering::Acquire);
    if !changed && !due && !verify_edge && !(failed && !state.blocked) {
        return;
    }
    if due || changed {
        state.checked = Some(now);
    }
    state.request = requested;
    if changed && (requested & CONSENT == 0 || (previous_request & CONSENT == 0 && !state.owned)) {
        state.blocked = false;
    }
    if failed && !state.blocked {
        block(&mut state, bus, "Window preview unavailable; DesktopUI is restoring the native animation preference. Toggle replacement off and on to retry.".into());
    }
    if requested & ACTIVE == 0 || state.blocked {
        if state.owned {
            match release(&mut state) {
                Ok(()) => {}
                Err(err) => {
                    block(
                        &mut state,
                        bus,
                        format!("Windows animation restoration is pending: {err}"),
                    );
                    return;
                }
            }
        }
        state.confirmed = false;
        set_status(if requested & CONSENT == 0 {
            OFF
        } else if state.blocked {
            BLOCKED
        } else {
            PAUSED
        });
        return;
    }

    if state.confirmed {
        // Do not repeatedly overwrite a Windows preference the user changed.
        match native_enabled() {
            Ok(false) => {
                if state.owned && (due || changed) {
                    if let Err(err) = super::taskbar::start_watcher() {
                        let _ = release(&mut state);
                        block(
                            &mut state,
                            bus,
                            format!("Windows animation recovery unavailable: {err}"),
                        );
                        return;
                    }
                }
                if REQUEST.load(Ordering::Acquire) == requested && !STOPPED.load(Ordering::Acquire)
                {
                    set_status(READY);
                }
            }
            Ok(true) => {
                // The current value is already the original enabled value.
                // Drop our lease instead of fighting the user.
                if state.owned {
                    state.discard_only = true;
                    let _ = release(&mut state);
                }
                block(&mut state, bus, "Windows restored its minimize/restore animation. DesktopUI stopped replacing it.".into());
            }
            Err(err) => {
                if state.owned {
                    let _ = release(&mut state);
                }
                block(
                    &mut state,
                    bus,
                    format!("Could not verify Windows minimize/restore animation: {err}"),
                );
            }
        }
        return;
    }
    // Never change the policy for the first time in response to an edge: a
    // native animation may already be under way. Let the worker arm it first.
    if verify_edge {
        return;
    }
    match apply_override(&mut state) {
        Ok(()) => {
            if REQUEST.load(Ordering::Acquire) == requested && !STOPPED.load(Ordering::Acquire) {
                set_status(READY);
            } else if state.owned {
                let _ = release(&mut state);
            }
        }
        Err(err) => {
            if state.owned {
                let _ = release(&mut state);
            }
            block(
                &mut state,
                bus,
                format!(
                    "DesktopUI could not safely replace Windows minimize/restore animation: {err}"
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_recovery_journal_only_accepts_positive_logon_identity() {
        assert_eq!(
            decode_journal("v1 133700000000000000\n").unwrap(),
            133700000000000000
        );
        for raw in ["", "v2 1", "v1 0", "v1 -42", "v1 1 off", "v1 1 2", "v1 x"] {
            assert!(decode_journal(raw).is_err(), "{raw:?}");
        }
    }
}
