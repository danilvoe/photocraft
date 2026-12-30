# План портирования PhotoCraft на ОС Аврора

Статус: план, а не обязательство. Документ фиксирует, во что обойдётся порт, что его блокирует и в каком
порядке идёт работа; оценки этапов — для одного-двух инженеров.

Целевая платформа: **планшет MVK-T2101, ОС Аврора 5.1.6.110**, внешняя периферия (мышь, клавиатура).
Целевые архитектуры: **`armv7hl`** (32-битный userspace на aarch64-ядре, Unisoc T618 — проверенный стенд) и
**`aarch64`** (64-битный userspace; нужен для 64-битных устройств Aurora). `x86_64` — только эмулятор Aurora SDK.

Источники фактов: официальная документация портала разработчиков Авроры (SDK, песочница, данные
пользователя, публичные API, Wayland/Lipstick, валидация пакетов), инспекция этого репозитория и очная
проверка целевого планшета по SSH (сведена в §0.1). Непроверенное помечено как задача спайка M0.

---

## 0. Рамки и принципы

1. **Не форкаем PhotoCraft в отдельную кодовую базу.** Порт — это новый L6-крейт `apps/photocraft-aurora`
   (тонкая платформенная обвязка) + `packaging/aurora/`. Ядро L0–L5 (21 крейт) переиспользуется как есть.
2. **Правки платформенного слоя — только в `storytold/*`** (правило AGENTS.md 9–10): `winit`, `craft-*`,
   оконный/файловый/буферный сервисы живут в craft-libs, а не в приложении.
3. **Ничего не переносим из GPL-примеров портов** (правило 23). Сборка и упаковка выводятся из документации
   Авроры; сторонние репозитории читаются только как отчёт о поведении ОС, не как исходники.
4. **Один PR — одна задача**, с прогоном чеков §7. Работа начинается с issue и claim (правила 5–6).
5. **Всё, что не поддержано, честно помечается** в UI/CLI/MCP (правило 15): например «давление пера недоступно»
   вместо тихого игнора.

### 0.1. Устройство проверки (снято по SSH, Аврора 5.1.6.110)

| Что | Значение | Следствие для порта |
|---|---|---|
| Модель / SoC | MVK-T2101, Unisoc T618 (UMS512), 8 ядер, NEON (`asimd`) есть | сборка с `+neon` безопасна, `target-cpu` не задавать |
| Ядро | Linux 5.4.161 **aarch64**, userspace **armv7hl, 32 бита** (`getconf LONG_BIT` = 32) на проверенном планшете | триплеты сборки — `armv7-unknown-linux-gnueabihf` и `aarch64-unknown-linux-gnu` (aarch64 проверен на Aurora 5.2.1/Mali-G610, `docs/aurora-winit-port.md` §11.8) |
| ОС | Aurora 5.1.6.110 «Petropavlovsk-Kamchatsky» | `minOSVersion` = 5.1; Vulkan недоступен (он с 5.2) |
| glibc / libstdc++ | glibc **2.38**, `libstdc++.so.6.0.30` (GCC 12) | собирать на glibc ≤ 2.38 и GCC 12 (Ubuntu 22.04 + gcc-12) |
| Память | 3546 МБ RAM, 2199 МБ swap, ~2,3 ГБ доступно; адресное пространство процесса 32-битное | **бюджет документа считать от ~1,5 ГБ**, а не от RAM |
| Экран | DSI 1200×2000, `theme_pixel_ratio = 1` (dconf), `QT_WAYLAND_FORCE_DPI=96` | `pixels_per_point` ≈ 1.0; EDID пустой, физический размер из OС не получить |
| GPU | Mali-G52 через **libhybris** (`libGLES_mali.so` → OpenGL ES 3.2), Vulkan ICD нет | wgpu только `Backends::GL`; Mesa/llvmpipe есть как софт-фолбэк |
| Графика в системе | `/usr/lib/libEGL.so.1`, `libGLESv2.so.2`, `libwayland-{client,cursor,egl}.so`, `libxkbcommon`, `libfontconfig`, `libfreetype` | всё нужное на месте; линковать только `libc`+`libgcc_s` |
| Композитор | Lipstick 0.46.14 на QtWayland **5.6.3** | в Qt 5.6 нет xdg-shell: окно = **`wl_shell` + `qt_surface_extension`** |
| Протоколы в композиторе | `wl_shell`, `wl_data_device_manager`, `qt_surface_extension`, `wl_text_input_manager` | **`xdg_wm_base` отсутствует** → стоковый winit не откроет окно |
| Виртуальная клавиатура | Maliit 0.99.1 (`maliit-server`, Qt-плагин `QT_IM_MODULE=Maliit`, `libmaliit-glib`); в установленном Rust-порте найдены `org.maliit.server`, `/org/maliit/server/address`, `com.meego.inputmethod.inputcontext` | текст идёт через **D-Bus Maliit**, а не через `zwp_text_input_v2/v3`; путь проверен на этом устройстве |
| Перо | в `/proc/bus/input/devices` только `himax-touchscreen`; `zwp_tablet` в композиторе нет | **пера нет** → бэкенд `tablet-v2` из плана убираем |
| Лончер / запуск | `invoker` (mapplauncherd), `X-Nemo-Application-Type=silica-qt5`, APM ставит в `/opt/app/<id>/<version>/` + `current` | пакет кладём в `/usr/bin`, APM переносит сам |
| Отладка на устройстве | нет `gdb`, `strace`, `journalctl` для пользователя, нет `wayland-info`/`eglinfo` | логи только свои (`RUST_LOG`/файл), диагностика — через приложение |
| Диск | 3,0 ГБ свободно на `/`, 40 ГБ на `/home` | размер пакета не проблема |
| Прочее | 26 сторонних приложений в `/opt/app`, включая SDL2-игры и уже установленный Rust-порт (`ru.lifeteo.yamusicrs`, 18,5 МБ, APM, подпись `regular`) | путь «Rust в RPM через APM» на этом устройстве рабочий |

### Решения, которые нужно принять до старта

| Вопрос | Варианты | Влияние |
|---|---|---|
| Pen-ввод | **снят с плана**: на целевом планшете пера нет | −2–3 недели из M4 |
| Публикация | магазин Авроры / RuStore / корпоративная поставка | `manifest.json`, `minOSVersion`, сертификат |
| Минимальная версия ОС | **5.1.6** (фактическая на устройстве) / 5.2 | на 5.1 корневой `/manifest.json` валидатор не принимает |
| Идентификаторы пакета | **`ru.lifeteo.photocraft`** (GUI) / **`ru.lifeteo.photocraft-cli`** (CLI) | `.desktop`, иконки, `/usr/bin`, `/srv/shared/ru.lifeteo` |
| Архитектура поставки | **`armv7hl` + `aarch64`** | оба таргета обязательны: `build.sh`, `Cross.toml` и Dockerfile-образы поддерживают оба; на aarch64 запуск проверен на Aurora 5.2.1/Mali-G610 (§11.8) |

---

## 1. Целевая архитектура порта

```
apps/photocraft-aurora/        L6, новый крейт
  src/main.rs                  сборка сервисов + запуск eframe-цикла
  src/services.rs              сервисы редактора: файловый chooser, настройки, запись
  # общие платформенные сервисы — в SDK `auroracraft` (отдельный репозиторий, dependency по git rev),
  # крейт `aurora-platform`: обнаружение Авроры, пути /srv/shared/$Org/$App/{data,cache} и XDG-фолбэк,
  # stderr-лог (<PRODUCT>_LOG), preflight библиотек; в продукт не копируются.
  # крейт `aurora-egui`: общая инициализация eframe (app id, размеры, persistence, шрифты),
  # GL-only wgpu instance (через `aurora-wgpu`) и `KeyboardInset` (через `aurora-winit`);
  # крейт `aurora-winit`: пин winit-форка с `wayland-maliit` и `KeyboardInset` (нижний отступ Maliit);
  # крейт `aurora-wgpu`: пин `wgpu-hal`, GL-only instance на Авроре и при `PHOTOCRAFT_GL=1`, limits;
  # files/open_uri/intents/diagnostics уже в SDK aurora-platform (open_uri подключён в services.rs);
  # запланированные сервисы: clipboard/theme и полный egui-chooser в самом SDK
  # общий packaging pipeline — в SDK `auroracraft` (scripts/build-aurora.sh, aurora-version.sh,
  # validate-rpm.sh и packaging/templates/*.in): spec и desktop рендерятся из шаблонов, не копируются.
  # sdk-root.sh берёт SDK по тому же rev, что `aurora-platform` в Cargo.toml (env, сосед, кэш).

packaging/aurora/
  build.sh                     CLI: тонкая обёртка над SDK build-aurora.sh (armv7hl/aarch64/x86_64)
  build-gui.sh                 GUI: тонкая обёртка над SDK build-aurora.sh (chroot-сборка по умолчанию)
  version.sh                   обёртка над SDK aurora-version.sh
  sdk-root.sh                  поиск SDK по пину `aurora-platform` (AURORACRAFT_DIR, ../auroracraft, кэш)
  photocraft-cli.conf          конфиг пакета CLI: id, Cargo-пакет, desktop, иконки
  photocraft-aurora.conf       конфиг пакета GUI: id, Cargo-пакет, desktop, иконки, chroot
  cross-armv7hl.toml, cross-aarch64.toml  CROSS_CONFIG GUI (образы + линкеры)
  Dockerfile.armv7hl           Ubuntu 22.04, GCC 12, armhf cross toolchain
  Dockerfile.aarch64           Ubuntu 22.04, GCC 12, aarch64 cross toolchain
  .cargo/config.toml           линкер arm-linux-gnueabihf-gcc-12, --build-id, --export-dynamic
  rpm/icons/{86x86,108x108,128x128,172x172}/
  rpm/manifest.json            только для сборки под магазин (см. риск R5)
```

Изменения вне нового крейта (по слоям):

| Место | Работа | Почему там |
|---|---|---|
| `storytold/winit` | **`wl_shell` + Maliit + content orientation** — обязательно, xdg-shell на устройстве нет | форк окна уже там (`[patch.crates-io]` в корневом `Cargo.toml`) |
| craft-libs / `craft-host` | Aurora-бэкенд `Files`, буфер, `open_uri` | общий сервис для всех приложений Craft |
| `crates/ui-egui/src/gpu_canvas.rs` | выбор бэкенда wgpu (`Backends::GL`), отключаемый accesskit | общая точка настройки поверхности и адаптера |
| `apps/photocraft/src/linux_libs.rs` | аналог preflight для Авроры (`libEGL`, `libGLESv2`, `libwayland-client`) | уже проверяет отсутствующие библиотеки |
| `crates/tablet` | **не трогаем на этом этапе**: пера на устройстве нет | — |
| `xtask/src/layers.rs` | регистрация нового L6-крейта | `cargo xtask layers` |

---

## 2. Этапы

Оценки — для 1–2 инженеров, без учёта времени на ревью upstream в craft-libs.

### M0. Спайк на реальном планшете (1–1,5 недели) — решающий этап

Что уже снято с устройства (см. §0.1): xdg-shell нет, окно = `wl_shell`; GLES 3.2 через hybris; пера нет;
клавиатура работает через D-Bus Maliit (проверено сторонним портом); glibc 2.38 / GCC 12; сборка 32-битная.
Поэтому у спайка осталось три неизвестных: окно `wl_shell`, GLES через hybris-EGL и связка RPM → APM.

Задачи:

- [ ] M0-1. Поднять Platform SDK с **armv7hl и aarch64 build-target** (sysroot для линковки), эмулятор
      Aurora SDK, ключ/сертификат `regular`; доступ к устройству по SSH уже есть.
- [x] M0-2. `wl_shell`-ветка в `storytold/winit`: создание окна, `qt_surface_extension`, маппинг.
      Сделано и проверено на устройстве (ветка `aurora/m0-2`, `docs/aurora-winit-port.md` §11).
      Полноэкранный режим, content orientation и повторный тап иконки ещё не проверялись.
- [x] M0-3. Минимальное окно: eframe 0.37 + wgpu на `Backends::GL` через hybris-EGL. Окно 1200×2000
      с интерфейсом PhotoCraft открывается на устройстве с патчем wgpu-hal (Android-EGL на Wayland,
      `docs/aurora-winit-port.md` §11.5). GPU-канвас и GPU-композитор работают на Mali/hybris после
      исправления `textureLoad` в `wgpu-hal` (§11.6) и включены по умолчанию;
      `PHOTOCRAFT_CPU_CANVAS=1` возвращает CPU-канвас (M0-6). Оба форка закреплены в `Cargo.toml`
      через `rev`.
- [x] M0-4. Текст: фокус в поле egui → Maliit. Код моста — фича `wayland-maliit` в
      `storytold/winit` (`docs/aurora-winit-port.md` §11.1). Проверено на устройстве на базовой
      версии моста: тап в поле показывает экранную клавиатуру, набранный текст появляется в поле.
      Расширенный мост (2026-12-28) передаёт в Maliit `updateWidgetInformation` с `cursorRectangle`
      и целью поля (пароль скрыт), обрабатывает `updatePreedit`, Qt `keyEvent`,
      `imInitiatedHide`/`activationLostEvent`, переподключается после рестарта Maliit и отдаёт
      `WindowExtWayland::ime_keyboard_inset`; на хосте это покрыто тестами, а на устройстве
      (2026-12-29, пакет `0.23.1.2-1`) проверены показ/скрытие по фокусу и inset 0 ↔ 520 pt.
      Передача курсора/цели, `updatePreedit`/`keyEvent` и `imInitiatedHide` на устройстве
      отдельно не проверялись. Выделение Maliit по-прежнему не передаётся.
- [ ] M0-5. Масштаб: снять фактический `wl_output.scale`/`geometry`; при `theme_pixel_ratio = 1` проверить
      читаемость при 1.0 и подобрать пользовательскую настройку 100–175 %.
- [ ] M0-6. Производительность в 32-битном адресном пространстве armv7hl и на aarch64: 12 и 24 Мп,
      полный refresh, фильтр, панорама, три слоя. Записать FPS, мс, RSS и момент первого OOM/отказа аллокации.
- [ ] M0-7. Пакет: `build.sh` → RPM (armv7hl; для aarch64 — `./build.sh aarch64`) → `rpmsign-external` →
      `rpm-validator -p regular` → установка через APM → запуск с лончера. Сверить раскладку с уже установленным портом в
      `/opt/app/<id>/<version>/`. Версия пакета для Авроры — `<версия workspace>-<номер релиза
      Авроры>` (RPM `Version` и `Release`); номер релиза хранится в `packaging/aurora/RELEASE` и
      печатается `packaging/aurora/version.sh` (сейчас `0.23.1-10`).
- [ ] M0-8. Записать результат в §8 и подтвердить план M2.

**DoD:** окно с egui и вводом текста открывается с иконки на планшете; RPM подписан, проходит валидатор и
ставится; в §8 заполнены цифры и вердикт «какой путь ввода текста работает».

### M1. Headless-пакет `photocraft-cli` (~1 неделя)

Цель: быстрый полезный результат и проверка ядра на ARM (32-битный armv7hl и 64-битный aarch64) без графики.

- [x] M1-1. `cross`-сборка `photocraft-cli` для **`armv7-unknown-linux-gnueabihf`** (без фичи `gpu` и с ней).
- [ ] M1-1a. То же для **`aarch64-unknown-linux-gnu`** (без `gpu` и с ней): сборка и проверка на aarch64
      ещё не выполнялись; `build.sh aarch64` и `Dockerfile.aarch64` готовы.
- [x] M1-2. RPM с `/usr/bin/photocraft-cli`, без `.desktop` (или с `Terminal=true` только для dev).
- [ ] M1-2a. RPM для `aarch64` (собирается тем же `build.sh aarch64`; не проверялся).
- [ ] M1-3. Прогнать на устройстве: конвертация JPEG/TIFF/PSD/PNG, `--features heif`, батч по `~/Pictures`,
      MCP-сервер с `--automation-read-root ~/Pictures --automation-write-root ~/Pictures` (правило 18).
- [ ] M1-4. Зафиксировать время на файл и RSS → базовая линия для M4 и проверка 32-битных лимитов.

**DoD:** на устройстве конвертируются фото из `~/Pictures`, MCP отвечает по loopback; цифры в §8.

### M2. Окно и ввод (4–6 недель: ветка `wl_shell` уже выбрана)

- [ ] M2-1. `apps/photocraft-aurora` с реальным `PhotocraftApp` вместо демо-окна.
- [ ] M2-2. `gpu_canvas`: `Backends::GL`, `--safe-gpu` и CPU-режим работают; недоступность GLES не роняет
      приложение, а показывает причину (в `render_path.rs` уже есть типизированные причины).
- [ ] M2-3. accesskit: AT-SPI на устройстве нет — не поднимать D-Bus-адаптер на планшете (тесты
      доступности остаются на хосте, правило 21).
- [ ] M2-4. Ориентация и масштаб: `Landscape` в `.desktop` + content orientation в окне,
      `pixels_per_point` ≈ 1.0 с пользовательской поправкой, без хардкода. **Частично:** на
      планшете интерфейс по умолчанию стартует с `UI Font Size = Extra Large` (20/12); старое
      сохранённое `Small` один раз мигрирует, дальнейший выбор пользователя сохраняется. Размер
      шрифта масштабирует типографские роли craft и минимальные ширины кнопок диалогов, поэтому
      при Extra Large подписи `Close`/`OK`/`Cancel` не обрезаются. Кнопок окна
      (свернуть/развернуть/закрыть) в строке заголовка нет, в том числе после перечитывания
      раскладки при фокусе.
- [ ] M2-5. Клавиатура и мышь: Alt/Ctrl-аккорды, колесо, средняя кнопка, курсоры.
- [ ] M2-6. Maliit: показать/скрыть по фокусу, перестроение Layout под клавиатуру, поведение без клавиатуры
      (внешняя клавиатура не должна вызывать экранную). **Частично:** мост winit публикует
      `WindowExtWayland::ime_keyboard_inset`, `aurora_egui::keyboard::keyboard_inset_callback`
      (SDK `auroracraft`, поверх `aurora-winit`) через `Services::keyboard_inset` подставляет её в
      `RawInput::safe_area_insets`
      (нижний отступ) до раскладки кадра; есть тесты
      `ui-egui` на публикацию и сброс отступа. На устройстве 2026-12-29 (пакет `0.23.1.2-1`)
      проверено: фокус в поле поиска → клавиатура Maliit и `Maliit keyboard inset: 520 pt`,
      потеря фокуса → `0 pt`. После `imInitiatedHide` нужен повторный показ по тапу; поведение с
      внешней клавиатурой и без Maliit, а также визуальная перестройка Layout не подтверждены.
- [ ] M2-7. Сворачивание/возврат, потеря/восстановление GPU-устройства (`gpu_status.rs`), выход.

**DoD:** приложение открывается с иконки, показывает документ, рисует кистью мышью, переживает
сворачивание и потерю устройства; панели не обрезаны на 1200×2000.

### M3. Системные сервисы (3–5 недель)

- [ ] M3-1. `Files`: свой egui-браузер (старт в `~/Pictures`, фильтры форматов, «Сохранить как»), плюс
      понятная ошибка вне разрешённых каталогов. Без `xdg-desktop-portal`, без GTK. **Частично:**
      `services::native` подключает `craft::dialogs::service::FileService`/`FilePanels` с принудительным
      встроенным `FileChooser` (`fallback = true`) и стартом в `~/Pictures`; стартовый каталог,
      атомарная запись, same-entry и `AllowedRoots` вынесены в `aurora_platform::files` (на Авроре
      чтение/запись вне разрешённых папок возвращают `PermissionDenied`, запись — понятную ошибку),
      в SDK также есть общий `aurora_egui::files::FileChooser`; осталась проверка на устройстве и
      решение, заменять ли craft-chooser на SDK-modal.
- [ ] M3-2. Заменить `rfd::MessageDialog` в `apps/photocraft/src/main.rs` и `startup_report.rs` на egui-модал.
- [ ] M3-3. Буфер обмена: текст и PNG через `wl_data_device` (протокол в композиторе есть); при отказе —
      явное «недоступно». `wlr-data-control` не использовать.
- [ ] M3-4. `open_uri`: интент `OpenURI` (`ru.omp.RuntimeManager`), фолбэк с сообщением. **Частично:**
      реализовано в SDK `aurora_platform::open_uri` (свой D-Bus-клиент, без `xdg-open`), подключено в
      `services::native` как `Services::open_url`; проверено на хосте с поддельным RuntimeManager на
      реальном `dbus-daemon`, на устройстве ещё не проверялось, фолбэк-сообщение в UI не добавлено.
- [ ] M3-5. Интенты: `Start` (повторный тап поднимает окно), открытие изображения из «Файлов»
      (`MimeType` в `.desktop` + обработчик аргументов/интента). В SDK есть
      `aurora_platform::intents::IntentHandler` и `aurora_egui::lifecycle::start_intent_handler`;
      в PhotoCraft ещё нужно добавить `ExecDBus`/регистрацию сервиса и проверить на устройстве.
- [ ] M3-6. Пути и разрешения: `Permissions=Pictures;UserDirs;Internet`, `OrganizationName`/`ApplicationName`,
      `~/Pictures` по умолчанию для Open/Save, `/srv/shared/<org>/...` для настроек и кэша.
      На `/opt/app/...` не писать — каталог только на чтение. **Частично:** `.desktop`, `/srv/shared` и
      сохранение настроек в data-dir (`SettingsStore`) подключены, Open/Save стартуют в `~/Pictures`;
      ограничение каталогов на устройстве ещё не проверено.
- [ ] M3-7. Отключить на Авроре: печать (`craft-print`), апдейтер (`craft-update`), внешний редактор SVG,
      скриншот-интеграции — с пометкой в UI, где функция была.
- [x] M3-8. `preflight`: проверка `libEGL`/`libGLESv2`/`libwayland-client` до создания окна — сделано
      (`aurora_platform::preflight` в SDK `auroracraft`, `PHOTOCRAFT_SKIP_LIB_CHECK=1` для обхода, тесты на состав проверки).

**DoD:** полный сценарий «открыть фото из `~/Pictures` → отредактировать → сохранить → скопировать →
поделиться ссылкой» работает без единого портала и без GTK в зависимостях.

### M4. Адаптация под планшет (1,5–2,5 недели; пера нет)

- [ ] M4-1. Плотность при `theme_pixel_ratio = 1` на 1200×2000: тач-таргеты ≥ 44 px, панели не перекрывают
      канву; пресеты интерфейса «планшет / внешний монитор».
- [ ] M4-2. Внешняя клавиатура/мышь: меню-бар и шорткаты остаются, поправить конфликты (Ctrl/Alt-аккорды,
      колесо, средняя кнопка, курсоры).
- [ ] M4-3. Maliit: при появлении клавиатуры не резервировать место зря, перестраивать Layout.
      **Частично:** окно/приложение получает нижний inset клавиатуры через `safe_area_insets`;
      на устройстве 2026-12-29 получение inset (520 pt) проверено, визуальная перестройка и
      плавный переход ещё впереди.
- [ ] M4-4. ~~Pen-ввод~~ — снято: в системе только `himax-touchscreen`, `zwp_tablet` в композиторе нет.
      В UI: «давление пера недоступно на этом устройстве».
- [ ] M4-5. Внешний монитор/док: подтвердить поведение полноэкранного приложения и записать ограничение.
- [ ] M4-6. Экран «Добро пожаловать»/Home под 1200×2000, локаль `ru` по умолчанию.

**DoD:** приёмка по чек-листу UX на устройстве; ни одна операция не требует клавиатуры, если её нет.


### M5. Поставка (2–3 недели)

- [ ] M5-1. `.spec`: `Name`, версия, `Requires` (только то, что реально нужно), `__requires_exclude` для
      неразрешённых, но присутствующих в системе библиотек.
- [ ] M5-2. `.desktop`: `Type`, `X-Nemo-Application-Type`, `Icon`, `Exec`, `ExecDBus`, `Permissions`,
      `OrganizationName`, `ApplicationName`, `[X-Aurora-Application] Orientation=Landscape`.
- [ ] M5-3. Иконки 86/108/128/172; имя пакета = базовое имя иконки.
- [ ] M5-4. `manifest.json` с `minOSVersion` — только для ветки магазина (на 5.1 корневой манифест
      валидатор не принимает; проверить на целевой версии).
- [ ] M5-5. Подпись `regular` + `rpm-validator -p regular` + установка через APM на чистом устройстве.
      Учесть фактическую раскладку APM: `/opt/app/<id>/<version>/` (`aurora.pkg` с `[certificate] subgroup=regular`,
      `manifest/`, `symlink.list`) и симлинк `/usr/bin/<id>`; в rpmdb такого пакета нет — проверка установки
      идёт через APM, а не `rpm -q`.
- [ ] M5-6. `docs/aurora.md` (пользовательская установка и ограничения) + `ATTRIBUTION.md`, если добавлены
      ассеты; скриншоты в описание PR.
- [ ] M5-7. Smoke-набор: 10 сценариев (открыть, сохранить, undo/redo, кисть, текст, фильтр, экспорт,
      буфер, MCP, выход).

**DoD:** подписанный пакет ставится на устройство без режима разработчика-отладчика, проходит валидатор,
все 10 сценариев зелёные.

---

## 3. Матрица рисков

| # | Риск | Статус по факту | Влияние | Митигация / триггер |
|---|---|---|---|---|
| R1 | Нет `xdg_wm_base`: winit не создаёт окно | **подтверждён**: QtWayland 5.6.3, в композиторе `wl_shell` и `qt_surface_extension`, xdg-shell нет | блокер | ветка `wl_shell` в `storytold/winit` (M0-2); крайний случай — свой бэкенд `wayland-client`+EGL+`egui-wgpu` без eframe |
| R2 | Текст с экранной клавиатуры | **механизм проверен на устройстве**: D-Bus Maliit (`org.maliit.server`, `com.meego.inputmethod.inputcontext`); `zwp_text_input_v2/v3` в композиторе нет | среднее | M0-4: мост есть в форке winit; расширенный мост и keyboard inset проверить на устройстве; альтернатива — `libmaliit-glib` через dlopen |
| R3 | Производительность на Mali-G52 через hybris-EGL | не проверено | высокое | M0-3/M0-6: `Backends::GL`, CPU-путь, предупреждение в статус-баре |
| R4 | Адресное пространство и 3,5 ГБ RAM | **новый**: на armv7hl процесс видит ~3 ГБ, документ 24 Мп × слои близко к пределу; на aarch64 пространство 64-битное, но RAM та же | высокое | M0-6: лимит документа, тайлы, отказ с сообщением вместо OOM; 32-битные ограничения проверять на armv7hl, общий бюджет памяти — на обоих таргетах (`wasm32` уже держит `usize` = 32 бита) |
| R5 | `manifest.json`/`minOSVersion` ломает установку на 5.1 | по отчёту стороннего порта; на этом устройстве не проверялось | среднее | две сборки или отказ от манифеста; проверить APM на этом устройстве (M0-7) |
| R6 | glibc/libstdc++ на устройстве | **снят**: glibc 2.38, `libstdc++ 6.0.30` (GCC 12) | — | сборка в Ubuntu 22.04 + gcc-12; проверка `readelf -V`/`objdump -T` |
| R7 | Ориентация/масштаб | **уточнён**: `theme_pixel_ratio = 1`, EDID пустой | среднее | M0-5/M2-4: снять `wl_output.scale`, дать настройку 100–175 % |
| R8 | Шрифты | **снят частично**: в системе `libfontconfig`, `libfreetype`, ALS Hauss/DejaVu/Liberation; встроенные шрифты PhotoCraft не зависят от системы | низкое | `libfreetype` не линковать (нет в allowed-листе), только dlopen при необходимости |
| R9 | Rust вне официального стека | без изменений | низкое | документировать сборку, держать `build.sh` самодостаточным |
| R10 | Pen-ввод | **снят**: нет устройства ввода и `zwp_tablet` | — | в UI честно писать «давление пера недоступно» |
| R11 | Отладка на устройстве | **новый**: нет `gdb`/`strace`/пользовательского `journalctl`, нет `wayland-info`/`eglinfo` | среднее | свои логи в файл + `RUST_BACKTRACE`; диагностический экран в приложении |
| R12 | Проверка установки | **новый**: APM ставит в `/opt/app/`, rpmdb пакет не знает | низкое | проверять через APM и `symlink.list`, а не `rpm -q` |

---

## 4. Чек-лист команд (сборка и устройство)

```sh
# 0. Окружение
export PATH="$HOME/AuroraOS/bin:$PATH"
sfdk emulator start            # не --headless: на части хостов ломается EGL
sfdk emulator status

# 1. Что смотреть на устройстве (wayland-info и eglinfo там отсутствуют)
#    протоколы композитора читаются по библиотекам:
grep -a -oE "wl_shell|xdg_wm_base|qt_surface_extension|wl_text_input_manager|zwp_tablet[a-z_]*" \
  /usr/lib/libQt5Compositor.so.5.6.3 | sort -u
grep -a -oE "OpenGL ES [0-9.]+" /vendor/lib/egl/libGLES_mali.so | sort -u
dconf read /desktop/sailfish/silica/theme_pixel_ratio

# 2. Кросс-сборка ARM (armv7hl — проверенный планшет, aarch64 — 64-битные устройства)
cd packaging/aurora
./build-gui.sh armv7hl         # GUI: cross под armv7-unknown-linux-gnueabihf
./build-gui.sh aarch64         # GUI: cross под aarch64-unknown-linux-gnu (Aurora 5.2.1 проверена, §11.8)

# 3. Пакет GUI и подпись (полный процесс — в packaging/aurora/README.md)
AURORA_SIGN=1 AURORA_VALIDATE=1 \
  AURORA_KEY="$HOME/AuroraProject/sign/key.pem" \
  AURORA_CERT="$HOME/AuroraProject/sign/lifteo-csr-cert.pem" \
  ./build-gui.sh armv7hl
rpm-validator -p regular build/ru.lifeteo.photocraft-*.rpm

# 4. Установка (Aurora 5.1+) и запуск
gdbus call --system --dest ru.omp.APM --object-path /ru/omp/APM \
  --method ru.omp.APM.Install /home/defaultuser/Downloads/photocraft.rpm "{}"

# 5. Диагностика: gdb/strace/journal пользователю недоступны, смотреть свои логи
ssh defaultuser@<планшет> 'tail -f ~/.local/share/photocraft/log.txt'
```

Заметки, проверенные на устройстве и практике портов:

- sysroot для линковки берётся из **Platform SDK build-target** (`crt1.o`, `libc_nonshared.a`), runtime-target
  из Aurora SDK для линковки не годится;
- `--export-dynamic` нужен, если лончер ищет `main` в динамических символах;
- `rpmbuild` брать из Platform SDK, а не хостовый;
- и x86_64-сборка для эмулятора, и armv7hl/aarch64 для устройств должны собираться GCC 12: на устройстве
  `libstdc++.so.6.0.30` (= GCC 12), а более новый хостовый тулчейн даёт `GLIBCXX_3.4.31` и приложение
  не стартует; glibc на устройстве 2.38 — Ubuntu 22.04 (2.35) подходит с запасом;
- NEON включать можно: `asimd` есть на всех ядрах T618; CPU-специфичный `target-cpu` не задавать.

---

## 5. Что считается «не поддержано» на Авроре (пишем в UI и в docs)

- печать и PDF-портал, системные диалоги, drag & drop из файлового менеджера (нет протокола), скриншот-API,
  автообновление, внешний редактор SVG, Discord-интеграции и прочие десктопные сервисы;
- **давление/наклон пера** — пера на целевом устройстве нет (`himax-touchscreen`, `zwp_tablet` отсутствует);
- второй физический монитор — по результату M4-5;
- Vulkan-рендер — на этой ОС (5.1.6) ICD нет, только GLES 3.2 через hybris.

---

## 6. Учёт правил репозитория (AGENTS.md)

- [ ] Правила 5–6: issue + claim до кода, поиск существующих issue/PR.
- [ ] Правило 8–10: один PR — одна задача; платформенные правки в craft-libs одним `rev`; никаких сторонних
      git-зависимостей.
- [ ] Правило 13: без `allow` для линтов, без `unsafe` вне `crates/tablet/{macos,windows}.rs`; на 32-битном ARM
      не добавлять `unsafe` ради скорости без RFC.
- [ ] Правило 14: всё, что делает панель, доступно как команда движка и через MCP.
- [ ] Правило 16: строки через i18n, английский как ключ; `ru` приходит из craft-i18n.
- [ ] Правило 17: `.github/workflows/` не трогаем; CI для Авроры — отдельный PR.
- [ ] Правила 21: доступность (фокус, роли, контраст) проверяется и на порте.
- [ ] Правило 23: код порта пишем сами, GPL-исходники не читаем.
- [ ] Правило 33: в описании PR — что прогнано, что нет.

---

## 7. Чеки на каждый PR

```sh
cargo test -p <crate>
cargo clippy -p <crate> --all-targets -- -D warnings
cargo xtask layers
cargo xtask panel-commands     # если менялся ui-egui
cargo xtask wasm               # если трогали L0–L6
cargo xtask parity             # новые команды
cargo test -p photocraft-engine --test panic_hunt -- --ignored
```

Для крейта `apps/photocraft-aurora` дополнительно: `cargo check --target armv7-unknown-linux-gnueabihf` и
`cargo check --target aarch64-unknown-linux-gnu` в контейнере сборки.

---

## 8. Журнал спайка

### Протоколы и окружение устройства (снято 2025-12-01, MVK-T2101, Aurora 5.1.6.110)

| Что | Планшет | Как проверено |
|---|---|---|
| `wl_shell` | **есть** | QtWayland 5.6.3: строки `wl_shell` в `libQt5Compositor`; рабочий Rust-порт на устройстве содержит `wl_shell` |
| `xdg_wm_base` | **нет** | в `libQt5Compositor`/`lipstick` строки отсутствуют (Qt 5.6 xdg-shell не умеет) |
| `qt_surface_extension` | есть | строки в `libQt5Compositor` |
| `wl_data_device_manager` | есть | строки в `libQt5Compositor` (буфер обмена возможен) |
| `zwlr_data_control_manager_v1` | не подтверждён | исходить из «нет» |
| `zwp_text_input_manager_v2/v3` | **нет** | в композиторе только `wl_text_input_manager`; рабочий путь — D-Bus Maliit |
| Maliit | есть | `maliit-server`, `QT_IM_MODULE=Maliit`, `libmaliit-glib`, плагин платформенного ввода |
| `zwp_tablet_manager_v2` | нет | нет ни в композиторе, ни в устройствах ввода |
| `wl_output` | 1200×2000, `theme_pixel_ratio = 1`, EDID пустой | dconf, sysfs |
| GPU | Mali-G52, GLES 3.2 через libhybris, Vulkan нет | `libGLES_mali.so`, отсутствие ICD |
| glibc / libstdc++ | 2.38 / 6.0.30 (GCC 12) | `ldd --version`, файл библиотеки |
| Память / ядра | 3546 МБ (2,3 ГБ доступно), swap 2,2 ГБ, 8 ядер, NEON | `free`, `/proc/cpuinfo` |

### Цифры (заполнить в M0)

| Метрика | Значение | Где мерили |
|---|---|---|
| Первый кадр, мс | окно открывается; в логе первый кадр CPU-пути 114,8 мс | MVK-T2101, `PHOTOCRAFT_LOG=info` |
| Полный refresh 12 Мп / 24 Мп, мс | ещё не измерялся: `doc.render` в автоматизации ограничен 2048 px (M0-3) | — |
| Фильтр (Gaussian/Sharpen) 24 Мп, мс | 4,6 с на весь сценарий: open 24 Мп + 2 duplicate + Gaussian radius 4 | MVK-T2101, `serve --no-gpu` |
| RSS с открытым документом 12 Мп / 3 слоя | 12 Мп: 302 МБ (CPU), 348 МБ (GPU); 24 Мп + 3 слоя: 1,95 ГБ | MVK-T2101 |
| Пик RSS, момент отказа аллокации | 1,96 ГБ на 24 Мп + 3 слоя + PNG/PSD; отказа не было | MVK-T2101 |
| Размер бинарника / RPM | CLI 73 МБ без GPU, 79 МБ с GPU; RPM 24 МБ | `cross` / `rpmbuild` |
| Адаптер wgpu (`Adapters: …`) | **Mali-G52 (Gl, hardware)** через hybris-EGL; Vulkan нет | MVK-T2101, `serve --gpu` |
| Ввод текста | **D-Bus Maliit** (`com.meego.inputmethod.inputcontext`), подтверждён на устройстве; мост в форке `winit` подключён, на устройстве проверены базовая версия и показ/скрытие + `ime_keyboard_inset` 0↔520 pt расширенного моста (2026-12-29) | строки в установленном бинарнике, `docs/aurora-winit-port.md` §11 |

### Вердикт по M2

- [x] Только `wl_shell` → M2 = 4–6 недель, PR в `storytold/winit`. **Выбрано по факту устройства.**
- [ ] xdg-shell есть → не наш случай (5.1.6 / Qt 5.6.3).
- [ ] Ни shell, ни xdg → свой бэкенд egui без eframe (+1–1,5 месяца), если форк winit не сойдётся.

---

## 9. Сводка по срокам

| Этап | Длительность | Кумулятивно |
|---|---|---|
| M0 спайк (wl_shell + GLES + Maliit + RPM) | 1–1,5 недели | 1–1,5 нед |
| M1 headless CLI (armv7hl + aarch64) | 1 неделя (+ проверка aarch64) | 2–2,5 нед |
| M2 окно и ввод | 4–6 недель | 6–8,5 нед |
| M3 системные сервисы | 3–5 недель | 9–13,5 нед |
| M4 адаптация планшета (без пера) | 1,5–2,5 недели | 10,5–16 нед |
| M5 поставка | 2–3 недели | 12,5–19 нед |

Итого: **~3–4,5 месяца** до продукта на планшете; демо на устройстве — конец M2 (6–8 недель).
Оценка выросла против первой версии не из-за пера (его сняли), а из-за подтверждённой ветки `wl_shell`
и 32-битного адресного пространства.

## 10. Открытые вопросы

1. ~~Pen-ввод~~ — **закрыт**: на устройстве пера нет.
2. ~~`armv7hl` в первой поставке~~ — **закрыт**: `armv7hl` — архитектура проверенного планшета; `aarch64` —
   второй обязательный таргет (см. п.6).
3. ~~Целевая версия ОС~~ — **закрыт** частично: минимум 5.1.6. Если появится парк на 5.2, ветку
   `wl_shell` всё равно нужно сохранить (работать должно на обеих).
4. Публикация: магазин Авроры, RuStore или только корпоративная поставка (влияет на `manifest.json`).
5. Кто владелец сборки в CI: self-hosted раннер с Platform SDK или ручная сборка релизов.
6. ~~Нужен ли `aarch64` вообще~~ — **закрыт: нужен**. Второй обязательный таргет — `aarch64-unknown-linux-gnu`;
   `build.sh`, `Cross.toml` и `Dockerfile.aarch64` его поддерживают. Сборка и проверка на aarch64-устройстве
   ещё предстоят (M1-1a/M1-2a).

## 11. Статус M1 на 2026-12-01

M1 собран и проверен на целевом устройстве (MVK-T2101, Aurora 5.1.6.110, armv7hl):

- `photocraft-cli` собран `cross` под `armv7-unknown-linux-gnueabihf`; ELF требует `GLIBC_*` ≤ 2.18
  и линкуется только с glibc/libgcc.
- RPM собран rpm 4.16 из Aurora x86_64 target, подписан ключом `regular` (ГОСТ) и прошёл
  `rpm-validator -p regular` без ошибок.
- Пакет установлен через APM: `/opt/app/ru.lifeteo.photocraft-cli/0.23.1-1`, запуск
  `/usr/bin/ru.lifeteo.photocraft-cli`. Файлы в `$HOME`/`/tmp` на устройстве `noexec`, запуск
  возможен только из `/opt/app` или `/usr/bin`.
- На устройстве работают: convert PNG → JPEG/TIFF/PSD/PNG/WebP (0,15–0,35 с на 800×600),
  headless `serve` (open → inspect → save) и `mcp --headless` (`initialize`, `tools/list`).
- `serve --gpu` на 8-битном документе поднимает **Mali-G52 (Gl, hardware)** через hybris-EGL и
  отдаёт кадр, совпадающий с CPU; для 16-битных документов честно сообщает, что нужен CPU.
- 24 Мп с тремя слоями и Gaussian Blur: 4,6 с и пик RSS 1,95 ГБ; сохранение PNG+PSD — 14,4 с и
  1,96 ГБ. Это выше бюджета ~1,5 ГБ из §0.1, но 32-битный процесс ещё не падает; лимит документа
  и тайлы остаются обязательными для M4.
- Каркас `apps/photocraft-aurora` собран под `armv7hl` (257 МБ, `main` экспортирован), GUI-пакет
  `ru.lifeteo.photocraft` подписан, прошёл `rpm-validator` и установлен через APM.
  `photocraft --diagnostics` на устройстве отвечает: `Aurora OS: yes`, `arch: arm (32 bit)`,
  `library check: ok`.
- Порт `wl_shell`/Maliit в `storytold/winit` (M0-2/M0-4) сделан и проверен на устройстве по
  `WAYLAND_DEBUG`: окно создаётся ролью `wl_shell`, Qt-расширение подключено, `set_toplevel` и
  `commit` уходят в композитор (`docs/aurora-winit-port.md` §11).
- Окно 1200×2000 с интерфейсом PhotoCraft открывается и живёт на устройстве после патча
  `wgpu-hal` 30.0.1 для Android-EGL на Wayland (`docs/aurora-winit-port.md` §11.5): кадры идут,
  `wl_shell_surface.ping` получает `pong`. GPU-канвас и многослойный GPU-композитор работают на
  Mali после исправления чтения float-текстур через `textureLoad` (§11.6) и включены по умолчанию.
  Ветка winit и патчи wgpu-hal закреплены в форках `danilvoe/winit` (a250f92c) и `danilvoe/wgpu`
  (`be97dfd`; Wayland/EGL 1.4 для Aurora 5.2.1, `docs/aurora-winit-port.md` §11.8).

Упаковка и проверки описаны в `packaging/aurora/README.md`; разбор переноса `wl_shell`/Maliit —
в `docs/aurora-winit-port.md`. GPU-канвас и ввод текста через Maliit в открытом окне проверены на
устройстве (`docs/aurora-winit-port.md` §11.5–11.6). Остаются M0-5 (масштаб), M0-6 (производительность и
32-битный бюджет памяти), M0-7 (пакет и запуск с лончера), а также проверка таргета **aarch64**
(M1-1a/M1-2a): `build.sh aarch64`, `Cross.toml` и `packaging/aurora/Dockerfile.aarch64` добавлены;
GUI-пакет для `aarch64` собран; на Aurora 5.2.1/Mali-G610 (`§11.8`) исправление `be97dfd`
(пакет `0.23.1-7`) проверено на устройстве: окно открывается. Из M3 частично сделаны M3-1 (встроенный
egui-выбор файлов со стартом в `~/Pictures`) и M3-6 (настройки в data-каталоге). Расширенный
Maliit-мост и `ime_keyboard_inset` в winit проверены на хосте (231 тест winit, тесты `ui-egui`)
и на устройстве 2026-12-29 (пакет `0.23.1.2-1`: фокус в поле поиска → Maliit, inset 520 pt;
потеря фокуса → 0 pt; пакет оставлен установленным). Собран и подписан также GUI-пакет
`0.23.1.2-1` для `aarch64` (`main` экспортирован); на aarch64-устройстве он не проверялся.
Пакет `0.23.1-5` (armv7hl) проверен на MVK-T2101: в New Document при Extra Large кнопки
`Close` и `Create` видны целиком. На aarch64-устройстве с Aurora 5.2.1 и Mali-G610 запуск
`0.23.1-5` не открыл окно: EGL 1.4 с `EGL_EXT_platform_wayland` не распознавался как
Android-производный, и wgpu-hal отклонял единственный GL-адаптер (`gl not compatible with
provided surface`). Это исправлено в `wgpu-hal` `f4d9d45` и `be97dfd`
(`docs/aurora-winit-port.md` §11.8). Пакеты `0.23.1-7` для `aarch64` и `armv7hl` собраны,
подписаны ключом lifteo.ru и прошли `rpm-validator -p regular`; `armv7hl` установлен и запущен на
MVK-T2101 (Aurora 5.1.6.110). Пакет `0.23.1-7` для `aarch64` проверен на «Квадре»
(Aurora 5.2.1, Mali-G610): окно открывается, segfault `0.23.1-6` устранён.
Пакет `0.23.1-8` (armv7hl, сборка через SDK packaging pipeline) 2026-12-30 подписан, прошёл
`rpmsign-external verify`/`rpm-validator -p regular` (0 ошибок, 1 warning `[rpath]`), установлен
через APM на MVK-T2101 и запущен с иконки; процесс стабилен (RSS ~271–278 МБ), `--diagnostics`
подтвердил `arch: arm (32 bit)`, `/srv/shared` и `library check: ok`. Визуальный снимок экрана и
`journalctl` на этом прогоне не снимались (`audb-agent`/root SSH не настроены).
На TrustPhone T1 (Aurora 5.2.2.170, aarch64) `0.23.1-8` падал на старте окна с
`create_window_surface: BadAttribute` (EGL отклонял `EGL_RENDER_BUFFER=EGL_BACK_BUFFER`). В
`wgpu-hal` `bd3d36b` добавлен fallback без этого атрибута (см. `docs/aurora-winit-port.md` §11.9);
`0.23.1-10` armv7hl (подпись `lifteo.ru`, `rpm-validator -p regular` exit 0) установлен через APM на MVK-T2101: `--version` → `PhotoCraft 0.23.1-10 (Aurora)`, `--diagnostics` → `arch: arm (32 bit)`, `library check: ok`, процесс запущен и жив (PID 15503, RSS 274 МБ); снимок экрана не снят (`audb-agent`/root SSH на MVK не настроены). `0.23.1-10` aarch64 (тестовая подпись `Noname developer`, `rpm-validator -p regular` exit 0) установлен через APM на TrustPhone T1 и запущен: `--version` → `PhotoCraft 0.23.1-10 (Aurora)`, `--diagnostics` → `arch: aarch64 (64 bit)`, `library check: ok`; снимок экрана подтвердил главный экран PhotoCraft. `0.23.1-9` aarch64 подписан тестовым `Noname developer` (на T1 допустим), установлен через APM
после удаления `0.23.1-8`, запущен и переживает повторный запуск: процесс жив (RSS 269–308 МБ,
21 поток), `--diagnostics` подтвердил `arch: aarch64 (64 bit)`, `/srv/shared`, `library check: ok`.
После установки `audb-agent` 0.4.2 снимок экрана подтвердил главный экран PhotoCraft (720×1600, rotation 0), а `tap` закрыл диалог обновления; `journalctl` по-прежнему недоступен без root SSH.
Передача курсора/цели, preedit/keyEvent и жест скрытия на устройстве отдельно не проверялись.
Upstream-PR форков откладываются до полной проверки форка на устройстве.
