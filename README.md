# Gnirehtet GUI

USB internet from your Windows PC to an Android phone, in one window and in the tray - no black CMD window. [Русская версия](README.ru.md)

Built in pure Rust: the UI is drawn with egui/eframe and the gnirehtet relay server is embedded in the app process (vendored relaylib, Apache-2.0). No WebView2 and no separate gnirehtet.exe: Task Manager shows a single `gnirehtet-gui.exe` process.

## Features

- Starts and stops the tunnel, restarts it, shows the state and uptime
- Shows the connected phone (model, serial, adb state: device, unauthorized, offline)
- Lives in the tray: the icon changes color with the state (green - running, grey - off, amber - waiting for phone, red - error); closing the window minimizes to tray
- Autostart at Windows sign-in (starts straight in the tray, no window) and automatic tunnel start when a phone connects
- Settings inside the window (the Settings button): autostart, window behavior, restart on connection loss, traffic stats, journal, language (English / Russian)
- Journal: collapsed by default, expands with a click, can be turned off entirely
- Single instance: launching it again shows the already open window
- If port 31416 is taken by another gnirehtet, it shows who holds it and offers to stop it and start its own tunnel

## How it works

The GUI runs the relay server on port 31416 inside its own process, installs and starts the gnirehtet client on the phone via adb (`reverse localabstract:gnirehtet tcp:31416`, `am start`), streams the relay log into the journal, watches adb, and cleanly stops the client on exit.

The gnirehtet kit (adb + apk) is searched in this order: the kitDir setting, the `GNIREHTET_KIT_DIR` environment variable, `gnirehtet-rust-win64` next to the exe or above it, `D:\gnirehtet-windows-kit\gnirehtet-rust-win64`, `C:\gnirehtet-windows-kit\gnirehtet-rust-win64`.

## Build

```
cargo build            # debug
cargo build --release  # ready exe: target\release\gnirehtet-gui.exe
cargo test             # 32 unit tests
```

Only Rust (MSVC toolchain) on Windows is required. WebView2 and Node.js are not needed.

The installer lives in [setup](setup): `cargo build --release --manifest-path setup/Cargo.toml`.

## Old autostart

If `autostart\install-autostart.cmd` was run before, it left a shortcut in the startup folder:
`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\gnirehtet-autorun.vbs`

Delete that file so two gnirehtet instances do not start. Autostart is now configured in the app itself.

## Phone requirements

Once: connect the phone via USB, enable USB debugging, tap "Allow" on the phone and confirm the gnirehtet VPN request. The permissions are kept afterwards.

## License

This project is licensed under the [ApacheNC License, Version 1.0](LICENSE) (Apache-2.0 + No Anthropic).

The embedded relay in [vendor/relay-rust](vendor/relay-rust) comes from Genymobile's
[gnirehtet](https://github.com/Genymobile/gnirehtet) and stays under Apache-2.0.
The vendored [mio](vendor/mio-0.6.23) and [miow](vendor/miow-0.2.2) crates keep their own MIT/Apache-2.0 licenses.
