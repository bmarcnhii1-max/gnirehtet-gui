use crate::autostart;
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

pub fn tray_labels(phase: Phase, device: Option<&str>) -> (String, String) {
    let dev = device.unwrap_or("телефон");
    match phase {
        Phase::Active => (format!("Туннель активен · {dev}"), "Выключить туннель".into()),
        Phase::Off => ("Туннель выключен".into(), "Включить туннель".into()),
        Phase::Starting => ("Подключение...".into(), "Выключить туннель".into()),
        Phase::WaitingForDevice => ("Жду телефон...".into(), "Выключить туннель".into()),
        Phase::Error => ("Ошибка".into(), "Включить туннель".into()),
    }
}

pub struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    toggle: MenuItem,
    autostart: CheckMenuItem,
    phase: Option<Phase>,
}

impl Tray {
    pub fn new() -> Option<Tray> {
        let status = MenuItem::with_id("status", "Туннель выключен", false, None);
        let toggle = MenuItem::with_id(ID_TOGGLE, "Включить туннель", true, None);
        let restart = MenuItem::with_id(ID_RESTART, "Перезапустить", true, None);
        let open = MenuItem::with_id(ID_OPEN, "Открыть окно", true, None);
        let settings = MenuItem::with_id(ID_SETTINGS, "Настройки", true, None);
        let autostart_item = CheckMenuItem::with_id(ID_AUTOSTART, "Запуск при входе в Windows", true, autostart::enabled(), None);
        let quit = MenuItem::with_id(ID_QUIT, "Выход", true, None);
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
        Some(Tray { icon: tray, status, toggle, autostart: autostart_item, phase: None })
    }

    pub fn sync(&mut self, core: &Arc<Core>) {
        let st = core.state();
        let autostart_on = autostart::enabled();
        if self.autostart.is_checked() != autostart_on {
            self.autostart.set_checked(autostart_on);
        }
        if self.phase == Some(st.phase) {
            return;
        }
        self.phase = Some(st.phase);
        let (status_text, toggle_text) = tray_labels(st.phase, st.device.as_deref());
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
    fn labels_follow_phase_and_device() {
        let (status, toggle) = tray_labels(Phase::Active, Some("Pixel 7"));
        assert!(status.contains("Pixel 7"));
        assert_eq!(toggle, "Выключить туннель");
        let (_, toggle) = tray_labels(Phase::Off, None);
        assert_eq!(toggle, "Включить туннель");
        let (status, _) = tray_labels(Phase::WaitingForDevice, None);
        assert!(status.contains("телефон"));
    }
}
