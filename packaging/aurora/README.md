# PhotoCraft для ОС Аврора: сборка и RPM-пакеты

Каталог содержит кросс-сборку headless CLI под `armv7hl` (Aurora 5.1.6, 32-битный userspace) и
RPM-упаковку. Пакет GUI — заготовка под окно M0 (см. «Ограничения»): спека валидна, но бинарника
GUI на Авроре пока нет.

Целевые платформы:

| Аргумент `build.sh` | Rust target | RPM arch | Назначение |
|---|---|---|---|
| `armv7hl` (по умолчанию) | `armv7-unknown-linux-gnueabihf` | `armv7hl` | планшет MVK-T2101, Aurora 5.1.6 |
| `x86_64` | `x86_64-unknown-linux-gnu` | `x86_64` | эмулятор Aurora SDK |

## Состав каталога

```
packaging/aurora/
  README.md                              этот файл
  build.sh                               cross build -> staging -> rpmbuild -> подпись/валидация
  Dockerfile.armv7hl                     образ cross: Ubuntu 22.04 + GCC 12 armhf
  rpm/ai.storyteller.photocraft-cli.spec пакет CLI
  rpm/ai.storyteller.photocraft.spec     пакет GUI (заготовка M0)
  rpm/ai.storyteller.photocraft.desktop  .desktop приложения
  rpm/manifest.json                      образец манифеста (только для 5.2+, по умолчанию не ставится)
  rpm/icons/{86x86,108x108,128x128,172x172}/ai.storyteller.photocraft.png
```

`Cross.toml` в корне репозитория направляет `armv7-unknown-linux-gnueabihf` на
`packaging/aurora/Dockerfile.armv7hl`. Путь в `dockerfile` cross считает относительно `Cargo.toml`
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
  Добавьте нужный каталог в `PATH`, либо вызывайте инструменты по полному пути.
- ImageMagick (`magick`) — только чтобы перегенерировать иконки.

Ключи и сертификаты подписи в репозиторий не кладутся: build.sh берёт пути из `AURORA_KEY` и
`AURORA_CERT`.

## Сборка

```sh
cd packaging/aurora
./build.sh armv7hl
```

Шаги:

1. версия Авроры — это `<версия workspace>.<номер релиза Авроры>`: база читается из
   `[workspace.package]` в корневом `Cargo.toml`, номер релиза — из `packaging/aurora/RELEASE`
   (сейчас `1` → `0.23.1.1`). Номер релиза увеличивается на каждый выпуск пакета для Авроры;
   `AURORA_RELEASE=N` переопределяет его, `AURORA_VERSION=...` задаёт полную версию явно;
2. `cross build -p photocraft-cli --release --target <target> --no-default-features` с
   `PHOTOCRAFT_OVERRIDE_VERSION=<версия Авроры>`, чтобы бинарник показывал ту же версию;
   (опционально `--features gpu,heif`);
3. бинарник, `.desktop` и иконки копируются в `build/stage/` (иконки — под именем пакета);
4. `rpmbuild -bb` с временным topdir. По умолчанию используется хостовая сборка (preview); для
   пакета, который примет `rpmsign-external` и `rpm-validator`, укажите `AURORA_RPM_CHROOT` —
   корневой каталог Aurora x86_64 из Platform SDK, сборка идёт внутри `chroot` его rpm 4.16;
5. по флагам — подпись и валидация;
6. RPM копируется в `build/`; после успешной сборки промежуточные `build/stage/` и `build/rpmbuild/`
   удаляются, при ошибке остаются для разбора.

Результат для версии 0.23.1 с релизом Авроры 1:

```
packaging/aurora/build/ai.storyteller.photocraft-cli-0.23.1.1-1.armv7hl.rpm
```

Полную версию для пакета и `PHOTOCRAFT_OVERRIDE_VERSION` для бинарника печатает
`packaging/aurora/version.sh`; её же нужно передавать в `--define "aurora_version ..."` при
сборке GUI-пакета и в `PHOTOCRAFT_OVERRIDE_VERSION` при сборке его бинарника, чтобы
`--version` на устройстве показывал версию Авроры (`PhotoCraft 0.23.1.1 (Aurora)`).

Переменные окружения:

| Переменная | Значение | Действие |
|---|---|---|
| `AURORA_RELEASE` | `1` | переопределить номер релиза Авроры из `packaging/aurora/RELEASE` |
| `AURORA_VERSION` | `0.23.1.1` | переопределить полную версию Авроры (для локальных/backport-сборок) |
| `AURORA_GPU=1` | | включить feature `gpu` (по умолчанию default-фичи выключены) |
| `AURORA_HEIF=1` | | включить `heif` (HEIC/HEIF) |
| `AURORA_SIGN=1` | | подписать RPM; нужны `AURORA_KEY` и `AURORA_CERT` |
| `AURORA_KEY` | путь к PEM | ключ подписи, не коммитить |
| `AURORA_CERT` | путь к PEM | сертификат подписи, не коммитить |
| `AURORA_VALIDATE=1` | | `rpm-validator -p regular` по собранному RPM |

Пример полного цикла:

```sh
export AURORA_KEY="$HOME/AuroraProject/regular_key.pem"
export AURORA_CERT="$HOME/AuroraProject/regular_cert.pem"
AURORA_GPU=1 AURORA_SIGN=1 AURORA_VALIDATE=1 ./build.sh armv7hl
```

### Сборка без build.sh

```sh
cd packaging/aurora
mkdir -p build/stage build/rpmbuild/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
install -Dm755 ../../target/armv7-unknown-linux-gnueabihf/release/photocraft-cli \
  build/stage/photocraft-cli
AURORA_STAGE="$PWD/build/stage" rpmbuild -bb rpm/ai.storyteller.photocraft-cli.spec \
  --define "_topdir $PWD/build/rpmbuild" \
  --define "_sourcedir $PWD/rpm" \
  --define "aurora_version 0.23.1.1" \
  --target armv7hl
```

Без `AURORA_STAGE` спека ищет бинарник в `_sourcedir`. Файл-заглушку вместо настоящего бинарника
в репозиторий не кладите: для проверки спеки используйте временный каталог в `/tmp`.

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
AURORA_KEY="$HOME/AuroraProject/regular_key.pem" \
AURORA_CERT="$HOME/AuroraProject/regular_cert.pem" \
./build.sh armv7hl
```

Нужен root (или `sudo`): `chroot` монтирует staging внутри target и удаляет временный topdir.
Без `AURORA_RPM_CHROOT` host-сборка остаётся только для просмотра спеки.

## Dockerfile.armv7hl

Образ намеренно собран на `ubuntu:22.04` с GCC 12 (`gcc-12-arm-linux-gnueabihf`,
`g++-12-arm-linux-gnueabihf`, `libc6-dev-armhf-cross`, `libstdc++-12-dev-armhf-cross`,
`pkg-config`). Причины:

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

### `ai.storyteller.photocraft-cli`

- `main`-бинарник — `/usr/bin/ai.storyteller.photocraft-cli` (имя обязано совпадать с именем
  пакета: валидатор считает его главным и отвергает другие исполняемые файлы и симлинки в
  `/usr/bin`); каталог `/usr/bin` пакет не содержит (валидатор запрещает прямое владение им);
- `.desktop` с `Terminal=true` и `NoDisplay=true` и иконки 86/108/128/172 устанавливаются, потому
  что валидатор проверяет их и для headless-пакета;
- `AutoReqProv: no`: ELF собран cross'ом вне сборочного окружения Авроры, поэтому автоматические
  зависимости хоста (`rtld(GNU_HASH)` на Fedora, ничего на ALT) не переносимы. На 5.1 нужные
  `libc`/`libgcc` уже есть в системе.
- запуск на устройстве: `/usr/bin/ai.storyteller.photocraft-cli` (симлинк `photocraft-cli`
  валидатор не пропускает; сокращение — оболочный alias, не файл пакета).

### `ai.storyteller.photocraft`

Ставит `/usr/bin/ai.storyteller.photocraft` (бинарник собирается как `photocraft-aurora`),
`.desktop` и иконки 86/108/128/172. Пакет собран, подписан, прошёл `rpm-validator -p regular` и
установлен через APM; `--diagnostics` на устройстве отвечает. Для бустера `silica-qt5`
GUI-бинарник экспортирует `main` (флаг линкера `--export-dynamic` в `build.rs`).

Окно открывается на устройстве через `wl_shell` и `qt_surface_extension` — порт в ветке
`aurora/m0-2` локального клона `storytold/winit` (`docs/aurora-winit-port.md` §11). Первый кадр
требует патчей `wgpu-hal` 30.0.1 для Android-EGL на Wayland (§11.5) и чтения float-текстур на
Mali (§11.6); они закреплены в форке `danilvoe/wgpu`, а `apps/photocraft-aurora` включает фичу
`winit/wayland-maliit`. Окно 1200×2000 с интерфейсом PhotoCraft видно, кадры идут; GPU-канвас и
GPU-композитор работают на Mali и включены по умолчанию.

`PHOTOCRAFT_OPEN=/path/to/photo.png` открывает один документ при старте: у иконки нет аргументов,
а системного файлового диалога ещё нет (M3). `PHOTOCRAFT_CPU_CANVAS=1` возвращает CPU-канвас.

`PHOTOCRAFT_LOG=error|warn|info|debug|trace` включает stderr-лог приложения и его зависимостей
(`apps/photocraft-aurora/src/platform/logging.rs`); без переменной лог выключен. Это единственный
способ прочитать причину сбоя запуска на устройстве, где нет журнала для SSH-сессии.

## `.desktop` и данные приложения

`.desktop` повторяет требования Авроры: `X-Nemo-Application-Type=silica-qt5`, `Icon` и `Name`
пакета, `Exec`/`ExecDBus` на `/usr/bin/ai.storyteller.photocraft`, `[X-Application]` с разрешениями и
`OrganizationName=ai.storyteller`, `ApplicationName=photocraft`,
`[X-Aurora-Application] Orientation=Landscape`. `MimeType` перечисляет изображения и PSD,
`Categories=Graphics;2DGraphics;RasterGraphics;Photography;`.

Данные приложения на устройстве: `/srv/shared/ai.storyteller/photocraft/data` и
`.../cache`. Путь установки `/opt/app/<id>/<version>/` создаёт APM; в спеке и в коде его
хардкодить нельзя.

`--diagnostics` из SSH-сессии показывает XDG-фолбэк (`~/.local/share/photocraft`): вне песочницы
`/srv/shared/ai.storyteller` ещё не создан и недоступен на запись. При запуске с иконки Sailjail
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
  --method ru.omp.APM.Install /home/defaultuser/Downloads/ai.storyteller.photocraft-cli-0.23.1.1-1.armv7hl.rpm "{}"
```

APM ставит приложение в `/opt/app/ai.storyteller.photocraft-cli/<release>/`, переключает `current`
и создаёт `/usr/bin/ai.storyteller.photocraft-cli`; в rpmdb такого пакета нет, поэтому проверять
установку нужно через APM, а не `rpm -q`. Файлы в `/home` и `/tmp` на устройстве смонтированы
`noexec`, а запуск вне `/opt/app`/`/usr/bin` запрещён IMA/Sailjail — запускать бинарник можно только
после установки пакета.

## Aurora 5.1 и 5.2: `manifest.json`

| Что | Aurora 5.1.6 | Aurora 5.2+ |
|---|---|---|
| CLI-пакет | да | да |
| GUI-пакет | заготовка M0 | заготовка M0 |
| `manifest.json` в корне пакета | нельзя (валидатор отвергает) | можно, с `minOSVersion` |
| Рендер GUI | GLES через hybris, Vulkan нет | GLES и Vulkan (если ICD есть) |
| `.desktop`, иконки, APM | да | да |

- `manifest.json` с `minOSVersion` понимает только Aurora 5.2+. На 5.1 корневой `/manifest.json`
  валидатор отвергает, и установка ломается.
- Поэтому по умолчанию манифест не ставится: в обеих спеках строки для него закомментированы, а
  `rpm/manifest.json` — образец для сборки под магазин на 5.2+:

  ```json
  { "minOSVersion": "5.2" }
  ```

  Для ветки магазина раскомментируйте `install`/`%files` в спеке.
- Для 5.1 пакет собирается без манифеста; отсутствие манифеста установку не ломает.
- Vulkan на 5.1 недоступен (ICD нет), рендер GUI — только GLES через hybris; для CLI это неважно.

## Иконки

Иконки в `rpm/icons/` — производные от собственной иконки проекта
`assets/app-icon/photocraft-1024.png`:

```sh
for size in 86 108 128 172; do
  magick assets/app-icon/photocraft-1024.png -filter Lanczos -resize ${size}x${size} -strip \
    packaging/aurora/rpm/icons/${size}x${size}/ai.storyteller.photocraft.png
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
| RPM внутри Aurora x86_64 target (`AURORA_RPM_CHROOT`) | OK: `ai.storyteller.photocraft-cli-0.23.1.1-1.armv7hl.rpm`, 24 МиБ |
| `rpmsign-external sign` (ГОСТ, `OPENSSL_ENGINES`) | OK |
| `rpm-validator -p regular` | 0 ошибок; 2 предупреждения: `-` в `ApplicationName` и пустой `rpath` |
| установка через APM на устройстве | OK, `/opt/app/ai.storyteller.photocraft-cli/0.23.1.1-1`, `/usr/bin/ai...` |
| convert PNG → JPEG/TIFF/PSD/PNG/WebP на устройстве | OK, 0,15–0,35 с, RSS 92–168 МБ |
| `serve` (headless control): open → inspect → save | OK, документ 800×600, 16 бит |
| `mcp --headless`: `initialize`, `tools/list` | OK |
| `serve --gpu` на 8-битном документе | **GPU adapter: Mali-G52 (Gl, hardware)**, кадр совпал с CPU |
| 16-битный документ с `--gpu` | честный отказ: «нужен CPU-композитор», fallback на CPU с причиной |
| 24 Мп, 3 слоя, Gaussian Blur | 4,6 с, пик RSS **1,95 ГБ** (32-битный процесс; OOM нет) |
| 24 Мп, 3 слоя: PNG + PSD | 14,4 с, пик RSS 1,96 ГБ, PSD 270 МБ |
| GUI RPM (`ai.storyteller.photocraft`) | собран из `photocraft-aurora` (257 МБ), подписан, валидатор: 0 ошибок, установлен через APM |
| `photocraft --diagnostics` на устройстве | OK: `os: linux (Aurora)`, `arch: arm (32 bit)`, `library check: ok` |
| окно GUI | не запускалось: winit без `wl_shell`; см. `docs/aurora-winit-port.md` |

Ограничения измерений: `--gpu` проверялся через `doc.render` для полного 8-битного документа;
`maxSide` в автоматизации ограничен 2048 px и рисует CPU. Окно GUI ещё не проверялось — для него
нужен порт `wl_shell`/Maliit в `storytold/winit` (`docs/aurora-winit-port.md`).

## Ограничения

- Окно GUI открывается (`wl_shell` + `qt_surface_extension`, `docs/aurora-winit-port.md` §11) с
  патчами `wgpu-hal` для Android-EGL на Wayland (§11.5) и чтения float-текстур на Mali (§11.6).
  Исправления зафиксированы в форках: `danilvoe/wgpu` (`aurora/egl-wayland`, `8d54ee1`) и
  `danilvoe/winit` (`aurora/m0-2`, `424eab06`), поэтому сборка повторяется с чистого дерева.
  По умолчанию канвас рисует на GPU; `PHOTOCRAFT_CPU_CANVAS=1` возвращает CPU-канвас для
  сравнения. Maliit проверен на устройстве: клавиатура появляется по тапу, набранный текст доходит
  до приложения.
- После установки нового RPM закройте уже запущенный PhotoCraft и откройте заново: APM заменяет
  файлы, но старый процесс продолжает работать со старым бинарником, и правки не видны до
  перезапуска.
- Автоматические `Requires` отключены у CLI (см. выше); если пакет собирается в среде Aurora SDK и
  нужны автозависимости, уберите `AutoReqProv: no` и соберите спеку там.
- Кастомный `Dockerfile.armv7hl` теперь наследует официальный cross-образ (у него есть host `cc`) и
  добавляет GCC 12; проверенная сборка M1 шла на штатном образе `ghcr.io/cross-rs/armv7-...:0.2.5`,
  потому что пересборка кастомного образа упиралась в медленное зеркало Ubuntu.
- Печать, системные диалоги, drag & drop, автообновление и прочие десктопные сервисы на Авроре не
  поддерживаются (подробнее — `docs/aurora-port.md`).
