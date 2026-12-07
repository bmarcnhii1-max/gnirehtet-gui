#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

use eframe::egui;
use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Vec2};
use flate2::read::GzDecoder;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Payload {
    pub name: &'static str,
    pub subdir: &'static str,
    pub data: &'static [u8],
}

const APP_NAME: &str = "Gnirehtet";
const APP_VERSION: &str = "0.1.0";
const UNINST_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Gnirehtet";

const BG: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x14);
const RAISED: Color32 = Color32::from_rgb(0x1a, 0x1e, 0x28);
const RAISED_HOVER: Color32 = Color32::from_rgb(0x21, 0x26, 0x34);
const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
const SECONDARY: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);
const POSITIVE: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x8a);
const NEGATIVE: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);

#[derive(Clone, Copy, PartialEq)]
enum View {
    Welcome,
    Options,
    Installing,
    Finish,
    UninstallConfirm,
    Uninstalling,
    Uninstalled,
}

struct SetupApp {
    uninstall_mode: bool,
    view: View,
    dir: String,
    desktop: bool,
    start_menu: bool,
    run_app: bool,
    progress: Arc<Mutex<(f32, String)>>,
    result: Arc<Mutex<Option<Result<(), String>>>>,
    error: Option<String>,
    lang: Lang,
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>, uninstall_mode: bool) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let dir = if uninstall_mode {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_default()
        } else {
            default_install_dir()
        };
        Self {
            uninstall_mode,
            view: if uninstall_mode { View::UninstallConfirm } else { View::Welcome },
            dir: dir.display().to_string(),
            desktop: true,
            start_menu: true,
            run_app: true,
            progress: Arc::new(Mutex::new((0.0, String::new()))),
            result: Arc::new(Mutex::new(None)),
            error: None,
            lang: Lang::En,
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        self.view = View::Installing;
        self.error = None;
        *self.result.lock().unwrap() = None;
        let dir = PathBuf::from(self.dir.clone());
        let desktop = self.desktop;
        let start_menu = self.start_menu;
        let progress = self.progress.clone();
        let result = self.result.clone();
        let ctx = ctx.clone();
        let lang = self.lang;
        std::thread::spawn(move || {
            let res = do_install(&dir, desktop, start_menu, lang, &|frac, msg| {
                *progress.lock().unwrap() = (frac, msg.to_string());
                ctx.request_repaint();
            });
            *result.lock().unwrap() = Some(res);
            ctx.request_repaint();
        });
    }

    fn start_uninstall(&mut self, ctx: &egui::Context) {
        self.view = View::Uninstalling;
        self.error = None;
        *self.result.lock().unwrap() = None;
        let dir = PathBuf::from(self.dir.clone());
        let progress = self.progress.clone();
        let result = self.result.clone();
        let ctx = ctx.clone();
        let lang = self.lang;
        std::thread::spawn(move || {
            let res = do_uninstall(&dir, lang, &|frac, msg| {
                *progress.lock().unwrap() = (frac, msg.to_string());
                ctx.request_repaint();
            });
            *result.lock().unwrap() = Some(res);
            ctx.request_repaint();
        });
    }
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Frame::new()
            .fill(BG)
            .inner_margin(Margin::same(32))
            .show(ui, |ui| {
                let old_lang = self.lang;
                brand(ui, &mut self.lang);
                if self.lang != old_lang {
                    let title = if self.uninstall_mode {
                        t(self.lang).uninstall_title
                    } else {
                        t(self.lang).setup_title
                    };
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
                }
                ui.add_space(24.0);
                match self.view {
                    View::Welcome => self.welcome(ui),
                    View::Options => self.options(ui),
                    View::Installing => self.installing(ui),
                    View::Finish => self.finish(ui),
                    View::UninstallConfirm => self.uninstall_confirm(ui),
                    View::Uninstalling => self.uninstalling(ui),
                    View::Uninstalled => self.uninstalled(ui),
                }
            });
        if matches!(self.view, View::Installing | View::Uninstalling) {
            let done = self.result.lock().unwrap().clone();
            match done {
                Some(Ok(())) => {
                    self.view = if self.uninstall_mode { View::Uninstalled } else { View::Finish };
                }
                Some(Err(e)) => {
                    self.error = Some(e);
                    self.view = if self.uninstall_mode { View::UninstallConfirm } else { View::Options };
                }
                None => {}
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl SetupApp {
    fn welcome(&mut self, ui: &mut egui::Ui) {
        let tr = t(self.lang);
        heading(ui, tr.setup_title);
        lead(ui, tr.welcome_lead);
        ui.add_space(8.0);
        ui.label(RichText::new(tr.welcome_body).size(13.0).color(SECONDARY));
        ui.add_space(24.0);
        error_line(ui, &self.error);
        actions(ui, |ui| {
            if secondary(ui, tr.cancel).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if primary(ui, tr.next).clicked() {
                self.view = View::Options;
            }
        });
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        let tr = t(self.lang);
        heading(ui, tr.install_to);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.dir)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(ui.available_width()),
            );
        });
        ui.add_space(16.0);
        ui.label(RichText::new(tr.what_to_install).size(13.0).color(SECONDARY));
        ui.add_space(4.0);
        ui.checkbox(&mut self.desktop, tr.desktop_shortcut);
        ui.checkbox(&mut self.start_menu, tr.startmenu_shortcut);
        ui.add_space(8.0);
        ui.label(RichText::new(tr.always_note).size(12.0).color(MUTED));
        ui.add_space(24.0);
        error_line(ui, &self.error);
        let dir_ok = !self.dir.trim().is_empty();
        actions(ui, |ui| {
            if secondary(ui, tr.back).clicked() {
                self.view = View::Welcome;
            }
            if primary_enabled(ui, tr.install, dir_ok).clicked() {
                let ctx = ui.ctx().clone();
                self.start_install(&ctx);
            }
        });
    }

    fn installing(&mut self, ui: &mut egui::Ui) {
        let tr = t(self.lang);
        heading(ui, tr.installing);
        ui.add_space(8.0);
        let (frac, msg) = self.progress.lock().unwrap().clone();
        ui.add(egui::ProgressBar::new(frac).text(msg).desired_height(20.0));
    }

    fn finish(&mut self, ui: &mut egui::Ui) {
        done_mark(ui);
        let tr = t(self.lang);
        heading(ui, tr.installed_title);
        ui.add_space(4.0);
        ui.label(RichText::new(tr.installed_summary).size(13.0).color(SECONDARY));
        ui.add_space(16.0);
        ui.checkbox(&mut self.run_app, tr.run_app);
        ui.add_space(8.0);
        ui.label(RichText::new(tr.autostart_note).size(12.0).color(MUTED));
        ui.add_space(24.0);
        actions(ui, |ui| {
            if primary(ui, tr.done).clicked() {
                if self.run_app {
                    let exe = PathBuf::from(&self.dir).join("gnirehtet-gui.exe");
                    let _ = Command::new(exe).spawn();
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn uninstall_confirm(&mut self, ui: &mut egui::Ui) {
        let tr = t(self.lang);
        heading(ui, tr.uninstall_question);
        lead(ui, tr.uninstall_lead);
        ui.add_space(4.0);
        ui.label(RichText::new(tr.uninstall_note).size(12.0).color(MUTED));
        ui.add_space(24.0);
        error_line(ui, &self.error);
        actions(ui, |ui| {
            if secondary(ui, tr.cancel).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if primary(ui, tr.uninstall_btn).clicked() {
                let ctx = ui.ctx().clone();
                self.start_uninstall(&ctx);
            }
        });
    }

    fn uninstalling(&mut self, ui: &mut egui::Ui) {
        let tr = t(self.lang);
        heading(ui, tr.uninstalling);
        ui.add_space(8.0);
        let (frac, msg) = self.progress.lock().unwrap().clone();
        ui.add(egui::ProgressBar::new(frac).text(msg).desired_height(20.0));
    }

    fn uninstalled(&mut self, ui: &mut egui::Ui) {
        done_mark(ui);
        let tr = t(self.lang);
        heading(ui, tr.uninstalled_title);
        ui.add_space(4.0);
        ui.label(RichText::new(tr.thanks).size(13.0).color(SECONDARY));
        ui.add_space(24.0);
        actions(ui, |ui| {
            if primary(ui, tr.close).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let uninstall = args.iter().any(|a| a == "--uninstall");
    let silent = args.iter().any(|a| a == "--silent");
    if silent {
        if uninstall {
            let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
            let _ = do_uninstall(&dir, Lang::En, &|_, _| {});
        } else {
            let _ = do_install(&default_install_dir(), false, false, Lang::En, &|_, _| {});
        }
        return Ok(());
    }
    let title = if uninstall { t(Lang::En).uninstall_title } else { t(Lang::En).setup_title };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 460.0])
            .with_min_inner_size([560.0, 400.0])
            .with_title(title),
        ..Default::default()
    };
    eframe::run_native(title, options, Box::new(move |cc| Ok(Box::new(SetupApp::new(cc, uninstall)))))
}

// ---------- установка ----------

fn default_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Programs")
        .join("Gnirehtet")
}

fn hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn do_install(
    dir: &Path,
    desktop: bool,
    start_menu: bool,
    lang: Lang,
    progress: &dyn Fn(f32, &str),
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| create_failed(lang, dir, &e.to_string()))?;
    let total = PAYLOAD.len() as f32;
    for (i, item) in PAYLOAD.iter().enumerate() {
        progress(i as f32 / (total + 2.0), &extract_text(lang, item.name));
        let dest_dir = if item.subdir.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(item.subdir)
        };
        std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        GzDecoder::new(item.data)
            .read_to_end(&mut out)
            .map_err(|e| match lang {
                Lang::En => format!("corrupted payload ({}): {e}", item.name),
                Lang::Ru => format!("данные повреждены ({}): {e}", item.name),
            })?;
        std::fs::write(dest_dir.join(item.name), out).map_err(|e| e.to_string())?;
    }
    progress((total) / (total + 2.0), t(lang).registering);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let uninstaller = dir.join("uninstall.exe");
    std::fs::copy(&me, &uninstaller).map_err(|e| e.to_string())?;
    write_reg(dir)?;
    progress((total + 1.0) / (total + 2.0), t(lang).shortcuts);
    create_shortcuts(&dir.join("gnirehtet-gui.exe"), &uninstaller, desktop, start_menu)?;
    progress(1.0, t(lang).progress_done);
    Ok(())
}

fn write_reg(dir: &Path) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(UNINST_KEY).map_err(|e| e.to_string())?;
    key.set_value("DisplayName", &APP_NAME).map_err(|e| e.to_string())?;
    key.set_value("DisplayVersion", &APP_VERSION).map_err(|e| e.to_string())?;
    key.set_value("Publisher", &APP_NAME).map_err(|e| e.to_string())?;
    key.set_value("InstallLocation", &dir.display().to_string()).map_err(|e| e.to_string())?;
    key.set_value("DisplayIcon", &dir.join("gnirehtet-gui.exe").display().to_string()).map_err(|e| e.to_string())?;
    key.set_value(
        "UninstallString",
        &format!("\"{}\" --uninstall", dir.join("uninstall.exe").display()),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn ps_quote(path: &Path) -> String {
    path.display().to_string().replace('\'', "''")
}

fn create_shortcuts(exe: &Path, uninstaller: &Path, desktop: bool, start_menu: bool) -> Result<(), String> {
    let mut script = String::from("$ws = New-Object -ComObject WScript.Shell\n");
    if desktop {
        script.push_str(&format!(
            "$s = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Gnirehtet.lnk')); $s.TargetPath = '{}'; $s.Save()\n",
            ps_quote(exe)
        ));
    }
    if start_menu {
        script.push_str(&format!(
            "$sm = Join-Path ([Environment]::GetFolderPath('Programs')) 'Gnirehtet'; $null = New-Item -ItemType Directory -Force $sm\n$s = $ws.CreateShortcut((Join-Path $sm 'Gnirehtet.lnk')); $s.TargetPath = '{}'; $s.Save()\n$s = $ws.CreateShortcut((Join-Path $sm 'Удалить Gnirehtet.lnk')); $s.TargetPath = '{}'; $s.Save()\n",
            ps_quote(exe),
            ps_quote(uninstaller)
        ));
    }
    if !desktop && !start_menu {
        return Ok(());
    }
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    hidden(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

// ---------- удаление ----------

fn do_uninstall(dir: &Path, lang: Lang, progress: &dyn Fn(f32, &str)) -> Result<(), String> {
    progress(0.1, t(lang).removing_shortcuts);
    let script = "$ws = New-Object -ComObject WScript.Shell\nRemove-Item -Force -ErrorAction SilentlyContinue (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Gnirehtet.lnk')\nRemove-Item -Recurse -Force -ErrorAction SilentlyContinue (Join-Path ([Environment]::GetFolderPath('Programs')) 'Gnirehtet')\n";
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    hidden(&mut cmd);
    let _ = cmd.output();

    progress(0.4, t(lang).removing_files);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().map(|n| n.eq_ignore_ascii_case("uninstall.exe")).unwrap_or(false) {
                continue;
            }
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    progress(0.8, t(lang).cleaning_registry);
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINST_KEY);

    progress(1.0, t(lang).progress_done);
    schedule_self_delete(dir);
    Ok(())
}

fn schedule_self_delete(dir: &Path) {
    let exe = dir.join("uninstall.exe");
    let bat = std::env::temp_dir().join("gnirehtet-self-delete.bat");
    let script = format!(
        "@echo off
cd /d \"%TEMP%\"
for /l %%%%i in (1,1,10) do (
  ping -n 2 127.0.0.1 > nul
  del /f /q \"{}\" 2>nul
  if not exist \"{}\" goto done
)
:done
rmdir /s /q \"{}\"
del /f /q \"%~f0\"
",
        exe.display(),
        exe.display(),
        dir.display()
    );
    if std::fs::write(&bat, script).is_ok() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", &bat.display().to_string()]);
        hidden(&mut cmd);
        let _ = cmd.spawn();
    }
}

// ---------- UI-помощники ----------

fn brand(ui: &mut egui::Ui, lang: &mut Lang) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
        let y = rect.center().y;
        ui.painter().line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.5, TEXT));
        ui.painter().circle_filled(egui::pos2(rect.left() + 3.0, y), 3.0, TEXT);
        ui.painter().circle_filled(egui::pos2(rect.right() - 3.0, y), 3.0, POSITIVE);
        ui.add_space(8.0);
        ui.label(RichText::new(APP_NAME).size(16.0).color(TEXT));
        ui.label(RichText::new(APP_VERSION).monospace().size(12.0).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for option in [Lang::Ru, Lang::En] {
                let selected = *lang == option;
                let label = match option {
                    Lang::En => "English",
                    Lang::Ru => "Русский",
                };
                let resp = ui.add(
                    egui::Button::new(RichText::new(label).size(12.0).color(if selected {
                        Color32::from_rgb(0x11, 0x14, 0x1c)
                    } else {
                        SECONDARY
                    }))
                    .fill(if selected { TEXT } else { RAISED })
                    .corner_radius(CornerRadius::same(6)),
                );
                if resp.clicked() && !selected {
                    *lang = option;
                }
            }
        });
    });
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(22.0).color(TEXT));
}

fn lead(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(14.0).color(SECONDARY));
}

fn done_mark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 20.0, Color32::from_rgba_premultiplied(0x13, 0x31, 0x22, 255));
    let c = rect.center();
    let stroke = Stroke::new(2.0, POSITIVE);
    ui.painter().line_segment([egui::pos2(c.x - 8.0, c.y), egui::pos2(c.x - 2.0, c.y + 6.0)], stroke);
    ui.painter().line_segment([egui::pos2(c.x - 2.0, c.y + 6.0), egui::pos2(c.x + 9.0, c.y - 6.0)], stroke);
    ui.add_space(12.0);
}

fn error_line(ui: &mut egui::Ui, error: &Option<String>) {
    if let Some(e) = error {
        ui.label(RichText::new(e).size(13.0).color(NEGATIVE));
        ui.add_space(8.0);
    }
}

fn actions(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    primary_enabled(ui, text, true)
}

fn primary_enabled(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(13.0).color(Color32::from_rgb(0x11, 0x14, 0x1c)))
            .fill(TEXT)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn secondary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(SECONDARY))
            .fill(RAISED)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn setup_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = Color32::from_rgb(0x0e, 0x10, 0x17);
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
        style.spacing.button_padding = egui::vec2(14.0, 6.0);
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

// ---------- языки ----------

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    En,
    Ru,
}

struct T {
    setup_title: &'static str,
    uninstall_title: &'static str,
    welcome_lead: &'static str,
    welcome_body: &'static str,
    cancel: &'static str,
    next: &'static str,
    install_to: &'static str,
    what_to_install: &'static str,
    desktop_shortcut: &'static str,
    startmenu_shortcut: &'static str,
    always_note: &'static str,
    back: &'static str,
    install: &'static str,
    installing: &'static str,
    installed_title: &'static str,
    installed_summary: &'static str,
    run_app: &'static str,
    autostart_note: &'static str,
    done: &'static str,
    uninstall_question: &'static str,
    uninstall_lead: &'static str,
    uninstall_note: &'static str,
    uninstall_btn: &'static str,
    uninstalling: &'static str,
    uninstalled_title: &'static str,
    thanks: &'static str,
    close: &'static str,
    registering: &'static str,
    shortcuts: &'static str,
    progress_done: &'static str,
    removing_shortcuts: &'static str,
    removing_files: &'static str,
    cleaning_registry: &'static str,
}

fn t(lang: Lang) -> &'static T {
    match lang {
        Lang::En => &EN_T,
        Lang::Ru => &RU_T,
    }
}

fn extract_text(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Extracting: {name}"),
        Lang::Ru => format!("Распаковка: {name}"),
    }
}

fn create_failed(lang: Lang, path: &Path, err: &str) -> String {
    match lang {
        Lang::En => format!("cannot create {}: {err}", path.display()),
        Lang::Ru => format!("не удалось создать {}: {err}", path.display()),
    }
}

static EN_T: T = T {
    setup_title: "Install Gnirehtet",
    uninstall_title: "Uninstall Gnirehtet",
    welcome_lead: "USB internet from your PC to your phone.",
    welcome_body: "Everything is inside: adb, the phone client and the app itself. Nothing else to install.",
    cancel: "Cancel",
    next: "Next",
    install_to: "Install to",
    what_to_install: "What to install",
    desktop_shortcut: "Desktop shortcut",
    startmenu_shortcut: "Start menu shortcut",
    always_note: "The app, adb and the phone client are always installed.",
    back: "Back",
    install: "Install",
    installing: "Installing...",
    installed_title: "Gnirehtet installed",
    installed_summary: "Everything in one folder: the app, adb and the phone client. The phone connects over USB without extra software.",
    run_app: "Launch Gnirehtet",
    autostart_note: "Autostart at Windows sign-in is enabled in the app settings.",
    done: "Done",
    uninstall_question: "Uninstall Gnirehtet?",
    uninstall_lead: "The app, shortcuts and the entry in installed programs will be removed.",
    uninstall_note: "Settings in %APPDATA%\\local.gnirehtet.gui are kept.",
    uninstall_btn: "Uninstall",
    uninstalling: "Uninstalling...",
    uninstalled_title: "Gnirehtet removed",
    thanks: "Thanks for using it.",
    close: "Close",
    registering: "Registering",
    shortcuts: "Shortcuts",
    progress_done: "Done",
    removing_shortcuts: "Removing shortcuts",
    removing_files: "Removing files",
    cleaning_registry: "Cleaning the registry",
};

static RU_T: T = T {
    setup_title: "Установка Gnirehtet",
    uninstall_title: "Удаление Gnirehtet",
    welcome_lead: "Интернет с ПК на телефон по USB.",
    welcome_body: "Всё уже внутри: adb, клиент для телефона и само приложение. Ничего доустанавливать не нужно.",
    cancel: "Отмена",
    next: "Далее",
    install_to: "Куда установить",
    what_to_install: "Что установить",
    desktop_shortcut: "Ярлык на рабочем столе",
    startmenu_shortcut: "Ярлык в меню Пуск",
    always_note: "Приложение, adb и клиент для телефона устанавливаются всегда.",
    back: "Назад",
    install: "Установить",
    installing: "Установка...",
    installed_title: "Gnirehtet установлен",
    installed_summary: "Всё в одной папке: приложение, adb и клиент для телефона. Телефон подключится по USB без дополнительных программ.",
    run_app: "Запустить Gnirehtet",
    autostart_note: "Автозапуск при входе в Windows включается в настройках приложения.",
    done: "Готово",
    uninstall_question: "Удалить Gnirehtet?",
    uninstall_lead: "Будут удалены приложение, ярлыки и запись в списке установленных программ.",
    uninstall_note: "Настройки в %APPDATA%\\local.gnirehtet.gui останутся на месте.",
    uninstall_btn: "Удалить",
    uninstalling: "Удаление...",
    uninstalled_title: "Gnirehtet удалён",
    thanks: "Спасибо, что пользовались.",
    close: "Закрыть",
    registering: "Регистрация",
    shortcuts: "Ярлыки",
    progress_done: "Готово",
    removing_shortcuts: "Удаление ярлыков",
    removing_files: "Удаление файлов",
    cleaning_registry: "Очистка реестра",
};
