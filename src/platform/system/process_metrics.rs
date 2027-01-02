//! Sample only the current process using documented Win32 counters.
use windows::Win32::{
    Foundation::{FILETIME, HANDLE},
    System::{
        ProcessStatus::PROCESS_MEMORY_COUNTERS,
        Threading::{GetCurrentProcess, GetProcessTimes},
    },
};

// Use the documented BOOL-returning native ABI, independent of wrapper versions.
#[link(name = "kernel32")]
extern "system" {
    fn K32GetProcessMemoryInfo(
        process: HANDLE,
        counters: *mut PROCESS_MEMORY_COUNTERS,
        size: u32,
    ) -> i32;
}

/// EcoQoS for a non-interactive background thread only. The renderer and
/// user-initiated launch/interaction workers keep their normal scheduling.
pub(crate) fn enable_background_ecoqos() -> windows::core::Result<()> {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadInformation, ThreadPowerThrottling,
        THREAD_POWER_THROTTLING_STATE,
    };
    // Documented version/mask: execution speed, version 1.
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: 1,
        ControlMask: 1,
        StateMask: 1,
    };
    // SAFETY: current-thread pseudo-handle and an initialized policy structure.
    unsafe {
        SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            &state as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&state) as u32,
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Sample {
    pub cpu_100ns: u64,
    pub resident: usize,
    pub handles: Option<u32>,
    pub gdi: Option<u32>,
    pub user_objects: Option<u32>,
}
pub(crate) fn sample() -> Option<Sample> {
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let mut memory = PROCESS_MEMORY_COUNTERS::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    memory.cb = size;
    // Pseudo-handle is valid for the life of the process and must not be closed.
    unsafe {
        let process = GetCurrentProcess();
        GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user).ok()?;
        if K32GetProcessMemoryInfo(process, &mut memory, size) == 0 {
            return None;
        }
    }
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    // SAFETY: valid current-process pseudo-handle and a writable u32 counter.
    let (handles, gdi, user_objects) = unsafe {
        let process = GetCurrentProcess();
        let mut count = 0;
        let handles = (GetProcessHandleCount(process, &mut count) != 0).then_some(count);
        // Zero is ambiguous (no objects or failure); display as unavailable.
        let gdi = GetGuiResources(process, 0);
        let user = GetGuiResources(process, 1);
        (
            handles,
            (gdi != 0).then_some(gdi),
            (user != 0).then_some(user),
        )
    };
    Some(Sample {
        handles,
        gdi,
        user_objects,
        cpu_100ns: ticks(kernel).saturating_add(ticks(user)),
        resident: memory.WorkingSetSize,
    })
}

static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) fn frame() {
    FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
pub(crate) fn frames() -> u64 {
    FRAMES.load(std::sync::atomic::Ordering::Relaxed)
}

static EVENTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) fn event() {
    EVENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
pub(crate) fn events() -> u64 {
    EVENTS.load(std::sync::atomic::Ordering::Relaxed)
}

#[link(name = "kernel32")]
extern "system" {
    fn GetProcessHandleCount(process: HANDLE, count: *mut u32) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetGuiResources(process: HANDLE, flags: u32) -> u32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SystemParametersInfoW(
        action: u32,
        param: u32,
        data: *mut std::ffi::c_void,
        flags: u32,
    ) -> i32;
}
#[repr(C)]
struct MemoryStatus {
    length: u32,
    load: u32,
    total: u64,
    available: u64,
    total_page: u64,
    available_page: u64,
    total_virtual: u64,
    available_virtual: u64,
    available_extended: u64,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Environment {
    pub reduced_motion: bool,
    pub remote: bool,
    pub memory_constrained: bool,
    pub cpu_constrained: bool,
}
impl Environment {
    fn bits(self) -> u8 {
        u8::from(self.reduced_motion)
            | (u8::from(self.remote) << 1)
            | (u8::from(self.memory_constrained) << 2)
            | (u8::from(self.cpu_constrained) << 3)
    }
    fn from_bits(bits: u8) -> Self {
        Self {
            reduced_motion: bits & 1 != 0,
            remote: bits & 2 != 0,
            memory_constrained: bits & 4 != 0,
            cpu_constrained: bits & 8 != 0,
        }
    }
}
static REDUCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) fn system_reduced_motion() -> bool {
    REDUCED.load(std::sync::atomic::Ordering::Relaxed)
}
pub(crate) fn environment() -> Environment {
    let mut animations: i32 = 1;
    let mut memory = MemoryStatus {
        length: std::mem::size_of::<MemoryStatus>() as u32,
        load: 0,
        total: 0,
        available: 0,
        total_page: 0,
        available_page: 0,
        total_virtual: 0,
        available_virtual: 0,
        available_extended: 0,
    };
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL; MEMORYSTATUSEX is
    // repr(C), correctly sized, with valid writable storage. SM_REMOTESESSION is read-only.
    unsafe {
        let motion_known =
            SystemParametersInfoW(0x1042, 0, (&mut animations as *mut i32).cast(), 0) != 0;
        let memory_known = GlobalMemoryStatusEx(&mut memory) != 0;
        let reduced_motion = motion_known && animations == 0;
        REDUCED.store(reduced_motion, std::sync::atomic::Ordering::Relaxed);
        Environment {
            reduced_motion,
            remote: GetSystemMetrics(0x1000) != 0,
            memory_constrained: memory_known
                && (memory.total <= 4 * 1024 * 1024 * 1024 || memory.load >= 85),
            cpu_constrained: false,
        }
    }
}

/// A bounded, request-driven performance sampler. It sleeps on a channel
/// instead of launching another process or polling while the UI is idle.
/// The render thread reads only an atomic snapshot, and a full queue
/// coalesces duplicate requests into the single pending sample.
pub(crate) struct EnvironmentSampler {
    tx: Option<std::sync::mpsc::SyncSender<()>>,
    latest: std::sync::Arc<std::sync::atomic::AtomicU8>,
}
impl EnvironmentSampler {
    pub(crate) fn start(ctx: eframe::egui::Context, initial: Environment) -> Self {
        use std::sync::{
            atomic::{AtomicU8, Ordering},
            mpsc, Arc,
        };
        use std::time::{Duration, Instant};
        let latest = Arc::new(AtomicU8::new(initial.bits()));
        let shared = latest.clone();
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let worker = std::thread::Builder::new()
            .name("DesktopUI Performance Runtime".into())
            .spawn(move || {
                if let Err(error) = enable_background_ecoqos() {
                    tracing::debug!(%error, "Performance sampler EcoQoS unavailable");
                }
                let mut trend = CpuPressure::default();
                let mut previous = system_cpu_ticks().map(|v| (Instant::now(), v));
                while rx.recv().is_ok() {
                    let now = Instant::now();
                    let current = system_cpu_ticks();
                    let usage = match (previous, current) {
                        (Some((at, old)), Some(new))
                            if now.saturating_duration_since(at) <= Duration::from_secs(15)
                                && now.saturating_duration_since(at)
                                    >= Duration::from_millis(500) =>
                        {
                            cpu_percent(old, new)
                        }
                        _ => {
                            trend = CpuPressure::default();
                            None
                        }
                    };
                    previous = current.map(|v| (now, v));
                    let mut snapshot = environment();
                    snapshot.cpu_constrained = trend.observe(usage);
                    if shared.swap(snapshot.bits(), Ordering::AcqRel) != snapshot.bits() {
                        ctx.request_repaint();
                    }
                }
            });
        let tx = match worker {
            Ok(_) => Some(tx),
            Err(error) => {
                tracing::warn!(%error, "Performance sampler unavailable; using existing synchronous fallback");
                None
            }
        };
        Self { tx, latest }
    }
    /// Never blocks the renderer. A disconnected worker falls back to the
    /// old low-frequency read in DockApp; no retry process is spawned.
    pub(crate) fn request(&self) -> bool {
        use std::sync::mpsc::TrySendError;
        self.tx
            .as_ref()
            .is_some_and(|tx| matches!(tx.try_send(()), Ok(()) | Err(TrySendError::Full(()))))
    }
    pub(crate) fn snapshot(&self) -> Environment {
        Environment::from_bits(self.latest.load(std::sync::atomic::Ordering::Acquire))
    }
}

#[derive(Default)]
struct CpuPressure {
    constrained: bool,
    high: u8,
    low: u8,
}
impl CpuPressure {
    fn observe(&mut self, usage: Option<f64>) -> bool {
        // Hysteresis: two sustained high readings to reduce effects, and
        // three low readings to restore them. Never react to a single spike.
        match usage {
            Some(percent) if percent >= 85.0 => {
                self.high = self.high.saturating_add(1);
                self.low = 0;
                if self.high >= 2 {
                    self.constrained = true;
                }
            }
            Some(percent) if percent <= 60.0 => {
                self.low = self.low.saturating_add(1);
                self.high = 0;
                if self.low >= 3 {
                    self.constrained = false;
                }
            }
            _ => {
                self.high = 0;
                self.low = 0;
            }
        }
        self.constrained
    }
}

static WAKE_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) fn wake_request() {
    WAKE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
pub(crate) fn wake_requests() -> u64 {
    WAKE_REQUESTS.load(std::sync::atomic::Ordering::Relaxed)
}

// System-wide counters, used by the resource panel and the bounded environment sampler.
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> i32;
}

fn system_cpu_ticks() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // SAFETY: three correctly sized writable FILETIME values, read-only system query.
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(idle), ticks(kernel).saturating_add(ticks(user))))
}

pub(crate) fn system_usage() -> (Option<f64>, Option<(u64, u64)>) {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    type Cache = (Instant, Option<(u64, u64)>, Option<f64>, Option<(u64, u64)>);
    static CACHE: OnceLock<Mutex<Option<Cache>>> = OnceLock::new();
    let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() else {
        return (None, None);
    };
    let now = Instant::now();
    if let Some((at, _, cpu, memory)) = *cache {
        if now.duration_since(at) < Duration::from_secs(2) {
            return (cpu, memory);
        }
    }
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let current = if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
        Some((ticks(idle), ticks(kernel).saturating_add(ticks(user))))
    } else {
        None
    };
    let cpu = current
        .zip(cache.as_ref().and_then(|c| c.1))
        .and_then(|(new, old)| cpu_percent(old, new));
    let mut memory: MemoryStatus = unsafe { std::mem::zeroed() };
    memory.length = std::mem::size_of::<MemoryStatus>() as u32;
    let ram = if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 && memory.total > 0 {
        Some((memory.total.saturating_sub(memory.available), memory.total))
    } else {
        None
    };
    *cache = Some((now, current, cpu, ram));
    (cpu, ram)
}

fn cpu_percent(old: (u64, u64), new: (u64, u64)) -> Option<f64> {
    let idle = new.0.checked_sub(old.0)?;
    let total = new.1.checked_sub(old.1)?;
    if total == 0 || idle > total {
        return None;
    }
    Some(100.0 * (total - idle) as f64 / total as f64)
}

#[cfg(test)]
mod system_usage_tests {
    use super::{cpu_percent, CpuPressure, Environment};
    #[test]
    fn adaptive_pressure_has_hysteresis_and_atomic_round_trip() {
        let mut trend = CpuPressure::default();
        assert!(!trend.observe(Some(99.0)));
        assert!(!trend.observe(Some(40.0)));
        assert!(!trend.observe(Some(90.0)));
        assert!(trend.observe(Some(91.0)));
        assert!(trend.observe(Some(59.0)));
        assert!(trend.observe(Some(40.0)));
        assert!(!trend.observe(Some(40.0)));
        for bits in 0..=15 {
            assert_eq!(Environment::from_bits(bits).bits(), bits);
        }
    }
    #[test]
    fn cpu_counter_regression() {
        assert_eq!(cpu_percent((10, 20), (60, 120)), Some(50.0));
        assert_eq!(cpu_percent((10, 20), (10, 120)), Some(100.0));
        assert_eq!(cpu_percent((10, 20), (110, 120)), Some(0.0));
        assert_eq!(cpu_percent((10, 20), (10, 20)), None);
        assert_eq!(cpu_percent((10, 20), (9, 120)), None);
    }
}
