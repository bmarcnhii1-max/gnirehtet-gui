# Установщик Gnirehtet

Тёмный мастер установки в стиле приложения (egui), а не стандартные страницы NSIS.

## Состав

- `src/main.rs` — интерфейс и логика установки/удаления
- `build.rs` — упаковывает payload (приложение, adb, DLL, apk) в gzip при сборке
- `design.html` — макет дизайна (открывать в браузере)
- `target/release/gnirehtet-setup.exe` — готовый установщик после сборки

## Сборка

Сначала собери само приложение, потом установщик:

```
cargo build --release                                # из корня проекта
cargo build --release --manifest-path setup/Cargo.toml
```

Комплект gnirehtet ищется в `GNIREHTET_KIT_DIR`, затем в `../gnirehtet-rust-win64`,
затем в `D:\gnirehtet-windows-kit\gnirehtet-rust-win64`.

## Что делает

- Ставит в `%LOCALAPPDATA%\Programs\Gnirehtet` без UAC
- Кладёт `gnirehtet-gui.exe` и рядом `gnirehtet-rust-win64` с `adb.exe`, DLL и `gnirehtet.apk`
- Ярлыки на рабочем столе и в меню Пуск (галочки)
- Запись в «Удаление программ»; `uninstall.exe` — копия установщика в режиме `--uninstall`
- Настройки пользователя в `%APPDATA%\local.gnirehtet.gui` при удалении остаются

## Проверка без кликов

```
gnirehtet-setup.exe --silent              # тихая установка со значениями по умолчанию
"%LOCALAPPDATA%\Programs\Gnirehtet\uninstall.exe" --uninstall --silent   # тихое удаление
```
