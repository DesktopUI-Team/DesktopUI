//! Calendar and separate universal search windows.
use super::*;
use eframe::egui::{
    text::{LayoutJob, TextWrapping},
    Align, Layout, Margin, Stroke,
};

// Documented shell notification state. Unknown or failed queries are treated
// conservatively; reminders remain pending until notifications are accepted.
fn calendar_notifications_allowed() -> bool {
    #[link(name = "shell32")]
    extern "system" {
        fn SHQueryUserNotificationState(state: *mut i32) -> i32;
    }
    let mut state = 0;
    // QUNS_ACCEPTS_NOTIFICATIONS = 5. This is not a complete Focus Assist API.
    unsafe { SHQueryUserNotificationState(&mut state) >= 0 && state == 5 }
}

impl DockApp {
    /// Local session timer: no extra worker or periodic polling when idle.
    fn draw_focus_timer(&mut self, ctx: &Context) {
        let id = Id::new("focus-timer-open");
        if let Some(until) = self.topbar_timer_until {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.topbar_timer_until = None;
                self.topbar_timer_finished = true;
                if !self.quiet_now() && calendar_notifications_allowed() {
                    ctx.data_mut(|d| d.insert_temp(id, true));
                    self.notify("Focus Timer finished.".into());
                }
            } else {
                ctx.request_repaint_after(remaining.min(Duration::from_secs(1)));
            }
        }
        if self.safe_mode || !ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
            return;
        }
        let mut open = true;
        let mut minutes = self.topbar_timer_minutes;
        let running = self.topbar_timer_until.is_some();
        let remaining = self
            .topbar_timer_until
            .map(|until| {
                until
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64()
                    .ceil() as u64
            })
            .unwrap_or(if self.topbar_timer_finished {
                0
            } else {
                u64::from(minutes) * 60
            });
        let mut start = false;
        let mut cancel = false;
        let palette = SearchPalette::new(self.light);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("desktopui-focus-timer"),
            ViewportBuilder::default()
                .with_title("DesktopUI Focus Timer")
                .with_inner_size([360.0, 260.0])
                .with_resizable(false)
                .with_taskbar(false),
            |child, class| {
                if class == ViewportClass::Embedded
                    || child.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
                {
                    open = false;
                    return;
                }
                child.set_visuals(if self.light {
                    Visuals::light()
                } else {
                    Visuals::dark()
                });
                CentralPanel::default()
                    .frame(Frame::none().fill(palette.background).inner_margin(18.0))
                    .show(child, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(if self.topbar_timer_finished {
                                    "Time's up"
                                } else {
                                    "Focus Timer"
                                })
                                .size(18.0)
                                .color(palette.text),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!(
                                    "{:02}:{:02}",
                                    remaining / 60,
                                    remaining % 60
                                ))
                                .size(52.0)
                                .color(palette.text),
                            );
                            if !running {
                                ui.horizontal_wrapped(|ui| {
                                    for preset in [1, 5, 15, 25, 45, 60] {
                                        ui.selectable_value(
                                            &mut minutes,
                                            preset,
                                            format!("{preset}m"),
                                        );
                                    }
                                });
                                ui.add(Slider::new(&mut minutes, 1..=120).suffix(" min"));
                                if ui
                                    .add_sized(
                                        [140.0, 36.0],
                                        Button::new("Start").fill(palette.accent),
                                    )
                                    .clicked()
                                {
                                    start = true;
                                }
                            } else {
                                ui.label(
                                    RichText::new(
                                        "You can close this window; the countdown continues.",
                                    )
                                    .color(palette.muted),
                                );
                                if ui
                                    .add_sized([140.0, 36.0], Button::new("Cancel timer"))
                                    .clicked()
                                {
                                    cancel = true;
                                }
                            }
                            if self.topbar_timer_finished && ui.button("Dismiss reminder").clicked()
                            {
                                cancel = true;
                                open = false;
                            }
                        });
                    });
            },
        );
        self.topbar_timer_minutes = minutes;
        if start {
            self.topbar_timer_until =
                Some(Instant::now() + Duration::from_secs(u64::from(minutes) * 60));
            self.topbar_timer_finished = false;
            ctx.request_repaint();
        } else if cancel {
            self.topbar_timer_until = None;
            self.topbar_timer_finished = false;
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(id, open));
    }

    pub(super) fn draw_extra_windows(&mut self, ctx: &Context) {
        self.draw_focus_timer(ctx);
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let today = format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
        // Do not poll the calendar on a recurring timer. Existing UI frames
        // read Windows local time, and an idle UI wakes at the next midnight.
        if self.settings.widget_calendar
            || ctx.data(|d| {
                d.get_temp::<bool>(Id::new("calendar-ui-open"))
                    .unwrap_or(false)
            })
        {
            ctx.request_repaint_after(until_local_midnight(
                now.wHour,
                now.wMinute,
                now.wSecond,
                now.wMilliseconds,
            ));
        }
        let calendar_id = Id::new("calendar-ui-open");
        let reminder_id = Id::new("calendar-reminder-open");
        if self.settings.widget_calendar
            && !self.safe_mode
            && self.desktop_preview.is_none()
            && self.settings.calendar_marks.contains(&today)
            && self.settings.calendar_last_reminder != today
            && calendar_notifications_allowed()
        {
            self.settings.calendar_last_reminder = today.clone();
            self.save_preferences();
            ctx.data_mut(|d| d.insert_temp(reminder_id, true));
        }
        if ctx.data(|d| d.get_temp::<bool>(reminder_id).unwrap_or(false)) {
            let mut open = true;
            let mut view = false;
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("calendar-reminder"),
                ViewportBuilder::default()
                    .with_title("CalenderUI reminder")
                    .with_inner_size([360.0, 170.0]),
                |child, class| {
                    if class == ViewportClass::Embedded
                        || child.input(|i| i.viewport().close_requested())
                    {
                        open = false;
                        return;
                    }
                    CentralPanel::default().show(child, |ui| {
                        ui.heading("You have plans today");
                        ui.label(&today);
                        ui.label("Open CalenderUI to review your saved notes.");
                        if ui.button("Open calendar").clicked() {
                            view = true;
                            open = false;
                        }
                        if ui.button("Dismiss").clicked() {
                            open = false;
                        }
                    });
                },
            );
            ctx.data_mut(|d| {
                d.insert_temp(reminder_id, open);
                if view {
                    d.insert_temp(calendar_id, true);
                }
            });
        }
        self.calendar_open = ctx.data(|d| d.get_temp::<bool>(calendar_id).unwrap_or(false));
        if self.calendar_open {
            let mut open = true;
            let mut marks = self.settings.calendar_marks.clone();
            let mut notes = self.settings.calendar_notes.clone();
            let editable = !self.safe_mode && self.desktop_preview.is_none();
            let focus = ctx
                .data_mut(|d| {
                    let id = Id::new("calendar-ui-focus");
                    let value = d.get_temp::<bool>(id);
                    d.insert_temp(id, false);
                    value
                })
                .unwrap_or(false);
            let light = self.light;
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("calendar-ui"),
                ViewportBuilder::default()
                    .with_title("CalenderUI")
                    .with_inner_size([920.0, 700.0])
                    .with_min_inner_size([560.0, 460.0])
                    .with_decorations(false)
                    .with_resizable(true)
                    .with_taskbar(true),
                |child, class| {
                    if class == ViewportClass::Embedded
                        || child.input(|i| i.viewport().close_requested())
                    {
                        open = false;
                        return;
                    }
                    if focus {
                        child.send_viewport_cmd(ViewportCommand::Minimized(false));
                        child.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    if child.input(|i| i.viewport().minimized == Some(true)) && !focus {
                        return;
                    }
                    let sidebar = if light {
                        Color32::from_rgb(237, 239, 242)
                    } else {
                        Color32::from_rgb(27, 29, 33)
                    };
                    let background = if light {
                        Color32::from_rgb(249, 249, 251)
                    } else {
                        Color32::from_rgb(22, 24, 28)
                    };
                    child.set_visuals(if light {
                        Visuals::light()
                    } else {
                        Visuals::dark()
                    });
                    TopBottomPanel::top("calendar-titlebar")
                        .exact_height(42.0)
                        .frame(Frame::none().fill(sidebar))
                        .show(child, |ui| {
                            let rect = ui.max_rect();
                            let maximized =
                                child.input(|i| i.viewport().maximized.unwrap_or(false));
                            let drag = ui.interact(
                                Rect::from_min_max(pos2(rect.left() + 88.0, rect.top()), rect.max),
                                Id::new("calendar-drag"),
                                Sense::click_and_drag(),
                            );
                            if drag.double_clicked() {
                                child.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                            } else if drag.drag_started() {
                                child.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            for (i, (name, color)) in [
                                ("Close", Color32::from_rgb(255, 95, 87)),
                                ("Minimize", Color32::from_rgb(254, 188, 46)),
                                ("Maximize or restore", Color32::from_rgb(40, 200, 64)),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let center =
                                    pos2(rect.left() + 20.0 + i as f32 * 23.0, rect.center().y);
                                let r = ui.interact(
                                    Rect::from_center_size(center, vec2(22.0, 28.0)),
                                    Id::new(("calendar-chrome", i)),
                                    Sense::click(),
                                );
                                r.widget_info(|| {
                                    WidgetInfo::labeled(WidgetType::Button, true, name)
                                });
                                ui.painter().circle_filled(
                                    center,
                                    if r.hovered() { 7.5 } else { 6.5 },
                                    color,
                                );
                                if r.clicked()
                                    || (r.has_focus()
                                        && ui.input(|i| {
                                            i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)
                                        }))
                                {
                                    match i {
                                        0 => {
                                            open = false;
                                            child.send_viewport_cmd(ViewportCommand::Close);
                                        }
                                        1 => child
                                            .send_viewport_cmd(ViewportCommand::Minimized(true)),
                                        _ => child.send_viewport_cmd(ViewportCommand::Maximized(
                                            !maximized,
                                        )),
                                    }
                                }
                                r.on_hover_text(name);
                            }
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                "CalenderUI",
                                FontId::proportional(13.0),
                                ui.visuals().weak_text_color(),
                            );
                        });
                    let page_id = Id::new("calendar-page");
                    let mut page = child.data(|d| d.get_temp::<usize>(page_id)).unwrap_or(0);
                    SidePanel::left("calendar-sidebar")
                        .exact_width(170.0)
                        .frame(Frame::none().fill(sidebar).inner_margin(14.0))
                        .show(child, |ui| {
                            ui.heading(RichText::new("CalenderUI").size(22.0).strong());
                            ui.label(RichText::new("Your personal calendar").small().weak());
                            ui.add_space(22.0);
                            for (i, label) in
                                ["Calendar", "Upcoming", "Holidays"].into_iter().enumerate()
                            {
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 38.0],
                                        Button::new(label).selected(page == i),
                                    )
                                    .clicked()
                                {
                                    page = i;
                                }
                                ui.add_space(4.0);
                            }
                            ui.separator();
                            ui.label(RichText::new("TODAY").small().weak());
                            ui.heading(format!("{}", now.wDay));
                            ui.label(&today);
                            ui.add_space(12.0);
                            if ui.button("Go to today").clicked() {
                                page = 0;
                                child.data_mut(|d| {
                                    d.insert_temp(
                                        Id::new("calendar-month"),
                                        (i32::from(now.wYear), i32::from(now.wMonth)),
                                    );
                                    d.insert_temp(Id::new("calendar-selected"), today.clone());
                                });
                            }
                        });
                    child.data_mut(|d| d.insert_temp(page_id, page));
                    CentralPanel::default()
                        .frame(Frame::none().fill(background).inner_margin(20.0))
                        .show(child, |ui| {
                            ScrollArea::vertical().show(ui, |ui| {
                                if page == 1 {
                                    ui.heading(
                                        RichText::new("Upcoming events").size(28.0).strong(),
                                    );
                                    let mut upcoming: Vec<_> = marks
                                        .iter()
                                        .filter(|d| d.as_str() >= today.as_str())
                                        .collect();
                                    upcoming.sort();
                                    if upcoming.is_empty() {
                                        ui.label("No upcoming personal events.");
                                    }
                                    for date in upcoming {
                                        ui.group(|ui| {
                                            ui.heading(date);
                                            if let Some(note) = notes.get(date) {
                                                ui.label(note);
                                            }
                                            if ui.button("View date").clicked() {
                                                let parts: Vec<i32> = date
                                                    .split('-')
                                                    .filter_map(|v| v.parse().ok())
                                                    .collect();
                                                if let [y, m, _] = parts.as_slice() {
                                                    child.data_mut(|d| {
                                                        d.insert_temp(page_id, 0usize);
                                                        d.insert_temp(
                                                            Id::new("calendar-month"),
                                                            (*y, *m),
                                                        );
                                                        d.insert_temp(
                                                            Id::new("calendar-selected"),
                                                            date.clone(),
                                                        );
                                                    });
                                                }
                                            }
                                        });
                                    }
                                    return;
                                }
                                if page == 2 {
                                    ui.heading(
                                        RichText::new(format!("Holidays · {}", now.wYear))
                                            .size(28.0)
                                            .strong(),
                                    );
                                    for month in 1..=12 {
                                        for day in 1..=month_days(now.wYear.into(), month) {
                                            for holiday in
                                                calendar_holidays(now.wYear.into(), month, day)
                                            {
                                                ui.group(|ui| {
                                                    ui.label(RichText::new(holiday).strong());
                                                    ui.label(format!(
                                                        "{month:02}/{day:02}/{}",
                                                        now.wYear
                                                    ));
                                                });
                                            }
                                        }
                                    }
                                    return;
                                }
                                ui.label(RichText::new("YOUR SCHEDULE").small().weak());
                                let month_id = Id::new("calendar-month");
                                let selected_id = Id::new("calendar-selected");
                                let (mut year, mut month) = child
                                    .data(|d| d.get_temp::<(i32, i32)>(month_id))
                                    .unwrap_or((now.wYear.into(), now.wMonth.into()));
                                let mut selected = child
                                    .data(|d| d.get_temp::<String>(selected_id))
                                    .unwrap_or_else(|| today.clone());
                                ui.horizontal(|ui| {
                                    if ui.button("<").clicked() {
                                        month -= 1;
                                        if month == 0 {
                                            month = 12;
                                            year -= 1;
                                        }
                                    }
                                    if ui.button("Today").clicked() {
                                        year = now.wYear.into();
                                        month = now.wMonth.into();
                                        selected = today.clone();
                                    }
                                    if ui.button(">").clicked() {
                                        month += 1;
                                        if month == 13 {
                                            month = 1;
                                            year += 1;
                                        }
                                    }
                                    year = year.clamp(1601, 9999);
                                    let names = [
                                        "January",
                                        "February",
                                        "March",
                                        "April",
                                        "May",
                                        "June",
                                        "July",
                                        "August",
                                        "September",
                                        "October",
                                        "November",
                                        "December",
                                    ];
                                    ui.heading(
                                        RichText::new(format!(
                                            "{} {year}",
                                            names[(month - 1) as usize]
                                        ))
                                        .size(26.0)
                                        .strong(),
                                    );
                                });
                                let width = ((ui.available_width() - 42.0) / 7.0).max(24.0);
                                Grid::new("calendar-grid")
                                    .spacing([6.0, 6.0])
                                    .show(ui, |ui| {
                                        for day in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                                        {
                                            ui.label(day);
                                        }
                                        ui.end_row();
                                        let offset = weekday(year, month);
                                        for cell in 0..42 {
                                            let day = cell - offset + 1;
                                            if day < 1 || day > month_days(year, month) {
                                                ui.allocate_space(vec2(width, 56.0));
                                            } else {
                                                let date = format!("{year:04}-{month:02}-{day:02}");
                                                let holidays = calendar_holidays(year, month, day);
                                                let label = format!(
                                                    "{day}{}{}",
                                                    if marks.contains(&date) { " •" } else { "" },
                                                    if holidays.is_empty() { "" } else { " ★" }
                                                );
                                                let tooltip = format!(
                                                    "{}{}{}",
                                                    date,
                                                    if date == today { " — Today" } else { "" },
                                                    if holidays.is_empty() {
                                                        String::new()
                                                    } else {
                                                        format!("\n{}", holidays.join("\n"))
                                                    }
                                                );
                                                let response = ui.add_sized(
                                                    [width, 56.0],
                                                    Button::new(if date == today {
                                                        RichText::new(label).strong().underline()
                                                    } else {
                                                        RichText::new(label)
                                                    })
                                                    .selected(selected == date),
                                                );
                                                response.widget_info(|| {
                                                    WidgetInfo::labeled(
                                                        WidgetType::Button,
                                                        true,
                                                        &tooltip,
                                                    )
                                                });
                                                if response.on_hover_text(tooltip).clicked() {
                                                    selected = date;
                                                }
                                            }
                                            if cell % 7 == 6 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(
                                        "★ Holiday     • Personal event     Underlined: Today",
                                    )
                                    .weak(),
                                );
                                ui.add_space(16.0);
                                ui.separator();
                                ui.add_space(12.0);
                                ui.label(RichText::new("SELECTED DATE").small().weak());
                                ui.heading(&selected);
                                let parts: Vec<i32> =
                                    selected.split('-').filter_map(|v| v.parse().ok()).collect();
                                if let [y, m, d] = parts.as_slice() {
                                    for holiday in calendar_holidays(*y, *m, *d) {
                                        ui.label(RichText::new(holiday).strong());
                                    }
                                }
                                ui.add_enabled_ui(editable, |ui| {
                                    let mut marked = marks.contains(&selected);
                                    if ui
                                        .checkbox(
                                            &mut marked,
                                            "Mark date and remind me on that day",
                                        )
                                        .changed()
                                    {
                                        if marked && marks.len() < 3660 {
                                            marks.push(selected.clone());
                                        } else if !marked {
                                            marks.retain(|d| d != &selected);
                                            notes.remove(&selected);
                                        }
                                    }
                                    if marks.contains(&selected) {
                                        let note = notes.entry(selected.clone()).or_default();
                                        ui.add(
                                            TextEdit::multiline(note)
                                                .hint_text("Add plans, appointments or notes...")
                                                .desired_rows(5)
                                                .desired_width(f32::INFINITY)
                                                .char_limit(1000),
                                        );
                                        ui.label("Changes are saved locally automatically.");
                                    }
                                });
                                child.data_mut(|d| {
                                    d.insert_temp(month_id, (year, month));
                                    d.insert_temp(selected_id, selected);
                                });
                            });
                        });
                },
            );
            if editable
                && (marks != self.settings.calendar_marks || notes != self.settings.calendar_notes)
            {
                self.settings.calendar_marks = marks;
                self.settings.calendar_notes = notes;
                self.save_at = Some(Instant::now());
            }
            self.calendar_open = open;
            ctx.data_mut(|d| d.insert_temp(calendar_id, open));
            if !open {
                ctx.request_repaint();
            }
        }
        let search_id = Id::new("universal-search-open");
        if ctx.data(|d| d.get_temp::<bool>(search_id).unwrap_or(false)) {
            let query_id = Id::new("universal-search-query");
            let mut query = ctx
                .data(|d| d.get_temp::<String>(query_id))
                .unwrap_or_default();
            let mut open = true;
            let mut chosen = None;
            let mut setting_target = None;
            let filter_id = Id::new("palette-filter");
            let selection_id = Id::new("palette-selection");
            let mut filter = ctx.data(|d| d.get_temp::<usize>(filter_id)).unwrap_or(0);
            let mut selected = ctx.data(|d| d.get_temp::<usize>(selection_id)).unwrap_or(0);
            let mut refresh = false;
            let mut icon_requests = Vec::new();
            let light = self.light;
            let mut builder = ViewportBuilder::default()
                .with_title("DesktopUI Search")
                .with_inner_size([680.0, 470.0])
                .with_min_inner_size([320.0, 260.0])
                .with_decorations(false)
                .with_taskbar(false)
                .with_always_on_top();
            if let Some(size) =
                ctx.data(|d| d.get_temp::<[f32; 2]>(Id::new("universal-search-size")))
            {
                builder = builder.with_inner_size(size);
            }
            if let Some(position) =
                ctx.data(|d| d.get_temp::<[f32; 2]>(Id::new("universal-search-position")))
            {
                builder = builder.with_position(position);
            }
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("desktopui-universal-search"),
                builder,
                |child, class| {
                    if class == ViewportClass::Embedded || child.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) { open = false; return; }
                    let palette = SearchPalette::new(light);
                    let mut visuals = if light { Visuals::light() } else { Visuals::dark() };
                    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.35);
                    child.set_visuals(visuals);
                    CentralPanel::default().frame(Frame::none().fill(palette.background).inner_margin(14.0)).show(child, |ui| {
                        ui.horizontal(|ui| {
                            let (header, drag) = ui.allocate_exact_size(vec2((ui.available_width() - 36.0).max(0.0), 26.0), Sense::click_and_drag());
                            ui.painter().text(header.left_center(), Align2::LEFT_CENTER, "DesktopUI Search", FontId::proportional(13.0), palette.muted);
                            if drag.drag_started() { child.send_viewport_cmd(ViewportCommand::StartDrag); }
                            if ui.add_sized([28.0, 26.0], Button::new("×").rounding(8.0)).on_hover_text("Close search").clicked() { open = false; }
                        });
                        ui.add_space(6.0);
                        let input = Frame::none().fill(palette.surface).stroke(Stroke::new(1.0_f32, palette.border)).rounding(16.0).inner_margin(Margin::symmetric(14.0, 12.0)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (icon, _) = ui.allocate_exact_size(vec2(20.0, 28.0), Sense::hover());
                                let stroke = Stroke::new(2.0_f32, palette.muted);
                                let lens = icon.center() - vec2(2.0, 2.0);
                                ui.painter().circle_stroke(lens, 6.0, stroke);
                                ui.painter().line_segment([lens + vec2(4.5, 4.5), lens + vec2(9.0, 9.0)], stroke);
                                ui.add_space(6.0);
                                let field = ui.add_sized(
                                    [(ui.available_width() - 30.0).max(1.0), 32.0],
                                    TextEdit::singleline(&mut query).hint_text(RichText::new("Search anything on your PC").color(palette.muted))
                                        .font(FontId::proportional(20.0)).frame(false).vertical_align(Align::Center).char_limit(256),
                                );
                                if ui.add_sized([24.0, 28.0], Button::new("×").rounding(8.0))
                                    .on_hover_text("Clear search").clicked() {
                                    query.clear();
                                    selected = 0;
                                    field.request_focus();
                                }
                                field
                            }).inner
                        }).inner;
                        let focus_id = Id::new("palette-initial-focus");
                        if !child.data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false)) { input.request_focus(); child.data_mut(|d| d.insert_temp(focus_id,true)); }
                        if input.changed() { selected = 0; }
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (i,label) in ["All", "Apps", "Files", "Settings", "Actions"].into_iter().enumerate() {
                                let active = filter == i;
                                let text = RichText::new(label).size(13.0).color(if active { Color32::WHITE } else { palette.muted });
                                let chip = Button::new(text).fill(if active { palette.accent } else { palette.surface }).stroke(Stroke::new(1.0_f32, if active { palette.accent } else { palette.border })).rounding(14.0).min_size(vec2(58.0, 28.0));
                                if ui.add(chip).clicked() { filter=i; selected=0; input.request_focus(); }
                            }
                        });
                        ui.add_space(8.0);
                        let q = query.trim().to_lowercase();
                        let mut rows: Vec<(String,String,Option<Control>,Option<controls::SettingsTab>)> = Vec::new();
                        if filter == 0 || filter == 4 {
                            for (name,detail,command) in [("Open Settings","Configure DesktopUI",Control::Settings),("Open CalenderUI","View your calendar",Control::OpenCalendar),("Open Control Center","Quick system controls",Control::Quick)] {
                                if crate::search_ranking::app_rank(&format!("{name} {detail}"), &q).is_some() { rows.push((name.into(),format!("Action  |  {detail}"),Some(command),None)); }
                            }
                        }
                        if !q.is_empty() && (filter == 0 || filter == 1) {
                            let mut apps: Vec<_> = self.launcher_apps.iter()
                                .filter(|a| controls::launcher_app_visible(a, &self.settings))
                                .filter_map(|a| crate::search_ranking::app_rank(&a.name,&q)
                                    .or_else(|| crate::search_ranking::app_rank(a.target.file_stem()?.to_str()?, &q))
                                    .map(|rank|(rank,a))).collect();
                            apps.sort_by(|a,b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
                            for (_,app) in apps.into_iter().take(50) { rows.push((app.name.clone(),"Application".into(),Some(Control::Launch { target: app.target.clone(), args: app.args.clone() }),None)); }
                        }
                        if !q.is_empty() && (filter == 0 || filter == 3) {
                            for tab in controls::SettingsTab::ALL {
                                if crate::settings_catalog::matches(tab,&q) { rows.push((crate::settings_catalog::result_label(tab,&q).to_string(),"DesktopUI settings".into(),None,Some(tab))); }
                            }
                        }
                        if filter == 0 || filter == 2 {
                            if !self.settings.personal_file_search { ui.label("File search is disabled in Privacy & Safety."); }
                            else if q.chars().count() >= 2 {
                                if self.file_search.query != query.trim() || self.file_search.busy { ui.horizontal(|ui| { ui.spinner(); ui.label("Searching personal folders..."); }); }
                                if self.file_search.query == query.trim() {
                                    for file in self.file_search.files.iter().take(50) { rows.push((file.name.clone(),format!("{}  |  {}",if file.folder { "Folder" } else { "File" },file.path.display()),Some(Control::Launch { target:file.path.clone(),args:String::new() }),None)); }
                                    if self.file_search.limited { ui.label("Partial results. Some locations may not be indexed."); }
                                }
                                if ui.small_button("Refresh file results").clicked() { refresh=true; }
                            } else { ui.label(RichText::new("Type at least two characters to find files.").weak()); }
                        }
                        selected=selected.min(rows.len().saturating_sub(1));
                        let (up,down,enter)=child.input_mut(|i| (i.consume_key(Modifiers::NONE,Key::ArrowUp),i.consume_key(Modifiers::NONE,Key::ArrowDown),i.consume_key(Modifiers::NONE,Key::Enter)));
                        if up { selected=selected.saturating_sub(1); }
                        if down { selected=(selected+1).min(rows.len().saturating_sub(1)); }
                        let count = rows.len();
                        if rows.is_empty() && !q.is_empty() { ui.label(RichText::new("No matching results yet.").color(palette.muted)); }
                        let list_height = (ui.available_height() - 28.0).max(0.0);
                        ScrollArea::vertical().max_height(list_height).auto_shrink([false,false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            for (index,(name,detail,command,tab)) in rows.into_iter().enumerate() {
                                let icon_target = if detail == "Application" {
                                    match command.as_ref() {
                                        Some(Control::Launch { target, .. }) => Some(target),
                                        _ => None,
                                    }
                                } else {
                                    None
                                };
                                let icon = icon_target.and_then(|target| self.icons.get(&key_of(target)));
                                let response = search_row(ui, &palette, &name, &detail, index==selected, icon);
                                if icon.is_none() && ui.is_rect_visible(response.rect) {
                                    if let Some(target) = icon_target {
                                        icon_requests.push(target.clone());
                                    }
                                }
                                if (up || down) && index==selected { response.scroll_to_me(None); }
                                if response.clicked() || (enter && index==selected) { chosen=command; setting_target=tab; open=false; }
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{count} results")).small().color(palette.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new("↑↓ select     Enter open     Esc close").small().color(palette.muted));
                            });
                        });
                    });
                },
            );
            for path in icon_requests {
                self.request_icon(path);
            }
            let route_query = query.clone();
            if open
                && self.settings.personal_file_search
                && (filter == 0 || filter == 2)
                && query.trim().chars().count() >= 2
            {
                if refresh || self.file_search.query != query.trim() {
                    self.control(
                        Control::SearchFiles {
                            query: query.clone(),
                            refresh,
                        },
                        ctx,
                    );
                }
            } else if !self.file_search.query.is_empty() {
                self.cancel_file_search();
            }
            ctx.data_mut(|d| {
                d.insert_temp(search_id, open);
                d.insert_temp(query_id, if open { query } else { String::new() });
                d.insert_temp(filter_id, if open { filter } else { 0 });
                d.insert_temp(selection_id, if open { selected } else { 0 });
                if !open {
                    d.insert_temp(Id::new("palette-initial-focus"), false);
                    d.remove::<[f32; 2]>(Id::new("universal-search-position"));
                    d.remove::<[f32; 2]>(Id::new("universal-search-size"));
                }
            });
            if let Some(tab) = setting_target {
                self.open_panel(true);
                self.settings_tab = tab;
                controls::route_settings_search(ctx, tab, &route_query);
            }
            if let Some(command) = chosen {
                self.control(command, ctx);
            }
        }
    }
}
struct SearchPalette {
    background: Color32,
    surface: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
}

impl SearchPalette {
    fn new(light: bool) -> Self {
        let rgb = Color32::from_rgb;
        if light {
            Self {
                background: rgb(246, 247, 249),
                surface: rgb(255, 255, 255),
                border: rgb(221, 224, 230),
                text: rgb(27, 30, 36),
                muted: rgb(100, 107, 120),
                accent: rgb(47, 111, 228),
            }
        } else {
            Self {
                background: rgb(20, 22, 27),
                surface: rgb(30, 33, 40),
                border: rgb(48, 52, 62),
                text: rgb(237, 239, 244),
                muted: rgb(148, 155, 170),
                accent: rgb(68, 126, 240),
            }
        }
    }
}

// A left-aligned result: initial tile, title and one line of detail.
fn search_row(
    ui: &mut eframe::egui::Ui,
    palette: &SearchPalette,
    name: &str,
    detail: &str,
    selected: bool,
    icon: Option<&TextureHandle>,
) -> eframe::egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            true,
            selected,
            format!("{name}, {detail}"),
        )
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 10.0, palette.accent.gamma_multiply(0.22));
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.left(), rect.top() + 14.0),
                vec2(3.0, rect.height() - 28.0),
            ),
            2.0,
            palette.accent,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, 10.0, palette.surface);
    }
    let tile = Rect::from_center_size(pos2(rect.left() + 32.0, rect.center().y), vec2(34.0, 34.0));
    painter.rect_filled(
        tile,
        9.0,
        if selected {
            palette.accent
        } else {
            palette.border
        },
    );
    if let Some(icon) = icon {
        painter.image(
            icon.id(),
            tile.shrink(2.0),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let outline = if selected {
            Color32::WHITE
        } else {
            palette.text
        };
        let symbol = tile.shrink(9.0);
        painter.rect_stroke(symbol, 3.0, Stroke::new(1.2_f32, outline));
        painter.line_segment(
            [
                symbol.left_top() + vec2(1.0, 4.0),
                symbol.right_top() + vec2(-1.0, 4.0),
            ],
            Stroke::new(1.2_f32, outline),
        );
    }
    let width = (rect.width() - 72.0).max(0.0);
    for (value, size, color, top) in [
        (name, 15.0, palette.text, 9.0),
        (detail, 12.0, palette.muted, 30.0),
    ] {
        let mut job =
            LayoutJob::simple_singleline(value.to_owned(), FontId::proportional(size), color);
        job.wrap = TextWrapping::truncate_at_width(width);
        let galley = painter.layout_job(job);
        painter.galley(pos2(rect.left() + 60.0, rect.top() + top), galley, color);
    }
    response
}

// Recomputed on normal UI frames, including after resume or clock changes.
fn until_local_midnight(hour: u16, minute: u16, second: u16, millis: u16) -> std::time::Duration {
    let elapsed = ((u64::from(hour) * 60 + u64::from(minute)) * 60 + u64::from(second)) * 1000
        + u64::from(millis);
    std::time::Duration::from_millis(86_400_000u64.saturating_sub(elapsed).max(1))
}

#[cfg(test)]
#[test]
fn midnight_refresh_delay() {
    assert_eq!(until_local_midnight(0, 0, 0, 0).as_secs(), 86_400);
    assert_eq!(until_local_midnight(12, 0, 0, 0).as_secs(), 43_200);
    assert_eq!(until_local_midnight(23, 59, 59, 999).as_millis(), 1);
}

fn month_days(year: i32, month: i32) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn weekday(year: i32, month: i32) -> i32 {
    let y = year - if month < 3 { 1 } else { 0 };
    let offsets = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    (y + y / 4 - y / 100 + y / 400 + offsets[(month - 1) as usize] + 1) % 7
}
// US holidays and common observances; actual dates, not substitute days off.
fn calendar_holidays(year: i32, month: i32, day: i32) -> Vec<&'static str> {
    let mut result = Vec::new();
    let dow = (weekday(year, month) + day - 1) % 7;
    let fixed = match (month, day) {
        (1, 1) => Some("New Year's Day"),
        (2, 14) => Some("Valentine's Day"),
        (3, 17) => Some("St. Patrick's Day"),
        (6, 19) if year >= 2021 => Some("Juneteenth"),
        (7, 4) => Some("Independence Day"),
        (10, 31) => Some("Halloween"),
        (11, 11) => Some("Veterans Day"),
        (12, 24) => Some("Christmas Eve"),
        (12, 25) => Some("Christmas Day"),
        (12, 31) => Some("New Year's Eve"),
        _ => None,
    };
    if let Some(name) = fixed {
        result.push(name);
    }
    let floating = match (month, dow, day) {
        (1, 1, 15..=21) => Some("Martin Luther King Jr. Day"),
        (2, 1, 15..=21) => Some("Presidents' Day"),
        (5, 0, 8..=14) => Some("Mother's Day"),
        (5, 1, 25..=31) => Some("Memorial Day"),
        (6, 0, 15..=21) => Some("Father's Day"),
        (9, 1, 1..=7) => Some("Labor Day"),
        (10, 1, 8..=14) => Some("Columbus Day"),
        (11, 4, 22..=28) => Some("Thanksgiving"),
        _ => None,
    };
    if let Some(name) = floating {
        result.push(name);
    }
    // Gregorian Easter (Meeus/Jones/Butcher).
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let n = h + l - 7 * ((a + 11 * h + 22 * l) / 451) + 114;
    if (month, day) == (n / 31, n % 31 + 1) {
        result.push("Easter Sunday");
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_dates() {
        assert_eq!(month_days(2000, 2), 29);
        assert_eq!(month_days(1900, 2), 28);
        assert_eq!(weekday(2026, 12), 2);
        assert!(calendar_holidays(2026, 12, 25).contains(&"Christmas Day"));
        assert!(calendar_holidays(2026, 11, 26).contains(&"Thanksgiving"));
        assert!(calendar_holidays(2026, 4, 5).contains(&"Easter Sunday"));
        assert!(calendar_holidays(2027, 3, 28).contains(&"Easter Sunday"));
    }
}
