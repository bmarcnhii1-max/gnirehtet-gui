use crate::conflicts::{self, describe_conflict, find_gnirehtet, proc_info, RELAY_PORT};
use crate::devices::{parse_adb_devices, Device, DeviceState};
use crate::diag;
use crate::kit::{adb_path, apk_path};
use crate::settings::Settings;
use eframe::egui;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const CLIENT_PACKAGE: &str = "com.genymobile.gnirehtet";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Phase {
    Off,
    Starting,
    Active,
    WaitingForDevice,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct TunnelState {
    pub phase: Phase,
    pub started_at: Option<u64>,
    pub pid: Option<u32>,
    pub device: Option<String>,
    pub message: Option<String>,
    pub conflict_pid: Option<u32>,
}

impl Default for TunnelState {
    fn default() -> Self {
        Self { phase: Phase::Off, started_at: None, pid: None, device: None, message: None, conflict_pid: None }
    }
}

#[derive(Clone, Debug)]
pub enum PhaseEvent {
    SpawnOk,
    DeviceConnected,
    ExitOk,
    ExitError(String),
    StopRequested,
}

pub fn next_phase(current: Phase, ev: PhaseEvent) -> Phase {
    use Phase::*;
    use PhaseEvent::*;
    match ev {
        StopRequested => Off,
        SpawnOk => match current { Off | Error => Starting, p => p },
        DeviceConnected => match current { Starting | WaitingForDevice => Active, p => p },
        ExitOk => Off,
        ExitError(_) => Error,
    }
}

/// Сверяет фазу с фактами: жив ли relay, держит ли он порт, подключён ли телефон.
pub fn reconcile(phase: Phase, relay_alive: bool, port_ours: bool, device_connected: bool) -> Phase {
    if !relay_alive {
        return match phase {
            Phase::Off => Phase::Off,
            Phase::Error => Phase::Error,
            _ => Phase::WaitingForDevice,
        };
    }
    if !device_connected {
        return Phase::WaitingForDevice;
    }
    if port_ours {
        Phase::Active
    } else {
        Phase::Starting
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct LogEntry {
    pub ts: Option<String>,
    pub message: String,
}

fn entry(message: impl Into<String>) -> LogEntry {
    LogEntry { ts: None, message: message.into() }
}

fn serial_prefix(serial: Option<&str>) -> Vec<String> {
    match serial {
        Some(s) => vec!["-s".to_string(), s.to_string()],
        None => Vec::new(),
    }
}

pub fn install_check_args(serial: Option<&str>) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(["shell", "dumpsys", "package", CLIENT_PACKAGE].iter().map(|s| s.to_string()));
    v
}

pub fn install_args(serial: Option<&str>, apk: &Path) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(["install", "-r"].iter().map(|s| s.to_string()));
    v.push(apk.display().to_string());
    v
}

pub fn tunnel_args(serial: Option<&str>, port: u16) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(["reverse", "localabstract:gnirehtet"].iter().map(|s| s.to_string()));
    v.push(format!("tcp:{port}"));
    v
}

pub fn tunnel_remove_args(serial: Option<&str>) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(["reverse", "--remove", "localabstract:gnirehtet"].iter().map(|s| s.to_string()));
    v
}

pub fn client_start_args(serial: Option<&str>) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(
        [
            "shell",
            "am",
            "start",
            "-a",
            "com.genymobile.gnirehtet.START",
            "-n",
            "com.genymobile.gnirehtet/.GnirehtetActivity",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    v
}

pub fn client_stop_args(serial: Option<&str>) -> Vec<String> {
    let mut v = serial_prefix(serial);
    v.extend(
        [
            "shell",
            "am",
            "start",
            "-a",
            "com.genymobile.gnirehtet.STOP",
            "-n",
            "com.genymobile.gnirehtet/.GnirehtetActivity",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    v
}

static SINK: OnceLock<Arc<Core>> = OnceLock::new();

pub fn init_logging(core: &Arc<Core>) {
    let _ = SINK.set(core.clone());
    let _ = log::set_logger(&RelayLogger);
    log::set_max_level(log::LevelFilter::Info);
}

struct RelayLogger;

impl log::Log for RelayLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Some(core) = SINK.get() else { return };
        let message = format!("{}: {}", record.target(), record.args());
        if message.contains("Client #") && message.to_lowercase().contains("connected") {
            core.apply_event(PhaseEvent::DeviceConnected);
        }
        core.push_log(LogEntry { ts: None, message });
    }

    fn flush(&self) {}
}

pub struct Core {
    pub ctx: egui::Context,
    pub state: Mutex<TunnelState>,
    pub user_stopped: AtomicBool,
    pub journal: Mutex<VecDeque<LogEntry>>,
    pub devices: Mutex<Vec<Device>>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub kit: Option<PathBuf>,
    pub relay_stop: Mutex<Option<Arc<AtomicBool>>>,
    pub relay_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    pub relay_running: AtomicBool,
}

impl Core {
    pub fn new(ctx: egui::Context, settings: Settings, settings_path: PathBuf, kit: Option<PathBuf>) -> Self {
        Self {
            ctx,
            state: Mutex::new(TunnelState::default()),
            user_stopped: AtomicBool::new(false),
            journal: Mutex::new(VecDeque::new()),
            devices: Mutex::new(Vec::new()),
            settings: Mutex::new(settings),
            settings_path,
            kit,
            relay_stop: Mutex::new(None),
            relay_thread: Mutex::new(None),
            relay_running: AtomicBool::new(false),
        }
    }

    pub fn state(&self) -> TunnelState {
        self.state.lock().unwrap().clone()
    }

    pub fn devices(&self) -> Vec<Device> {
        self.devices.lock().unwrap().clone()
    }

    pub fn journal(&self) -> Vec<LogEntry> {
        self.journal.lock().unwrap().iter().cloned().collect()
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self) {
        let s = self.settings();
        let _ = crate::settings::save_settings(&self.settings_path, &s);
    }

    pub fn push_log(&self, item: LogEntry) {
        let mut j = self.journal.lock().unwrap();
        j.push_back(item);
        while j.len() > 300 {
            j.pop_front();
        }
        drop(j);
        self.ctx.request_repaint();
    }

    fn apply_event(&self, ev: PhaseEvent) {
        let mut st = self.state.lock().unwrap();
        let next = next_phase(st.phase, ev.clone());
        if next == st.phase && !matches!(ev, PhaseEvent::ExitError(_)) {
            return;
        }
        st.phase = next;
        match &ev {
            PhaseEvent::SpawnOk => {
                st.started_at = Some(now_secs());
                st.message = None;
                st.conflict_pid = None;
            }
            PhaseEvent::ExitError(m) => {
                st.message = Some(m.clone());
                st.started_at = None;
                st.pid = None;
            }
            PhaseEvent::ExitOk => {
                st.started_at = None;
                st.pid = None;
            }
            PhaseEvent::StopRequested => {
                st.started_at = None;
                st.pid = None;
                st.message = None;
                st.conflict_pid = None;
            }
            _ => {}
        }
        diag::log(&format!("phase {:?} message={:?}", st.phase, st.message));
        drop(st);
        self.ctx.request_repaint();
    }

    pub fn relay_alive(&self) -> bool {
        // Флаг переживает stop(), который забирает handle потока:
        // пока поток relay реально работает, не считаем порт чужим.
        if self.relay_running.load(Ordering::SeqCst) {
            return true;
        }
        self.relay_thread
            .lock()
            .unwrap()
            .as_ref()
            .map(|h| !h.is_finished())
            .unwrap_or(false)
    }

    pub fn start(self: &Arc<Self>) -> Result<(), String> {
        if self.relay_alive() {
            return Ok(());
        }
        if let Some(pid) = conflicts::port_owner_pid(RELAY_PORT) {
            let lang = self.settings().language;
            if pid == std::process::id() {
                // Порт держит наш же процесс, но relay-потока уже нет:
                // это не конфликт с другой программой, а зависший сокет.
                let msg = lang.relay_stuck(RELAY_PORT);
                self.apply_event(PhaseEvent::ExitError(msg.clone()));
                return Err(msg);
            }
            let info = proc_info(pid);
            let is_gnirehtet = !find_gnirehtet(std::slice::from_ref(&info)).is_empty();
            let msg = describe_conflict(lang, Some(&info), RELAY_PORT).unwrap_or_default();
            self.state.lock().unwrap().conflict_pid = if is_gnirehtet { Some(pid) } else { None };
            self.apply_event(PhaseEvent::ExitError(msg.clone()));
            return Err(msg);
        }
        let Some(kit) = self.kit.clone() else {
            let msg = crate::lang::strings(self.settings().language).kit_not_found.to_string();
            self.apply_event(PhaseEvent::ExitError(msg.clone()));
            return Err(msg);
        };
        let stop = Arc::new(AtomicBool::new(false));
        *self.relay_stop.lock().unwrap() = Some(stop.clone());
        self.user_stopped.store(false, Ordering::SeqCst);
        self.state.lock().unwrap().pid = Some(std::process::id());
        self.apply_event(PhaseEvent::SpawnOk);
        let core = self.clone();
        self.relay_running.store(true, Ordering::SeqCst);
        let handle = std::thread::spawn(move || {
            diag::log("relay thread started");
            match relaylib::relay_with_stop(RELAY_PORT, stop) {
                Ok(()) => core.apply_event(PhaseEvent::ExitOk),
                Err(e) => {
                    diag::log(&format!("relay error: {e}"));
                    core.apply_event(PhaseEvent::ExitError(format!("relay: {e}")));
                }
            }
            core.relay_running.store(false, Ordering::SeqCst);
        });
        *self.relay_thread.lock().unwrap() = Some(handle);
        self.start_client(&kit);
        Ok(())
    }

    fn start_client(self: &Arc<Self>, kit: &Path) {
        let adb = adb_path(kit);
        let apk = apk_path(kit);
        let serial = self.devices().into_iter().find(|d| d.state == DeviceState::Device).map(|d| d.serial);
        let core = self.clone();
        std::thread::spawn(move || {
            let t = crate::lang::strings(core.settings().language);
            core.push_log(entry(t.checking_client));
            let installed = adb_output(&adb, &install_check_args(serial.as_deref()))
                .map(|o| o.contains("versionCode"))
                .unwrap_or(false);
            if !installed {
                core.push_log(entry(t.installing_client));
                if adb_output(&adb, &install_args(serial.as_deref(), &apk)).is_none() {
                    core.push_log(entry(t.install_failed));
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            adb_output(&adb, &tunnel_args(serial.as_deref(), RELAY_PORT));
            adb_output(&adb, &client_start_args(serial.as_deref()));
        });
    }

    pub fn stop(self: &Arc<Self>) {
        self.user_stopped.store(true, Ordering::SeqCst);
        if let Some(stop) = self.relay_stop.lock().unwrap().take() {
            stop.store(true, Ordering::SeqCst);
        }
        let handle = self.relay_thread.lock().unwrap().take();
        self.apply_event(PhaseEvent::StopRequested);
        if let Some(kit) = self.kit.clone() {
            let adb = adb_path(&kit);
            let serial = self.devices().into_iter().find(|d| d.state == DeviceState::Device).map(|d| d.serial);
            adb_cleanup(&adb, &client_stop_args(serial.as_deref()));
            adb_cleanup(&adb, &tunnel_remove_args(serial.as_deref()));
        }
        std::thread::spawn(move || {
            if let Some(h) = handle {
                let _ = h.join();
            }
        });
    }

    pub fn restart(self: &Arc<Self>) -> Result<(), String> {
        self.stop();
        let _ = wait_port_free(RELAY_PORT, Duration::from_secs(5));
        self.start()
    }

    pub fn stop_foreign(self: &Arc<Self>, pid: u32) -> Result<(), String> {
        let info = proc_info(pid);
        if find_gnirehtet(std::slice::from_ref(&info)).is_empty() {
            return Err(crate::lang::strings(self.settings().language).not_gnirehtet.into());
        }
        conflicts::kill_pid(pid)?;
        let _ = wait_port_free(RELAY_PORT, Duration::from_secs(5));
        self.start()
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

/// Запускает команду скрыто и возвращает stdout, не зависая на унаследованных пайпах
/// (adb.exe оставляет фоновый сервер, который держит пайп открытым).
fn run_capture_timeout(mut cmd: Command, secs: u64) -> Option<String> {
    let path = std::env::temp_dir().join(format!(
        "gnirehtet-cmd-{}-{}.txt",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let file = std::fs::File::create(&path).ok()?;
    cmd.stdin(Stdio::null()).stdout(Stdio::from(file)).stderr(Stdio::null());
    hidden(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let out = std::fs::read_to_string(&path).ok();
    let _ = std::fs::remove_file(&path);
    out
}

fn adb_output(adb: &Path, args: &[String]) -> Option<String> {
    let mut cmd = Command::new(adb);
    cmd.args(args);
    run_capture_timeout(cmd, 15)
}

fn adb_cleanup(adb: &Path, args: &[String]) {
    let mut cmd = Command::new(adb);
    cmd.args(args);
    let _ = run_capture_timeout(cmd, 5);
}

fn wait_port_free(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if conflicts::port_owner_pid(port).is_none() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub fn spawn_poller(core: Arc<Core>) {
    std::thread::spawn(move || {
        let Some(kit) = core.kit.clone() else { return };
        let mut last_connected: Option<String> = None;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let mut cmd = Command::new(adb_path(&kit));
            cmd.args(["devices", "-l"]);
            let text = run_capture_timeout(cmd, 3).unwrap_or_default();
            let devices = parse_adb_devices(&text);
            *core.devices.lock().unwrap() = devices.clone();
            core.ctx.request_repaint();
            let connected = devices.iter().find(|d| d.state == DeviceState::Device).cloned();
            if let Some(dev) = &connected {
                core.state.lock().unwrap().device =
                    Some(dev.model.clone().unwrap_or_else(|| dev.serial.clone()));
            }
            let relay_alive = core.relay_alive();
            let owner = conflicts::port_owner_pid(RELAY_PORT);
            let owner_is_self = owner == Some(std::process::id());
            let port_ours = relay_alive && owner_is_self;
            let phase = core.state.lock().unwrap().phase;
            let stopped_by_user = core.user_stopped.load(Ordering::SeqCst);
            let next = if stopped_by_user {
                phase
            } else {
                reconcile(phase, relay_alive, port_ours, connected.is_some())
            };
            if next != phase {
                core.state.lock().unwrap().phase = next;
                diag::log(&format!("reconcile -> {next:?}"));
                core.ctx.request_repaint();
            }
            let serial = connected.as_ref().map(|d| d.serial.clone());
            let reconnected = serial.is_some() && last_connected.is_none();
            if reconnected {
                let restart_on_disconnect = core.settings.lock().unwrap().restart_on_disconnect;
                let (now_phase, conflict) = {
                    let st = core.state.lock().unwrap();
                    (st.phase, st.conflict_pid.is_some())
                };
                if restart_on_disconnect && now_phase == Phase::Error && !conflict && !owner_is_self {
                    diag::log("device reconnected, restarting tunnel");
                    let _ = core.restart();
                }
            }
            last_connected = serial;
            let auto = core.settings.lock().unwrap().auto_start_on_device;
            let phase = core.state.lock().unwrap().phase;
            if auto && phase == Phase::Off && connected.is_some() && !stopped_by_user {
                if let Err(e) = core.start() {
                    diag::log(&format!("auto start failed: {e}"));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_transitions() {
        use Phase::*;
        use PhaseEvent::*;
        assert_eq!(next_phase(Off, SpawnOk), Starting);
        assert_eq!(next_phase(Starting, DeviceConnected), Active);
        assert_eq!(next_phase(WaitingForDevice, DeviceConnected), Active);
        assert_eq!(next_phase(Starting, ExitError("x".into())), Error);
        assert_eq!(next_phase(Active, StopRequested), Off);
        assert_eq!(next_phase(Error, SpawnOk), Starting);
        assert_eq!(next_phase(Active, ExitError("crash".into())), Error);
        assert_eq!(next_phase(Active, DeviceConnected), Active);
    }

    #[test]
    fn captures_command_output() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "echo hello"]);
        let out = run_capture_timeout(cmd, 5).unwrap();
        assert!(out.contains("hello"));
    }

    #[test]
    fn reconcile_promotes_when_port_owned_and_device_connected() {
        use Phase::*;
        assert_eq!(reconcile(Starting, true, true, true), Active);
        assert_eq!(reconcile(Starting, true, false, true), Starting);
        assert_eq!(reconcile(Active, true, true, false), WaitingForDevice);
        assert_eq!(reconcile(WaitingForDevice, true, true, true), Active);
        assert_eq!(reconcile(Active, false, false, true), WaitingForDevice);
        assert_eq!(reconcile(Off, false, false, false), Off);
        assert_eq!(reconcile(Error, false, false, true), Error);
    }

    #[test]
    fn builds_client_and_tunnel_args() {
        assert_eq!(
            client_start_args(Some("ABC")),
            vec![
                "-s", "ABC", "shell", "am", "start", "-a",
                "com.genymobile.gnirehtet.START", "-n",
                "com.genymobile.gnirehtet/.GnirehtetActivity"
            ]
        );
        assert_eq!(
            client_stop_args(None),
            vec![
                "shell", "am", "start", "-a",
                "com.genymobile.gnirehtet.STOP", "-n",
                "com.genymobile.gnirehtet/.GnirehtetActivity"
            ]
        );
        assert_eq!(
            tunnel_args(None, 31416),
            vec!["reverse", "localabstract:gnirehtet", "tcp:31416"]
        );
        assert_eq!(
            tunnel_remove_args(None),
            vec!["reverse", "--remove", "localabstract:gnirehtet"]
        );
        assert_eq!(
            install_args(Some("ABC"), Path::new("C:\\kit\\gnirehtet.apk")),
            vec!["-s", "ABC", "install", "-r", "C:\\kit\\gnirehtet.apk"]
        );
        assert_eq!(
            install_check_args(None),
            vec!["shell", "dumpsys", "package", "com.genymobile.gnirehtet"]
        );
    }
}
