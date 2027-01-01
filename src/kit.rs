use std::path::{Path, PathBuf};

pub const ADB_EXE: &str = "adb.exe";
pub const GNIREHTET_APK: &str = "gnirehtet.apk";

pub fn is_kit_dir(dir: &Path) -> bool {
    dir.join(ADB_EXE).is_file() && dir.join(GNIREHTET_APK).is_file()
}

pub fn candidates(exe_dir: &Path, explicit: Option<&Path>, env: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit {
        out.push(p.to_path_buf());
    }
    if let Some(p) = env {
        out.push(p.to_path_buf());
    }
    out.push(exe_dir.join("gnirehtet-rust-win64"));
    out.push(exe_dir.join("..").join("gnirehtet-rust-win64"));
    out.push(exe_dir.join("..").join("..").join("gnirehtet-rust-win64"));
    out.push(exe_dir.join("..").join("..").join("..").join("gnirehtet-rust-win64"));
    out.push(PathBuf::from(r"D:\gnirehtet-windows-kit\gnirehtet-rust-win64"));
    out.push(PathBuf::from(r"C:\gnirehtet-windows-kit\gnirehtet-rust-win64"));
    out
}

pub fn find_kit_dir(exe_dir: &Path, explicit: Option<&Path>, env: Option<&Path>) -> Option<PathBuf> {
    candidates(exe_dir, explicit, env)
        .into_iter()
        .find(|c| is_kit_dir(c))
}

pub fn adb_path(kit: &Path) -> PathBuf {
    kit.join(ADB_EXE)
}

pub fn apk_path(kit: &Path) -> PathBuf {
    kit.join(GNIREHTET_APK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct TempDir(PathBuf);

    impl TempDir {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_dir(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("gnirehtet-gui-kit-{}-{}", std::process::id(), name));
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn make_kit(dir: &Path, with_apk: bool) {
        fs::write(dir.join(ADB_EXE), b"fake").unwrap();
        if with_apk {
            fs::write(dir.join(GNIREHTET_APK), b"fake").unwrap();
        }
    }

    #[test]
    fn explicit_wins_over_candidates() {
        let a = temp_dir("a");
        let b = temp_dir("b");
        make_kit(a.path(), true);
        make_kit(b.path(), true);
        let found = find_kit_dir(Path::new("C:\\nowhere"), Some(b.path()), Some(a.path()));
        assert_eq!(found, Some(b.path().to_path_buf()));
    }

    #[test]
    fn skips_dir_without_binaries() {
        let broken = temp_dir("broken");
        let good = temp_dir("good");
        make_kit(broken.path(), false);
        make_kit(good.path(), true);
        let found = find_kit_dir(Path::new("C:\\nowhere"), Some(broken.path()), Some(good.path()));
        assert_eq!(found, Some(good.path().to_path_buf()));
    }

    #[test]
    fn finds_kit_next_to_exe_dir() {
        let exe_dir = temp_dir("exe");
        let kit = exe_dir.path().join("gnirehtet-rust-win64");
        fs::create_dir_all(&kit).unwrap();
        make_kit(&kit, true);
        assert_eq!(find_kit_dir(exe_dir.path(), None, None), Some(kit));
    }

    #[test]
    fn candidates_are_ordered() {
        let exe_dir = Path::new("C:\\apps");
        let explicit = Path::new("C:\\explicit");
        let env = Path::new("C:\\env");
        let c = candidates(exe_dir, Some(explicit), Some(env));
        assert_eq!(c[0], explicit);
        assert_eq!(c[1], env);
        assert_eq!(c[2], exe_dir.join("gnirehtet-rust-win64"));
        assert!(c.contains(&exe_dir.join("..").join("..").join("..").join("gnirehtet-rust-win64")));
    }

    #[test]
    fn rejects_dir_without_binaries() {
        let d = temp_dir("nobin");
        make_kit(d.path(), false);
        assert!(!is_kit_dir(d.path()));
    }
}
