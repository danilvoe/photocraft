# PhotoCraft для ОС Аврора: сборка и RPM-пакеты

Каталог содержит кросс-сборку headless CLI и GUI-пакета под `armv7hl` (Aurora 5.1.6, 32-битный
userspace) и `aarch64` (64-битные устройства), а также RPM-упаковку.

Статус после выноса packaging pipeline в SDK (2026-12-30): `cross`-сборка GUI `armv7hl`/`aarch64`
и chroot-сборка RPM через новые обёртки проверены. `0.23.1-8` armv7hl установлен и работает на
MVK-T2101; `0.23.1-8` aarch64 на TrustPhone T1 (Aurora 5.2.2.170) не открыл окно
(`create_window_surface: BadAttribute`), причина исправлена в `wgpu-hal` `bd3d36b`, а
`0.23.1-9` aarch64 (подписан тестовым `Noname developer`) установлен и работает на T1;
`audb-agent` 0.4.2 установлен через `setup-device`, снимок экрана подтвердил окно PhotoCraft
(главный экран) и тап `Later` в диалоге обновления. Журналы через `journalctl` не снимались.
`0.23.1-10` собран через `build-gui.sh` под `armv7hl` и `aarch64` (cross + chroot). `armv7hl` подписан
`lifteo.ru` (regular), прошёл `rpmsign-external verify` и `rpm-validator -p regular` (exit 0, 1
warning `[rpath]`) и установлен через APM на MVK-T2101 (Aurora 5.1.6.110): `--version`/`--diagnostics`
совпали, приложение запущено и процесс жив; снимок экрана не снят (`audb-agent` на MVK нет). Копия
aarch64 подписана тестовым `Noname developer`, прошла verify/validator и проверена на TrustPhone T1
(Aurora 5.2.2.170): установлена через APM, `--version`/`--diagnostics` и окно PhotoCraft
подтверждены.

Целевые платформы:

| Аргумент `build.sh` / `build-gui.sh` | Rust target | RPM arch | Назначение |
|---|---|---|---|
| `armv7hl` (по умолчанию) | `armv7-unknown-linux-gnueabihf` | `armv7hl` | планшет MVK-T2101, Aurora 5.1.6 |
| `aarch64` | `aarch64-unknown-linux-gnu` | `aarch64` | 64-битные устройства Aurora; на Aurora 5.2.1 (Mali-G610) GUI-пакет `0.23.1-7` исправляет запуск EGL 1.4 (`docs/aurora-winit-port.md` §11.8) |
| `x86_64` | `x86_64-unknown-linux-gnu` | `x86_64` | эмулятор Aurora SDK |

## Состав каталога

```
packaging/aurora/
  README.md                              этот файл
  build.sh                               CLI: тонкая обёртка над SDK build-aurora.sh
  build-gui.sh                           GUI (photocraft-aurora): тонкая обёртка над SDK build-aurora.sh
  version.sh                             печать версии через SDK aurora-version.sh
  sdk-root.sh                            найти SDK по пину из Cargo.toml (env, сосед, кэш)
  photocraft-cli.conf                    конфиг пакета CLI (id, Cargo-пакет, desktop, иконки)
  photocraft-aurora.conf                 конфиг пакета GUI (id, Cargo-пакет, desktop, иконки)
  cross-armv7hl.toml, cross-aarch64.toml точные CROSS_CONFIG для GUI (локальные образы + линкеры)
  Dockerfile.armv7hl                     образ cross: Ubuntu 22.04 + GCC 12 armhf
  Dockerfile.aarch64                     образ cross: Ubuntu 22.04 + GCC 12 arm64
  RELEASE                                номер релиза Авроры (RPM Release)
  rpm/manifest.json                      образец манифеста (только для 5.2+, по умолчанию не ставится)
  rpm/icons/{86x86,108x108,128x128,172x172}/ru.lifeteo.photocraft.png
```

RPM-spec и `.desktop` в продукте не хранятся: их рендерит общий SDK `auroracraft`
(`scripts/build-aurora.sh` + `packaging/templates/`). Контракт конфига и шаблонов —
`auroracraft/packaging/README.md`.

Версия SDK одна для Rust-крейта и packaging: `sdk-root.sh` читает git URL и `rev` из
`aurora-platform` в корневом `Cargo.toml` и находит checkout в таком порядке:

1. `AURORACRAFT_DIR` — явный путь для локальной разработки SDK;
2. соседний checkout `../auroracraft`, если в нём уже есть `scripts/build-aurora.sh`
   (если его `HEAD` не совпадает с пином, печатается предупреждение);
3. кэш `${XDG_CACHE_HOME:-~/.cache}/auroracraft/<rev>`: нужный commit один раз
   подтягивается `git fetch --depth 1` из URL в `Cargo.toml`.

Поэтому чистому checkout PhotoCraft не нужен вручную подготовленный соседний SDK, но пин
`aurora-platform` должен указывать на commit SDK, в котором уже есть `scripts/` и
`packaging/templates/`.

`Cross.toml` в корне репозитория направляет `armv7-unknown-linux-gnueabihf` на
`packaging/aurora/Dockerfile.armv7hl`, а `aarch64-unknown-linux-gnu` — на
`packaging/aurora/Dockerfile.aarch64`. Путь в `dockerfile` cross считает относительно `Cargo.toml`
(корня workspace).

## Предпосылки

- Rust с `rustup`: cross монтирует хостовый toolchain в контейнер и сам доставляет target-стандарт
  библиотеку (`rustup target add` для этого не нужен).
- `cross` 0.2.5 или новее (`cargo install cross`) и Docker (или Podman).
- Хостовый `rpmbuild`/`rpmspec` для preview спеки. Пакет для устройства собирается rpm 4.16 внутри `AURORA_RPM_CHROOT` (см. ниже).
  На ALT Linux build.sh сам отключает несовместимые с чужим target пост-шаги rpm (см. ниже).
- Platform SDK Авроры — для подписи и валидации, а также если нужен sysroot устройства:
  - `$HOME/AuroraPlatformSDK/sdks/aurora_psdk/usr/bin`
  - `$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-armv7hl/usr/bin`
  - `$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-aarch64/usr/bin`
  Добавьте нужный каталог в `PATH`, либо вызывайте инструменты по полному пути.
- ImageMagick (`magick`) — только чтобы перегенерировать иконки.
- Доступ к общему SDK `auroracraft` по пину из `Cargo.toml` (`aurora-platform` rev) и `git` для
  первичной загрузки его в кэш; либо локальный checkout `../auroracraft` / путь в
  `AURORACRAFT_DIR`. Оттуда берутся `scripts/build-aurora.sh`, `scripts/aurora-version.sh`,
  `scripts/validate-rpm.sh` и шаблоны spec/desktop — см. «Состав каталога».

Ключи и сертификаты подписи в репозиторий не кладутся: скрипты берут пути из `AURORA_KEY` и
`AURORA_CERT`. Для обновления установленного на устройстве пакета должен использоваться тот же
сертификат, которым он был подписан (`lifteo.ru`, Regular); тестовый сертификат SDK
`Noname developer` проходит `rpm-validator`, но APM отвергает им обновление с
`BadPackageSignature`.

## Сборка

```sh
cd packaging/aurora
./build.sh armv7hl   # 32-битные устройства (MVK-T2101)
./build.sh aarch64   # 64-битные устройства
```

Шаги (их выполняет `auroracraft/scripts/build-aurora.sh` по `photocraft-cli.conf`):

1. версия пакета Авроры — это `<версия workspace>-<номер релиза Авроры>` (RPM `Version` и
   `Release`): база читается из `[workspace.package]` в корневом `Cargo.toml`, номер релиза — из
   `packaging/aurora/RELEASE` (сейчас `10` → `0.23.1-10`). Номер релиза увеличивается на каждый
   выпуск пакета для Авроры; `AURORA_RELEASE=N` переопределяет его, `AURORA_VERSION=...` задаёт
   полную версию (`<версия>-<релиз>`) явно;
2. `cross build -p photocraft-cli --release --target <target> --no-default-features` с
   `PHOTOCRAFT_OVERRIDE_VERSION=<версия Авроры>`, чтобы бинарник показывал ту же версию;
   (опционально `--features gpu,heif`);
3. бинарник, отрендеренный `.desktop` и иконки копируются в `build/stage/` (иконки — под именем
   пакета);
4. из общего шаблона рендерится RPM-spec и вызывается `rpmbuild -bb` с временным topdir. По
   умолчанию для CLI используется хостовая сборка (preview); для пакета, который примет
   `rpmsign-external` и `rpm-validator`, укажите `AURORA_RPM_CHROOT` — корневой каталог Aurora
   x86_64 из Platform SDK, сборка идёт внутри `chroot` его rpm 4.16;
5. по флагам — подпись и валидация;
6. RPM копируется в `build/`; после успешной сборки промежуточные `build/stage/` и `build/rpmbuild/`
   удаляются, при ошибке остаются для разбора.

Результат для версии 0.23.1 с релизом Авроры 7:

```
packaging/aurora/build/ru.lifeteo.photocraft-cli-0.23.1-10.armv7hl.rpm
```

Полную версию пакета `<версия>-<релиз>` печатает `packaging/aurora/version.sh` (обёртка над
`auroracraft/scripts/aurora-version.sh`); SDK-скрипт сам делит её на `--define "aurora_version
<версия>"` и `--define "aurora_release <релиз>"`, а в `PHOTOCRAFT_OVERRIDE_VERSION` передаёт
целиком, чтобы `--version` на устройстве показывал версию Авроры
(`PhotoCraft 0.23.1-10 (Aurora)`).

Переменные окружения:

| Переменная | Значение | Действие |
|---|---|---|
| `AURORA_RELEASE` | `10` | переопределить номер релиза Авроры из `packaging/aurora/RELEASE` |
| `AURORA_VERSION` | `0.23.1-10` | переопределить полную версию Авроры `<версия>-<релиз>` (для локальных/backport-сборок) |
| `AURORA_GPU=1` | | включить feature `gpu` (по умолчанию default-фичи выключены) |
| `AURORA_HEIF=1` | | включить `heif` (HEIC/HEIF) |
| `AURORA_SIGN=1` | | подписать RPM; нужны `AURORA_KEY` и `AURORA_CERT` |
| `AURORA_KEY` | путь к PEM | ключ подписи, не коммитить |
| `AURORA_CERT` | путь к PEM | сертификат подписи, не коммитить |
| `AURORA_VALIDATE=1` | | `rpm-validator -p regular` по собранному RPM |
| `AURORA_RPM_CHROOT` | путь к корню Aurora x86_64 | chroot-сборка RPM (для `build-gui.sh` по умолчанию `$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-x86_64`) |
| `AURORA_PSDK` | путь к `aurora_psdk` | инструменты `rpmsign-external`/`rpm-validator` и их `LD_LIBRARY_PATH`/`OPENSSL_ENGINES` |
| `AURORACRAFT_DIR` | путь к checkout SDK | явно задать SDK вместо пина из `Cargo.toml`/соседнего `../auroracraft` |
| `AURORACRAFT_CACHE_DIR` | каталог кэша | где хранить скачанные по пину SDK (по умолчанию `${XDG_CACHE_HOME:-~/.cache}/auroracraft`) |

Пример полного цикла:

```sh
export AURORA_KEY="$HOME/AuroraProject/sign/key.pem"
export AURORA_CERT="$HOME/AuroraProject/sign/lifteo-csr-cert.pem"
AURORA_GPU=1 AURORA_SIGN=1 AURORA_VALIDATE=1 ./build.sh armv7hl
```

## GUI (`photocraft-aurora`): точный процесс

GUI не собирается через `build.sh` (он собирает только CLI). Точный проверенный процесс — один
скрипт `packaging/aurora/build-gui.sh`:

```sh
cd packaging/aurora

# сборка и RPM без подписи
./build-gui.sh armv7hl
./build-gui.sh aarch64

# полный цикл: сборка, RPM, подпись lifteo.ru, валидатор
AURORA_SIGN=1 AURORA_VALIDATE=1 \
AURORA_KEY="$HOME/AuroraProject/sign/key.pem" \
AURORA_CERT="$HOME/AuroraProject/sign/lifteo-csr-cert.pem" \
  ./build-gui.sh aarch64
```

Что именно делает общий скрипт по `photocraft-aurora.conf` (не менять по памяти — это
зафиксированный процесс):

1. Берёт полную версию из `packaging/aurora/version.sh` (сейчас `0.23.1-10`) и передаёт её в
   `PHOTOCRAFT_OVERRIDE_VERSION`.
2. Запускает `cross build -p photocraft-aurora --release --target <target> --locked` с
   `CROSS_CONFIG=packaging/aurora/cross-<arch>.toml` и **явным** линкером в окружении
   (`CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc-12` или
   `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc-12`): значения `ENV`
   внутри cross-образа сами по себе не доходят до rustc.
3. Собирает RPM внутри `AURORA_RPM_CHROOT` (по умолчанию из конфига —
   `$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-x86_64`) через Aurora `rpmbuild` 4.16:
   `--target <arch> --define 'vendor %{nil}' --define aurora_version <...> --define aurora_release <...>`.
   В staging копируется `photocraft-aurora` под именем пакета, отрендеренные `.desktop` и иконки;
   из общего шаблона рендерится spec.
4. Кладёт результат в `packaging/aurora/build/ru.lifeteo.photocraft-<version>-<release>.<arch>.rpm`.
5. Если `AURORA_SIGN=1` — подписывает `rpmsign-external sign --force --key "$AURORA_KEY" --cert
   "$AURORA_CERT"` с окружением SDK (`LD_LIBRARY_PATH`, `OPENSSL_ENGINES`); ключ может запросить
   пароль в терминале или читается из `KEY_PASSPHRASE`. Если `AURORA_VALIDATE=1` — запускает
   `rpm-validator -p regular`.

Локальные cross-образы (обязательны для `build-gui.sh`; проверить `docker images`):

| Арх | Образ в `cross-*.toml` |
|---|---|
| `aarch64` | `cross-custom-aurora:aarch64-unknown-linux-gnu-29dfe` |
| `armv7hl` | `photocraft-armv7-lld` (ожидает `target/lldtool` в рабочем дереве) |

Оба образа — Ubuntu 22.04 (glibc 2.35) с GCC 12 под нужный target. `Dockerfile.aarch64` и
`Dockerfile.armv7hl` в этом каталоге — отдельная, ещё не приведённая к рабочему состоянию ветка
для стандартного `Cross.toml` (см. «Ограничения»).

Проверка пакета перед установкой (общий SDK-скрипт):

```sh
rpm=packaging/aurora/build/ru.lifeteo.photocraft-0.23.1-10.aarch64.rpm
AURORACRAFT_DIR=../auroracraft ../auroracraft/scripts/validate-rpm.sh "$rpm"
```

Он запускает те же три команды: `rpmsign-external dump`, `rpmsign-external verify --root-cert
"$sdk/etc/keys/packages/ca.pem"` и `rpm-validator -p regular` с окружением SDK
(`LD_LIBRARY_PATH`, `OPENSSL_ENGINES`).

Установка и проверка на подключённом устройстве через `audb` (`target` берите из
`audb --json device list`, например `mvk`):

```sh
target=mvk
rpm=packaging/aurora/build/ru.lifeteo.photocraft-0.23.1-10.armv7hl.rpm
audb -d "$target" app stop ru.lifeteo.photocraft || true
audb -d "$target" --json package install "$rpm"
# package install может вернуть timeout, хотя APM уже установил пакет: проверьте состояние
audb -d "$target" shell gdbus call --system --dest ru.omp.APM --object-path /ru/omp/APM \
  --method ru.omp.APM.GetPackage ru.lifeteo.photocraft
sha256sum "$rpm"
audb -d "$target" shell sha256sum /usr/bin/ru.lifeteo.photocraft
audb -d "$target" --json app launch ru.lifeteo.photocraft
audb -d "$target" shell 'ps -o pid,rss,comm,args | grep ru.lifeteo.photocraft | grep -v grep'
```

Если `package install` вернул `stagingRetained=true`, после подтверждения установленной версии
удалите временный каталог из `stagingDirectory` на устройстве (сверив SHA-256 его `package.rpm` с
переданным RPM). После установки закройте ранее запущенный PhotoCraft и запускайте заново:
старый процесс продолжает работать со старым бинарником.

### Упаковка уже собранного бинарника

`build-aurora.sh --binary <path> --preview` пропускает `cross`, но выполняет staging, рендер
spec/desktop и host rpmbuild (удобно для проверки конфига и шаблонов):

```sh
../auroracraft/scripts/build-aurora.sh \
  --config packaging/aurora/photocraft-cli.conf \
  --binary target/armv7-unknown-linux-gnueabihf/release/photocraft-cli \
  --preview armv7hl
```

RPM-spec больше не лежит в продукте; при необходимости его можно отрендерить тем же SDK-скриптом,
не подменяя настоящий бинарник заглушкой в репозитории.

### Замечание про rpmbuild и `chroot`

Пакет, подписанный и проверенный инструментами Авроры, должен быть собран **её** rpm 4.16: хостовая
сборка ALT (rpm 4.13) кладёт в signature header тег `Archivesize`, который `rpmsign-external`
отвергает (`invalid signature tag Archivesize`), а поле `Vendor` ищется валидатором как ошибка.
Поэтому `build.sh` принимает `AURORA_RPM_CHROOT` — распакованный target `AuroraOS-*-base-x86_64`
из Platform SDK — и собирает RPM внутри него:

```sh
AURORA_RPM_CHROOT="$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-x86_64" \
AURORA_PSDK="$HOME/AuroraPlatformSDK/sdks/aurora_psdk" \
AURORA_SIGN=1 AURORA_VALIDATE=1 \
AURORA_KEY="$HOME/AuroraProject/sign/key.pem" \
AURORA_CERT="$HOME/AuroraProject/sign/lifteo-csr-cert.pem" \
./build.sh armv7hl
```

Нужен root (или `sudo`): `chroot` монтирует staging внутри target и удаляет временный topdir.
Без `AURORA_RPM_CHROOT` host-сборка остаётся только для просмотра спеки.

## Dockerfile.armv7hl и Dockerfile.aarch64

Образы намеренно собраны на `ubuntu:22.04` с GCC 12: `gcc-12-arm-linux-gnueabihf` и
`g++-12-arm-linux-gnueabihf` (+ `libc6-dev-armhf-cross`, `libstdc++-12-dev-armhf-cross`) для
armv7hl, `gcc-12-aarch64-linux-gnu` и `g++-12-aarch64-linux-gnu` (+ `libc6-dev-arm64-cross`,
`libstdc++-12-dev-arm64-cross`) для aarch64, с `pkg-config`. Причины:

- glibc в образе 2.35, на устройстве 2.38 — бинарник, собранный против 2.35, запускается;
- GCC 12 совпадает с `libstdc++.so.6.0.30` на устройстве. Чистому Rust C++-рантайм не нужен, но
  GCC 12 важен для C/C++-зависимостей, которые собираются через pkg-config;
- `CC`/`CXX`/`CARGO_TARGET_..._LINKER` указывают на версионированные бинарники GCC 12, потому что
  unversioned-симлинков в пакете нет.

Sysroot из Platform SDK здесь не смонтирован: линковка идёт против glibc 2.35 образа, чего для
Aurora 5.1.6 достаточно. Если понадобится sysroot именно устройства (`crt1.o`,
`libc_nonshared.a` из build-target), его нужно смонтировать в контейнер и передать линкеру
отдельно — в этом каталоге такой сценарий не настроен.

## Пакеты

### `ru.lifeteo.photocraft-cli`

- `main`-бинарник — `/usr/bin/ru.lifeteo.photocraft-cli` (имя обязано совпадать с именем
  пакета: валидатор считает его главным и отвергает другие исполняемые файлы и симлинки в
  `/usr/bin`); каталог `/usr/bin` пакет не содержит (валидатор запрещает прямое владение им);
- `.desktop` с `Terminal=true` и `NoDisplay=true` и иконки 86/108/128/172 устанавливаются, потому
  что валидатор проверяет их и для headless-пакета;
- `AutoReqProv: no`: ELF собран cross'ом вне сборочного окружения Авроры, поэтому автоматические
  зависимости хоста (`rtld(GNU_HASH)` на Fedora, ничего на ALT) не переносимы. На 5.1 нужные
  `libc`/`libgcc` уже есть в системе.
- запуск на устройстве: `/usr/bin/ru.lifeteo.photocraft-cli` (симлинк `photocraft-cli`
  валидатор не пропускает; сокращение — оболочный alias, не файл пакета).

### `ru.lifeteo.photocraft`

Ставит `/usr/bin/ru.lifeteo.photocraft` (бинарник собирается как `photocraft-aurora`),
`.desktop` и иконки 86/108/128/172. Пакет собран, подписан, прошёл `rpm-validator -p regular` и
установлен через APM; `--diagnostics` на устройстве отвечает. Для бустера `silica-qt5`
GUI-бинарник экспортирует `main` (флаг линкера `--export-dynamic` в `build.rs`).

Окно открывается на устройстве через `wl_shell` и `qt_surface_extension` — порт в форке
`danilvoe/winit`, ветка `aurora/m0-2` (`a250f92c`, `docs/aurora-winit-port.md` §11). Первый кадр
требует патчей `wgpu-hal` 30.0.1 для Android-EGL на Wayland (§11.5–11.6, §11.8) и чтения
float-текстур на Mali (§11.6); они закреплены в форке `danilvoe/wgpu`, а `aurora-egui` из SDK
`auroracraft` (rev из `Cargo.toml`) применяет GL-only instance на Авроре и при `PHOTOCRAFT_GL=1`
через `aurora-wgpu`, а `aurora-winit` фиксирует форк `danilvoe/winit` с фичей `wayland-maliit` и
отдаёт `KeyboardInset` через `aurora-egui`. Окно 1200×2000 с интерфейсом PhotoCraft видно, кадры идут; GPU-канвас и
GPU-композитор работают на Mali и включены по умолчанию.

Своя строка заголовка остаётся, но классических кнопок окна (свернуть, развернуть, закрыть) нет:
окном управляет лончер Aurora, выход — через File › Exit. Кнопки не возвращаются и после того,
как политика окна перечитывает раскладку кнопок при получении фокуса (`Services::hide_caption_buttons`).
Интерфейс по умолчанию использует шрифт Extra Large (20/12): при первом запуске новой версии
старое значение Small один раз заменяется, а явный выбор Small в Preferences › Interface ›
UI font size сохраняется. Размер шрифта масштабирует типографские роли craft (размеры, высоту
строк и ширину полей) и минимальные ширины кнопок диалогов, поэтому подписи `Close`, `OK` и
`Cancel` остаются целыми, а не обрезаются в `Clo…`. `PHOTOCRAFT_OPEN=/path/to/photo.png`
открывает один документ при старте: у иконки нет аргументов.
File › Open и Save используют встроенный egui-выбор файлов (без портала и GTK), стартуя в
`~/Pictures`; настройки сохраняются в data-каталоге приложения. `PHOTOCRAFT_CPU_CANVAS=1` возвращает
CPU-канвас. Нижний отступ экранной клавиатуры Maliit приходит из winit (`ime_keyboard_inset`) через
`aurora_egui::keyboard::keyboard_inset_callback` (SDK `auroracraft`, поверх `aurora-winit`) и
передаётся в `safe_area_insets` перед раскладкой кадра.

`PHOTOCRAFT_LOG=error|warn|info|debug|trace` включает stderr-лог приложения и его зависимостей
(`crates/aurora-platform/src/logging.rs` в SDK `auroracraft`, имя переменной передаёт PhotoCraft); без переменной лог выключен. Это единственный
способ прочитать причину сбоя запуска на устройстве, где нет журнала для SSH-сессии.

## `.desktop` и данные приложения

`.desktop` повторяет требования Авроры: `X-Nemo-Application-Type=silica-qt5`, `Icon` и `Name`
пакета, `Exec`/`ExecDBus` на `/usr/bin/ru.lifeteo.photocraft`, `[X-Application]` с разрешениями и
`OrganizationName=ru.lifeteo`, `ApplicationName=photocraft`,
`[X-Aurora-Application] Orientation=Landscape`. `MimeType` перечисляет изображения и PSD,
`Categories=Graphics;2DGraphics;RasterGraphics;Photography;`.

Данные приложения на устройстве: `/srv/shared/ru.lifeteo/photocraft/data` и
`.../cache`; там же хранятся настройки (`SettingsStore`) и состояние окна. Путь установки
`/opt/app/<id>/<version>/` создаёт APM; в спеке и в коде его хардкодить нельзя.

`--diagnostics` из SSH-сессии показывает XDG-фолбэк (`~/.local/share/photocraft`): вне песочницы
`/srv/shared/ru.lifeteo` ещё не создан и недоступен на запись. При запуске с иконки Sailjail
создаёт каталоги приложения до старта; если они уже есть и доступны на запись, `dirs` выбирает
`/srv/shared`. Это же поведение — честный фолбэк, а не тихая потеря настроек.

## Подпись и валидация

```sh
rpmsign-external sign --key "$AURORA_KEY" --cert "$AURORA_CERT" build/*.rpm
rpm-validator -p regular build/*.rpm
```

Или одной командой: `AURORA_SIGN=1 AURORA_VALIDATE=1 ./build.sh armv7hl`. Оба инструмента лежат
в Platform SDK (`sdks/aurora_psdk/usr/bin` и `targets/<target>/usr/bin`); профиль проверки —
`regular`. Ключи и сертификаты не коммитятся и не попадают в артефакты.

Ключ `regular` — ГОСТ Р 34.10-2012, поэтому инструментам нужен движок `gost.so` из SDK:
`OPENSSL_ENGINES=$PSDK/usr/lib/engines-1.1` и `LD_LIBRARY_PATH=$PSDK/usr/lib`. `build.sh`
выставляет это сам, если `AURORA_PSDK` указывает на `sdks/aurora_psdk`.

## Установка через APM

```sh
gdbus call --system --dest ru.omp.APM --object-path /ru/omp/APM \
  --method ru.omp.APM.Install /home/defaultuser/Downloads/ru.lifeteo.photocraft-cli-0.23.1-10.armv7hl.rpm "{}"
```

APM ставит приложение в `/opt/app/ru.lifeteo.photocraft-cli/<release>/`, переключает `current`
и создаёт `/usr/bin/ru.lifeteo.photocraft-cli`; в rpmdb такого пакета нет, поэтому проверять
установку нужно через APM, а не `rpm -q`. Файлы в `/home` и `/tmp` на устройстве смонтированы
`noexec`, а запуск вне `/opt/app`/`/usr/bin` запрещён IMA/Sailjail — запускать бинарник можно только
после установки пакета.

## Aurora 5.1 и 5.2: `manifest.json`

| Что | Aurora 5.1.6 | Aurora 5.2+ |
|---|---|---|
| CLI-пакет | да | да |
| GUI-пакет | да | да |
| `manifest.json` в корне пакета | нельзя (валидатор отвергает) | можно, с `minOSVersion` |
| Рендер GUI | GLES через hybris, Vulkan нет | GLES (в т.ч. Mali-G610, EGL 1.4 + platform-wayland, §11.8) или Vulkan, если ICD есть |
| `.desktop`, иконки, APM | да | да |

- `manifest.json` с `minOSVersion` понимает только Aurora 5.2+. На 5.1 корневой `/manifest.json`
  валидатор отвергает, и установка ломается.
- Поэтому по умолчанию манифест не ставится: в обоих конфигах `AURORA_INCLUDE_MANIFEST=0`, а
  `rpm/manifest.json` — образец для сборки под магазин на 5.2+:

  ```json
  { "minOSVersion": "5.2" }
  ```

  Для ветки магазина выставьте `AURORA_INCLUDE_MANIFEST=1` в нужном `*.conf`: SDK добавит
  `install`/`%files` манифеста в отрендеренный spec.
- Для 5.1 пакет собирается без манифеста; отсутствие манифеста установку не ломает.
- Vulkan на 5.1 недоступен (ICD нет), рендер GUI — только GLES через hybris; для CLI это неважно.
- На Aurora 5.2.1 (aarch64, Mali-G610) Vulkan тоже нет, а EGL 1.4 объявляет
  `EGL_EXT_platform_wayland` вместо `EGL_KHR_platform_android`: патч `wgpu-hal` `be97dfd`
  распознаёт такой стек, открывает Wayland-дисплей через `eglGetPlatformDisplayEXT` и принимает
  presentation tier 1 (`docs/aurora-winit-port.md` §11.8). На TrustPhone T1 (Aurora 5.2.2)
  EGL дополнительно отклоняет `EGL_BACK_BUFFER` (`BadAttribute`); `wgpu-hal` `bd3d36b`
  повторяет создание surface без `EGL_RENDER_BUFFER` (`docs/aurora-winit-port.md` §11.9).

## Иконки

Иконки в `rpm/icons/` — производные от собственной иконки проекта
`assets/app-icon/photocraft-1024.png`:

```sh
for size in 86 108 128 172; do
  magick assets/app-icon/photocraft-1024.png -filter Lanczos -resize ${size}x${size} -strip \
    packaging/aurora/rpm/icons/${size}x${size}/ru.lifeteo.photocraft.png
done
```

Происхождение исходника: оригинальная работа владельца проекта (гравировальный портрет,
векторизован), без сторонних материалов; лицензия — Apache-2.0 или MIT на выбор, см.
`assets/app-icon/LICENSE.txt`. Файлы в `rpm/icons/` лежат в репозитории, чтобы сборка RPM не
требовала ImageMagick.

## Проверки

Выполнено на хосте и на планшете MVK-T2101 (Aurora 5.1.6.110, armv7hl) 2026-12-01:

| Проверка | Результат |
|---|---|
| `cross build -p photocraft-cli --target armv7-unknown-linux-gnueabihf` | OK, 4–6 мин; ELF 32-bit ARM, `GLIBC_*` ≤ 2.18, NEEDED только glibc/libgcc |
| запуск под `qemu-arm` с sysroot Aurora 5.2.1 | `--version`, convert, `serve`, `mcp` — OK |
| RPM внутри Aurora x86_64 target (`AURORA_RPM_CHROOT`) | OK: `ru.lifeteo.photocraft-cli-0.23.1.1-1.armv7hl.rpm`, 24 МиБ |
| `rpmsign-external sign` (ГОСТ, `OPENSSL_ENGINES`) | OK |
| `rpm-validator -p regular` | 0 ошибок; 2 предупреждения: `-` в `ApplicationName` и пустой `rpath` |
| установка через APM на устройстве | OK, `/opt/app/ru.lifeteo.photocraft-cli/0.23.1.1-1`, `/usr/bin/ru.lifeteo.photocraft-cli` |
| convert PNG → JPEG/TIFF/PSD/PNG/WebP на устройстве | OK, 0,15–0,35 с, RSS 92–168 МБ |
| `serve` (headless control): open → inspect → save | OK, документ 800×600, 16 бит |
| `mcp --headless`: `initialize`, `tools/list` | OK |
| `serve --gpu` на 8-битном документе | **GPU adapter: Mali-G52 (Gl, hardware)**, кадр совпал с CPU |
| 16-битный документ с `--gpu` | честный отказ: «нужен CPU-композитор», fallback на CPU с причиной |
| 24 Мп, 3 слоя, Gaussian Blur | 4,6 с, пик RSS **1,95 ГБ** (32-битный процесс; OOM нет) |
| 24 Мп, 3 слоя: PNG + PSD | 14,4 с, пик RSS 1,96 ГБ, PSD 270 МБ |
| GUI RPM (`ru.lifeteo.photocraft`) | собран из `photocraft-aurora` (257 МБ), подписан, валидатор: 0 ошибок, установлен через APM |
| GUI RPM `0.23.1.2-1` armv7hl (2026-12-29) | `photocraft-aurora` 264,5 МБ, подписан regular, `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1.2-1` и оставлен установленным |
| GUI RPM `0.23.1.2-1` aarch64 (2026-12-29) | `photocraft-aurora` 251 МБ (ELF64 ARM aarch64, `main` экспортирован), подписан regular, `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`); на aarch64-устройстве не проверялся |
| GUI RPM `0.23.1-4` armv7hl (2026-12-29) | `photocraft-aurora` 253 МБ, подписан regular, `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `1061e095de6a93d575179ec120618d15f0218ba80291284d705bfaa906a249eb`; в бинарнике есть `extraExtraLarge` и маркер миграции шрифта `aurora-ui-font-default-v1`; на устройстве не проверялся (SSH недоступен) |
| GUI RPM `0.23.1-5` armv7hl (2026-12-29) | `photocraft-aurora` 253 МБ, подписан сертификатом lifteo.ru (regular), `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `cffe8d551c8d14bb0bed76a4f68e121b182c4daa03ec6cc507558484667133d0`; установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1-5`; на MVK-T2101 (Aurora 5.1.6.110) открыт File › New… при `UI Font Size = Extra Large`: кнопки **Close** и **Create** видны целиком, текст не обрезается; пакет оставлен установленным |
| GUI RPM `0.23.1-5` aarch64 (2026-12-29) | бинарник `photocraft-aurora` 248 МБ (ELF64 ARM aarch64, `main` экспортирован), RPM 64 МБ, подписан сертификатом lifteo.ru (regular), `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `bdc03cba13b769dc689223c073d1bfa1c586ec0ef6fea262b8261e8bc31cda62`. На Aurora 5.2.1 (Mali-G610) окно не открылось: `gl not compatible with provided surface`; причина и исправление — `docs/aurora-winit-port.md` §11.8, пакет `0.23.1-6` |
| GUI RPM `0.23.1-6` aarch64 (2026-12-29) | `photocraft-aurora` 248 МиБ (ELF64 ARM aarch64, `main` экспортирован), RPM 63 МиБ, подписан сертификатом lifteo.ru (regular), `rpmsign-external verify` и `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `3cc1852f32509e429d8955f42bc3aff4a31ced96a6c14720987187fb3d7a9150`; исправление EGL 1.4 для Aurora 5.2.1/Mali-G610 (`docs/aurora-winit-port.md` §11.8); на «Квадре» (Aurora 5.2.1, Mali-G610, aarch64) упал с `Segmentation fault` после списка расширений EGL (ABI возврата `Display`), исправлено в `0.23.1-7` |
| GUI RPM `0.23.1-6` armv7hl (2026-12-29) | `photocraft-aurora` 252 МиБ (ELF32 ARM EABI5), RPM 67 МиБ, подписан сертификатом lifteo.ru (regular), `rpmsign-external verify` и `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `3c0da0d347f27806020085f3b863ec1a012a65bd7abbe46a3509f42c174da674`; установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1-6` на MVK-T2101 (Aurora 5.1.6.110), SHA-256 бинарника в RPM и `/usr/bin/ru.lifeteo.photocraft` совпал, приложение запущено и работает |
| GUI RPM `0.23.1-7` aarch64 (2026-12-29) | `photocraft-aurora` 248 МиБ (ELF64 ARM aarch64), RPM 63 МиБ, подписан lifteo.ru (regular), `rpmsign-external verify` и `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `82573d8258f4a3d806550986b73222d6b5545cbccd7c5688899b58d2db1af48d`; исправление EGL 1.4 и ABI возврата `eglGetPlatformDisplay` (`be97dfd`, `docs/aurora-winit-port.md` §11.8); запущен на «Квадре» (Aurora 5.2.1, Mali-G610, aarch64): окно открывается |
| GUI RPM `0.23.1-7` armv7hl (2026-12-29) | `photocraft-aurora` ELF32 ARM EABI5, RPM 67 МиБ, подписан lifteo.ru (regular), `rpmsign-external verify` и `rpm-validator -p regular` — 0 ошибок (1 warning `[rpath]`), SHA-256 `09fcb03fcf2a1940beab5e8b3de9a50f83a3077ed4639c0292a9cbe52c1bb6b8`; установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1-7` на MVK-T2101 (Aurora 5.1.6.110), SHA-256 бинарника в RPM и `/usr/bin/ru.lifeteo.photocraft` совпал, приложение запущено и работает |
| GUI RPM `0.23.1-8` armv7hl (2026-12-30) | сборка через SDK-обёртки `build-gui.sh`/chroot; подписан lifteo.ru (regular, Key ID `680aef80…d2324a`), `rpmsign-external verify` — успешно, `rpm-validator -p regular` — exit 0 (1 warning `[rpath]`), SHA-256 `3040b73bf7dc87c7d8ccc8609bc1a6e5db988a6f34037400c1fabfd154403f0d`; установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1-8`, SHA-256 `/usr/bin/ru.lifeteo.photocraft` `54e237d1…176b246e9` совпал; на MVK-T2101 (Aurora 5.1.6.110) `--version` → `PhotoCraft 0.23.1-8 (Aurora)`, `--diagnostics` подтвердил `arch: arm (32 bit)`, `/srv/shared` paths, `library check: ok`; запуск с иконки/APM и повторный запуск после остановки — процесс жив (RSS 271–278 МБ, 18 потоков), пакет и приложение оставлены установленным/запущенным. Визуальный снимок экрана и журналы не сняты: `audb-agent`/root SSH не настроены |
| GUI RPM `0.23.1-8` aarch64 (2026-12-30) | подписан lifteo.ru (regular), `rpmsign-external verify` — успешно, `rpm-validator -p regular` — exit 0 (1 warning `[rpath]`), SHA-256 `cbd7b9b5…cc0b43b4`; установлен на TrustPhone T1 (Aurora 5.2.2.170, aarch64), но запуск падает: `create_window_surface: BadAttribute` → `Invalid surface` (EGL отклоняет `EGL_RENDER_BUFFER=EGL_BACK_BUFFER`); исправлено в `wgpu-hal` `bd3d36b` (§11.9), проверка продолжена пакетом `0.23.1-9` |
| GUI RPM `0.23.1-9` aarch64 (2026-12-30) | сборка через SDK-обёртки; подписан тестовым `Noname developer` (anonymous regular, Key ID `1d8521d0…4b61e10`, на T1 допустим), `rpmsign-external verify` — успешно, `rpm-validator -p regular` — exit 0 (1 warning `[rpath]`), SHA-256 подписанного RPM `94d7acbc1e9624e763291bd53d583a7e00e947180add7ff130aec2c03de1c2a5`; после удаления `0.23.1-8` (APM `DeveloperMismatch`) установлен через APM как `/opt/app/ru.lifeteo.photocraft/0.23.1-9`; SHA-256 `/usr/bin/ru.lifeteo.photocraft` `2a72961f90cf6ce5c3cbba77022cb0fec532f89953ee6e35ff78305185bafe93` совпал; `--version` → `PhotoCraft 0.23.1-9 (Aurora)`, `--diagnostics` → `arch: aarch64 (64 bit)`, `library check: ok`, `/srv/shared` paths; запуск через APM и повторный запуск после остановки — процесс жив (RSS 269–308 МБ, 21 поток), пакет и приложение оставлены установленным/запущенным. Установлен `audb-agent` 0.4.2 (capabilities: screenshot/tap/swipe/key/permissions ready; display 720×1600 rotation 0); снимок экрана подтвердил главный экран PhotoCraft, тап 357,890 снял диалог «Update available», повторный снимок показал Home. `journalctl` не снимался (root SSH не настроен). |
| GUI RPM `0.23.1-10` armv7hl/aarch64 (2026-12-30) | `armv7hl` (68 МиБ, SHA-256 `dfaf18c3c931eb624e3b7d13a5c168f50dd2db0d5c2a1b5bf0bc0dfd926d3342`) подписан `lifteo.ru` (Key ID `680aef80…d2324a`), `rpmsign-external verify` — успешно, `rpm-validator -p regular` — exit 0 (1 warning `[rpath]`); установлен через APM на MVK-T2101 (Aurora 5.1.6.110) как `0.23.1-10` (запрос `package install` вернул timeout, но APM зарегистрировал выпуск; staging `/tmp/audb-app-rpm.DDTPPn` с совпавшим SHA удалён), SHA-256 `/usr/bin/ru.lifeteo.photocraft` `4f7abf6281828a3b1075090a394515620234139ab32430e078e30ed77595aab3` совпал, `--version` → `PhotoCraft 0.23.1-10 (Aurora)`, `--diagnostics` → `arch: arm (32 bit)`, `library check: ok`, запуск через APM — процесс жив (PID 15503, RSS 274 МБ); снимок экрана не снят (`audb-agent`/root SSH на MVK не настроены). `aarch64` (64 МиБ, unsigned SHA-256 `82393b9c22c461cfbbb0db29fed4b5fbadf948da4578cf27b149ff1c4fdad1d7`); тестовая копия подписана `Noname developer` (Key ID `1d8521d0…4b61e10`, SHA-256 `5038934b8cb3d1aaedb19a974251c6a30386ede4f9848775887e5b2caf7965f4`), verify/validator — успешно (exit 0, 1 warning `[rpath]`), установлена через APM на TrustPhone T1 (Aurora 5.2.2.170), SHA-256 бинарника `c59a21e7d30c54c1ca674d41213ffa0253187f7748d2b6286f4638fe22f6555d` совпал, `--version`/`--diagnostics` (`arch: aarch64 (64 bit)`) и главный экран PhotoCraft подтверждены снимком, пакет оставлен установленным/запущенным; журналы не снимались (root SSH не настроен) |
| UI Font Size на планшете (2026-12-29, `0.23.1-5` armv7hl) | масштабируются типографские роли craft и ширины кнопок диалогов; в New Document при Extra Large подписи `Close`/`Create` не обрезаны |
| `photocraft --version` / `--diagnostics` на устройстве (2026-12-29) | `PhotoCraft 0.23.1.2 (Aurora)`, `arch: arm (32 bit)`, `Aurora OS: yes`, `library check: ok`, data folder `/srv/shared/ru.lifeteo/photocraft/data` |
| Maliit + `ime_keyboard_inset` на устройстве (2026-12-29) | приложение открывает документ; фокус в поле поиска (кнопка Search) → `Maliit keyboard inset: 520 pt`, потеря фокуса → `0 pt`; пакет оставлен установленным |
| `photocraft --diagnostics` на устройстве | OK: `os: linux (Aurora)`, `arch: arm (32 bit)`, `library check: ok` |
| окно GUI | открывается через `wl_shell` + `qt_surface_extension`; кадры идут, GPU-канвас и GPU-композитор работают на Mali, Maliit показывает клавиатуру и доставляет текст (`docs/aurora-winit-port.md` §11.5–11.6) |
| `aarch64` | GUI-пакет `0.23.1-7` собран, подписан, проверен валидатором и запущен на «Квадре» (Aurora 5.2.1, Mali-G610): окно открывается. Ранее `0.23.1-5` упёрся в EGL 1.4 (`gl not compatible with provided surface`), а `0.23.1-6` — в segfault ABI `Display`; исправлено в `be97dfd` (§11.8) |

Ограничения измерений: `--gpu` проверялся через `doc.render` для полного 8-битного документа;
`maxSide` в автоматизации ограничен 2048 px и рисует CPU. Все проверки выше выполнены на `armv7hl`; на `aarch64`
проверен запуск `0.23.1-7` на «Квадре» (Aurora 5.2.1, Mali-G610).

## Ограничения

- Окно GUI открывается (`wl_shell` + `qt_surface_extension`, `docs/aurora-winit-port.md` §11) с
  патчами `wgpu-hal` для Android-EGL на Wayland (§11.5) и чтения float-текстур на Mali (§11.6).
  Исправления зафиксированы в форках: `danilvoe/wgpu` (`aurora/egl-wayland`, `be97dfd`) и
  `danilvoe/winit` (`aurora/m0-2`, `a250f92c`), поэтому сборка повторяется с чистого дерева.
  По умолчанию канвас рисует на GPU; `PHOTOCRAFT_CPU_CANVAS=1` возвращает CPU-канвас для
  сравнения.
- Maliit: базовая версия проверена на устройстве (клавиатура появляется по тапу, набранный текст
  доходит до приложения). Расширенный мост winit (2026-12-28) передаёт в Maliit `cursorRectangle`
  и цель поля, обрабатывает `updatePreedit`/Qt `keyEvent`/скрытие жестом, переподключается и
  отдаёт `ime_keyboard_inset`; `apps/photocraft-aurora` подставляет её в `safe_area_insets` (низ),
  чтобы поля и панели оставались над клавиатурой. На хосте это покрыто тестами winit (231) и
  `ui-egui` (`window_frame_tests`). На планшете MVK-T2101 (Aurora 5.1.6.110, 2026-12-29, пакет
  `0.23.1.2-1`): фокус в поле поиска показывает Maliit и даёт `ime_keyboard_inset = 520 pt`,
  потеря фокуса возвращает `0 pt` (лог `Maliit keyboard inset`). Передача курсора/цели,
  `updatePreedit`/`keyEvent`, скрытие жестом `imInitiatedHide`, внешняя клавиатура и визуальная
  перестройка/анимация Layout на устройстве отдельно не проверялись.
- При первом запуске через RuntimeManager после установки SailJail показывает системный запрос
  разрешений (`lipstick-windowprompt`, экран «PhotoCraft needs following access permission(s)»);
  без нажатия «Accept» приложение не стартует. На устройстве 2026-12-29 разрешения приняты и
  пакет `ru.lifeteo.photocraft` `0.23.1.2-1` оставлен установленным.
- На 2026-12-29 `Dockerfile.armv7hl` в текущем виде не собирается: базовый
  `ghcr.io/cross-rs/armv7-unknown-linux-gnueabihf:0.2.5` — Ubuntu 16.04, а не 22.04. Пакеты
  `0.23.1.2-1` собраны через локальные образы на Ubuntu 22.04 + GCC 12 (`photocraft-armv7-lld`
  для armv7hl и `cross-custom-aurora:aarch64...` для aarch64) с `CROSS_CONFIG`; `build.rs`
  экспортирует `main` для arm и aarch64. Образы из `Dockerfile.armv7hl`/`Dockerfile.aarch64`
  нужно привести в соответствие с README и проверить сборку; кросс-сборка под `aarch64`
  выполнена с LLD, на устройстве пакет не проверялся.
- После установки нового RPM закройте уже запущенный PhotoCraft и откройте заново: APM заменяет
  файлы, но старый процесс продолжает работать со старым бинарником, и правки не видны до
  перезапуска.
- Автоматические `Requires` отключены у CLI (см. выше); если пакет собирается в среде Aurora SDK и
  нужны автозависимости, уберите `AutoReqProv: no` и соберите спеку там.
- Кастомный `Dockerfile.armv7hl` (и `Dockerfile.aarch64` для aarch64) наследует официальный
  cross-образ (у него есть host `cc`) и добавляет GCC 12; проверенная сборка M1 шла на штатном образе
  `ghcr.io/cross-rs/armv7-...:0.2.5`, потому что пересборка кастомного образа упиралась в медленное
  зеркало Ubuntu. `Dockerfile.aarch64` ещё не собирался.
- Печать, системные диалоги, drag & drop, автообновление и прочие десктопные сервисы на Авроре не
  поддерживаются (подробнее — `docs/aurora-port.md`).
