# Gnirehtet installer

Dark install wizard in the app's own style (egui), not the standard NSIS pages.

## Contents

- `src/main.rs` - UI and install/uninstall logic
- `build.rs` - packs the payload (app, adb, DLLs, apk) with gzip at build time
- `target/release/gnirehtet-setup.exe` - the ready installer after a build

## Build

Build the app first, then the installer:

```
cargo build --release                                # from the project root
cargo build --release --manifest-path setup/Cargo.toml
```

The gnirehtet kit is searched in `GNIREHTET_KIT_DIR`, then `../gnirehtet-rust-win64`,
then `D:\gnirehtet-windows-kit\gnirehtet-rust-win64`.

## What it does

- Installs to `%LOCALAPPDATA%\Programs\Gnirehtet` without UAC
- Puts `gnirehtet-gui.exe` there and `gnirehtet-rust-win64` next to it with `adb.exe`, DLLs and `gnirehtet.apk`
- Desktop and Start menu shortcuts (checkboxes)
- Adds an "Uninstall a program" entry; `uninstall.exe` is a copy of the installer in `--uninstall` mode
- User settings in `%APPDATA%\local.gnirehtet.gui` are kept on uninstall

## Checking without clicking

```
gnirehtet-setup.exe --silent              # silent install with defaults
"%LOCALAPPDATA%\Programs\Gnirehtet\uninstall.exe" --uninstall --silent   # silent uninstall
```
