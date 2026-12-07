use crate::autostart;
use crate::lang::{strings, Lang};
use crate::tunnel::{Core, Phase};
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_TOGGLE: &str = "toggle";
pub const ID_RESTART: &str = "restart";
pub const ID_OPEN: &str = "open";
pub const ID_SETTINGS: &str = "settings";
pub const ID_AUTOSTART: &str = "autostart";
pub const ID_QUIT: &str = "quit";

pub fn tray_color(phase: Phase) -> [u8; 4] {
    match phase {
        Phase::Active => [0x4c, 0xc3, 0x8a, 255],
        Phase::Off => [0x7a, 0x82, 0x96, 255],
        Phase::Starting | Phase::WaitingForDevice => [0xd9, 0xa4, 0x41, 255],
        Phase::Error => [0xe5, 0x48, 0x4d, 255],
    }
}

fn put(buf: &mut [u8], size: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
        return;
    }
    let i = ((y as u32 * size + x as u32) * 4) as usize;
    buf[i..i + 4].copy_from_slice(&rgba);
}

pub fn tray_rgba(phase: Phase) -> (Vec<u8>, u32, u32) {
    const SIZE: u32 = 32;
    let mut buf = vec![0u8; (SIZE * SIZE * 4) as usize];
    let ink = [0xee, 0xf0, 0xf5, 255];
    let accent = tray_color(phase);
    for x in 4..28 {
        for y in 15..17 {
            put(&mut buf, SIZE, x, y, ink);
        }
    }
    for (cx, color) in [(6i32, ink), (26i32, accent)] {
        for dx in -4i32..=4 {
            for dy in -4i32..=4 {
                if dx * dx + dy * dy <= 16 {
                    put(&mut buf, SIZE, cx + dx, 16 + dy, color);
                }
            }
        }
    }
    (buf, SIZE, SIZE)
}

pub fn tray_labels(lang: Lang, phase: Phase, device: Option<&str>) -> (String, String) {
    let t = strings(lang);
    let dev = device.unwrap_or(t.phone);
    match phase {
        Phase::Active => (lang.tray_active(dev), t.tray_turn_off.to_string()),
        Phase::Off => (t.tray_off.to_string(), t.tray_turn_on.to_string()),
        Phase::Starting => (t.tray_starting.to_string(), t.tray_turn_off.to_string()),
        Phase::WaitingForDevice => (t.tray_waiting.to_string(), t.tray_turn_off.to_string()),
        Phase::Error => (t.tray_error.to_string(), t.tray_turn_on.to_string()),
    }
}

pub struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    toggle: MenuItem,
    restart: MenuItem,
    open: MenuItem,
    settings: MenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
    phase: Option<Phase>,
    lang: Option<Lang>,
}

impl Tray {
    pub fn new(lang: Lang) -> Option<Tray> {
        let t = strings(lang);
        let status = MenuItem::with_id("status", t.tray_off, false, None);
        let toggle = MenuItem::with_id(ID_TOGGLE, t.tray_turn_on, true, None);
        let restart = MenuItem::with_id(ID_RESTART, t.tray_restart, true, None);
        let open = MenuItem::with_id(ID_OPEN, t.tray_open, true, None);
        let settings = MenuItem::with_id(ID_SETTINGS, t.tray_settings, true, None);
        let autostart_item = CheckMenuItem::with_id(ID_AUTOSTART, t.tray_autostart, true, autostart::enabled(), None);
        let quit = MenuItem::with_id(ID_QUIT, t.tray_quit, true, None);
        let menu = Menu::new();
        let _ = menu.append_items(&[&status, &toggle, &restart, &open, &settings, &autostart_item, &quit]);
        let (rgba, w, h) = tray_rgba(Phase::Off);
        let icon = Icon::from_rgba(rgba, w, h).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Gnirehtet")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(Tray {
            icon: tray,
            status,
            toggle,
            restart,
            open,
            settings,
            autostart: autostart_item,
            quit,
            phase: None,
            lang: Some(lang),
        })
    }

    pub fn sync(&mut self, core: &Arc<Core>) {
        let lang = core.settings().language;
        let st = core.state();
        let autostart_on = autostart::enabled();
        if self.autostart.is_checked() != autostart_on {
            self.autostart.set_checked(autostart_on);
        }
        let lang_changed = self.lang != Some(lang);
        if !lang_changed && self.phase == Some(st.phase) {
            return;
        }
        let t = strings(lang);
        if lang_changed {
            self.lang = Some(lang);
            self.restart.set_text(t.tray_restart);
            self.open.set_text(t.tray_open);
            self.settings.set_text(t.tray_settings);
            self.autostart.set_text(t.tray_autostart);
            self.quit.set_text(t.tray_quit);
            self.phase = None;
        }
        self.phase = Some(st.phase);
        let (status_text, toggle_text) = tray_labels(lang, st.phase, st.device.as_deref());
        self.status.set_text(status_text.clone());
        self.toggle.set_text(toggle_text);
        let _ = self.icon.set_tooltip(Some(format!("Gnirehtet · {status_text}")));
        let (rgba, w, h) = tray_rgba(st.phase);
        if let Ok(icon) = Icon::from_rgba(rgba, w, h) {
            let _ = self.icon.set_icon(Some(icon));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_color_per_phase() {
        assert_eq!(tray_color(Phase::Active), [0x4c, 0xc3, 0x8a, 255]);
        assert_eq!(tray_color(Phase::Off), [0x7a, 0x82, 0x96, 255]);
        assert_eq!(tray_color(Phase::Starting), [0xd9, 0xa4, 0x41, 255]);
        assert_eq!(tray_color(Phase::WaitingForDevice), [0xd9, 0xa4, 0x41, 255]);
        assert_eq!(tray_color(Phase::Error), [0xe5, 0x48, 0x4d, 255]);
    }

    #[test]
    fn tray_rgba_has_32x32x4_bytes() {
        let (buf, w, h) = tray_rgba(Phase::Active);
        assert_eq!((w, h), (32, 32));
        assert_eq!(buf.len(), 32 * 32 * 4);
    }

    #[test]
    fn right_dot_uses_phase_color() {
        for phase in [Phase::Active, Phase::Error, Phase::Off] {
            let (buf, w, _) = tray_rgba(phase);
            let idx = ((16 * w) + 26) as usize * 4;
            let px = [buf[idx], buf[idx + 1], buf[idx + 2], buf[idx + 3]];
            assert_eq!(px, tray_color(phase), "phase {phase:?}");
        }
    }

    #[test]
    fn labels_follow_phase_device_and_language() {
        let (status, toggle) = tray_labels(Lang::En, Phase::Active, Some("Pixel 7"));
        assert!(status.contains("Pixel 7"));
        assert!(status.contains("active"));
        assert_eq!(toggle, "Turn tunnel off");
        let (status, toggle) = tray_labels(Lang::Ru, Phase::Active, Some("Pixel 7"));
        assert!(status.contains("активен"));
        assert_eq!(toggle, "Выключить туннель");
        let (_, toggle) = tray_labels(Lang::En, Phase::Off, None);
        assert_eq!(toggle, "Turn tunnel on");
        let (status, _) = tray_labels(Lang::Ru, Phase::WaitingForDevice, None);
        assert!(status.contains("телефон"));
    }
}
