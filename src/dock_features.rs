//! Pure dock behavior helpers. No global window manipulation.
use crate::settings::DockEdge;
use eframe::egui::{Pos2, Rect};
use std::time::{Duration, Instant};

/// A sleeping dock must not replay the idle time on its first input event.
pub(crate) fn motion_dt(elapsed: f32, speed: f32) -> f32 {
    let elapsed = if elapsed.is_finite() && (0.0..=0.25).contains(&elapsed) {
        elapsed
    } else {
        1.0 / 60.0
    };
    elapsed.max(0.0001)
        * if speed.is_finite() {
            speed.clamp(0.25, 4.0)
        } else {
            1.0
        }
}

/// Exact critically damped motion: one integration, regardless of refresh rate.
/// Discard momentum directed away from a changed target so an icon cannot
/// grow after starting to close, or overshoot its allocated slot.
pub(crate) fn dock_spring(
    value: f32,
    velocity: f32,
    target: f32,
    dt: f32,
    stiffness: f32,
    epsilon: f32,
) -> (f32, f32) {
    if !value.is_finite()
        || !velocity.is_finite()
        || !target.is_finite()
        || !dt.is_finite()
        || !stiffness.is_finite()
        || dt <= 0.0
        || stiffness <= 0.0
    {
        return (if target.is_finite() { target } else { 0.0 }, 0.0);
    }
    let x = value - target;
    if x.abs() <= epsilon && velocity.abs() <= epsilon * 20.0 {
        return (target, 0.0);
    }
    let w = stiffness.sqrt();
    let velocity = if x * velocity > 0.0 { 0.0 } else { velocity };
    let c = velocity + w * x;
    let decay = (-w * dt).exp();
    let next = target + (x + c * dt) * decay;
    let next_velocity = (velocity - w * c * dt) * decay;
    if (next - target) * x <= 0.0
        || ((next - target).abs() <= epsilon && next_velocity.abs() <= epsilon * 20.0)
    {
        (target, 0.0)
    } else {
        (next, next_velocity)
    }
}

/// Exponential smoothing with an exact resting value; no perpetual repaints.
pub(crate) fn approach(value: f32, target: f32, dt: f32, rate: f32, epsilon: f32) -> f32 {
    if (target - value).abs() <= epsilon {
        return target;
    }
    let next = target + (value - target) * (-dt * rate).exp();
    if (target - next).abs() <= epsilon {
        target
    } else {
        next
    }
}

/// Smooth turnaround at both ends of every lift, unlike abs(sin).
pub(crate) fn lift_pulse(elapsed: f32, period: f32) -> f32 {
    (std::f32::consts::PI * (elapsed / period).fract())
        .sin()
        .powi(2)
}

/// Real thumbnail trajectory: fit the native source aspect ratio at both
/// endpoints, then interpolate size and center without distorting the app.
pub(crate) fn live_window_motion_frame(
    from: [i32; 4],
    to: [i32; 4],
    progress: f32,
    restoring: bool,
    source: [i32; 2],
) -> [i32; 4] {
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let travel = (p * p * p * (p * (p * 6.0 - 15.0) + 10.0)).clamp(0.0, 1.0);
    let size_t = if restoring {
        1.0 - (1.0 - travel).powf(1.18)
    } else {
        travel.powf(1.18)
    };
    let center = |r: [i32; 4], axis: usize| (f64::from(r[axis]) + f64::from(r[axis + 2])) * 0.5;
    let span = |r: [i32; 4], axis: usize| (f64::from(r[axis + 2]) - f64::from(r[axis])).max(1.0);
    let scale = |r: [i32; 4]| {
        (span(r, 0) / f64::from(source[0].max(1))).min(span(r, 1) / f64::from(source[1].max(1)))
    };
    let start = scale(from);
    let end = scale(to);
    let k = start + (end - start) * f64::from(size_t);
    let mut rect = [0; 4];
    for axis in 0..2 {
        let c = center(from, axis) + (center(to, axis) - center(from, axis)) * f64::from(travel);
        let size = (f64::from(source[axis].max(1)) * k).round().max(1.0) as i32;
        rect[axis] = (c - f64::from(size) * 0.5).round() as i32;
        rect[axis + 2] = rect[axis].saturating_add(size);
    }
    rect
}

/// A bounded strip mesh for a directional window-to-icon transition. The
/// compositor draws each original source strip into its own destination rect;
/// no desktop capture or per-pixel CPU work is needed.
pub(crate) const GENIE_MAX_BANDS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GenieFrame {
    pub bounds: [i32; 4],
    pub bands: [[i32; 4]; GENIE_MAX_BANDS],
    pub count: usize,
}
impl GenieFrame {
    pub(crate) fn band_in(&self, index: usize, canvas: [i32; 4]) -> [i32; 4] {
        let r = self.bands[index];
        [
            r[0] - canvas[0],
            r[1] - canvas[1],
            r[2] - canvas[0],
            r[3] - canvas[1],
        ]
    }
}

/// A fixed, bounded compositor destination for the entire taper. A large
/// cross-display move keeps the per-frame path rather than allocating a
/// large backing surface. All intermediate strips remain in this envelope.
pub(crate) fn genie_canvas(window: [i32; 4], icon: [i32; 4], source: [i32; 2]) -> Option<[i32; 4]> {
    let a = live_window_motion_frame(window, icon, 0.0, false, source);
    let b = live_window_motion_frame(window, icon, 1.0, false, source);
    let canvas = [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ];
    let w = i64::from(canvas[2]) - i64::from(canvas[0]);
    let h = i64::from(canvas[3]) - i64::from(canvas[1]);
    let pixels = i64::from(source[0].max(1)) * i64::from(source[1].max(1));
    let budget = (pixels.saturating_mul(3) / 2).clamp(2_073_600, 12_441_600);
    (w > 0 && h > 0 && w <= 8192 && h <= 8192 && w.saturating_mul(h) <= budget).then_some(canvas)
}

/// Construct the exact orthogonal perimeter of connected strips in stack
/// storage. A single polygon region replaces N rectangle/union handles.
/// Consecutive duplicate vertices are suppressed, including the closing
/// vertex. The source strips never overlap along their split axis.
pub(crate) const GENIE_OUTLINE_MAX: usize = GENIE_MAX_BANDS * 4;

pub(crate) fn genie_outline(
    frame: &GenieFrame,
    canvas: [i32; 4],
    edge: DockEdge,
) -> ([[i32; 2]; GENIE_OUTLINE_MAX], usize) {
    let mut points = [[0; 2]; GENIE_OUTLINE_MAX];
    let mut n = 0usize;
    let axis = genie_split_axis(edge);
    let cross = 1 - axis;
    {
        let mut push = |along: i32, across: i32| {
            let mut point = [0; 2];
            point[axis] = along;
            point[cross] = across;
            if n == 0 || points[n - 1] != point {
                points[n] = point;
                n += 1;
            }
        };
        for i in 0..frame.count {
            let r = frame.band_in(i, canvas);
            push(r[axis], r[cross]);
            push(r[axis + 2], r[cross]);
        }
        for i in (0..frame.count).rev() {
            let r = frame.band_in(i, canvas);
            push(r[axis + 2], r[cross + 2]);
            push(r[axis], r[cross + 2]);
        }
    }
    if n > 1 && points[0] == points[n - 1] {
        n -= 1;
    }
    (points, n)
}

/// Advance one deadline without replaying missed frames. Preserve cadence
/// when the UI happens to wake slightly late, but skip stale deadlines.
pub(crate) fn genie_next_deadline(
    now: Instant,
    prior: Option<Instant>,
    interval: Duration,
) -> Instant {
    let interval = interval.max(Duration::from_millis(1));
    let next = prior.map_or(now + interval, |at| at + interval);
    if next <= now {
        now + interval
    } else {
        next
    }
}

/// Keep a measured slow frame budget aligned to the base display cadence.
pub(crate) fn genie_paced_interval(interval: Duration, slow_frames: u8) -> Duration {
    if slow_frames >= 2 && interval < Duration::from_millis(25) {
        interval.saturating_mul(2)
    } else {
        interval
    }
}

/// Allow a sub-millisecond early wake rather than scheduling another timer.
pub(crate) fn genie_frame_due(now: Instant, at: Instant) -> bool {
    at.saturating_duration_since(now) <= Duration::from_micros(750)
}

#[test]
fn genie_pacing_preserves_refresh_divisor_and_avoids_tiny_waits() {
    let normal = Duration::from_nanos(16_666_667);
    let light = normal * 2;
    assert_eq!(genie_paced_interval(normal, 0), normal);
    assert_eq!(genie_paced_interval(normal, 2), light);
    assert_eq!(genie_paced_interval(light, 6), light);
    let now = Instant::now();
    assert!(genie_frame_due(now, now + Duration::from_micros(700)));
    assert!(!genie_frame_due(now, now + Duration::from_millis(2)));
}

/// Compensate a late UI wake by at most a few frames. Never start an old
/// event far down the curve or skip an entire short, fast-profile flight.
pub(crate) fn genie_start_time(now: Instant, observed: Instant, duration: Duration) -> Instant {
    let offset = now
        .saturating_duration_since(observed)
        .min(Duration::from_millis(40))
        .min(duration / 6);
    now.checked_sub(offset).unwrap_or(now)
}

/// Horizontal strips for a top/bottom dock; vertical strips for side docks.
pub(crate) fn genie_split_axis(edge: DockEdge) -> usize {
    if edge.vertical() {
        0
    } else {
        1
    }
}

fn partition(start: i32, end: i32, i: usize, count: usize) -> i32 {
    (i64::from(start) + (i64::from(end) - i64::from(start)) * i as i64 / count.max(1) as i64) as i32
}

pub(crate) fn genie_source_band(
    source: [i32; 2],
    edge: DockEdge,
    index: usize,
    count: usize,
) -> [i32; 4] {
    let axis = genie_split_axis(edge);
    let mut rect = [0, 0, source[0], source[1]];
    rect[axis] = partition(0, source[axis], index, count);
    rect[axis + 2] = partition(0, source[axis], index + 1, count);
    rect
}

/// Precompute the fitted physical endpoints and strip budget once per flight.
/// The animation loop only interpolates these integer rectangles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GeniePath {
    a: [i32; 4],
    b: [i32; 4],
    count: usize,
    edge: DockEdge,
}

impl GeniePath {
    pub(crate) fn new(
        window: [i32; 4],
        icon: [i32; 4],
        source: [i32; 2],
        edge: DockEdge,
        budget: usize,
    ) -> Self {
        let a = live_window_motion_frame(window, icon, 0.0, false, source);
        let b = live_window_motion_frame(window, icon, 1.0, false, source);
        let axis = genie_split_axis(edge);
        let capacity = source[axis]
            .min(a[axis + 2] - a[axis])
            .min(b[axis + 2] - b[axis])
            .max(1) as usize;
        Self {
            a,
            b,
            count: budget.clamp(1, GENIE_MAX_BANDS).min(capacity),
            edge,
        }
    }

    pub(crate) fn single(self) -> Self {
        Self { count: 1, ..self }
    }

    pub(crate) fn frame(self, collapse: f32) -> GenieFrame {
        genie_fitted_frame(self.a, self.b, self.edge, self.count, collapse)
    }
}

pub(crate) fn genie_band_count(
    window: [i32; 4],
    icon: [i32; 4],
    source: [i32; 2],
    edge: DockEdge,
    budget: usize,
) -> usize {
    GeniePath::new(window, icon, source, edge, budget).count
}

#[cfg(test)]
fn genie_frame(
    window: [i32; 4],
    icon: [i32; 4],
    source: [i32; 2],
    edge: DockEdge,
    count: usize,
    collapse: f32,
) -> GenieFrame {
    GeniePath::new(window, icon, source, edge, count).frame(collapse)
}

/// Canonical collapse coordinate: zero is the full app, one is the icon.
/// Restore traverses the identical strip geometry in reverse.
fn genie_fitted_frame(
    a: [i32; 4],
    b: [i32; 4],
    edge: DockEdge,
    count: usize,
    collapse: f32,
) -> GenieFrame {
    let q = if collapse.is_finite() {
        collapse.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut bands = [[0; 4]; GENIE_MAX_BANDS];
    if count == 1 {
        // Single real preview when the compositor or system budget requires it.
        let mix = |x: i32, y: i32| {
            (f64::from(x) + (f64::from(y) - f64::from(x)) * f64::from(q)).round() as i32
        };
        let bounds = [
            mix(a[0], b[0]),
            mix(a[1], b[1]),
            mix(a[2], b[2]),
            mix(a[3], b[3]),
        ];
        bands[0] = bounds;
        return GenieFrame {
            bounds,
            bands,
            count,
        };
    }
    let along = genie_split_axis(edge);
    let cross = 1 - along;
    let near_max = matches!(edge, DockEdge::Bottom | DockEdge::Right);
    let mix = |x: i32, y: i32, t: f32| {
        (f64::from(x) + (f64::from(y) - f64::from(x)) * f64::from(t)).round() as i32
    };
    let curve = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    // Extend the dock-facing edge first, then draw the trailing edge after
    // it; avoid extending when the icon overlaps or lies on the other side.
    let moving_outward = if near_max {
        b[along + 2] >= a[along + 2]
    } else {
        b[along] <= a[along]
    };
    let lead = if moving_outward {
        (q + 0.8 * q * (1.0 - q)).clamp(0.0, 1.0)
    } else {
        q
    };
    let trail = if moving_outward {
        (q - 0.8 * q * (1.0 - q)).clamp(0.0, 1.0)
    } else {
        q
    };
    let (mut lo, mut hi) = if near_max {
        (
            mix(a[along], b[along], trail),
            mix(a[along + 2], b[along + 2], lead),
        )
    } else {
        (
            mix(a[along], b[along], lead),
            mix(a[along + 2], b[along + 2], trail),
        )
    };
    if i64::from(hi) - i64::from(lo) < count as i64 {
        lo = mix(a[along], b[along], q);
        hi = mix(a[along + 2], b[along + 2], q);
    }
    hi = hi.max(lo.saturating_add(count as i32));
    let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for i in 0..count {
        let u = (i as f32 + 0.5) / count as f32;
        let near = if near_max { u } else { 1.0 - u };
        // A smooth spatial ramp is stronger nearest the dock. Equal to q at
        // both endpoints, even on displays with negative coordinates.
        // Blend a linear ramp with a curved ramp; the older double smoothstep
        // concentrated too much movement into the middle on 30–40 Hz PCs.
        let raw = (q + 1.45 * (2.0 * near - 1.0) * q * (1.0 - q)).clamp(0.0, 1.0);
        let phase = raw * 0.65 + curve(raw) * 0.35;
        let mut r = [0; 4];
        r[along] = partition(lo, hi, i, count);
        r[along + 2] = partition(lo, hi, i + 1, count);
        r[cross] = mix(a[cross], b[cross], phase);
        r[cross + 2] = mix(a[cross + 2], b[cross + 2], phase).max(r[cross].saturating_add(1));
        if i > 0 {
            let previous = bands[i - 1];
            let span = r[cross + 2] - r[cross];
            // Extremely off-axis destinations must remain connected. Limit
            // lateral step to at least a one-pixel overlap, not a blank gap.
            if r[cross] >= previous[cross + 2] {
                r[cross] = previous[cross + 2] - 1;
                r[cross + 2] = r[cross].saturating_add(span);
            } else if r[cross + 2] <= previous[cross] {
                r[cross + 2] = previous[cross] + 1;
                r[cross] = r[cross + 2].saturating_sub(span);
            }
        }
        for axis in 0..2 {
            bounds[axis] = bounds[axis].min(r[axis]);
            bounds[axis + 2] = bounds[axis + 2].max(r[axis + 2]);
        }
        bands[i] = r;
    }
    GenieFrame {
        bounds,
        bands,
        count,
    }
}

/// Bound the number of live thumbnail surfaces by source area and available resources.
pub(crate) fn motion_band_budget(
    style: crate::settings::WindowMotionStyle,
    area: i64,
    lightweight: bool,
    constrained: bool,
) -> usize {
    use crate::settings::WindowMotionStyle;
    if constrained || style != WindowMotionStyle::Genie {
        return 1;
    }
    if area >= 8_294_400 {
        return if lightweight { 3 } else { 5 };
    }
    if lightweight {
        5
    } else {
        GENIE_MAX_BANDS
    }
}

/// Distinct one-surface motion uses the identical endpoints in both directions.
pub(crate) fn window_motion_progress(
    style: crate::settings::WindowMotionStyle,
    from: f32,
    to: f32,
    progress: f32,
) -> f32 {
    use crate::settings::WindowMotionStyle;
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    match style {
        WindowMotionStyle::Scale => (from + (to - from) * t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0),
        WindowMotionStyle::Glide => {
            (from + (to - from) * t * t * t * (10.0 + t * (-15.0 + 6.0 * t))).clamp(0.0, 1.0)
        }
        _ => genie_progress(from, to, t),
    }
}

/// Elapsed-time easing separate from the strip geometry, preserving the last
/// displayed collapse coordinate when the user's next action reverses it.
pub(crate) fn genie_progress(from: f32, to: f32, progress: f32) -> f32 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    (from + (to - from) * t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
}

/// Fullscreen covering geometry, allowing oversized borderless surfaces.
pub(crate) fn covers_display(window: [i32; 4], monitor: [i32; 4]) -> bool {
    window[2] > window[0]
        && window[3] > window[1]
        && monitor[2] > monitor[0]
        && monitor[3] > monitor[1]
        && window[0] <= monitor[0].saturating_add(3)
        && window[1] <= monitor[1].saturating_add(3)
        && window[2] >= monitor[2].saturating_sub(3)
        && window[3] >= monitor[3].saturating_sub(3)
}

#[test]
fn fullscreen_coverage_handles_negative_and_oversized_displays() {
    let display = [-1920, 0, 0, 1080];
    assert!(covers_display([-1922, -3, 0, 1082], display));
    assert!(!covers_display([-1920, 0, 0, 1040], display));
    assert!(!covers_display([0, 0, 1920, 1080], display));
}

#[test]
fn motion_styles_and_adaptive_budget_keep_endpoints() {
    use crate::settings::WindowMotionStyle::*;
    for style in [Genie, Scale, Glide, Off] {
        assert_eq!(window_motion_progress(style, 0.0, 1.0, 0.0), 0.0);
        assert_eq!(window_motion_progress(style, 1.0, 0.0, 1.0), 0.0);
        assert_eq!(window_motion_progress(style, 0.0, 1.0, 1.0), 1.0);
    }
    assert_eq!(motion_band_budget(Scale, 2_000_000, false, false), 1);
    assert_eq!(motion_band_budget(Genie, 8_294_400, true, false), 3);
    assert_eq!(motion_band_budget(Genie, 8_294_400, true, true), 1);
}

/// Smart concealment uses the actual dock footprint, not the full display edge.
/// A revealed dock stays up while the pointer is inside it or an explicit
/// launcher/popup is active. Fullscreen windows win unless the user opens a panel.
#[derive(Default)]
pub struct Visibility {
    pub hidden: bool,
    reveal_since: Option<Instant>,
    hide_since: Option<Instant>,
}

#[derive(Clone, Copy)]
pub struct VisibilityInput {
    pub overlap: bool,
    pub fullscreen: bool,
    pub at_edge: bool,
    pub inside: bool,
    pub hold_open: bool,
    pub reveal_delay: Duration,
    pub hide_delay: Duration,
}
impl Visibility {
    pub fn update(&mut self, i: VisibilityInput, now: Instant) -> bool {
        let old = self.hidden;
        if i.hold_open || (!i.overlap && !i.fullscreen) {
            self.hidden = false;
            self.reveal_since = None;
            self.hide_since = None;
        } else if i.fullscreen {
            self.hidden = true;
            self.reveal_since = None;
            self.hide_since = None;
        } else if self.hidden {
            self.hide_since = None;
            if i.at_edge || i.inside {
                let since = *self.reveal_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= i.reveal_delay {
                    self.hidden = false;
                    self.reveal_since = None;
                }
            } else {
                self.reveal_since = None;
            }
        } else {
            self.reveal_since = None;
            if i.inside || i.at_edge {
                self.hide_since = None;
            } else {
                let since = *self.hide_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= i.hide_delay {
                    self.hidden = true;
                    self.hide_since = None;
                }
            }
        }
        old != self.hidden
    }
}

pub fn reveal_edge(
    screen: Rect,
    dock: Rect,
    edge: DockEdge,
    cursor: Pos2,
    sensitivity: u8,
) -> bool {
    let distance = f32::from(sensitivity.clamp(1, 16));
    if !screen.expand(1.0).contains(cursor) {
        return false;
    }
    match edge {
        DockEdge::Bottom => {
            cursor.y >= screen.bottom() - distance
                && cursor.x >= dock.left() - 12.
                && cursor.x <= dock.right() + 12.
        }
        DockEdge::Top => {
            cursor.y <= screen.top() + distance
                && cursor.x >= dock.left() - 12.
                && cursor.x <= dock.right() + 12.
        }
        DockEdge::Left => {
            cursor.x <= screen.left() + distance
                && cursor.y >= dock.top() - 12.
                && cursor.y <= dock.bottom() + 12.
        }
        DockEdge::Right => {
            cursor.x >= screen.right() - distance
                && cursor.y >= dock.top() - 12.
                && cursor.y <= dock.bottom() + 12.
        }
    }
}

/// Pointer influence in icon-width units, with a smooth falloff.
pub fn magnification(distance: f32, radius_pixels: f32, strength: f32) -> f32 {
    1.0 + strength.max(0.0) * (-(distance / radius_pixels.max(1.0)).powi(2)).exp()
}

/// Limit the animation budget to the actual active display mode. Round *up*
/// to nanoseconds so an integer refresh rate is never exceeded by scheduling.
pub fn frame_budget(display_hz: u32, requested_hz: u32, constrained: bool) -> Duration {
    let display = if display_hz > 1 {
        display_hz.min(crate::settings::MAX_REFRESH_HZ)
    } else {
        crate::settings::UNKNOWN_REFRESH_HZ
    };
    let hz = if requested_hz == 0 {
        display
    } else {
        display.min(requested_hz)
    };
    let hz = if constrained { hz.min(30) } else { hz }.max(1);
    Duration::from_nanos(1_000_000_000_u64.div_ceil(u64::from(hz)))
}

pub fn power_saving_effects_constrained(
    battery_saver_mode: bool,
    adaptive_effects: bool,
    battery_saver: bool,
    ac_known: bool,
    ac_online: bool,
) -> bool {
    (battery_saver && (battery_saver_mode || adaptive_effects))
        || (battery_saver_mode && ac_known && !ac_online)
}

pub fn adaptive_low_core_effects(
    adaptive_effects: bool,
    logical_processors: Option<usize>,
) -> bool {
    adaptive_effects && logical_processors.is_some_and(|count| count <= 4)
}

/// Three bounded curves; the existing Gaussian remains the default.
pub fn magnification_curve(distance: f32, radius: f32, strength: f32, curve: u8) -> f32 {
    let x = (distance.abs() / radius.max(1.0)).clamp(0.0, 100.0);
    let falloff = match curve {
        1 => (x.min(1.0) * std::f32::consts::PI).cos() * 0.5 + 0.5,
        2 => (1.0 - x.min(1.0)).powi(2),
        _ => return magnification(distance, radius, strength),
    };
    1.0 + strength.max(0.0) * falloff
}

/// Positive distance from the dock towards the desktop, regardless of edge.
pub fn removal_distance(rect: Rect, edge: DockEdge, cursor: Pos2) -> f32 {
    match edge {
        DockEdge::Bottom => rect.top() - cursor.y,
        DockEdge::Top => cursor.y - rect.bottom(),
        DockEdge::Left => cursor.x - rect.right(),
        DockEdge::Right => rect.left() - cursor.x,
    }
}

/// Dragging towards the desktop makes the dock larger, and vice versa.
pub fn resized_icon(initial: f32, inward_delta: f32) -> f32 {
    (initial + inward_delta * 0.65).clamp(
        *crate::settings::ICON_SIZE.start(),
        *crate::settings::ICON_SIZE.end(),
    )
}

/// Interpolate screen-pixel window bounds with fast initial movement and a
/// gentle arrival. Kept pure for the non-interactive native animation.
pub fn ease_arrival(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// One frame of a window gliding between its place on screen (`t` = 0) and its
/// dock icon (`t` = 1): the rectangle as left, top, right, bottom, and opacity.
#[cfg(test)]
pub fn glide(place: [f32; 4], icon: [f32; 4], t: f32) -> ([f32; 4], f32) {
    let t = t.clamp(0.0, 1.0);
    let eased = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    // The picture keeps its shape, so it ends inside the icon, not stretched.
    let size = |r: [f32; 4]| ((r[2] - r[0]).max(1.0), (r[3] - r[1]).max(1.0));
    let ((w, h), (iw, ih)) = (size(place), size(icon));
    let fit = (iw / w).min(ih / h);
    let scale = 1.0 + (fit - 1.0) * eased;
    let mix = |a: f32, b: f32| a + (b - a) * eased;
    let x = mix((place[0] + place[2]) * 0.5, (icon[0] + icon[2]) * 0.5);
    let y = mix((place[1] + place[3]) * 0.5, (icon[1] + icon[3]) * 0.5);
    let (hw, hh) = (w * scale * 0.5, h * scale * 0.5);
    let opacity = 1.0 - ((t - 0.65) / 0.35).clamp(0.0, 1.0);
    ([x - hw, y - hh, x + hw, y + hh], opacity)
}

// Bounded arithmetic parser for launcher search; no scripting or evaluation of
// executable code. A conversion must use explicit supported unit names.
pub fn quick_result(query: &str) -> Option<String> {
    let query = query.trim();
    if query.len() > 128 || query.is_empty() {
        return None;
    }
    let parts: Vec<_> = query.split_whitespace().collect();
    if parts.len() == 4 && matches!(parts[2].to_ascii_lowercase().as_str(), "to" | "in") {
        let value: f64 = parts[0].parse().ok()?;
        let from = parts[1].to_ascii_lowercase();
        let to = parts[3].to_ascii_lowercase();
        let (value, dim) = match from.as_str() {
            "mm" => (value / 1000., 0),
            "cm" => (value / 100., 0),
            "m" => (value, 0),
            "km" => (value * 1000., 0),
            "in" => (value * 0.0254, 0),
            "ft" => (value * 0.3048, 0),
            "mi" => (value * 1609.344, 0),
            "kg" => (value, 1),
            "g" => (value / 1000., 1),
            "lb" => (value * 0.45359237, 1),
            "oz" => (value * 0.028349523125, 1),
            "c" | "°c" => (value, 2),
            "f" | "°f" => ((value - 32.) * 5. / 9., 2),
            _ => return None,
        };
        let (n, dest) = match to.as_str() {
            "mm" => (value * 1000., 0),
            "cm" => (value * 100., 0),
            "m" => (value, 0),
            "km" => (value / 1000., 0),
            "in" => (value / 0.0254, 0),
            "ft" => (value / 0.3048, 0),
            "mi" => (value / 1609.344, 0),
            "kg" => (value, 1),
            "g" => (value * 1000., 1),
            "lb" => (value / 0.45359237, 1),
            "oz" => (value / 0.028349523125, 1),
            "c" | "°c" => (value, 2),
            "f" | "°f" => (value * 9. / 5. + 32., 2),
            _ => return None,
        };
        return (dim == dest && n.is_finite())
            .then(|| format!("{} {}", format_number(n), parts[3]));
    }
    if !query.bytes().any(|c| b"+-*/()".contains(&c)) {
        return None;
    }
    let mut p = Parser {
        bytes: query.as_bytes(),
        pos: 0,
    };
    let n = p.expression(0)?;
    p.space();
    (p.pos == p.bytes.len() && n.is_finite()).then(|| format_number(n))
}
fn format_number(n: f64) -> String {
    let s = format!("{n:.8}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}
struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl Parser<'_> {
    fn space(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(|b| b.is_ascii_whitespace())
        {
            self.pos += 1;
        }
    }
    fn take(&mut self, ch: u8) -> bool {
        self.space();
        if self.bytes.get(self.pos) == Some(&ch) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expression(&mut self, depth: u8) -> Option<f64> {
        if depth > 16 {
            return None;
        }
        let mut n = self.term(depth)?;
        loop {
            if self.take(b'+') {
                n += self.term(depth)?;
            } else if self.take(b'-') {
                n -= self.term(depth)?;
            } else {
                return Some(n);
            }
        }
    }
    fn term(&mut self, depth: u8) -> Option<f64> {
        let mut n = self.factor(depth)?;
        loop {
            if self.take(b'*') {
                n *= self.factor(depth)?;
            } else if self.take(b'/') {
                let d = self.factor(depth)?;
                if d == 0. {
                    return None;
                }
                n /= d;
            } else {
                return Some(n);
            }
        }
    }
    fn factor(&mut self, depth: u8) -> Option<f64> {
        if depth > 16 {
            return None;
        }
        if self.take(b'-') {
            return Some(-self.factor(depth + 1)?);
        }
        if self.take(b'+') {
            return self.factor(depth + 1);
        }
        if self.take(b'(') {
            let n = self.expression(depth + 1)?;
            return self.take(b')').then_some(n);
        }
        self.space();
        let start = self.pos;
        while self
            .bytes
            .get(self.pos)
            .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
        {
            self.pos += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse()
            .ok()
    }
}

/// Colour of the dock's frosted glass: the Control Center's neutral one, white
/// in light mode and charcoal otherwise.
pub fn glass_base(light: bool) -> [u8; 3] {
    if light {
        [242, 242, 242]
    } else {
        [28, 28, 28]
    }
}

/// How strongly the glass holds back what would drown its text: bright areas under
/// dark glass, dark areas under light glass. The other end stays as it is, so the
/// glass remains just as clear over ordinary windows. 0.5 is the most that keeps
/// brighter things behind the glass brighter.
pub const GLASS_KNEE: f32 = 0.5;

/// Brightness (0 to 1) of a spot behind the glass after that. The renderer does
/// the same with an effect; see `appearance::gaussian`.
#[cfg(test)]
pub fn glass_backdrop(value: f32, light: bool) -> f32 {
    if light {
        1.0 - glass_backdrop(1.0 - value, false)
    } else {
        value - GLASS_KNEE * value * value
    }
}

/// Alpha of the dock's own glass fill. `native` means a real blur is behind it;
/// without one the fill stays strong, because nothing softens the background.
/// The default opacity and transparency give a 35% fill, so windows show through.
pub fn glass_alpha(opacity: u8, transparency: u8, native: bool) -> f32 {
    let clear = f32::from(transparency.min(100)) / 100.0;
    let factor = if native {
        2.55 * (1.0 - clear).powf(1.155)
    } else {
        2.35 - 0.85 * clear
    };
    (f32::from(opacity) * factor).clamp(0.0, 255.0)
}

#[cfg(test)]
mod glass_tests {
    use super::*;

    #[test]
    fn default_glass_is_neutral_and_see_through() {
        let settings = crate::settings::Settings::default();
        let fill = glass_alpha(settings.opacity, settings.glass_transparency, true) / 255.0;
        assert!((fill - 0.35).abs() < 0.01, "{fill}");
        for light in [false, true] {
            let [r, g, b] = glass_base(light);
            assert!(r == g && g == b, "the glass has no colour cast");
        }
    }

    #[test]
    fn more_transparency_never_makes_the_glass_thicker() {
        for native in [false, true] {
            for step in 0..100 {
                assert!(glass_alpha(88, step + 1, native) <= glass_alpha(88, step, native));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hide_reveal_and_fullscreen() {
        let now = Instant::now();
        let mut v = Visibility::default();
        let mut i = VisibilityInput {
            overlap: true,
            fullscreen: false,
            at_edge: false,
            inside: false,
            hold_open: false,
            reveal_delay: Duration::from_millis(100),
            hide_delay: Duration::from_millis(100),
        };
        assert!(!v.update(i, now));
        assert!(v.update(i, now + Duration::from_millis(100)) && v.hidden);
        i.at_edge = true;
        v.update(i, now + Duration::from_millis(110));
        assert!(v.update(i, now + Duration::from_millis(220)) && !v.hidden);
        i.fullscreen = true;
        assert!(v.update(i, now + Duration::from_millis(230)) && v.hidden);
        i.hold_open = true;
        assert!(v.update(i, now + Duration::from_millis(240)) && !v.hidden);
        i.hold_open = false;
        i.fullscreen = false;
        i.overlap = false;
        v.update(i, now + Duration::from_millis(250));
        assert!(!v.hidden);
    }
    #[test]
    fn hidden_dock_reveals_over_its_original_footprint() {
        let now = Instant::now();
        let mut v = Visibility {
            hidden: true,
            ..Default::default()
        };
        let i = VisibilityInput {
            overlap: true,
            fullscreen: false,
            at_edge: false,
            inside: true,
            hold_open: false,
            reveal_delay: Duration::ZERO,
            hide_delay: Duration::ZERO,
        };
        assert!(v.update(i, now));
        assert!(!v.hidden);
    }
    #[test]
    fn dock_motion_helpers_have_bounded_geometry() {
        let screen = Rect::from_min_max(Pos2::ZERO, Pos2::new(1000.0, 800.0));
        let dock = Rect::from_min_max(Pos2::new(300.0, 740.0), Pos2::new(700.0, 790.0));
        assert!(!reveal_edge(
            screen,
            dock,
            DockEdge::Bottom,
            Pos2::new(500.0, 792.0),
            3
        ));
        assert!(reveal_edge(
            screen,
            dock,
            DockEdge::Bottom,
            Pos2::new(500.0, 792.0),
            10
        ));
        assert!(!reveal_edge(
            screen,
            dock,
            DockEdge::Bottom,
            Pos2::new(50.0, 799.0),
            10
        ));
        assert_eq!(
            removal_distance(dock, DockEdge::Bottom, Pos2::new(500.0, 700.0)),
            40.0
        );
        assert_eq!(
            removal_distance(dock, DockEdge::Top, Pos2::new(500.0, 830.0)),
            40.0
        );
        assert_eq!(
            removal_distance(dock, DockEdge::Left, Pos2::new(740.0, 760.0)),
            40.0
        );
        assert_eq!(
            removal_distance(dock, DockEdge::Right, Pos2::new(260.0, 760.0)),
            40.0
        );
        assert_eq!(
            resized_icon(50.0, 1000.0),
            *crate::settings::ICON_SIZE.end()
        );
        assert_eq!(
            resized_icon(50.0, -1000.0),
            *crate::settings::ICON_SIZE.start()
        );
        assert!(magnification(0.0, 70.0, 0.4) > magnification(70.0, 70.0, 0.4));
        assert!(magnification(70.0, 120.0, 0.4) > magnification(70.0, 40.0, 0.4));
        assert_eq!(ease_arrival(-1.0), 0.0);
        assert_eq!(ease_arrival(2.0), 1.0);
        assert!(ease_arrival(0.5) > 0.5);
    }
    #[test]
    fn glide_runs_from_the_window_into_its_icon() {
        let (place, icon) = ([100.0, 200.0, 1100.0, 700.0], [600.0, 20.0, 650.0, 70.0]);
        assert_eq!(glide(place, icon, 0.0), (place, 1.0));
        let (end, opacity) = glide(place, icon, 1.0);
        assert!(opacity.abs() < 0.001);
        assert!(end[0] >= 599.9 && end[1] >= 19.9 && end[2] <= 650.1 && end[3] <= 70.1);
        let mut width = 1000.0;
        for step in 1..=60 {
            let (r, _) = glide(place, icon, step as f32 / 60.0);
            let w = r[2] - r[0];
            assert!(w <= width && width - w < 40.0, "no jumps");
            assert!((w / (r[3] - r[1]) - 2.0).abs() < 0.01, "keeps its shape");
            width = w;
        }
    }

    #[test]
    fn bounded_calculator_and_units() {
        assert_eq!(quick_result("2*(3+4)").as_deref(), Some("14"));
        assert_eq!(quick_result("32 f to c").as_deref(), Some("0 c"));
        assert_eq!(quick_result("1 in to cm").as_deref(), Some("2.54 cm"));
        assert_eq!(quick_result("1/0"), None);
        assert_eq!(quick_result("1 kg to m"), None);
        assert_eq!(quick_result("cmd /c dir"), None);
    }
}

/// Display grouped application windows separately from notification counts.
pub fn window_group_label(count: usize) -> Option<String> {
    match count {
        0 | 1 => None,
        2..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

#[cfg(test)]
#[test]
fn window_group_count_is_bounded_and_only_for_multiple_windows() {
    assert_eq!(window_group_label(0), None);
    assert_eq!(window_group_label(1), None);
    assert_eq!(window_group_label(2).as_deref(), Some("2"));
    assert_eq!(window_group_label(1000).as_deref(), Some("99+"));
}

#[cfg(test)]
#[test]
fn display_frame_budget_never_exceeds_refresh() {
    for hz in [24, 30, 59, 60, 75, 120, 144, 165, 240, 360, 500] {
        for requested in [0, 15, 60, 144, 1000] {
            let effective = if requested == 0 {
                hz
            } else {
                hz.min(requested)
            };
            let budget = frame_budget(hz, requested, false);
            assert!(budget.as_nanos() * u128::from(effective) >= 1_000_000_000);
        }
    }
    assert_eq!(frame_budget(120, 0, true), frame_budget(30, 0, false));
    assert_eq!(frame_budget(0, 0, false), frame_budget(30, 0, false));
}

#[cfg(test)]
#[test]
fn power_saving_effect_limits_follow_the_preferences() {
    assert!(power_saving_effects_constrained(
        true, false, true, true, true
    ));
    assert!(power_saving_effects_constrained(
        false, true, true, true, true
    ));
    assert!(power_saving_effects_constrained(
        true, false, false, true, false
    ));
    assert!(!power_saving_effects_constrained(
        false, false, true, true, true
    ));
    assert!(!power_saving_effects_constrained(
        false, false, false, true, false
    ));
}

#[cfg(test)]
#[test]
fn adaptive_low_core_effects_respect_the_processor_threshold_and_setting() {
    assert!(adaptive_low_core_effects(true, Some(2)));
    assert!(adaptive_low_core_effects(true, Some(4)));
    assert!(!adaptive_low_core_effects(true, Some(5)));
    assert!(!adaptive_low_core_effects(true, None));
    assert!(!adaptive_low_core_effects(false, Some(2)));
}

#[cfg(test)]
#[test]
fn all_magnification_curves_are_bounded() {
    for mode in 0..=2 {
        assert!((magnification_curve(0.0, 80.0, 0.6, mode) - 1.6).abs() < 0.001);
        assert!(magnification_curve(400.0, 80.0, 0.6, mode) < 1.01);
        assert!(
            magnification_curve(25.0, 80.0, 0.6, mode) > magnification_curve(70.0, 80.0, 0.6, mode)
        );
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn dock_spring_tracks_elapsed_time_at_different_refresh_rates() {
        fn simulate(hz: u32) -> f32 {
            let (mut v, mut velocity) = (0.0, 0.0);
            for _ in 0..hz / 5 {
                (v, velocity) = dock_spring(v, velocity, 1.0, 1.0 / hz as f32, 320.0, 0.00001);
            }
            v
        }
        assert!((simulate(30) - simulate(60)).abs() < 0.0001);
        assert!((simulate(60) - simulate(120)).abs() < 0.0001);
        assert!((simulate(60) - simulate(144)).abs() < 0.02);
    }

    #[test]
    fn reversing_a_lifecycle_animation_never_overshoots_and_stops() {
        let (mut v, mut velocity) = (0.0, 0.0);
        for _ in 0..5 {
            (v, velocity) = dock_spring(v, velocity, 1.0, 1.0 / 60.0, 320.0, 0.0015);
        }
        for _ in 0..120 {
            let previous = v;
            (v, velocity) = dock_spring(v, velocity, 0.0, 1.0 / 30.0, 320.0, 0.0015);
            assert!((0.0..=previous).contains(&v));
        }
        assert_eq!((v, velocity), (0.0, 0.0));
    }

    #[test]
    fn idle_gaps_and_lift_turnarounds_are_bounded() {
        assert_eq!(motion_dt(20.0, 1.0), 1.0 / 60.0);
        assert_eq!(motion_dt(f32::NAN, 1.0), 1.0 / 60.0);
        assert_eq!(approach(0.001, 0.0, 0.016, 24.0, 0.002), 0.0);
        assert!(lift_pulse(0.0, 0.65) < 0.00001);
        assert!((lift_pulse(0.325, 0.65) - 1.0).abs() < 0.00001);
        assert!(lift_pulse(0.6499, 0.65) < 0.00001);
    }
}

#[cfg(test)]
#[test]
fn window_flight_finishes_at_actual_icon_or_window() {
    let window = [-1500, 30, -200, 940];
    let icon = [-825, 990, -777, 1038];
    let source = [1300, 910];
    for (from, to, restoring) in [(window, icon, false), (icon, window, true)] {
        for (target, progress) in [(from, 0.0), (to, 1.0)] {
            let r = live_window_motion_frame(from, to, progress, restoring, source);
            assert!(
                r[0] >= target[0] && r[1] >= target[1] && r[2] <= target[2] && r[3] <= target[3]
            );
            assert!((r[0] + r[2] - target[0] - target[2]).abs() <= 1);
            assert!((r[1] + r[3] - target[1] - target[3]).abs() <= 1);
        }
        for n in 0..=100 {
            let r = live_window_motion_frame(from, to, n as f32 / 100.0, restoring, source);
            let (w, h) = (r[2] - r[0], r[3] - r[1]);
            assert!(w > 0 && h > 0);
            assert!((f64::from(w) - f64::from(h) * 1300.0 / 910.0).abs() <= 2.0);
        }
    }
}

#[cfg(test)]
#[test]
fn genie_strips_remain_connected_and_restore_to_full_window() {
    let source = [1300, 910];
    let window = [-1500, 30, -200, 940];
    for (edge, icon) in [
        (DockEdge::Bottom, [-825, 990, -777, 1038]),
        (DockEdge::Top, [-825, -30, -777, 18]),
        (DockEdge::Left, [-1570, 300, -1522, 348]),
        (DockEdge::Right, [-160, 300, -112, 348]),
        (DockEdge::Bottom, [1600, 1280, 1648, 1328]),
    ] {
        let axis = genie_split_axis(edge);
        let cross = 1 - axis;
        for budget in [1, 6, GENIE_MAX_BANDS] {
            let count = genie_band_count(window, icon, source, edge, budget);
            let full = genie_frame(window, icon, source, edge, count, 0.0);
            let small = genie_frame(window, icon, source, edge, count, 1.0);
            assert_eq!(full.bounds, window);
            assert_eq!(
                small.bounds,
                live_window_motion_frame(window, icon, 1.0, false, source)
            );
            for n in 0..=100 {
                let q = n as f32 / 100.0;
                let f = genie_frame(window, icon, source, edge, count, q);
                assert_eq!(f.count, count);
                for (i, band) in f.bands[..count].iter().enumerate() {
                    assert!(band[0] < band[2] && band[1] < band[3]);
                    let src = genie_source_band(source, edge, i, count);
                    assert!(src[axis] < src[axis + 2]);
                    if i > 0 {
                        let prev = f.bands[i - 1];
                        assert_eq!(prev[axis + 2], band[axis]);
                        assert!(prev[cross] < band[cross + 2] && band[cross] < prev[cross + 2]);
                        assert_eq!(
                            genie_source_band(source, edge, i - 1, count)[axis + 2],
                            src[axis]
                        );
                    }
                }
                // Same canonical coordinate regardless of direction.
                assert_eq!(f, genie_frame(window, icon, source, edge, count, q));
            }
            if count > 1 {
                let f = genie_frame(window, icon, source, edge, count, 0.5);
                let width = |r: [i32; 4]| r[cross + 2] - r[cross];
                if matches!(edge, DockEdge::Bottom | DockEdge::Right) {
                    assert!(width(f.bands[0]) > width(f.bands[count - 1]));
                } else {
                    assert!(width(f.bands[0]) < width(f.bands[count - 1]));
                }
            }
        }
    }
    let middle = genie_progress(0.0, 1.0, 0.37);
    assert_eq!(genie_progress(middle, 0.0, 0.0), middle);
    assert_eq!(genie_progress(middle, 0.0, 1.0), 0.0);
    assert_eq!(genie_progress(0.0, 1.0, 1.0), 1.0);
}

#[cfg(test)]
#[test]
fn genie_fixed_canvas_and_outline_match_strip_area() {
    let source = [1300, 910];
    let window = [-1500, 30, -200, 940];
    for (edge, icon) in [
        (DockEdge::Bottom, [-825, 990, -777, 1038]),
        (DockEdge::Top, [-825, -30, -777, 18]),
        (DockEdge::Left, [-1570, 300, -1522, 348]),
        (DockEdge::Right, [-160, 300, -112, 348]),
    ] {
        let canvas =
            genie_canvas(window, icon, source).expect("local motion should fit its canvas");
        for budget in [1, 6, GENIE_MAX_BANDS] {
            for step in 0..=100 {
                let frame = genie_frame(window, icon, source, edge, budget, step as f32 / 100.0);
                assert!(frame.bounds[0] >= canvas[0] && frame.bounds[1] >= canvas[1]);
                assert!(frame.bounds[2] <= canvas[2] && frame.bounds[3] <= canvas[3]);
                let (points, count) = genie_outline(&frame, canvas, edge);
                assert!((4..=GENIE_OUTLINE_MAX).contains(&count));
                let mut twice_area = 0i64;
                for i in 0..count {
                    let [x, y] = points[i];
                    let [nx, ny] = points[(i + 1) % count];
                    assert!(x == nx || y == ny);
                    twice_area += i64::from(x) * i64::from(ny) - i64::from(y) * i64::from(nx);
                }
                let area: i64 = frame.bands[..frame.count]
                    .iter()
                    .map(|r| i64::from(r[2] - r[0]) * i64::from(r[3] - r[1]))
                    .sum();
                assert_eq!(twice_area.abs(), area * 2);
            }
        }
    }
    assert!(genie_canvas(window, [12000, 16000, 12048, 16048], source).is_none());
}

#[cfg(test)]
#[test]
fn genie_deadlines_do_not_replay_missed_frames() {
    let start = Instant::now();
    let interval = Duration::from_millis(25);
    let deadline = genie_next_deadline(start, None, interval);
    assert_eq!(deadline, start + interval);
    let slightly_late = deadline + Duration::from_millis(2);
    assert_eq!(
        genie_next_deadline(slightly_late, Some(deadline), interval),
        deadline + interval
    );
    let very_late = deadline + Duration::from_millis(120);
    assert_eq!(
        genie_next_deadline(very_late, Some(deadline), interval),
        very_late + interval
    );
}

#[cfg(test)]
#[test]
fn genie_native_event_start_has_bounded_latency_compensation() {
    let start = Instant::now();
    let now = start + Duration::from_millis(130);
    assert_eq!(genie_start_time(now, now, Duration::from_millis(400)), now);
    assert_eq!(
        genie_start_time(now, start, Duration::from_millis(400)),
        now - Duration::from_millis(40)
    );
    assert_eq!(
        genie_start_time(now, start, Duration::from_millis(120)),
        now - Duration::from_millis(20)
    );
    let path = GeniePath::new(
        [0, 0, 1200, 800],
        [500, 900, 550, 950],
        [1200, 800],
        DockEdge::Bottom,
        6,
    );
    for step in 0..=100 {
        let q = step as f32 / 100.0;
        assert_eq!(
            path.single().frame(q),
            genie_frame(
                [0, 0, 1200, 800],
                [500, 900, 550, 950],
                [1200, 800],
                DockEdge::Bottom,
                1,
                q
            )
        );
    }
}
