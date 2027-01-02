//! Reversible replacement using the Windows AppBar API and optional window visibility guard.
//! Never kill Explorer or rewrite its private Taskband/registry data.
use crate::protected_storage as storage;
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::{Read, Write},
    os::windows::ffi::OsStringExt,
    os::windows::process::CommandExt,
    process::{Child, Stdio},
    sync::{mpsc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

struct Watcher {
    child: Child,
    heartbeat: mpsc::SyncSender<[u8; 17]>,
}
static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);
const HEALTH_INTERVAL: Duration = Duration::from_secs(15);
const HEALTH_MISSES: u8 = 4;
static RESTORE_LOCK: Mutex<()> = Mutex::new(());
static HIDE_BUDGET: OnceLock<Mutex<crate::write_budget::Window>> = OnceLock::new();

fn flag() -> std::path::PathBuf {
    crate::settings::dir().join("taskbar_original_state.txt")
}

pub fn shell_handle() -> Option<isize> {
    unsafe {
        FindWindowW(w!("Shell_TrayWnd"), None)
            .ok()
            .filter(|h| !h.0.is_null())
            .map(|h| h.0 as isize)
    }
}

fn abd() -> Result<APPBARDATA> {
    let h =
        shell_handle().context("Windows taskbar is not available (Explorer may be restarting)")?;
    Ok(APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: HWND(h as *mut _),
        ..Default::default()
    })
}

fn get_state() -> Result<u32> {
    let mut a = abd()?;
    Ok(unsafe { SHAppBarMessage(ABM_GETSTATE, &mut a) as u32 })
}

fn set_state(s: u32) -> Result<()> {
    let mut a = abd()?;
    ensure!(
        super::taskbar_visibility::verified_shell_taskbar(a.hWnd)?,
        "Native Windows taskbar identity could not be confirmed"
    );
    a.lParam = LPARAM(s as isize);
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut a);
    }
    Ok(())
}

pub fn is_auto_hidden() -> Option<bool> {
    get_state().ok().map(|s| s & ABS_AUTOHIDE != 0)
}

fn wait_for_autohide(expected: bool) -> bool {
    for _ in 0..15 {
        if is_auto_hidden() == Some(expected) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    false
}

pub(crate) fn start_watcher() -> Result<()> {
    let mut watcher = WATCHER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(state) = watcher.as_mut() {
        if state.child.try_wait()?.is_none() {
            return Ok(());
        }
    }
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .arg("--watch-taskbar")
        .arg(std::process::id().to_string())
        .arg("--health-pipe")
        .stdin(Stdio::piped())
        .creation_flags(0x08000000)
        .spawn()?;
    let Some(mut pipe) = child.stdin.take() else {
        // The child still waits for crash recovery. Do not arm freeze exit.
        anyhow::bail!("Recovery watcher heartbeat unavailable");
    };
    let (heartbeat, incoming) = mpsc::sync_channel::<[u8; 17]>(1);
    // Never write a blocking pipe while holding the desktop recovery lock.
    // Only this small bounded sender thread can be blocked by a stalled child.
    std::thread::spawn(move || {
        while let Ok(frame) = incoming.recv() {
            if pipe.write_all(&frame).is_err() {
                break;
            }
        }
    });
    ensure!(
        child.try_wait()?.is_none(),
        "Recovery watcher exited before integration could be armed"
    );
    *watcher = Some(Watcher { child, heartbeat });
    Ok(())
}

pub(crate) fn heartbeat(armed: bool, hwnd: isize, completed: u64) -> bool {
    if armed && start_watcher().is_err() {
        return false;
    }
    let watcher = WATCHER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(watcher) = watcher.as_ref() else {
        return !armed;
    };
    let mut frame = [0u8; 17];
    frame[0] = u8::from(armed);
    frame[1..9].copy_from_slice(&(hwnd as i64).to_le_bytes());
    frame[9..17].copy_from_slice(&completed.to_le_bytes());
    watcher.heartbeat.try_send(frame).is_ok()
}

fn same_executable(parent: HANDLE, pid: u32) -> bool {
    use windows::{core::PWSTR, Win32::System::RemoteDesktop::ProcessIdToSessionId};
    let (mut ours, mut theirs) = (0, 0);
    // Only an original same-session DesktopUI process may be stopped.
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut ours) }.is_err()
        || unsafe { ProcessIdToSessionId(pid, &mut theirs) }.is_err()
        || ours != theirs
        || ours == 0
        || pid == std::process::id()
    {
        return false;
    }
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    let queried = unsafe {
        QueryFullProcessImageNameW(
            parent,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    queried.is_ok()
        && length > 0
        && length as usize <= buffer.len()
        && std::env::current_exe().is_ok_and(|exe| {
            crate::types::key_of(&exe)
                == crate::types::key_of(&std::path::PathBuf::from(std::ffi::OsString::from_wide(
                    &buffer[..length as usize],
                )))
        })
}

pub(crate) fn probe_failed(hwnd: HWND, pid: u32) -> bool {
    let mut owner = 0;
    // SAFETY: WM_NULL carries no pointers. Confirm ownership before a bounded
    // cross-process probe. Access errors and destroyed windows are not hangs.
    unsafe {
        if hwnd.0.is_null() || GetWindowThreadProcessId(hwnd, Some(&mut owner)) == 0 || owner != pid
        {
            return false;
        }
        SetLastError(ERROR_SUCCESS);
        let at = Instant::now();
        let result = SendMessageTimeoutW(
            hwnd,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            1000,
            None,
        );
        let error = GetLastError();
        result.0 == 0
            && (error == ERROR_TIMEOUT
                || (error == ERROR_SUCCESS && at.elapsed() >= Duration::from_millis(900)))
    }
}

fn freeze_evidence(misses: u8, interrupted: bool, failed_probe: bool) -> u8 {
    if interrupted || !failed_probe {
        0
    } else {
        misses.saturating_add(1)
    }
}

#[test]
fn freeze_evidence_requires_consecutive_failed_probes() {
    assert_eq!(freeze_evidence(3, false, true), HEALTH_MISSES);
    assert_eq!(freeze_evidence(3, true, true), 0);
    assert_eq!(freeze_evidence(3, false, false), 0);
    assert_eq!(freeze_evidence(0, false, true), 1);
}

/// Out-of-process corroboration: repeated, actual non-responsive HWND probes
/// and an unchanged UI completion counter. The latest opt-in comes only
/// through the child pipe. Never terminate an unrelated application.
fn watch_health(parent: HANDLE, pid: u32) {
    let (tx, rx) = mpsc::sync_channel::<[u8; 17]>(1);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let mut frame = [0u8; 17];
        while input.read_exact(&mut frame).is_ok() {
            if tx.send(frame).is_err() {
                break;
            }
        }
    });
    let mut last: Option<(isize, u64)> = None;
    let mut misses = 0u8;
    let mut next = Instant::now() + HEALTH_INTERVAL;
    let mut wall = std::time::SystemTime::now();
    loop {
        if unsafe { WaitForSingleObject(parent, 0) } != WAIT_TIMEOUT {
            return;
        }
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(frame) => {
                let hwnd = i64::from_le_bytes(frame[1..9].try_into().unwrap_or_default()) as isize;
                let count = u64::from_le_bytes(frame[9..17].try_into().unwrap_or_default());
                let current = (frame[0] == 1 && hwnd != 0).then_some((hwnd, count));
                if current != last {
                    misses = 0;
                }
                last = current;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // A broken control channel is not consent to terminate.
                unsafe {
                    let _ = WaitForSingleObject(parent, INFINITE);
                }
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        if now < next {
            continue;
        }
        let new_wall = std::time::SystemTime::now();
        let delayed = now.saturating_duration_since(next) > Duration::from_secs(10)
            || new_wall
                .duration_since(wall)
                .map_or(true, |gap| gap > HEALTH_INTERVAL + Duration::from_secs(10));
        next = now + HEALTH_INTERVAL;
        wall = new_wall;
        if delayed {
            misses = freeze_evidence(misses, true, false);
            continue;
        }
        let Some((hwnd, _)) = last else {
            misses = 0;
            continue;
        };
        misses = freeze_evidence(misses, false, probe_failed(HWND(hwnd as *mut _), pid));
        if misses >= HEALTH_MISSES {
            // Check the decision channel both before and after the final
            // native probe. Loss of the channel is not consent to terminate.
            let mut confirmed = true;
            for round in 0..2 {
                match rx.try_recv() {
                    Ok(frame) => {
                        let count = u64::from_le_bytes(frame[9..17].try_into().unwrap_or_default());
                        let handle =
                            i64::from_le_bytes(frame[1..9].try_into().unwrap_or_default()) as isize;
                        let decision = (frame[0] == 1 && handle != 0).then_some((handle, count));
                        if decision != last {
                            last = decision;
                            confirmed = false;
                            break;
                        }
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        unsafe {
                            let _ = WaitForSingleObject(parent, INFINITE);
                        }
                        return;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
                if round == 0
                    && (!same_executable(parent, pid) || !probe_failed(HWND(hwnd as *mut _), pid))
                {
                    confirmed = false;
                    break;
                }
            }
            if confirmed {
                // Only the retained, validated DesktopUI parent is eligible.
                if unsafe { TerminateProcess(parent, 70) }.is_ok() {
                    unsafe {
                        let _ = WaitForSingleObject(parent, INFINITE);
                    }
                    return;
                }
            }
            misses = 0;
        }
    }
}

/// Restore after forced exit or opt-in confirmed freeze. A newer instance
/// owns the original journals if it acquires the desktop first.
pub fn watch_parent(pid: u32, health_pipe: bool) {
    unsafe {
        let basic = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let access = if health_pipe {
            basic | PROCESS_TERMINATE
        } else {
            basic
        };
        if let Ok(h) = OpenProcess(access, false, pid) {
            if health_pipe && same_executable(h, pid) {
                watch_health(h, pid);
            } else {
                let _ = WaitForSingleObject(h, INFINITE);
            }
            let _ = CloseHandle(h);
        } else if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, INFINITE);
            let _ = CloseHandle(h);
        }
    }
    for _ in 0..5 {
        if crate::platform::single_instance() {
            // A window-motion lease is independent of Explorer/taskbar state.
            // Recover it first even if the taskbar is temporarily unavailable.
            if let Err(error) = super::motion_policy::recover() {
                tracing::warn!("Native window animation recovery pending: {error}");
            }
            if let Err(error) = restore_with_retry(30) {
                tracing::warn!("Taskbar watchdog could not restore preferences; recovery journal retained: {error}");
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // A newer dock owns the desktop: it is responsible for the journal.
}

pub fn hide() -> Result<()> {
    if fs::symlink_metadata(flag()).is_ok() {
        recover()?;
    }
    let taskbar = abd()?.hWnd;
    ensure!(
        super::taskbar_visibility::verified_shell_taskbar(taskbar)?,
        "Waiting for Windows taskbar initialization"
    );
    let orig = get_state()?;
    ensure!(
        orig & !(ABS_AUTOHIDE | ABS_ALWAYSONTOP) == 0,
        "Unexpected Windows taskbar state; replacement was not enabled"
    );
    // Limit repeated attempts to open a NEW journal. Never perform a new
    // hide without its durable original state; actual recovery is exempt.
    let budget = HIDE_BUDGET
        .get_or_init(|| Mutex::new(crate::write_budget::Window::new(6, Duration::from_secs(60))));
    ensure!(
        budget
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take(Instant::now()),
        "New taskbar replacement attempts are paused by write-rate protection"
    );
    // Persist the exact original state before changing any Windows preference.
    storage::write_new(&flag(), orig.to_string().as_bytes())
        .context("write protected recovery journal")?;
    if let Err(e) = start_watcher()
        .and_then(|_| set_state(orig | ABS_AUTOHIDE))
        .and_then(|_| {
            ensure!(
                wait_for_autohide(true),
                "Windows did not enable taskbar auto-hide"
            );
            Ok(())
        })
    {
        if let Err(rollback) = restore_with_retry(3) {
            tracing::warn!("Taskbar rollback incomplete; recovery journal retained: {rollback}");
        }
        return Err(e);
    }
    Ok(())
}

/// A user explicitly turned auto-hide off in Windows Taskbar Settings.
/// Respect that choice instead of continually hiding the shell again.
pub fn relinquish() -> Result<()> {
    super::taskbar_visibility::suspend();
    ensure!(
        is_auto_hidden() == Some(false),
        "Taskbar is still auto-hidden"
    );
    super::taskbar_visibility::restore()?;
    match storage::remove_file(&flag()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn restore() -> Result<()> {
    let _serial = RESTORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Stop and drain the guard first. Restore the native AppBar state before
    // showing explicitly-hidden windows, so Explorer doesn't immediately undo
    // a show request while transitioning out of native auto-hide.
    super::taskbar_visibility::suspend();
    let native_result = restore_original_state();
    let window_result = super::taskbar_visibility::restore();
    native_result?;
    window_result?;
    match storage::remove_file(&flag()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn restore_original_state() -> Result<()> {
    let raw = match storage::read_text(&flag(), 64) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let original: u32 = raw
        .trim()
        .parse()
        .context("Invalid taskbar recovery journal")?;
    ensure!(
        original & !(ABS_AUTOHIDE | ABS_ALWAYSONTOP) == 0,
        "Invalid taskbar state in recovery journal"
    );
    let current = get_state()?;
    // Do not overwrite a choice made outside DesktopUI.
    if current & ABS_AUTOHIDE != 0 && original & ABS_AUTOHIDE == 0 {
        set_state(current & !ABS_AUTOHIDE)?;
        ensure!(
            wait_for_autohide(false),
            "Windows taskbar restoration has not completed"
        );
    }
    Ok(())
}

pub fn set_edge_suppression(enabled: bool) -> Result<()> {
    if enabled {
        let armed = (|| {
            let state: u32 = storage::read_text(&flag(), 64)?.trim().parse()?;
            ensure!(
                state & !(ABS_AUTOHIDE | ABS_ALWAYSONTOP) == 0,
                "Invalid taskbar recovery state"
            );
            start_watcher()
        })();
        if let Err(e) = armed {
            // Never keep explicitly hidden windows if recovery is unavailable.
            super::taskbar_visibility::restore()?;
            return Err(e);
        }
    }
    super::taskbar_visibility::set_enabled(enabled)
}

/// Re-arm an existing replacement after Explorer recreates its taskbar.
/// Preserve the pre-replacement preference journal rather than capturing the
/// new shell's transient default as the user's original setting.
pub fn resume_replacement() -> Result<()> {
    ensure!(
        super::taskbar_visibility::verified_shell_taskbar(abd()?.hWnd)?,
        "Waiting for Windows taskbar initialization"
    );
    if fs::symlink_metadata(flag()).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return hide();
    }
    super::taskbar_visibility::restore()?;
    let original: u32 = storage::read_text(&flag(), 64)?
        .trim()
        .parse()
        .context("Invalid taskbar recovery journal")?;
    ensure!(
        original & !(ABS_AUTOHIDE | ABS_ALWAYSONTOP) == 0,
        "Invalid taskbar state in recovery journal"
    );
    start_watcher()?;
    let current = get_state()?;
    if current & ABS_AUTOHIDE == 0 {
        set_state(current | ABS_AUTOHIDE)?;
    }
    ensure!(
        wait_for_autohide(true),
        "Windows did not enable taskbar auto-hide after Explorer restart"
    );
    Ok(())
}

pub fn recovery_pending() -> bool {
    flag().try_exists().unwrap_or(true)
        || crate::settings::dir()
            .join("taskbar_hidden_windows.json")
            .try_exists()
            .unwrap_or(true)
}

pub fn ensure_watcher() -> Result<()> {
    let state: u32 = storage::read_text(&flag(), 64)?.trim().parse()?;
    ensure!(
        state & !(ABS_AUTOHIDE | ABS_ALWAYSONTOP) == 0,
        "Invalid taskbar recovery state"
    );
    start_watcher()
}

pub fn restore_with_retry(attempts: u32) -> Result<()> {
    let mut last = restore();
    for _ in 1..attempts {
        if last.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        last = restore();
    }
    last
}

pub fn recover() -> Result<()> {
    restore()
}
