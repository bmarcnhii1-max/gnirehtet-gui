use std::path::PathBuf;
use std::process::{Command, Stdio};
use sysinfo::{Pid, System};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const RELAY_PORT: u16 = 31416;

#[derive(Clone, Debug, PartialEq)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
}

fn is_gnirehtet_name(name: &str) -> bool {
    name.to_ascii_lowercase().trim_end_matches(".exe") == "gnirehtet"
}

pub fn parse_netstat(output: &str, port: u16) -> Option<u32> {
    for line in output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("TCP") {
            continue;
        }
        if cols[3] != "LISTENING" || cols[1].starts_with('[') {
            continue;
        }
        let local_port = cols[1].rsplit(':').next().and_then(|s| s.parse::<u16>().ok());
        if local_port == Some(port) {
            if let Ok(pid) = cols[4].parse::<u32>() {
                return Some(pid);
            }
        }
    }
    None
}

pub fn find_gnirehtet(procs: &[ProcInfo]) -> Vec<ProcInfo> {
    procs.iter().filter(|p| is_gnirehtet_name(&p.name)).cloned().collect()
}

pub fn describe_conflict(lang: crate::lang::Lang, owner: Option<&ProcInfo>, port: u16) -> Option<String> {
    owner.map(|p| {
        if is_gnirehtet_name(&p.name) {
            lang.conflict_gnirehtet(port, p.pid)
        } else {
            lang.conflict_other(port, &p.name, p.pid)
        }
    })
}

pub fn port_owner_pid(port: u16) -> Option<u32> {
    let mut cmd = Command::new("netstat");
    cmd.args(["-ano", "-p", "tcp"]).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    parse_netstat(&String::from_utf8_lossy(&out.stdout), port)
}

pub fn proc_info(pid: u32) -> ProcInfo {
    let Ok(sys) = System::new_all() else {
        return ProcInfo { pid, name: "неизвестный процесс".into(), exe: None };
    };
    match sys.process(Pid::from_u32(pid)) {
        Some(p) => ProcInfo {
            pid,
            name: p.name().to_string_lossy().to_string(),
            exe: p.exe().map(|e| e.to_path_buf()),
        },
        None => ProcInfo { pid, name: "неизвестный процесс".into(), exe: None },
    }
}

pub fn kill_pid(pid: u32) -> Result<(), String> {
    let sys = System::new_all().map_err(|e| e.to_string())?;
    let p = sys.process(Pid::from_u32(pid)).ok_or_else(|| format!("процесс {pid} не найден"))?;
    if p.kill() {
        Ok(())
    } else {
        Err(format!("не удалось завершить процесс {pid}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETSTAT: &str = "\r
Active Connections\r
\r
  Proto  Local Address          Foreign Address        State           PID\r
  TCP    127.0.0.1:31416        0.0.0.0:0              LISTENING       3716\r
  TCP    127.0.0.1:31416        127.0.0.1:52000        ESTABLISHED     3716\r
  TCP    [::1]:31416            [::]:0                 LISTENING       9999\r
  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1000\r
";

    #[test]
    fn parses_listening_owner() {
        assert_eq!(parse_netstat(NETSTAT, 31416), Some(3716));
    }

    #[test]
    fn ignores_other_ports() {
        assert_eq!(parse_netstat(NETSTAT, 31417), None);
        assert_eq!(parse_netstat(NETSTAT, 135), Some(1000));
    }

    #[test]
    fn finds_gnirehtet_case_insensitive() {
        let procs = vec![
            ProcInfo { pid: 1, name: "explorer.exe".into(), exe: None },
            ProcInfo { pid: 2, name: "Gnirehtet.EXE".into(), exe: None },
            ProcInfo { pid: 3, name: "gnirehtet".into(), exe: None },
        ];
        let found = find_gnirehtet(&procs);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].pid, 2);
        assert_eq!(found[1].pid, 3);
    }

    #[test]
    fn describes_gnirehtet_conflict() {
        let owner = ProcInfo { pid: 3716, name: "gnirehtet.exe".into(), exe: None };
        let text = describe_conflict(crate::lang::Lang::Ru, Some(&owner), 31416).unwrap();
        assert!(text.contains("3716"));
        assert!(text.contains("gnirehtet"));
    }

    #[test]
    fn describes_foreign_conflict() {
        let owner = ProcInfo { pid: 42, name: "someapp.exe".into(), exe: None };
        let text = describe_conflict(crate::lang::Lang::En, Some(&owner), 31416).unwrap();
        assert!(text.contains("someapp.exe"));
        assert!(text.contains("42"));
    }

    #[test]
    fn no_owner_no_conflict() {
        assert_eq!(describe_conflict(crate::lang::Lang::En, None, 31416), None);
    }
}
