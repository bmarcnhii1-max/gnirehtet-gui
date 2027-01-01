use flate2::write::GzEncoder;
use flate2::Compression;
use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    let app_exe = manifest.join("../target/release/gnirehtet-gui.exe");
    println!("cargo:rerun-if-changed={}", app_exe.display());

    let candidates = [
        env::var("GNIREHTET_KIT_DIR").map(PathBuf::from).ok(),
        Some(manifest.join("../gnirehtet-rust-win64")),
        Some(manifest.join("../../gnirehtet-rust-win64")),
        Some(PathBuf::from(r"D:\gnirehtet-windows-kit\gnirehtet-rust-win64")),
        Some(PathBuf::from(r"D:\dev\gnirehtet-windows-kit\gnirehtet-rust-win64")),
    ];
    let kit = candidates
        .into_iter()
        .flatten()
        .find(|p| p.join("adb.exe").is_file())
        .expect("gnirehtet kit not found: set GNIREHTET_KIT_DIR to the folder with adb.exe and gnirehtet.apk");
    println!("cargo:rerun-if-env-changed=GNIREHTET_KIT_DIR");

    let files: [(&PathBuf, &str, &str); 5] = [
        (&app_exe, "gnirehtet-gui.exe", ""),
        (&kit.join("adb.exe"), "adb.exe", "gnirehtet-rust-win64"),
        (&kit.join("AdbWinApi.dll"), "AdbWinApi.dll", "gnirehtet-rust-win64"),
        (&kit.join("AdbWinUsbApi.dll"), "AdbWinUsbApi.dll", "gnirehtet-rust-win64"),
        (&kit.join("gnirehtet.apk"), "gnirehtet.apk", "gnirehtet-rust-win64"),
    ];

    let mut table = String::from("pub static PAYLOAD: &[Payload] = &[\n");
    for (i, (src, name, sub)) in files.iter().enumerate() {
        let data = fs::read(src).unwrap_or_else(|e| panic!("cannot read {}: {e}", src.display()));
        let packed = gzip(&data);
        let file_name = format!("payload-{i}.gz");
        fs::write(out.join(&file_name), packed).unwrap();
        table.push_str(&format!(
            "    Payload {{ name: {name:?}, subdir: {sub:?}, data: include_bytes!(concat!(env!(\"OUT_DIR\"), {:?})) }},\n",
            format!("/{file_name}")
        ));
    }
    table.push_str("];\n");
    fs::write(out.join("payload.rs"), table).unwrap();
}
