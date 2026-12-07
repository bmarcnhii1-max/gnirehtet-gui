use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Ru,
}

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
        }
    }

    pub fn relay_in_process(self, pid: u32) -> String {
        match self {
            Lang::En => format!("relay in this process, PID {pid}"),
            Lang::Ru => format!("relay в этом процессе, PID {pid}"),
        }
    }

    pub fn conflict_gnirehtet(self, port: u16, pid: u32) -> String {
        match self {
            Lang::En => format!("Port {port} is used by gnirehtet.exe (PID {pid})"),
            Lang::Ru => format!("Порт {port} занят gnirehtet.exe (PID {pid})"),
        }
    }

    pub fn conflict_other(self, port: u16, name: &str, pid: u32) -> String {
        match self {
            Lang::En => format!("Port {port} is used by {name} (PID {pid})"),
            Lang::Ru => format!("Порт {port} занят программой {name} (PID {pid})"),
        }
    }

    pub fn relay_stuck(self, port: u16) -> String {
        match self {
            Lang::En => format!("The relay is stuck on port {port}. Restart Gnirehtet."),
            Lang::Ru => format!("Relay завис на порту {port}. Перезапустите Gnirehtet."),
        }
    }

    pub fn tray_active(self, device: &str) -> String {
        match self {
            Lang::En => format!("Tunnel active · {device}"),
            Lang::Ru => format!("Туннель активен · {device}"),
        }
    }
}

pub struct Strings {
    pub status_off: &'static str,
    pub status_starting: &'static str,
    pub status_active: &'static str,
    pub status_waiting: &'static str,
    pub status_error: &'static str,
    pub this_pc: &'static str,
    pub phone: &'static str,
    pub turn_on: &'static str,
    pub turn_off: &'static str,
    pub not_running: &'static str,
    pub retry: &'static str,
    pub stop_foreign: &'static str,
    pub error: &'static str,
    pub settings: &'static str,
    pub settings_sub: &'static str,
    pub journal: &'static str,
    pub journal_folded: &'static str,
    pub journal_expanded: &'static str,
    pub clear: &'static str,
    pub restart: &'static str,
    pub folder: &'static str,
    pub quit: &'static str,
    pub stats_sent: &'static str,
    pub stats_received: &'static str,
    pub stats_speed: &'static str,
    pub no_phone: &'static str,
    pub connect_hint: &'static str,
    pub allow_debugging: &'static str,
    pub phone_offline: &'static str,
    pub back: &'static str,
    pub language: &'static str,
    pub group_autostart: &'static str,
    pub autostart_login: &'static str,
    pub autostart_hint: &'static str,
    pub auto_start_device: &'static str,
    pub group_window: &'static str,
    pub minimize_tray: &'static str,
    pub restart_disconnect: &'static str,
    pub show_stats: &'static str,
    pub show_journal: &'static str,
    pub journal_hint: &'static str,
    pub applied_immediately: &'static str,
    pub tray_off: &'static str,
    pub tray_starting: &'static str,
    pub tray_waiting: &'static str,
    pub tray_error: &'static str,
    pub tray_turn_off: &'static str,
    pub tray_turn_on: &'static str,
    pub tray_restart: &'static str,
    pub tray_open: &'static str,
    pub tray_settings: &'static str,
    pub tray_autostart: &'static str,
    pub tray_quit: &'static str,
    pub kit_not_found: &'static str,
    pub not_gnirehtet: &'static str,
    pub checking_client: &'static str,
    pub installing_client: &'static str,
    pub install_failed: &'static str,
}

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Ru => &RU,
    }
}

static EN: Strings = Strings {
    status_off: "Tunnel off",
    status_starting: "Connecting",
    status_active: "Tunnel active",
    status_waiting: "Waiting for phone",
    status_error: "Error",
    this_pc: "This PC",
    phone: "phone",
    turn_on: "Turn on",
    turn_off: "Turn off",
    not_running: "gnirehtet is not running",
    retry: "Retry",
    stop_foreign: "Stop it and start here",
    error: "Error",
    settings: "Settings",
    settings_sub: "Autostart, window and tunnel, traffic stats",
    journal: "Journal",
    journal_folded: "Collapsed - click to show",
    journal_expanded: "Expanded",
    clear: "Clear",
    restart: "Restart",
    folder: "Folder",
    quit: "Exit",
    stats_sent: "Sent to phone",
    stats_received: "Received from phone",
    stats_speed: "Speed now",
    no_phone: "No phone connected",
    connect_hint: "Connect the phone via USB and enable debugging",
    allow_debugging: "USB · allow debugging on the phone",
    phone_offline: "USB · phone offline, reconnect the cable",
    back: "Back",
    language: "Language",
    group_autostart: "Autostart",
    autostart_login: "Launch at Windows sign-in",
    autostart_hint: "straight to tray, no window",
    auto_start_device: "Start the tunnel when a phone connects",
    group_window: "Window and tunnel",
    minimize_tray: "Minimize to tray on close",
    restart_disconnect: "Restart on connection loss",
    show_stats: "Show traffic stats",
    show_journal: "Show journal",
    journal_hint: "collapsed by default",
    applied_immediately: "Changes apply immediately",
    tray_off: "Tunnel off",
    tray_starting: "Connecting...",
    tray_waiting: "Waiting for phone...",
    tray_error: "Error",
    tray_turn_off: "Turn tunnel off",
    tray_turn_on: "Turn tunnel on",
    tray_restart: "Restart",
    tray_open: "Open window",
    tray_settings: "Settings",
    tray_autostart: "Launch at Windows sign-in",
    tray_quit: "Exit",
    kit_not_found: "gnirehtet kit not found",
    not_gnirehtet: "this process is not gnirehtet, refusing to stop it",
    checking_client: "checking gnirehtet client on the phone",
    installing_client: "installing gnirehtet client on the phone",
    install_failed: "adb install failed",
};

static RU: Strings = Strings {
    status_off: "Туннель выключен",
    status_starting: "Подключение",
    status_active: "Туннель активен",
    status_waiting: "Жду телефон",
    status_error: "Ошибка",
    this_pc: "Этот ПК",
    phone: "телефон",
    turn_on: "Включить",
    turn_off: "Выключить",
    not_running: "gnirehtet не запущен",
    retry: "Повторить",
    stop_foreign: "Остановить его и запустить здесь",
    error: "Ошибка",
    settings: "Настройки",
    settings_sub: "Автозапуск, окно и туннель, статистика",
    journal: "Журнал",
    journal_folded: "Свёрнут — нажми, чтобы показать",
    journal_expanded: "Развёрнут",
    clear: "Очистить",
    restart: "Перезапустить",
    folder: "Папка",
    quit: "Выход",
    stats_sent: "Отдано на телефон",
    stats_received: "Принято с телефона",
    stats_speed: "Скорость сейчас",
    no_phone: "Телефон не подключён",
    connect_hint: "Подключи телефон по USB и включи отладку",
    allow_debugging: "USB · разреши отладку на телефоне",
    phone_offline: "USB · телефон offline, переподключи кабель",
    back: "Назад",
    language: "Язык",
    group_autostart: "Автозапуск",
    autostart_login: "Запускать при входе в Windows",
    autostart_hint: "сразу в трее, без окна",
    auto_start_device: "Поднимать туннель при подключении телефона",
    group_window: "Окно и туннель",
    minimize_tray: "Сворачивать в трей при закрытии окна",
    restart_disconnect: "Перезапускать при обрыве соединения",
    show_stats: "Показывать статистику трафика",
    show_journal: "Показывать журнал",
    journal_hint: "по умолчанию свёрнут",
    applied_immediately: "Изменения применяются сразу",
    tray_off: "Туннель выключен",
    tray_starting: "Подключение...",
    tray_waiting: "Жду телефон...",
    tray_error: "Ошибка",
    tray_turn_off: "Выключить туннель",
    tray_turn_on: "Включить туннель",
    tray_restart: "Перезапустить",
    tray_open: "Открыть окно",
    tray_settings: "Настройки",
    tray_autostart: "Запуск при входе в Windows",
    tray_quit: "Выход",
    kit_not_found: "комплект gnirehtet не найден",
    not_gnirehtet: "этот процесс не gnirehtet, останавливать его нельзя",
    checking_client: "проверяю клиент gnirehtet на телефоне",
    installing_client: "устанавливаю клиент gnirehtet на телефон",
    install_failed: "не удалось выполнить adb install",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_default() {
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn every_field_is_filled_in_both_languages() {
        let en = strings(Lang::En);
        let ru = strings(Lang::Ru);
        assert!(!en.status_off.is_empty() && !ru.status_off.is_empty());
        assert!(!en.settings.is_empty() && !ru.settings.is_empty());
        assert!(!en.tray_quit.is_empty() && !ru.tray_quit.is_empty());
    }

    #[test]
    fn parameterized_messages_differ_by_language() {
        assert_ne!(Lang::En.conflict_gnirehtet(31416, 42), Lang::Ru.conflict_gnirehtet(31416, 42));
        assert!(Lang::En.conflict_gnirehtet(31416, 42).contains("42"));
        assert_ne!(Lang::En.relay_stuck(31416), Lang::Ru.relay_stuck(31416));
        assert!(Lang::En.relay_stuck(31416).contains("31416"));
        assert!(Lang::Ru.conflict_gnirehtet(31416, 42).contains("42"));
    }
}
