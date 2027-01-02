//! Enumerate the current user's actual AppsFolder namespace. Launch selected
//! items by PIDL, not by invoking the old Start/taskbar.
use crate::{bus::Event, platform::wide, types::LauncherEntry};
use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{mpsc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::broadcast::Sender;
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, HANDLE},
        System::{Com::*, Registry::*},
        UI::Shell::{Common::ITEMIDLIST, *},
        UI::WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

unsafe fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    let p = item.GetDisplayName(kind).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

const MAX_APPS: usize = 4096;
const APPS_FOLDER: &str = "shell:AppsFolder\\";
const APPS_FOLDER_GUID: &str = "::{4234d49b-0245-4df3-b780-3893943456e1}\\";

fn app_id(value: &str) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value != "."
        && !value.contains("..")
        && value.len() <= 1024
        && !value.contains(['\\', '/', ':', '"', '<', '>', '|', '*', '?'])
        && !value.chars().any(char::is_control)
}

/// AppsFolder can return a bare ID, a shell name or its absolute GUID form.
/// Normalize only that namespace; never turn another shell namespace into an app.
fn normalise_app_target(value: &str) -> Option<PathBuf> {
    for prefix in [APPS_FOLDER, APPS_FOLDER_GUID] {
        if let Some(head) = value.get(..prefix.len()) {
            if head.eq_ignore_ascii_case(prefix) {
                let id = &value[prefix.len()..];
                return app_id(id).then(|| PathBuf::from(format!("{APPS_FOLDER}{id}")));
            }
        }
    }
    if app_id(value) {
        return Some(PathBuf::from(format!("{APPS_FOLDER}{value}")));
    }
    let path = Path::new(value);
    (path.is_absolute()
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe")))
    .then(|| path.to_owned())
}

/// Only explicit launchable system items and AppsFolder IDs are accepted.
/// No relative executable lookup or arbitrary Shell namespace/URL execution.
fn safe_launch_target(target: &Path) -> bool {
    let value = target.to_string_lossy();
    if value.is_empty() || value.chars().any(char::is_control) {
        return false;
    }
    if target.is_absolute() {
        use std::path::{Component, Prefix};
        return matches!(
            target.components().next(),
            Some(Component::Prefix(prefix)) if matches!(
                prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)
            )
        );
    }
    if let Some(prefix) = value.get(..APPS_FOLDER.len()) {
        if prefix.eq_ignore_ascii_case(APPS_FOLDER) {
            return app_id(&value[APPS_FOLDER.len()..]);
        }
    }
    [
        "shell:RecycleBinFolder",
        "shell:MyComputerFolder",
        "shell:ControlPanelFolder",
        "shell:NetworkPlacesFolder",
    ]
    .iter()
    .any(|item| value.eq_ignore_ascii_case(item))
        || (value.contains('!') && app_id(&value))
}

unsafe fn catalogue(deadline: Instant) -> anyhow::Result<Vec<LauncherEntry>> {
    let mut list = Vec::new();
    let folder: IShellItem =
        SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, HANDLE::default())?;
    let enumerator: IEnumShellItems = folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
    while Instant::now() < deadline && list.len() < MAX_APPS {
        let mut items = [None];
        let mut fetched = 0u32;
        if enumerator.Next(&mut items, Some(&mut fetched)).is_err() || fetched != 1 {
            break;
        }
        let Some(item) = items[0].take() else {
            continue;
        };
        let (Some(label), Some(target)) = (
            name(&item, SIGDN_NORMALDISPLAY),
            name(&item, SIGDN_DESKTOPABSOLUTEPARSING)
                .and_then(|value| normalise_app_target(&value))
                .or_else(|| {
                    name(&item, SIGDN_PARENTRELATIVEPARSING)
                        .and_then(|value| normalise_app_target(&value))
                }),
        ) else {
            continue;
        };
        if !label.is_empty() {
            list.push(LauncherEntry {
                name: label,
                target,
                args: String::new(),
            });
        }
    }
    Ok(list)
}
fn shortcuts(root: &Path, entries: &mut Vec<LauncherEntry>, depth: usize, deadline: Instant) {
    if depth > 8
        || Instant::now() >= deadline
        || entries.len() >= MAX_APPS
        || !super::file_search::plain_path(root)
    {
        return;
    }
    let Ok(dir) = std::fs::read_dir(root) else {
        return;
    };
    for item in dir.flatten() {
        if Instant::now() >= deadline || entries.len() >= MAX_APPS {
            break;
        }
        let path = item.path();
        if !std::fs::symlink_metadata(&path).is_ok_and(|m| {
            m.file_attributes() & (0x2 | 0x4 | 0x400 | 0x1000 | 0x40000 | 0x400000) == 0
        }) {
            continue;
        }
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() {
            shortcuts(&path, entries, depth + 1, deadline);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("exe"))
        {
            if let Some(stem) = path.file_stem() {
                let (target, args) = if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                {
                    super::shell::resolve_lnk(&path)
                        .filter(|(target, _)| {
                            super::file_search::plain_path(target)
                                && (target.is_file() || target.is_dir())
                        })
                        .unwrap_or_else(|| (path.clone(), String::new()))
                } else {
                    (path.clone(), String::new())
                };
                if !target
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                {
                    continue;
                }
                entries.push(LauncherEntry {
                    name: stem.to_string_lossy().into_owned(),
                    target,
                    args,
                });
            }
        }
    }
}

/// System namespace items aren't all part of AppsFolder. Use their actual
/// Shell parsing names, so opening them and extracting their icons both work.
fn system_entries() -> Vec<LauncherEntry> {
    [
        ("Recycle Bin", "shell:RecycleBinFolder"),
        ("This PC", "shell:MyComputerFolder"),
        ("Control Panel", "shell:ControlPanelFolder"),
        ("Network", "shell:NetworkPlacesFolder"),
    ]
    .into_iter()
    .map(|(name, target)| LauncherEntry {
        name: name.to_owned(),
        target: PathBuf::from(target),
        args: String::new(),
    })
    .collect()
}

const APP_PATHS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths");

/// Win32 applications may register their executable without a Start shortcut.
/// Enumerate both registry views for both machine-wide and per-user apps.
unsafe fn registered_apps(entries: &mut Vec<LauncherEntry>, deadline: Instant) {
    let mut seen: std::collections::HashSet<_> = entries
        .iter()
        .map(|e| crate::types::key_of(&e.target))
        .collect();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let mut key = HKEY::default();
            if RegOpenKeyExW(root, APP_PATHS, 0, KEY_READ | view, &mut key) != ERROR_SUCCESS {
                continue;
            }
            for index in 0.. {
                if Instant::now() >= deadline || entries.len() >= MAX_APPS {
                    break;
                }
                let mut sub = [0u16; 256];
                let mut length = sub.len() as u32;
                let result = RegEnumKeyExW(
                    key,
                    index,
                    PWSTR(sub.as_mut_ptr()),
                    &mut length,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                );
                if result == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if result != ERROR_SUCCESS {
                    break;
                }
                let filename = String::from_utf16_lossy(&sub[..length as usize]);
                let subkey = wide(&filename);
                let mut value = vec![0u16; 32768];
                let mut bytes = (value.len() * 2) as u32;
                if RegGetValueW(
                    key,
                    PCWSTR(subkey.as_ptr()),
                    PCWSTR::null(),
                    RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                    None,
                    Some(value.as_mut_ptr().cast()),
                    Some(&mut bytes),
                ) != ERROR_SUCCESS
                {
                    continue;
                }
                let target = String::from_utf16_lossy(&value[..(bytes / 2) as usize]);
                let target = PathBuf::from(target.trim_matches('\0').trim().trim_matches('"'));
                if !target.is_absolute()
                    || !target
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    || !super::file_search::plain_path(&target)
                    || !target.is_file()
                    || !seen.insert(crate::types::key_of(&target))
                {
                    continue;
                }
                entries.push(LauncherEntry {
                    name: crate::types::display_name(Path::new(&filename)),
                    target,
                    args: String::new(),
                });
            }
            let _ = RegCloseKey(key);
        }
    }
}

/// AppsFolder may return a bare application model ID. Use the same parsing
/// name for icons and execution, not a relative filesystem path.
pub(super) fn parsing_name(target: &Path) -> Vec<u16> {
    let value = target.to_string_lossy();
    if value.contains('!') && !value.contains(['\\', '/']) && !value.starts_with("shell:") {
        wide(format!("shell:AppsFolder\\{value}"))
    } else {
        wide(target)
    }
}

pub(super) fn read_catalogue() -> (Vec<LauncherEntry>, bool) {
    // SAFETY: called on the initialized COM child thread; returned entries own their data.
    unsafe {
        let deadline = Instant::now() + Duration::from_secs(8);
        let apps_deadline = Instant::now() + Duration::from_secs(4);
        let result = catalogue(apps_deadline);
        let failed = result.is_err();
        let mut entries = result.unwrap_or_default();
        let mut limited = failed || Instant::now() >= apps_deadline || entries.len() >= MAX_APPS;
        // Preserve the distinct identities of registered applications and
        // merge local executable shortcuts without trusting their labels.
        let mut start = Vec::new();
        // Reserve time for App Paths instead of letting a large shortcut
        // tree consume the entire catalogue budget.
        let shortcuts_deadline = deadline - Duration::from_secs(2);
        let mut scanned_roots: Vec<PathBuf> = Vec::new();
        for id in [
            &FOLDERID_StartMenu,
            &FOLDERID_CommonStartMenu,
            &FOLDERID_Desktop,
            &FOLDERID_PublicDesktop,
            &FOLDERID_Programs,
            &FOLDERID_CommonPrograms,
        ] {
            if Instant::now() >= shortcuts_deadline {
                limited = true;
                break;
            }
            if let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, HANDLE::default()) {
                if let Ok(s) = p.to_string() {
                    let root = PathBuf::from(s);
                    if !scanned_roots
                        .iter()
                        .any(|previous| root.starts_with(previous))
                    {
                        shortcuts(&root, &mut start, 0, shortcuts_deadline);
                        scanned_roots.push(root);
                    }
                }
                CoTaskMemFree(Some(p.0 as *const _));
            }
        }
        // A display name is not an identity: two separate applications may
        // share it, and replacing a packaged entry with a link breaks activation.
        let mut seen: std::collections::HashSet<_> = entries
            .iter()
            .map(|e| (crate::types::key_of(&e.target), e.args.clone()))
            .collect();
        for shortcut in start {
            if entries.len() >= MAX_APPS {
                break;
            }
            if seen.insert((
                crate::types::key_of(&shortcut.target),
                shortcut.args.clone(),
            )) {
                entries.push(shortcut);
            }
        }
        limited |= Instant::now() >= shortcuts_deadline || entries.len() >= MAX_APPS;
        registered_apps(&mut entries, deadline);
        if !entries
            .iter()
            .any(|e| e.name.eq_ignore_ascii_case("File Explorer"))
        {
            if let Some(root) = std::env::var_os("SystemRoot") {
                let target = PathBuf::from(root).join("explorer.exe");
                if target.is_file() {
                    entries.push(LauncherEntry {
                        name: "File Explorer".into(),
                        target,
                        args: String::new(),
                    });
                }
            }
        }
        for system in system_entries() {
            if let Some(existing) = entries
                .iter_mut()
                .find(|e| e.name.eq_ignore_ascii_case(&system.name))
            {
                if system.name == "Recycle Bin" {
                    *existing = system;
                }
            } else {
                entries.push(system);
            }
        }
        entries.sort_by_cached_key(|e| e.name.to_lowercase());
        let mut seen = std::collections::HashSet::new();
        entries.retain(|e| seen.insert((crate::types::key_of(&e.target), e.args.clone())));
        (entries, limited || Instant::now() >= deadline)
    }
}

/// Add portable applications already known to Windows or explicitly pinned
/// by the user. This performs no executable discovery or filesystem probing on
/// the UI thread and never infers application identity from window titles.
pub(crate) fn supplement_catalogue(
    entries: &mut Vec<LauncherEntry>,
    windows: &[crate::types::AppWindow],
    pins: &[crate::settings::PinnedApp],
) -> bool {
    let before = entries.len();
    let mut seen: std::collections::HashSet<_> = entries
        .iter()
        .map(|entry| crate::types::key_of(&entry.target))
        .collect();
    for window in windows {
        if entries.len() >= MAX_APPS {
            break;
        }
        let target = window
            .app_id
            .as_deref()
            .filter(|id| id.contains('!') && app_id(id))
            .map(|id| PathBuf::from(format!("{APPS_FOLDER}{id}")))
            .unwrap_or_else(|| window.exe.clone());
        let key = crate::types::key_of(&target);
        if safe_launch_target(&target)
            && (target
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                || key.starts_with("shell:appsfolder\\"))
            && seen.insert(key)
        {
            entries.push(LauncherEntry {
                name: crate::types::display_name(&window.exe),
                target,
                args: String::new(),
            });
        }
    }
    for pin in pins {
        if entries.len() >= MAX_APPS {
            break;
        }
        let key = crate::types::key_of(&pin.path);
        if safe_launch_target(&pin.path)
            && (pin
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                || key.starts_with("shell:appsfolder\\"))
            && seen.insert(key)
        {
            entries.push(LauncherEntry {
                name: pin.name.clone(),
                target: pin.path.clone(),
                args: pin.args.clone(),
            });
        }
    }
    if entries.len() != before {
        entries.sort_by_cached_key(|e| e.name.to_lowercase());
        true
    } else {
        false
    }
}

const CATALOGUE_CACHE_LIMIT: usize = 2 * 1024 * 1024;
const CATALOGUE_CACHE_AGE: u64 = 7 * 24 * 60 * 60;

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedCatalogue {
    version: u32,
    saved: u64,
    entries: Vec<LauncherEntry>,
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn cacheable(entry: &LauncherEntry) -> bool {
    // Do not persist command-line arguments, remote shortcuts, or arbitrary
    // shell targets. Cached entries are suggestions, never auto-executed.
    if !entry.args.is_empty()
        || entry.name.is_empty()
        || entry.name.len() > 512
        || entry.name.chars().any(char::is_control)
        || !safe_launch_target(&entry.target)
    {
        return false;
    }
    let key = crate::types::key_of(&entry.target);
    if key.starts_with("shell:appsfolder\\") {
        return true;
    }
    use std::path::{Component, Prefix};
    matches!(entry.target.components().next(), Some(Component::Prefix(p))
        if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        && entry
            .target
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && !entry
            .target
            .components()
            .any(|part| matches!(part, Component::ParentDir))
}

fn read_cached_catalogue() -> Vec<LauncherEntry> {
    let path = crate::settings::dir().join("launcher-catalogue-v1.json");
    let Ok(bytes) = crate::protected_storage::read(&path, CATALOGUE_CACHE_LIMIT) else {
        return Vec::new();
    };
    let Ok(cache) = serde_json::from_slice::<CachedCatalogue>(&bytes) else {
        return Vec::new();
    };
    let now = unix_seconds();
    if cache.version != 1
        || cache.saved > now
        || now - cache.saved > CATALOGUE_CACHE_AGE
        || cache.entries.len() > MAX_APPS
    {
        return Vec::new();
    }
    cache.entries.into_iter().filter(cacheable).collect()
}

fn save_catalogue(entries: &[LauncherEntry]) {
    let cache = CachedCatalogue {
        version: 1,
        saved: unix_seconds(),
        entries: entries
            .iter()
            .filter(|entry| cacheable(entry))
            .take(MAX_APPS)
            .cloned()
            .collect(),
    };
    if let Ok(bytes) = serde_json::to_vec(&cache) {
        if bytes.len() <= CATALOGUE_CACHE_LIMIT {
            let path = crate::settings::dir().join("launcher-catalogue-v1.json");
            if let Err(error) = crate::protected_storage::write_atomic(&path, &bytes) {
                tracing::debug!("App catalogue cache not saved: {error}");
            }
        }
    }
}

pub fn spawn(bus: Sender<Event>) -> mpsc::SyncSender<()> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut worker = super::shell_worker::Worker::default();
        let mut previous = system_entries();
        let mut loaded_cache = false;
        loop {
            match rx.recv_timeout(Duration::from_secs(60)) {
                Ok(()) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    worker.release();
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if !loaded_cache {
                loaded_cache = true;
                let _ = bus.send(Event::LauncherProgress(previous.clone()));
                let mut seen: std::collections::HashSet<_> = previous
                    .iter()
                    .map(|entry| crate::types::key_of(&entry.target))
                    .collect();
                for entry in read_cached_catalogue() {
                    if previous.len() >= MAX_APPS {
                        break;
                    }
                    if seen.insert(crate::types::key_of(&entry.target)) {
                        previous.push(entry);
                    }
                }
                previous.sort_by_cached_key(|entry| entry.name.to_lowercase());
                let _ = bus.send(Event::LauncherProgress(previous.clone()));
            }
            match worker.request(
                super::shell_worker::Request::Catalogue,
                Duration::from_secs(12),
            ) {
                Some(super::shell_worker::Reply::Catalogue(entries, limited)) => {
                    if limited {
                        // Never discard known applications solely because a
                        // later shell pass reached its deadline.
                        let mut merged = entries;
                        let mut seen: std::collections::HashSet<_> = merged
                            .iter()
                            .map(|e| (crate::types::key_of(&e.target), e.args.clone()))
                            .collect();
                        for entry in previous.drain(..) {
                            if merged.len() >= MAX_APPS {
                                break;
                            }
                            if seen
                                .insert((crate::types::key_of(&entry.target), entry.args.clone()))
                            {
                                merged.push(entry);
                            }
                        }
                        merged.sort_by_cached_key(|e| e.name.to_lowercase());
                        previous = merged;
                    } else {
                        if previous != entries {
                            save_catalogue(&entries);
                        }
                        previous = entries;
                    }
                    let _ = bus.send(Event::Launcher(previous.clone()));
                    if limited {
                        let _ = bus.send(Event::Notice(
                            "App catalogue reached its time budget; some entries may be missing."
                                .into(),
                        ));
                    }
                }
                _ => {
                    let _ = bus.send(Event::Launcher(previous.clone()));
                    let _ = bus.send(Event::Notice("App catalogue temporarily unavailable; showing cached apps. Retry after 30 seconds.".into()));
                }
            }
        }
    });
    tx
}

struct LaunchJob {
    target: PathBuf,
    args: String,
    bus: Sender<Event>,
    queued: Instant,
}

/// Bounded launch queue with an isolated STA helper, recycled on a timeout or
/// after idle. Launch requests originate from explicit UI actions.
pub fn queue_launch(target: &Path, args: &str, bus: Sender<Event>) -> anyhow::Result<Instant> {
    anyhow::ensure!(
        safe_launch_target(target),
        "Invalid application or file target."
    );
    anyhow::ensure!(!args.contains('\0'), "Invalid launch arguments.");
    static QUEUE: OnceLock<Option<mpsc::SyncSender<LaunchJob>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<LaunchJob>(8);
        std::thread::Builder::new()
            .name("desktopui-launch".into())
            .spawn(move || {
                let mut worker = super::shell_worker::LaunchWorker::default();
                loop {
                    let job = match rx.recv_timeout(Duration::from_secs(45)) {
                        Ok(job) => job,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            worker.release();
                            continue;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    if job.queued.elapsed() > Duration::from_secs(10) {
                        let _ = job.bus.send(Event::LaunchFailed {
                            key: crate::types::key_of(&job.target), queued: job.queued,
                        });
                        let _ = job.bus.send(Event::Notice(
                            "Application launch expired while Windows was busy. Click the app again.".into(),
                        ));
                        continue;
                    }
                    let remaining = Duration::from_secs(10).saturating_sub(job.queued.elapsed());
                    let result = worker.request(&job.target, &job.args, remaining);
                    if let Err(error) = result {
                        let _ = job.bus.send(Event::LaunchFailed {
                            key: crate::types::key_of(&job.target), queued: job.queued,
                        });
                        let _ = job.bus.send(Event::Notice(format!(
                            "Could not open application or file: {error}. Refresh apps or check the shortcut."
                        )));
                    } else {
                        super::winwatch::refresh();
                    }
                }
            })
            .ok()
            .map(|_| tx)
    });
    let queue = queue
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Application launch worker unavailable."))?;
    let queued = Instant::now();
    queue
        .try_send(LaunchJob {
            target: target.to_owned(),
            args: args.to_owned(),
            bus,
            queued,
        })
        .map_err(|_| {
            anyhow::anyhow!("Application launch worker busy or unavailable. Try again.")
        })?;
    Ok(queued)
}

pub fn launch(target: &Path, args: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        safe_launch_target(target),
        "Invalid application or file target."
    );
    anyhow::ensure!(!args.contains('\0'), "Invalid launch arguments.");
    let s = wide(target);
    unsafe {
        if target.is_absolute() {
            anyhow::ensure!(
                target.is_file() || target.is_dir(),
                "The selected file no longer exists."
            );
            let a = wide(args);
            let directory = target
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                .then(|| target.parent())
                .flatten()
                .map(wide);
            let result = ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(s.as_ptr()),
                if args.is_empty() {
                    PCWSTR::null()
                } else {
                    PCWSTR(a.as_ptr())
                },
                directory
                    .as_ref()
                    .map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
                SW_SHOWNORMAL,
            );
            anyhow::ensure!(
                result.0 as isize > 32,
                "Windows could not launch this application."
            );
            return Ok(());
        }
        anyhow::ensure!(
            args.is_empty(),
            "Shell applications do not accept shortcut arguments."
        );
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        let parsing = parsing_name(target);
        SHParseDisplayName(
            PCWSTR(parsing.as_ptr()),
            None::<&IBindCtx>,
            &mut pidl,
            0,
            None,
        )?;
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
            lpVerb: w!("open"),
            lpIDList: pidl as *mut _,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let result = ShellExecuteExW(&mut info);
        CoTaskMemFree(Some(pidl as *const _));
        result?;
        Ok(())
    }
}

// Only offer unique, fixed-drive executable replacements with matching names.
// Do not resolve arbitrary moved files, shell targets, arguments or network paths.
pub(crate) fn repair_pins(
    pins: &[crate::settings::PinnedApp],
    apps: &[LauncherEntry],
) -> Vec<(crate::settings::PinnedApp, crate::settings::PinnedApp)> {
    let mut result = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    for pin in pins.iter().take(128) {
        if result.len() >= 5 || Instant::now() >= deadline {
            break;
        }
        if !pin.args.is_empty()
            || !pin
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            || !pin
                .path
                .parent()
                .is_some_and(super::file_search::plain_path)
            || !std::fs::symlink_metadata(&pin.path)
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            continue;
        }
        let mut candidates = apps.iter().filter(|a| {
            a.args.is_empty()
                && a.name.eq_ignore_ascii_case(&pin.name)
                && a.target
                    .file_name()
                    .zip(pin.path.file_name())
                    .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
                && super::file_search::plain_path(&a.target)
                && a.target.is_file()
        });
        if let Some(app) = candidates.next() {
            if candidates.next().is_none() {
                let mut new = pin.clone();
                new.path = app.target.clone();
                result.push((pin.clone(), new));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_cache_does_not_persist_arguments_or_remote_targets() {
        let mut entry = LauncherEntry {
            name: "Example".into(),
            target: PathBuf::from(r"C:\Apps\Example.exe"),
            args: String::new(),
        };
        assert!(cacheable(&entry));
        entry.args = "--open something".into();
        assert!(!cacheable(&entry));
        entry.args.clear();
        entry.target = PathBuf::from(r"\\server\share\example.exe");
        assert!(!cacheable(&entry));
        entry.target = PathBuf::from(r"shell:AppsFolder\Vendor.App!Main");
        assert!(cacheable(&entry));
    }

    #[test]
    fn recycle_bin_is_a_launchable_shell_item() {
        let entries = system_entries();
        assert!(entries.iter().any(|entry| {
            entry.name == "Recycle Bin" && entry.target == Path::new("shell:RecycleBinFolder")
        }));
    }

    #[test]
    fn apps_folder_targets_are_normalized_without_accepting_unrelated_namespaces() {
        assert_eq!(
            normalise_app_target("::{4234d49b-0245-4df3-b780-3893943456e1}\\Vendor.App!Main"),
            Some(PathBuf::from("shell:AppsFolder\\Vendor.App!Main"))
        );
        assert!(normalise_app_target("shell:Downloads").is_none());
        assert!(!safe_launch_target(Path::new("cmd.exe")));
        assert!(!safe_launch_target(Path::new("https://example.com")));
        assert!(!safe_launch_target(Path::new(
            "shell:AppsFolder\\..\\cmd.exe"
        )));
        assert!(safe_launch_target(Path::new(
            "shell:AppsFolder\\Vendor.App!Main"
        )));
    }

    #[test]
    fn packaged_apps_use_shell_parsing_names() {
        let id = "Vendor.Product_abc!App";
        assert_eq!(
            parsing_name(Path::new(id)),
            wide(format!("shell:AppsFolder\\{id}"))
        );
        assert_eq!(
            parsing_name(Path::new("shell:RecycleBinFolder")),
            wide("shell:RecycleBinFolder")
        );
    }
}
