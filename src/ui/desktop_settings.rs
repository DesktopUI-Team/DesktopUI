//! Desktop & Dock settings and live appearance preview.
use super::*;

/// Reset only the appearance-related fields, leaving everything else intact.
pub(super) fn reset_appearance(next: &mut Settings) {
    let d = Settings::default();
    next.theme = d.theme;
    next.top_bar_enabled = d.top_bar_enabled;
    next.top_bar_native_beta = d.top_bar_native_beta;
    next.top_bar_desktop_only = d.top_bar_desktop_only;
    next.top_bar_file = d.top_bar_file;
    next.top_bar_media = d.top_bar_media;
    next.media_on_topbar = d.media_on_topbar;
    next.top_bar_wifi = d.top_bar_wifi;
    next.top_bar_battery = d.top_bar_battery;
    next.top_bar_battery_percent = d.top_bar_battery_percent;
    next.top_bar_battery_percent_inside = d.top_bar_battery_percent_inside;
    next.top_bar_search = d.top_bar_search;
    next.top_bar_date = d.top_bar_date;
    next.top_bar_all_displays = d.top_bar_all_displays;
    next.top_bar_fullscreen = d.top_bar_fullscreen;
    next.notch_idle_width = d.notch_idle_width;
    next.notch_height = d.notch_height;
    next.notch_music_expansion = d.notch_music_expansion;
    next.notch_hover_expand = d.notch_hover_expand;
    next.notch_motion = d.notch_motion;
    next.notch_speed = d.notch_speed;
    next.notch_background = d.notch_background;
    next.notch_accent = d.notch_accent;
    next.notch_opacity = d.notch_opacity;
    next.notch_blur = d.notch_blur;
    next.notch_idle = d.notch_idle;
    next.notch_charging = d.notch_charging;
    next.notch_timer = d.notch_timer;
    next.notch_volume = d.notch_volume;
    next.notch_artwork = d.notch_artwork;
    next.notch_artist = d.notch_artist;
    next.notch_pause_button = d.notch_pause_button;
    next.hub_tile_order = d.hub_tile_order.clone();
    next.hub_hidden_tiles = d.hub_hidden_tiles.clone();
    next.hub_opacity = d.hub_opacity;
    next.hub_blur = d.hub_blur;
    next.hub_match_notch = d.hub_match_notch;
    next.hub_background = d.hub_background;
    next.hub_tile = d.hub_tile;
    next.hub_accent = d.hub_accent;
    next.icon_size = d.icon_size;
    next.icon_shape = d.icon_shape;
    next.dock_size = d.dock_size;
    next.dock_roundness = d.dock_roundness;
    next.icon_spacing = d.icon_spacing;
    next.magnification = d.magnification;
    next.magnification_radius = d.magnification_radius;
    next.smooth_dock_resize = d.smooth_dock_resize;
    next.smooth_app_focus = d.smooth_app_focus;
    next.dock_shadow = d.dock_shadow;
    next.dock_glass_blur = d.dock_glass_blur;
    next.glass_transparency = d.glass_transparency;
    next.drag_to_remove = d.drag_to_remove;
    next.drag_remove_distance = d.drag_remove_distance;
    next.resize_from_dock = d.resize_from_dock;
    next.recent_app_limit = d.recent_app_limit;
    next.folder_stack_fan = d.folder_stack_fan;
    next.animated_stacks = d.animated_stacks;
    next.reveal_sensitivity = d.reveal_sensitivity;
    next.foreground_only_hide = d.foreground_only_hide;
    next.cursor_display_only = d.cursor_display_only;
    next.quiet_fullscreen = d.quiet_fullscreen;
    next.recent_jump_lists = d.recent_jump_lists;
    next.desktop_reveal_action = d.desktop_reveal_action;
    next.focus_indicator = d.focus_indicator;
    next.dock_margin = d.dock_margin;
    next.glass_highlights = d.glass_highlights;
    next.glass_depth = d.glass_depth;
    next.system_accent_glass = d.system_accent_glass;
    next.dynamic_transparency = d.dynamic_transparency;
    next.tooltip_size = d.tooltip_size;
    next.tooltip_opacity = d.tooltip_opacity;
    next.animate_tooltips = d.animate_tooltips;
    next.elastic_magnification = d.elastic_magnification;
    next.animate_icon_entrance = d.animate_icon_entrance;
    next.animate_icon_exit = d.animate_icon_exit;
    next.smooth_icon_positions = d.smooth_icon_positions;
    next.animate_reveal = d.animate_reveal;
    next.scroll_switch_windows = d.scroll_switch_windows;
    next.context_window_actions = d.context_window_actions;
    next.middle_click_launch = d.middle_click_launch;
    next.shift_click_launch = d.shift_click_launch;
    next.temporary_pins_enabled = d.temporary_pins_enabled;
    next.undo_unpin = d.undo_unpin;
    next.show_frequent_apps = d.show_frequent_apps;
    next.file_drop_focus = d.file_drop_focus;
    next.launcher_settings_search = d.launcher_settings_search;
    next.launcher_windows_settings_search = d.launcher_windows_settings_search;
    next.launcher_recent_first = d.launcher_recent_first;
    next.focus_profile = d.focus_profile;
    next.task_view_action = d.task_view_action;
    next.frame_rate_limit = d.frame_rate_limit;
    next.adaptive_rendering = d.adaptive_rendering;
    next.adaptive_effects = d.adaptive_effects;
    next.indicator_motion = d.indicator_motion;
    next.badge_motion = d.badge_motion;
    next.magnification_curve = d.magnification_curve;
    next.icon_shadows = d.icon_shadows;
    next.directional_glass = d.directional_glass;
    next.smart_separators = d.smart_separators;
    next.minimized_window_limit = d.minimized_window_limit;
    next.minimized_window_tiles = d.minimized_window_tiles;
    next.stack_sort = d.stack_sort;
    next.stack_columns = d.stack_columns;
    next.stack_icons = d.stack_icons;
    next.stack_drop_copy = d.stack_drop_copy;
    next.downloads_stack = d.downloads_stack;
    next.restore_group_actions = d.restore_group_actions;
    next.workspace_menu = d.workspace_menu;
    next.window_placement_actions = d.window_placement_actions;
    next.startup_app_actions = d.startup_app_actions;
    next.launcher_group_sources = d.launcher_group_sources;
    next.remember_running_order = d.remember_running_order;
    next.remembered_running_order.clear();

    next.opacity = d.opacity;
    next.liquid_glass = d.liquid_glass;
    next.control_center_blur = d.control_center_blur;
    next.dock_style = d.dock_style;
    next.dock_show_settings_app = d.dock_show_settings_app;
    next.dock_window_counts = d.dock_window_counts;
    next.classic_reflections = d.classic_reflections;
    next.launch_bounce = d.launch_bounce;
    next.live_previews = d.live_previews;
    next.animations = d.animations;
    next.low_resource_mode = d.low_resource_mode;
    next.performance_profile = d.performance_profile;
    next.suspend_inactive_displays = d.suspend_inactive_displays;
    next.compact_rendering = d.compact_rendering;
    next.show_running = d.show_running;
    next.show_tooltips = d.show_tooltips;
    next.show_clock = d.show_clock;
    next.clock_24h = d.clock_24h;
    next.show_widgets = d.show_widgets;
    next.show_media = d.show_media;
    next.adaptive_glass = d.adaptive_glass;
    next.custom_tint = d.custom_tint;
    next.tint = d.tint;
    next.tint_control_center = d.tint_control_center;
    next.indicator_style = d.indicator_style;
    next.animation_speed = d.animation_speed;
    next.animation_profile = d.animation_profile;
    next.classic_settings_ui = d.classic_settings_ui;
    next.reduced_motion = d.reduced_motion;
    next.follow_windows_motion = d.follow_windows_motion;
    next.battery_saver_mode = d.battery_saver_mode;
    next.show_recent_apps = d.show_recent_apps;
    next.folder_stacks = d.folder_stacks;
    next.folder_stack_list = d.folder_stack_list;
    next.spring_loaded_folders = d.spring_loaded_folders;
    next.show_recycle_bin = d.show_recycle_bin;
    next.show_minimized_windows = d.show_minimized_windows;
    next.show_separators = d.show_separators;
    next.task_view_button = d.task_view_button;
    next.application_overview = d.application_overview;
    next.double_click_minimize = d.double_click_minimize;
    next.minimize_feedback = d.minimize_feedback;
    next.window_motion_style = d.window_motion_style;
    next.replace_native_window_animation = d.replace_native_window_animation;
    next.quick_calculator = d.quick_calculator;
    next.quick_commands = d.quick_commands;
    next.recent_documents = d.recent_documents;
    next.dock_display_count = d.dock_display_count;
    next.extra_displays = d.extra_displays;
    next.extra_display_profiles = d.extra_display_profiles;
    next.per_display_windows = d.per_display_windows;
    next.app_rules = d.app_rules;
    next.custom_indicator_color = d.custom_indicator_color;
    next.indicator_color = d.indicator_color;
    next.dedicated_tray = d.dedicated_tray;
    next.current_desktop_only = d.current_desktop_only;
    next.gaming_optimization = d.gaming_optimization;
    next.preview_delay_ms = d.preview_delay_ms;
    next.launcher_default_filter = d.launcher_default_filter;
    next.recent_document_limit = d.recent_document_limit;
    next.ensure_dock_fit();
}

/// A lightweight, local illustration rather than a desktop capture. Use the
/// draft values so it updates during slider drags, without creating windows.
pub(super) fn dock_appearance_preview(ui: &mut Ui, p: Palette, settings: &Settings) {
    ui.label(RichText::new("Live dock preview").strong().color(p.text));
    let light = match settings.theme {
        Theme::Light => true,
        Theme::Dark => false,
        Theme::System => quick_light(p),
    };
    let palette = Palette::new(light);
    let vertical = settings.dock_edge.vertical();
    let (scene, _) = ui.allocate_exact_size(
        vec2(
            ui.available_width().max(1.0),
            if vertical { 220.0 } else { 138.0 },
        ),
        Sense::hover(),
    );
    let painter = ui.painter().with_clip_rect(scene);
    let backdrop = if light {
        Color32::from_rgb(211, 226, 244)
    } else {
        Color32::from_rgb(30, 49, 73)
    };
    painter.rect_filled(scene, 12.0, backdrop);
    // Abstract desktop colors behind the translucent dock, not captured wallpaper.
    painter.circle_filled(
        scene.left_top() + vec2(scene.width() * 0.23, 18.0),
        70.0,
        if light {
            Color32::from_rgb(182, 208, 238)
        } else {
            Color32::from_rgb(47, 77, 109)
        },
    );
    let along = if vertical {
        scene.height()
    } else {
        scene.width()
    };
    let across = if vertical {
        scene.width()
    } else {
        scene.height()
    };
    let size = settings.icon_size.max(1.0);
    let magnified = size * settings.magnification;
    let length = size * 2.0 + magnified + settings.icon_spacing * 2.0 + 18.0;
    let thickness = settings.dock_size.max(size + 12.0);
    let envelope = thickness + (magnified - size).max(0.0);
    let scale = ((along - 16.0) / length)
        .min((across - 16.0) / envelope)
        .min(1.0)
        .max(0.01);
    let (length, thickness) = (length * scale, thickness * scale);
    let dock_size = if vertical {
        vec2(thickness, length)
    } else {
        vec2(length, thickness)
    };
    let center = match settings.dock_edge {
        DockEdge::Top => pos2(scene.center().x, scene.top() + thickness / 2.0 + 8.0),
        DockEdge::Bottom => pos2(scene.center().x, scene.bottom() - thickness / 2.0 - 8.0),
        DockEdge::Left => pos2(scene.left() + thickness / 2.0 + 8.0, scene.center().y),
        DockEdge::Right => pos2(scene.right() - thickness / 2.0 - 8.0, scene.center().y),
    };
    let dock = Rect::from_center_size(center, dock_size);
    let radius = crate::geometry::dock_corner_radius(dock, settings.effective_roundness());
    let base = if settings.custom_tint {
        Color32::from_rgb(settings.tint[0], settings.tint[1], settings.tint[2])
    } else if settings.dock_style == DockStyle::Retro {
        if light {
            Color32::from_rgb(210, 214, 220)
        } else {
            Color32::from_rgb(53, 58, 65)
        }
    } else if settings.effective_glass() {
        let [r, g, b] = crate::dock_features::glass_base(light);
        Color32::from_rgb(r, g, b)
    } else {
        let [r, g, b] = dock_base_rgb(light, settings.dock_style);
        Color32::from_rgb(r, g, b)
    };
    let studio = settings.dock_style == DockStyle::Modern;
    // Keep the preview's opacity calculation consistent with the real dock.
    // glass_alpha already includes settings.opacity; do not multiply twice.
    let alpha = if settings.effective_glass() {
        crate::dock_features::glass_alpha(
            settings.opacity,
            settings.glass_transparency,
            settings.dock_glass_blur && !settings.low_resource_mode,
        )
        .round()
        .clamp(0.0, 255.0) as u8
    } else if studio {
        studio_tint_alpha(settings.opacity)
    } else {
        (f32::from(settings.opacity) * 2.55)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    if studio {
        paint_studio_dock(
            &painter,
            dock,
            radius,
            Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha),
            light,
        );
    } else {
        painter.rect_filled(
            dock,
            radius,
            Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha),
        );
        painter.rect_stroke(
            dock,
            radius,
            Stroke::new(
                1.0_f32,
                if settings.effective_glass() {
                    Color32::from_white_alpha(170)
                } else {
                    palette.border
                },
            ),
        );
    }
    if settings.effective_glass() {
        glass_surface(
            &painter,
            dock,
            radius,
            light,
            settings.glass_highlights,
            settings.glass_depth,
            vertical,
        );
    }
    let gap = settings.icon_spacing * scale;
    let mut cursor = -length / 2.0 + 9.0 * scale;
    for (i, icon) in [Icon::Sliders, Icon::Gear, Icon::Sun]
        .into_iter()
        .enumerate()
    {
        let side = if i == 1 {
            magnified * scale
        } else {
            size * scale
        };
        let at = cursor + side / 2.0;
        let zoom_offset = (side - size * scale).max(0.0) / 2.0;
        let inward = match settings.dock_edge {
            DockEdge::Top => vec2(0.0, zoom_offset),
            DockEdge::Bottom => vec2(0.0, -zoom_offset),
            DockEdge::Left => vec2(zoom_offset, 0.0),
            DockEdge::Right => vec2(-zoom_offset, 0.0),
        };
        let c = center
            + if vertical {
                vec2(0.0, at)
            } else {
                vec2(at, 0.0)
            }
            + inward;
        let tile = Rect::from_center_size(c, vec2(side, side));
        if i == 0 && studio {
            studio_launcher(&painter, tile, light, false);
        } else if i == 2 && settings.dock_show_settings_app {
            let artwork = icon_tile(&painter, tile, settings.icon_shape, light, 1.0);
            settings_app_icon(&painter, artwork, light, IconShape::Native);
        } else {
            let fill = if i == 0 {
                Color32::from_rgb(56, 117, 194)
            } else {
                Color32::from_rgb(38, 139, 122)
            };
            painter.rect_filled(tile, settings.icon_shape.radius(side), fill);
            if side >= 23.0 {
                glyph(&painter, c, icon, Color32::WHITE);
            }
        }
        cursor += side + gap;
        if i == 1 && settings.indicator_style != crate::settings::IndicatorStyle::None {
            let dot = match settings.dock_edge {
                DockEdge::Top => pos2(c.x, dock.top() + 3.0),
                DockEdge::Bottom => pos2(c.x, dock.bottom() - 3.0),
                DockEdge::Left => pos2(dock.left() + 3.0, c.y),
                DockEdge::Right => pos2(dock.right() - 3.0, c.y),
            };
            use crate::settings::IndicatorStyle;
            let indicator = if settings.custom_indicator_color {
                let [r, g, b] = settings.indicator_color;
                Color32::from_rgb(r, g, b)
            } else {
                palette.accent
            };
            match settings.indicator_style {
                IndicatorStyle::Automatic if studio => {
                    studio_running_marker(&painter, dot, vertical, 1.0, palette.text, 1.0);
                }
                IndicatorStyle::Bars => {
                    let size = if vertical {
                        vec2(3.0, 12.0)
                    } else {
                        vec2(12.0, 3.0)
                    };
                    painter.rect_filled(Rect::from_center_size(dot, size), 1.5, indicator);
                }
                IndicatorStyle::Glow => {
                    painter.circle_filled(dot, 6.0, indicator.gamma_multiply(0.3));
                    painter.circle_filled(dot, 2.5, indicator);
                }
                _ => {
                    painter.circle_filled(dot, 2.0, indicator);
                }
            }
        }
    }
    msg(
        ui,
        p,
        "Illustrative preview · desktop blur and running apps may differ.",
    );
}

pub(super) fn appearance_tab(
    ui: &mut Ui,
    p: Palette,
    next: &mut Settings,
    monitors: usize,
    out: &mut Vec<Command>,
) {
    let page = section_navigation(
        ui,
        p,
        SettingsTab::Appearance,
        catalog::DESKTOP,
        settings_motion_enabled(next),
    );
    match page {
        DesktopPage::Home => {}
        DesktopPage::Topbar => topbar_preferences(ui, p, next),
        DesktopPage::Widgets => {
            settings_card(ui, p, "TopBar widgets", |ui| {
                msg(ui, p, "Choose what appears in your TopBar. Items automatically fit the available space.");
                settings_detail_switch(
                    ui,
                    p,
                    &mut next.widget_clock,
                    "Date & Time",
                    "Show the local date and time.",
                    None,
                );
                settings_detail_switch(
                    ui,
                    p,
                    &mut next.widget_battery,
                    "Battery",
                    "Show battery and charging status.",
                    None,
                );
                if settings_detail_switch(
                    ui,
                    p,
                    &mut next.widget_media,
                    "Now Playing",
                    "Show the real track and cover in the centered notch. Click the notch to open playback controls.",
                    None,
                )
                .changed()
                    && next.widget_media
                {
                    next.media_on_topbar = true;
                    next.top_bar_media = true;
                    next.show_media = true;
                }
                settings_detail_switch(
                    ui,
                    p,
                    &mut next.widget_timer,
                    "Focus Timer",
                    "Start a countdown from the Activity Hub Control Center or here. No online service is used.",
                    None,
                );
                if next.widget_timer && ui.button("Open Focus Timer").clicked() {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(Id::new("focus-timer-open"), true));
                }
                settings_detail_switch(
                    ui,
                    p,
                    &mut next.widget_calendar,
                    "CalenderUI",
                    "Open your calendar, notes and reminders from TopBar.",
                    None,
                );
                settings_detail_switch(
                    ui,
                    p,
                    &mut next.show_widgets,
                    "Windows Widgets",
                    "Open the native Windows Widgets panel.",
                    None,
                );
                if !next.top_bar_enabled {
                    msg(ui, p, "Enable TopBar to display these widgets.");
                }
            });
            settings_card(ui, p, "System resources", |ui| {
                let (cpu, ram) = crate::platform::process_metrics::system_usage();
                ui.label(
                    cpu.map(|v| format!("System CPU: {v:.1}%"))
                        .unwrap_or_else(|| "System CPU: waiting for a valid sample".into()),
                );
                ui.label(
                    ram.map(|(used, total)| {
                        format!(
                            "Physical memory: {:.1} / {:.1} GiB",
                            used as f64 / 1073741824.0,
                            total as f64 / 1073741824.0
                        )
                    })
                    .unwrap_or_else(|| "Physical memory: unavailable".into()),
                );
                msg(ui, p, "Live system-wide readings refresh every two seconds while this page is visible. No dedicated background worker is started.");
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(2));
            });
        }
        DesktopPage::Personalization => {
            settings_card(ui, p, "", |ui| dock_appearance_preview(ui, p, next));
            settings_card(ui, p, "Appearance", |ui| {
                let mut follow = next.theme == Theme::System && next.system_accent_glass;
                if ui
                    .checkbox(&mut follow, "Follow Windows theme and glass accent")
                    .changed()
                {
                    next.theme = if follow { Theme::System } else { Theme::Dark };
                    next.system_accent_glass = follow;
                }
                msg(ui, p, "Glass accent requires a compatible dock style and no custom tint. Theme and accent can also be selected independently.");
                setting_heading(
                    ui,
                    p,
                    &mut next.theme,
                    factory_settings().theme,
                    "Color theme",
                );
                ui.horizontal_wrapped(|ui| {
                    settings_chip_value(ui, p, &mut next.theme, Theme::System, "System");
                    settings_chip_value(ui, p, &mut next.theme, Theme::Light, "Light");
                    settings_chip_value(ui, p, &mut next.theme, Theme::Dark, "Dark");
                });
                ui.spacing_mut().slider_width = (ui.available_width() - 85.0).clamp(72.0, 300.0);
                setting_heading(
                    ui,
                    p,
                    &mut next.dock_style,
                    factory_settings().dock_style,
                    "Dock style",
                );
                ui.horizontal_wrapped(|ui| {
                    settings_chip_value(ui, p, &mut next.dock_style, DockStyle::Modern, "Studio");
                    settings_chip_value(ui, p, &mut next.dock_style, DockStyle::Glass, "Glass");
                    settings_chip_value(ui, p, &mut next.dock_style, DockStyle::Classic, "Classic");
                    settings_chip_value(ui, p, &mut next.dock_style, DockStyle::Retro, "Retro");
                });
                let modern = next.dock_style == DockStyle::Modern;
                msg(ui, p, "Studio uses a slim translucent shelf, fine group dividers and compact running marks. Glass, Classic and Retro remain available.");
                ui.horizontal_wrapped(|ui| {
                    for (label, size, gap, height) in [
                        ("Compact", 36.0_f32, 4.0_f32, 50.0_f32),
                        ("Comfortable", 48.0, 6.0, 62.0),
                        ("Large", 62.0, 8.0, 78.0),
                    ] {
                        if ui.button(label).clicked() {
                            next.icon_size = size;
                            next.icon_spacing = gap;
                            next.dock_size = height;
                            next.ensure_dock_fit();
                        }
                    }
                });
                setting_heading(
                    ui,
                    p,
                    &mut next.opacity,
                    factory_settings().opacity,
                    "Dock opacity",
                );
                ui.add(Slider::new(&mut next.opacity, crate::settings::OPACITY).suffix("%"));
                setting_heading(
                    ui,
                    p,
                    &mut next.dock_shadow,
                    factory_settings().dock_shadow,
                    "Dock shadow",
                );
                ui.add(
                    Slider::new(&mut next.dock_shadow, crate::settings::EFFECT_PERCENT).suffix("%"),
                );
                if modern {
                    resettable_detail_switch(
                        ui,
                        p,
                        &mut next.liquid_glass,
                        factory_settings().liquid_glass,
                        "Glass material",
                        "Enable the optional glass material in Studio.",
                        None,
                    );
                }
                let material = next.effective_glass();
                ui.add_enabled_ui(material, |ui| {
                    resettable_detail_switch(
                        ui,
                        p,
                        &mut next.dock_glass_blur,
                        factory_settings().dock_glass_blur,
                        "Native frosted glass",
                        "Use Windows Acrylic when supported. Disabled under resource pressure.",
                        Some(Icon::Sun),
                    );
                });
                ui.add_enabled_ui(material, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.glass_transparency,
                        factory_settings().glass_transparency,
                        "Glass transparency",
                    );
                    ui.add(
                        Slider::new(
                            &mut next.glass_transparency,
                            crate::settings::EFFECT_PERCENT,
                        )
                        .suffix("%"),
                    );
                });
                CollapsingHeader::new("Advanced appearance").show(ui, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.classic_settings_ui,
                        factory_settings().classic_settings_ui,
                        "Settings layout",
                    );
                    ui.horizontal_wrapped(|ui| {
                        settings_chip_value(ui, p, &mut next.classic_settings_ui, false, "Modern");
                        settings_chip_value(ui, p, &mut next.classic_settings_ui, true, "Classic");
                    });

                    ui.add_enabled_ui(!modern && !next.dock_edge.vertical(), |ui| {
                        resettable_switch(
                            ui,
                            p,
                            &mut next.classic_reflections,
                            factory_settings().classic_reflections,
                            "Legacy dock icon reflections",
                        );
                    });
                    setting_heading(
                        ui,
                        p,
                        &mut next.dock_roundness,
                        factory_settings().dock_roundness,
                        "Corner roundness",
                    );
                    ui.add_enabled(
                        modern,
                        Slider::new(&mut next.dock_roundness, crate::settings::DOCK_ROUNDNESS)
                            .suffix("%"),
                    );
                });
            });
            if next.effective_glass() {
                settings_card(ui, p, "Glass material details", |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.glass_highlights,
                        factory_settings().glass_highlights,
                        "Edge highlights",
                    );
                    ui.add(
                        Slider::new(&mut next.glass_highlights, crate::settings::EFFECT_PERCENT)
                            .suffix("%"),
                    );
                    setting_heading(
                        ui,
                        p,
                        &mut next.glass_depth,
                        factory_settings().glass_depth,
                        "Optical depth",
                    );
                    ui.add(
                        Slider::new(&mut next.glass_depth, crate::settings::EFFECT_PERCENT)
                            .suffix("%"),
                    );
                    resettable_detail_switch(ui, p, &mut next.system_accent_glass, false, "Follow Windows accent", "Uses the system glass color, including wallpaper-based accent when Windows is configured that way.", None);
                    resettable_switch(
                        ui,
                        p,
                        &mut next.dynamic_transparency,
                        true,
                        "Adjust transparency behind windows",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.directional_glass,
                        false,
                        "Cursor-responsive glass highlights",
                    );
                });
            }
        }
        DesktopPage::Layouts => {
            settings_card(ui, p, "Desktop layout presets", |ui| {
                msg(ui, p, "Presets change appearance and motion only; pinned apps and Windows integration permissions are preserved.");
                for (name, style, motion, low, media) in [
                    ("Studio", DockStyle::Modern, true, false, true),
                    ("Classic", DockStyle::Classic, true, false, true),
                    ("Minimal", DockStyle::Modern, false, false, false),
                    ("Productivity", DockStyle::Glass, true, false, true),
                    ("Gaming", DockStyle::Modern, false, true, false),
                ] {
                    if ui.button(name).clicked() {
                        next.dock_style = style;
                        next.animations = motion;
                        next.low_resource_mode = low;
                        next.show_media = media;
                    }
                }
            });
            settings_card(ui, p, "Appearance presets", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Slim shelf").clicked() {
                        next.dock_style = DockStyle::Modern;
                        next.liquid_glass = false;
                        next.custom_tint = false;
                        next.icon_shape = IconShape::Native;
                        next.icon_size = 48.0;
                        next.dock_size = 60.0;
                        next.icon_spacing = 7.0;
                        next.dock_margin = 4.0;
                        next.dock_roundness = 28;
                        next.dock_shadow = 24;
                        next.opacity = 84;
                        next.indicator_style = crate::settings::IndicatorStyle::Automatic;
                        next.ensure_dock_fit();
                    }
                    if ui.button("Clear glass").clicked() {
                        next.dock_style = DockStyle::Glass;
                        next.liquid_glass = true;
                        next.dock_glass_blur = true;
                        next.glass_transparency = 82;
                        next.glass_highlights = 80;
                        next.glass_depth = 58;
                        next.custom_tint = false;
                    }
                    if ui.button("Soft glass").clicked() {
                        next.dock_style = DockStyle::Modern;
                        next.liquid_glass = true;
                        next.dock_glass_blur = true;
                        next.glass_transparency = 45;
                        next.glass_highlights = 58;
                        next.glass_depth = 78;
                    }
                    if ui.button("Solid").clicked() {
                        next.dock_style = DockStyle::Modern;
                        next.liquid_glass = false;
                        next.opacity = 100;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Save current appearance").clicked() {
                        next.saved_appearance =
                            Some(crate::settings::AppearancePreset::capture(next));
                    }
                    if ui
                        .add_enabled(
                            next.saved_appearance.is_some(),
                            Button::new("Restore saved appearance"),
                        )
                        .clicked()
                    {
                        if let Some(saved) = next.saved_appearance.clone() {
                            saved.apply(next);
                        }
                    }
                    if ui
                        .add_enabled(next.saved_appearance.is_some(), Button::new("Forget saved"))
                        .clicked()
                    {
                        next.saved_appearance = None;
                    }
                });
            });
            settings_card(ui, p, "", |ui| dock_appearance_preview(ui, p, next));
            settings_card(ui, p, "Dock separators", |ui| {
                separator_preferences(ui, p, next)
            });
        }
        DesktopPage::DockIcons => {
            settings_card(ui, p, "Dock contents", |ui| {
                resettable_detail_switch(ui, p, &mut next.dock_show_settings_app, true,
                    "Settings shortcut", "Keep Settings in the utilities group. An open Settings window remains visible even when its shortcut is hidden.", None);
                resettable_detail_switch(ui, p, &mut next.dock_window_counts, false,
                    "Window count badges", "Show a count on apps with several windows. Running dots and notification badges remain independent.", None);
                msg(ui, p, "The launcher opens your apps on the left; Settings and Calendar join system utilities after the app group.");
            });
            settings_card(ui, p, "Icon shape and proportions", |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 85.0).clamp(72.0, 300.0);
                setting_heading(
                    ui,
                    p,
                    &mut next.icon_shape,
                    factory_settings().icon_shape,
                    "Icon shape",
                );
                ui.horizontal_wrapped(|ui| {
                    for shape in IconShape::ALL {
                        settings_chip_value(ui, p, &mut next.icon_shape, shape, shape.label());
                    }
                });
                ui.separator();
                setting_heading(
                    ui,
                    p,
                    &mut next.icon_size,
                    factory_settings().icon_size,
                    "Icon size",
                );
                ui.add(
                    Slider::new(&mut next.icon_size, crate::settings::ICON_SIZE)
                        .integer()
                        .suffix(" px"),
                );
                next.ensure_dock_fit();
                let minimum_height = next.minimum_dock_height();
                setting_heading(
                    ui,
                    p,
                    &mut next.dock_size,
                    factory_settings().dock_size.max(minimum_height),
                    "Dock height",
                );
                ui.add(
                    Slider::new(&mut next.dock_size, minimum_height..=99.0)
                        .integer()
                        .suffix(" px"),
                );
                msg(ui, p, "The dock stays tall enough to fit its icons.");
                if ui.button("Fit dock to icons").clicked() {
                    next.dock_size = 40.0_f32.max(minimum_height);
                }
                setting_heading(
                    ui,
                    p,
                    &mut next.icon_spacing,
                    factory_settings().icon_spacing,
                    "Icon spacing",
                );
                ui.add(
                    Slider::new(&mut next.icon_spacing, crate::settings::ICON_SPACING)
                        .integer()
                        .suffix(" px"),
                );
                setting_heading(
                    ui,
                    p,
                    &mut next.magnification,
                    factory_settings().magnification,
                    "Hover magnification",
                );
                ui.add(
                    Slider::new(&mut next.magnification, crate::settings::MAGNIFICATION)
                        .step_by(0.05)
                        .max_decimals(2)
                        .suffix("×"),
                );
            });
            settings_card(ui, p, "Icon behavior", |ui| {
                setting_heading(
                    ui,
                    p,
                    &mut next.magnification_radius,
                    factory_settings().magnification_radius,
                    "Magnification radius",
                );
                ui.add(
                    Slider::new(
                        &mut next.magnification_radius,
                        crate::settings::MAGNIFICATION_RADIUS,
                    )
                    .step_by(0.1)
                    .suffix(" icons"),
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.focus_indicator,
                    factory_settings().focus_indicator,
                    "Highlight focused application",
                );
                resettable_detail_switch(ui, p, &mut next.resize_from_dock, factory_settings().resize_from_dock,
                    "Resize directly from dock", "Drag the divider beside the status controls to resize icons and dock thickness.", Some(Icon::Sliders));
                resettable_detail_switch(ui, p, &mut next.drag_to_remove, factory_settings().drag_to_remove,
                    "Drag to unpin", "Drag a pinned app away from the dock to remove its shortcut. The app is not uninstalled.", None);
                ui.add_enabled_ui(next.drag_to_remove, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.drag_remove_distance,
                        factory_settings().drag_remove_distance,
                        "Unpin distance",
                    );
                    ui.add(
                        Slider::new(
                            &mut next.drag_remove_distance,
                            crate::settings::DRAG_REMOVE_DISTANCE,
                        )
                        .step_by(0.1)
                        .suffix(" icons"),
                    );
                });
            });
        }
        DesktopPage::IconAppearance => {
            settings_card(ui, p, "Colors and indicators", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.custom_tint,
                    factory_settings().custom_tint,
                    "Custom dock tint",
                );
                ui.add_enabled_ui(next.custom_tint, |ui| {
                    setting_heading(ui, p, &mut next.tint, factory_settings().tint, "Tint color");
                    ui.color_edit_button_srgb(&mut next.tint);
                });
                setting_heading(
                    ui,
                    p,
                    &mut next.indicator_style,
                    factory_settings().indicator_style,
                    "Running indicator",
                );
                ui.horizontal_wrapped(|ui| {
                    use crate::settings::IndicatorStyle::*;
                    for (style, label) in [
                        (Automatic, "Auto"),
                        (Dots, "Dots"),
                        (Bars, "Bars"),
                        (Glow, "Glow"),
                        (None, "None"),
                    ] {
                        settings_chip_value(ui, p, &mut next.indicator_style, style, label);
                    }
                });
                resettable_switch(
                    ui,
                    p,
                    &mut next.custom_indicator_color,
                    factory_settings().custom_indicator_color,
                    "Custom running indicator color",
                );
                ui.add_enabled_ui(next.custom_indicator_color, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.indicator_color,
                        factory_settings().indicator_color,
                        "Indicator color",
                    );
                    ui.color_edit_button_srgb(&mut next.indicator_color);
                });
            });
            settings_card(ui, p, "Icon labels and gestures", |ui| {
                setting_heading(
                    ui,
                    p,
                    &mut next.tooltip_size,
                    factory_settings().tooltip_size,
                    "Tooltip text size",
                );
                ui.add(
                    Slider::new(&mut next.tooltip_size, crate::settings::TOOLTIP_SIZE)
                        .suffix(" pt"),
                );
                setting_heading(
                    ui,
                    p,
                    &mut next.tooltip_opacity,
                    factory_settings().tooltip_opacity,
                    "Tooltip opacity",
                );
                ui.add(
                    Slider::new(&mut next.tooltip_opacity, crate::settings::OPACITY).suffix("%"),
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.middle_click_launch,
                    true,
                    "Middle-click opens another instance",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.shift_click_launch,
                    true,
                    "Shift-click opens another instance",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.scroll_switch_windows,
                    false,
                    "Scroll over app to cycle windows",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.context_window_actions,
                    true,
                    "Minimize application and other windows from app menu",
                );
            });
            settings_card(ui, p, "Icon appearance", |ui| {
                resettable_switch(ui, p, &mut next.icon_shadows, false, "Soft icon shadows");
                setting_heading(
                    ui,
                    p,
                    &mut next.magnification_curve,
                    0,
                    "Magnification falloff",
                );
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [(0, "Natural"), (1, "Soft"), (2, "Focused")] {
                        settings_chip_value(ui, p, &mut next.magnification_curve, id, label);
                    }
                });
            });
            settings_card(ui, p, "Custom app icons", |ui| app_rules(ui, p, next, true));
            settings_card(ui, p, "", |ui| dock_appearance_preview(ui, p, next));
        }
        DesktopPage::Motion => {
            settings_card(ui, p, "Display-aware rendering", |ui| {
                let ceiling = display_frame_ceiling(&display_info(ui.ctx()), next);
                msg(ui, p, &format!("Active dock refresh ceiling: {ceiling} FPS. Uses the slowest active dock display; unknown rates use a conservative 30 FPS."));
                resettable_detail_switch(ui, p, &mut next.adaptive_rendering, true, "Adaptive refresh rate", "Render at the active rate during interaction, and reduce scheduled repaint work when idle.", None);
                let mut automatic = next.frame_rate_limit == 0;
                if ui
                    .checkbox(&mut automatic, "Match display refresh rate")
                    .changed()
                {
                    next.frame_rate_limit = if automatic { 0 } else { ceiling };
                }
                if !automatic {
                    let mut cap = next.frame_rate_limit.min(ceiling).max(1);
                    if ui
                        .add(Slider::new(&mut cap, 1..=ceiling).suffix(" FPS"))
                        .changed()
                    {
                        next.frame_rate_limit = cap;
                    }
                }
                resettable_switch(
                    ui,
                    p,
                    &mut next.adaptive_effects,
                    true,
                    "Adapt effects to hardware and resource pressure",
                );
                msg(ui, p, "On PCs with four or fewer logical processors, adaptive effects simplify shadows, reflections and native dock blur without disabling hover motion. Resource pressure and power-saving reduce the animation frame budget.");
            });
            settings_card(ui, p, "Motion details", |ui| {
                ui.add_enabled_ui(settings_motion_enabled(next), |ui| {
                    resettable_switch(
                        ui,
                        p,
                        &mut next.elastic_magnification,
                        true,
                        "Soft cursor-following magnification",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.animate_icon_entrance,
                        true,
                        "Animate new icons",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.animate_icon_exit,
                        true,
                        "Animate departing icons",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.smooth_icon_positions,
                        true,
                        "Smooth reordering and overflow scrolling",
                    );
                    resettable_switch(ui, p, &mut next.animate_reveal, true, "Animate dock reveal");
                    resettable_switch(ui, p, &mut next.animate_tooltips, true, "Fade icon labels");
                    resettable_switch(
                        ui,
                        p,
                        &mut next.indicator_motion,
                        true,
                        "Animate running and focused indicators",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.badge_motion,
                        true,
                        "Animate new notification badges",
                    );
                });
                setting_heading(ui, p, &mut next.focus_profile, 0, "Focus profile");
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [
                        (0, "Normal"),
                        (1, "Focus"),
                        (2, "Presentation"),
                        (3, "Gaming"),
                    ] {
                        settings_chip_value(ui, p, &mut next.focus_profile, id, label);
                    }
                });
                msg(ui, p, "Focus and Presentation silence dock alerts. Presentation also hides the dock during fullscreen; Gaming reduces dock motion and resource use.");
            });

            settings_card(ui, p, "Performance and animation", |ui| {
                ui.label("Performance profile");
                ComboBox::from_id_salt("performance-profile")
                    .selected_text(next.performance_profile.label())
                    .show_ui(ui, |ui| {
                        for profile in crate::performance::Profile::ALL {
                            ui.selectable_value(
                                &mut next.performance_profile,
                                profile,
                                profile.label(),
                            );
                        }
                    });
                resettable_detail_switch(ui, p, &mut next.suspend_inactive_displays, true,
                    "Suspend inactive displays", "After five minutes, release secondary dock and status-group rendering resources. The notch stays visible. Wake when activity is observed.", Some(Icon::Power));

                resettable_detail_switch(
                    ui, p, &mut next.low_resource_mode, factory_settings().low_resource_mode,
                    "Low-resource mode",
                    "Pause decorative motion, live previews and native acrylic; poll background services less often. Taskbar protection stays enabled.",
                    Some(Icon::Power),
                );
                ui.separator();
                let current = if !next.animations {
                    0u8
                } else if next.reduced_motion {
                    1
                } else {
                    2
                };
                let mut choice = current;
                let defaults = factory_settings();
                let default_choice = if !defaults.animations {
                    0
                } else if defaults.reduced_motion {
                    1
                } else {
                    2
                };
                setting_heading(ui, p, &mut choice, default_choice, "Animation level");
                ui.horizontal_wrapped(|ui| {
                    settings_chip_value(ui, p, &mut choice, 0, "Off");
                    settings_chip_value(ui, p, &mut choice, 1, "Reduced");
                    settings_chip_value(ui, p, &mut choice, 2, "Full");
                });
                if choice != current {
                    next.animations = choice != 0;
                    next.reduced_motion = choice == 1;
                }
                ui.add_enabled_ui(
                    next.animations && !next.reduced_motion && !next.low_resource_mode,
                    |ui| {
                        use crate::settings::AnimationProfile::*;
                        setting_heading(
                            ui,
                            p,
                            &mut next.animation_profile,
                            factory_settings().animation_profile,
                            "Motion profile",
                        );
                        ui.horizontal_wrapped(|ui| {
                            for (profile, name) in [
                                (Fast, "Fast"),
                                (Smooth, "Smooth"),
                                (Playful, "Playful"),
                                (Minimal, "Minimal"),
                            ] {
                                settings_chip_value(
                                    ui,
                                    p,
                                    &mut next.animation_profile,
                                    profile,
                                    name,
                                );
                            }
                        });
                    },
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.live_previews,
                    factory_settings().live_previews,
                    "Live window previews",
                );
                ui.separator();
                resettable_detail_switch(
                    ui,
                    p,
                    &mut next.gaming_optimization,
                    factory_settings().gaming_optimization,
                    "Gaming optimization",
                    "Reduce animation and preview work while a fullscreen application is active.",
                    Some(Icon::Power),
                );
                setting_heading(
                    ui,
                    p,
                    &mut next.preview_delay_ms,
                    factory_settings().preview_delay_ms,
                    "Window preview hover delay",
                );
                ui.add(
                    Slider::new(
                        &mut next.preview_delay_ms,
                        crate::settings::PREVIEW_DELAY_MS,
                    )
                    .suffix(" ms"),
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.quiet_fullscreen,
                    factory_settings().quiet_fullscreen,
                    "Quiet notifications during fullscreen",
                );
                ui.add_enabled_ui(settings_motion_enabled(next), |ui| {
                    resettable_switch(
                        ui,
                        p,
                        &mut next.smooth_dock_resize,
                        factory_settings().smooth_dock_resize,
                        "Animate dock expansion and contraction",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.smooth_app_focus,
                        factory_settings().smooth_app_focus,
                        "Animate application focus changes",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut next.animated_stacks,
                        factory_settings().animated_stacks,
                        "Animate folder stacks",
                    );
                });
                CollapsingHeader::new("Advanced performance").show(ui, |ui| {
                    resettable_switch(
                        ui,
                        p,
                        &mut next.battery_saver_mode,
                        factory_settings().battery_saver_mode,
                        "Reduce motion in Windows battery saver",
                    );
                    ui.add_enabled_ui(settings_motion_enabled(next), |ui| {
                        setting_heading(
                            ui,
                            p,
                            &mut next.animation_speed,
                            factory_settings().animation_speed,
                            "Animation speed",
                        );
                        ui.add(Slider::new(&mut next.animation_speed, 0.5..=2.0).suffix("×"));
                        resettable_switch(
                            ui,
                            p,
                            &mut next.launch_bounce,
                            factory_settings().launch_bounce,
                            "Launch bounce",
                        );
                        resettable_switch(
                            ui,
                            p,
                            &mut next.minimize_feedback,
                            factory_settings().minimize_feedback,
                            "Animate minimizing and restoring windows",
                        );
                        use crate::settings::WindowMotionStyle;
                        setting_heading(ui, p, &mut next.window_motion_style,
                            WindowMotionStyle::Genie, "Window transition style");
                        ui.horizontal_wrapped(|ui| {
                            for (style, label) in [(WindowMotionStyle::Genie, "Genie"),
                                (WindowMotionStyle::Scale, "Scale"), (WindowMotionStyle::Glide, "Glide"),
                                (WindowMotionStyle::Off, "Windows only")] {
                                settings_chip_value(ui, p, &mut next.window_motion_style, style, label);
                            }
                        });
                        msg(ui, p, "Genie tapers the real DWM preview; Scale and Glide use a single lightweight preview. Windows only retains native animation. Unavailable previews release the optional native-animation replacement.");
                    });
                    // Always allow disabling the Windows integration, even if
                    // other motion controls are temporarily unavailable.
                    let can_replace = next.replace_native_window_animation
                        || (next.minimize_feedback && settings_motion_enabled(next)
                            && next.window_motion_style != crate::settings::WindowMotionStyle::Off);
                    ui.add_enabled_ui(can_replace, |ui| {
                        resettable_detail_switch(ui, p, &mut next.replace_native_window_animation, false,
                            "Replace Windows minimize and restore animation",
                            "Temporarily disables the native effect for this Windows session to avoid overlapping animations. Restores the original preference when disabled or DesktopUI exits. Apps without a usable preview may minimize instantly.", None);
                        if next.replace_native_window_animation {
                            msg(ui, p, crate::platform::motion_policy::status_text());
                        }
                    });
                    resettable_switch(
                        ui,
                        p,
                        &mut next.compact_rendering,
                        factory_settings().compact_rendering,
                        "Compact rendering",
                    )
                    .on_hover_text("Reduces GPU work by rendering only the dock and open panel.");
                });
            });
        }
        DesktopPage::Contents => {
            settings_card(ui, p, "Window and workspace actions", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.restore_group_actions,
                    true,
                    "Restore and minimize app windows together",
                );
                resettable_detail_switch(ui,p,&mut next.window_placement_actions,true,"Window placement actions",
                    "Right-click a running app to tile, move, remember or restore its front window. Automatic restoration is separately controlled per app.",None);
                resettable_switch(
                    ui,
                    p,
                    &mut next.workspace_menu,
                    true,
                    "Previous and next virtual desktop in dock menus",
                );
                resettable_detail_switch(ui,p,&mut next.startup_app_actions,false,"Per-app sign-in shortcuts",
                    "Add or remove a DesktopUI-owned Startup shortcut from an app's right-click menu. Turning this menu off does not delete existing shortcuts; remove them first if desired.",None);
                resettable_detail_switch(ui,p,&mut next.remember_running_order,false,"Remember running application order",
                    "Stores app identities and their order locally so returning apps keep a stable position.",None);
                if ui.button("Forget saved running order").clicked() {
                    next.remembered_running_order.clear();
                }

                ui.add_enabled_ui(next.show_minimized_windows, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.minimized_window_limit,
                        8,
                        "Minimized window limit",
                    );
                    ui.add(Slider::new(&mut next.minimized_window_limit, 1..=16));
                    resettable_switch(
                        ui,
                        p,
                        &mut next.minimized_window_tiles,
                        true,
                        "Minimized window tiles",
                    );
                });
            });
            settings_card(ui, p, "Folder stacks", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.downloads_stack,
                    false,
                    "Show Downloads stack",
                );
                setting_heading(ui, p, &mut next.stack_sort, 0, "Sort folders by");
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [
                        (0, "Name"),
                        (1, "Modified"),
                        (2, "Created"),
                        (3, "File type"),
                    ] {
                        settings_chip_value(ui, p, &mut next.stack_sort, id, label);
                    }
                });
                setting_heading(ui, p, &mut next.stack_columns, 3, "Grid columns");
                ui.add(Slider::new(&mut next.stack_columns, 2..=5));
                resettable_switch(ui, p, &mut next.stack_icons, true, "Show file-type icons");
                resettable_detail_switch(ui,p,&mut next.stack_drop_copy,false,"Copy dropped files to folder stacks",
                    "Copies regular local files up to 512 MB. Originals are retained and existing files are never overwritten.",None);
            });
            settings_card(ui, p, "Pinning and application behavior", |ui| {
                if ui
                    .button("Import pinned apps from Windows taskbar")
                    .clicked()
                {
                    out.push(Command::ImportTaskbarPins);
                }
                msg(ui, p, "Adds your taskbar's pinned apps to the dock. Your taskbar and current dock apps stay as they are.");
                ui.separator();
                resettable_switch(
                    ui,
                    p,
                    &mut next.temporary_pins_enabled,
                    true,
                    "Temporary pins (until DesktopUI exits)",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.undo_unpin,
                    true,
                    "Undo last unpin from dock menu",
                );
                resettable_detail_switch(ui, p, &mut next.show_frequent_apps, false, "Frequently used applications", "Ranks applications by foreground visits in this session only. No usage data is saved or sent.", None);
                resettable_switch(
                    ui,
                    p,
                    &mut next.file_drop_focus,
                    false,
                    "Bring compatible app forward when hovering a dropped file",
                );
                ui.label("Desktop shortcut action");
                ui.horizontal_wrapped(|ui| {
                    settings_chip_value(ui, p, &mut next.task_view_action, 0, "Window overview");
                    settings_chip_value(ui, p, &mut next.task_view_action, 1, "Show desktop");
                });
                if settings_nav_row(ui, p, "Back up or restore dock layout", NavIcon::Refresh) {
                    open_settings_link(ui.ctx(), SettingsTab::System, GeneralPage::Startup);
                }
            });

            settings_card(ui, p, "Applications and dock items", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_running,
                    factory_settings().show_running,
                    "Show unpinned running apps",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_recent_apps,
                    factory_settings().show_recent_apps,
                    "Recent applications",
                );
                ui.add_enabled_ui(next.show_recent_apps, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.recent_app_limit,
                        factory_settings().recent_app_limit,
                        "Recent application limit",
                    );
                    ui.add(Slider::new(
                        &mut next.recent_app_limit,
                        crate::settings::RECENT_LIMIT,
                    ));
                });
                resettable_detail_switch(ui, p, &mut next.recent_jump_lists, factory_settings().recent_jump_lists,
                    "Application recent destinations", "Read supported Windows Jump List recent documents on demand; custom tasks and pinned items are not exposed.", Some(Icon::Window));
                resettable_switch(
                    ui,
                    p,
                    &mut next.desktop_reveal_action,
                    factory_settings().desktop_reveal_action,
                    "Show desktop in dock menu",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.folder_stacks,
                    factory_settings().folder_stacks,
                    "Pinned folder stacks",
                );
                ui.add_enabled_ui(next.folder_stacks || next.downloads_stack, |ui| {
                    let mut layout = if next.folder_stack_list {
                        1u8
                    } else if next.folder_stack_fan {
                        2
                    } else {
                        0
                    };
                    setting_heading(ui, p, &mut layout, 0, "Folder stack layout");
                    ui.horizontal_wrapped(|ui| {
                        settings_chip_value(ui, p, &mut layout, 0, "Grid");
                        settings_chip_value(ui, p, &mut layout, 1, "List");
                        settings_chip_value(ui, p, &mut layout, 2, "Fan");
                    });
                    next.folder_stack_list = layout == 1;
                    next.folder_stack_fan = layout == 2;
                    resettable_switch(
                        ui,
                        p,
                        &mut next.spring_loaded_folders,
                        factory_settings().spring_loaded_folders,
                        "Expand folder stacks while dragging files",
                    );
                });
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_recycle_bin,
                    factory_settings().show_recycle_bin,
                    "Recycle Bin",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_minimized_windows,
                    factory_settings().show_minimized_windows,
                    "Separate minimized windows",
                );
                msg(ui, p, "Minimized tiles use the app icon at rest. Hover for a real Windows preview where available, or click to restore. Live previews remain optional to save GPU memory.");
                resettable_switch(
                    ui,
                    p,
                    &mut next.task_view_button,
                    factory_settings().task_view_button,
                    "Windows Task View shortcut",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.application_overview,
                    factory_settings().application_overview,
                    "Application window overview (live previews)",
                );
                msg(ui, p, "Right-click an app and choose Application window overview. DesktopUI pages through current-desktop windows using live thumbnails when supported; otherwise a window list is available.");
                resettable_switch(
                    ui,
                    p,
                    &mut next.double_click_minimize,
                    factory_settings().double_click_minimize,
                    "Double-click to minimize all app windows",
                );
            });
        }
        DesktopPage::AppRules => {
            settings_card(ui, p, "Application rules", |ui| {
                app_rules(ui, p, next, false)
            });
            settings_card(ui, p, "Virtual desktops and tray", |ui| {
                resettable_detail_switch(ui, p, &mut next.current_desktop_only, factory_settings().current_desktop_only,
                    "Only windows on the current virtual desktop", "Pinned apps stay available. Windows on other desktops are hidden when Windows reports their desktop.", Some(Icon::Sliders));
                resettable_detail_switch(ui, p, &mut next.dedicated_tray, factory_settings().dedicated_tray,
                    "Dedicated system tray", "Show system status, quick controls and your chosen app shortcuts in a separate panel.", Some(Icon::Sliders));
            });
            settings_card(ui, p, "Indicators & status", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_tooltips,
                    factory_settings().show_tooltips,
                    "App name tooltips",
                );
                if !next.top_bar_enabled {
                    resettable_switch(
                        ui,
                        p,
                        &mut next.show_clock,
                        factory_settings().show_clock,
                        "Show clock",
                    );
                }
                resettable_switch(
                    ui,
                    p,
                    &mut next.show_media,
                    factory_settings().show_media,
                    "Show media player",
                );
                msg(
                    ui,
                    p,
                    "Right-click the dock player to move it to TopBar. Click its track title to move it back. When the player is off, playback controls remain in Control Center.",
                );
                if !next.top_bar_enabled {
                    ui.add_enabled_ui(next.show_clock, |ui| {
                        setting_heading(
                            ui,
                            p,
                            &mut next.clock_24h,
                            factory_settings().clock_24h,
                            "Time format",
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut next.clock_24h, false, "12-hour");
                            ui.selectable_value(&mut next.clock_24h, true, "24-hour");
                        });
                    });
                }
                resettable_switch(ui, p, &mut next.show_widgets, factory_settings().show_widgets, "Show Windows Widgets button")
                        .on_hover_text("Reserves space for Windows Widgets when the Windows taskbar Widgets setting is enabled.");
            });
        }
        DesktopPage::Launcher => {
            settings_card(ui, p, "App visibility", |ui| {
                ui.checkbox(
                    &mut next.launcher_hide_utilities,
                    "Hide uninstallers and maintenance utilities",
                );
                msg(ui, p, "Turn this off to show maintenance apps. Use application rules to hide individual apps.");
                app_rules(ui, p, next, false);
            });
            settings_card(ui, p, "Additional search sources", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.launcher_settings_search,
                    true,
                    "Search DesktopUI settings",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.launcher_windows_settings_search,
                    true,
                    "Search Windows settings",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.launcher_recent_first,
                    false,
                    "Prioritize recent apps in launcher",
                );
                resettable_switch(
                    ui,
                    p,
                    &mut next.launcher_group_sources,
                    false,
                    "Group apps by installation type",
                );
                msg(
                    ui,
                    p,
                    "Recent app ordering uses the existing recent applications preference.",
                );
            });

            settings_card(ui, p, "Search and quick actions", |ui| {
                resettable_detail_switch(
                    ui,
                    p,
                    &mut next.quick_calculator,
                    factory_settings().quick_calculator,
                    "Calculator and unit conversions",
                    "Calculate expressions directly in the launcher.",
                    Some(Icon::Sliders),
                );
                ui.separator();
                resettable_detail_switch(
                    ui,
                    p,
                    &mut next.quick_commands,
                    factory_settings().quick_commands,
                    "Quick system commands",
                    "Find supported system actions in launcher search.",
                    Some(Icon::Chevron),
                );
                ui.separator();
                resettable_detail_switch(
                    ui,
                    p,
                    &mut next.recent_documents,
                    factory_settings().recent_documents,
                    "Recent documents from Windows",
                    "Include your recent files in launcher results.",
                    Some(Icon::Refresh),
                );
            });
            settings_card(ui, p, "Search preferences", |ui| {
                setting_heading(
                    ui,
                    p,
                    &mut next.launcher_default_filter,
                    factory_settings().launcher_default_filter,
                    "Default search filter",
                );
                ui.horizontal_wrapped(|ui| {
                    for (value, label) in [(0, "All"), (1, "Apps"), (2, "Files")] {
                        settings_chip_value(ui, p, &mut next.launcher_default_filter, value, label);
                    }
                });
                ui.add_enabled_ui(next.recent_documents, |ui| {
                    setting_heading(
                        ui,
                        p,
                        &mut next.recent_document_limit,
                        factory_settings().recent_document_limit,
                        "Maximum recent documents",
                    );
                    ui.add(Slider::new(
                        &mut next.recent_document_limit,
                        crate::settings::RECENT_LIMIT,
                    ));
                });
            });
            if settings_nav_row(
                ui,
                p,
                catalog::label(catalog::GENERAL, GeneralPage::Shortcuts),
                NavIcon::Sliders,
            ) {
                open_settings_link(ui.ctx(), SettingsTab::System, GeneralPage::Shortcuts);
            }
        }
        DesktopPage::Displays => {
            let displays = display_info(ui.ctx());
            settings_card(ui, p, "Connected displays", |ui| {
                if displays.is_empty() {
                    msg(
                        ui,
                        p,
                        &format!(
                            "{} display(s) detected. Refresh to update display details.",
                            monitors
                        ),
                    );
                }
                for (index, display) in displays.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{}", index + 1))
                                .strong()
                                .size(19.0)
                                .color(p.accent),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}{}",
                                    display.label,
                                    if display.primary { " (primary)" } else { "" }
                                ))
                                .strong()
                                .color(p.text),
                            );
                            msg(
                                ui,
                                p,
                                &format!(
                                    "{} × {} · {}% scaling · {}",
                                    display.width,
                                    display.height,
                                    display.scale,
                                    if display.refresh_hz > 1 {
                                        format!("{} Hz", display.refresh_hz)
                                    } else {
                                        "Refresh rate unavailable".into()
                                    }
                                ),
                            );
                        });
                    });
                    ui.separator();
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Identify displays").clicked() {
                        out.push(Command::IdentifyDisplays);
                    }
                    if ui.button("Refresh displays").clicked() {
                        out.push(Command::RefreshDisplays);
                    }
                });
            });
            settings_card(ui, p, "Multiple displays", |ui| {
                msg(
                    ui,
                    p,
                    &format!(
                        "{} connected display(s). DesktopUI supports up to three.",
                        monitors
                    ),
                );
                setting_heading(
                    ui,
                    p,
                    &mut next.dock_display_count,
                    factory_settings().dock_display_count,
                    "Number of docks",
                );
                ui.horizontal_wrapped(|ui| {
                    for (count, label) in [(1, "One"), (2, "Two"), (3, "Three")] {
                        settings_chip_value(ui, p, &mut next.dock_display_count, count, label);
                    }
                });
                ui.add_enabled_ui(next.dock_display_count > 1, |ui| {
                    resettable_detail_switch(ui, p, &mut next.per_display_windows, factory_settings().per_display_windows,
                        "Show running windows on their own display", "Pinned apps are shared; running window groups follow their display.", Some(Icon::Sliders));
                    resettable_detail_switch(ui, p, &mut next.cursor_display_only, factory_settings().cursor_display_only,
                        "Only show dock on cursor display", "Applies to configured docks. The main dock remains available if the pointer is on a display without one. Screen-edge reservation is disabled.", None);
                    let extras: Vec<_> = displays.iter().enumerate().filter(|(index,_)| *index != next.monitor)
                        .take(usize::from(next.dock_display_count.saturating_sub(1))).collect();
                    for slot in 0..usize::from(next.dock_display_count.saturating_sub(1)) {
                        let device = extras.get(slot).map(|(_,d)| d.device.as_str()).unwrap_or("");
                        let mut placement = next.extra_placement(device, slot);
                        let before = placement;
                        ui.separator();
                        let title = extras.get(slot).map(|(index,d)| format!("Display {} · {}", index + 1, d.label))
                            .unwrap_or_else(|| format!("Additional dock {} (not connected)", slot + 1));
                        ui.label(RichText::new(title).strong().color(p.text));
                        ui.horizontal_wrapped(|ui| {
                            for edge in DockEdge::ALL {
                                if next.allowed_dock_edge(edge) != edge { continue; }
                                settings_chip_value(ui, p, &mut placement.edge, edge, edge.label());
                            }
                        });
                        ui.label("Position along edge");
                        ui.add(Slider::new(&mut placement.alignment, 0.0..=1.0).show_value(false));
                        let mut custom_size = placement.icon_size.is_some();
                        if ui.checkbox(&mut custom_size, "Independent icon size").changed() {
                            placement.icon_size = custom_size.then_some(next.icon_size);
                        }
                        if let Some(size) = &mut placement.icon_size {
                            ui.add(Slider::new(size, crate::settings::ICON_SIZE).suffix(" pt"));
                        }
                        let mut custom_opacity = placement.opacity.is_some();
                        if ui.checkbox(&mut custom_opacity, "Independent opacity").changed() {
                            placement.opacity = custom_opacity.then_some(next.opacity);
                        }
                        if let Some(opacity) = &mut placement.opacity {
                            ui.add(Slider::new(opacity, crate::settings::OPACITY).suffix("%"));
                        }
                        let mut custom_margin = placement.margin.is_some();
                        if ui.checkbox(&mut custom_margin, "Independent edge margin").changed() {
                            placement.margin = custom_margin.then_some(next.dock_margin);
                        }
                        if let Some(margin) = &mut placement.margin {
                            ui.add(Slider::new(margin, crate::settings::DOCK_MARGIN).suffix(" pt"));
                        }
                        ui.horizontal_wrapped(|ui| {
                            for (value, label) in [(None, "Shared glass"), (Some(true), "Glass"), (Some(false), "Solid")] {
                                settings_chip_value(ui, p, &mut placement.glass, value, label);
                            }
                        });
                        if placement != before { next.set_extra_placement(device, slot, placement); }
                    }
                });
                msg(ui, p, "Extra docks follow connected displays and overlay the desktop. Only the main dock reserves Windows work area.");
            });
        }
        DesktopPage::Display => {
            settings_card(ui, p, "Edge spacing", |ui| {
                setting_heading(
                    ui,
                    p,
                    &mut next.dock_margin,
                    factory_settings().dock_margin,
                    "Floating margin",
                );
                ui.add(
                    Slider::new(&mut next.dock_margin, crate::settings::DOCK_MARGIN).suffix(" pt"),
                );
                ui.horizontal_wrapped(|ui| {
                    for (alignment, label) in
                        [(0.0_f32, "Start"), (0.5_f32, "Center"), (1.0_f32, "End")]
                    {
                        if ui.button(label).clicked() {
                            let (x, y) = next.dock_edge.anchor(alignment);
                            next.dock_x = x;
                            next.dock_y = y;
                        }
                    }
                });
            });

            let displays = display_info(ui.ctx());
            settings_card(ui, p, "Visibility and screen space", |ui| {
                let previous = if next.intelligent_hide {
                    1u8
                } else if next.avoid_window_overlap {
                    2
                } else {
                    0
                };
                let mut policy = previous;
                let defaults = factory_settings();
                let default_policy = if defaults.intelligent_hide {
                    1
                } else if defaults.avoid_window_overlap {
                    2
                } else {
                    0
                };
                setting_heading(ui, p, &mut policy, default_policy, "Dock visibility");
                settings_choice(
                    ui,
                    p,
                    &mut policy,
                    0,
                    "Keep dock visible",
                    "Keep the dock on screen when you use other apps.",
                );
                settings_choice(
                    ui,
                    p,
                    &mut policy,
                    1,
                    "Auto-hide when overlapped",
                    "Hide the dock when windows overlap it, and reveal it at the edge.",
                );
                settings_choice(
                    ui,
                    p,
                    &mut policy,
                    2,
                    "Reserve entire screen edge",
                    "Keep maximized windows away from the dock.",
                );

                if policy != previous {
                    next.intelligent_hide = policy == 1;
                    next.avoid_window_overlap = policy == 2;
                }
                resettable_switch(
                    ui,
                    p,
                    &mut next.fullscreen_hide,
                    factory_settings().fullscreen_hide,
                    "Hide over fullscreen apps",
                );
                if next.intelligent_hide || next.fullscreen_hide {
                    resettable_switch(
                        ui,
                        p,
                        &mut next.foreground_only_hide,
                        factory_settings().foreground_only_hide,
                        "Only hide for the foreground app",
                    );
                    CollapsingHeader::new("Hide and reveal timing").show(ui, |ui| {
                        setting_heading(
                            ui,
                            p,
                            &mut next.reveal_sensitivity,
                            factory_settings().reveal_sensitivity,
                            "Edge reveal sensitivity",
                        );
                        ui.add(
                            Slider::new(
                                &mut next.reveal_sensitivity,
                                crate::settings::EDGE_SENSITIVITY,
                            )
                            .suffix(" px"),
                        );
                        setting_heading(
                            ui,
                            p,
                            &mut next.reveal_delay_ms,
                            factory_settings().reveal_delay_ms,
                            "Reveal delay",
                        );
                        ui.add(Slider::new(&mut next.reveal_delay_ms, 0..=1000).suffix(" ms"));
                        setting_heading(
                            ui,
                            p,
                            &mut next.hide_delay_ms,
                            factory_settings().hide_delay_ms,
                            "Hide delay",
                        );
                        ui.add(Slider::new(&mut next.hide_delay_ms, 0..=1500).suffix(" ms"));
                    });
                }
            });
            settings_card(ui, p, "Screen placement", |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.remember_display_positions,
                    factory_settings().remember_display_positions,
                    "Remember position for each display",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Display");
                    ComboBox::from_id_salt("display_pref")
                        .selected_text(format!("Display {}", next.monitor + 1))
                        .show_ui(ui, |ui| {
                            for n in 0..monitors.max(1) {
                                let suffix = if n == 0 { " (primary)" } else { "" };
                                ui.selectable_value(
                                    &mut next.monitor,
                                    n,
                                    displays
                                        .get(n)
                                        .map(|d| format!("{} · {}{suffix}", n + 1, d.label))
                                        .unwrap_or_else(|| format!("Display {}{suffix}", n + 1)),
                                );
                            }
                        });
                });
                ui.label("Screen edge");
                if next.top_bar_enabled {
                    msg(
                        ui,
                        p,
                        "TopBar is enabled. Disable it under Desktop & Dock > Topbar to use the top edge.",
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for edge in DockEdge::ALL {
                        if next.allowed_dock_edge(edge) != edge {
                            continue;
                        }
                        if settings_chip(ui, p, next.dock_edge == edge, edge.label()) {
                            next.dock_edge = edge;
                            (next.dock_x, next.dock_y) = edge.anchor(0.5);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Reset dock position").clicked() {
                        next.dock_edge = DockEdge::Bottom;
                        (next.dock_x, next.dock_y) = DockEdge::Bottom.anchor(0.5);
                    }
                    if ui
                        .button(format!(
                            "Reset {} preferences",
                            SettingsTab::Appearance.label()
                        ))
                        .clicked()
                    {
                        reset_appearance(next);
                    }
                });
            });
            settings_card(ui, p, "", |ui| dock_appearance_preview(ui, p, next));
        }
    }
}

// Both pages edit the same rule list, keyed by executable rather than label.
fn app_rules(ui: &mut Ui, p: Palette, next: &mut Settings, icons: bool) {
    use crate::settings::AppRule;
    let id = ui.id().with(("app-rule-path", icons));
    let mut path = ui
        .ctx()
        .data_mut(|data| data.get_temp::<String>(id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt(("rule-add-pinned", icons))
            .selected_text("Add pinned app")
            .show_ui(ui, |ui| {
                for pin in &next.pinned {
                    if next.app_rule(&pin.path).is_none()
                        && ui.button(display_name(&pin.path)).clicked()
                    {
                        path = pin.path.to_string_lossy().into_owned();
                        ui.close_menu();
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut path)
                .hint_text(RichText::new("Application executable path").color(p.muted))
                .desired_width((ui.available_width() - 64.0).max(80.0)),
        );
        let candidate = PathBuf::from(path.trim().trim_matches('"'));
        if ui
            .add_enabled(
                !candidate.as_os_str().is_empty()
                    && (candidate.is_absolute()
                        || next.pinned.iter().any(|pin| pin.path == candidate))
                    && next.app_rule(&candidate).is_none()
                    && next.app_rules.len() < 128,
                Button::new("Add"),
            )
            .clicked()
        {
            next.app_rules.push(AppRule {
                app: candidate,
                ..AppRule::default()
            });
            path.clear();
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, path));
    if icons {
        msg(ui, p, "Choose a local .ico or .png file. If it is missing or unreadable, the normal app icon is used.");
    } else {
        msg(ui, p, "Rules affect every dock. Hidden apps are not unpinned. Only opt in to file drops for applications that support opening files.");
    }
    let mut remove = None;
    for (index, rule) in next.app_rules.iter_mut().enumerate() {
        ui.push_id(("application-rule", key_of(&rule.app)), |ui| {
            CollapsingHeader::new(display_name(&rule.app)).show(ui, |ui| {
                msg(ui, p, &rule.app.to_string_lossy());
                if icons {
                    let mut icon = rule.icon.to_string_lossy().into_owned();
                    if ui
                        .add(
                            TextEdit::singleline(&mut icon)
                                .hint_text(RichText::new("C:\\Icons\\app.ico").color(p.muted)),
                        )
                        .changed()
                    {
                        rule.icon = PathBuf::from(icon.trim_matches('"'));
                    }
                    let mut custom = rule.magnification.is_some();
                    if ui
                        .checkbox(&mut custom, "Custom hover magnification")
                        .changed()
                    {
                        rule.magnification = custom.then_some(1.35);
                    }
                    if let Some(magnification) = &mut rule.magnification {
                        ui.add(Slider::new(magnification, crate::settings::MAGNIFICATION));
                    }
                    if ui.button("Use original icon").clicked() {
                        rule.icon.clear();
                    }
                } else {
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.hidden,
                        false,
                        "Hide this application from the dock",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.separator_before,
                        false,
                        "Separator before app",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.tray_shortcut,
                        false,
                        "Show shortcut in system tray",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.accept_files,
                        false,
                        "Open dropped files with this app",
                    );
                    ui.label("Pinned app display");
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in [(0, "All"), (1, "Main"), (2, "Extra 1"), (3, "Extra 2")]
                        {
                            settings_chip_value(ui, p, &mut rule.pin_display, id, label);
                        }
                    });
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.hide_from_launcher,
                        false,
                        "Exclude from launcher app results",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.quiet_dock,
                        false,
                        "Reduce dock motion and alerts while this app is focused",
                    );
                    resettable_switch(
                        ui,
                        p,
                        &mut rule.no_previews,
                        false,
                        "Disable live previews while this app is focused",
                    );
                    ui.add_enabled_ui(rule.saved_window.is_some(), |ui| {
                        resettable_switch(
                            ui,
                            p,
                            &mut rule.restore_window_on_open,
                            false,
                            "Restore saved position for new windows",
                        );
                        if ui.button("Forget saved window position").clicked() {
                            rule.saved_window = None;
                            rule.restore_window_on_open = false;
                        }
                    });
                    ui.label("Launcher search alias");
                    ui.add(
                        TextEdit::singleline(&mut rule.launch_alias)
                            .hint_text(RichText::new("e.g. work browser").color(p.muted))
                            .char_limit(48),
                    );
                    ui.label("Click behavior");
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in [(0, "Default"), (1, "Cycle"), (2, "New instance")] {
                            settings_chip_value(ui, p, &mut rule.click_action, id, label);
                        }
                    });
                    if ui.button("Remove rule").clicked() {
                        remove = Some(index);
                    }
                }
            });
        });
    }
    if let Some(index) = remove {
        next.app_rules.remove(index);
    }
}
pub(super) fn topbar_preferences(ui: &mut Ui, p: Palette, next: &mut Settings) {
    ui.label(RichText::new("Topbar").size(24.0).strong().color(p.text));
    settings_card(ui, p, "Rendering & Compatibility", |ui| {
        resettable_detail_switch(ui, p, &mut next.top_bar_native_beta, false, "Native rendering engine (Beta)", "Direct2D and DirectComposition. Native TopBar artwork with transparent composition. Automatic fallback if native rendering fails.", None);
    });
    settings_card(ui, p, "Visibility & displays", |ui| {
        resettable_detail_switch(
            ui,
            p,
            &mut next.top_bar_enabled,
            true,
            "Enable TopBar",
            "Enables the transparent status bar and separate centered notch. Turn off to allow a top-mounted dock.",
            None,
        );
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            resettable_switch(
                ui,
                p,
                &mut next.top_bar_all_displays,
                true,
                "Show on all configured dock displays",
            );
            let mut always = !next.top_bar_desktop_only;
            resettable_detail_switch(
                ui,
                p,
                &mut always,
                true,
                "Keep status icons above applications",
                "Controls the status groups only. The notch stays above normal, maximized and snapped apps and hides over detected fullscreen windows.",
                None,
            );
            next.top_bar_desktop_only = !always;
            ui.add_enabled_ui(!next.top_bar_desktop_only, |ui| {
                resettable_switch(
                    ui,
                    p,
                    &mut next.top_bar_fullscreen,
                    false,
                    "Show status icons over fullscreen applications",
                );
            });
        });
    });
    settings_card(ui, p, "Notch — size & appearance", |ui| {
        use crate::settings::{NOTCH_HEIGHT, NOTCH_MUSIC_EXPANSION, NOTCH_WIDTH};
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            let defaults = factory_settings();
            setting_heading(ui, p, &mut next.notch_idle_width, defaults.notch_idle_width, "Idle width");
            ui.add(Slider::new(&mut next.notch_idle_width, NOTCH_WIDTH).suffix(" pt"));
            setting_heading(ui, p, &mut next.notch_height, defaults.notch_height, "Height");
            ui.add(Slider::new(&mut next.notch_height, NOTCH_HEIGHT).suffix(" pt"));
            setting_heading(ui, p, &mut next.notch_music_expansion, defaults.notch_music_expansion, "Music expansion");
            ui.add_enabled(next.top_bar_media && next.widget_media,
                Slider::new(&mut next.notch_music_expansion, NOTCH_MUSIC_EXPANSION).suffix(" pt"));
            resettable_detail_switch(ui, p, &mut next.notch_hover_expand, defaults.notch_hover_expand,
                "Expand on hover", "Adds room for the artwork and track name when the pointer is over the notch.", None);

            // Pure settings preview: no extra native window or animation loop.
            let layout = next.notch_layout();
            let width = ui.available_width().max(1.0);
            let preview_scale = (width / crate::settings::NOTCH_PANEL_WIDTH as f32).min(0.72);
            for (label, logical_width) in [("Idle", layout.idle_width), ("Now playing", layout.media_width)] {
                ui.label(RichText::new(format!("{label} · {} × {} pt", logical_width.round() as u16, layout.height.round() as u16)).small().color(p.muted));
                let (area, _) = ui.allocate_exact_size(vec2(width, (layout.height * preview_scale + 6.0).max(16.0)), Sense::hover());
                let shape = Rect::from_center_size(area.center(), vec2(logical_width * preview_scale, layout.height * preview_scale));
                let painter = ui.painter();
                painter.rect_filled(area, 6.0, p.tile);
                painter.rect_filled(shape, (layout.height * preview_scale / 3.0).min(12.0),
                    Color32::from_rgb(next.notch_background_rgb()[0], next.notch_background_rgb()[1], next.notch_background_rgb()[2]));
            }
            msg(ui, p, "Sizes are logical points, automatically scaled for your display. Narrow screens limit expansion to avoid covering status icons.");
        });
    });
    settings_card(ui, p, "Notch content", |ui| {
        use crate::settings::NotchIdle;
        let defaults = factory_settings();
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            setting_heading(ui, p, &mut next.notch_idle, defaults.notch_idle, "When idle");
            ui.horizontal_wrapped(|ui| {
                for mode in NotchIdle::ALL {
                    settings_chip_value(ui, p, &mut next.notch_idle, mode, mode.label());
                }
            });
            msg(ui, p, "Clock and battery require their corresponding widgets. Active music takes priority, then the timer, then charging.");
            if resettable_detail_switch(ui, p, &mut next.top_bar_media, defaults.top_bar_media,
                "Now playing", "Show the active Windows media session in the notch.", None).changed() {
                next.media_on_topbar = next.top_bar_media;
            }
            ui.add_enabled_ui(next.top_bar_media && next.widget_media, |ui| {
                resettable_switch(ui, p, &mut next.notch_artwork, defaults.notch_artwork, "Album artwork");
                resettable_switch(ui, p, &mut next.notch_artist, defaults.notch_artist, "Artist and media source");
                resettable_switch(ui, p, &mut next.notch_pause_button, defaults.notch_pause_button, "Pause button on hover");
            });
            resettable_detail_switch(ui, p, &mut next.notch_charging, defaults.notch_charging,
                "Charging activity", "Show charging information when the Battery widget is enabled.", None);
            resettable_detail_switch(ui, p, &mut next.notch_volume, defaults.notch_volume,
                "Volume activity", "Briefly show actual Windows volume or mute changes, then return to music or the normal notch.", None);
            resettable_detail_switch(ui, p, &mut next.notch_timer, defaults.notch_timer,
                "Active Focus Timer", "Show countdowns without changing whether the timer runs.", None);
        });
    });
    settings_card(ui, p, "Control Center layout", |ui| {
        use crate::settings::HubTile;
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            msg(ui, p, "Move tiles up or down to change their reading order. Hide individual tiles without disabling their Windows features. Adjacent compact tiles share a row when space allows.");
            // Stable IDs belong to the tile identity, never its row index.
            let order = next.hub_tile_order.clone();
            let mut swap = None;
            for (index, tile) in order.iter().copied().enumerate() {
                ui.push_id(tile.label(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut visible = !next.hub_hidden_tiles.contains(&tile);
                        let label = tile.label();
                        if ui.checkbox(&mut visible, label).changed() {
                            if visible { next.hub_hidden_tiles.retain(|item| *item != tile); }
                            else { next.hub_hidden_tiles.push(tile); }
                        }
                        let up_label = format!("Move {label} earlier");
                        let up = ui.add_enabled(index > 0, Button::new("↑")).on_hover_text(up_label.as_str());
                        up.widget_info(|| WidgetInfo::labeled(WidgetType::Button, index > 0, up_label.as_str()));
                        if up.clicked() { swap = Some((index, index - 1)); }
                        let down_label = format!("Move {label} later");
                        let down = ui.add_enabled(index + 1 < order.len(), Button::new("↓")).on_hover_text(down_label.as_str());
                        down.widget_info(|| WidgetInfo::labeled(WidgetType::Button, index + 1 < order.len(), down_label.as_str()));
                        if down.clicked() { swap = Some((index, index + 1)); }
                    });
                    if !tile.available(next) {
                        ui.label(RichText::new("Disabled by the corresponding widget or Control Center setting.").small().color(p.muted));
                    }
                });
                if index + 1 < order.len() { ui.separator(); }
            }
            if let Some((a,b)) = swap { next.hub_tile_order.swap(a,b); }
            if ui.button("Reset tile order and visibility").clicked() {
                next.hub_tile_order = HubTile::ALL.to_vec();
                next.hub_hidden_tiles.clear();
            }
        });
    });
    settings_card(ui, p, "Notch & Control Center — colors", |ui| {
        use crate::settings::{opaque_rgb, readable_rgb, visible_accent_rgb};
        let defaults = factory_settings();
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            let color = |rgb: [u8; 3]| Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            setting_heading(ui, p, &mut next.notch_background, defaults.notch_background, "Notch background");
            ui.color_edit_button_srgb(&mut next.notch_background);
            setting_heading(ui, p, &mut next.notch_accent, defaults.notch_accent, "Notch accent");
            ui.color_edit_button_srgb(&mut next.notch_accent);
            resettable_switch(ui, p, &mut next.hub_match_notch, defaults.hub_match_notch,
                "Match Control Center to notch background");
            ui.add_enabled_ui(!next.hub_match_notch, |ui| {
                setting_heading(ui, p, &mut next.hub_background, defaults.hub_background, "Control Center background");
                ui.color_edit_button_srgb(&mut next.hub_background);
            });
            setting_heading(ui, p, &mut next.hub_tile, defaults.hub_tile, "Control Center tiles");
            ui.color_edit_button_srgb(&mut next.hub_tile);
            setting_heading(ui, p, &mut next.hub_accent, defaults.hub_accent, "Control Center accent");
            ui.color_edit_button_srgb(&mut next.hub_accent);

            // A lightweight, static preview of both surfaces with their real
            // contrast policy; no extra viewport or continuous repaint.
            let notch = next.notch_background_rgb();
            let panel = next.hub_background_rgb();
            let tile = opaque_rgb(next.hub_tile);
            let width = ui.available_width().max(1.0);
            let (preview, _) = ui.allocate_exact_size(vec2(width, 118.0), Sense::hover());
            let painter = ui.painter().with_clip_rect(preview);
            painter.rect_filled(preview, 12.0, p.panel);
            if width >= 90.0 {
                let card = preview.shrink(8.0);
                painter.rect_filled(card, 12.0, color(panel));
                let cap = Rect::from_center_size(pos2(card.center().x, card.top() + 13.0),
                    vec2(card.width().min(156.0), 26.0));
                painter.rect_filled(cap, 8.0, color(notch));
                painter.circle_filled(cap.left_center() + vec2(13.0, 0.0), 4.0,
                    color(visible_accent_rgb(next.notch_accent, notch)));
                if cap.width() >= 90.0 {
                    painter.text(cap.center(), Align2::CENTER_CENTER, "Controls",
                        FontId::proportional(12.0), color(readable_rgb(notch)));
                }
                let tiles = Rect::from_min_max(pos2(card.left() + 8.0, card.top() + 36.0), card.right_bottom() - vec2(8.0, 8.0));
                let tile_width = (tiles.width() - 6.0) * 0.5;
                if tile_width > 45.0 {
                    for (i, label) in ["Wi-Fi", "Volume"].iter().enumerate() {
                        let r = Rect::from_min_size(pos2(tiles.left() + i as f32 * (tile_width + 6.0), tiles.top()),
                            vec2(tile_width, tiles.height()));
                        painter.rect_filled(r, 8.0, color(tile));
                        painter.circle_filled(r.left_center() + vec2(11.0, 0.0), 4.0,
                            color(visible_accent_rgb(next.hub_accent, tile)));
                        if r.width() > 65.0 {
                            painter.text(r.center() + vec2(5.0, 0.0), Align2::CENTER_CENTER, *label,
                                FontId::proportional(11.0), color(readable_rgb(tile)));
                        }
                    }
                }
            }
            msg(ui, p, "Text adjusts automatically for the selected surface. Black is rendered nearly black to preserve the notch’s native transparency.");
            if ui.button("Reset notch & Control Center colors").clicked() {
                next.notch_background = defaults.notch_background;
                next.notch_accent = defaults.notch_accent;
                next.hub_match_notch = defaults.hub_match_notch;
                next.hub_background = defaults.hub_background;
                next.hub_tile = defaults.hub_tile;
                next.hub_accent = defaults.hub_accent;
            }
        });
    });
    settings_card(ui, p, "Notch & Control Center — material", |ui| {
        use crate::settings::{NotchBlur, NOTCH_OPACITY};
        let defaults = factory_settings();
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            setting_heading(ui, p, &mut next.notch_opacity, defaults.notch_opacity, "Notch opacity");
            ui.add(Slider::new(&mut next.notch_opacity, NOTCH_OPACITY).suffix("%"));
            setting_heading(ui, p, &mut next.notch_blur, defaults.notch_blur, "Notch blur");
            ui.horizontal_wrapped(|ui| {
                for mode in NotchBlur::ALL {
                    settings_chip_value(ui, p, &mut next.notch_blur, mode, mode.label());
                }
            });
            if next.notch_opacity == 100 && next.notch_blur != NotchBlur::Off {
                msg(ui, p, "Lower notch opacity below 100% to see the backdrop.");
            }
            ui.separator();
            setting_heading(ui, p, &mut next.hub_opacity, defaults.hub_opacity, "Control Center opacity");
            ui.add(Slider::new(&mut next.hub_opacity, NOTCH_OPACITY).suffix("%"));
            setting_heading(ui, p, &mut next.hub_blur, defaults.hub_blur, "Control Center blur");
            ui.horizontal_wrapped(|ui| {
                for mode in NotchBlur::ALL {
                    settings_chip_value(ui, p, &mut next.hub_blur, mode, mode.label());
                }
            });
            if next.hub_opacity == 100 && next.hub_blur != NotchBlur::Off {
                msg(ui, p, "Lower Control Center opacity below 100% to see the backdrop.");
            }
            msg(ui, p, "Off uses only transparency. Automatic follows the existing Control Center glass preference. Frosted requests Windows Acrylic. Windows controls its blur radius; DesktopUI disables native blur during motion, gaming and resource pressure. Unsupported systems retain ordinary transparency.");
            if ui.button("Reset transparency & blur").clicked() {
                next.notch_opacity = defaults.notch_opacity;
                next.notch_blur = defaults.notch_blur;
                next.hub_opacity = defaults.hub_opacity;
                next.hub_blur = defaults.hub_blur;
            }
        });
    });
    settings_card(ui, p, "Notch — motion & performance", |ui| {
        use crate::settings::{NotchMotion, NOTCH_SPEED};
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            let defaults = factory_settings();
            setting_heading(ui, p, &mut next.notch_motion, defaults.notch_motion, "Animation style");
            ui.horizontal_wrapped(|ui| {
                for motion in NotchMotion::ALL {
                    settings_chip_value(ui, p, &mut next.notch_motion, motion, motion.label());
                }
            });
            let description = match next.notch_motion {
                NotchMotion::Adaptive => "Recommended. Uses lighter effects when memory is constrained or the PC has few CPU threads.",
                NotchMotion::Smooth => "Full crossfades and gradual expansion, limited by the display and global frame-rate setting.",
                NotchMotion::Fast => "Shorter transitions with the same continuous width and media fade.",
                NotchMotion::Lightweight => "Up to 30 FPS, one media layer at a time, and no native glass for the notch Control Center.",
                NotchMotion::Off => "Changes size and opens the Control Center without animation.",
                NotchMotion::Glide => "A continuous cubic transition with a soft start and finish.",
                NotchMotion::Spring => "A responsive, critically damped spring-like transition without overshoot.",
                NotchMotion::Gentle => "Slower movement with a soft acceleration and graceful finish.",
                NotchMotion::Crisp => "Quick expansion and a controlled deceleration.",
            };
            msg(ui, p, description);
            ui.add_enabled_ui(next.notch_motion != NotchMotion::Off, |ui| {
                setting_heading(ui, p, &mut next.notch_speed, defaults.notch_speed, "Animation speed");
                ui.add(Slider::new(&mut next.notch_speed, NOTCH_SPEED).suffix("%"));
            });
            msg(ui, p, "Global reduced motion and gaming preferences take priority. Low-end hardware and sustained system pressure use lighter rendering with the selected motion curve.");
            if ui.button("Reset notch size & motion").clicked() {
                next.notch_idle_width = defaults.notch_idle_width;
                next.notch_height = defaults.notch_height;
                next.notch_music_expansion = defaults.notch_music_expansion;
                next.notch_hover_expand = defaults.notch_hover_expand;
                next.notch_motion = defaults.notch_motion;
                next.notch_speed = defaults.notch_speed;
            }
        });
    });
    settings_card(ui, p, "Menu items", |ui| {
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            resettable_switch(ui, p, &mut next.top_bar_file, true, "File Explorer");
            resettable_switch(ui, p, &mut next.top_bar_wifi, true, "Internet and Wi-Fi");
            resettable_switch(ui, p, &mut next.top_bar_battery, true, "Battery");
            resettable_switch(ui, p, &mut next.top_bar_search, true, "Universal Search");
            msg(
                ui,
                p,
                "The notch expands into Control Center and hides over fullscreen apps. Its height and animation are adjustable above.",
            );
        });
    });
    settings_card(ui, p, "Date & time", |ui| {
        ui.add_enabled_ui(next.top_bar_enabled, |ui| {
            resettable_switch(ui, p, &mut next.top_bar_date, true, "Date");
            resettable_switch(ui, p, &mut next.show_clock, true, "Time");
            ui.add_enabled_ui(next.show_clock, |ui| {
                resettable_switch(ui, p, &mut next.clock_24h, false, "24-hour clock");
            });
        });
    });
}

fn separator_preferences(ui: &mut Ui, p: Palette, next: &mut Settings) {
    resettable_switch(ui, p, &mut next.show_separators, true, "Show separators");
    ui.add_enabled_ui(next.show_separators && !next.lock_dock_layout, |ui| {
        ui.horizontal_wrapped(|ui| {
            settings_chip_value(ui, p, &mut next.smart_separators, true, "Default + custom");
            settings_chip_value(ui, p, &mut next.smart_separators, false, "Custom only");
        });
        if ui.button("Use default layout").on_hover_text("Remove custom separator marks and restore automatic groups").clicked() {
            next.smart_separators = true;
            for rule in &mut next.app_rules { rule.separator_before = false; }
        }
        msg(ui, p, "Choose a pinned app to place a separator before it, or use its right-click menu. Custom-only layout has no automatic app-group separators.");
        let pins = next.pinned.clone();
        for pin in pins {
            let key = crate::types::key_of(&pin.path);
            let mut selected = next.app_rule(&pin.path).is_some_and(|r| r.separator_before);
            if ui.push_id(&key, |ui| ui.checkbox(&mut selected, pin.name.as_str())).inner.changed() {
                if let Some(rule) = next.app_rules.iter_mut().find(|r| crate::types::key_of(&r.app) == key) {
                    rule.separator_before = selected;
                } else if selected && next.app_rules.len() < 128 {
                    next.app_rules.push(crate::settings::AppRule { app: pin.path, separator_before: true, ..Default::default() });
                }
            }
        }
    });
}
