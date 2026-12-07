use crate::autostart;
use crate::lang::Lang;
use crate::tray::{self, Tray};
use crate::tunnel::{Core, Phase};
use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x14);
pub const SURFACE: Color32 = Color32::from_rgb(0x11, 0x14, 0x1c);
pub const RAISED: Color32 = Color32::from_rgb(0x1a, 0x1e, 0x28);
pub const RAISED_HOVER: Color32 = Color32::from_rgb(0x21, 0x26, 0x34);
pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(0x26, 0x27, 0x26, 20);
pub const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
pub const SECONDARY: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
pub const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);
pub const POSITIVE: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x8a);
pub const WARN: Color32 = Color32::from_rgb(0xd9, 0xa4, 0x41);
pub const NEGATIVE: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);

#[derive(Clone, Copy, PartialEq)]
enum View {
    Main,
    Settings,
}

pub struct App {
    core: Arc<Core>,
    view: View,
    journal_open: bool,
    tray: Option<Tray>,
    quitting: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let config_dir = config_dir();
        let _ = std::fs::create_dir_all(&config_dir);
        crate::diag::init(config_dir.join("app.log"));
        crate::diag::log("app started");
        let settings_path = config_dir.join("settings.json");
        let loaded = crate::settings::load_settings(&settings_path);
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        let explicit = loaded.kit_dir.as_ref().map(PathBuf::from);
        let env_dir = std::env::var_os("GNIREHTET_KIT_DIR").map(PathBuf::from);
        let kit = crate::kit::find_kit_dir(&exe_dir, explicit.as_deref(), env_dir.as_deref());
        let core = Arc::new(Core::new(cc.egui_ctx.clone(), loaded, settings_path, kit));
        crate::tunnel::init_logging(&core);
        crate::tunnel::spawn_poller(core.clone());
        let tray = Tray::new(core.settings().language);
        Self { core, view: View::Main, journal_open: false, tray, quitting: false }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        self.core.stop();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            match ev.id.0.as_str() {
                tray::ID_TOGGLE => {
                    let running = matches!(
                        self.core.state().phase,
                        Phase::Active | Phase::Starting | Phase::WaitingForDevice
                    );
                    if running {
                        self.core.stop();
                    } else {
                        let _ = self.core.start();
                    }
                }
                tray::ID_RESTART => {
                    let _ = self.core.restart();
                }
                tray::ID_OPEN => {
                    show_window(ctx);
                    self.view = View::Main;
                }
                tray::ID_SETTINGS => {
                    show_window(ctx);
                    self.view = View::Settings;
                }
                tray::ID_AUTOSTART => {
                    autostart::set_enabled(!autostart::enabled());
                }
                tray::ID_QUIT => self.quit(ctx),
                _ => {}
            }
        }
        while let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if let tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = ev
            {
                show_window(ctx);
            }
        }
    }

    fn sync_tray(&mut self) {
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(&self.core);
        }
    }

    fn main_view(&mut self, ui: &mut egui::Ui) {
        let st = self.core.state();
        let settings = self.core.settings();
        let devices = self.core.devices();
        let lang = settings.language;
        let t = crate::lang::strings(lang);
        let color = phase_color(st.phase);
        let error_msg = if st.phase == Phase::Error { st.message.clone() } else { None };

        card(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color);
                ui.label(RichText::new(phase_title(lang, st.phase)).size(15.0).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(start) = st.started_at {
                        let secs = now_secs().saturating_sub(start);
                        ui.label(RichText::new(fmt_uptime(secs)).monospace().size(12.0).color(MUTED));
                    }
                });
            });
            ui.add_space(20.0);
            route_line(ui, st.device.as_deref().unwrap_or(t.phone), color, t.this_pc);
            ui.add_space(16.0);
            if let Some(msg) = error_msg {
                ui.add(egui::Label::new(RichText::new(msg).size(13.0).color(SECONDARY)).wrap());
                ui.add_space(12.0);
                let (label, pid) = match st.conflict_pid {
                    Some(pid) => (t.stop_foreign, Some(pid)),
                    None => (t.retry, None),
                };
                if primary_button(ui, label).clicked() {
                    match pid {
                        Some(pid) => {
                            let _ = self.core.stop_foreign(pid);
                        }
                        None => {
                            let _ = self.core.start();
                        }
                    }
                }
            } else {
                ui.horizontal(|ui| {
                    let sub = match st.pid {
                        Some(pid) => lang.relay_in_process(pid),
                        None => t.not_running.to_string(),
                    };
                    ui.label(RichText::new(sub).size(13.0).color(SECONDARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let running = matches!(
                            st.phase,
                            Phase::Active | Phase::Starting | Phase::WaitingForDevice
                        );
                        let label = if running { t.turn_off } else { t.turn_on };
                        if primary_button(ui, label).clicked() {
                            if running {
                                self.core.stop();
                            } else {
                                let _ = self.core.start();
                            }
                        }
                    });
                });
            }
        });

        ui.add_space(24.0);
        let dev = devices.first();
        egui::Frame::new()
            .fill(RAISED)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icon_box(ui, Icon::Phone);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let (name, meta) = match dev {
                            Some(d) => {
                                let name = d.model.clone().unwrap_or_else(|| d.serial.clone());
                                let meta = match d.state {
                                    crate::devices::DeviceState::Device => format!("USB · {}", d.serial),
                                    crate::devices::DeviceState::Unauthorized => t.allow_debugging.to_string(),
                                    crate::devices::DeviceState::Offline => t.phone_offline.to_string(),
                                    _ => format!("USB · {}", d.serial),
                                };
                                (name, meta)
                            }
                            None => (t.no_phone.to_string(), t.connect_hint.to_string()),
                        };
                        ui.label(RichText::new(name).size(14.0).color(TEXT));
                        ui.label(RichText::new(meta).monospace().size(12.0).color(MUTED));
                    });
                });
            });

        if settings.show_stats {
            ui.add_space(24.0);
            egui::Frame::new()
                .fill(RAISED)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        stat(ui, t.stats_sent, "—");
                        stat(ui, t.stats_received, "—");
                        stat(ui, t.stats_speed, "—");
                    });
                });
        }

        ui.add_space(24.0);
        if wide_button(ui, t.settings, Some(t.settings_sub), Icon::Sliders).clicked() {
            self.view = View::Settings;
        }

        if settings.show_journal {
            ui.add_space(24.0);
            let sub = if self.journal_open { t.journal_expanded } else { t.journal_folded };
            if wide_button(ui, t.journal, Some(sub), Icon::List).clicked() {
                self.journal_open = !self.journal_open;
            }
            if self.journal_open {
                ui.add_space(8.0);
                let entries = self.core.journal();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t.journal).size(13.0).color(SECONDARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(t.clear).clicked() {
                            self.core.journal.lock().unwrap().clear();
                        }
                    });
                });
                egui::Frame::new()
                    .fill(BG)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .max_height(128.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for entry in &entries {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if let Some(ts) = &entry.ts {
                                            ui.label(RichText::new(ts).monospace().size(12.0).color(MUTED));
                                        }
                                        let color = if entry.message.to_lowercase().contains("error")
                                            || entry.message.contains("обрыв")
                                        {
                                            WARN
                                        } else {
                                            SECONDARY
                                        };
                                        ui.label(RichText::new(&entry.message).monospace().size(12.0).color(color));
                                    });
                                }
                            });
                    });
            }
        }

        ui.add_space(24.0);
        ui.horizontal(|ui| {
            if plain_button(ui, t.restart, Icon::Refresh).clicked() {
                let _ = self.core.restart();
            }
            if plain_button(ui, t.folder, Icon::Folder).clicked() {
                if let Some(kit) = self.core.kit.clone() {
                    let _ = std::process::Command::new("explorer").arg(kit).spawn();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new(t.quit).size(13.0).color(SECONDARY)).frame(false))
                    .clicked()
                {
                    self.quit(ui.ctx());
                }
            });
        });
    }

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let mut s = self.core.settings();
        let lang = s.language;
        let t = crate::lang::strings(lang);
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new(t.back).size(13.0).color(SECONDARY)).frame(false))
                .clicked()
            {
                self.view = View::Main;
            }
            ui.label(RichText::new(t.settings).size(18.0).color(TEXT));
        });
        ui.add_space(24.0);

        let mut autostart_on = autostart::enabled();
        let mut changed = false;

        group_title(ui, t.language);
        ui.horizontal(|ui| {
            for option in [Lang::En, Lang::Ru] {
                let selected = s.language == option;
                let resp = ui.add(
                    egui::Button::new(RichText::new(option.label()).size(13.0).color(if selected {
                        Color32::from_rgb(0x11, 0x14, 0x1c)
                    } else {
                        SECONDARY
                    }))
                    .fill(if selected { TEXT } else { RAISED })
                    .corner_radius(CornerRadius::same(8)),
                );
                if resp.clicked() && !selected {
                    s.language = option;
                    changed = true;
                }
            }
        });

        ui.add_space(24.0);
        group_title(ui, t.group_autostart);
        if setting_row(ui, t.autostart_login, Some(t.autostart_hint), false, &mut autostart_on) {
            autostart::set_enabled(autostart_on);
        }
        changed |= setting_row(ui, t.auto_start_device, None, true, &mut s.auto_start_on_device);

        ui.add_space(24.0);
        group_title(ui, t.group_window);
        changed |= setting_row(ui, t.minimize_tray, None, false, &mut s.minimize_to_tray);
        changed |= setting_row(ui, t.restart_disconnect, None, false, &mut s.restart_on_disconnect);
        changed |= setting_row(ui, t.show_stats, None, false, &mut s.show_stats);
        changed |= setting_row(ui, t.show_journal, Some(t.journal_hint), false, &mut s.show_journal);

        if changed {
            *self.core.settings.lock().unwrap() = s;
            self.core.save_settings();
        }

        ui.add_space(24.0);
        ui.label(RichText::new(t.applied_immediately).size(13.0).color(MUTED));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.quitting {
                // туннель уже остановлен, даём окну закрыться
            } else if self.core.settings().minimize_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                self.core.stop();
            }
        }
        self.handle_tray(&ctx);
        self.sync_tray();
        egui::Frame::new()
            .fill(BG)
            .inner_margin(Margin::same(24))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.view {
                    View::Main => self.main_view(ui),
                    View::Settings => self.settings_view(ui),
                });
            });
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("local.gnirehtet.gui")
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn fmt_uptime(total: u64) -> String {
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

fn phase_color(phase: Phase) -> Color32 {
    match phase {
        Phase::Active => POSITIVE,
        Phase::Off => MUTED,
        Phase::Starting | Phase::WaitingForDevice => WARN,
        Phase::Error => NEGATIVE,
    }
}

fn phase_title(lang: Lang, phase: Phase) -> &'static str {
    let t = crate::lang::strings(lang);
    match phase {
        Phase::Off => t.status_off,
        Phase::Starting => t.status_starting,
        Phase::Active => t.status_active,
        Phase::WaitingForDevice => t.status_waiting,
        Phase::Error => t.status_error,
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(RAISED)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn group_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(SECONDARY));
    ui.add_space(8.0);
}

fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(MUTED));
        ui.label(RichText::new(value).monospace().size(14.0).color(TEXT));
    });
    ui.add_space(24.0);
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(Color32::from_rgb(0x11, 0x14, 0x1c)))
            .fill(TEXT)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 36.0)),
    )
}

fn plain_button(ui: &mut egui::Ui, text: &str, icon: Icon) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(text_width(ui, text) + 44.0, 36.0), Sense::click());
    let bg = if resp.hovered() { RAISED_HOVER } else { RAISED };
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    let icon_rect = Rect::from_min_size(rect.min + egui::vec2(14.0, 10.0), Vec2::splat(16.0));
    paint_icon(ui.painter(), icon_rect, icon, SECONDARY);
    ui.painter().text(
        egui::pos2(icon_rect.max.x + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.0),
        TEXT,
    );
    resp
}

fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(13.0), TEXT)
        .size()
        .x
}

fn wide_button(ui: &mut egui::Ui, title: &str, sub: Option<&str>, icon: Icon) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click());
    let bg = if resp.hovered() { RAISED_HOVER } else { RAISED };
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    let icon_rect = Rect::from_center_size(egui::pos2(rect.min.x + 24.0, rect.center().y), Vec2::splat(16.0));
    paint_icon(ui.painter(), icon_rect, icon, SECONDARY);
    ui.painter().text(
        egui::pos2(icon_rect.max.x + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.0),
        TEXT,
    );
    if let Some(sub) = sub {
        ui.painter().text(
            egui::pos2(icon_rect.max.x + 16.0, rect.center().y + 18.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::proportional(12.0),
            MUTED,
        );
    }
    let chev = Rect::from_min_size(egui::pos2(rect.max.x - 32.0, rect.center().y - 8.0), Vec2::splat(16.0));
    paint_icon(ui.painter(), chev, Icon::ChevronRight, MUTED);
    resp
}

fn setting_row(ui: &mut egui::Ui, label: &str, hint: Option<&str>, indent: bool, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if indent {
            ui.add_space(24.0);
        }
        ui.label(RichText::new(label).size(14.0).color(TEXT));
        if let Some(hint) = hint {
            ui.label(RichText::new(hint).size(12.0).color(MUTED));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle(ui, value).changed() {
                changed = true;
            }
        });
    });
    changed
}

fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    if *on {
        ui.painter().rect_filled(rect, CornerRadius::same(10), TEXT);
    } else {
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, Color32::from_white_alpha(64)), StrokeKind::Inside);
    }
    let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, if *on { BG } else { SECONDARY });
    resp
}

fn route_line(ui: &mut egui::Ui, device: &str, color: Color32, this_pc: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(this_pc).size(12.0).color(MUTED));
        let dev_width = ui
            .painter()
            .layout_no_wrap(device.to_string(), FontId::proportional(12.0), MUTED)
            .size()
            .x;
        let line_width = (ui.available_width() - dev_width - 24.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(line_width, 16.0), Sense::hover());
        let y = rect.center().y;
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, Color32::from_white_alpha(46)),
        );
        ui.painter().circle_filled(rect.center(), 4.0, color);
        ui.label(RichText::new(device).size(12.0).color(MUTED));
    });
}

fn icon_box(ui: &mut egui::Ui, icon: Icon) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(8), RAISED);
    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    paint_icon(ui.painter(), inner, icon, SECONDARY);
}

#[derive(Clone, Copy)]
enum Icon {
    Phone,
    Sliders,
    List,
    ChevronRight,
    Refresh,
    Folder,
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let r = rect.shrink(2.0);
    let c = r.center();
    match icon {
        Icon::Phone => {
            let phone = Rect::from_center_size(c, Vec2::new(r.width() * 0.62, r.height()));
            painter.rect_stroke(phone, CornerRadius::same(3), stroke, StrokeKind::Inside);
            painter.circle_filled(egui::pos2(phone.center().x, phone.max.y - 2.5), 1.0, color);
        }
        Icon::Sliders => {
            for (i, frac) in [0.22f32, 0.5, 0.78].iter().enumerate() {
                let y = r.min.y + r.height() * frac;
                painter.line_segment([egui::pos2(r.min.x, y), egui::pos2(r.max.x, y)], stroke);
                let x = r.min.x + r.width() * [0.32f32, 0.62, 0.45][i];
                painter.circle_filled(egui::pos2(x, y), 2.0, color);
            }
        }
        Icon::List => {
            for frac in [0.25f32, 0.5, 0.75] {
                let y = r.min.y + r.height() * frac;
                painter.circle_filled(egui::pos2(r.min.x + 1.0, y), 1.0, color);
                painter.line_segment([egui::pos2(r.min.x + 5.0, y), egui::pos2(r.max.x, y)], stroke);
            }
        }
        Icon::ChevronRight => {
            painter.line_segment([egui::pos2(c.x - 2.0, c.y - 4.0), egui::pos2(c.x + 2.0, c.y)], stroke);
            painter.line_segment([egui::pos2(c.x + 2.0, c.y), egui::pos2(c.x - 2.0, c.y + 4.0)], stroke);
        }
        Icon::Refresh => {
            painter.circle_stroke(c, r.width() * 0.35, stroke);
            painter.line_segment([egui::pos2(r.max.x - 5.0, c.y - 5.0), egui::pos2(r.max.x - 1.0, c.y - 1.0)], stroke);
            painter.line_segment([egui::pos2(r.max.x - 5.0, c.y + 1.0), egui::pos2(r.max.x - 1.0, c.y - 1.0)], stroke);
        }
        Icon::Folder => {
            let f = Rect::from_min_max(egui::pos2(r.min.x, r.min.y + 3.0), r.max);
            painter.rect_stroke(f, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([egui::pos2(r.min.x, r.min.y + 3.0), egui::pos2(r.min.x + 6.0, r.min.y + 3.0)], stroke);
        }
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG;
    visuals.widgets.noninteractive.bg_fill = RAISED;
    visuals.widgets.inactive.bg_fill = RAISED;
    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.hovered.bg_fill = RAISED_HOVER;
    visuals.widgets.hovered.weak_bg_fill = RAISED_HOVER;
    visuals.widgets.active.bg_fill = RAISED_HOVER;
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(data) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Ok(data) = std::fs::read("C:\\Windows\\Fonts\\consola.ttf") {
        fonts.font_data.insert("consola".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "consola".into());
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_uptime() {
        assert_eq!(fmt_uptime(0), "00:00:00");
        assert_eq!(fmt_uptime(3661), "01:01:01");
        assert_eq!(fmt_uptime(86399), "23:59:59");
    }
}
