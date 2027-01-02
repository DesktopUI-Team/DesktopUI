//! Compact DesktopUI status surface. All coordinates come from the selected
//! monitor's physical bounds; a separate AppBar reserves shortcut space.
use super::*;
use crate::settings::{
    blend_rgb, contrast_ratio, muted_rgb, notch_opacity_alpha, opaque_rgb, readable_rgb,
    visible_accent_rgb, NotchBlur, NotchLayout, NotchMotion, NOTCH_PANEL_WIDTH,
};

const HEIGHT: f32 = 30.0;
fn rgb_color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[derive(Clone, Copy)]
struct NotchPaintColors {
    background: Color32,
    foreground: Color32,
    muted: Color32,
    accent: Color32,
    hover: Color32,
    icon_surface: Color32,
    charging: Color32,
}
impl NotchPaintColors {
    fn new(settings: &Settings) -> Self {
        let bg = settings.notch_background_rgb();
        let text = readable_rgb(bg);
        let accent = visible_accent_rgb(settings.notch_accent, bg);
        let muted = muted_rgb(bg);
        let tint = |target, amount| {
            let mixed = opaque_rgb(blend_rgb(bg, target, amount));
            if contrast_ratio(mixed, text) >= 4.5 && contrast_ratio(mixed, muted) >= 4.5 {
                mixed
            } else {
                bg
            }
        };
        Self {
            background: rgb_color(bg),
            foreground: rgb_color(text),
            muted: rgb_color(muted),
            accent: rgb_color(accent),
            hover: rgb_color(tint(text, 0.075)),
            icon_surface: rgb_color(tint(accent, 0.15)),
            charging: rgb_color(visible_accent_rgb([93, 213, 155], bg)),
        }
    }
}
const BUTTON: f32 = 31.0;

// Physical layout and battery flags are shared with native/topbar.cpp.
const BATTERY_WIDTH: f32 = 56.0;
const BATTERY_PERCENT_WIDTH: f32 = 42.0;
const BATTERY_INSIDE: u32 = 1;
const BATTERY_CHARGING: u32 = 2;
const BATTERY_AC: u32 = 4;
const BATTERY_ABSENT: u32 = 8;
const BATTERY_ACTION: i32 = 6;
const BATTERY_RIGHT_CLICK: i32 = 9;
const MEDIA_OPEN: i32 = 10;
const MEDIA_PREVIOUS: i32 = 11;
const MEDIA_NEXT: i32 = 12;
const MEDIA_PLAY: i32 = 13;
const MEDIA_PAUSE: i32 = 14;
// Click event only; this is never submitted as a drawable item.
const MEDIA_RETURN: i32 = 15;
const TIMER_ACTION: i32 = 19;
const HUB_ACTION: i32 = 20;
// Action-specific flag: MEDIA_OPEN has a cover and a two-line label.
const MEDIA_DETAILS: u32 = 16;
const MEDIA_COVER_SIZE: f32 = 24.0;
const MEDIA_TEXT_INSET: f32 = 34.0;
const MEDIA_MAX_WIDTH: f32 = 480.0;
const MEDIA_MIN_DETAILS_WIDTH: f32 = 94.0;

fn item_slot(action: i32) -> i32 {
    match action {
        5 | 16 => 0,
        MEDIA_OPEN..=MEDIA_PAUSE | TIMER_ACTION | HUB_ACTION => 2,
        _ => 1,
    }
}

fn item_label(action: i32) -> &'static str {
    match action {
        0 => "Date & Time",
        1 => "Control Center",
        2 => "Universal Search",
        TIMER_ACTION => "Focus Timer",
        HUB_ACTION => "DesktopUI Activity Hub",
        3 | 8 => "Internet",
        4 | MEDIA_PLAY => "Play",
        7 | MEDIA_PAUSE => "Pause",
        5 => "File Explorer",
        17 => "CalenderUI",
        18 => "Windows Widgets",
        16 => "Beta: TopBar is experimental. Some Windows configurations may behave differently.",
        BATTERY_ACTION => "Battery",
        MEDIA_OPEN => "Open Control Center",
        MEDIA_PREVIOUS => "Previous Track",
        MEDIA_NEXT => "Next Track",
        _ => "",
    }
}

#[derive(Clone, Copy)]
enum BatteryClick {
    Placement,
    Visibility,
}

fn change_battery_percentage(settings: &mut Settings, click: BatteryClick) {
    match click {
        BatteryClick::Placement => {
            settings.top_bar_battery_percent_inside = !settings.top_bar_battery_percent_inside;
            settings.top_bar_battery_percent = true;
        }
        BatteryClick::Visibility => {
            settings.top_bar_battery_percent = !settings.top_bar_battery_percent;
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NativeItem {
    action: i32,
    left: i32,
    right: i32,
    text: [u16; 64],
    charge: i32,
    battery_flags: u32,
    artist: [u16; 64],
}

const _: () = assert!(std::mem::size_of::<NativeItem>() == 276);

// Preserve complete UTF-16 characters when shortening labels for the C ABI.
fn encode_label(label: &str) -> [u16; 64] {
    let mut out = [0u16; 64];
    let mut n = 0;
    for ch in label.chars().filter(|c| !c.is_control()) {
        if n + ch.len_utf16() > 62 {
            out[n] = 0x2026;
            break;
        }
        let end = n + ch.len_utf16();
        ch.encode_utf16(&mut out[n..end]);
        n = end;
    }
    out
}

fn decode_label(label: &[u16; 64]) -> String {
    let len = label.iter().position(|v| *v == 0).unwrap_or(label.len());
    String::from_utf16_lossy(&label[..len])
}

impl NativeItem {
    fn new(action: i32, left: i32, right: i32, label: &str) -> Self {
        Self {
            action,
            left,
            right,
            text: encode_label(label),
            charge: -1,
            battery_flags: 0,
            artist: [0; 64],
        }
    }
}

struct BatteryDisplay {
    text: String,
    charge: i32,
    flags: u32,
    width: f32,
}

impl BatteryDisplay {
    fn new(power: &PowerState, settings: &Settings) -> Self {
        let absent = power.battery_present == Some(false);
        let charge = if absent {
            -1
        } else {
            power.percent.map_or(-1, |p| i32::from(p.min(100)))
        };
        let show = settings.top_bar_battery_percent && charge >= 0;
        let inside = show && settings.top_bar_battery_percent_inside;
        let text = if absent {
            "ARC".to_owned()
        } else if show {
            format!("{charge}%")
        } else {
            String::new()
        };
        let mut flags = 0;
        if inside {
            flags |= BATTERY_INSIDE;
        }
        if power.charging && !absent {
            flags |= BATTERY_CHARGING;
        }
        if power.ac_online {
            flags |= BATTERY_AC;
        }
        if absent {
            flags |= BATTERY_ABSENT;
        }
        Self {
            text,
            charge,
            flags,
            width: BATTERY_WIDTH
                + if show && !inside {
                    BATTERY_PERCENT_WIDTH
                } else {
                    0.0
                },
        }
    }
}

extern "C" {
    fn cd_bar_begin();
    fn cd_bar_end() -> i32;
    fn cd_bar_offer_tooltip(
        owner: isize,
        monitor: isize,
        slot: i32,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        label: *const u16,
        label_length: usize,
    );
    fn cd_bar_abort_monitor(monitor: isize);
    fn cd_bar_update(
        monitor: isize,
        slot: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        visible: i32,
        items: *const NativeItem,
        count: i32,
        artwork_rgba: *const u8,
        artwork_bytes: usize,
        artwork_width: i32,
        artwork_height: i32,
    ) -> i32;
}

fn bar_rect(mut bounds: RECT, scale: f32) -> RECT {
    bounds.bottom = (bounds.top + (HEIGHT * scale).round().max(1.0) as i32).min(bounds.bottom);
    bounds
}

fn render_bounds(full: RECT, scale: f32, reserved: Option<RECT>) -> RECT {
    // AppBar negotiates a work area, not the dimensions of a render target.
    // Preserve the approved vertical offset while laying out artwork over
    // the complete physical monitor width.
    if let Some(strip) =
        reserved.filter(|r| r.top >= full.top && r.bottom <= full.bottom && r.top < r.bottom)
    {
        RECT {
            top: strip.top,
            bottom: strip.bottom,
            ..full
        }
    } else {
        bar_rect(full, scale)
    }
}

pub(super) fn bar_bounds(mon: Mon) -> RECT {
    render_bounds(
        mon.full,
        mon.scale(),
        platform::topbar_appbar::reserved_rect(mon.full),
    )
}

fn center_media_size(room: i32, scale: f32, text_width: f32) -> Option<(i32, i32)> {
    let px = |dip: f32| (dip * scale).round().max(1.0) as i32;
    let available = room.min(px(MEDIA_MAX_WIDTH));
    if available < px(60.0) {
        return None;
    }
    let transport = px(BUTTON);
    let details = px(MEDIA_MIN_DETAILS_WIDTH);
    // Keep full transport controls when they fit with the details; otherwise
    // keep play/pause, falling back to a compact label on very narrow screens.
    let buttons = if available >= details + 3 * transport {
        3
    } else if available >= px(80.0) {
        1
    } else {
        0
    };
    if available < details + buttons * transport {
        return Some((
            available.min(px(if buttons == 1 { 80.0 } else { 60.0 })),
            buttons,
        ));
    }
    let text_width = if text_width.is_finite() {
        text_width.max(0.0)
    } else {
        0.0
    };
    // Extra padding allows for font metrics and the legibility outline in
    // both DirectWrite and egui. Quantize in logical points, never beyond room.
    let requested =
        ((MEDIA_TEXT_INSET + 4.0 + text_width + 10.0).max(MEDIA_MIN_DETAILS_WIDTH) / 8.0).ceil()
            * 8.0;
    let width = (px(requested.min(MEDIA_MAX_WIDTH)) + buttons * transport).min(available);
    Some((width, buttons))
}

fn native_items(
    w: i32,
    scale: f32,
    settings: &Settings,
    battery: &BatteryDisplay,
    clock: &str,
    wifi_off: bool,
    playing: bool,
    center_title: Option<&str>,
    center_artist: &str,
    center_text_width: f32,
) -> Vec<NativeItem> {
    let px = |dip: f32| (dip * scale).round().max(1.0) as i32;
    let left = px(8.0);
    let mut right = (w - left).max(0);
    let mut items = Vec::new();
    let file_right = left + px(52.0);
    // Give the status controls priority over decorative clock space.
    let mut required = px(32.0);
    for enabled in [
        settings.top_bar_search,
        settings.top_bar_wifi,
        settings.widget_calendar,
        settings.show_widgets,
    ] {
        if enabled {
            required += px(BUTTON);
        }
    }
    if settings.widget_battery && settings.top_bar_battery {
        required += px(battery.width);
    }
    let file_fits = settings.top_bar_file && right >= file_right + px(2.0) + required;
    let beta_fits = file_fits && right >= file_right + px(48.0) + required;
    let boundary = if beta_fits {
        file_right + px(48.0)
    } else if file_fits {
        file_right + px(2.0)
    } else {
        left
    };
    if file_fits {
        items.push(NativeItem::new(5, left, file_right, "File"));
        if beta_fits {
            items.push(NativeItem::new(16, file_right, boundary, "Beta"));
        }
    }
    let clock_width = if settings.top_bar_date && settings.show_clock {
        176.0
    } else {
        100.0
    };
    let show_clock = settings.widget_clock
        && !clock.is_empty()
        && right - boundary >= required + px(clock_width);
    let mut add = |action: i32, label: &str, width: f32, battery: Option<&BatteryDisplay>| {
        let width = px(width);
        if right - width < boundary {
            return;
        }
        let mut item = NativeItem::new(action, right - width, right, label);
        if let Some(battery) = battery {
            item.charge = battery.charge;
            item.battery_flags = battery.flags;
        }
        items.push(item);
        right -= width;
    };
    if show_clock {
        add(0, clock, clock_width, None);
    }
    add(1, "", 32.0, None);
    if settings.widget_calendar {
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        add(17, &now.wDay.to_string(), BUTTON, None);
    }
    if settings.show_widgets {
        add(18, "", BUTTON, None);
    }
    if settings.top_bar_search {
        add(2, "", BUTTON, None);
    }
    if settings.widget_battery && settings.top_bar_battery {
        add(BATTERY_ACTION, &battery.text, battery.width, Some(battery));
    }
    if settings.top_bar_wifi {
        add(if wifi_off { 8 } else { 3 }, "", BUTTON, None);
    }
    if let Some(title) = center_title {
        // Reserve only the symmetric space between File and status controls.
        // Never move the player off center to squeeze it into a gap.
        let mid = w / 2;
        let room = 2 * (mid - boundary).min(right - mid).max(0) - px(16.0);
        if let Some((width, buttons)) = center_media_size(room, scale, center_text_width) {
            let mut x = mid - width / 2;
            let end = x + width;
            let transport = px(BUTTON);
            let full = buttons == 3;
            let compact = buttons == 1;
            let text_end = end - buttons * transport;
            let details = text_end - x >= px(MEDIA_MIN_DETAILS_WIDTH);
            let label = if details { title } else { "Media" };
            let mut media = NativeItem::new(MEDIA_OPEN, x, text_end, label);
            if details {
                media.battery_flags = MEDIA_DETAILS;
                media.artist = encode_label(center_artist);
            }
            items.push(media);
            x = text_end;
            if full {
                items.push(NativeItem::new(MEDIA_PREVIOUS, x, x + transport, ""));
                x += transport;
            }
            if full || compact {
                items.push(NativeItem::new(
                    if playing { MEDIA_PAUSE } else { MEDIA_PLAY },
                    x,
                    x + transport,
                    "",
                ));
                x += transport;
            }
            if full {
                items.push(NativeItem::new(MEDIA_NEXT, x, end, ""));
            }
        }
    }
    items
}

/// Keep a fixed centered footprint between the two transparent status groups.
fn activity_bounds(
    items: &[NativeItem],
    width: i32,
    scale: f32,
    layout: NotchLayout,
) -> Option<(i32, i32)> {
    let px = |dip: f32| (dip * scale).round().max(1.0) as i32;
    let left = items
        .iter()
        .filter(|i| item_slot(i.action) == 0)
        .map(|i| i.right)
        .max()
        .unwrap_or(0)
        + px(8.0);
    let right = items
        .iter()
        .filter(|i| item_slot(i.action) == 1)
        .map(|i| i.left)
        .min()
        .unwrap_or(width)
        - px(8.0);
    let mid = width / 2;
    let room = 2 * (mid - left).min(right - mid).max(0);
    let size = room.min(px(layout.envelope()));
    (size >= px(64.0)).then_some((mid - size / 2, mid - size / 2 + size))
}

/// On narrow/high-DPI monitors, give the real notch a small protected center
/// gap. Retain every status item that fits; the notch itself is a Control
/// Center button, so the right-side duplicate can be omitted if necessary.
fn reserve_notch_space(items: &mut Vec<NativeItem>, width: i32, scale: f32, layout: NotchLayout) {
    let wanted = (layout.idle_width * scale).round() as i32;
    if activity_bounds(items, width, scale, layout).is_some_and(|(l, r)| r - l >= wanted) {
        return;
    }
    let gap = ((layout.idle_width + 16.0) * scale).round() as i32;
    let gap = gap.min(width.max(0));
    let left = width / 2 - gap / 2;
    let right = left + gap;
    items.retain(|item| item.right <= left || item.left >= right);
}

/// Pixel-perfect, centered silhouette: sloped shoulders at the screen edge,
/// straight body, and a curved lower edge. Rows with equal extents are merged
/// so Windows only needs a small number of region pieces during an animation.
pub(super) fn notch_regions(
    bounds: (i32, i32, i32, i32),
    scale: f32,
) -> Vec<crate::geometry::HitRegion> {
    let (l, t, r, b) = bounds;
    let width = r - l;
    let height = b - t;
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let shoulder = (12.0 * scale)
        .min(width as f32 / 6.0)
        .min(height as f32 / 3.0);
    let radius = (18.0 * scale)
        .min(width as f32 / 5.0)
        .min(height as f32 / 3.0);
    let mut regions: Vec<crate::geometry::HitRegion> = Vec::new();
    let mut append = |first: i32, end: i32, inset: i32| {
        let inset = inset.min((width - 1) / 2);
        let (a, z) = (l + inset, r - inset);
        if let Some(last) = regions.last_mut() {
            if last.bounds.0 == a && last.bounds.2 == z && last.bounds.3 == t + first {
                last.bounds.3 = t + end;
                return;
            }
        }
        regions.push(crate::geometry::HitRegion::rect((a, t + first, z, t + end)));
    };
    let inset_at = |row: i32| {
        let y = row as f32 + 0.5;
        let f = (y / shoulder.max(1.0)).clamp(0.0, 1.0);
        let side = shoulder * f * f * (3.0 - 2.0 * f);
        let dy = (y - (height as f32 - radius)).max(0.0).min(radius);
        let bottom = radius - (radius * radius - dy * dy).max(0.0).sqrt();
        (side + bottom).round() as i32
    };
    // The straight middle is a single band. During a 300%-DPI Control
    // Center reveal there is no reason to walk hundreds of identical rows.
    let top_end = (shoulder.max(1.0) - 0.5).ceil().clamp(0.0, height as f32) as i32;
    let bottom_start = (height as f32 - radius - 0.5)
        .ceil()
        .clamp(top_end as f32, height as f32) as i32;
    for row in 0..top_end {
        append(row, row + 1, inset_at(row));
    }
    if top_end < bottom_start {
        append(top_end, bottom_start, inset_at(top_end));
    }
    for row in bottom_start..height {
        append(row, row + 1, inset_at(row));
    }
    regions
}

/// A normal titled maximized application must not hide the notch. A
/// borderless foreground surface covering this monitor (even if marked
/// maximized) and conventional fullscreen windows do. Other displays stay
/// visible. This intentionally uses geometry/style, not app-name guesses.
fn notch_fullscreen_cover(foreground: Option<(RECT, bool)>, borderless: bool, full: RECT) -> bool {
    foreground.is_some_and(|(r, maximized)| {
        (!maximized || borderless)
            && crate::dock_features::covers_display(
                [r.left, r.top, r.right, r.bottom],
                [full.left, full.top, full.right, full.bottom],
            )
    })
}

// A finite, time-based transition avoids overshoot across neighboring controls
// and does not depend on the bottom dock's magnification or visibility spring.
// Retarget from the currently displayed width, never restart for a track change
// with the same target width. No animation repaint is needed once settled.
const ACTIVITY_EXPAND: Duration = Duration::from_millis(390);
const ACTIVITY_COLLAPSE: Duration = Duration::from_millis(340);

#[derive(Clone, Copy)]
struct ActivityMotion {
    from: f32,
    target: f32,
    started: Instant,
    duration: Duration,
    profile: NotchMotion,
}

impl ActivityMotion {
    fn at(width: f32, now: Instant) -> Self {
        Self {
            from: width,
            target: width,
            started: now,
            duration: Duration::ZERO,
            profile: NotchMotion::Adaptive,
        }
    }

    fn width(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= self.duration {
            return self.target;
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        self.from + (self.target - self.from) * self.profile.ease(t)
    }

    fn retarget(
        &mut self,
        target: f32,
        now: Instant,
        animate: bool,
        scale: f32,
        speed: f32,
        profile: NotchMotion,
    ) {
        if !animate {
            if self.target != target || self.from != target {
                *self = Self::at(target, now);
            }
        } else if (target - self.target).abs() >= 0.5 {
            let from = self.width(now);
            let distance = (target - from).abs() / scale.max(0.1);
            if distance < 0.5 {
                *self = Self::at(target, now);
                return;
            }
            // Small hover changes finish sooner than a full start/stop
            // transition; timings are independent of DPI and frame rate.
            let full = if target > from {
                ACTIVITY_EXPAND
            } else {
                ACTIVITY_COLLAPSE
            };
            let fraction = (distance / 148.0).clamp(0.0, 1.0).sqrt();
            let duration = Duration::from_millis(
                ((full.as_millis() as f32 * fraction).max(140.0) / speed.max(0.5))
                    .round()
                    .max(70.0) as u64,
            );
            *self = Self {
                from,
                target,
                started: now,
                duration,
                profile,
            };
        }
    }

    fn moving(&self, now: Instant) -> bool {
        self.from != self.target && now.saturating_duration_since(self.started) < self.duration
    }
}

#[derive(Clone, Copy)]
struct NotchFrameSample {
    at: Instant,
    width: f32,
    envelope: f32,
    scale_bits: u32,
}

impl NotchFrameSample {
    fn choose(
        previous: Option<Self>,
        now: Instant,
        width: f32,
        envelope: f32,
        scale: f32,
        moving: bool,
        interval: Duration,
    ) -> Self {
        if let Some(old) = previous {
            if moving
                && old.envelope == envelope
                && old.scale_bits == scale.to_bits()
                && now.saturating_duration_since(old.at) < interval
            {
                return old;
            }
        }
        Self {
            at: now,
            width,
            envelope,
            scale_bits: scale.to_bits(),
        }
    }
}

/// Current and at most one outgoing visual snapshot, shared by all
/// configured notches. Each retains its own title, artist and cover.
/// The outgoing texture handle is released when its transition completes.
#[derive(Clone)]
struct NotchTrack {
    artwork: Option<TextureHandle>,
    // Reuse the encoded item and texture while playback metadata has not changed.
    metadata: Arc<(String, String, String, String)>,
    // Decode once at a metadata change instead of every animation frame.
    labels: Arc<(String, String)>,
}

impl NotchTrack {
    fn same_song(&self, other: &Self) -> bool {
        self.metadata.0 == other.metadata.0
            && self.metadata.1 == other.metadata.1
            && self.metadata.3 == other.metadata.3
    }
}

#[derive(Clone)]
struct NotchMediaFade {
    track: Option<NotchTrack>,
    outgoing: Option<NotchTrack>,
    song_since: Instant,
    song_duration: Duration,
    song_profile: NotchMotion,
    play_profile: NotchMotion,
    from: f32,
    playing: bool,
    since: Instant,
    duration: Duration,
}

impl NotchMediaFade {
    fn new(now: Instant) -> Self {
        Self {
            track: None,
            outgoing: None,
            song_since: now,
            song_duration: Duration::ZERO,
            song_profile: NotchMotion::Adaptive,
            play_profile: NotchMotion::Adaptive,
            from: 0.0,
            playing: false,
            since: now,
            duration: Duration::ZERO,
        }
    }

    fn opacity(&self, now: Instant) -> f32 {
        let target = if self.playing { 1.0 } else { 0.0 };
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed >= self.duration {
            return target;
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        self.from + (target - self.from) * self.play_profile.ease(t)
    }

    fn song_mix(&self, now: Instant) -> f32 {
        if self.outgoing.is_none() || self.song_duration.is_zero() {
            return 1.0;
        }
        self.song_profile.ease(
            now.saturating_duration_since(self.song_since).as_secs_f32()
                / self.song_duration.as_secs_f32(),
        )
    }

    fn moving(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) < self.duration || self.song_mix(now) < 1.0
    }

    fn update(
        &mut self,
        live: Option<NotchTrack>,
        now: Instant,
        animate: bool,
        speed: f32,
        profile: NotchMotion,
    ) {
        let playing = live.is_some();
        if !animate {
            self.playing = playing;
            self.track = live;
            self.outgoing = None;
            self.song_duration = Duration::ZERO;
            self.from = if playing { 1.0 } else { 0.0 };
            self.since = now;
            self.duration = Duration::ZERO;
            return;
        }
        if self.song_mix(now) >= 1.0 {
            self.outgoing = None;
        }
        if playing != self.playing {
            let from = self.opacity(now);
            self.from = from;
            self.playing = playing;
            self.since = now;
            self.play_profile = profile;
            self.duration = Duration::from_millis(
                ((if playing { 270.0_f32 } else { 250.0_f32 }) / speed.max(0.5)).round() as u64,
            );
        }
        if let Some(live) = live {
            if let Some(current) = self.track.as_ref().filter(|track| !track.same_song(&live)) {
                // Rapid skips retain the dominant visible snapshot rather
                // than building an unbounded queue of album textures.
                let prior = if self.song_mix(now) < 0.5 {
                    self.outgoing.as_ref().unwrap_or(current)
                } else {
                    current
                };
                self.outgoing = if prior.same_song(&live) || self.opacity(now) < 0.01 {
                    None
                } else {
                    Some(prior.clone())
                };
                self.song_since = now;
                self.song_profile = profile;
                self.song_duration =
                    Duration::from_millis((260.0_f32 / speed.max(0.5)).round().max(80.0) as u64);
            }
            // A late thumbnail for the same song updates the incoming
            // snapshot without starting a second song-change animation.
            self.track = Some(live);
        } else if self.opacity(now) <= 0.0 {
            self.track = None;
            self.outgoing = None;
        }
    }
}

fn activity_media_item(bounds: (i32, i32), scale: f32, title: &str, artist: &str) -> NativeItem {
    let mut item = NativeItem::new(MEDIA_OPEN, bounds.0, bounds.1, title);
    // Even the minimum hub width has room for the cover and a clipped text
    // line. Draw the cover during the entire reveal instead of introducing
    // it abruptly at the old, wide-layout threshold.
    if (bounds.1 - bounds.0) as f32 >= (MEDIA_TEXT_INSET + 12.0) * scale {
        item.battery_flags = MEDIA_DETAILS;
        item.artist = encode_label(artist);
    }
    item
}

fn activity_span(width: i32, scale: f32, available: f32, spring_width: f32) -> (i32, i32) {
    let span = spring_width
        .round()
        .clamp((64.0 * scale).min(available), available) as i32;
    let left = width / 2 - span / 2;
    (left, left + span)
}

#[cfg(test)]
fn append_activity(
    items: &mut Vec<NativeItem>,
    bounds: (i32, i32),
    scale: f32,
    media: Option<(&str, &str, bool)>,
    hover: bool,
    timer: Option<&str>,
) {
    let (left, right) = bounds;
    if let Some((title, artist, can_pause)) = media {
        if hover {
            let transport = (BUTTON * scale).round() as i32;
            let button = can_pause && right - left >= (128.0 * scale).round() as i32;
            let end = if button { right - transport } else { right };
            let mut item = NativeItem::new(MEDIA_OPEN, left, end, title);
            if end - left >= (MEDIA_MIN_DETAILS_WIDTH * scale).round() as i32 {
                item.battery_flags = MEDIA_DETAILS;
                item.artist = encode_label(artist);
            }
            items.push(item);
            if button {
                items.push(NativeItem::new(MEDIA_PAUSE, end, right, ""));
            }
        } else {
            items.push(NativeItem::new(HUB_ACTION, left, right, "♫  Playing"));
        }
    } else if let Some(timer) = timer {
        items.push(NativeItem::new(TIMER_ACTION, left, right, timer));
    } else {
        items.push(NativeItem::new(HUB_ACTION, left, right, "Activity"));
    }
}

// The composition targets have their own origins. Keep the original
// monitor-relative items unchanged for popup placement and action dispatch.
fn native_cluster(items: &[NativeItem], slot: i32) -> Option<(i32, i32, Vec<NativeItem>)> {
    let mut cluster: Vec<_> = items
        .iter()
        .copied()
        .filter(|i| item_slot(i.action) == slot)
        .collect();
    let left = cluster.iter().map(|i| i.left).min()?;
    let right = cluster.iter().map(|i| i.right).max()?;
    for item in &mut cluster {
        item.left -= left;
        item.right -= left;
    }
    Some((left, right - left, cluster))
}

#[cfg(test)]
fn claim(right: &mut f32, left: f32, y: f32, width: f32, height: f32) -> Option<Rect> {
    if *right - width < left {
        return None;
    }
    let rect = Rect::from_min_size(pos2(*right - width, y), vec2(width, height));
    *right -= width;
    Some(rect)
}

/// Record only visible item bounds in the native region. The empty middle
/// of the full-width viewport is neither painted nor a mouse hit target.
fn topbar_region(
    rect: Rect,
    origin: Pos2,
    ppp: f32,
    width: i32,
    height: i32,
) -> crate::geometry::HitRegion {
    crate::geometry::HitRegion::rect(crate::geometry::pixel_rect(
        rect.expand(1.0),
        origin,
        ppp,
        width,
        height,
    ))
}

fn topbar_button(ui: &Ui, rect: Rect, id: Id, label: &str, fg: Color32) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if label != "DesktopUI Activity Hub"
        && label != "Open Control Center"
        && (response.hovered() || response.is_pointer_button_down_on())
    {
        ui.painter()
            .rect_filled(rect.shrink(2.0), 6.0, Color32::from_rgb(64, 71, 86));
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect.shrink(2.0), 4.0, Stroke::new(1.0_f32, fg));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn outlined_text(
    p: &Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    fg: Color32,
    shadow: Color32,
) {
    // A one-pixel contrast edge, not a background, helps over bright or dark wallpapers.
    for offset in [
        vec2(-1.2, 0.0),
        vec2(1.2, 0.0),
        vec2(0.0, -1.2),
        vec2(0.0, 1.2),
        vec2(-0.9, -0.9),
        vec2(0.9, 0.9),
        vec2(-0.9, 0.9),
        vec2(0.9, -0.9),
    ] {
        p.text(at + offset, align, text, FontId::proportional(size), shadow);
    }
    p.text(at, align, text, FontId::proportional(size), fg);
    p.text(
        at + vec2(0.35, 0.0),
        align,
        text,
        FontId::proportional(size),
        fg,
    );
}

fn fit_media_line(
    p: &Painter,
    rect: Rect,
    value: &str,
    size: f32,
    color: Color32,
    shadow: Color32,
) {
    if !rect.is_positive() {
        return;
    }
    let painter = p.with_clip_rect(rect);
    let font = FontId::proportional(size);
    let chars: Vec<char> = value.chars().collect();
    let width = (rect.width() - 2.0).max(0.0);
    let layout = |n: usize, ellipsis: bool| {
        let mut label: String = chars[..n].iter().collect();
        if ellipsis {
            label.push('…');
        }
        painter.layout_no_wrap(label, font.clone(), color)
    };
    let mut label: String = chars.iter().collect();
    if layout(chars.len(), false).size().x > width {
        let (mut lo, mut hi) = (0, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if layout(mid, true).size().x <= width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        label = chars[..lo].iter().collect();
        label.push('…');
    }
    let at = pos2(rect.left() + 1.0, rect.center().y);
    // Keep the two independently clipped lines legible over wallpapers.
    for offset in [
        vec2(-0.8, 0.0),
        vec2(0.8, 0.0),
        vec2(0.0, 0.8),
        vec2(0.0, -0.8),
    ] {
        painter.text(
            at + offset,
            Align2::LEFT_CENTER,
            &label,
            font.clone(),
            shadow,
        );
    }
    painter.text(at, Align2::LEFT_CENTER, &label, font, color);
}

fn paint_media_details(
    p: &Painter,
    rect: Rect,
    item: &NativeItem,
    artwork: Option<&TextureHandle>,
    fg: Color32,
    shadow: Color32,
) {
    let p = p.with_clip_rect(rect);
    // The backing belongs to the cover only; the rest of TopBar is transparent.
    let scale = rect.height() / HEIGHT;
    let side = MEDIA_COVER_SIZE * scale;
    let cover = Rect::from_min_size(
        pos2(rect.left() + 3.0 * scale, rect.center().y - side / 2.0),
        vec2(side, side),
    );
    p.rect_filled(cover, 4.0 * scale, Color32::from_rgb(35, 42, 52));
    if let Some(texture) = artwork {
        let [w, h] = texture.size();
        if w > 0 && h > 0 {
            let factor = side / w.max(h) as f32;
            let fitted =
                Rect::from_center_size(cover.center(), vec2(w as f32 * factor, h as f32 * factor));
            p.image(
                texture.id(),
                fitted,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    } else {
        let c = cover.center();
        p.circle_filled(c + vec2(-2.5, 4.0) * scale, 2.8 * scale, fg);
        p.line_segment(
            [c + vec2(0.0, 4.0) * scale, c + vec2(0.0, -6.5) * scale],
            Stroke::new(1.7 * scale, fg),
        );
        p.line_segment(
            [c + vec2(0.0, -6.5) * scale, c + vec2(5.0, -3.8) * scale],
            Stroke::new(1.7 * scale, fg),
        );
    }
    let text_left = rect.left() + MEDIA_TEXT_INSET * scale;
    let text_right = rect.right() - 4.0 * scale;
    let title = Rect::from_min_max(
        pos2(text_left, rect.top() + 1.0 * scale),
        pos2(text_right, rect.top() + 15.0 * scale),
    );
    let artist = Rect::from_min_max(
        pos2(text_left, rect.top() + 15.0 * scale),
        pos2(text_right, rect.bottom() - 1.0 * scale),
    );
    fit_media_line(
        &p,
        title,
        &decode_label(&item.text),
        12.0 * scale,
        fg,
        shadow,
    );
    let ink = Color32::from_rgb(224, 227, 234);
    let size = 10.0 * scale;
    let attribution = decode_label(&item.artist);
    let attribution = if let Some((name, source)) = attribution.rsplit_once(" • ") {
        let font = FontId::proportional(size);
        platform::media::fit_artist_source(name, source, |label| {
            p.layout_no_wrap(label.to_owned(), font.clone(), ink)
                .size()
                .x
                <= (artist.width() - 2.0).max(0.0)
        })
    } else {
        attribution
    };
    fit_media_line(&p, artist, &attribution, size, ink, shadow);
}

fn paint_battery(p: &Painter, r: Rect, battery: &BatteryDisplay, fg: Color32, shadow: Color32) {
    // Keep the battery anchored while the percentage moves between modes.
    let c = pos2(r.right() - BATTERY_WIDTH + 20.0, r.center().y);
    let body = Rect::from_center_size(c, vec2(34.0, 16.0));
    let inside = battery.flags & (BATTERY_INSIDE | BATTERY_ABSENT) != 0;
    let charging = battery.flags & BATTERY_CHARGING != 0;
    let ac = battery.flags & BATTERY_AC != 0;
    let green = Color32::from_rgb(64, 217, 140);
    // Only the small battery enclosure has a contrast track. The TopBar
    // itself stays completely transparent.
    p.rect_filled(body, 4.0, Color32::from_rgb(20, 28, 38));
    p.rect_stroke(body, 4.0, Stroke::new(2.6_f32, shadow));
    if battery.charge > 0 {
        let inner = body.shrink(2.0);
        let fill = Rect::from_min_size(
            inner.min,
            vec2(
                inner.width() * battery.charge as f32 / 100.0,
                inner.height(),
            ),
        );
        let color = if charging || (ac && battery.charge == 100) {
            if inside {
                Color32::from_rgb(23, 120, 80)
            } else {
                green
            }
        } else if !ac && battery.charge <= 20 {
            if inside {
                Color32::from_rgb(150, 54, 68)
            } else {
                Color32::from_rgb(246, 97, 105)
            }
        } else if inside {
            Color32::from_rgb(65, 79, 96)
        } else {
            fg
        };
        p.rect_filled(fill, 2.0, color);
    }
    p.rect_stroke(body, 4.0, Stroke::new(1.35_f32, fg));
    let terminal = Rect::from_center_size(c + vec2(20.0, 0.0), vec2(2.5, 5.0));
    p.rect_filled(terminal.expand(0.6), 1.0, shadow);
    p.rect_filled(terminal, 1.0, fg);
    if charging {
        let origin = pos2(r.right() - BATTERY_WIDTH, c.y);
        // Filled, angular lightning silhouette, separate from the number.
        let a = origin + vec2(49.0, -7.0);
        let b = origin + vec2(44.0, 0.5);
        let d = origin + vec2(48.0, 0.5);
        let e = origin + vec2(46.0, 7.0);
        let f = origin + vec2(53.0, -1.0);
        let g = origin + vec2(49.0, -1.0);
        p.add(PathShape::line(
            vec![a, b, d, e, f, g, a],
            Stroke::new(2.0_f32, shadow),
        ));
        // A single mesh avoids antialiased seams between separate polygons.
        let mut bolt = eframe::egui::epaint::Mesh::default();
        for point in [a, b, d, e, f, g] {
            bolt.colored_vertex(point, green);
        }
        for (i, j, k) in [(0, 2, 1), (0, 5, 2), (2, 4, 3), (2, 5, 4)] {
            bolt.add_triangle(i, j, k);
        }
        p.add(Shape::mesh(bolt));
    }
    if !battery.text.is_empty() {
        let at = if inside {
            c
        } else {
            pos2(r.left() + BATTERY_PERCENT_WIDTH / 2.0, c.y)
        };
        let font = FontId::proportional(if inside { 10.5 } else { 12.0 });
        // Subtle single shadow and clean numerals, rather than a heavy outline.
        p.text(
            at + vec2(0.0, 0.75),
            Align2::CENTER_CENTER,
            &battery.text,
            font.clone(),
            shadow,
        );
        p.text(at, Align2::CENTER_CENTER, &battery.text, font, fg);
    }
}

fn media_symbol(p: &Painter, c: Pos2, playing: bool, color: Color32) {
    if playing {
        for x in [-3.0, 3.0] {
            p.rect_filled(
                Rect::from_center_size(c + vec2(x, 0.0), vec2(3.8, 13.0)),
                1.0,
                color,
            );
        }
    } else {
        p.add(Shape::convex_polygon(
            vec![
                c + vec2(-4.0, -6.0),
                c + vec2(6.0, 0.0),
                c + vec2(-4.0, 6.0),
            ],
            color,
            Stroke::NONE,
        ));
    }
}

fn slider_symbol(p: &Painter, c: Pos2, fg: Color32) {
    for (y, x) in [(-4.0, -3.0), (4.0, 3.0)] {
        let track = Rect::from_center_size(c + vec2(0.0, y), vec2(18.0, 5.5));
        p.rect_stroke(track, 3.0, Stroke::new(1.8_f32, fg));
        p.circle_filled(c + vec2(x, y), 2.0, fg);
    }
}

fn search_symbol(p: &Painter, c: Pos2, fg: Color32) {
    p.circle_stroke(c - vec2(2.0, 2.0), 5.5, Stroke::new(2.2_f32, fg));
    p.line_segment(
        [c + vec2(2.0, 2.0), c + vec2(7.0, 7.0)],
        Stroke::new(2.2_f32, fg),
    );
}

// Hover metadata comes from the active media session, never the shortened
// NativeItem fields. Keep the entire ordinary track/artist name and replace
// control characters (including embedded NULs) with harmless spaces.
fn hover_metadata(value: &str, fallback: &str) -> String {
    const MAX_FIELD_UNITS: usize = 4096;
    let mut out = String::new();
    let mut units = 0;
    for ch in value.trim().chars() {
        let ch = if ch.is_control() { ' ' } else { ch };
        if units + ch.len_utf16() > MAX_FIELD_UNITS - 1 {
            out.push('…');
            break;
        }
        out.push(ch);
        units += ch.len_utf16();
    }
    if out.trim().is_empty() {
        fallback.to_owned()
    } else {
        out
    }
}

fn media_hover_text(action: i32, title: &str, artist: &str, source: &str) -> String {
    let title = hover_metadata(title, "Now playing");
    let artist = hover_metadata(artist, "Unknown artist");
    let source = hover_metadata(source, "Unknown app");
    if action == MEDIA_OPEN {
        format!("{title}\nArtist: {artist}\nPlaying on: {source}\nOpen Control Center · Right-click to move to Dock")
    } else {
        format!(
            "{}\n{title}\nArtist: {artist}\nPlaying on: {source}\nRight-click to move to Dock",
            item_label(action)
        )
    }
}

fn offer_item_tooltips(
    owner: isize,
    monitor: isize,
    place: RECT,
    items: &[NativeItem],
    media: Option<&platform::media::NowPlaying>,
) {
    let mut label = Vec::new();
    for item in items {
        label.clear();
        if item.action == TIMER_ACTION {
            label.extend(item_label(TIMER_ACTION).encode_utf16());
        } else if item.action == HUB_ACTION {
            label.extend(item_label(HUB_ACTION).encode_utf16());
        } else if let Some(media) = media.filter(|_| item_slot(item.action) == 2) {
            label.extend(
                media_hover_text(item.action, &media.title, &media.artist, &media.source_name)
                    .encode_utf16(),
            );
        } else if item_slot(item.action) == 2 {
            label.extend(
                format!(
                    "{}\nRight-click to move to Dock",
                    if item.action == MEDIA_OPEN {
                        "No active media application"
                    } else {
                        item_label(item.action)
                    }
                )
                .encode_utf16(),
            );
        } else {
            label.extend(item_label(item.action).encode_utf16());
        }
        // SAFETY: the native helper copies the UTF-16 slice synchronously
        // only if the cursor is over the actual visible item.
        unsafe {
            cd_bar_offer_tooltip(
                owner,
                monitor,
                item_slot(item.action),
                place.left + item.left,
                place.top,
                place.left + item.right,
                place.bottom,
                label.as_ptr(),
                label.len(),
            );
        }
    }
}

impl DockApp {
    fn change_topbar_battery_percentage(&mut self, ctx: &Context, click: BatteryClick) {
        if self.safe_mode {
            return;
        }
        change_battery_percentage(&mut self.settings, click);
        if self.save_at.is_none() {
            self.save_at = Some(Instant::now());
        }
        ctx.request_repaint();
    }

    fn activity_media_enabled(&self) -> bool {
        !self.safe_mode
            && !self.presentation
            && self.settings.widget_media
            && self.settings.top_bar_enabled
            && self.settings.top_bar_media
    }

    pub(super) fn activity_animation_enabled(&self) -> bool {
        // The dock may be auto-hidden and the user may be listening without
        // input; neither should disable this single short TopBar transition.
        self.settings.animations
            && self.settings.notch_motion != NotchMotion::Off
            && !self.gaming_active
            && !self.presentation
            && !self.settings.low_resource_mode
            && !self.settings.reduced_motion
            && !self.settings.performance_profile.constrained()
            && !self.app_quiet
            && !self.environment.remote
            && !(self.settings.follow_windows_motion && self.environment.reduced_motion)
            && !(self.settings.battery_saver_mode && self.power.battery_saver)
    }

    pub(super) fn activity_lightweight(&self) -> bool {
        // Read once, not on each animation frame. The environment sample is
        // already refreshed by the root app; no new CPU or memory polling.
        static FEW_THREADS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let few_threads = *FEW_THREADS.get_or_init(|| {
            std::thread::available_parallelism()
                .map(|n| n.get() <= 4)
                .unwrap_or(false)
        });
        self.settings.low_resource_mode
            || self.settings.performance_profile.constrained()
            || self.environment.remote
            || crate::dock_features::power_saving_effects_constrained(
                self.settings.battery_saver_mode,
                self.settings.adaptive_effects,
                self.power.battery_saver,
                self.power.ac_known,
                self.power.ac_online,
            )
            || self.settings.notch_motion.lightweight(
                self.settings.adaptive_effects
                    && (few_threads
                        || self.environment.memory_constrained
                        || self.environment.cpu_constrained),
            )
    }

    /// Frosted is an explicit static-material choice, even on a low-core
    /// machine. Sustained pressure, gaming, battery saving and explicit
    /// lightweight preferences always disable the extra native surface.
    pub(super) fn activity_blur_allowed(&self, mode: NotchBlur) -> bool {
        mode.requested(self.settings.control_center_blur)
            && !self.safe_mode
            && !self.presentation
            && !self.gaming_active
            && !self.settings.low_resource_mode
            && !self.settings.performance_profile.constrained()
            && self.settings.notch_motion != NotchMotion::Lightweight
            && !self.environment.remote
            && !self.environment.memory_constrained
            && !self.environment.cpu_constrained
            && !self.power.battery_saver
            && (mode == NotchBlur::Frosted || !self.activity_lightweight())
    }

    /// Use the active monitor and respect both the per-notch policy and the
    /// global frame cap. Adaptive/lightweight effects can run at 30 Hz
    /// without slowing the elapsed-time animation itself.
    pub(super) fn activity_animation_interval(&self, mon: Mon) -> Duration {
        let profile_cap = if self.activity_lightweight() {
            30
        } else {
            match self.settings.performance_profile {
                crate::performance::Profile::Balanced => 60,
                crate::performance::Profile::Quality
                    if self.settings.notch_motion != NotchMotion::Fast =>
                {
                    90
                }
                _ => 0,
            }
        };
        let requested = match (self.settings.frame_rate_limit, profile_cap) {
            (0, cap) => cap,
            (hz, 0) => hz,
            (hz, cap) => hz.min(cap),
        };
        crate::dock_features::frame_budget(mon.refresh_hz, requested, false)
    }

    // The preference is effective only when the main TopBar has room.
    // If it is disabled or a narrow display cannot fit the player, the dock
    // retains it rather than leaving playback controls inaccessible.
    pub(in crate::app) fn media_on_topbar_active(&self) -> bool {
        if self.safe_mode
            || self.presentation
            || !self.settings.widget_media
            || !self.settings.show_media
            || !self.settings.media_on_topbar
            || !self.settings.top_bar_enabled
            || !self.settings.top_bar_media
        {
            return false;
        }
        let Some(mon) = self.monitors.get(self.settings.monitor).copied() else {
            return false;
        };
        let place = bar_bounds(mon);
        let battery = BatteryDisplay::new(&self.power, &self.settings);
        let clock = if self.settings.show_clock || self.settings.top_bar_date {
            "Clock"
        } else {
            ""
        };
        let scale = (place.bottom - place.top) as f32 / HEIGHT;
        let width = place.right - place.left;
        let mut items = native_items(
            width,
            scale,
            &self.settings,
            &battery,
            clock,
            false,
            false,
            None,
            "",
            0.0,
        );
        reserve_notch_space(&mut items, width, mon.scale(), self.settings.notch_layout());
        activity_bounds(&items, width, mon.scale(), self.settings.notch_layout()).is_some()
    }

    pub(in crate::app) fn change_media_location(&mut self, ctx: &Context, to_top: bool) {
        if self.safe_mode {
            return;
        }
        self.pending_media_open = None;
        if to_top {
            if !self.settings.top_bar_enabled {
                self.notify("Enable TopBar before moving the media player.".into());
                return;
            }
            let old = self.settings.top_bar_media;
            self.settings.top_bar_media = true;
            self.settings.media_on_topbar = true;
            if !self.media_on_topbar_active() {
                self.settings.media_on_topbar = false;
                self.settings.top_bar_media = old;
                self.notify(
                    "There is not enough room in TopBar; the media player stays in the dock."
                        .into(),
                );
                return;
            }
        } else {
            self.settings.media_on_topbar = false;
            // Returning the player removes the transferred TopBar controls.
            self.settings.top_bar_media = false;
            self.settings.show_media = true;
        }
        if self.save_at.is_none() {
            self.save_at = Some(Instant::now());
        }
        ctx.request_repaint();
    }

    // Keep application activation separate from playback and placement actions.
    // The window list is already ordered front-to-back by the shell watcher.
    fn try_open_media_source(&mut self) -> bool {
        let Some(media) = self.media.clone() else {
            return false;
        };
        if self.safe_mode || media.source_id.is_empty() {
            return false;
        }
        let window = [2, 1]
            .into_iter()
            .find_map(|rank| {
                [true, false].into_iter().find_map(|current| {
                    self.snapshot.windows.iter().find(|window| {
                        window.current_desktop == current
                            && media.window_match_rank(window) == rank
                            && shell::window_matches(window)
                    })
                })
            })
            .cloned();
        if let Some(window) = window {
            self.secondary_panel = None;
            if self.quick_open {
                self.close_panel();
            }
            shell::activate_window(&window);
            return true;
        }

        // Exact registered AppIDs beat executable aliases. Use only installed
        // targets, and never pass media metadata or shortcut arguments to an EXE.
        let exact = self
            .launcher_apps
            .iter()
            .find(|entry| media.launcher_match_rank(&entry.target) == 2)
            .map(|entry| entry.target.clone());
        // If several distinct executables match a desktop alias, there is
        // no reliable way to know which installed copy owns the session.
        let executable = {
            let mut candidates = self
                .launcher_apps
                .iter()
                .filter(|entry| media.launcher_match_rank(&entry.target) == 1);
            candidates.next().and_then(|first| {
                let key = key_of(&first.target);
                candidates
                    .all(|entry| key_of(&entry.target) == key)
                    .then(|| first.target.clone())
            })
        };
        let registered = media.registered_shell_target();
        self.secondary_panel = None;
        if self.quick_open {
            self.close_panel();
        }
        // Shell lookup uses the existing AppsFolder/PIDL launcher. A bare
        // desktop executable is never executed directly from the session ID.
        if let Some(target) = exact.as_ref() {
            if launcher::launch(target, "").is_ok() {
                return true;
            }
        }
        if let Some(target) = registered.as_ref() {
            if exact.as_ref() != Some(target) && launcher::launch(target, "").is_ok() {
                return true;
            }
        }
        if let Some(target) = executable.as_ref() {
            if launcher::launch(target, "").is_ok() {
                return true;
            }
        }
        false
    }

    pub(crate) fn open_media_source(&mut self, ctx: &Context, origin: MediaOpenOrigin) {
        self.pending_media_open = None;
        if self.safe_mode
            || !self.settings.widget_media
            || !self.settings.show_media
            || self.media_on_topbar_active() != (origin == MediaOpenOrigin::Topbar)
        {
            return;
        }
        let Some(id) = self
            .media
            .as_ref()
            .map(|m| m.source_id.clone())
            .filter(|id| !id.is_empty())
        else {
            self.notify("No active media application to open.".into());
            return;
        };
        if self.try_open_media_source() {
            return;
        }
        // A tray-only desktop app may need the installed-app catalogue.
        // Refresh it on the existing worker, not on the dock render path.
        self.refresh_launcher();
        if self.launcher_loading {
            self.pending_media_open = Some((id, Instant::now(), origin));
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            self.notify("Could not locate the active media application.".into());
        }
    }
    pub(crate) fn finish_media_open(&mut self, ctx: &Context) {
        let Some((id, started, origin)) = self.pending_media_open.as_ref() else {
            return;
        };
        // A delayed catalogue lookup must remain tied to the same visible
        // player and session, whether the click came from the dock or TopBar.
        if self.safe_mode
            || !self.settings.widget_media
            || !self.settings.show_media
            || self.media_on_topbar_active() != (*origin == MediaOpenOrigin::Topbar)
            || self
                .media
                .as_ref()
                .is_none_or(|media| &media.source_id != id)
        {
            self.pending_media_open = None;
            return;
        }
        if started.elapsed() > Duration::from_secs(5) {
            self.pending_media_open = None;
            self.notify("Could not locate the active media application.".into());
        } else if !self.launcher_loading {
            self.pending_media_open = None;
            if !self.try_open_media_source() {
                self.notify("Could not locate the active media application.".into());
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn topbar_items(&self, mon: Mon, place: RECT) -> (Vec<NativeItem>, BatteryDisplay) {
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let mut clock = String::new();
        if self.settings.top_bar_date {
            let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            let months = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            if let (Some(day), Some(month)) = (
                days.get(usize::from(now.wDayOfWeek)),
                months.get(usize::from(now.wMonth.saturating_sub(1))),
            ) {
                clock = format!("{day} {month} {}  ", now.wDay);
            }
        }
        if self.settings.show_clock {
            clock.push_str(&format_clock(
                now.wHour,
                now.wMinute,
                self.settings.clock_24h,
            ));
        }
        let battery = BatteryDisplay::new(&self.power, &self.settings);
        let width = place.right - place.left;
        let scale = (place.bottom - place.top) as f32 / HEIGHT;
        let mut items = native_items(
            width,
            scale,
            &self.settings,
            &battery,
            &clock,
            self.radios.wifi == Some(false),
            false,
            None,
            "",
            0.0,
        );
        reserve_notch_space(&mut items, width, mon.scale(), self.settings.notch_layout());
        (items, battery)
    }

    pub(super) fn current_notch_width(&self, ctx: &Context, mon: Mon) -> i32 {
        let id = Id::new(("activity-width-v3", mon.identity()));
        let sample_id = Id::new(("activity-frame-v1", mon.identity()));
        ctx.data(|d| {
            d.get_temp::<NotchFrameSample>(sample_id)
                .filter(|s| s.scale_bits == mon.scale().to_bits())
                .map(|s| s.width)
                .or_else(|| {
                    d.get_temp::<ActivityMotion>(id)
                        .map(|m| m.width(Instant::now()))
                })
        })
        .unwrap_or(self.settings.notch_layout().idle_width * mon.scale())
        .round()
        .max(1.0) as i32
    }

    pub(super) fn notch_surface_ready(&self, ctx: &Context, mon: Mon) -> bool {
        ctx.data(|d| d.get_temp::<bool>(Id::new(("notch-ready-v4", mon.identity()))))
            .unwrap_or(false)
    }

    /// Shared by both the idle viewport and the opening/closing panel.
    /// Keep the actual track/cover or compact controls in place while the
    /// expanded content crossfades in, with no separate fake media state.
    fn notch_volume_active(&self, now: Instant) -> bool {
        self.settings.notch_volume
            && self.audio.available
            && self.notch_volume_until.is_some_and(|until| now < until)
    }

    fn paint_notch_volume(&self, painter: &Painter, rect: Rect, colors: NotchPaintColors) {
        let safe = rect.shrink2(vec2(16.0_f32.min(rect.width() * 0.15), 5.0));
        if !safe.is_positive() {
            return;
        }
        let p = painter.with_clip_rect(safe);
        let level = if self.audio.level.is_finite() {
            self.audio.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let title = if self.audio.muted {
            "Muted".into()
        } else {
            format!("Volume · {}%", (level * 100.0).round() as u32)
        };
        let center = safe.center();
        if safe.width() < 120.0 || safe.height() < 20.0 {
            p.text(
                center,
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(12.0),
                colors.foreground,
            );
            return;
        }
        p.text(
            pos2(safe.left() + 2.0, center.y - 4.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(11.5),
            colors.foreground,
        );
        let bar = Rect::from_min_max(
            pos2(safe.left() + 2.0, safe.bottom() - 5.0),
            pos2(safe.right() - 2.0, safe.bottom() - 1.0),
        );
        p.rect_filled(bar, 2.0, colors.icon_surface);
        let value = if self.audio.muted { 0.0 } else { level };
        if value > 0.0 {
            let fill = Rect::from_min_max(
                bar.min,
                pos2(bar.left() + bar.width() * value, bar.bottom()),
            );
            p.rect_filled(fill, 2.0, colors.accent);
        }
    }

    fn paint_notch_idle(
        &self,
        painter: &Painter,
        rect: Rect,
        now: Instant,
        colors: NotchPaintColors,
    ) {
        let safe = rect.shrink2(vec2(16.0_f32.min(rect.width() * 0.15), 3.0));
        if !safe.is_positive() {
            return;
        }
        let p = painter.with_clip_rect(safe);
        let fg = colors.foreground;
        let secondary = colors.muted;
        let accent = colors.accent;
        let center = safe.center();
        let chevron = |at: Pos2| {
            p.add(Shape::line(
                vec![
                    at + vec2(-3.5, -1.5),
                    at + vec2(0.0, 2.0),
                    at + vec2(3.5, -1.5),
                ],
                Stroke::new(1.4_f32, secondary),
            ));
        };

        let charging = self.settings.notch_charging
            && self.settings.widget_battery
            && self.power.charging_known
            && self.power.charging;
        let timer = self.settings.notch_timer
            && self.settings.widget_timer
            && self.topbar_timer_until.is_some();
        let label = if let Some(until) = self.topbar_timer_until.filter(|_| timer) {
            let sec = until.saturating_duration_since(now).as_secs_f64().ceil() as u64;
            format!("{:02}:{:02}", sec / 60, sec % 60)
        } else if charging {
            self.power
                .percent
                .map_or_else(|| "Charging".into(), |n| format!("Charging · {n}%"))
        } else {
            use crate::settings::NotchIdle;
            match self.settings.notch_idle {
                NotchIdle::Controls => "Controls".into(),
                NotchIdle::Clock if self.settings.widget_clock => {
                    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                    format_clock(time.wHour, time.wMinute, self.settings.clock_24h)
                }
                NotchIdle::Battery if self.settings.widget_battery => self
                    .power
                    .percent
                    .filter(|_| self.power.battery_present != Some(false))
                    .map_or_else(|| "Controls".into(), |n| format!("Battery · {n}%")),
                NotchIdle::Minimal => String::new(),
                _ => "Controls".into(),
            }
        };
        let color = if charging && !timer {
            colors.charging
        } else {
            accent
        };
        // Compact, original DesktopUI slider glyph; the rest of the notch
        // stays quiet and readable even against a dark wallpaper.
        let icon_center = if safe.width() >= 96.0 && !label.is_empty() {
            pos2(safe.left() + 17.0, center.y)
        } else {
            center
        };
        let icon_side = safe.height().min(26.0);
        let glyph_scale = (icon_side / 25.0).min(1.0);
        let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(icon_side));
        p.rect_filled(icon_rect, 8.0, colors.icon_surface);
        for (y, x) in [(-4.0, -2.5), (4.0, 3.0)] {
            p.line_segment(
                [
                    icon_center + vec2(-8.0, y) * glyph_scale,
                    icon_center + vec2(8.0, y) * glyph_scale,
                ],
                Stroke::new(1.3_f32, secondary),
            );
            p.circle_filled(
                icon_center + vec2(x, y) * glyph_scale,
                2.7 * glyph_scale,
                color,
            );
        }
        if safe.width() >= 96.0 && !label.is_empty() {
            let labels = Rect::from_min_max(
                pos2(safe.left() + 35.0, safe.top()),
                pos2(safe.right() - 15.0, safe.bottom()),
            );
            p.with_clip_rect(labels).text(
                labels.left_center(),
                Align2::LEFT_CENTER,
                &label,
                FontId::proportional(12.5),
                fg,
            );
            chevron(pos2(safe.right() - 7.0, center.y));
        }
    }

    fn live_notch_track(&self, cached: Option<&NotchTrack>) -> Option<NotchTrack> {
        let m = self
            .media
            .as_ref()
            .filter(|m| m.playing && self.activity_media_enabled())?;
        if let Some(track) = cached {
            let (title, artist, source_name, source_id) = &*track.metadata;
            if title == &m.title
                && artist == &m.artist
                && source_name == &m.source_name
                && source_id == &m.source_id
            {
                let mut next = track.clone();
                if track.artwork.as_ref().map(|t| t.id())
                    != self.media_artwork.as_ref().map(|t| t.id())
                {
                    next.artwork = self.media_artwork.clone();
                }
                return Some(next);
            }
        }
        let artist = platform::media::fit_artist_source(&m.artist, &m.source_name, |label| {
            label.encode_utf16().count() <= 62
        });
        let item = activity_media_item((0, NOTCH_PANEL_WIDTH as i32), 1.0, &m.title, &artist);
        let labels = Arc::new((decode_label(&item.text), decode_label(&item.artist)));
        Some(NotchTrack {
            labels,
            artwork: self.media_artwork.clone(),
            metadata: Arc::new((
                m.title.clone(),
                m.artist.clone(),
                m.source_name.clone(),
                m.source_id.clone(),
            )),
        })
    }

    fn paint_notch_track(
        &self,
        painter: &Painter,
        rect: Rect,
        track: &NotchTrack,
        colors: NotchPaintColors,
    ) {
        let safe = rect.shrink2(vec2(16.0_f32.min(rect.width() * 0.15), 3.0));
        if !safe.is_positive() {
            return;
        }
        let p = painter.with_clip_rect(safe);
        let fg = colors.foreground;
        let mut details = safe;
        if safe.width() >= 176.0 {
            details.max.x -= 18.0;
            let at = pos2(safe.right() - 9.0, safe.center().y);
            p.add(Shape::line(
                vec![
                    at + vec2(-3.5, -1.5),
                    at + vec2(0.0, 2.0),
                    at + vec2(3.5, -1.5),
                ],
                Stroke::new(1.4_f32, colors.muted),
            ));
        }
        // Fixed text sizes and a single clipped galley per line: avoid a
        // binary-search ellipsis layout on every pixel of the width reveal.
        let x = if self.settings.notch_artwork {
            let side = (details.height() - 4.0).clamp(1.0, 36.0);
            let cover = Rect::from_center_size(
                pos2(details.left() + side * 0.5 + 2.0, details.center().y),
                vec2(side, side),
            );
            p.rect_filled(cover, 5.0, colors.icon_surface);
            if let Some(image) = track.artwork.as_ref() {
                let [w, h] = image.size();
                if w > 0 && h > 0 {
                    let fit = side / w.max(h) as f32;
                    let fitted = Rect::from_center_size(
                        cover.center(),
                        vec2(w as f32 * fit, h as f32 * fit),
                    );
                    p.image(
                        image.id(),
                        fitted,
                        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            } else {
                let c = cover.center();
                p.circle_filled(c + vec2(-2.5, 3.0), 2.5, fg);
                p.line_segment(
                    [c + vec2(0.0, 3.0), c + vec2(0.0, -6.0)],
                    Stroke::new(1.5_f32, fg),
                );
                p.line_segment(
                    [c + vec2(0.0, -6.0), c + vec2(4.0, -3.0)],
                    Stroke::new(1.5_f32, fg),
                );
            }
            cover.right() + 6.0
        } else {
            details.left() + 2.0
        };
        if x >= details.right() {
            return;
        }
        let text = Rect::from_min_max(pos2(x, details.top()), details.right_bottom());
        let p = p.with_clip_rect(text);
        let (title, artist) = &*track.labels;
        let small = details.height() < 28.0;
        let large = details.height() >= 43.0;
        let title_size = if small {
            10.5
        } else if large {
            13.0
        } else {
            12.0
        };
        let artist_size = if small {
            9.0
        } else if large {
            11.0
        } else {
            10.0
        };
        let two_lines = self.settings.notch_artist && !artist.is_empty();
        for (label, size, color, y) in [
            (
                title,
                title_size,
                fg,
                details.center().y - if two_lines { title_size * 0.5 } else { 0.0 },
            ),
            (
                artist,
                artist_size,
                colors.muted,
                details.center().y + artist_size * 0.65,
            ),
        ]
        .into_iter()
        .take(if two_lines { 2 } else { 1 })
        {
            let mut job = eframe::egui::text::LayoutJob::simple_singleline(
                label.clone(),
                FontId::proportional(size),
                color,
            );
            job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(text.width());
            let galley = p.layout_job(job);
            let top = y - galley.size().y * 0.5;
            p.galley(pos2(x, top), galley, color);
        }
    }

    pub(super) fn paint_notch_contents(&self, ui: &mut Ui, rect: Rect, now: Instant, opacity: f32) {
        // The closing Control Center uses the same playback fade as the
        // compact window. A play/pause during handoff must not flash old art.
        let fade = ui
            .ctx()
            .data(|d| d.get_temp::<NotchMediaFade>(Id::new("desktopui-notch-media-fade")))
            .unwrap_or_else(|| {
                let mut fade = NotchMediaFade::new(now);
                fade.update(
                    self.live_notch_track(None),
                    now,
                    false,
                    1.0,
                    self.settings.notch_motion,
                );
                fade
            });
        let colors = NotchPaintColors::new(&self.settings);
        // The expanded viewport paints the blended material underneath.
        // Match the compact window's constant opacity for the handoff.
        let alpha = f32::from(notch_opacity_alpha(self.settings.notch_opacity)) / 255.0;
        self.paint_notch_fade(ui, rect, now, false, opacity * alpha, &fade, colors);
    }

    fn paint_notch_fade(
        &self,
        ui: &mut Ui,
        rect: Rect,
        now: Instant,
        hovered: bool,
        parent_opacity: f32,
        fade: &NotchMediaFade,
        colors: NotchPaintColors,
    ) {
        if self.notch_volume_active(now) {
            let mut layer = ui.new_child(UiBuilder::new().max_rect(rect));
            layer.set_opacity(parent_opacity);
            self.paint_notch_volume(layer.painter(), rect, colors);
            if let Some(until) = self.notch_volume_until {
                ui.ctx()
                    .request_repaint_after(until.saturating_duration_since(now));
            }
            return;
        }
        let opacity = fade.opacity(now);
        let mix = fade.song_mix(now);
        if hovered {
            let safe = rect.shrink2(vec2(16.0_f32.min(rect.width() * 0.15), 3.0));
            if safe.is_positive() {
                ui.painter().rect_filled(
                    safe.shrink(1.0),
                    10.0,
                    colors.hover.gamma_multiply(parent_opacity),
                );
            }
        }
        let dominant_track = if mix < 0.5 {
            fade.outgoing.as_ref().or(fade.track.as_ref())
        } else {
            fade.track.as_ref()
        };
        // One layer on constrained PCs, even when a track is skipped
        // during the idle/music morph. No second galley or artwork draw.
        if self.activity_lightweight() {
            let mut layer = ui.new_child(UiBuilder::new().max_rect(rect));
            let alpha = 0.72 + 0.28 * (2.0 * opacity - 1.0).abs();
            let song_alpha = if fade.outgoing.is_some() {
                0.72 + 0.28 * (2.0 * mix - 1.0).abs()
            } else {
                1.0
            };
            layer.set_opacity(parent_opacity * alpha * song_alpha);
            if let Some(track) = dominant_track.filter(|_| opacity >= 0.5) {
                self.paint_notch_track(layer.painter(), rect, track, colors);
            } else {
                self.paint_notch_idle(layer.painter(), rect, now, colors);
            }
            return;
        }
        if opacity < 0.999 || fade.track.is_none() {
            let mut idle = ui.new_child(UiBuilder::new().max_rect(rect));
            idle.set_opacity(
                parent_opacity
                    * if fade.track.is_none() {
                        1.0
                    } else {
                        1.0 - opacity
                    },
            );
            self.paint_notch_idle(idle.painter(), rect, now, colors);
        }
        if opacity <= 0.001 {
            return;
        }

        // A song swap moves the *paired* artwork and labels a few points
        // while crossfading. Clip to the compact shape and never animate
        // its width a second time merely because the song changed.
        let mut layer = |track: &NotchTrack, alpha: f32, offset: f32| {
            if alpha <= 0.001 {
                return;
            }
            let mut media = ui.new_child(UiBuilder::new().max_rect(rect));
            media.set_clip_rect(media.clip_rect().intersect(rect));
            media.set_opacity(parent_opacity * opacity * alpha);
            self.paint_notch_track(
                media.painter(),
                rect.translate(vec2(0.0, offset)),
                track,
                colors,
            );
        };
        if opacity >= 0.999 && mix < 1.0 {
            if let (Some(old), Some(new)) = (&fade.outgoing, &fade.track) {
                layer(old, 1.0 - mix, -4.0 * mix);
                layer(new, mix, 4.0 * (1.0 - mix));
                return;
            }
        }
        // The idle/music crossfade owns the other layer during a play or
        // pause transition, keeping the maximum at two drawn layers.
        if let Some(track) = dominant_track {
            layer(track, 1.0, 0.0);
        }
    }

    /// Snapshot for the expanded media card. Its controls always target
    /// the current Windows session, never the outgoing visual snapshot.
    pub(super) fn hub_song_transition(
        &self,
        ctx: &Context,
        now: Instant,
    ) -> Option<controls::HubSongTransition> {
        let fade =
            ctx.data(|d| d.get_temp::<NotchMediaFade>(Id::new("desktopui-notch-media-fade")))?;
        let media = self.media.as_ref()?;
        let current = fade.track.as_ref()?;
        if current.metadata.0 != media.title
            || current.metadata.1 != media.artist
            || current.metadata.3 != media.source_id
            || fade.song_mix(now) >= 1.0
        {
            return None;
        }
        let outgoing = fade.outgoing.as_ref()?;
        let title = outgoing
            .metadata
            .0
            .lines()
            .next()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Now playing");
        let artist = outgoing
            .metadata
            .1
            .lines()
            .next()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(outgoing.metadata.2.as_str());
        Some(controls::HubSongTransition {
            labels: Arc::new((
                title.chars().take(128).collect(),
                artist.chars().take(128).collect(),
            )),
            artwork: outgoing.artwork.clone(),
            progress: fade.song_mix(now),
            lightweight: self.activity_lightweight(),
        })
    }

    /// Separate from the 30-DIP status strip, with a fixed compositor
    /// envelope and a shape-specific native input region. Both status
    /// rendering backends use this same notch, so a native TopBar failure
    /// cannot remove it.
    fn draw_activity_notch(
        &mut self,
        ctx: &Context,
        mon: Mon,
        place: RECT,
        items: &[NativeItem],
        visible: bool,
        fade: &NotchMediaFade,
    ) {
        let name = mon.identity();
        let title = format!("DesktopUI Notch {name}");
        let id = Id::new(("activity-width-v3", &name));
        let scale = mon.scale();
        let layout = self.settings.notch_layout();
        let width = place.right - place.left;
        let ready_id = Id::new(("notch-ready-v4", &name));
        let z_id = Id::new(("notch-z-v4", &name));
        let z_check_id = Id::new(("notch-z-check-v4", &name));
        let was_ready = ctx.data(|d| d.get_temp::<bool>(ready_id)).unwrap_or(false);
        ctx.data_mut(|d| d.insert_temp(ready_id, false));
        let now = Instant::now();
        let handoff = self
            .secondary_panel
            .as_ref()
            .is_some_and(|p| p.device == name && p.hub_handoff(now));
        let panel_owns_surface = self.secondary_panel.as_ref().is_some_and(|p| {
            p.hub && p.device == name && !p.focus && p.reveal_region.is_some() && !handoff
        });
        let show = visible && !panel_owns_surface;
        let Some((outer_left, outer_right)) = activity_bounds(items, width, scale, layout) else {
            self.notch_backdrops.remove(&name);
            if let Some(hwnd) = appearance::owned_viewport(&title) {
                appearance::hide_topbar_popup(hwnd);
            }
            ctx.data_mut(|d| {
                d.remove::<ActivityMotion>(id);
                d.remove::<NotchFrameSample>(Id::new(("activity-frame-v1", &name)));
            });
            return;
        };
        let height = (layout.height * scale).round().max(1.0) as i32;
        let notch_place = RECT {
            left: place.left + outer_left,
            right: place.left + outer_right,
            top: place.top,
            bottom: (place.top + height).min(mon.full.bottom),
        };
        if notch_place.bottom <= notch_place.top {
            self.notch_backdrops.remove(&name);
            return;
        }
        let max = (outer_right - outer_left) as f32;
        let mut motion =
            ctx.data(|d| d.get_temp::<ActivityMotion>(id))
                .unwrap_or(ActivityMotion::at(
                    (layout.idle_width * scale).min(max),
                    now,
                ));
        let hovered = show
            && !handoff
            && self.cursor_cache.is_some_and(|(x, y)| {
                (x as f32 - (notch_place.left + notch_place.right) as f32 * 0.5).abs()
                    <= motion.width(now).min(max) * 0.5
                    && y >= notch_place.top
                    && y < notch_place.bottom
            });
        let media = self
            .media
            .as_ref()
            .filter(|m| m.playing && self.activity_media_enabled());
        let charging = self.settings.notch_charging
            && self.settings.widget_battery
            && self.power.charging_known
            && self.power.charging;
        let timer = self.settings.notch_timer
            && self.settings.widget_timer
            && self.topbar_timer_until.is_some();
        let volume = self.notch_volume_active(now);
        let target =
            (layout.width(hovered, media.is_some(), charging || timer || volume) * scale).min(max);
        motion.retarget(
            target,
            now,
            show && self.activity_animation_enabled(),
            scale,
            self.settings.notch_motion_speed(),
            self.settings.notch_motion,
        );
        let interval = self.activity_animation_interval(mon);
        let moving = show && motion.moving(now);
        if moving || (show && fade.moving(now)) {
            ctx.request_repaint_after(interval);
        }
        let sample_id = Id::new(("activity-frame-v1", &name));
        let frame = ctx.data_mut(|d| {
            let sample = NotchFrameSample::choose(
                d.get_temp::<NotchFrameSample>(sample_id),
                now,
                motion.width(now).min(max),
                max,
                scale,
                moving,
                interval,
            );
            d.insert_temp(id, motion);
            d.insert_temp(sample_id, sample);
            sample
        });
        let (left, right) = activity_span(outer_right - outer_left, scale, max, frame.width);
        let ph = notch_place.bottom - notch_place.top;
        let viewport = ViewportId::from_hash_of(("desktopui-notch", &name));
        let state_id = Id::new(("notch-window", &name));
        let placement_id = Id::new(("notch-placement-v5", &name));
        let foreground_id = Id::new(("notch-foreground-v5", &name));
        if !show {
            if !visible {
                self.notch_backdrops.remove(&name);
            } else if let Some(backdrop) = self.notch_backdrops.get_mut(&name) {
                backdrop.hide();
            }
            ctx.data_mut(|d| {
                d.remove::<(isize, Option<isize>)>(z_id);
                d.remove::<(Instant, isize, RECT)>(placement_id);
                d.remove::<(Instant, isize, Option<isize>)>(foreground_id);
            });
            if let Some(hwnd) = appearance::owned_viewport(&title) {
                appearance::hide_topbar_popup(hwnd);
                if panel_owns_surface && visible {
                    ctx.show_viewport_immediate(
                        viewport,
                        viewport_builder(&title, notch_place, scale)
                            .with_transparent(false)
                            .with_active(false)
                            .with_visible(false),
                        |_, _| {},
                    );
                } else {
                    ctx.data_mut(|d| d.remove::<(isize, i32, i32, i32, u32)>(state_id));
                }
            }
            return;
        }
        let native_ready = was_ready
            && appearance::owned_viewport(&title).is_some_and(|hwnd| {
                ctx.data(|d| d.get_temp::<(isize, Option<isize>)>(z_id))
                    .is_some_and(|(h, _)| h == hwnd.0 as isize)
            });
        // The winwatch event snapshot prompts an immediate check on an app
        // switch. Otherwise do the expensive native foreground identification
        // at most four times a second, rather than on every animation frame.
        let observed = self.snapshot.foreground;
        let cached = ctx.data(|d| d.get_temp::<(Instant, isize, Option<isize>)>(foreground_id));
        let previous = if native_ready
            && cached.is_some_and(|(at, hwnd, _)| {
                hwnd == observed && now.saturating_duration_since(at) < Duration::from_millis(250)
            }) {
            cached.and_then(|(_, _, hwnd)| hwnd)
        } else {
            let foreground = appearance::foreground_window();
            ctx.data_mut(|d| d.insert_temp(foreground_id, (now, observed, foreground)));
            foreground
        };
        let mut rendered = false;
        let mut clicked = false;
        let mut move_media = false;
        let mut pause_source: Option<String> = None;
        ctx.show_viewport_immediate(
            viewport,
            viewport_builder(&title, notch_place, scale)
                .with_transparent(false)
                .with_active(false)
                .with_visible(show && native_ready),
            |child, class| {
                if class == ViewportClass::Embedded || !show {
                    return;
                }
                if child.input(|i| i.viewport().close_requested()) {
                    child.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                let size = child.screen_rect().size() * child.pixels_per_point();
                if (size.x - (notch_place.right - notch_place.left) as f32).abs() > 3.0
                    || (size.y - (notch_place.bottom - notch_place.top) as f32).abs() > 3.0
                {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    return;
                }
                CentralPanel::default()
                    .frame(Frame::none().fill(Color32::BLACK))
                    .show(child, |ui| {
                        rendered = true;
                        let origin = ui.max_rect().min;
                        let ppp = child.pixels_per_point();
                        let local = |x: i32, y: i32| origin + vec2(x as f32 / ppp, y as f32 / ppp);
                        // The verified native region clips the silhouette. Paint
                        // one quad rather than one egui shape per native band.
                        let rect = Rect::from_min_max(local(left, 0), local(right, ph));
                        let colors = NotchPaintColors::new(&self.settings);
                        ui.painter().rect_filled(rect, 0.0, colors.background);
                        let fg = colors.foreground;
                        let quick_pause = !volume
                            && self.settings.notch_pause_button
                            && hovered
                            && fade.opacity(now) >= 0.9
                            && media.is_some_and(|m| m.can_play_pause)
                            && rect.width() >= 224.0
                            && rect.height() >= 28.0;
                        let mut main = rect;
                        if quick_pause {
                            main.max.x -= 42.0;
                        }
                        let response = topbar_button(
                            ui,
                            main,
                            Id::new("notch-controls"),
                            "DesktopUI Activity Hub",
                            fg,
                        )
                        .on_hover_ui(|ui| {
                            if let Some(track) = media {
                                ui.strong(&track.title);
                                if self.settings.notch_artist && !track.artist.is_empty() {
                                    ui.label(&track.artist);
                                }
                            }
                            ui.label("Open Control Center");
                        });
                        clicked = response.clicked();
                        move_media = response.secondary_clicked() && media.is_some();
                        self.paint_notch_fade(ui, main, now, hovered, 1.0, fade, colors);
                        if quick_pause {
                            let hit = Rect::from_min_max(pos2(main.right(), rect.top()), rect.max);
                            let current_visible = fade.song_mix(now) >= 0.5
                                || fade.outgoing.as_ref().is_none_or(|old| {
                                    media.is_some_and(|m| old.metadata.3 == m.source_id)
                                });
                            let response = topbar_button(
                                ui,
                                hit,
                                Id::new("notch-pause"),
                                "Pause playback",
                                fg,
                            )
                            .on_hover_text(if current_visible {
                                "Pause track"
                            } else {
                                "Switching media session…"
                            });
                            let center = pos2(rect.right() - 23.0, rect.center().y);
                            let side = (rect.height() - 8.0).min(27.0);
                            let chip = Rect::from_center_size(center, Vec2::splat(side));
                            ui.painter().rect_filled(chip, 8.0, colors.icon_surface);
                            for x in [-3.0, 3.0] {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(center + vec2(x, 0.0), vec2(3.0, 12.0)),
                                    1.0,
                                    fg,
                                );
                            }
                            if current_visible && response.clicked() {
                                pause_source = media.map(|m| m.source_id.clone());
                            }
                        }
                    });
            },
        );
        if let Some(hwnd) = appearance::owned_viewport(&title) {
            if !show {
                self.notch_backdrops.remove(&name);
                appearance::hide_topbar_popup(hwnd);
                return;
            }
            let old = ctx.data(|d| d.get_temp::<(isize, i32, i32, i32, u32)>(state_id));
            let fresh = old.is_none_or(|(h, _, _, _, _)| h != hwnd.0 as isize);
            if fresh {
                appearance::style_window(hwnd);
                if let Some(previous) = previous {
                    appearance::restore_foreground(hwnd, previous);
                }
            }
            // Apply opacity only for a new setting/window and occasionally
            // verify the compositor has not lost it. Text also fades in this
            // native renderer; the minimum opacity keeps it visible.
            let wanted_alpha = notch_opacity_alpha(self.settings.notch_opacity);
            let opacity_id = Id::new(("notch-opacity-v1", &name));
            let cached_alpha = ctx.data(|d| d.get_temp::<(isize, u8, Instant, bool)>(opacity_id));
            let alpha_ok = if !fresh
                && cached_alpha.is_some_and(|(h, alpha, at, _)| {
                    h == hwnd.0 as isize
                        && alpha == wanted_alpha
                        && now.saturating_duration_since(at) < Duration::from_millis(750)
                }) {
                cached_alpha.is_some_and(|(_, _, _, ok)| ok)
            } else {
                let ok = appearance::ensure_notch_opacity(hwnd, wanted_alpha);
                ctx.data_mut(|d| {
                    d.insert_temp(opacity_id, (hwnd.0 as isize, wanted_alpha, now, ok))
                });
                ok
            };
            let signature = (hwnd.0 as isize, left, right, ph, scale.to_bits());
            let changed = old != Some(signature);
            let region_ready = !changed
                || (rendered
                    && appearance::set_topbar_hit_regions(
                        hwnd,
                        &notch_regions((left, 0, right, ph), scale),
                    ));
            let placed = ctx
                .data(|d| d.get_temp::<(Instant, isize, RECT)>(placement_id))
                .is_some_and(|(at, h, place)| {
                    h == hwnd.0 as isize
                        && place == notch_place
                        && now.saturating_duration_since(at) < Duration::from_millis(250)
                });
            let placement_ready = if region_ready && rendered {
                if !fresh && native_ready && placed {
                    true
                } else {
                    let ready = appearance::prepare_topbar_popup(hwnd, notch_place, true);
                    if ready {
                        ctx.data_mut(|d| {
                            d.insert_temp(placement_id, (now, hwnd.0 as isize, notch_place))
                        });
                    }
                    ready
                }
            } else {
                false
            };
            if placement_ready {
                // Restore the topmost z-order after foreground switches and
                // fullscreen/Control Center handoffs. Never activate the
                // notch or fight another window on every animation tick.
                let z = (hwnd.0 as isize, previous);
                let last_z = ctx.data(|d| d.get_temp::<(isize, Option<isize>)>(z_id));
                let reassert = fresh || !was_ready || last_z != Some(z);
                let covered = !reassert
                    && previous.is_some_and(|foreground| {
                        let due = ctx.data_mut(|d| {
                            if d.get_temp::<Instant>(z_check_id).is_some_and(|last| {
                                now.saturating_duration_since(last) < Duration::from_millis(500)
                            }) {
                                false
                            } else {
                                d.insert_temp(z_check_id, now);
                                true
                            }
                        });
                        due && appearance::foreground_covers_notch(
                            hwnd,
                            foreground,
                            notch_place.left + (notch_place.right - notch_place.left) / 2,
                            notch_place.top + (notch_place.bottom - notch_place.top) / 3,
                        )
                    });
                if reassert || covered {
                    appearance::keep_topmost(hwnd);
                    ctx.data_mut(|d| d.insert_temp(z_id, z));
                }
                ctx.data_mut(|d| d.insert_temp(ready_id, true));
                // A separate static native backdrop is optional. It is never
                // repositioned per animation frame and never accepts input.
                let blur = alpha_ok
                    && wanted_alpha < 255
                    && self.activity_blur_allowed(self.settings.notch_blur);
                let settled = !moving
                    && now.saturating_duration_since(motion.started + motion.duration)
                        >= Duration::from_millis(140);
                if blur && settled && !handoff {
                    let light = readable_rgb(self.settings.notch_background_rgb())[0] < 128;
                    self.notch_backdrops.entry(name.clone()).or_default().sync(
                        hwnd,
                        notch_place,
                        (left, 0, right, ph),
                        scale,
                        light,
                    );
                } else if !blur {
                    self.notch_backdrops.remove(&name);
                } else {
                    if let Some(backdrop) = self.notch_backdrops.get_mut(&name) {
                        backdrop.hide();
                    }
                    if !moving && !handoff {
                        ctx.request_repaint_after(Duration::from_millis(140));
                    }
                }
                if !was_ready {
                    ctx.request_repaint();
                }
                if changed {
                    ctx.data_mut(|d| d.insert_temp(state_id, signature));
                    appearance::refresh_topbar(hwnd);
                    if !motion.moving(now) {
                        ctx.request_repaint_of(viewport);
                    }
                }
            } else {
                ctx.data_mut(|d| d.remove::<(Instant, isize, RECT)>(placement_id));
                self.notch_backdrops.remove(&name);
                appearance::hide_topbar_popup(hwnd);
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        } else if show {
            self.notch_backdrops.remove(&name);
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        // Ignore input from a viewport whose native position/region could
        // not be verified. Pause targets only the session shown by Windows.
        if !self.notch_surface_ready(ctx, mon) {
            return;
        }
        if let Some(source_id) = pause_source {
            if self
                .media
                .as_ref()
                .is_some_and(|m| m.source_id == source_id && m.playing && m.can_play_pause)
                && self
                    .media_tx
                    .send(platform::media::Command {
                        source_id,
                        action: platform::media::Action::Pause,
                    })
                    .is_err()
            {
                self.notify("Media controls unavailable. Open Control Center to retry.".into());
            }
        } else if clicked {
            self.handle_topbar_action(ctx, mon, place, items, HUB_ACTION);
            ctx.request_repaint();
        } else if move_media {
            self.change_media_location(ctx, false);
        }
    }

    fn activity_fullscreen(&self, mon: Mon) -> bool {
        notch_fullscreen_cover(self.foreground_cache, self.foreground_borderless, mon.full)
    }

    fn activity_notch_visible(&self, mon: Mon) -> bool {
        !self.safe_mode
            && !self.presentation
            && self.settings.top_bar_enabled
            && !self.startup_restore_pending
            && !self.replacement_pending
            && mon.full.right > mon.full.left
            && mon.full.bottom > mon.full.top
            && !self.activity_fullscreen(mon)
    }

    pub(super) fn top_bar_visible(&self, mon: Mon) -> bool {
        if self.safe_mode
            || self.presentation
            || !self.settings.top_bar_enabled
            || mon.full.right <= mon.full.left
            || mon.full.bottom <= mon.full.top
        {
            return false;
        }
        if self.quick_open && self.page == Page::Launcher {
            return true;
        }
        if self
            .secondary_panel
            .as_ref()
            .is_some_and(|p| p.topbar && p.device == mon.identity())
        {
            return true;
        }
        if self.settings.top_bar_desktop_only {
            return self.top_bar_desktop_visible
                || self.foreground_cache.is_some_and(|(r, _)| {
                    let bar = bar_bounds(mon);
                    r.right <= bar.left
                        || r.left >= bar.right
                        || r.bottom <= bar.top
                        || r.top >= bar.bottom
                });
        }
        self.settings.top_bar_fullscreen
            || !self.foreground_cache.is_some_and(|(r, maximized)| {
                !maximized
                    && (r.left - mon.full.left).abs() <= 3
                    && (r.right - mon.full.right).abs() <= 3
                    && (r.top - mon.full.top).abs() <= 3
                    && (r.bottom - mon.full.bottom).abs() <= 3
            })
    }

    pub(super) fn draw_top_bars(&mut self, ctx: &Context) {
        // Check once for all displays. A focused TopBar-owned search/control
        // flyout is part of the desktop experience, so opening it must not
        // immediately dismiss itself. Other DesktopUI windows are not exempt.
        if !self.presentation
            && self.settings.top_bar_enabled
            && self.settings.top_bar_desktop_only
            && !self.safe_mode
            && !self.startup_restore_pending
            && !self.replacement_pending
        {
            let panel_title = self
                .secondary_panel
                .as_ref()
                .filter(|panel| panel.topbar)
                .map(|panel| format!("DesktopUI TopBar panel {}", panel.device));
            self.top_bar_desktop_visible =
                appearance::desktop_or_topbar_panel_foreground(panel_title.as_deref());
            // Recheck on returning to the desktop even when the dock is idle.
            ctx.request_repaint_after(Duration::from_millis(if self.settings.low_resource_mode {
                300
            } else {
                150
            }));
        } else {
            self.top_bar_desktop_visible = false;
        }
        let mut displays = Vec::new();
        if !self.presentation
            && self.settings.top_bar_enabled
            && !self.safe_mode
            && !self.startup_restore_pending
            && !self.replacement_pending
        {
            if let Some(mon) = self.monitors.get(self.settings.monitor).copied() {
                displays.push(mon);
            }
            if self.settings.top_bar_all_displays {
                displays.extend(selected_monitors(
                    &self.monitors,
                    self.settings.monitor,
                    self.settings.dock_display_count,
                ));
            }
        }
        // Dropped monitors and disabled TopBar must never leave a native
        // backdrop window behind an unsubmitted viewport.
        self.notch_backdrops
            .retain(|name, _| displays.iter().any(|mon| mon.identity() == *name));
        let fade_now = Instant::now();
        let fade_id = Id::new("desktopui-notch-media-fade");
        let mut fade = ctx
            .data(|d| d.get_temp::<NotchMediaFade>(fade_id))
            .unwrap_or_else(|| NotchMediaFade::new(fade_now));
        let live = if displays.is_empty() {
            None
        } else {
            self.live_notch_track(fade.track.as_ref())
        };
        // An explicit widget disable or resource constraint clears the
        // snapshot immediately. A real stop/pause retains it only to fade.
        fade.update(
            live,
            fade_now,
            !displays.is_empty()
                && self.activity_media_enabled()
                && self.activity_animation_enabled(),
            self.settings.notch_motion_speed(),
            self.settings.notch_motion,
        );
        ctx.data_mut(|d| d.insert_temp(fade_id, fade.clone()));
        // Reserve continuously on all enabled monitors. This is independent
        // of the selected renderer, popup focus and momentary bar visibility.
        let reservations: Vec<_> = displays
            .iter()
            .map(|mon| (mon.full, (HEIGHT * mon.scale()).round().max(1.0) as i32))
            .collect();
        platform::topbar_appbar::sync(&reservations);
        if !displays.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        // Windows usually honors the work area on maximize and Snap. A
        // restored normal window may keep older bounds, so check the active
        // application at a bounded interval and correct real overlap.
        if !displays.is_empty() && !self.settings.top_bar_desktop_only {
            let id = Id::new("topbar-overlap-checked");
            let now = Instant::now();
            let due = ctx.data_mut(|d| {
                if d.get_temp::<Instant>(id)
                    .is_some_and(|at| now.duration_since(at) < Duration::from_millis(250))
                {
                    false
                } else {
                    d.insert_temp(id, now);
                    true
                }
            });
            if due {
                let active = appearance::foreground_window()
                    .and_then(|hwnd| self.snapshot.windows.iter().find(|w| w.hwnd == hwnd));
                let target = active.and_then(|window| {
                    displays
                        .iter()
                        .find(|m| m.handle.0 as isize == window.monitor_handle)
                        .filter(|mon| self.top_bar_visible(**mon))
                        .map(|mon| (window, *mon))
                });
                if let Some((window, mon)) = target {
                    // If the Shell has not accepted the reservation yet, the
                    // rendered bar still occupies this physical strip.
                    if platform::topbar_appbar::avoid_overlap(
                        self.hwnd,
                        window,
                        mon.full,
                        bar_bounds(mon),
                    ) {
                        ctx.request_repaint();
                    }
                } else {
                    platform::topbar_appbar::reset_overlap_attempt();
                }
            }
        }
        if self.secondary_panel.as_ref().is_some_and(|panel| {
            panel.topbar
                && !displays.iter().any(|mon| {
                    mon.identity() == panel.device
                        && if panel.hub {
                            self.activity_notch_visible(*mon)
                        } else {
                            self.top_bar_visible(*mon)
                        }
                })
        }) {
            self.secondary_panel = None;
        }
        if !self.settings.top_bar_native_beta {
            for mon in &self.monitors {
                let id = Id::new(("topbar-native-failed", mon.identity()));
                ctx.data_mut(|d| d.remove::<(std::time::Instant, u32)>(id));
            }
        }
        unsafe {
            cd_bar_begin();
        }
        for mon in displays {
            let place = bar_bounds(mon);
            let (items, battery) = self.topbar_items(mon, place);
            let notch_visible = self.activity_notch_visible(mon);
            let primary = self
                .monitors
                .get(self.settings.monitor)
                .is_some_and(|m| m.handle == mon.handle);
            if !primary
                && self.settings.suspend_inactive_displays
                && self.activity.dormant(mon.handle.0 as isize)
                && !self
                    .secondary_panel
                    .as_ref()
                    .is_some_and(|p| p.device == mon.identity())
            {
                self.draw_activity_notch(ctx, mon, place, &items, notch_visible, &fade);
                continue;
            }
            let desired = self.top_bar_visible(mon);
            let id = Id::new(("topbar-visibility", mon.identity()));
            let now = std::time::Instant::now();
            let visible = ctx.data_mut(|d| {
                let (mut shown, mut pending, mut since) = d
                    .get_temp::<(bool, bool, std::time::Instant)>(id)
                    .unwrap_or((desired, desired, now));
                if pending != desired {
                    pending = desired;
                    since = now;
                }
                if now.duration_since(since) >= Duration::from_millis(350) {
                    shown = pending;
                }
                d.insert_temp(id, (shown, pending, since));
                shown
            });
            let failed_id = Id::new(("topbar-native-failed", mon.identity()));
            let failure = ctx.data(|d| d.get_temp::<(std::time::Instant, u32)>(failed_id));
            let mut native_ok = false;
            if self.settings.top_bar_native_beta {
                let retry = failure.is_none_or(|(at, _)| now >= at);
                if retry {
                    native_ok = self.draw_native_top_bar(ctx, mon, visible, &items);
                    if native_ok {
                        ctx.data_mut(|d| d.remove::<(std::time::Instant, u32)>(failed_id));
                    } else {
                        let attempts = failure.map_or(0, |(_, n)| n).saturating_add(1);
                        let delay = Duration::from_secs(30 * (1u64 << attempts.min(4)));
                        ctx.data_mut(|d| d.insert_temp(failed_id, (now + delay, attempts)));
                        ctx.request_repaint_after(delay);
                    }
                } else if let Some((at, _)) = failure {
                    ctx.request_repaint_after(at.saturating_duration_since(now));
                }
            }
            if !native_ok {
                self.draw_top_bar(ctx, mon, visible, &items, battery);
            }
            self.draw_activity_notch(ctx, mon, place, &items, notch_visible, &fade);
        }
        if !self.gaming_active
            && !self.activity.user_idle
            && self.cursor_cache.is_some_and(|(x, y)| {
                self.monitors.iter().any(|mon| {
                    let bounds = bar_bounds(*mon);
                    x >= bounds.left
                        && x < bounds.right
                        && y >= bounds.top
                        && y < bounds.top
                            + (self.settings.notch_layout().height * mon.scale()).round() as i32
                            + 6
                })
            })
        {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        if unsafe { cd_bar_end() } != 0 {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn draw_native_top_bar(
        &mut self,
        ctx: &Context,
        mon: Mon,
        visible: bool,
        items: &[NativeItem],
    ) -> bool {
        let place = bar_bounds(mon);
        let w = place.right - place.left;
        let h = place.bottom - place.top;
        if w <= 0 || h <= 0 || !items.iter().any(|item| item.action == 1) {
            return false;
        }
        let monitor = mon.handle.0 as isize;
        let submit = |slot: i32| -> i32 {
            let Some((left, width, local)) = native_cluster(items, slot) else {
                return if slot == 1 { -1 } else { 0 };
            };
            // SAFETY: local items live throughout this synchronous call.
            // The separate notch owns media artwork, not the status renderer.
            unsafe {
                cd_bar_update(
                    monitor,
                    slot,
                    place.left + left,
                    place.top,
                    width,
                    h,
                    if visible { 1 } else { 0 },
                    local.as_ptr(),
                    local.len() as i32,
                    std::ptr::null(),
                    0,
                    0,
                    0,
                )
            }
        };
        let right = submit(1);
        let left = if right >= 0 { submit(0) } else { -1 };
        if right < 0 || left < 0 {
            unsafe {
                cd_bar_abort_monitor(monitor);
            }
            tracing::warn!(
                monitor,
                right,
                left,
                "Native TopBar failed; using compatibility renderer"
            );
            return false;
        }
        if visible
            && right == 0
            && left == 0
            && !self
                .secondary_panel
                .as_ref()
                .is_some_and(|p| p.hub && p.device == mon.identity())
        {
            offer_item_tooltips(0, monitor, place, items, self.media.as_ref());
        }
        for result in [right, left] {
            if result > 0 {
                self.handle_topbar_action(ctx, mon, place, items, result);
            }
        }
        true
    }

    fn handle_topbar_action(
        &mut self,
        ctx: &Context,
        mon: Mon,
        place: RECT,
        items: &[NativeItem],
        result: i32,
    ) {
        if matches!(result, HUB_ACTION | MEDIA_OPEN | TIMER_ACTION | 1) {
            if !self.activity_notch_visible(mon) {
                return;
            }
            let name = mon.identity();
            if let Some(panel) = self
                .secondary_panel
                .as_mut()
                .filter(|p| p.hub && p.device == name)
            {
                panel.closing = !panel.closing;
            } else {
                if self.quick_open {
                    self.close_panel();
                }
                let mid = place.left + (place.right - place.left) / 2;
                let available = activity_bounds(
                    items,
                    place.right - place.left,
                    mon.scale(),
                    self.settings.notch_layout(),
                )
                .map_or((place.right - place.left).max(1), |(l, r)| r - l);
                let width = self.current_notch_width(ctx, mon).min(available);
                self.start_secondary_panel(
                    name,
                    Page::Quick,
                    RECT {
                        left: mid - width / 2,
                        right: mid - width / 2 + width,
                        top: place.top,
                        bottom: (place.top
                            + (self.settings.notch_layout().height * mon.scale()).round() as i32)
                            .min(mon.full.bottom),
                    },
                    DockEdge::Top,
                );
                if let Some(panel) = &mut self.secondary_panel {
                    panel.topbar = true;
                    panel.hub = true;
                }
            }
        } else if result == 17 {
            self.control(Control::OpenCalendar, ctx);
        } else if result == 18 {
            self.control(Control::OpenWindowsWidgets, ctx);
        } else if result == 2 {
            // Open the palette on the monitor whose search button was clicked.
            let scale = mon.scale();
            let available = [
                (mon.work.right - mon.work.left) as f32 / scale,
                (mon.work.bottom - mon.work.top) as f32 / scale,
            ];
            let size = [
                (available[0] - 24.0).clamp(320.0, 680.0),
                (available[1] - 88.0).clamp(260.0, 470.0),
            ];
            let pos = [
                mon.work.left as f32 / scale + ((available[0] - size[0]) / 2.0).max(0.0),
                mon.work.top as f32 / scale + (available[1] - size[1]).clamp(0.0, 72.0),
            ];
            ctx.data_mut(|d| {
                d.insert_temp(Id::new("universal-search-position"), pos);
                d.insert_temp(Id::new("universal-search-size"), size);
                d.insert_temp(Id::new("universal-search-open"), true);
            });
            self.refresh_launcher();
            ctx.request_repaint();
        } else if result == BATTERY_ACTION {
            self.change_topbar_battery_percentage(ctx, BatteryClick::Placement);
        } else if result == BATTERY_RIGHT_CLICK {
            self.change_topbar_battery_percentage(ctx, BatteryClick::Visibility);
        } else if result == MEDIA_RETURN {
            self.pending_media_open = None;
            self.change_media_location(ctx, false);
        } else if result == MEDIA_PREVIOUS {
            self.media_shortcut(crate::shortcuts::ShortcutAction::Previous);
        } else if result == MEDIA_NEXT {
            self.media_shortcut(crate::shortcuts::ShortcutAction::Next);
        } else if matches!(result, 4 | 7 | MEDIA_PLAY | MEDIA_PAUSE) {
            self.media_shortcut(crate::shortcuts::ShortcutAction::PlayPause);
        } else if result == 5 {
            self.secondary_panel = None;
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            self.control(
                Control::Launch {
                    target: PathBuf::from(root).join("explorer.exe"),
                    args: String::new(),
                },
                ctx,
            );
        } else if let Some(page) = match result {
            2 => Some(Page::Launcher),
            3 | 8 => Some(Page::Wifi),
            _ => None,
        } {
            let name = mon.identity();
            if let Some(item) = items.iter().find(|item| item.action == result) {
                let anchor = RECT {
                    left: place.left + item.left,
                    right: place.left + item.right,
                    top: place.top,
                    bottom: place.bottom,
                };
                if self
                    .secondary_panel
                    .as_ref()
                    .is_some_and(|p| p.topbar && p.device == name && p.page == page)
                {
                    self.secondary_panel = None;
                } else {
                    if self.quick_open {
                        self.close_panel();
                    }
                    self.start_secondary_panel(name, page, anchor, DockEdge::Top);
                    if let Some(panel) = &mut self.secondary_panel {
                        panel.topbar = true;
                    }
                    if page == Page::Wifi {
                        self.scan_wifi();
                    }
                }
            }
        }
        ctx.request_repaint();
    }

    fn draw_top_bar(
        &mut self,
        ctx: &Context,
        mon: Mon,
        visible: bool,
        items: &[NativeItem],
        battery: BatteryDisplay,
    ) {
        let name = mon.identity();
        let title = format!("DesktopUI TopBar {name}");
        let place = bar_bounds(mon);
        let scale = mon.scale();
        let mut clicked = 0;
        let mut hit_regions = Vec::new();
        let mut rendered = false;
        let mut pointer_down = false;
        let viewport_id = ViewportId::from_hash_of(("desktopui-topbar", &name));
        let previous = appearance::foreground_window();
        let mut repaint_child = false;
        ctx.show_viewport_immediate(
            viewport_id,
            viewport_builder(&title, place, scale)
                .with_transparent(false)
                .with_active(false)
                .with_visible(visible),
            |child, class| {
                if class == ViewportClass::Embedded || !visible {
                    return;
                }
                if child.input(|i| i.viewport().close_requested()) {
                    child.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                CentralPanel::default()
                    .frame(Frame::none().fill(Color32::BLACK))
                    .show(child, |ui| {
                        rendered = true;
                        pointer_down = child.input(|i| i.pointer.any_down());
                        let rect = ui.max_rect();
                        // White artwork with a dark contrast edge stays readable
                        // independently of the application's light/dark theme.
                        let fg = Color32::from_rgb(250, 250, 250);
                        let shadow = Color32::from_rgb(18, 18, 18);
                        let p = ui.painter();
                        let ppp = child.pixels_per_point();
                        for item in items {
                            let r = Rect::from_min_max(
                                rect.min + vec2(item.left as f32 / ppp, 0.0),
                                rect.min + vec2(item.right as f32 / ppp, rect.height()),
                            );
                            let region = topbar_region(
                                r,
                                rect.min,
                                ppp,
                                place.right - place.left,
                                place.bottom - place.top,
                            );
                            if region.is_positive() {
                                hit_regions.push(region);
                            }
                            if item.action != 0 {
                                let response = topbar_button(
                                    ui,
                                    r,
                                    Id::new(("topbar-item", item.action)),
                                    item_label(item.action),
                                    fg,
                                );
                                if response.secondary_clicked() && item.action == BATTERY_ACTION {
                                    clicked = BATTERY_RIGHT_CLICK;
                                } else if response.secondary_clicked()
                                    && matches!(item.action, MEDIA_OPEN..=MEDIA_PAUSE)
                                {
                                    clicked = MEDIA_RETURN;
                                } else if response.clicked() {
                                    clicked = item.action;
                                }
                            }
                            let c = r.center();
                            match item.action {
                                MEDIA_OPEN if item.battery_flags & MEDIA_DETAILS != 0 => {
                                    paint_media_details(
                                        p,
                                        r,
                                        item,
                                        self.media_picture(),
                                        fg,
                                        shadow,
                                    );
                                }
                                0 | 5 | 16 | MEDIA_OPEN | TIMER_ACTION | HUB_ACTION => {
                                    let text = decode_label(&item.text);
                                    let clipped = p.with_clip_rect(r.shrink(1.0));
                                    outlined_text(
                                        &clipped,
                                        c,
                                        Align2::CENTER_CENTER,
                                        &text,
                                        13.0,
                                        fg,
                                        shadow,
                                    );
                                }
                                17 => {
                                    let icon = Rect::from_center_size(c, vec2(21.0, 23.0));
                                    p.rect_stroke(icon, 4.0, Stroke::new(2.0_f32, shadow));
                                    p.rect_stroke(icon, 4.0, Stroke::new(1.0_f32, fg));
                                    p.line_segment(
                                        [
                                            icon.left_top() + vec2(1.0, 6.0),
                                            icon.right_top() + vec2(-1.0, 6.0),
                                        ],
                                        Stroke::new(1.0_f32, fg),
                                    );
                                    outlined_text(
                                        p,
                                        c + vec2(0.0, 3.0),
                                        Align2::CENTER_CENTER,
                                        &decode_label(&item.text),
                                        11.0,
                                        fg,
                                        shadow,
                                    );
                                }
                                18 => {
                                    for x in [-5.0, 5.0] {
                                        for y in [-5.0, 5.0] {
                                            p.rect_filled(
                                                Rect::from_center_size(
                                                    c + vec2(x, y),
                                                    vec2(8.0, 8.0),
                                                ),
                                                2.0,
                                                fg,
                                            );
                                        }
                                    }
                                }
                                BATTERY_ACTION => paint_battery(p, r, &battery, fg, shadow),
                                3 | 8 => {
                                    for offset in [
                                        vec2(-1.0, 0.0),
                                        vec2(1.0, 0.0),
                                        vec2(0.0, -1.0),
                                        vec2(0.0, 1.0),
                                    ] {
                                        draw_wifi(
                                            p,
                                            c + vec2(0.0, 6.0) + offset,
                                            self.net.signal,
                                            self.net.ssid.is_some(),
                                            self.radios.wifi,
                                            self.net.internet,
                                            shadow,
                                        );
                                    }
                                    draw_wifi(
                                        p,
                                        c + vec2(0.0, 6.0),
                                        self.net.signal,
                                        self.net.ssid.is_some(),
                                        self.radios.wifi,
                                        self.net.internet,
                                        fg,
                                    );
                                }
                                1 | 2 => {
                                    let symbol: fn(&Painter, Pos2, Color32) = if item.action == 1 {
                                        slider_symbol
                                    } else {
                                        search_symbol
                                    };
                                    for offset in [
                                        vec2(-1.2, 0.0),
                                        vec2(1.2, 0.0),
                                        vec2(0.0, -1.2),
                                        vec2(0.0, 1.2),
                                    ] {
                                        symbol(p, c + offset, shadow);
                                    }
                                    symbol(p, c, fg);
                                }
                                4 | 7 | MEDIA_PLAY | MEDIA_PAUSE => {
                                    let playing = matches!(item.action, 7 | MEDIA_PAUSE);
                                    let available =
                                        self.media.as_ref().is_some_and(|m| m.can_play_pause);
                                    media_symbol(p, c + vec2(0.8, 0.8), playing, shadow);
                                    media_symbol(
                                        p,
                                        c,
                                        playing,
                                        if available {
                                            fg
                                        } else {
                                            fg.gamma_multiply(0.55)
                                        },
                                    );
                                }
                                MEDIA_PREVIOUS | MEDIA_NEXT => {
                                    let previous = item.action == MEDIA_PREVIOUS;
                                    let dir = if previous { -1.0 } else { 1.0 };
                                    let available = self.media.as_ref().is_some_and(|m| {
                                        if previous {
                                            m.can_previous
                                        } else {
                                            m.can_next
                                        }
                                    });
                                    let color = if available {
                                        fg
                                    } else {
                                        fg.gamma_multiply(0.55)
                                    };
                                    for (offset, tint) in
                                        [(vec2(0.8, 0.8), shadow), (Vec2::ZERO, color)]
                                    {
                                        let c = c + offset;
                                        p.add(Shape::convex_polygon(
                                            vec![
                                                c + vec2(-dir * 4.0, -6.0),
                                                c + vec2(dir * 5.0, 0.0),
                                                c + vec2(-dir * 4.0, 6.0),
                                            ],
                                            tint,
                                            Stroke::NONE,
                                        ));
                                        p.rect_filled(
                                            Rect::from_center_size(
                                                c + vec2(dir * 7.0, 0.0),
                                                vec2(2.0, 12.0),
                                            ),
                                            1.0,
                                            tint,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    });
            },
        );
        if let Some(hwnd) = appearance::owned_viewport(&title) {
            let state_id = Id::new(("topbar-hwnd", &name));
            let fresh = ctx.data_mut(|d| {
                let current = hwnd.0 as isize;
                let fresh = d.get_temp::<isize>(state_id) != Some(current);
                d.insert_temp(state_id, current);
                fresh
            });
            if fresh {
                appearance::style_window(hwnd);
                if let Some(previous) = previous {
                    appearance::restore_foreground(hwnd, previous);
                }
            }
            if !pointer_down {
                appearance::place_if_changed(hwnd, place);
            }
            // Refresh z-order without activating the desktop or stealing focus.
            if visible {
                appearance::ensure_topmost(hwnd);
            }
            let alpha_id = Id::new(("topbar-alpha", &name));
            let alpha_ready =
                ctx.data_mut(|d| d.get_temp::<isize>(alpha_id)) == Some(hwnd.0 as isize);
            if fresh || !alpha_ready || !appearance::topbar_color_key_active(hwnd) {
                if appearance::enable_topbar_alpha(hwnd) {
                    ctx.data_mut(|d| d.insert_temp(alpha_id, hwnd.0 as isize));
                    ctx.request_repaint_of(viewport_id);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(500));
                }
            }
            if visible && appearance::topbar_color_key_active(hwnd) {
                appearance::show_topbar_without_activation(hwnd);
                if rendered
                    && !pointer_down
                    && clicked == 0
                    && !self
                        .secondary_panel
                        .as_ref()
                        .is_some_and(|p| p.hub && p.device == name)
                {
                    offer_item_tooltips(
                        hwnd.0 as isize,
                        mon.handle.0 as isize,
                        place,
                        items,
                        self.media.as_ref(),
                    );
                }
            }
            if rendered {
                let region_id = Id::new(("topbar-region", &name));
                let signature = (
                    hwnd.0 as isize,
                    (place.left, place.top, place.right, place.bottom),
                    hit_regions,
                );
                let old = ctx.data_mut(|d| {
                    d.get_temp::<(isize, (i32, i32, i32, i32), Vec<crate::geometry::HitRegion>)>(
                        region_id,
                    )
                });
                // Cache successful native regions; update after DPI, item or
                // clock-width changes. The unused desktop area stays clickable.
                if !signature.2.is_empty()
                    && (fresh || (!pointer_down && old.as_ref() != Some(&signature)))
                {
                    if appearance::set_topbar_hit_regions(hwnd, &signature.2) {
                        ctx.data_mut(|d| d.insert_temp(region_id, signature));
                        // A region change can expose pixels clipped in the previous frame.
                        // Repaint the child explicitly; never wait for mouse input.
                        repaint_child = true;
                        appearance::refresh_topbar(hwnd);
                        ctx.request_repaint_of(viewport_id);
                        ctx.request_repaint_after(Duration::from_millis(16));
                    } else {
                        // Keep the last working region and retry next frame.
                        // An empty native region makes the entire TopBar disappear.
                        ctx.request_repaint_after(Duration::from_millis(150));
                    }
                }
            }
        }
        if clicked > 0 {
            self.handle_topbar_action(ctx, mon, place, items, clicked);
            repaint_child = true;
        }
        if repaint_child {
            ctx.request_repaint_of(viewport_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battery_clicks_change_percentage_without_affecting_charge() {
        let power = PowerState {
            percent: Some(85),
            battery_present: Some(true),
            charging: true,
            ac_online: true,
            ..Default::default()
        };
        let mut settings = Settings::default();
        let outside = BatteryDisplay::new(&power, &settings);
        assert_eq!(outside.text, "85%");
        assert_eq!(outside.flags, BATTERY_CHARGING | BATTERY_AC);
        assert_eq!(outside.width, BATTERY_WIDTH + BATTERY_PERCENT_WIDTH);
        change_battery_percentage(&mut settings, BatteryClick::Placement);
        let inside = BatteryDisplay::new(&power, &settings);
        assert_eq!(inside.flags, BATTERY_INSIDE | BATTERY_CHARGING | BATTERY_AC);
        assert_eq!(inside.width, BATTERY_WIDTH);
        change_battery_percentage(&mut settings, BatteryClick::Placement);
        assert_eq!(BatteryDisplay::new(&power, &settings).flags, outside.flags);
        change_battery_percentage(&mut settings, BatteryClick::Visibility);
        let hidden = BatteryDisplay::new(&power, &settings);
        assert!(hidden.text.is_empty());
        assert_eq!(hidden.width, BATTERY_WIDTH);
        assert_eq!(hidden.charge, 85);
        assert_eq!(hidden.flags & BATTERY_CHARGING, BATTERY_CHARGING);
        change_battery_percentage(&mut settings, BatteryClick::Visibility);
        assert_eq!(BatteryDisplay::new(&power, &settings).width, outside.width);
        change_battery_percentage(&mut settings, BatteryClick::Placement);
        change_battery_percentage(&mut settings, BatteryClick::Visibility);
        change_battery_percentage(&mut settings, BatteryClick::Visibility);
        assert_eq!(BatteryDisplay::new(&power, &settings).flags, inside.flags);
        // A left-click on a hidden percentage reveals the alternate position.
        change_battery_percentage(&mut settings, BatteryClick::Visibility);
        change_battery_percentage(&mut settings, BatteryClick::Placement);
        assert!(settings.top_bar_battery_percent);
        assert!(!settings.top_bar_battery_percent_inside);
        let absent = BatteryDisplay::new(
            &PowerState {
                battery_present: Some(false),
                ..power
            },
            &settings,
        );
        assert_eq!(absent.text, "ARC");
        assert_eq!(absent.charge, -1);
        assert_eq!(absent.flags & BATTERY_CHARGING, 0);
    }

    #[test]
    fn native_status_cluster_is_complete_at_all_common_dpis() {
        let mut settings = Settings::default();
        settings.top_bar_file = true;
        settings.top_bar_search = true;
        settings.top_bar_battery = true;
        settings.top_bar_wifi = true;
        settings.top_bar_media = true;
        settings.show_clock = true;
        settings.top_bar_date = true;
        let battery = BatteryDisplay::new(
            &PowerState {
                percent: Some(100),
                ..Default::default()
            },
            &settings,
        );
        for height in [30, 38, 45, 60, 90] {
            let scale = height as f32 / HEIGHT;
            for width in [1024, 1920, 3840, 7680] {
                let items = native_items(
                    width,
                    scale,
                    &settings,
                    &battery,
                    "12/21 12:34 PM",
                    false,
                    false,
                    None,
                    "",
                    0.0,
                );
                // Test at widths where all controls and File can fit; small
                // widths prioritize controls ahead of the clock and File.
                assert!(items.iter().any(|i| i.action == 1));
                let (offset, length, local) = native_cluster(&items, 1).unwrap();
                assert!(offset >= 0 && offset + length <= width);
                assert!(local
                    .iter()
                    .all(|i| i.left >= 0 && i.right <= length && i.left < i.right));
                assert!(local.iter().any(|i| i.action == BATTERY_ACTION));
                assert!(local.iter().any(|i| i.action == 2));
                assert!(local.iter().any(|i| i.action == 3));
                assert!(!local.iter().any(|i| matches!(i.action, 4 | 7)));
                if width >= 1920 {
                    assert_eq!(local.len(), 7);
                    let (file_offset, file_length, file_items) = native_cluster(&items, 0).unwrap();
                    assert!(file_offset + file_length <= offset);
                    assert_eq!(file_items[0].action, 5);
                    assert_eq!(file_items[0].left, 0);
                }
            }
        }
    }

    #[test]
    fn notch_hides_only_on_the_covered_fullscreen_monitor() {
        let full = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let other = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let normal = RECT {
            left: -1910,
            top: 30,
            right: -10,
            bottom: 1040,
        };
        assert!(!notch_fullscreen_cover(None, false, full));
        assert!(!notch_fullscreen_cover(Some((normal, false)), false, full));
        assert!(!notch_fullscreen_cover(Some((full, true)), false, full));
        assert!(notch_fullscreen_cover(Some((full, false)), false, full));
        assert!(notch_fullscreen_cover(Some((full, true)), true, full));
        assert!(!notch_fullscreen_cover(Some((full, true)), true, other));
    }

    #[test]
    fn notch_profile_is_flush_centered_deep_and_bounded() {
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for dip_width in [
                64.0,
                Settings::default().notch_layout().idle_width,
                344.0,
                Settings::default().notch_layout().envelope(),
                448.0,
            ] {
                for dip_height in [Settings::default().notch_layout().height, 540.0] {
                    let w = (dip_width * scale).round() as i32;
                    let h = (dip_height * scale).round() as i32;
                    let regions = notch_regions((7, 0, 7 + w, h), scale);
                    assert!(regions.len() > 2);
                    assert_eq!(regions.first().unwrap().bounds.1, 0);
                    assert_eq!(regions.last().unwrap().bounds.3, h);
                    assert_eq!(regions.first().unwrap().bounds.0, 7);
                    assert!(regions.last().unwrap().bounds.0 > 7);
                    let mut row = 0;
                    for r in regions {
                        let (l, t, z, b) = r.bounds;
                        assert_eq!(t, row);
                        assert!(l >= 7 && z <= 7 + w && l < z && b > t);
                        assert_eq!(l + z, 14 + w);
                        row = b;
                    }
                    assert_eq!(row, h);
                }
            }
        }
    }

    #[test]
    fn dense_status_groups_leave_a_notch_gap() {
        for scale in [1.0, 1.5, 2.0, 3.0] {
            for width in [768, 1024, 1366, 1920, 3840] {
                let mut items = vec![
                    NativeItem::new(5, 0, width / 3, "File"),
                    NativeItem::new(1, width / 3, 2 * width / 3, ""),
                    NativeItem::new(2, 2 * width / 3, width, ""),
                ];
                reserve_notch_space(&mut items, width, scale, Settings::default().notch_layout());
                let (l, r) =
                    activity_bounds(&items, width, scale, Settings::default().notch_layout())
                        .unwrap();
                assert!(
                    r - l >= (Settings::default().notch_layout().idle_width * scale).round() as i32
                );
                assert!(items.iter().all(|i| i.right <= l || i.left >= r));
            }
        }
    }

    #[test]
    fn customised_notch_fits_available_display_and_motion_speed_is_bounded() {
        let settings = Settings {
            notch_idle_width: 280,
            notch_height: 64,
            notch_music_expansion: 168,
            notch_hover_expand: true,
            ..Settings::default()
        };
        let layout = settings.notch_layout();
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for width in [480, 768, 1024, 1920, 3840] {
                let mut items = vec![
                    NativeItem::new(5, 0, width / 3, "File"),
                    NativeItem::new(1, width / 3, 2 * width / 3, ""),
                    NativeItem::new(2, 2 * width / 3, width, ""),
                ];
                reserve_notch_space(&mut items, width, scale, layout);
                let (l, r) = activity_bounds(&items, width, scale, layout).unwrap();
                let actual = activity_span(width, scale, (r - l) as f32, layout.envelope() * scale);
                assert!(actual.0 >= l && actual.1 <= r && actual.1 > actual.0);
                assert!(items
                    .iter()
                    .all(|i| i.right <= actual.0 || i.left >= actual.1));
            }
        }
        let now = Instant::now();
        let mut fast = ActivityMotion::at(196.0, now);
        let mut slow = fast;
        fast.retarget(344.0, now, true, 1.0, 1.5, NotchMotion::Adaptive);
        slow.retarget(344.0, now, true, 1.0, 0.5, NotchMotion::Adaptive);
        assert!(fast.duration < ACTIVITY_EXPAND && slow.duration > ACTIVITY_EXPAND);
        assert_eq!(fast.width(now + fast.duration), 344.0);
        assert_eq!(slow.width(now + slow.duration), 344.0);
    }

    #[test]
    fn native_shape_sampling_respects_budget_and_final_geometry() {
        let now = Instant::now();
        let interval = Duration::from_millis(33);
        let a = NotchFrameSample::choose(None, now, 196.0, 380.0, 1.0, true, interval);
        let b = NotchFrameSample::choose(
            Some(a),
            now + Duration::from_millis(8),
            200.0,
            380.0,
            1.0,
            true,
            interval,
        );
        assert_eq!(a.width, b.width);
        let final_frame = NotchFrameSample::choose(
            Some(b),
            now + Duration::from_millis(16),
            344.0,
            380.0,
            1.0,
            false,
            interval,
        );
        assert_eq!(final_frame.width, 344.0);
        let dpi_change = NotchFrameSample::choose(
            Some(a),
            now + Duration::from_millis(8),
            392.0,
            760.0,
            2.0,
            true,
            interval,
        );
        assert_eq!(dpi_change.width, 392.0);
    }

    #[test]
    fn music_reveal_is_monotonic_and_retargeting_preserves_width() {
        let start = Instant::now();
        for scale in [1.0, 1.5, 2.0, 3.0] {
            let idle = Settings::default().notch_layout().idle_width * scale;
            let music = 344.0 * scale;
            let mut motion = ActivityMotion::at(idle, start);
            motion.retarget(music, start, true, scale, 1.0, NotchMotion::Adaptive);
            assert_eq!(motion.duration, ACTIVITY_EXPAND);
            let mut previous = idle;
            for millis in (0..=390).step_by(10) {
                let at = start + Duration::from_millis(millis);
                let current = motion.width(at);
                assert!(current >= previous && current <= music);
                previous = current;
                // New song information must not restart the width change.
                motion.retarget(music, at, true, scale, 1.0, NotchMotion::Adaptive);
            }
            let settled = start + ACTIVITY_EXPAND;
            assert_eq!(motion.width(settled), music);
            assert!(!motion.moving(settled));
            motion.retarget(idle, settled, true, scale, 1.0, NotchMotion::Adaptive);
            assert_eq!(motion.duration, ACTIVITY_COLLAPSE);
            let halfway = settled + Duration::from_millis(170);
            let width = motion.width(halfway);
            motion.retarget(
                Settings::default().notch_layout().envelope() * scale,
                halfway,
                true,
                scale,
                1.0,
                NotchMotion::Adaptive,
            );
            assert_eq!(motion.width(halfway), width);
            motion.retarget(idle, halfway, false, scale, 1.0, NotchMotion::Adaptive);
            assert_eq!(motion.width(halfway), idle);
            assert!(!motion.moving(halfway));
        }
    }

    #[test]
    fn song_swaps_crossfade_without_restarting_on_metadata_refresh() {
        let start = Instant::now();
        let track = |title: &str| NotchTrack {
            artwork: None,
            metadata: Arc::new((title.into(), "Artist".into(), "Player".into(), "app".into())),
            labels: Arc::new((title.into(), "Artist".into())),
        };
        let mut fade = NotchMediaFade::new(start);
        fade.update(
            Some(track("First")),
            start,
            false,
            1.0,
            NotchMotion::Adaptive,
        );
        let switch = start + Duration::from_secs(1);
        fade.update(
            Some(track("Second")),
            switch,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.song_mix(switch), 0.0);
        assert_eq!(fade.outgoing.as_ref().unwrap().metadata.0, "First");
        let early = switch + Duration::from_millis(60);
        let mix = fade.song_mix(early);
        fade.update(
            Some(track("Second")),
            early,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.song_mix(early), mix);
        fade.update(
            Some(track("Third")),
            early,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.outgoing.as_ref().unwrap().metadata.0, "First");
        let settled = early + Duration::from_millis(300);
        fade.update(
            Some(track("Third")),
            settled,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.song_mix(settled), 1.0);
        assert!(fade.outgoing.is_none());
        assert!(!fade.moving(settled));
        fade.update(
            Some(track("Fourth")),
            settled,
            false,
            1.0,
            NotchMotion::Adaptive,
        );
        assert!(fade.outgoing.is_none());
        assert_eq!(fade.track.as_ref().unwrap().metadata.0, "Fourth");
    }

    #[test]
    fn music_metadata_fade_keeps_track_only_until_stop_settles() {
        let start = Instant::now();
        let track = |title: &str| NotchTrack {
            artwork: None,
            metadata: Arc::new((
                title.into(),
                "Actual artist".into(),
                String::new(),
                String::new(),
            )),
            labels: Arc::new((title.into(), "Actual artist".into())),
        };
        let mut fade = NotchMediaFade::new(start);
        fade.update(
            Some(track("First")),
            start,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.opacity(start), 0.0);
        let mid = start + Duration::from_millis(115);
        let partial = fade.opacity(mid);
        assert!(partial > 0.0 && partial < 1.0);
        fade.update(None, mid, true, 1.0, NotchMotion::Adaptive);
        assert_eq!(fade.opacity(mid), partial);
        assert_eq!(fade.track.as_ref().unwrap().labels.0.as_str(), "First");
        let reverse = mid + Duration::from_millis(90);
        let alpha = fade.opacity(reverse);
        fade.update(
            Some(track("Second")),
            reverse,
            true,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.opacity(reverse), alpha);
        assert_eq!(fade.track.as_ref().unwrap().labels.0.as_str(), "Second");
        let playing = reverse + Duration::from_millis(270);
        assert_eq!(fade.opacity(playing), 1.0);
        fade.update(None, playing, true, 1.0, NotchMotion::Adaptive);
        let stopped = playing + Duration::from_millis(250);
        fade.update(None, stopped, true, 1.0, NotchMotion::Adaptive);
        assert_eq!(fade.opacity(stopped), 0.0);
        assert!(fade.track.is_none());
        assert!(!fade.moving(stopped));
        fade.update(
            Some(track("Third")),
            stopped,
            false,
            1.0,
            NotchMotion::Adaptive,
        );
        assert_eq!(fade.opacity(stopped), 1.0);
        fade.update(None, stopped, false, 1.0, NotchMotion::Adaptive);
        assert!(fade.track.is_none());
    }

    #[test]
    fn optimized_notch_bands_match_row_by_row_geometry() {
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for width in [1, 3, 80, 196, 380, 1344] {
                for height in [1, 2, 17, 38, 150, 540, 1620] {
                    let rows = notch_regions((7, 0, 7 + width, height), scale);
                    let shoulder = (12.0 * scale)
                        .min(width as f32 / 6.0)
                        .min(height as f32 / 3.0);
                    let radius = (18.0 * scale)
                        .min(width as f32 / 5.0)
                        .min(height as f32 / 3.0);
                    for row in 0..height {
                        let y = row as f32 + 0.5;
                        let f = (y / shoulder.max(1.0)).clamp(0.0, 1.0);
                        let side = shoulder * f * f * (3.0 - 2.0 * f);
                        let dy = (y - (height as f32 - radius)).max(0.0).min(radius);
                        let bottom = radius - (radius * radius - dy * dy).max(0.0).sqrt();
                        let inset = ((side + bottom).round() as i32).min((width - 1) / 2);
                        let band = rows
                            .iter()
                            .find(|r| r.bounds.1 <= row && row < r.bounds.3)
                            .unwrap();
                        assert_eq!(
                            (band.bounds.0, band.bounds.2),
                            (7 + inset, 7 + width - inset)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn actual_track_and_cover_layout_present_from_first_reveal_frame() {
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let width = (64.0_f32 * scale).round() as i32;
            let item = activity_media_item((0, width), scale, "Actual track", "Actual artist");
            assert_eq!(item.action, MEDIA_OPEN);
            assert_ne!(item.battery_flags & MEDIA_DETAILS, 0);
            assert_eq!(decode_label(&item.text), "Actual track");
            assert_eq!(decode_label(&item.artist), "Actual artist");
        }
    }

    #[test]
    fn live_activity_width_is_centered_and_bounded_during_spring_overshoot() {
        let layout = Settings::default().notch_layout();
        assert!(layout.width(true, false, false) > layout.width(false, false, false));
        assert!(layout.width(false, true, false) > layout.width(false, false, true));
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for width in [480, 768, 1280, 1920, 3840] {
                let items = vec![
                    NativeItem::new(5, 0, 80, ""),
                    NativeItem::new(1, width - 120, width, ""),
                ];
                if let Some((l, r)) =
                    activity_bounds(&items, width, scale, Settings::default().notch_layout())
                {
                    for value in [
                        0.0,
                        Settings::default().notch_layout().idle_width * scale,
                        Settings::default().notch_layout().envelope() * scale,
                        1000.0,
                    ] {
                        let (a, b) = activity_span(width, scale, (r - l) as f32, value);
                        assert!(a >= l && b <= r && b > a);
                        assert!((a + b - width).abs() <= 1);
                    }
                }
            }
        }
    }

    #[test]
    fn activity_hub_stays_centered_on_hover_and_never_overlaps_status() {
        for scale in [1.0, 1.5, 2.0, 3.0] {
            for width in (360..=3840).step_by(31) {
                let mut base = vec![
                    NativeItem::new(5, 0, (60.0 * scale) as i32, "File"),
                    NativeItem::new(1, width - (120.0 * scale) as i32, width, ""),
                ];
                if let Some(bounds) =
                    activity_bounds(&base, width, scale, Settings::default().notch_layout())
                {
                    let original = base.clone();
                    append_activity(
                        &mut base,
                        bounds,
                        scale,
                        Some(("Track", "Artist", true)),
                        false,
                        Some("Timer"),
                    );
                    let collapsed = native_cluster(&base, 2).unwrap();
                    let mut expanded = original;
                    append_activity(
                        &mut expanded,
                        bounds,
                        scale,
                        Some(("Track", "Artist", true)),
                        true,
                        None,
                    );
                    let opened = native_cluster(&expanded, 2).unwrap();
                    assert_eq!((collapsed.0, collapsed.1), (opened.0, opened.1));
                    assert!((2 * opened.0 + opened.1 - width).abs() <= 2);
                    assert!(expanded.iter().any(|i| i.action == MEDIA_OPEN));
                    for (index, a) in expanded.iter().enumerate() {
                        for b in &expanded[index + 1..] {
                            assert!(a.left >= b.right || a.right <= b.left);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn moved_player_centered_without_overlapping_status_and_file() {
        let settings = Settings::default();
        let battery = BatteryDisplay::new(&PowerState::default(), &settings);
        for (width, scale) in [(1920, 1.0), (2560, 1.5), (3840, 2.0), (1280, 1.25)] {
            let items = native_items(
                width,
                scale,
                &settings,
                &battery,
                "Clock",
                false,
                true,
                Some("Track"),
                "Artist",
                70.0,
            );
            let (offset, length, center) = native_cluster(&items, 2).unwrap();
            assert!((offset * 2 + length - width).abs() <= 2);
            assert!(center.iter().any(|i| i.action == MEDIA_OPEN));
            for a in &items {
                for b in &items {
                    if a.action != b.action {
                        assert!(a.right <= b.left || b.right <= a.left);
                    }
                }
            }
            assert!(!items.iter().any(|i| matches!(i.action, 4 | 7)));
        }
        assert_eq!(item_label(1), "Control Center");
        assert_eq!(item_label(2), "Universal Search");
        assert_eq!(item_label(8), "Internet");
        assert_eq!(item_label(BATTERY_ACTION), "Battery");
    }

    #[test]
    fn cover_artist_and_controls_share_the_center_without_collisions() {
        let mut settings = Settings::default();
        settings.top_bar_file = true;
        settings.top_bar_search = true;
        settings.top_bar_battery = true;
        settings.top_bar_wifi = true;
        settings.top_bar_media = true;
        settings.top_bar_date = true;
        settings.show_clock = true;
        for h in [30, 38, 45, 60, 90] {
            let scale = h as f32 / HEIGHT;
            for width in (480..=3840).step_by(20) {
                for inside in [false, true] {
                    settings.top_bar_battery_percent_inside = inside;
                    let battery = BatteryDisplay::new(
                        &PowerState {
                            percent: Some(100),
                            ..Default::default()
                        },
                        &settings,
                    );
                    let items = native_items(
                        width,
                        scale,
                        &settings,
                        &battery,
                        "12/21 12:34 PM",
                        false,
                        true,
                        Some("A very long track name"),
                        "The performing artist",
                        190.0,
                    );
                    for (i, a) in items.iter().enumerate() {
                        assert!(a.left >= 0 && a.right <= width && a.left < a.right);
                        for b in items.iter().skip(i + 1) {
                            assert!(a.right <= b.left || b.right <= a.left);
                        }
                    }
                    if let Some((left, length, center)) = native_cluster(&items, 2) {
                        assert!((2 * left + length - width).abs() <= 2);
                        let edge = left + length;
                        for item in items.iter().filter(|i| item_slot(i.action) != 2) {
                            assert!(
                                item.right + (7.0 * scale).floor() as i32 <= left
                                    || edge + (7.0 * scale).floor() as i32 <= item.left
                            );
                        }
                        let info = center.iter().find(|i| i.action == MEDIA_OPEN).unwrap();
                        if info.battery_flags & MEDIA_DETAILS != 0 {
                            assert!(
                                info.right - info.left
                                    >= (MEDIA_MIN_DETAILS_WIDTH * scale).round() as i32
                            );
                            assert_eq!(decode_label(&info.artist), "The performing artist");
                        }
                    }
                    if width >= (1920.0 * scale).round() as i32 {
                        let info = items.iter().find(|i| i.action == MEDIA_OPEN).unwrap();
                        assert_ne!(info.battery_flags & MEDIA_DETAILS, 0);
                        assert!(items.iter().any(|i| i.action == MEDIA_PREVIOUS));
                        assert!(items.iter().any(|i| i.action == MEDIA_NEXT));
                    }
                }
            }
        }
    }

    #[test]
    fn adaptive_center_player_follows_text_without_using_status_space() {
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let roomy = (800.0 * scale) as i32;
            let (small, short_controls) = center_media_size(roomy, scale, 45.0).unwrap();
            let (large, long_controls) = center_media_size(roomy, scale, 320.0).unwrap();
            assert!(large > small && short_controls == 3 && long_controls == 3);
            for room in 0..roomy {
                for measured in [0.0, 40.0, 200.0, 2000.0] {
                    if let Some((width, buttons)) = center_media_size(room, scale, measured) {
                        let button = (BUTTON * scale).round() as i32;
                        assert!(width > buttons * button && width <= room);
                        assert!(width <= (MEDIA_MAX_WIDTH * scale).round() as i32);
                        assert!(matches!(buttons, 0 | 1 | 3));
                    }
                }
            }
        }
        let settings = Settings::default();
        let battery = BatteryDisplay::new(&PowerState::default(), &settings);
        for width in (480..=3840).step_by(19) {
            for measured in [35.0, 130.0, 200.0, 1000.0] {
                let items = native_items(
                    width,
                    1.0,
                    &settings,
                    &battery,
                    "Clock",
                    false,
                    true,
                    Some("Track"),
                    "Artist • Spotify",
                    measured,
                );
                for (index, item) in items.iter().enumerate() {
                    assert!(item.left >= 0 && item.right <= width && item.left < item.right);
                    for other in &items[index + 1..] {
                        assert!(item.right <= other.left || other.right <= item.left);
                    }
                }
                if let Some((left, length, _)) = native_cluster(&items, 2) {
                    assert!((2 * left + length - width).abs() <= 2);
                }
            }
        }
    }

    #[test]
    fn hover_uses_full_unshortened_title_and_artist() {
        let title = "A long track title with extended metadata ".repeat(7);
        let artist = "A particularly long performing artist ".repeat(8);
        let title = title.trim();
        let artist = artist.trim();
        assert!(title.encode_utf16().count() > 96);
        for action in [
            MEDIA_OPEN,
            MEDIA_PREVIOUS,
            MEDIA_NEXT,
            MEDIA_PLAY,
            MEDIA_PAUSE,
        ] {
            let text = media_hover_text(action, title, artist, "Spotify");
            assert!(text.contains(title));
            assert!(text.contains(artist));
            assert!(text.contains("Playing on: Spotify"));
            assert!(text.contains('\n'));
        }
        let safe = media_hover_text(MEDIA_OPEN, "Song\0 name", "Artist\r\nName", "Spotify");
        assert!(!safe.contains('\0'));
        assert!(safe.contains("Artist  Name"));
        assert!(media_hover_text(MEDIA_OPEN, "", "", "").contains("Unknown artist"));
        assert!(media_hover_text(MEDIA_OPEN, "Track", "Artist", "Spotify")
            .contains("Open Control Center"));
        assert!(media_hover_text(MEDIA_OPEN, "Track", "Artist", "Spotify")
            .contains("Right-click to move to Dock"));
        assert_ne!(MEDIA_OPEN, MEDIA_RETURN);
        assert_eq!(item_slot(MEDIA_OPEN), 2);
        assert_ne!(item_slot(MEDIA_RETURN), 2);
    }

    #[test]
    fn artist_and_title_encoding_never_splits_surrogate_pairs() {
        let label = "🎵".repeat(80);
        let encoded = encode_label(&label);
        let decoded = decode_label(&encoded);
        assert!(!decoded.contains('�'));
        assert!(decoded.ends_with('…'));
        assert_eq!(encoded[63], 0);
    }

    #[test]
    fn narrow_appbar_rect_does_not_reduce_native_monitor_width() {
        let full = RECT {
            left: -1920,
            top: -200,
            right: 0,
            bottom: 880,
        };
        let shell = RECT {
            left: -1920,
            top: -170,
            right: -1800,
            bottom: -125,
        };
        let bounds = render_bounds(full, 1.5, Some(shell));
        assert_eq!(
            bounds,
            RECT {
                top: -170,
                bottom: -125,
                ..full
            }
        );
    }

    #[test]
    fn physical_top_bar_uses_monitor_origin_and_dpi() {
        let monitor = RECT {
            left: -2560,
            top: -200,
            right: 0,
            bottom: 1240,
        };
        let fitted = bar_rect(monitor, 1.5);
        assert_eq!(fitted.left, monitor.left);
        assert_eq!(fitted.right, monitor.right);
        assert_eq!(fitted.top, monitor.top);
        assert_eq!(fitted.bottom, -155);
    }

    #[test]
    fn empty_middle_is_outside_topbar_hit_regions() {
        let left = Rect::from_min_size(pos2(8.0, 1.0), vec2(52.0, 28.0));
        let right = Rect::from_min_size(pos2(1100.0, 1.0), vec2(90.0, 28.0));
        let regions = [
            topbar_region(left, Pos2::ZERO, 1.5, 1800, 45),
            topbar_region(right, Pos2::ZERO, 1.5, 1800, 45),
        ];
        assert!(regions.iter().all(|r| r.is_positive()));
        assert!(regions[0].bounds.2 < 900 && regions[1].bounds.0 > 900);
        assert!(regions.iter().all(|r| r.bounds.3 <= 45));
    }

    #[test]
    fn timer_never_overlaps_menu_or_status() {
        for width in [420, 1024, 1920, 3840] {
            for scale in [1.0, 1.5, 3.0] {
                let mut items = vec![
                    NativeItem::new(5, 0, width / 5, "File"),
                    NativeItem::new(1, width * 4 / 5, width, ""),
                ];
                if let Some(bounds) =
                    activity_bounds(&items, width, scale, Settings::default().notch_layout())
                {
                    append_activity(&mut items, bounds, scale, None, false, Some("05:00"));
                }
                for timer in items.iter().filter(|i| i.action == TIMER_ACTION) {
                    assert!(timer.left >= 0 && timer.right <= width);
                    assert!(items
                        .iter()
                        .filter(|i| i.action != TIMER_ACTION)
                        .all(|i| timer.right <= i.left || timer.left >= i.right));
                }
            }
        }
    }

    #[test]
    fn optional_items_cannot_overlap() {
        let mut edge = 90.0;
        assert!(claim(&mut edge, 8.0, 0.0, 31.0, HEIGHT).is_some());
        assert!(claim(&mut edge, 8.0, 0.0, 31.0, HEIGHT).is_some());
        assert!(claim(&mut edge, 8.0, 0.0, 31.0, HEIGHT).is_none());
        assert_eq!(edge, 28.0);
    }
}
