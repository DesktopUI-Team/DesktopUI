//! Additional, independently positioned native viewport docks. No secondary
//! AppBar registration or Explorer changes: the root retains recovery ownership.
use super::*;
use crate::dock_features::{Visibility, VisibilityInput};
use crate::platform::monitors::Mon;
use windows::Win32::Foundation::RECT;
#[path = "top_bar.rs"]
mod top_bar;

pub(super) struct SecondaryDock {
    order: Vec<String>,
    items: Vec<AnimItem>,
    generation: Option<u64>,
    filter: Option<isize>,
    offset: usize,
    visibility: Visibility,
    preview: preview::Preview,
    hwnd: HWND,
    last_rect: Option<RECT>,
    last_diameter: Option<i32>,
    acrylic: appearance::AcrylicBackdrop,
    motion_at: Option<Instant>,
    icon_check: Option<Instant>,
    icon_offset: Option<(usize, usize)>,
    reveal_at: Option<Instant>,
}
impl Default for SecondaryDock {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            items: Vec::new(),
            generation: None,
            filter: None,
            offset: 0,
            visibility: Visibility::default(),
            preview: preview::Preview::new(),
            hwnd: HWND::default(),
            last_rect: None,
            last_diameter: None,
            acrylic: Default::default(),
            motion_at: None,
            icon_check: None,
            icon_offset: None,
            reveal_at: None,
        }
    }
}

/// One optional, non-interactive native backdrop per visible notch. The
/// root drops these on display removal, fullscreen, safe mode and exit.
#[derive(Default)]
pub(super) struct NotchBackdrop {
    acrylic: appearance::AcrylicBackdrop,
    geometry: Option<(
        RECT,
        (i32, i32, i32, i32),
        u32,
        Vec<crate::geometry::HitRegion>,
    )>,
    attempt: Option<(isize, Instant)>,
}
impl NotchBackdrop {
    pub(super) fn hide(&mut self) {
        if self.acrylic.active() {
            self.acrylic.hide();
            self.attempt = None;
        }
    }
    pub(super) fn sync(
        &mut self,
        hwnd: HWND,
        place: RECT,
        bounds: (i32, i32, i32, i32),
        scale: f32,
        light: bool,
    ) {
        let changed = self
            .geometry
            .as_ref()
            .is_none_or(|(r, b, dpi, _)| *r != place || *b != bounds || *dpi != scale.to_bits());
        if changed {
            self.geometry = Some((
                place,
                bounds,
                scale.to_bits(),
                top_bar::notch_regions(bounds, scale),
            ));
            self.attempt = None;
        }
        let retry = self
            .attempt
            .is_none_or(|(h, at)| h != hwnd.0 as isize || at.elapsed() >= Duration::from_secs(2));
        // The native helper still checks that the backdrop is immediately
        // behind the renderer, and never fights another application's z-order.
        if self.acrylic.active() || retry {
            if let Some((_, _, _, regions)) = self.geometry.as_ref() {
                self.acrylic.show_shaped(
                    hwnd,
                    place.left,
                    place.top,
                    place.right - place.left,
                    place.bottom - place.top,
                    regions,
                    light,
                );
                self.attempt = Some((hwnd.0 as isize, Instant::now()));
            }
        }
    }
}

/// A finite, timestamp-driven reveal. Missed frames do not slow the
/// animation down, and reversing direction starts at the current position.
#[derive(Clone, Copy)]
struct HubReveal {
    from: f32,
    target: f32,
    started: Instant,
    duration: Duration,
    profile: crate::settings::NotchMotion,
}

impl HubReveal {
    fn at(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            target: value,
            started: now,
            duration: Duration::ZERO,
            profile: crate::settings::NotchMotion::Adaptive,
        }
    }

    fn value(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= self.duration {
            return self.target;
        }
        let t = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        let ease = self.profile.reveal_ease(t);
        (self.from + (self.target - self.from) * ease).clamp(0.0, 1.0)
    }

    fn moving(&self, now: Instant) -> bool {
        self.from != self.target && now.saturating_duration_since(self.started) < self.duration
    }

    fn retarget(
        &mut self,
        target: f32,
        now: Instant,
        animate: bool,
        speed: f32,
        profile: crate::settings::NotchMotion,
    ) {
        let current = self.value(now);
        if !animate {
            if self.target != target || current != target {
                *self = Self::at(target, now);
            }
        } else if self.target != target {
            let distance = (target - current).abs();
            if distance < 0.001 {
                *self = Self::at(target, now);
                return;
            }
            let base_ms = if target > current {
                320.0_f32
            } else {
                270.0_f32
            };
            let duration = Duration::from_millis(
                ((base_ms * distance.sqrt()).max(100.0) / speed.max(0.5))
                    .round()
                    .max(55.0) as u64,
            );
            *self = Self {
                from: current,
                target,
                started: now,
                duration,
                profile,
            };
        }
    }

    fn glass_delay(&self, now: Instant) -> Duration {
        (self.duration + Duration::from_millis(140))
            .saturating_sub(now.saturating_duration_since(self.started))
    }

    fn handoff_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) >= self.duration + Duration::from_millis(300)
    }
}

pub(super) struct SecondaryPanel {
    device: String,
    topbar: bool,
    hub: bool,
    closing: bool,
    reveal: HubReveal,
    reveal_sample: Option<(Instant, f32)>,
    hub_placement: Option<(isize, RECT, Instant)>,
    hub_glass_attempt: Option<(isize, RECT, Instant)>,
    hub_glass_regions: Option<(RECT, u32, Vec<crate::geometry::HitRegion>)>,
    reveal_region: Option<(isize, crate::geometry::HitRegion)>,
    acrylic: appearance::AcrylicBackdrop,
    page: Page,
    input: PanelInput,
    anchor: RECT,
    edge: DockEdge,
    focus: bool,
    opened: Instant,
    // Actual foreground after the first correctly placed TopBar popup frame.
    // The native status bar itself deliberately never takes keyboard focus.
    topbar_foreground: Option<isize>,
    region: Option<(HWND, crate::geometry::HitRegion)>,
    /// As `panel_offset` and `panel_drag` on the main display.
    offset: Vec2,
}

impl SecondaryPanel {
    pub(super) fn is_activity_hub(&self) -> bool {
        self.hub
    }
    pub(super) fn is_open_page(&self, page: Page) -> bool {
        self.page == page && !self.closing
    }
    pub(super) fn clear_radio_input(&mut self, page: Page) {
        if self.page == page {
            self.input.clear_sensitive();
        }
    }
    pub(super) fn matches_hub_window(&self, owner: isize) -> bool {
        self.hub && self.reveal_region.is_some_and(|(h, _)| h == owner)
    }
    pub(super) fn close_activity_hub(&mut self) {
        if self.hub {
            self.closing = true;
        }
    }
    /// The idle notch is allowed to render behind the final collapsed frame,
    /// so it is ready before the expanded viewport is retired.
    fn hub_handoff(&self, now: Instant) -> bool {
        self.hub && self.closing && self.reveal.target == 0.0 && !self.reveal.moving(now)
    }
    pub(super) fn is_launcher(&self) -> bool {
        self.page == Page::Launcher
    }
}

impl Drop for SecondaryPanel {
    fn drop(&mut self) {
        if self.hub {
            platform::clickaway::set_hub(None);
        }
        if self.topbar {
            let title = format!("DesktopUI TopBar panel {}", self.device);
            if let Some(hwnd) = appearance::owned_viewport(&title) {
                appearance::hide_topbar_popup(hwnd);
            }
        }
    }
}

#[derive(Clone)]
enum DockIntent {
    Click(usize),
    Launch(usize),
    Pin(usize),
    Unpin(usize),
    Activate(isize),
    Minimize(isize),
    Close(isize),
    Context(usize),
    WindowAction(usize, WindowAction),
    Recent(usize),
    ShowDesktop,
    Panel(Page),
    Settings,
    Drop(Option<usize>, PathBuf),
}

fn local_rect(r: RECT, scale: f32) -> Rect {
    Rect::from_min_size(
        Pos2::ZERO,
        vec2(
            (r.right - r.left) as f32 / scale,
            (r.bottom - r.top) as f32 / scale,
        ),
    )
}
fn physical_rect(r: Rect, origin: RECT, scale: f32) -> RECT {
    RECT {
        left: origin.left + (r.left() * scale).round() as i32,
        top: origin.top + (r.top() * scale).round() as i32,
        right: origin.left + (r.right() * scale).round() as i32,
        bottom: origin.top + (r.bottom() * scale).round() as i32,
    }
}
fn hub_reveal_region(
    pw: i32,
    ph: i32,
    scale: f32,
    base_width: i32,
    base_height: i32,
    progress: f32,
) -> crate::geometry::HitRegion {
    let progress = progress.clamp(0.0, 1.0);
    let min_width = base_width.clamp(1, pw.max(1));
    let min_height = base_height.clamp(1, ph.max(1));
    let sw = (min_width as f32 + (pw - min_width) as f32 * progress).round() as i32;
    let sh = (min_height as f32 + (ph - min_height) as f32 * progress).round() as i32;
    let l = (pw - sw) / 2;
    crate::geometry::HitRegion {
        bounds: (l, 0, l + sw, sh),
        diameter: ((2.0 * controls::QUICK_RADIUS * scale).round() as i32)
            .min(sh)
            .min(sw),
    }
}

fn viewport_builder(title: &str, r: RECT, scale: f32) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title(title)
        .with_position([r.left as f32 / scale, r.top as f32 / scale])
        .with_inner_size(local_rect(r, scale).size())
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
}

// The TopBar popup must retain per-pixel alpha too: an opaque HWND hides
// the separate native backdrop even when egui paints translucent colours.
#[cfg(test)]
fn panel_viewport_builder(title: &str, r: RECT, scale: f32, topbar: bool) -> ViewportBuilder {
    let builder = viewport_builder(title, r, scale).with_active(!topbar);
    if topbar {
        builder.with_visible(false)
    } else {
        builder
    }
}

fn panel_radius(page: Page) -> f32 {
    match page {
        Page::Quick => controls::QUICK_RADIUS,
        Page::Launcher => 0.0,
        _ => controls::PANEL_RADIUS,
    }
}

fn panel_hit_region(page: Page, r: RECT, scale: f32) -> crate::geometry::HitRegion {
    crate::geometry::HitRegion {
        bounds: (0, 0, r.right - r.left, r.bottom - r.top),
        diameter: (2.0 * panel_radius(page) * scale).round() as i32,
    }
}

fn hit_button(ui: &Ui, rect: Rect, id: Id, label: &str, fg: Color32) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if response.hovered() {
        ui.painter().rect_filled(rect, 9.0, fg.gamma_multiply(0.12));
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 9.0, Stroke::new(1.0_f32, fg));
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
}

fn additional_indices(total: usize, primary: usize, count: u8) -> impl Iterator<Item = usize> {
    (0..total)
        .filter(move |index| *index != primary)
        .take(usize::from(
            count.clamp(1, crate::settings::MAX_DOCK_DISPLAYS) - 1,
        ))
}

pub(super) fn selected_monitors(monitors: &[Mon], primary: usize, count: u8) -> Vec<Mon> {
    additional_indices(monitors.len(), primary, count)
        .map(|index| monitors[index])
        .collect()
}

impl DockApp {
    pub(super) fn draw_secondary_docks(&mut self, ctx: &Context) {
        self.draw_top_bars(ctx);
        if self.safe_mode || self.settings.dock_display_count <= 1 {
            self.secondary_docks.clear();
            if self.secondary_panel.as_ref().is_some_and(|p| !p.topbar) {
                self.secondary_panel = None;
            }
            self.draw_secondary_panel(ctx);
            return;
        }
        let monitors = selected_monitors(
            &self.monitors,
            self.settings.monitor,
            self.settings.dock_display_count,
        );
        let mut retained = HashMap::new();
        let foreground = self.foreground_cache;
        for (slot, mon) in monitors.iter().enumerate() {
            let name = mon.identity();
            // Retire inactive secondary viewports and their preview/blur resources;
            // pointer/foreground activity re-creates them without extra input polls.
            if self.settings.suspend_inactive_displays
                && self.activity.dormant(mon.handle.0 as isize)
                && !self
                    .secondary_panel
                    .as_ref()
                    .is_some_and(|p| p.device == name)
            {
                continue;
            }
            let mut state = self.secondary_docks.remove(&name).unwrap_or_default();
            self.draw_secondary_dock(ctx, *mon, slot, &mut state, foreground);
            retained.insert(name, state);
        }
        // Dropping a vanished display closes its DWM preview. Unsubmitted egui
        // viewports are closed by eframe. No global taskbar state is changed.
        self.secondary_docks = retained;
        if self
            .secondary_panel
            .as_ref()
            .is_some_and(|panel| !panel.topbar && !self.secondary_docks.contains_key(&panel.device))
        {
            self.secondary_panel = None;
        }
        self.draw_secondary_panel(ctx);
        if !self.secondary_docks.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(
                if self.gaming_active
                    || self.settings.low_resource_mode
                    || self.settings.performance_profile.constrained()
                    || self.activity.user_idle
                {
                    350
                } else {
                    120
                },
            ));
        }
    }

    pub(super) fn draw_display_identification(&mut self, ctx: &Context) {
        let Some(until) = self.identify_until else {
            return;
        };
        if Instant::now() >= until {
            self.identify_until = None;
            return;
        }
        for (index, mon) in self.monitors.iter().enumerate().take(16) {
            let scale = mon.scale();
            let screen = local_rect(mon.work, scale);
            let rect = Rect::from_center_size(
                screen.center(),
                vec2(
                    240.0_f32.min(screen.width()),
                    140.0_f32.min(screen.height()),
                ),
            );
            let location = physical_rect(rect, mon.work, scale);
            let identity = mon.identity();
            let title = format!("DesktopUI identify {}", mon.name());
            let previous = appearance::foreground_window();
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of(("desktopui-display-id", &identity)),
                viewport_builder(&title, location, scale),
                |child, class| {
                    if class == ViewportClass::Embedded {
                        return;
                    }
                    if child.input(|i| i.viewport().close_requested()) {
                        child.send_viewport_cmd(ViewportCommand::CancelClose);
                    }
                    CentralPanel::default()
                        .frame(Frame::none())
                        .show(child, |ui| {
                            let r = child.screen_rect().shrink(1.0);
                            let painter = ui.painter();
                            painter.rect_filled(r, 18.0, Color32::from_gray(28));
                            painter.rect_stroke(
                                r,
                                18.0,
                                Stroke::new(1.0_f32, Color32::from_gray(140)),
                            );
                            painter.text(
                                r.center() - vec2(0.0, 13.0),
                                Align2::CENTER_CENTER,
                                (index + 1).to_string(),
                                FontId::proportional(58.0),
                                Color32::WHITE,
                            );
                            painter.text(
                                r.center() + vec2(0.0, 44.0),
                                Align2::CENTER_CENTER,
                                format!(
                                    "{} × {}",
                                    mon.full.right - mon.full.left,
                                    mon.full.bottom - mon.full.top
                                ),
                                FontId::proportional(14.0),
                                Color32::from_gray(205),
                            );
                        });
                },
            );
            if let Some(hwnd) = appearance::owned_viewport(&title) {
                appearance::style_window(hwnd);
                appearance::place_if_changed(hwnd, location);
                if let Some(previous) = previous {
                    appearance::restore_foreground(hwnd, previous);
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn draw_secondary_dock(
        &mut self,
        ctx: &Context,
        mon: Mon,
        slot: usize,
        state: &mut SecondaryDock,
        foreground: Option<(RECT, bool)>,
    ) {
        let profile = self.settings.extra_placement(&mon.identity(), slot);
        let edge = profile.edge;
        let vertical = edge.vertical();
        let scale = mon.scale();
        let work = mon.work;
        let screen = local_rect(work, scale);
        if screen.width() < 100.0 || screen.height() < 100.0 {
            state.preview.dismiss();
            state.acrylic.hide();
            return;
        }
        let filter = self
            .settings
            .per_display_windows
            .then_some(mon.handle.0 as isize);
        let motion = self.settings.animations
            && !self.gaming_active
            && !self.settings.low_resource_mode
            && !self.motion_reduced()
            && !(self.settings.battery_saver_mode && self.power.battery_saver);
        let interval = self.animation_interval();
        let now = Instant::now();
        let dt = crate::dock_features::motion_dt(
            state
                .motion_at
                .replace(now)
                .map_or(1.0 / 60.0, |at| now.duration_since(at).as_secs_f32()),
            self.settings.animation_speed * self.settings.animation_profile.speed(),
        );
        let resize = motion && self.settings.smooth_dock_resize && !state.visibility.hidden;
        // Unchanged snapshots and settings reuse the same per-display model.
        if state.generation != Some(self.dock_model_generation) || state.filter != filter {
            let desired = self.desired(&mut state.order, filter, false, Some(slot as u8 + 2));
            state.icon_check = None;
            let initial = state.generation.is_none() || state.filter != filter;
            let old_keys: Vec<_> = state.items.iter().map(|item| item.key.clone()).collect();
            let mut old: std::collections::HashMap<_, _> = std::mem::take(&mut state.items)
                .into_iter()
                .map(|item| (item.key.clone(), item))
                .collect();
            state.items = desired
                .into_iter()
                .map(|d| {
                    let mut item = old.remove(&d.key).unwrap_or_else(|| {
                        let mut item = AnimItem::new(&d.key);
                        if initial || !resize || !self.settings.animate_icon_entrance {
                            item.presence = Spring::at(1.0);
                        }
                        item
                    });
                    item.apply(d);
                    item.cache_appearance(&self.settings);
                    item.alive = true;
                    item
                })
                .collect();
            if resize && !initial && self.settings.animate_icon_exit {
                for (index, key) in old_keys.iter().enumerate() {
                    if let Some(mut item) = old.remove(key) {
                        item.alive = false;
                        item.running = false;
                        item.windows.clear();
                        let at = index.min(state.items.len());
                        state.items.insert(at, item);
                    }
                }
            }
            state.generation = Some(self.dock_model_generation);
            state.filter = filter;
        }
        let glass = profile.glass.unwrap_or(self.settings.effective_glass());
        let icon = profile.icon_size.unwrap_or(self.settings.icon_size).clamp(
            *crate::settings::ICON_SIZE.start(),
            *crate::settings::ICON_SIZE.end(),
        );
        let step = icon + self.settings.icon_spacing.max(4.0);
        let depth = self.settings.dock_size.max(icon + 14.0);
        let axis = if vertical {
            screen.height()
        } else {
            screen.width()
        };
        let show_settings = self.dock_settings_visible();
        let fixed = 1.0
            + f32::from(u8::from(show_settings))
            + f32::from(u8::from(self.settings.dedicated_tray));
        let clock_width = if !self.settings.top_bar_enabled && self.settings.show_clock && !vertical
        {
            76.0
        } else if !self.settings.top_bar_enabled && self.settings.show_clock {
            step
        } else {
            0.0
        };
        let capacity = (((axis - 24.0 - fixed * step - clock_width) / step)
            .floor()
            .max(0.0)) as usize;
        let capacity = capacity.min(60);
        state.offset = state.offset.min(state.items.len().saturating_sub(capacity));
        let range = state.offset..(state.offset + capacity).min(state.items.len());
        let mut resizing = false;
        for (index, item) in state.items.iter_mut().enumerate() {
            let target = if item.alive { 1.0 } else { 0.0 };
            if resize && range.contains(&index) {
                resizing |= item.presence.step(target, dt, 360.0);
            } else {
                item.presence = Spring::at(target);
                if !range.contains(&index) || !motion {
                    item.zoom = 1.0;
                    item.lift = 0.0;
                    item.hot = 0.0;
                }
            }
        }
        state
            .items
            .retain(|item| item.alive || item.presence.v > 0.0);
        state.offset = state.offset.min(state.items.len().saturating_sub(capacity));
        let count = capacity.min(state.items.len().saturating_sub(state.offset));
        let app_span: f32 = state
            .items
            .iter()
            .skip(state.offset)
            .take(count)
            .map(|item| item.presence.v.clamp(0.0, 1.0))
            .sum();
        let length = (fixed * step + app_span * step + clock_width + 16.0).min(axis - 12.0);
        if resizing {
            ctx.request_repaint_after(interval);
        }
        let (x, y) = edge.anchor(profile.alignment);
        let mut layout = crate::geometry::dock_rect_margin(
            screen,
            if vertical {
                vec2(depth, length)
            } else {
                vec2(length, depth)
            },
            x,
            y,
            edge,
            profile.margin.unwrap_or(self.settings.dock_margin),
        );
        let initial_place = physical_rect(layout, work, scale);

        let cursor = self.cursor_cache.map(|(x, y)| {
            pos2(
                (x - work.left) as f32 / scale,
                (y - work.top) as f32 / scale,
            )
        });
        let fg = foreground;
        let overlap = fg.is_some_and(|(r, _)| {
            r.left < initial_place.right
                && r.right > initial_place.left
                && r.top < initial_place.bottom
                && r.bottom > initial_place.top
        });
        let fullscreen = fg.is_some_and(|(r, zoomed)| {
            (!zoomed || self.foreground_borderless)
                && crate::dock_features::covers_display(
                    [r.left, r.top, r.right, r.bottom],
                    [mon.full.left, mon.full.top, mon.full.right, mon.full.bottom],
                )
        });
        let name = mon.identity();
        let local_panel = self
            .secondary_panel
            .as_ref()
            .is_some_and(|p| p.device == name);
        let on_display = self.cursor_cache.is_some_and(|(x, y)| {
            x >= mon.full.left && x < mon.full.right && y >= mon.full.top && y < mon.full.bottom
        });
        let cursor_elsewhere = self.settings.cursor_display_only && !on_display;
        let was_hidden = state.visibility.hidden;
        state.visibility.update(
            VisibilityInput {
                overlap: self.settings.intelligent_hide && overlap,
                fullscreen: ((self.settings.fullscreen_hide
                    || self.settings.gaming_optimization
                    || self.settings.focus_profile == 2)
                    && fullscreen)
                    || cursor_elsewhere,
                at_edge: cursor.is_some_and(|p| {
                    crate::dock_features::reveal_edge(
                        screen,
                        layout,
                        edge,
                        p,
                        self.settings.reveal_sensitivity,
                    )
                }),
                inside: cursor.is_some_and(|p| layout.expand(8.0).contains(p)),
                hold_open: local_panel || state.preview.is_open(),
                reveal_delay: Duration::from_millis(self.settings.reveal_delay_ms.into()),
                hide_delay: Duration::from_millis(self.settings.hide_delay_ms.into()),
            },
            Instant::now(),
        );
        if was_hidden != state.visibility.hidden {
            state.reveal_at = (!state.visibility.hidden).then_some(Instant::now());
            state.icon_check = None;
        }
        if !state.visibility.hidden && self.settings.animate_reveal && motion && !local_panel {
            if let Some(start) = state.reveal_at {
                let t = (start.elapsed().as_secs_f32() / 0.30).clamp(0.0, 1.0);
                if t < 1.0 {
                    let d = (1.0 - crate::dock_features::ease_arrival(t)) * 12.0;
                    let offset = match edge {
                        DockEdge::Bottom => vec2(0.0, d),
                        DockEdge::Top => vec2(0.0, -d),
                        DockEdge::Left => vec2(-d, 0.0),
                        DockEdge::Right => vec2(d, 0.0),
                    };
                    layout = layout.translate(vec2(
                        offset.x.clamp(
                            screen.left() - layout.left(),
                            screen.right() - layout.right(),
                        ),
                        offset.y.clamp(
                            screen.top() - layout.top(),
                            screen.bottom() - layout.bottom(),
                        ),
                    ));
                    ctx.request_repaint_after(self.animation_interval());
                } else {
                    state.reveal_at = None;
                }
            }
        } else if !motion || state.visibility.hidden {
            state.reveal_at = None;
        }
        let place = physical_rect(layout, work, scale);
        if state.visibility.hidden {
            state.items.retain(|item| item.alive);
            for item in &mut state.items {
                item.presence = Spring::at(1.0);
                item.zoom = 1.0;
                item.lift = 0.0;
                item.hot = 0.0;
                item.focus = 0.0;
                item.run_mark = 0.0;
            }
            state.motion_at = None;
            state.acrylic.hide();
            state.preview.dismiss();
        }
        let items = &mut state.items;

        // Only visible app artwork is requested; the existing worker/cache is
        // shared with the primary dock rather than spawned for each monitor.
        if !state.visibility.hidden
            && (state.icon_offset != Some((state.offset, count))
                || state
                    .icon_check
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(5)))
        {
            state.icon_offset = Some((state.offset, count));
            state.icon_check = Some(Instant::now());
            for item in items.iter().skip(state.offset).take(count) {
                if item.kind != ItemKind::TaskView {
                    self.request_icon(item.path.clone());
                    if let Some(path) = self.settings.custom_icon(&item.path).map(|p| p.to_owned())
                    {
                        self.request_icon(path);
                    }
                }
            }
        }
        let title = format!("DesktopUI display {}", name);
        let id = ViewportId::from_hash_of(("desktopui-monitor", &name));
        let mut intents = Vec::new();
        let mut targets = Vec::new();
        let mut scroll = 0.0;
        let mut scroll_item = None;
        let light = self.light;
        let visible = !state.visibility.hidden;
        let current_offset = state.offset;
        let previous_foreground = if state.hwnd.0.is_null() {
            appearance::foreground_window()
        } else {
            None
        };
        ctx.show_viewport_immediate(
            id,
            viewport_builder(&title, place, scale).with_visible(visible),
            |child, class| {
                if class == ViewportClass::Embedded || !visible {
                    return;
                }
                if child.input(|i| i.viewport().close_requested()) {
                    // Closing a secondary window must not exit or disable the root.
                    child.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                CentralPanel::default()
                    .frame(Frame::none())
                    .show(child, |ui| {
                        let r = child.screen_rect();
                        let painter = ui.painter();
                        let fill = self.glass_fill(
                            profile.opacity.unwrap_or(self.settings.opacity),
                            glass,
                            state.acrylic.active(),
                            overlap,
                        );
                        let fg = if light {
                            Color32::from_gray(30)
                        } else {
                            Color32::WHITE
                        };
                        let radius = crate::geometry::dock_corner_radius(
                            r,
                            self.settings.effective_roundness(),
                        );
                        let studio = self.settings.dock_style == DockStyle::Modern;
                        if studio {
                            controls::paint_studio_dock(painter, r, radius, fill, light);
                        } else {
                            painter.rect_filled(r, radius, fill);
                        }
                        if glass {
                            controls::glass_surface(
                                painter,
                                r,
                                radius,
                                light,
                                self.settings.glass_highlights,
                                self.settings.glass_depth,
                                vertical,
                            );
                            if self.settings.directional_glass
                                && motion
                                && !self.dock_lightweight_effects()
                            {
                                if let Some(pointer) = child.input(|i| i.pointer.hover_pos()) {
                                    controls::glass_pointer_light(
                                        painter, r, radius, vertical, pointer,
                                    );
                                }
                            }
                        }
                        if !studio {
                            painter.rect_stroke(
                                r.shrink(0.5),
                                radius,
                                Stroke::new(1.0_f32, fg.gamma_multiply(0.2)),
                            );
                        }
                        let slot_rect = |n: f32, fraction: f32| {
                            let t = 8.0 + step * (n + fraction * 0.5);
                            Rect::from_center_size(
                                if vertical {
                                    pos2(r.center().x, r.top() + t)
                                } else {
                                    pos2(r.left() + t, r.center().y)
                                },
                                Vec2::splat(icon * fraction),
                            )
                        };
                        let launch = slot_rect(0.0, 1.0);
                        let response = hit_button(
                            ui,
                            launch,
                            Id::new(("secondary-start", &name)),
                            "Launcher",
                            fg,
                        );
                        if studio {
                            controls::studio_launcher(painter, launch, light, response.hovered());
                        } else {
                            if let Some(logo) = &self.start_logo {
                                painter.image(
                                    logo.id(),
                                    launch.shrink(icon * 0.18),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                painter.text(
                                    launch.center(),
                                    Align2::CENTER_CENTER,
                                    "⌕",
                                    FontId::proportional(icon * 0.6),
                                    fg,
                                );
                            }
                        }
                        if response.clicked() {
                            intents.push(DockIntent::Panel(Page::Launcher));
                        }

                        let mut hit_items = Vec::new();
                        let hover = child.input(|i| i.pointer.hover_pos());
                        let mut slot_axis = 1.0_f32;
                        let mut previous = None;
                        for (index, item) in items
                            .iter_mut()
                            .enumerate()
                            .skip(current_offset)
                            .take(count)
                        {
                            use crate::dock_features::approach;
                            let different_group = previous.is_some_and(|(kind, pinned)| {
                                kind != item.kind || pinned != item.pinned
                            });
                            previous = Some((item.kind, item.pinned));
                            let presence = item.presence.v.clamp(0.0, 1.0);
                            let rect = slot_rect(slot_axis, presence);
                            slot_axis += presence;
                            if rect.width() < 5.0 || !r.contains_rect(rect) {
                                continue;
                            }
                            if self.settings.show_separators
                                && (item.separator_before
                                    || (self.settings.smart_separators && different_group))
                            {
                                let c = if vertical {
                                    pos2(
                                        r.center().x,
                                        rect.top() - self.settings.icon_spacing / 2.0,
                                    )
                                } else {
                                    pos2(
                                        rect.left() - self.settings.icon_spacing / 2.0,
                                        r.center().y,
                                    )
                                };
                                let d = if vertical {
                                    vec2(depth * 0.25, 0.0)
                                } else {
                                    vec2(0.0, depth * 0.25)
                                };
                                painter.line_segment(
                                    [c - d, c + d],
                                    Stroke::new(1.0_f32, fg.gamma_multiply(0.35)),
                                );
                            }
                            if !item.alive {
                                self.paint_icon(
                                    painter,
                                    item,
                                    rect,
                                    presence * (2.0 - presence),
                                    fg,
                                );
                                continue;
                            }
                            let label = if item.windows.len() > 1 {
                                format!("{} · {} windows", item.name, item.windows.len())
                            } else {
                                item.name.clone()
                            };
                            let configured_zoom = item
                                .custom_magnification
                                .unwrap_or(self.settings.magnification);
                            let zoom_target = if motion
                                && configured_zoom > 1.0
                                && hover.is_some_and(|p| r.contains(p))
                            {
                                let p = hover.unwrap_or(rect.center());
                                let distance = if vertical {
                                    (p.y - rect.center().y).abs()
                                } else {
                                    (p.x - rect.center().x).abs()
                                };
                                crate::dock_features::magnification_curve(
                                    distance,
                                    icon * self.settings.magnification_radius,
                                    configured_zoom - 1.0,
                                    self.settings.magnification_curve,
                                )
                                .min((step - 1.0) / icon)
                                .min((depth - 8.0) / icon)
                                .max(1.0)
                            } else {
                                1.0
                            };
                            let zoom_limit =
                                ((step - 1.0) / icon).min((depth - 8.0) / icon).max(1.0);
                            item.zoom = if motion {
                                approach(item.zoom, zoom_target, dt, 32.0, 0.01)
                                    .clamp(1.0, zoom_limit)
                            } else {
                                1.0
                            };
                            let art = Rect::from_center_size(
                                rect.center(),
                                Vec2::splat((rect.width() - 4.0).max(1.0) * item.zoom),
                            );
                            let (lift, pulsing) = if motion {
                                self.bounce_target(item, icon)
                            } else {
                                (0.0, false)
                            };
                            item.lift = if motion {
                                approach(item.lift, lift, dt, 30.0, 0.06)
                            } else {
                                0.0
                            };
                            let bounce = item.lift;
                            let art = art.translate(match edge {
                                DockEdge::Bottom => vec2(0.0, bounce),
                                DockEdge::Top => vec2(0.0, -bounce),
                                DockEdge::Left => vec2(-bounce, 0.0),
                                DockEdge::Right => vec2(bounce, 0.0),
                            });
                            // The secondary native region is the bounded dock
                            // surface. Keep the clickable art wholly inside it.
                            let fit = |leading: f32, trailing: f32| {
                                if leading <= trailing {
                                    0.0_f32.clamp(leading, trailing)
                                } else {
                                    0.0
                                }
                            };
                            let offset = vec2(
                                fit(r.left() - art.left(), r.right() - art.right()),
                                fit(r.top() - art.top(), r.bottom() - art.bottom()),
                            );
                            let art = art.translate(offset);
                            let hit = rect.union(art).intersect(r);
                            let response = hit_button(
                                ui,
                                hit,
                                Id::new(("secondary-app", &name, &item.key)),
                                &label,
                                fg,
                            );
                            let active = self.settings.focus_indicator
                                && item.running
                                && item
                                    .windows
                                    .iter()
                                    .any(|w| w.hwnd == self.snapshot.foreground);
                            let focus_target = if active { 1.0 } else { 0.0 };
                            let hot_target = if response.hovered() && studio {
                                1.0
                            } else {
                                0.0
                            };
                            item.focus = if motion && self.settings.smooth_app_focus {
                                approach(item.focus, focus_target, dt, 24.0, 0.015)
                            } else {
                                focus_target
                            };
                            item.hot = if motion {
                                approach(item.hot, hot_target, dt, 30.0, 0.015)
                            } else {
                                hot_target
                            };
                            let alpha = presence * (2.0 - presence);
                            if studio {
                                controls::studio_app_highlight(
                                    painter, art, r, fg, item.hot, item.focus, alpha,
                                );
                            }
                            self.paint_icon(painter, item, art, alpha, fg);
                            let marker_target = if item.running
                                && self.settings.indicator_style
                                    != crate::settings::IndicatorStyle::None
                            {
                                1.0
                            } else {
                                0.0
                            };
                            item.run_mark = if motion && self.settings.indicator_motion {
                                approach(item.run_mark, marker_target, dt, 28.0, 0.015)
                            } else {
                                marker_target
                            };
                            if pulsing
                                || item.zoom != zoom_target
                                || item.lift != lift
                                || item.focus != focus_target
                                || item.hot != hot_target
                                || item.run_mark != marker_target
                            {
                                child.request_repaint_after(interval);
                            }
                            let indicator_presence = item.run_mark;
                            if indicator_presence > 0.0
                                && self.settings.indicator_style
                                    != crate::settings::IndicatorStyle::None
                            {
                                let c = match edge {
                                    DockEdge::Bottom => pos2(rect.center().x, r.bottom() - 3.5),
                                    DockEdge::Top => pos2(rect.center().x, r.top() + 3.5),
                                    DockEdge::Left => pos2(r.left() + 3.5, rect.center().y),
                                    DockEdge::Right => pos2(r.right() - 3.5, rect.center().y),
                                };
                                let color = self.indicator_color(controls::dock_mark(light));
                                let active = self.settings.focus_indicator
                                    && item
                                        .windows
                                        .iter()
                                        .any(|w| w.hwnd == self.snapshot.foreground);
                                let indicator = color.gamma_multiply(
                                    alpha * indicator_presence * if active { 1.0 } else { 0.65 },
                                );
                                match self.settings.indicator_style {
                                    crate::settings::IndicatorStyle::Automatic if studio => {
                                        controls::studio_running_marker(
                                            painter,
                                            c,
                                            vertical,
                                            item.focus,
                                            self.indicator_color(fg),
                                            indicator_presence * alpha,
                                        );
                                    }
                                    crate::settings::IndicatorStyle::Bars => {
                                        painter.rect_filled(
                                            Rect::from_center_size(
                                                c,
                                                if vertical {
                                                    vec2(3.0, 13.0)
                                                } else {
                                                    vec2(13.0, 3.0)
                                                },
                                            ),
                                            1.5,
                                            indicator,
                                        );
                                    }
                                    crate::settings::IndicatorStyle::Glow => {
                                        painter.circle_filled(
                                            c,
                                            4.0,
                                            indicator.gamma_multiply(0.3),
                                        );
                                        painter.circle_filled(c, 2.0, indicator);
                                    }
                                    _ => {
                                        painter.circle_filled(
                                            c,
                                            if active { 2.7 } else { 2.0 },
                                            indicator,
                                        );
                                    }
                                }
                            }
                            if let Some(label) =
                                crate::dock_features::window_group_label(item.windows.len())
                                    .filter(|_| self.settings.dock_window_counts)
                            {
                                let badge = Rect::from_min_size(
                                    rect.min,
                                    vec2(15.0 + label.len().saturating_sub(1) as f32 * 4.0, 15.0),
                                );
                                painter.rect_filled(badge, 7.5, Color32::from_gray(72));
                                painter.text(
                                    badge.center(),
                                    Align2::CENTER_CENTER,
                                    label,
                                    FontId::proportional(10.0),
                                    Color32::WHITE,
                                );
                            }
                            if self.settings.show_notification_badges && !self.quiet_now() {
                                if let Some(b) = self
                                    .frame_badges
                                    .get(&item.key)
                                    .filter(|b| b.count > 0 || b.attention)
                                {
                                    let c = rect.right_top() + vec2(-5.0, 5.0);
                                    let scale = if self.settings.badge_motion && motion {
                                        b.pulse.map_or(1.0, |at| {
                                            let t =
                                                (at.elapsed().as_secs_f32() / 0.20).clamp(0.0, 1.0);
                                            if t < 1.0 {
                                                child.request_repaint_after(
                                                    self.animation_interval(),
                                                );
                                            }
                                            0.85 + 0.15 * crate::dock_features::ease_arrival(t)
                                        })
                                    } else {
                                        1.0
                                    };
                                    painter.circle_filled(
                                        c,
                                        8.0 * scale,
                                        Color32::from_rgb(198, 57, 65),
                                    );
                                    painter.text(
                                        c,
                                        Align2::CENTER_CENTER,
                                        if b.count > 99 {
                                            "99+".into()
                                        } else if b.count > 0 {
                                            b.count.to_string()
                                        } else {
                                            "!".into()
                                        },
                                        FontId::proportional(9.0),
                                        Color32::WHITE,
                                    );
                                }
                            }
                            if response.double_clicked() && self.settings.double_click_minimize {
                                intents.extend(
                                    item.windows.iter().map(|w| DockIntent::Minimize(w.hwnd)),
                                );
                            } else if response.clicked()
                                && !(self.settings.shift_click_launch
                                    && child.input(|i| i.modifiers.shift))
                            {
                                intents.push(DockIntent::Click(index));
                            }
                            if (response.middle_clicked() && self.settings.middle_click_launch)
                                || (response.clicked()
                                    && self.settings.shift_click_launch
                                    && child.input(|i| i.modifiers.shift))
                            {
                                intents.push(DockIntent::Launch(index));
                            }
                            if response.secondary_clicked() {
                                // Native menu can extend beyond the compact dock viewport.
                                intents.push(DockIntent::Context(index));
                            }
                            hit_items.push((index, hit));
                            if !item.windows.is_empty() {
                                targets.push((index, physical_rect(hit, place, scale)));
                            }
                        }
                        if studio
                            && self.settings.show_separators
                            && app_span > 0.0
                            && (show_settings || self.settings.dedicated_tray)
                        {
                            let axis = (if vertical { r.top() } else { r.left() })
                                + 8.0
                                + step * (1.0 + app_span);
                            controls::studio_group_divider(painter, r, axis, vertical, fg);
                        }
                        if show_settings {
                            let settings = slot_rect(1.0 + app_span, 1.0);
                            let response = hit_button(
                                ui,
                                settings,
                                Id::new(("secondary-settings", &name)),
                                "DesktopUI Settings",
                                fg,
                            );
                            controls::settings_app_icon(
                                painter,
                                settings.shrink(2.0),
                                light,
                                self.settings.icon_shape,
                            );
                            if response.clicked() {
                                intents.push(DockIntent::Settings);
                            }
                        }
                        if self.settings.dedicated_tray {
                            let rect =
                                slot_rect(1.0 + app_span + usize::from(show_settings) as f32, 1.0);
                            if hit_button(
                                ui,
                                rect,
                                Id::new(("secondary-tray", &name)),
                                "System tray",
                                fg,
                            )
                            .clicked()
                            {
                                intents.push(DockIntent::Panel(Page::Tray));
                            }
                            painter.text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                "⌃",
                                FontId::proportional(22.0),
                                fg,
                            );
                        }
                        if !self.settings.top_bar_enabled && self.settings.show_clock {
                            let now = unsafe {
                                windows::Win32::System::SystemInformation::GetLocalTime()
                            };
                            let c = if vertical {
                                pos2(r.center().x, r.bottom() - step / 2.0 - 6.0)
                            } else {
                                pos2(r.right() - clock_width / 2.0 - 6.0, r.center().y)
                            };
                            let hit = Rect::from_center_size(
                                c,
                                if vertical {
                                    vec2(depth - 6.0, step - 4.0)
                                } else {
                                    vec2(clock_width - 4.0, depth - 8.0)
                                },
                            );
                            if hit_button(
                                ui,
                                hit,
                                Id::new(("secondary-clock", &name)),
                                "Control Center",
                                fg,
                            )
                            .clicked()
                            {
                                intents.push(DockIntent::Panel(Page::Quick));
                            }
                            painter.text(
                                c,
                                Align2::CENTER_CENTER,
                                format_clock(now.wHour, now.wMinute, self.settings.clock_24h),
                                FontId::proportional(if vertical { 10.5 } else { 12.0 }),
                                fg,
                            );
                        }
                        scroll = child.input(|i| i.raw_scroll_delta.y);
                        if self.settings.scroll_switch_windows && scroll != 0.0 {
                            if let Some(p) = child.input(|i| i.pointer.hover_pos()) {
                                scroll_item = hit_items
                                    .iter()
                                    .find(|(i, r)| r.contains(p) && !items[*i].windows.is_empty())
                                    .map(|(i, _)| *i);
                            }
                        }
                        let dropped = child.input(|i| i.raw.dropped_files.clone());
                        if !dropped.is_empty() {
                            let pointer = child.input(|i| i.pointer.hover_pos()).or_else(|| {
                                appearance::cursor_position().map(|(x, y)| {
                                    pos2(
                                        (x - place.left) as f32 / scale,
                                        (y - place.top) as f32 / scale,
                                    )
                                })
                            });
                            let on = pointer.and_then(|p| {
                                hit_items
                                    .iter()
                                    .find(|(_, r)| r.contains(p))
                                    .map(|(n, _)| *n)
                            });
                            if !pointer.is_some_and(|p| r.contains(p)) {
                                return;
                            }
                            intents.extend(
                                dropped
                                    .into_iter()
                                    .filter_map(|f| f.path)
                                    .map(|p| DockIntent::Drop(on, p)),
                            );
                        }
                    });
            },
        );
        if !visible {
            return;
        }
        if self.window_motion_enabled() && !state.hwnd.0.is_null() {
            for (index, rect) in &targets {
                Self::cache_motion_anchor(
                    &mut self.motion_anchors,
                    &items[*index],
                    *rect,
                    mon.handle.0 as isize,
                    edge,
                );
            }
        }
        // eframe supplies the viewport; Win32 corrects the initial logical
        // placement in physical virtual-screen space (negative origins and DPI).
        if let Some(hwnd) = appearance::owned_viewport(&title) {
            let radius = crate::geometry::dock_corner_radius(
                local_rect(place, scale),
                self.settings.effective_roundness(),
            );
            let diameter = (radius * scale * 2.0).round() as i32;
            if state.hwnd != hwnd
                || state.last_rect != Some(place)
                || state.last_diameter != Some(diameter)
            {
                state.acrylic.hide();
                if state.hwnd != hwnd {
                    appearance::style_window(hwnd);
                    appearance::enable_transparency(hwnd);
                    if let Some(previous) = previous_foreground {
                        appearance::restore_foreground(hwnd, previous);
                    }
                }
                if appearance::place(
                    hwnd,
                    place.left,
                    place.top,
                    place.right - place.left,
                    place.bottom - place.top,
                ) {
                    let w = place.right - place.left;
                    let h = place.bottom - place.top;
                    appearance::set_hit_regions(
                        hwnd,
                        &[crate::geometry::HitRegion {
                            bounds: (0, 0, w, h),
                            diameter,
                        }],
                    );
                    state.last_rect = Some(place);
                    state.last_diameter = Some(diameter);
                }
                state.hwnd = hwnd;
            } else {
                appearance::place_if_changed(hwnd, place);
            }
            let was_glass = state.acrylic.active();
            if glass
                && self.settings.dock_glass_blur
                && !self.dock_lightweight_effects()
                && !self.settings.low_resource_mode
                && !self.gaming_active
                && !local_panel
                && state.last_rect == Some(place)
            {
                state.acrylic.set_tint(controls::QUICK_TINT);
                state.acrylic.set_opacity(controls::QUICK_BLUR);
                state
                    .acrylic
                    .set_blur_sigma(Some(controls::QUICK_BLUR_SIGMA));
                state.acrylic.show(
                    hwnd,
                    place.left,
                    place.top,
                    place.right - place.left,
                    place.bottom - place.top,
                    diameter,
                    light,
                );
            } else {
                state.acrylic.hide();
            }
            if was_glass != state.acrylic.active() {
                ctx.request_repaint();
            }
        } else {
            state.acrylic.hide();
            state.hwnd = HWND::default();
            state.last_rect = None;
            state.last_diameter = None;
        }

        if let Some(index) = scroll_item {
            Self::cycle_windows(
                &items[index].windows,
                self.snapshot.foreground,
                scroll < 0.0,
            );
            scroll = 0.0;
        }
        if scroll < 0.0 {
            state.offset = state
                .offset
                .saturating_add(1)
                .min(items.len().saturating_sub(capacity));
        }
        if scroll > 0.0 {
            state.offset = state.offset.saturating_sub(1);
        }
        let target_window = |hwnd| {
            items
                .iter()
                .flat_map(|item| item.windows.iter())
                .find(|w| w.hwnd == hwnd)
        };
        for intent in intents {
            match intent {
                DockIntent::Settings => {
                    self.secondary_panel = None;
                    self.open_panel(true);
                }
                DockIntent::Panel(page) => {
                    if self
                        .secondary_panel
                        .as_ref()
                        .is_some_and(|p| p.device == name && p.page == page)
                    {
                        self.secondary_panel = None;
                    } else {
                        self.close_panel();
                        state.preview.dismiss();
                        self.start_secondary_panel(name.clone(), page, place, edge);
                    }
                }
                DockIntent::Click(index) => {
                    let item = &items[index];
                    let click_action = self
                        .settings
                        .app_rule(&item.path)
                        .map_or(0, |r| r.click_action);
                    if matches!(item.kind, ItemKind::App | ItemKind::Recent) && click_action == 2 {
                        self.queue_app_launch(&item.path, &item.args);
                        continue;
                    }
                    if click_action == 1 && !item.windows.is_empty() {
                        Self::cycle_windows(&item.windows, self.snapshot.foreground, true);
                        continue;
                    }
                    if item.kind == ItemKind::Minimized {
                        if let Some(window) = item.windows.first() {
                            shell::activate_window(window);
                        }
                        continue;
                    }
                    let windows: Vec<_> = self
                        .snapshot
                        .windows
                        .iter()
                        .filter(|w| w.matches_app(&item.path))
                        .cloned()
                        .collect();
                    if windows.is_empty() {
                        let registered = self
                            .snapshot
                            .background_apps
                            .iter()
                            .find(|app| app.matches(&item.path))
                            .and_then(|app| app.app_id.as_deref())
                            .filter(|id| id.contains('!'))
                            .map(|id| PathBuf::from(format!("shell:AppsFolder\\{id}")));
                        if let Some(target) = registered {
                            self.queue_app_launch(&target, &item.args);
                        } else {
                            self.launch_secondary_item(item, ctx);
                        }
                    } else {
                        shell::activate_group(&windows, self.snapshot.foreground);
                    }
                }
                DockIntent::Context(index) => {
                    let item = &items[index];
                    if item.kind == ItemKind::TaskView && self.settings.workspace_menu {
                        self.workspace_popup(state.hwnd);
                        continue;
                    }
                    let mut choices = vec![("Open".to_owned(), DockIntent::Launch(index))];
                    if matches!(
                        item.kind,
                        ItemKind::App | ItemKind::Recent | ItemKind::Folder
                    ) {
                        choices.push((
                            (if item.pinned { "Unpin" } else { "Pin to dock" }).into(),
                            if item.pinned {
                                DockIntent::Unpin(index)
                            } else {
                                DockIntent::Pin(index)
                            },
                        ));
                    }
                    if self.settings.recent_jump_lists
                        && matches!(item.kind, ItemKind::App | ItemKind::Recent)
                    {
                        choices.push(("Recent documents…".into(), DockIntent::Recent(index)));
                    }
                    if self.settings.desktop_reveal_action {
                        choices.push(("Show desktop".into(), DockIntent::ShowDesktop));
                    }
                    for window in item.windows.iter().take(16) {
                        let title: String = window.title.chars().take(70).collect();
                        choices.push((
                            format!("Switch to {title}"),
                            DockIntent::Activate(window.hwnd),
                        ));
                        choices.push((
                            format!("Minimize {title}"),
                            DockIntent::Minimize(window.hwnd),
                        ));
                        choices.push((format!("Close {title}"), DockIntent::Close(window.hwnd)));
                    }
                    for (label, action) in self.window_action_choices(
                        &item.path,
                        &item.windows,
                        ctx.input(|i| i.modifiers.alt),
                    ) {
                        choices.push((label.into(), DockIntent::WindowAction(index, action)));
                    }
                    if !state.hwnd.0.is_null() {
                        match menu::popup(state.hwnd, &choices) {
                            Some(DockIntent::Launch(_)) => self.launch_secondary_item(item, ctx),
                            Some(DockIntent::WindowAction(_, WindowAction::ChooseWindow))
                                if self.settings.live_previews
                                    && !self.app_no_previews
                                    && !self.app_quiet
                                    && !self.settings.low_resource_mode
                                    && !self.settings.performance_profile.constrained()
                                    && !self.gaming_active
                                    && !self.environment.remote
                                    && !self.presentation
                                    && !self.quick_open
                                    && self.secondary_panel.is_none()
                                    && !item.windows.is_empty() =>
                            {
                                state.preview.request(&item.key);
                            }
                            Some(DockIntent::WindowAction(_, action)) => {
                                self.application_window_action(action, &item.path, &item.windows)
                            }
                            Some(DockIntent::Recent(_)) => self.open_app_recent(
                                item.name.clone(),
                                item.path.clone(),
                                item.windows.first().cloned(),
                            ),
                            Some(DockIntent::ShowDesktop) => {
                                self.control(Control::Shortcut(&[0x5b, 0x44]), ctx)
                            }
                            Some(DockIntent::Pin(_)) => {
                                self.pin(item.name.clone(), item.path.clone(), item.args.clone())
                            }
                            Some(DockIntent::Unpin(_)) => {
                                self.control(Control::UnpinApp(item.path.clone()), ctx)
                            }
                            Some(DockIntent::Activate(hwnd)) => {
                                if let Some(window) = target_window(hwnd) {
                                    shell::activate_window(window);
                                }
                            }
                            Some(DockIntent::Minimize(hwnd)) => {
                                if let Some(window) = target_window(hwnd) {
                                    shell::minimize_window(window);
                                }
                            }
                            Some(DockIntent::Close(hwnd)) => {
                                if let Some(window) = target_window(hwnd) {
                                    shell::close_window(window);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                DockIntent::Recent(index) => {
                    let item = &items[index];
                    self.open_app_recent(
                        item.name.clone(),
                        item.path.clone(),
                        item.windows.first().cloned(),
                    );
                }
                DockIntent::ShowDesktop => self.control(Control::Shortcut(&[0x5b, 0x44]), ctx),
                DockIntent::Launch(index) => {
                    let item = &items[index];
                    if matches!(item.kind, ItemKind::App | ItemKind::Recent) {
                        self.queue_app_launch(&item.path, &item.args);
                    } else {
                        self.launch_secondary_item(item, ctx);
                    }
                }
                DockIntent::WindowAction(index, action) => self.application_window_action(
                    action,
                    &items[index].path,
                    &items[index].windows,
                ),
                DockIntent::Pin(index) => {
                    let item = &items[index];
                    self.pin(item.name.clone(), item.path.clone(), item.args.clone());
                }
                DockIntent::Unpin(index) => {
                    self.control(Control::UnpinApp(items[index].path.clone()), ctx)
                }
                DockIntent::Activate(hwnd) => {
                    if let Some(window) = target_window(hwnd) {
                        shell::activate_window(window);
                    }
                }
                DockIntent::Minimize(hwnd) => {
                    if let Some(window) = target_window(hwnd) {
                        shell::minimize_window(window);
                    }
                }
                DockIntent::Close(hwnd) => {
                    if let Some(window) = target_window(hwnd) {
                        shell::close_window(window);
                    }
                }
                DockIntent::Drop(Some(index), path) => {
                    let item = &items[index];
                    self.open_dropped_file(&item.path, &item.args, item.kind, path);
                }
                DockIntent::Drop(None, path) => self.pin_dropped(path),
            }
        }
        if !state.hwnd.0.is_null()
            && self.settings.live_previews
            && !self.app_no_previews
            && !self.app_quiet
            && !self.activity.user_idle
            && !self.settings.performance_profile.constrained()
            && !self.settings.low_resource_mode
            && !self.gaming_active
            && self.secondary_panel.is_none()
            && !self.quick_open
        {
            let overview_key = state.preview.overview_key().map(str::to_owned);
            let overview_windows: Vec<_> = overview_key
                .as_ref()
                .and_then(|key| items.iter().find(|item| item.alive && &item.key == key))
                .map(|item| {
                    self.snapshot
                        .windows
                        .iter()
                        .filter(|w| w.current_desktop && w.matches_app(&item.path))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let native_targets: Vec<_> = targets
                .iter()
                .map(|(index, icon)| {
                    let anchor = if vertical {
                        RECT {
                            left: place.left,
                            right: place.right,
                            ..*icon
                        }
                    } else {
                        RECT {
                            top: place.top,
                            bottom: place.bottom,
                            ..*icon
                        }
                    };
                    preview::Target {
                        key: &items[*index].key,
                        name: &items[*index].name,
                        artwork: self.preview_art.get(
                            items[*index]
                                .custom_artwork_key
                                .as_ref()
                                .unwrap_or(&items[*index].artwork_key),
                        ),
                        windows: if overview_key.as_deref() == Some(items[*index].key.as_str())
                            && !overview_windows.is_empty()
                        {
                            &overview_windows
                        } else {
                            &items[*index].windows
                        },
                        icon: *icon,
                        anchor,
                        edge,
                    }
                })
                .collect();
            if state.preview.update(
                state.hwnd,
                &native_targets,
                mon.work,
                scale,
                preview::Style {
                    light,
                    blur: self.settings.effective_glass()
                        && self.settings.dock_glass_blur
                        && !self.safe_mode,
                    animate: self.animation_enabled(),
                },
                self.settings.preview_delay_ms,
            ) {
                let pace = self.animation_interval();
                ctx.request_repaint_after(if state.preview.fading() {
                    pace
                } else {
                    Duration::from_millis(40).max(pace)
                });
            }
        } else {
            state.preview.dismiss();
        }
    }

    fn launch_secondary_item(&mut self, item: &AnimItem, ctx: &Context) {
        match item.kind {
            ItemKind::TaskView => self.control(
                Control::Shortcut(if self.settings.task_view_action == 1 {
                    &[0x5b, 0x44]
                } else {
                    &[0x5b, 0x09]
                }),
                ctx,
            ),
            ItemKind::Folder if self.settings.folder_stacks || self.settings.downloads_stack => {
                self.open_stack(item.path.clone())
            }
            _ => self.control(
                Control::Launch {
                    target: item.path.clone(),
                    args: item.args.clone(),
                },
                ctx,
            ),
        }
    }

    fn start_secondary_panel(&mut self, device: String, page: Page, anchor: RECT, edge: DockEdge) {
        let mut input = PanelInput::default();
        if page == Page::Launcher {
            if self.settings.show_frequent_apps {
                input.frequent = self
                    .frequent_apps
                    .iter()
                    .map(|(k, (n, _))| (k.clone(), *n))
                    .collect();
            }
            input.autofocus = true;
            input.search_kind =
                controls::SearchKind::from_preference(self.settings.launcher_default_filter);
            self.file_search_id = self.file_search_id.wrapping_add(1);
            self.file_search = FileSearchResult::default();
            self.refresh_launcher();
            if self.settings.recent_documents {
                let _ = self.extras_tx.send(platform::dock_extras::Command::Recent);
            }
        } else {
            self.refresh_controls();
        }
        self.secondary_panel = Some(SecondaryPanel {
            device,
            topbar: false,
            hub: false,
            closing: false,
            reveal: HubReveal::at(0.0, Instant::now()),
            reveal_sample: None,
            hub_placement: None,
            hub_glass_attempt: None,
            hub_glass_regions: None,
            reveal_region: None,
            acrylic: Default::default(),
            page,
            input,
            anchor,
            edge,
            focus: true,
            opened: Instant::now(),
            topbar_foreground: None,
            region: None,
            offset: Vec2::ZERO,
        });
    }

    fn draw_secondary_panel(&mut self, ctx: &Context) {
        let Some(mut panel) = self.secondary_panel.take() else {
            return;
        };
        let Some(mon) = self
            .monitors
            .iter()
            .find(|m| m.identity() == panel.device)
            .copied()
        else {
            return;
        };
        let scale = mon.scale();
        if !panel.topbar {
            if let Some(current) = self
                .secondary_docks
                .get(&panel.device)
                .and_then(|state| state.last_rect)
            {
                panel.anchor = current;
            }
            if let Some(slot) = selected_monitors(
                &self.monitors,
                self.settings.monitor,
                self.settings.dock_display_count,
            )
            .iter()
            .position(|m| m.identity() == panel.device)
            {
                panel.edge = self.settings.extra_placement(&panel.device, slot).edge;
            }
        } else {
            // draw_top_bars already validated the active panel before take().
            // Checking visibility again with the panel missing can drop it
            // while its own native popup is acquiring focus.
            if !self.settings.top_bar_enabled || self.safe_mode {
                return;
            }
            // Re-anchor on display geometry changes (including DPI).
            let top = top_bar::bar_bounds(mon);
            let anchor_width = if panel.hub && panel.closing {
                self.current_notch_width(ctx, mon)
            } else {
                (panel.anchor.right - panel.anchor.left).max(1)
            };
            let width = anchor_width.min((top.right - top.left).max(1));
            let right = if panel.hub {
                top.left + (top.right - top.left) / 2 - width / 2 + width
            } else {
                panel.anchor.right.clamp(top.left + 1, top.right)
            };
            panel.anchor = RECT {
                left: (right - width).max(top.left),
                right,
                top: top.top,
                bottom: if panel.hub {
                    (top.top + (self.settings.notch_layout().height * scale).round() as i32)
                        .min(mon.full.bottom)
                } else {
                    top.bottom
                },
            };
        }
        let work = if panel.topbar { mon.full } else { mon.work };
        let screen = local_rect(work, scale);
        let anchor = Rect::from_min_max(
            pos2(
                (panel.anchor.left - work.left) as f32 / scale,
                (panel.anchor.top - work.top) as f32 / scale,
            ),
            pos2(
                (panel.anchor.right - work.left) as f32 / scale,
                (panel.anchor.bottom - work.top) as f32 / scale,
            ),
        );
        let show_media = self.show_popup_media()
            || self
                .monitors
                .get(self.settings.monitor)
                .is_none_or(|main| main.identity() != panel.device);
        let (w, h) = match panel.page {
            Page::Launcher => (controls::LAUNCHER_WIDTH, controls::LAUNCHER_HEIGHT),
            Page::Quick | Page::Wifi | Page::Bluetooth if panel.hub => {
                let height = controls::hub_panel_height(
                    controls::HUB_WIDTH.min((screen.width() - 16.0).max(1.0)),
                    &self.settings,
                );
                (
                    controls::HUB_WIDTH,
                    if panel.page == Page::Quick {
                        height
                    } else {
                        height.max(controls::DETAIL_HEIGHT)
                    },
                )
            }
            Page::Quick => (
                controls::QUICK_WIDTH,
                controls::quick_panel_height(controls::QUICK_WIDTH, &self.settings, show_media),
            ),
            Page::Notifications => (
                controls::WIDTH,
                controls::notification_height(
                    self.frame_badges.len(),
                    controls::notification_group_count(&self.badge_history),
                    self.settings.update_notifications
                        && !self.safe_mode
                        && controls::update_notification_visible(Some(&self.update)),
                    controls::has_conflict_warning(),
                    self.settings.do_not_disturb,
                ),
            ),
            _ => (controls::WIDTH, controls::DETAIL_HEIGHT),
        };
        let docked = if panel.hub {
            // Keep one fixed-size viewport; reveal its region from the center.
            // Do not resize/recreate the GL surface on each spring tick.
            let width = w.min((screen.width() - 16.0).max(1.0));
            let x = screen.center().x - width * 0.5;
            // The expanded surface starts at the same top edge as the notch,
            // rather than looking like a detached popup below a status label.
            let y = anchor.top().min(screen.bottom() - 1.0);
            Rect::from_min_max(
                pos2(x, y),
                pos2(x + width, (y + h).min(screen.bottom() - 4.0).max(y + 1.0)),
            )
        } else if panel.edge.vertical() {
            crate::geometry::side_popup(screen, anchor, panel.edge == DockEdge::Left, w, h)
        } else {
            crate::geometry::dock_popup(screen, anchor, None, w, h)
        };
        let layout = if panel.hub {
            docked
        } else {
            crate::geometry::moved_popup(screen, anchor, docked, panel.offset)
        };
        let place = physical_rect(layout, work, scale);
        let title = if panel.topbar {
            format!("DesktopUI TopBar panel {}", panel.device)
        } else {
            format!("DesktopUI panel {}", panel.device)
        };
        // Use native foreground information for the TopBar popup. In
        // particular, a brand new inactive viewport may report focused=false
        // even before Windows has displayed it.
        if panel.topbar
            && !panel.focus
            && !panel.closing
            && panel.opened.elapsed() > Duration::from_millis(350)
        {
            let foreground = appearance::foreground_window();
            let hwnd = appearance::owned_viewport(&title);
            let own = hwnd.map(|h| h.0 as isize);
            if own.is_some() && foreground == own {
                panel.topbar_foreground = foreground;
            } else if foreground != panel.topbar_foreground {
                if panel.hub {
                    panel.closing = true;
                } else {
                    return;
                }
            }
        }
        let mut reveal_progress = 1.0;
        let hub_lightweight = panel.hub && self.activity_lightweight();
        let song_swap = if panel.hub && panel.page == Page::Quick && self.settings.widget_media {
            self.hub_song_transition(ctx, Instant::now())
        } else {
            None
        };
        if song_swap.is_some() {
            ctx.request_repaint_after(self.activity_animation_interval(mon));
        }
        if panel.hub {
            let now = Instant::now();
            let target = if panel.closing { 0.0 } else { 1.0 };
            let animate = self.activity_animation_enabled();
            if !panel.focus || !animate {
                panel.reveal.retarget(
                    target,
                    now,
                    animate,
                    self.settings.notch_motion_speed(),
                    self.settings.notch_motion,
                );
            }
            let moving = panel.reveal.moving(now);
            let interval = self.activity_animation_interval(mon);
            reveal_progress = panel.reveal.value(now);
            if moving {
                if let Some((at, previous)) = panel
                    .reveal_sample
                    .filter(|(at, _)| now.saturating_duration_since(*at) < interval)
                {
                    reveal_progress = previous;
                    panel.reveal_sample = Some((at, previous));
                } else {
                    panel.reveal_sample = Some((now, reveal_progress));
                }
                ctx.request_repaint_after(interval);
            } else {
                panel.reveal_sample = Some((now, reveal_progress));
            }
            if panel.closing && panel.focus {
                ctx.request_repaint();
                return;
            }
            if panel.hub_handoff(now) {
                if self.notch_surface_ready(ctx, mon) || panel.reveal.handoff_expired(now) {
                    ctx.request_repaint();
                    return;
                }
                // Keep the compact final frame rather than creating a dark
                // gap while the idle viewport becomes visible.
                ctx.request_repaint_after(Duration::from_millis(25));
            }
        }
        let mut close = false;
        let mut commands = Vec::new();
        let mut frame_ready = false;
        let focus = panel.focus;
        if !panel.topbar {
            panel.focus = false;
        }
        let mut builder = viewport_builder(&title, place, scale)
            .with_transparent(!panel.topbar || panel.hub)
            .with_active(!panel.topbar);
        if panel.topbar {
            // Keep the viewport hidden until it has a complete, correctly
            // sized frame. Only this popup is allowed to receive focus.
            builder =
                builder.with_visible(panel.hub && !panel.focus && panel.reveal_region.is_some());
        }
        let panel_viewport =
            ViewportId::from_hash_of(("desktopui-secondary-panel", &panel.device, panel.topbar));
        ctx.show_viewport_immediate(panel_viewport, builder, |child, class| {
            if class == ViewportClass::Embedded || child.input(|i| i.viewport().close_requested()) {
                close = true;
                return;
            }
            if child.input(|i| i.key_pressed(Key::Escape) && !panel.input.power_menu_open) {
                if panel.hub && matches!(panel.page, Page::Wifi | Page::Bluetooth) && !panel.closing
                {
                    commands.push(Control::Quick);
                } else if panel.hub && !panel.focus {
                    panel.closing = true;
                    ctx.request_repaint();
                } else {
                    close = true;
                    return;
                }
            }
            if focus && !panel.topbar {
                child.send_viewport_cmd(ViewportCommand::Focus);
            }
            if !panel.topbar
                && !focus
                && panel.opened.elapsed() > Duration::from_millis(350)
                && child.input(|i| i.viewport().focused == Some(false))
            {
                // A click on another window dismisses this transient flyout.
                // A power popover inside it retains focus on the same viewport.
                close = true;
                return;
            }
            // If Windows has not applied the requested size yet, do not
            // paint a shrunken popup at an intermediate screen position.
            let size = child.screen_rect().size() * child.pixels_per_point();
            let correct_size = (size.x - (place.right - place.left) as f32).abs() <= 3.0
                && (size.y - (place.bottom - place.top) as f32).abs() <= 3.0;
            if panel.topbar {
                if panel.focus || !correct_size {
                    if let Some(hwnd) = appearance::owned_viewport(&title) {
                        appearance::hide_topbar_popup(hwnd);
                    }
                }
                if !correct_size {
                    return;
                }
            }
            CentralPanel::default()
                .frame(Frame::none())
                .show(child, |ui| {
                    let rect = child.screen_rect();
                    let state = controls::State {
                        power: &self.power,
                        audio: &self.audio,
                        net: &self.net,
                        radios: &self.radios,
                        native_switches: self.native_switches,
                        brightness: self.brightness,
                        health: self.battery_health,
                        notice: self.notice.as_ref().map(|(s, _)| s.as_str()),
                        light: self.light,
                    };
                    panel.input.catalogue_revision = self.catalogue_revision;
                    match panel.page {
                        Page::Launcher => controls::launcher(
                            ui,
                            rect,
                            self.light,
                            &self.launcher_apps,
                            &self.file_search,
                            &self.recent_documents,
                            &self.settings,
                            &self.icons,
                            &mut panel.input,
                            self.launcher_loading,
                            self.notice.as_ref().map(|(s, _)| s.as_str()),
                            &mut commands,
                        ),
                        Page::Notifications => {
                            let rows: Vec<_> = self
                                .notification_model
                                .iter()
                                .filter_map(|item| {
                                    self.frame_badges
                                        .get(&item.key)
                                        .map(|badge| (item.key.clone(), item.name.clone(), *badge))
                                })
                                .collect();
                            controls::notification_panel(
                                ui,
                                rect,
                                self.light,
                                &rows,
                                &self.icons,
                                &self.badge_history,
                                self.settings.do_not_disturb,
                                self.animation_enabled(),
                                (self.settings.update_notifications && !self.safe_mode)
                                    .then_some(&self.update),
                                &mut commands,
                            );
                        }
                        Page::Tray => controls::tray_panel(
                            ui,
                            rect,
                            self.light,
                            &self.settings,
                            &self.icons,
                            &state,
                            &mut commands,
                        ),
                        Page::Quick if panel.hub => {
                            let selected_display = self
                                .monitors
                                .get(self.settings.monitor)
                                .is_some_and(|m| m.identity() == panel.device);
                            if let Some(action) = controls::activity_controls(
                                ui,
                                rect,
                                state,
                                &self.settings,
                                selected_display,
                                self.media.as_ref(),
                                self.media_artwork.as_ref(),
                                reveal_progress,
                                hub_lightweight,
                                !panel.closing && reveal_progress >= 0.96,
                                song_swap.as_ref(),
                                &mut commands,
                            ) {
                                if !panel.closing && reveal_progress >= 0.96 {
                                    if let Some(media) = self.media.as_ref() {
                                        if self.media_tx.send(platform::media::Command {
                                            source_id: media.source_id.clone(),
                                            action,
                                        }).is_err() {
                                            self.notify("Media controls unavailable. Restart DesktopUI and try again.".into());
                                        }
                                    }
                                }
                            }
                            let (start, span) = if hub_lightweight {
                                (0.28, 0.29)
                            } else {
                                (0.20, 0.48)
                            };
                            let t = ((reveal_progress - start) / span).clamp(0.0, 1.0);
                            let compact_opacity = 1.0 - t * t * (3.0 - 2.0 * t);
                            if compact_opacity > 0.001 {
                                let compact_width =
                                    ((panel.anchor.right - panel.anchor.left) as f32 / scale)
                                        .min(rect.width())
                                        .max(1.0);
                                let compact_height =
                                    self.settings.notch_layout().height.min(rect.height());
                                let compact = Rect::from_center_size(
                                    pos2(rect.center().x, rect.top() + compact_height * 0.5),
                                    vec2(compact_width, compact_height),
                                );
                                let mut overlay = ui.new_child(UiBuilder::new().max_rect(compact));
                                overlay.set_clip_rect(ui.clip_rect().intersect(compact));
                                self.paint_notch_contents(
                                    &mut overlay,
                                    compact,
                                    Instant::now(),
                                    compact_opacity,
                                );
                            }
                        }
                        Page::Quick => {
                            if let Some(action) = controls::quick_with_preferences(
                                ui,
                                rect,
                                state,
                                &self.settings,
                                panel.acrylic.active(),
                                show_media,
                                self.media.as_ref(),
                                self.media_artwork.as_ref(),
                                &mut commands,
                            ) {
                                if let Some(media) = self.media.as_ref() {
                                    if self.media_tx.send(platform::media::Command {
                                        source_id: media.source_id.clone(),
                                        action,
                                    }).is_err() {
                                        self.notify("Media controls unavailable. Restart DesktopUI and try again.".into());
                                    }
                                }
                            }
                        }
                        Page::Wifi => controls::wifi_panel(
                            ui,
                            rect,
                            self.light,
                            panel.hub.then_some(&self.settings),
                            &self.radios,
                            &self.wifi_list,
                            &mut panel.input,
                            &mut commands,
                        ),
                        Page::Bluetooth => controls::bluetooth_panel(
                            ui,
                            rect,
                            self.light,
                            panel.hub.then_some(&self.settings),
                            &self.radios,
                            &self.bluetooth_list,
                            &mut panel.input,
                            &mut commands,
                        ),
                        Page::Sound | Page::Display | Page::Accessibility => controls::extra_panel(
                            ui,
                            rect,
                            self.light,
                            panel.page,
                            state,
                            &self.audio_outputs,
                            &mut commands,
                        ),
                        _ => {}
                    }
                    frame_ready = true;
                });
        });
        if !close {
            if let Some(hwnd) = appearance::owned_viewport(&title) {
                let region = panel_hit_region(panel.page, place, scale);
                if panel.region.map(|(known, _)| known) != Some(hwnd) {
                    appearance::enable_transparency(hwnd);
                }
                if panel.region != Some((hwnd, region)) {
                    if appearance::set_hit_regions(hwnd, &[region]) {
                        panel.region = Some((hwnd, region));
                    } else {
                        tracing::warn!("Could not clip Control Center popup");
                        panel.acrylic.hide();
                        appearance::hide_topbar_popup(hwnd);
                        close = true;
                    }
                }
                frame_ready &= !close;
                if panel.topbar {
                    if frame_ready {
                        let pw = place.right - place.left;
                        let ph = place.bottom - place.top;
                        let region = if panel.hub {
                            hub_reveal_region(
                                pw,
                                ph,
                                scale,
                                panel.anchor.right - panel.anchor.left,
                                panel.anchor.bottom - panel.anchor.top,
                                reveal_progress,
                            )
                        } else {
                            crate::geometry::HitRegion::rect((0, 0, pw, ph))
                        };
                        let signature = (hwnd.0 as isize, region);
                        if panel.reveal_region != Some(signature) {
                            let regions = if panel.hub {
                                top_bar::notch_regions(region.bounds, scale)
                            } else {
                                vec![region]
                            };
                            let applied = if panel.hub {
                                appearance::set_topbar_hit_regions(hwnd, &regions)
                            } else {
                                appearance::set_hit_regions(hwnd, &regions)
                            };
                            if applied {
                                panel.reveal_region = Some(signature);
                                if panel.hub {
                                    appearance::refresh_topbar(hwnd);
                                    // The root already schedules the next
                                    // animation frame; don't force a second
                                    // immediate viewport paint per region.
                                    if !panel.reveal.moving(Instant::now()) {
                                        ctx.request_repaint_of(panel_viewport);
                                    }
                                } else {
                                    ctx.request_repaint();
                                }
                            } else {
                                close = true;
                                appearance::hide_topbar_popup(hwnd);
                            }
                        }
                    }
                    // The viewport has fixed dimensions during the morph.
                    // Reuse the validated placement briefly instead of
                    // repeating multiple native position queries each tick.
                    let cached = panel.hub
                        && !panel.focus
                        && frame_ready
                        && panel.hub_placement.is_some_and(|(h, rect, at)| {
                            h == hwnd.0 as isize
                                && rect == place
                                && at.elapsed() < Duration::from_millis(200)
                        });
                    let placed = !close
                        && (cached || appearance::prepare_topbar_popup(hwnd, place, frame_ready));
                    if placed {
                        if panel.hub && !cached {
                            panel.hub_placement = Some((hwnd.0 as isize, place, Instant::now()));
                        }
                        if panel.hub {
                            platform::clickaway::set_hub(Some(hwnd));
                        }
                        if panel.focus {
                            // The window now exists and has its final geometry.
                            // No Focus command is sent to the main dock or native bar.
                            if panel.hub {
                                appearance::keep_topmost(hwnd);
                            }
                            appearance::set_interactive(hwnd, true);
                            panel.focus = false;
                            panel.opened = Instant::now();
                            panel.topbar_foreground = appearance::foreground_window();
                            if panel.hub {
                                ctx.request_repaint();
                            }
                        }
                    } else {
                        panel.hub_placement = None;
                        // A page size change may temporarily hide the popup.
                        // Treat that transition like initial placement, not a click away.
                        if !panel.focus {
                            panel.focus = true;
                            panel.opened = Instant::now();
                        }
                        // Bound retries if Windows cannot create a usable popup.
                        if panel.opened.elapsed() > Duration::from_secs(2) {
                            tracing::warn!("TopBar popup did not reach its requested size");
                            close = true;
                        } else {
                            ctx.request_repaint_after(Duration::from_millis(50));
                        }
                    }
                } else {
                    appearance::place_if_changed(hwnd, place);
                }
                panel
                    .acrylic
                    .set_blur_sigma(Some(controls::QUICK_BLUR_SIGMA));
                let was_active = panel.acrylic.active();
                let glass_requested = !close
                    && (panel.page == Page::Quick
                        || (panel.hub && matches!(panel.page, Page::Wifi | Page::Bluetooth)))
                    && !self.native_switches.pending.is_some()
                    && if panel.hub {
                        !panel.closing
                            && reveal_progress >= 0.999
                            && self.settings.hub_opacity < 100
                            && self.activity_blur_allowed(self.settings.hub_blur)
                    } else {
                        !panel.topbar
                            && self.settings.control_center_blur
                            && !self.settings.low_resource_mode
                            && !self.gaming_active
                            && !self.safe_mode
                    };
                let glass_delay = if glass_requested && panel.hub {
                    panel.reveal.glass_delay(Instant::now())
                } else {
                    Duration::ZERO
                };
                if !glass_delay.is_zero() {
                    ctx.request_repaint_after(glass_delay);
                }
                if glass_requested && glass_delay.is_zero() {
                    if panel.hub {
                        // Cache the geometry, not the z-order result:
                        // show_shaped still validates the backdrop is
                        // directly behind our window while active.
                        let w = place.right - place.left;
                        let h = place.bottom - place.top;
                        if panel
                            .hub_glass_regions
                            .as_ref()
                            .is_none_or(|(rect, dpi, _)| *rect != place || *dpi != scale.to_bits())
                        {
                            panel.hub_glass_regions = Some((
                                place,
                                scale.to_bits(),
                                top_bar::notch_regions((0, 0, w, h), scale),
                            ));
                            panel.hub_glass_attempt = None;
                        }
                        let retry = panel.hub_glass_attempt.is_none_or(|(h, rect, at)| {
                            h != hwnd.0 as isize
                                || rect != place
                                || at.elapsed() >= Duration::from_secs(2)
                        });
                        if panel.acrylic.active() || retry {
                            if let Some((_, _, shape)) = panel.hub_glass_regions.as_ref() {
                                let light = crate::settings::readable_rgb(
                                    self.settings.hub_background_rgb(),
                                )[0] < 128;
                                panel
                                    .acrylic
                                    .show_shaped(hwnd, place.left, place.top, w, h, shape, light);
                                panel.hub_glass_attempt =
                                    Some((hwnd.0 as isize, place, Instant::now()));
                            }
                        }
                    } else {
                        panel.acrylic.show(
                            hwnd,
                            place.left,
                            place.top,
                            place.right - place.left,
                            place.bottom - place.top,
                            (2.0 * controls::QUICK_RADIUS * scale).round() as i32,
                            self.light,
                        );
                    }
                } else {
                    panel.acrylic.hide();
                    panel.hub_glass_attempt = None;
                }
                if was_active != panel.acrylic.active() {
                    ctx.request_repaint();
                }
            } else {
                panel.acrylic.hide();
                if panel.topbar {
                    if panel.opened.elapsed() > Duration::from_secs(2) {
                        tracing::warn!("TopBar popup viewport was unavailable");
                        close = true;
                    } else {
                        panel.focus = true;
                        ctx.request_repaint_after(Duration::from_millis(50));
                    }
                }
            }
            if panel.hub && (panel.closing || reveal_progress < 0.96) {
                commands.clear();
            }
            let panel_owner = appearance::owned_viewport(&title).unwrap_or(self.hwnd);
            for command in commands {
                match command {
                    Control::Quick => {
                        // The shared detail header returns to its own Control
                        // Center, not the main dock on a different monitor.
                        panel.page = Page::Quick;
                        panel.input.clear_sensitive();
                        panel.acrylic.hide();
                        ctx.request_repaint();
                    }
                    Control::View(page)
                        if matches!(
                            page,
                            Page::Launcher
                                | Page::Tray
                                | Page::Quick
                                | Page::Wifi
                                | Page::Bluetooth
                                | Page::Sound
                                | Page::Display
                                | Page::Accessibility
                                | Page::Notifications
                        ) =>
                    {
                        panel.page = page;
                        panel.acrylic.hide();
                        panel.input.clear_sensitive();
                        ctx.request_repaint();
                        if matches!(page, Page::Wifi | Page::Bluetooth) {
                            self.detail_refresh_at = Instant::now();
                        }
                        if page == Page::Wifi {
                            self.scan_wifi();
                        }
                        if page == Page::Bluetooth {
                            self.scan_bluetooth();
                        }
                        if page == Page::Launcher {
                            panel.input.search.clear();
                            panel.input.search_kind = controls::SearchKind::from_preference(
                                self.settings.launcher_default_filter,
                            );
                            panel.input.autofocus = true;
                            self.file_search_id = self.file_search_id.wrapping_add(1);
                            self.file_search = FileSearchResult::default();
                            if self.settings.recent_documents {
                                let _ = self.extras_tx.send(platform::dock_extras::Command::Recent);
                            }
                            self.refresh_launcher();
                        }
                    }
                    Control::View(page) => {
                        close = true;
                        self.open_page(page);
                    }
                    Control::Wifi(on) => {
                        self.request_radio_for_window(false, on, panel_owner);
                    }
                    Control::Bluetooth(on) => {
                        self.request_radio_for_window(true, on, panel_owner);
                    }
                    Control::DismissPanel if panel.hub => {
                        panel.closing = true;
                        ctx.request_repaint();
                    }
                    Control::DismissPanel => close = true,
                    Control::Settings
                    | Control::Launch { .. }
                    | Control::Uri(_)
                    | Control::PowerAction(_)
                    | Control::PowerMenu
                    | Control::Shortcut(_) => {
                        close = true;
                        if panel.hub {
                            panel.acrylic.hide();
                            if let Some(hwnd) = appearance::owned_viewport(&title) {
                                appearance::hide_topbar_popup(hwnd);
                            }
                        }
                        self.control_for_window(command, ctx, panel_owner);
                    }
                    cmd => self.control_for_window(cmd, ctx, panel_owner),
                }
            }
        }
        if !close {
            self.secondary_panel = Some(panel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hub_animation_finishes_on_time_and_reverses_without_a_jump() {
        let start = Instant::now();
        let mut reveal = HubReveal::at(0.0, start);
        reveal.retarget(
            1.0,
            start,
            true,
            1.0,
            crate::settings::NotchMotion::Adaptive,
        );
        let mut last = 0.0;
        for ms in [0, 9, 16, 41, 83, 160, 310, 320] {
            let now = start + Duration::from_millis(ms);
            let value = reveal.value(now);
            assert!(value >= last && value <= 1.0);
            reveal.retarget(1.0, now, true, 1.0, crate::settings::NotchMotion::Adaptive);
            last = value;
        }
        let end = start + Duration::from_millis(320);
        assert_eq!(reveal.value(end), 1.0);
        assert!(!reveal.moving(end));
        assert_eq!(reveal.glass_delay(end), Duration::from_millis(140));
        assert!(reveal
            .glass_delay(end + Duration::from_millis(140))
            .is_zero());
        reveal.retarget(0.0, end, true, 1.0, crate::settings::NotchMotion::Adaptive);
        let midway = end + Duration::from_millis(113);
        let value = reveal.value(midway);
        assert!(value > 0.0 && value < 1.0);
        reveal.retarget(
            1.0,
            midway,
            true,
            1.0,
            crate::settings::NotchMotion::Adaptive,
        );
        assert_eq!(reveal.value(midway), value);
        reveal.retarget(
            0.0,
            midway,
            false,
            1.0,
            crate::settings::NotchMotion::Adaptive,
        );
        assert_eq!(reveal.value(midway), 0.0);
        assert!(!reveal.moving(midway));
    }

    #[test]
    fn hub_reveal_region_never_leaves_the_popup_envelope() {
        for scale in [1.0, 1.5, 2.0, 3.0] {
            for (w, h) in [(200, 180), (840, 1000), (1100, 600)] {
                for v in [-0.1, 0.0, 0.25, 0.75, 1.0, 1.1] {
                    let r = hub_reveal_region(
                        w,
                        h,
                        scale,
                        (196.0 * scale) as i32,
                        (38.0 * scale) as i32,
                        v,
                    );
                    let (l, t, right, bottom) = r.bounds;
                    assert!(l >= 0 && t == 0 && right <= w && bottom <= h);
                    assert!(r.is_positive() && (l + right - w).abs() <= 1);
                    assert!(r.diameter <= right - l && r.diameter <= bottom);
                }
                let initial = hub_reveal_region(
                    w,
                    h,
                    scale,
                    (196.0 * scale) as i32,
                    (38.0 * scale) as i32,
                    0.0,
                );
                assert_eq!(initial.bounds.3, ((38.0 * scale).round() as i32).min(h));
                assert_eq!(
                    hub_reveal_region(
                        w,
                        h,
                        scale,
                        (196.0 * scale) as i32,
                        (38.0 * scale) as i32,
                        1.0
                    )
                    .bounds,
                    (0, 0, w, h)
                );
            }
        }
    }

    #[test]
    fn customised_hub_height_and_speed_are_used_for_handoff() {
        let start = Instant::now();
        let mut fast = HubReveal::at(0.0, start);
        let mut slow = fast;
        fast.retarget(
            1.0,
            start,
            true,
            1.8,
            crate::settings::NotchMotion::Adaptive,
        );
        slow.retarget(
            1.0,
            start,
            true,
            0.5,
            crate::settings::NotchMotion::Adaptive,
        );
        assert!(fast.duration < slow.duration);
        assert_eq!(fast.value(start + fast.duration), 1.0);
        for scale in [1.0_f32, 1.5, 2.0, 3.0] {
            for height in [30.0_f32, 38.0, 64.0] {
                let base = (height * scale).round() as i32;
                let initial = hub_reveal_region(448, 540, scale, 280, base, 0.0);
                assert_eq!(initial.bounds, (84, 0, 364, base));
                assert_eq!(
                    hub_reveal_region(448, 540, scale, 280, base, 1.0).bounds,
                    (0, 0, 448, 540)
                );
            }
        }
    }

    #[test]
    fn display_selection_is_bounded_and_excludes_main() {
        assert_eq!(
            additional_indices(1, 0, 3).collect::<Vec<_>>(),
            Vec::<usize>::new()
        );
        assert_eq!(additional_indices(3, 1, 3).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(additional_indices(4, 0, 9).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(additional_indices(4, 2, 1).count(), 0);
    }

    #[test]
    fn placement_respects_negative_origin_and_dpi() {
        let base = RECT {
            left: -1920,
            top: -200,
            right: 0,
            bottom: 880,
        };
        let physical = physical_rect(
            Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 60.0)),
            base,
            1.5,
        );
        assert_eq!(
            (physical.left, physical.top, physical.right, physical.bottom),
            (-1770, -125, -1170, -35)
        );
        assert_eq!(local_rect(physical, 1.5).size(), vec2(400.0, 60.0));
    }
}

#[cfg(test)]
#[path = "control_center_glass_test.rs"]
mod glass_test;
