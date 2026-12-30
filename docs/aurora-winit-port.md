# Порт поддержки ОС Аврора в `storytold/winit`: технический отчёт

Статус: технический разбор, а не обязательство. Документ фиксирует, что именно реализовано в форке
`lmaxyz/winit@aurora`, чего это стоит при переносе в `storytold/winit` 0.30.13, какие API разошлись и в
каком порядке вести работу M0-2/M0-4. Всё, что не проверено руками, помечено как неизвестное (§9).

Целевая платформа и протоколы — из `docs/aurora-port.md` §0.1: Aurora 5.1.6.110, Lipstick
0.46.14 / QtWayland 5.6.3, в композиторе есть `wl_shell`, `qt_surface_extension`, `wl_data_device_manager`,
`wl_text_input_manager`; нет `xdg_wm_base`, `zwp_text_input_v2/v3`, `zwp_tablet`. Целевые архитектуры —
проверенные `armv7hl` (Aurora 5.1.6.110, MVK-T2101) и `aarch64` (Aurora 5.2.1, Mali-G610; после исправления §11.8).

---

## 0. Резюме

1. Ветка `lmaxyz/winit@aurora` (`897ac8db`) действительно реализует два блокера Авроры: окно через
   `wl_shell` + `qt_surface_extension` и ввод через D-Bus Maliit. Третьего (content orientation) она
   касается частично, статус-бар — через generic properties Qt.
2. **База ветки — не 0.30.12, а v0.30.5.** Номер `0.30.12` в `Cargo.toml` — косметический бамп
   (`85ad0e37`, до него `0.30.9` в `d2c5fc25`), а не результат ребейза. Это главная поправка к исходной
   постановке (доказательства — §1.1).
3. Поэтому переносить надо не «0.30.12 → 0.30.13», а **0.30.5 → storytold 0.30.13**: 8 upstream-коммитов
   по Wayland-бэкенду, из них 2 меняют код в тех же местах (`ActivationToken`, resize increments) и ещё
   один — сигнатуры указателя (fractional cursor viewport).
4. Ветка **деструктивна**: она не выбирает shell, а заменяет xdg-shell на `wl_shell` глобально и
   заглушает половину `Window` API. Для порта нужен аддитивный вариант (feature-флаг или runtime-выбор),
   иначе ломается хостовая сборка PhotoCraft и CI форка.
5. **Пин на lmaxyz-форк как есть невозможен**: `egui-winit` из `storytold/egui@07c2053` (craft/0.37)
   вызывает API, которых в lmaxyz нет (`reset_ime_with_request`, `WindowExtWayland::take_ime_delete_surrounding`),
   а сам winit должен нести 36 патчей storytold (`PATCHES.md`). Порт — только поверх `storytold/winit`.
6. Объём: 5 новых файлов (451 строка) + ~300–350 строк адаптации интеграционных мест + ~120 строк
   выбора shell. Итого ≈800–1000 строк в 10–12 файлах. Лицензия позволяет (§4).

### 0.1. Три главных вывода

| # | Вывод | Почему важно |
|---|---|---|
| 1 | Ветка ответвлена от v0.30.5 и не содержит 0.30.6–0.30.13 | Нельзя «смёржить»: придётся переносить патч на дерево storytold вручную; 4 файла конфликтуют |
| 2 | Патч заменяет xdg, а не дополняет его; + Maliit создаётся безусловно с `unwrap()` | Без feature-флага ломаются хост, CI (Windows/macOS собирают `dbus` через pkg-config) и любой Wayland без `wl_shell` |
| 3 | Все нужные протоколы уже есть в зависимостях storytold, новый внешний крейт один — `maliit` | `wayland-protocols-plasma` уже подключён (blur); `dbus`/`libdbus` — единственная новая системная зависимость, её надо статически вендорить или класть в sysroot |

---

## 1. Источники, метод, воспроизводимость

| Что | Значение |
|---|---|
| Целевой пин PhotoCraft | `winit = { git = "https://github.com/storytold/winit.git", rev = "f8b490f135ea439dd31aae100bb5591c63cb076f" }`, `Cargo.toml:379`; это `[patch.crates-io]` (`Cargo.toml:354`), приложение просит `=0.30.13` (`apps/photocraft/Cargo.toml:106`) |
| `storytold/winit` | ветка `craft/0.30.13`, `f8b490f` = merge PR #48; база — тег `v0.30.13` (`e9809ef5`); 36 патчей craft, `PATCHES.md` |
| Изучаемый форк | `lmaxyz/winit`, ветка `aurora`, `897ac8db579a7df425baaffd185267744b397293` (2025-10-22, «Aurora add statusbar support (#1)») |
| Локальные чекауты | `~/.cargo/git/checkouts/winit-0b02aa607dc0343f/f8b490f`, `~/.cargo/git/checkouts/winit-f25a00d2e164534a/897ac8d` |
| Клоны для анализа | `/tmp/private/lifeteo/opencode/{winit-lmaxyz,winit-storytold,upstream-03013,storytold-f8b490f,lmaxyz-aurora}` |

Диф считался как `git diff v0.30.5..origin/aurora` (истинная дельта ветки), а не относительно заявленной
версии; для проверки применимости — `git apply --check/--reject` на деревьях `v0.30.13` и `f8b490f`.

Сборка форка проверена на хосте:

```
cd /tmp/private/lifeteo/opencode/lmaxyz-aurora
CARGO_TARGET_DIR=… cargo check --no-default-features --features wayland,x11
# rustc 1.100.1, wayland-client 0.31.15, wayland-protocols 0.32.13,
# wayland-protocols-plasma 0.3.12, smithay-client-toolkit 0.19.2
# → Finished dev profile, 3 warnings (все — из старого кода 0.30.5, не из Aurora-файлов)
```

То есть Aurora-код **не привязан к старым wayland-rs**: он собирается ровно с теми версиями, что
зафиксированы в `Cargo.lock` PhotoCraft (`wayland-client 0.31.15`, `wayland-protocols 0.32.13`,
`wayland-protocols-plasma 0.3.12`).

Отдельное наблюдение: в локальном cargo-чекауте `winit-f25a00d2e164534a/897ac8d` есть **незакоммиченная**
правка `window/state.rs:776`: `LandscapeOrientation` → `PortraitOrientation`. То есть «эталон» в чекауте
отличается от коммита `897ac8db`; какая ориентация верна — открытый вопрос (§9.3).

### 1.1. Доказательство, что база — v0.30.5

- `git merge-base v0.30.12 origin/aurora` = `114512bb` и `git merge-base v0.30.13 origin/aurora` = `114512bb`;
  `114512bb` — это коммит тега **`v0.30.5`** («Winit version 0.30.5», 2024-08-08).
- Родитель первого Aurora-коммита `cbe0c3a9` («Aurora OS adaptation») — тоже `114512bb`.
- На ветке ровно один merge (`117254be`), и оба его родителя — коммиты самой ветки; upstream после
  `114512bb` не вливался.
- `git diff --stat v0.30.5..origin/aurora` → **13 файлов, +780/−578**; `git diff --stat v0.30.12..origin/aurora`
  → 91 файл, +1529/−2536 (это «откат» изменений upstream 0.30.6–0.30.12, а не работа Авроры).
- `version = "0.30.12"` появился в `85ad0e37` («bump version», 2025-08-24), до него стоял `0.30.9`
  (`d2c5fc25`), а в базе — `0.30.5`.

Следствие: заявленная «версия 0.30.12» не означает совместимости с 0.30.12; код содержит 0.30.5-семантику
и именно поэтому конфликтует с storytold.

---

## 2. Что добавлено: файлы, объём, назначение

Дельта `v0.30.5 → aurora` (пути от корня winit):

| Файл | Δ строк | Строк в HEAD | Назначение |
|---|---:|---:|---|
| `src/platform_impl/linux/wayland/maliit_ime/mod.rs` | +164 / −0 | 164 | D-Bus Maliit: `show/hide`, фоновый поток опроса, маппинг `commitString`/`keyEvent`/`updateInputMethodArea` в `KeyboardInput`/`Ime::Commit`/`Resized` |
| `.../wayland/shell/mod.rs` | +1 / −0 | 1 | Только `pub mod wl_shell;` — **никакого выбора shell** |
| `.../wayland/shell/wl_shell/mod.rs` | +93 / −0 | 93 | Привязка глобала `wl_shell`, создание `wl_shell_surface`, `Dispatch` (ping/configure) |
| `.../wayland/shell/wl_shell/window.rs` | +105 / −0 | 105 | Обёртка окна: `set_fullscreen/set_maximized/set_top_level/resize/_move/set_title/set_class`; свой трейт `WindowHandler` |
| `.../wayland/types/qt_surface_extension.rs` | +88 / −0 | 88 | Привязка `qt_surface_extension`, `qt_extended_surface`: `close`, `onscreen_visibility`, generic properties |
| `.../wayland/mod.rs` | +2 / −0 | 87 | `mod shell; mod maliit_ime;` (`:23-24`) |
| `.../wayland/output.rs` | +7 / −1 | 169 | `MonitorHandle::transform()` (`:110-113`) |
| `.../wayland/seat/pointer/mod.rs` | +7 / −33 | 459 | Отключение CSD-фрейма в обработчике указателя (в `wl_shell` фрейма нет) |
| `.../wayland/state.rs` | +96 / −30 | 501 | Поле `shell`, `surface_extension`, `proxy_wake_up` (мёртвое), фокус, transform, output-transform |
| `.../wayland/types/mod.rs` | 1 / 1 | 7 | `xdg_activation` → `qt_surface_extension` |
| `.../wayland/window/mod.rs` | +88 / −130 | 702 | Создание `WlShell`-окна, заглушки API, проводка Maliit |
| `.../wayland/window/state.rs` | +91 / −336 | 902 | Удаление CSD/frame/theme, добавление `extended_surface`/`transform`/`has_focus` |
| `Cargo.toml` | +37 / −47 | — | В основном перестановка строк; реально добавлена одна зависимость `maliit = "0.1.2"` |

Итого: **13 файлов, +780/−578**, из них **5 новых файлов на 451 строку** (164+1+93+105+88).
Исходников без `Cargo.toml`: 12 файлов, +743/−531.

Для сравнения, `storytold/winit@f8b490f` относительно `v0.30.13`: **71 файл, +20 854/−408**, в том числе
`wayland/clipboard.rs` (+9463), `seat/text_input/mod.rs` (+3156), `seat/dnd.rs` (+431),
`window/state.rs` (+436), `window/mod.rs` (+316), `state.rs` (+77). Это масштаб, в который надо вписаться.

---

## 3. Точки интеграции в Wayland-бэкенде

Все ссылки — на файлы ветки `aurora` (пути совпадают с storytold).

### 3.1. Выбор shell: его нет

- `state.rs:66` — `pub shell: WlShell` (не `Option`, не enum); `state.rs:176` —
  `shell: WlShell::bind(globals, queue_handle).map_err(WaylandError::Bind)?`.
- `shell/mod.rs` содержит только `pub mod wl_shell;`; `xdg_shell` из `WinitState` удалён
  (в storytold `state.rs:76` поле есть, `state.rs:244` — `XdgShell::bind(...)?`).
- `shell/wl_shell/mod.rs:24-33` — `globals.bind(qh, 1..=1, GlobalData)`; при отсутствии глобала —
  `BindError::NotPresent`, то есть на обычном десктопном Wayland создание состояния падает.

Следствие: форк работает **только** на композиторе с `wl_shell`. Для порта `shell/mod.rs` должен стать
точкой выбора: `enum Shell { Xdg(XdgShell), Wl(WlShell) }` или `(Option<XdgShell>, Option<WlShell>)`
с приоритетом xdg и фолбэком на wl_shell.

### 3.2. Состояние композитора (`WinitState`)

- `state.rs:66` — shell; `state.rs:119` — `proxy_wake_up: bool` (объявлено, инициализируется, **нигде не
  читается**); `state.rs:123` — `surface_extension: Option<SurfaceExtension>`; `state.rs:185` —
  `SurfaceExtension::new(globals, queue_handle).ok()` (опционально, без ошибки при отсутствии).
- Удалён `xdg_activation: Option<XdgActivationState>` (`state.rs`, hunk в §1); в storytold он нужен для
  `request_user_attention`/`request_activation_token`, и в порте его нельзя просто удалять — только
  отключать на wl_shell-пути.
- `state.rs:38-39` — импорт `WindowHandler` и `WlShell`; `state.rs:292` — `impl WindowHandler for WinitState`.

В storytold к этому добавляются поля `data_device_manager_state`, `clipboard`, `pending_primary_offer`
(W15/W15P) — они не конфликтуют по смыслу, но меняют структуру и конструктор.

### 3.3. Создание окна (`window/mod.rs`)

| Строки | Что делает |
|---|---|
| `:85-90` | Размер по умолчанию = размер первого монитора (`state.monitors…iter().next()`) |
| `:91` | `size = attributes.inner_size.unwrap_or(monitor_size)` |
| `:92` | `state.shell.create_window(surface.clone(), &queue_handle)` |
| `:110-120` | `set_app_id` (→ `wl_shell_surface.set_class`), `set_title` |
| `:140-152` | fullscreen → `set_fullscreen(output)`; maximized → `set_maximized()`; иначе `set_top_level()`; во всех трёх ветвях `window_state.resize(monitor_size…)` — **явный `inner_size` перетирается** |
| `:161` | `wl_shell_window.commit()` (первый commit до маппинга) |
| `:181-187` | `event_queue.roundtrip(&mut state)`; ожидание первого configure **удалено** (в storytold `window/mod.rs:209-214`) |
| `:190` | `MaliitInputMethod::new(...)` — безусловно, на каждое окно |
| `:570` | `surface()` переименован в `_surface()` |

Заглушки/изменения семантики в `window/mod.rs`: `request_inner_size` (`:281`, возвращает текущий размер),
`set_min_inner_size`/`set_max_inner_size` (no-op), `set_resizable` (no-op), `is_resizable` (`:359`, всегда
`false`), `set_decorations` (`:385`, no-op), `is_decorated` (`:390`, всегда `true`), `set_minimized`
(`:402`, только `warn!`), `set_maximized` (`:425-430`), `set_fullscreen` (`:468`, снятие = `set_top_level`),
`request_user_attention` (`:487`, `warn!`), `request_activation_token` (`:491`, `Err`), `set_theme` (`:639`,
no-op), `theme` (`:644`, `None`).

`WindowState::new` в storytold принимает `window: Window` (SctkWindow, `window/state.rs:292`); в порте
тип должен стать перечислением (xdg | wl_shell), иначе не собрать обе ветки.

### 3.4. Событийный цикл, фокус, configure

- `state.rs:248-270` — `transform_changed()`: находит/создаёт `WindowCompositorUpdate`, зовёт
  `window_state.set_transform(transform)`, ставит `transform_changed = true`.
- `state.rs:400-410` — `CompositorHandler::surface_transform` → `transform_changed`.
- `WindowCompositorUpdate` получает поле `transform_changed` (`:485`, `:493`), но `event_loop/mod.rs`
  читает только `scale_changed` (строка 331), `resized` (372, 378) и `close_window` (407) — **флаг мёртв,
  `Resized` при смене ориентации не отправляется**.
- `state.rs:293-296` — `request_close` → `WinitState::queue_close` → `WindowEvent::CloseRequested`.
- `state.rs:298-313` — `set_window_focused`: отправляет `Focused`, ставит `has_focus`, при потере фокуса
  выключает IME; при отсутствии окна — `.expect("got configure for dead window.")` (паника).
- `state.rs:315-355` — `WindowHandler::configure` содержит корректный resize (`resize((w,h))`, `resized = true`),
  но **не вызывается**: событие `wl_shell_surface::Configure` обрабатывается в
  `shell/wl_shell/mod.rs:67-69` одним `warn!("Configure event recieved.")`. То есть программный resize и
  resize от композитора в окно не попадают.
- `window/state.rs:375-381` — `has_focus()` теперь возвращает `has_focus` из Qt-видимости, а
  `add_seat_focus/remove_seat_focus` продолжают обновлять `seat_focus`; два представления фокуса расходятся.

### 3.5. `qt_surface_extension`

- `types/qt_surface_extension.rs:20-56` — `SurfaceExtension` с `bind` и `get_extended_surface(surface, qh)`,
  user-data `SurfaceData(WlSurface)`.
- События (`:58-86`): `Close` → `request_close`; `OnscreenVisibility { visible }` →
  `set_window_focused(visible != 3)`; `SetGenericProperty` → только лог; `_ => unreachable!()`,
  а также `unreachable!("no events defined for qt_surface_extension")` (`:55`).
- Протокол: `wayland-protocols-plasma::surface_extension` (XML `surface-extension.xml`, SPDX BSD-3-Clause,
  крейт MIT). В storytold `wayland-protocols-plasma` уже в зависимостях (`Cargo.toml:283-285`, `client`),
  новых крейтов не нужно.

### 3.6. `maliit_ime`

- `maliit_ime/mod.rs:10-19` — поля: `Arc<Mutex<maliit::input_method::InputMethod>>`, `WindowId`,
  `Arc<Mutex<WindowState>>`, `Arc<Mutex<EventSink>>`, `calloop::ping::Ping`, `AtomicBool`, `RwLock<LogicalSize<u32>>`.
- `:21-31` — `new()`: `InputMethod::new().unwrap()` (**паника**, если Maliit/D-Bus недоступны).
- `:33-42` — `show()`: `im.show()`, запуск потока, `WindowEvent::RedrawRequested`.
- `:44-61` — `hide()`: снять флаг, вернуть высоту клавиатуры в размер окна, `Resized`, `im.hide()`,
  `poll_new_events(30 ms)` для слива накопленного.
- `:63-122` — поток: `poll_new_events(30 ms)`; `Text` из одного символа → `KeyboardInput`, иначе
  `Ime::Preedit` + `Ime::Commit`; `Key { Enter, Backspace }` → `KeyboardInput`; `AreaChanged` →
  вычитание/возврат высоты и `Resized`; при снятом флаге — `Ime::Disabled` и выход; `awakener.ping()`.
- Проводка: `window/mod.rs:190`, `window/mod.rs:546-560` (`set_ime_allowed` → `show/hide`).
- `window/state.rs:716-733` — `set_ime_allowed` больше не шлёт text-input-v3 (код закомментирован),
  всегда `true`; `set_ime_cursor_area` (`:735-745`) и `set_ime_purpose` (`:748-756`) по-прежнему пишут
  только в `text_inputs`, которых на Авроре нет, — позиция каретки в Maliit **не передаётся**.

### 3.7. DPI / output / ориентация

- `output.rs:110-113` — `MonitorHandle::transform()` через `OutputData::transform()`.
- `state.rs:367-389` — `update_output`: берёт **первое** окно (`self.windows…iter().next().unwrap()` —
  паника, если окон нет), зовёт `set_transform`, затем `window.set_buffer_transform(...)` + `commit()`.
  При старте sctk сначала зовёт `new_output` (sctk `output.rs:522-532`), поэтому обычно окно уже есть,
  но hotplug/поворот до создания окна — паника.
- `window/state.rs:773-791` — `set_transform`: `set_content_orientation_mask(Orientation::LandscapeOrientation)`
  (жёстко), переключение `STATUSBAR_VISIBLE` по `Transform`, `set_buffer_transform`.
- Масштаб (`scale_factor`, `pixels_per_point`) не трогается: остаётся то, что даёт sctk; на устройстве
  `theme_pixel_ratio = 1`, `QT_WAYLAND_FORCE_DPI=96` (`docs/aurora-port.md` §0.1).

### 3.8. Статус-бар

Отдельного модуля нет. Коммит `897ac8db` добавляет в `window/state.rs`:
`:44-45` — байты QVariant (`Q_VARIANT_BOOL_TRUE = [0,0,0,1,0,1]`, `FALSE = [0,0,0,1,0,0]`);
`:166-167` — при создании окна `update_generic_property("STATUSBAR_VISIBLE", TRUE)` и
`("BACKGROUND_VISIBLE", TRUE)`; `:775-786` — `STATUSBAR_VISIBLE` переключается по `Transform`.
Это Qt-специфичные generic properties `qt_extended_surface`; семантика значений и необходимость
`BACKGROUND_VISIBLE` не документированы (§9.5).

---

## 4. Зависимости, фичи, `unsafe`, лицензии

### 4.1. Внешние зависимости

| Крейт | Версия | Лицензия | Что тянет | Где объявлен |
|---|---|---|---|---|
| `maliit` | 0.1.2 | **Apache-2.0** | `dbus 0.9`, `log 0.4`, `thiserror 2` | `Cargo.toml:77`, в общей секции `[dependencies]` |
| `dbus` | 0.9.12 | MIT | `libdbus-sys 0.2.7` | транзитивно |
| `libdbus-sys` | 0.2.7 | MIT / Apache-2.0 | `links = "dbus"`, `pkg-config` ≥ 1.6 **или** `vendored` (статический libdbus 1.14.4 + `cc`) | транзитивно |

- `wayland-protocols-plasma` (MIT) уже есть у storytold — новый протокол не добавляет крейтов.
- `wl_shell` — ядро `wayland-client`, отдельного крейта не нужно.
- Фич-флагов ветка **не добавляет**; `maliit` подключён безусловно. Это дефект порта: CI storytold
  собирает Windows/macOS, где `libdbus-sys` упадёт на `pkg_config::probe` (build.rs паникует).
  В порте зависимость должна быть `optional` под фичей и/или в
  `[target.'cfg(all(unix, …))'.dependencies]`.
- Кросс-сборка ARM (armv7hl и aarch64): либо `libdbus-1-dev` для target в sysroot Platform SDK, либо
  `dbus = { version = "0.9", features = ["vendored"] }` (в `libdbus-sys/cross_compile.md` это
  рекомендованный путь). Второй вариант убирает и runtime-зависимость от `libdbus-1.so.3`
  на устройстве — важно, потому что наличие этой библиотеки на Авроре не проверено (§9.8).

### 4.2. `unsafe`

`grep -c unsafe` по патчу Авроры — **0**. Новые файлы (`maliit_ime`, `shell/wl_shell`,
`qt_surface_extension`) и правки `state.rs`/`window/*` не содержат `unsafe`. `unsafe` есть внутри
`dbus`/`libdbus-sys`/`maliit`, но это внешние крейты, и правило 13 (запрет `unsafe` вне
`crates/tablet/{macos,windows}.rs`) они не нарушают.

### 4.3. Лицензии и правило 23

`lmaxyz/winit` — **Apache-2.0** (тот же `LICENSE`, что у upstream и storytold). Перенос кода допустим:
это не clean-room случай правила 23 (не код другого продукта, а форк той же библиотеки), лицензия прямо
разрешает производные работы, а `storytold/winit` уже распространяется под Apache-2.0. Требования:

- сохранить авторство в истории коммитов (`Co-authored-by:` / ссылка на `897ac8db` и конкретные
  коммиты `cbe0c3a9`, `1d05dc6c`, …) и указать источник в описании PR;
- новых ассетов/шрифтов/фикстур нет, поэтому `ATTRIBUTION.md` не меняется (правило 24);
- `maliit` (Apache-2.0) и `wayland-protocols-plasma` (MIT) уже совместимы; `dbus`/`libdbus-sys` — MIT,
  в список разрешённых лицензий `standards/licences.md` попадают.

---

## 5. Что обязательно портировать, что адаптировать, что выбросить

### 5.1. По коммитам

| Группа | Коммиты | Вердикт |
|---|---|---|
| Ядро `wl_shell` + Qt | `cbe0c3a9` | **Портировать** (файлы `shell/*`, `types/qt_surface_extension.rs`, правки state/window) |
| Maliit | `1d05dc6c`, `eac5dd2e`, `f59b46d8`, `2498e602`, `662b5e0a` | **Портировать**, переписав `unwrap`, `set_language("ru")`, размерные эвристики |
| Фокус/закрытие | `d2c5fc25`, `8f1c4fa6`, `6511cf2a`, `11a47018` | **Портировать**, заменив магическое `visible != 3` на разобранные значения |
| Fullscreen/размер | `02580290`, `9839155e` | **Адаптировать**: `9839155e` — это заглушки API и «fullscreen по умолчанию»; в порте вернуть семантику xdg, на wl_shell — честные `NotSupported` |
| Ориентация/статус-бар | `106991e9`, `6d115894`, `897ac8db` (+ debug-серия `4993bb43`…`9802c52b`) | **Портировать** transform-часть; ориентация — открытый вопрос (§9.3) |
| Рефакторинги | `370117cc`, `3b1e3334`, `4d2fe78d`, `5d07c43e` | Портировать только полезное; `4d2fe78d`/`5d07c43e` — удаление CSD-кода, в порте заменяется ветвлением |
| «debug» (≈25 коммитов) | `b4c9aefa`, `f83edcec`, `51d04ac1`… | **Не переносить**; см. §5.2 |
| «bump version» | `85ad0e37` | **Не переносить** (ложь про 0.30.12) |

### 5.2. Остатки отладки и дефекты в текущем коде

| Место | Что | Почему мешает |
|---|---|---|
| `state.rs:251,269,382,418,428` | `println!` про transform/output/enter/leave | шум в логах на устройстве; правило 20 (без личных данных) соблюдено, но это не tracing |
| `shell/wl_shell/mod.rs:67-69` | `warn!("Configure event recieved.")` вместо обработки | resize не работает (§3.4) |
| `shell/wl_shell/mod.rs:70` | `_ => unreachable!()` (попап) | паника на `popup_done` |
| `qt_surface_extension.rs:55,82` | `unreachable!()` | паника при новом событии протокола |
| `window/mod.rs:281-305,352-390,487-494,639-645` | закомментированный код и заглушки | тихая потеря API; правило 15 требует явного «не поддержано» |
| `state.rs:119` | `proxy_wake_up` не читается | мёртвое поле |
| `state.rs:485` | `transform_changed` не читается event loop | мёртвый флаг |
| `window/state.rs:245-292` | `WindowState::configure` не вызывается | мёртвый код + вечный `last_configure = None` |
| `maliit_ime/mod.rs:26` | `InputMethod::new().unwrap()` | паника без Maliit; на хосте/эмуляторе без сервера |
| `maliit 0.1.2` `input_method.rs` | `set_language("ru")`, `println!`, `unwrap()` в `show/hide/poll` | жёсткая локаль, паники в чужом крейте |
| `window/mod.rs:570` | `surface()` → `_surface()` | ломает публичный API; в порте не нужно |
| `window/state.rs:44-45` | байты QVariant без объяснения | магия; нужен комментарий/тест |
| `window/state.rs:776` / локальный чекаут | Landscape vs Portrait | источник расхождения (§1) |

Upstream-рефакторингов в ветке **нет**: она не содержит 0.30.6–0.30.13, поэтому всё, что похоже на
«рефакторинг», — внутренняя переделка автора форка под wl_shell.

---

## 6. Дельта против `storytold/winit` 0.30.13: применимость и дрейф API

### 6.1. Применимость патча

`git apply --reject` для `v0.30.5..aurora` (только `src/`):

| Дерево | Применилось | Reject |
|---|---|---|
| upstream `v0.30.13` | 9 из 12 файлов | **136 строк** в 3 файлах: `seat/pointer/mod.rs`, `window/mod.rs`, `window/state.rs` |
| `storytold f8b490f` | 8 из 12 | **271 строка** в 4 файлах: те же + `state.rs` |

То есть ~86 % текста переносится автоматически; конфликтуют ровно смысловые места.

### 6.2. Причины конфликтов (именованные API)

| Изменение upstream 0.30.5 → 0.30.13 | Коммит | Что ломает в патче |
|---|---|---|
| `ActivationToken::_token` → `token` | `d7710f72` | hunk удаления xdg-activation в `window/mod.rs` |
| resize increments (`Window::resize_increments`, `WindowState::set_resize_increments`, `PhysicalPosition` в импортах) | `6bb43fd1` | импорт-хунк в `window/state.rs`, контекст `window/mod.rs` |
| fractional scale для курсора (`WinitPointerData::new(seat, viewport)`, `viewport()`, `apply_custom_cursor`) | `7672fd56` | импорт-хунк в `seat/pointer/mod.rs` |
| `apply_on_pointer` стал `FnMut` | `114599c2` | контекст `window/state.rs` (в Aurora `drag_window`/`drag_resize_window`) |
| `WindowExtWayland::xdg_toplevel` | `84751167` | новый метод, в порте остаётся только на xdg-ветке |
| pump_events / внешний цикл | `53bbe6c2`, `c6cfa048`, `f7ac8127` | не пересекается с патчем, но меняет `event_loop` |
| IME preedit clear | `abfe90bd` | не пересекается |

Дрейф именно 0.30.12 → 0.30.13 — это фактически **один** Wayland-коммит `6bb43fd1` (resize increments);
именно он и валит `window/mod.rs`/`window/state.rs`. Но поскольку реальная база — 0.30.5, к нему
добавляются `ActivationToken` и cursor viewport.

### 6.3. Дрейф storytold поверх 0.30.13

| Патч craft | Что меняет в тех же файлах | Следствие для порта |
|---|---|---|
| W24/W27 (IME: `reset_ime`, surrounding text, `Ime::DeleteSurrounding`, per-seat preedit) | `window/state.rs:1163-1216` `set_ime_allowed -> ImeStateUpdate`; `window/mod.rs:630-646` | хук Maliit нельзя вставлять как в форке; нужно ветвление внутри нового `set_ime_allowed` |
| W15/W15P (clipboard/data device) | `state.rs:64-67,165-239`; `window/mod.rs:189` `state.clipboard.add_window(...)`; `WinitState` поля | `WinitState` и `Window::new` уже переписаны; правки Авроры надо накладывать поверх |
| W2 (text input teardown) | `seat/mod.rs` | не конфликтует, но важно для «не сломать xdg-IME» |
| W30 (startup token) | `platform_impl/linux/startup_token.rs` | xdg-ветка должна сохранить поведение |
| EventSink | `event_loop/sink.rs:200` `push_window_event`, `:214` `push_window_event_at` | сигнатуры совместимы, но есть `_at`-вариант для порядка IME |

### 6.4. Оценка объёма порта

| Часть | Строк |
|---|---:|
| Новые файлы из форка (без изменений) | 451 |
| Адаптация `state.rs` + `window/mod.rs` + `window/state.rs` + `output.rs` + `pointer` | 250–350 |
| Выбор shell (enum/фолбэк) и feature-gate | 80–120 |
| Переписывание IME-хука под `ImeStateUpdate` | 40–60 |
| **Итого** | **≈800–1000 строк, 10–12 файлов** |

---

## 7. Варианты и рекомендация

| Вариант | Объём | Риски | Вердикт |
|---|---|---|---|
| **(a) Перенести Aurora-файлы на `storytold/winit` 0.30.13** (feature-флаг или runtime-выбор) | ≈800–1000 строк, 10–12 файлов | средний: 4 конфликтных файла, IME-хук, `dbus` в кросс-сборке | **Рекомендуется**; единственный вариант, сохраняющий 36 патчей craft и API для egui-winit |
| **(b) Временный пин на форк** | 0 (плюс ребейз) | высокий: нет API `reset_ime_with_request`/`take_ime_delete_surrounding`, есть только 0.30.5, ломается хост | Только как **временная ветка storytold** (не пин lmaxyz) на время M0 |
| **(c) Отдельный бэкенд/слой вне winit** | 3–6 тыс. строк, 4–6 недель | высокий: EGL/EGLSurface, wgpu-surface, ввод, событийный цикл | Резерв, если (a) не сойдётся (совпадает с R1 в `docs/aurora-port.md`) |

Почему (b) в чистом виде не работает:

- `egui-winit` craft/0.37 вызывает `window.reset_ime_with_request(...)` (`lib.rs:3546`) и
  `WindowExtWayland::take_ime_delete_surrounding` (`lib.rs:3990`) — этих методов в lmaxyz нет, сборка
  PhotoCraft упадёт.
- Форк заменяет xdg-shell, поэтому PhotoCraft перестанет открывать окно на Linux-хосте (разработка, CI,
  скриншот-тесты).
- Форк не содержит 36 патчей storytold (W1–W36), на которые завязаны egui-winit и craft-libs.

Поэтому (b) реализуется как **временная ветка `storytold/winit`** с тем же содержимым, что и (a): это
фактически (a) с быстрым мержем в M0 и последующей шлифовкой.

### 7.1. Рекомендуемая форма (a)

- Ветка от `craft/0.30.13` (`f8b490f`), один PR «Wayland: Aurora (wl_shell + Maliit)», фича
  `wayland-aurora` (или `wl-shell`), по умолчанию **выключена**; на ARM-таргетах Aurora (`armv7hl` и `aarch64`)
PhotoCraft включает её.
- Внутри фичи — аддитивный код: xdg-путь остаётся компилируемым и тестируемым, `wl_shell` выбирается
  либо `cfg`, либо (лучше для форка) в рантайме по наличию `xdg_wm_base`.
- Maliit — `optional` зависимость под фичей, `dbus` с `vendored` для кросс-сборки.
- Никаких заглушек «тихо ничего не делаю»: `request_inner_size`/`set_min_inner_size`/`set_decorations`
  на wl_shell возвращают `NotSupported`/логируют (правило 15), а не притворяются успехом.

---

## 8. План M0-2 / M0-4

### 8.1. M0-2: окно `wl_shell` (порядок файлов)

1. `git checkout -b aurora/m0-2 f8b490f` в `storytold/winit`.
2. `src/platform_impl/linux/wayland/shell/mod.rs` — новый: `pub mod wl_shell;` + `pub enum Shell`,
   `Shell::bind(globals, qh)` (xdg → wl_shell → ошибка), `Shell::create_window(...)`.
3. `.../shell/wl_shell/{mod.rs,window.rs}` — из форка, с правками:
   - `Configure` не `warn`, а `WinitState::configure(...)` (resize + `redraw_requested`);
   - `PopupDone` — лог, без `unreachable!`;
   - `set_fullscreen` — framerate и метод из констант, не магия 60000; `set_top_level` для снятия.
4. `.../wayland/mod.rs` — `mod shell;` (и `mod maliit_ime;` на M0-4).
5. `.../wayland/state.rs` — `xdg_shell: Option<XdgShell>`, `wl_shell: Option<WlShell>`, `shell: Shell`;
   bind с фолбэком; **не удалять** `xdg_activation`; добавить `surface_extension`.
6. `.../wayland/window/mod.rs` — поле `window: ShellWindow` (enum), создание по `state.shell`;
   CSD/`WindowDecorations` только для xdg; ожидание первого configure — только для xdg;
   `state.clipboard.add_window(...)` сохранить.
7. `.../wayland/window/state.rs` — `window: ShellWindow`; `frame`/`theme`/CSD только для xdg;
   `configure` для wl_shell; `resize` без `xdg_surface.set_window_geometry`; `is_decorated` по shell.
8. `.../wayland/types/mod.rs` — добавить `qt_surface_extension` (не убирая `xdg_activation`).
9. `.../wayland/types/qt_surface_extension.rs` — из форка; `Dispatch` на `WinitState` напрямую или через
   общий трейт, без `unreachable!`.
10. `.../wayland/output.rs` — `MonitorHandle::transform()`; `state.rs::update_output` — применять
    transform ко **всем** окнам и без `unwrap` на пустом списке.
11. `Cargo.toml` — новых зависимостей нет.

Проверки на хосте (обязательны до устройства):

```sh
cargo check --no-default-features --features wayland,x11
cargo check --no-default-features --features wayland,x11,wayland-csd-adwaita-notitle
cargo test -p winit           # если в ветке есть тесты
cargo clippy --all-targets -- -D warnings
WAYLAND_DEBUG=1 cargo run --example window   # xdg-путь не должен измениться
```

На эмуляторе/устройстве:

```sh
# наличие протокола (wayland-info на устройстве нет)
grep -a -oE "wl_shell|xdg_wm_base|qt_surface_extension" /usr/lib/libQt5Compositor.so.5.6.3 | sort -u
# запуск (имена сокета/рантайма уточнить на месте)
WAYLAND_DISPLAY=… XDG_RUNTIME_DIR=… WAYLAND_DEBUG=1 RUST_LOG=winit=trace ./aurora-smoke
```

Ожидаемо в `WAYLAND_DEBUG`: `wl_shell@…get_shell_surface`, `wl_shell_surface@…set_fullscreen`,
`qt_surface_extension@…get_extended_surface`, **нет** `xdg_wm_base`.

### 8.2. M0-4: Maliit

1. `.../wayland/maliit_ime/mod.rs` — из форка, с правками:
   - `InputMethod::new()` → `Result`, без `unwrap`; при ошибке — `Ime::Disabled` + `warn!`;
   - убрать `set_language("ru")` (локаль — из приложения/`ImePurpose`, §9.13);
   - `AreaChanged` — не менять `WindowState.size` напрямую, а отправлять `Resized`/`Ime` через sink;
   - `show()` не спавнить второй поток, если первый ещё жив (проверять join/флаг).
2. `Cargo.toml` — `maliit = { version = "0.1.2", optional = true }` под фичей `wayland-aurora`;
   для кросс-сборки — `dbus = { version = "0.9", features = ["vendored"] }` (или sysroot с `libdbus-1`).
3. `window/mod.rs` — `maliit_ime: Option<MaliitInputMethod>`; создавать только на wl_shell-пути и только
   если Maliit доступен; `set_ime_allowed` — xdg → text-input-v3 (как в storytold), wl_shell → Maliit.
4. `window/state.rs` — не ломать `set_ime_allowed -> ImeStateUpdate`: на wl_shell возвращать
   `ImeStateUpdate::default()`/эквивалент, события `Enabled/Disabled` слать через sink (с `_at` при
   необходимости).
5. `set_ime_cursor_area` — на wl_shell логировать «позиция каретки Maliit не передаётся» (или реализовать
   через `updateInputMethodArea`, если протокол Maliit это позволяет, §9.7).

### 8.3. Минимальный smoke-тест (DoD M0-2/M0-4)

Одно окно (`examples/aurora-smoke` в форке winit, eframe 0.37 + egui-winit + wgpu `Backends::GL`):

| # | Шаг | Ожидание | Что доказывает |
|---|---|---|---|
| 1 | Запуск с иконки/через invoker | полноэкранное окно, статус-бар по настройке | `wl_shell` + `qt_surface_extension` |
| 2 | Первый кадр (фон + текст) | кадр без чёрного экрана, `present` без ошибок | GLES через hybris-EGL, wgpu |
| 3 | Клик в `TextEdit` | `set_ime_allowed(true)`, появляется клавиатура Maliit | D-Bus `org.maliit.server` → `com.meego.inputmethod.uiserver1` |
| 4 | Ввод «тест» | `Ime::Commit("тест")` (или посимвольные `KeyboardInput`), текст в поле | `commitString` → winit `Ime::Commit` |
| 5 | «Готово»/потеря фокуса | `Ime::Disabled`, окно возвращает высоту | `hideInputMethod` + `updateInputMethodArea(y=0)` |
| 6 | Свернуть/вернуть (если доступно) | окно оживает, фокус приходит | `onscreen_visibility` → `Focused` |

Логи: `RUST_LOG=winit=trace,maliit=debug`; на устройстве `journalctl`/`strace` нет — писать в файл
(`docs/aurora-port.md` §0.1). Если Maliit не отвечает — smoke считается проваленным, но окно и кадр
фиксируются отдельно, чтобы не блокировать M0-3.

---

## 9. Открытые вопросы

1. **Resize во `wl_shell`.** Обработчик `Configure` в форке только логирует, а `WindowHandler::configure`
   не вызывается. Поддерживает ли Lipstick клиентский resize (`wl_shell_surface.resize`) и присылает ли
   `configure` с новым размером? Нужно проверить на устройстве с `WAYLAND_DEBUG=1`.
2. **Fullscreen/снятие.** Работает ли `set_fullscreen(Fill, 60000, output)`, и корректно ли возвращает
   окно `set_toplevel()`? Есть ли требования к framerate?
3. **Content orientation.** В форке жёстко `LandscapeOrientation`, в локальном чекауте — `Portrait`;
   не ясно, что верно для 1200×2000 и нужно ли менять `inner_size` при повороте. Также не проверено,
   применяет ли Lipstick `set_buffer_transform` к `wl_surface` вне fullscreen.
4. **`onscreen_visibility`.** Что означают значения (магия `!= 3`)? Это фокус, видимость или состояние
   `QWindow::Visibility`? Как это соотносится с `seat_focus`?
5. **Статус-бар.** Корректен ли QVariant-формат (`[0,0,0,1,0,1]`), достаточно ли `STATUSBAR_VISIBLE`,
   зачем `BACKGROUND_VISIBLE` и когда его сбрасывать?
6. **Maliit без Qt input context.** Крейт `maliit` открывает приватное соединение по адресу из
   `/org/maliit/server/address` и говорит на `com.meego.inputmethod.*` — то есть эмулирует Qt input
   context. Достаточно ли этого без Qt-окна/`QInputContext`? На устройстве путь подтверждён сторонним
   Rust-портом (`docs/aurora-port.md` §8), но не нашим кодом.
7. **Позиция каретки.** `set_ime_cursor_area` теперь передаётся в Maliit через
   `updateWidgetInformation(cursorRectangle)` (не для парольных полей), а `updateInputMethodArea`
   от Maliit преобразуется в `ime_keyboard_inset`; на устройстве это ещё не перепроверено. Выделение
   Maliit не получает.
8. **`libdbus-1` на устройстве.** Есть ли `libdbus-1.so.3` и допустима ли она валидатором пакетов?
   Если нет — только `vendored` (статическая сборка) или dlopen.
9. **Кросс-сборка `dbus`.** Хватает ли `libdbus-1-dev`/`pkg-config` для armv7hl и aarch64 в Platform SDK, или
   вендорить (GCC 12, 32-бит, `+neon`)?
10. **Эмулятор Aurora SDK.** Есть ли в x86_64-эмуляторе `wl_shell` и Maliit, или M0-2/M0-4 проверяются
    только на планшете?
11. **Несколько окон и hotplug.** `update_output` берёт первое окно и падает на пустом списке;
    `transform_changed` не доходит до приложения. Нужно ли поддерживать второе окно/внешний монитор?
12. **Совместимость с egui-winit.** Выдержит ли IME-машина craft/0.37 синтетические
    `Preedit`+`Commit` подряд и `Disabled` от Maliit, не сломав surrounding text?
13. **Локаль.** `maliit 0.1.2` жёстко ставит `ru`; как это соотносится с локалью приложения и
    английскими ключами i18n (правило 16)?
14. **Aurora 5.2.** Останется ли `wl_shell` в 5.2 (в `docs/aurora-port.md` §10 п.3 сказано, что ветку
    надо сохранить)? Нужен ли runtime-выбор shell на будущее.

---

## 10. Чек-лист проверок для PR в `storytold/winit`

PR в апстрим откладывается до полной проверки форка на устройстве (решение оператора, 2026-12-28);
сначала доводим форк, затем думаем об апстриме. Чек-лист остаётся для этого будущего PR.

```sh
cargo test -p winit
cargo clippy --all-targets -- -D warnings
cargo check --no-default-features --features wayland,x11
cargo check --no-default-features --features wayland,x11,wayland-csd-adwaita-notitle
# кросс (в контейнере packaging/aurora, тот же sysroot/GCC 12):
cargo check --target armv7-unknown-linux-gnueabihf --no-default-features --features wayland,x11,wayland-aurora
cargo check --target aarch64-unknown-linux-gnu --no-default-features --features wayland,x11,wayland-aurora
# на устройстве/эмуляторе:
WAYLAND_DEBUG=1 RUST_LOG=winit=trace ./aurora-smoke
```

В описании PR — что прогнано на хосте, что на устройстве, что не проверено (правило 33); ссылка на
`897ac8db` и список перенесённых коммитов; отметить, что фича выключена по умолчанию и хост-путь xdg
не изменился.

---

## Приложение A. Воспроизведение диффа

```sh
cd /tmp/private/lifeteo/opencode
git clone https://github.com/lmaxyz/winit.git winit-lmaxyz
git clone https://github.com/storytold/winit.git winit-storytold
cd winit-lmaxyz
git remote add upstream https://github.com/rust-windowing/winit.git
git fetch upstream --tags 'refs/tags/v0.30.*:refs/tags/v0.30.*'
git merge-base v0.30.12 origin/aurora    # 114512bb = v0.30.5
git diff --stat v0.30.5..origin/aurora    # 13 files, +780/−578
git diff v0.30.5..origin/aurora -- src > aurora-src.patch

cd ../winit-storytold
git worktree add ../storytold-f8b490f f8b490f
cd ../storytold-f8b490f
git apply --reject ../aurora-src.patch   # 271 строка reject в 4 файлах
```

---

### Итог

**Три главных вывода:**

1. Ветка `lmaxyz/winit@aurora` ответвлена от **v0.30.5**, а не от 0.30.12, как написано в её `Cargo.toml`:
   merge-base с `v0.30.12`/`v0.30.13` — `114512bb` (тег v0.30.5), upstream после этого не вливался.
   Переносить надо на storytold 0.30.13 вручную; 271 строка конфликтует в 4 файлах
   (`state.rs`, `window/mod.rs`, `window/state.rs`, `seat/pointer/mod.rs`).
2. Патч деструктивен: он не выбирает shell, а заменяет xdg-shell на `wl_shell` глобально и заглушает
   `request_inner_size`/`set_decorations`/`set_theme` и т. п. Порт обязан быть аддитивным
   (фича/рантайм-выбор), иначе ломаются хост PhotoCraft и CI форка; пин на lmaxyz невозможен ещё и
   потому, что `egui-winit` craft/0.37 требует `reset_ime_with_request` и
   `WindowExtWayland::take_ime_delete_surrounding` из storytold.
3. Реальный объём — 5 новых файлов на 451 строку, всего ≈800–1000 строк в 10–12 файлах; новых
   зависимостей одна — `maliit 0.1.2` (Apache-2.0) с транзитивным `dbus`/`libdbus-sys`, которую надо
   сделать опциональной и, для ARM-таргетов (armv7hl/aarch64), вендорить. Код Авроры `unsafe`-free; главные дефекты для
   исправления при переносе — `InputMethod::new().unwrap()`, жёсткий `set_language("ru")`, мёртвые
   `transform_changed`/`proxy_wake_up`, необрабатываемый `wl_shell_surface::Configure` и магическое
   `visible != 3`.

---

## 11. Что сделано по M0-2/M0-4

Ветка `aurora/m0-2` в локальном клоне `storytold/winit` (от `f8b490f`). Перенос аддитивный: xdg-путь
остаётся компилируемым и не меняет поведение на десктопе.

### 11.1. Код

| Файл | Что |
|---|---|
| `.../wayland/shell/mod.rs` | `Shell::bind` пробует `XdgShell`, при `NotPresent` — `WlShell`; `ShellWindow` (enum `Xdg`/`Wl`) с методами окна; невыразимые в `wl_shell` операции логируются, а не притворяются выполненными |
| `.../wayland/shell/wl_shell/mod.rs` | привязка `wl_shell`, `get_shell_surface`, `Ping` → `pong`, `Configure` → `WinitState::configure_wl_shell`, `ShellSurfaceData(WlSurface)` в user-data |
| `.../wayland/shell/wl_shell/window.rs` | обёртка `wl_shell_surface`: `set_toplevel`/`set_maximized`/`set_fullscreen(Default, 0, output)`/`resize`/`_move`/`set_title`/`set_class` |
| `.../wayland/types/qt_surface_extension.rs` | `qt_surface_extension`: `close` → `CloseRequested`, `onscreen_visibility` → `Focused` (hidden и minimized — не фокус), generic properties — в лог |
| `.../wayland/maliit_ime/mod.rs` | фича `wayland-maliit`: D-Bus-клиент Maliit (`dbus 0.9`, `vendored`) на ленивом рабочем потоке: `activateContext`/`updateWidgetInformation`/`showInputMethod`/`hideInputMethod`/`reset`, `commitString`/`updatePreedit`/Qt `keyEvent`/`updateInputMethodArea`/`imInitiatedHide`/`activationLostEvent`; reconnect и fallback на `$XDG_RUNTIME_DIR/maliit-server/dbus-socket`; без `unwrap`, без `set_language("ru")` |
| `.../wayland/maliit_ime/machine.rs` | чистая машина состояний моста: `Inactive`/`Active` с `PanelState`/`PreeditState`, `WidgetInfo` (`cursorRectangle`, `hiddenText`, hints), Qt key mapping, UTF-16→UTF-8 курсор, `keyboard_inset_from_area` (верхняя кромка `y>0` и height-only `y=0`), unit-тесты |
| `.../wayland/state.rs`, `window/mod.rs`, `window/state.rs`, `platform/wayland.rs` | `ShellWindow`; CSD/frame/decorations/min-max/geometry — только для xdg; для `wl_shell` нет ожидания первого configure, `set_toplevel` маппит окно, `configure` меняет размер; `set_ime_purpose`/`set_ime_cursor_area`/`reset_ime` идут и в Maliit; `WindowExtWayland::ime_keyboard_inset` отдаёт нижний inset клавиатуры в логических точках |

`Cargo.toml`: фича `wayland-maliit = ["wayland", "dep:dbus"]`, зависимость `dbus 0.9.12` с `vendored`
только в unix-блоке. Фича по умолчанию выключена; `Photocraft` включает её на ARM-таргетах Aurora
(`armv7hl` и `aarch64`).

Ветка зафиксирована в форке `danilvoe/winit`, `aurora/m0-2`, `a250f92c` (поверх первого коммита
`424eab06`):

```toml
winit = { git = "https://github.com/danilvoe/winit.git", rev = "a250f92cadd09c7d02813d26eeaea50693f13e5d" }
```

Мост Maliit и keyboard inset (2026-12-28): воркер не блокирует цикл событий, `updateWidgetInformation`
отправляет `cursorRectangle`/`hiddenText`/hints (для `ImePurpose::Password` курсор не публикуется),
`updatePreedit` и Qt `keyEvent` (семь аргументов) превращаются в `Ime::Preedit`/`KeyboardInput`;
`imInitiatedHide` оставляет панель скрытой до явного `reset`/смены purpose, `activationLostEvent`
и обрыв связи присылают `Ime::Disabled` и чистят keyboard area. `updateInputMethodArea` (оконный
`y>0` на 5.2.0 и height-only `(0,0,w,h)` на 5.2.2) даёт `WindowExtWayland::ime_keyboard_inset`;
`apps/photocraft-aurora` передаёт её в `Services::keyboard_inset`, а `PhotocraftApp::raw_input_hook`
— в `RawInput::safe_area_insets.bottom`.

Проверено на хосте (2026-12-28): `cargo test --no-default-features --features wayland,x11,wayland-maliit
--lib` — 231 passed; `cargo clippy --all-targets --no-default-features --features
wayland,x11,wayland-maliit -- -D warnings` — чисто; `cargo check` с фичей и без;
`cargo fmt --all -- --check`; тесты `ui-egui::window_frame_tests` (2 новых). Кросс-проверка под
armv7hl/aarch64 в этой сессии не перепроверялась, `aarch64-unknown-linux-gnu` ещё не собирался.
На устройстве (MVK-T2101, Aurora 5.1.6.110, 2026-12-29, пакет `0.23.1.2-1`): приложение
запускается, фокус в поле поиска показывает Maliit и даёт `Maliit keyboard inset: 520 pt`, потеря
фокуса возвращает `0 pt` (`WindowExtWayland::ime_keyboard_inset` → `Services::keyboard_inset`).
Передача курсора/цели (`updateWidgetInformation`), `updatePreedit`/`keyEvent` и скрытие жестом
`imInitiatedHide` на устройстве отдельно не проверялись.

### 11.2. Устройство: окно создаётся

Запуск на MVK-T2101 (Aurora 5.1.6.110) с `WAYLAND_DEBUG=client` показывает ровно ожидаемое:

```
wl_registry@2.global(11, "wl_shell", 1)          # xdg_wm_base отсутствует
wl_registry@2.bind(11, "wl_shell", 1, ...)
wl_registry@2.bind(6, "qt_surface_extension", 1, ...)
wl_shell@10.get_shell_surface(new id wl_shell_surface@17, wl_surface@16)
qt_surface_extension@11.get_extended_surface(new id qt_extended_surface@18, wl_surface@16)
wl_shell_surface@17.set_class("ai.storyteller.photocraft")
wl_shell_surface@17.set_title("PhotoCraft")
wl_shell_surface@17.set_toplevel()
wl_surface@16.commit()
```

То есть выбор shell, роль `wl_shell`, close/visibility через Qt и маппинг-запрос работают. Ошибок
протокола нет.

### 11.3. Блокер первого кадра: hybris EGL не даёт window-конфиг (решено в §11.5)

Первый кадр не выходит: wgpu GL не находит адаптер для поверхности
(`No suitable graphics adapter found ... gl not compatible with provided surface`). С
`PHOTOCRAFT_LOG=trace` видно причину:

- клиентские расширения EGL: `EGL_KHR_platform_android`, `EGL_EXT_client_extensions`,
  `EGL_ANDROID_GLES_layers` — **нет** `EGL_EXT_platform_wayland` и нет
  `EGL_MESA_platform_surfaceless`;
- дисплей — Android EGL 1.4 (`vendor "Android"`, version 1.4), расширения дисплея включают
  `EGL_HYBRIS_WL_acquire_native_buffer`, `EGL_WL_bind_wayland_display`;
- все конфиги: `NATIVE_RENDERABLE=0`, `SURFACE_TYPE` с `WINDOW_BIT` (0x1405).

`wgpu-hal` на Linux принимает window-конфиг только на tier 2 (`EGL_NATIVE_RENDERABLE=TRUE`) и
считает поверхность непрезентуемой; на Android он принимает tier 1, но сборка — Linux. В логе это
одна строка: `EGL says it can present to the window but not natively`, после чего
`egui_wgpu` отбрасывает единственный адаптер `Mali-G52`. Тот же Mali-G52 работает в headless-режиме
M1, потому что там pbuffer.

Запасной путь через eframe `glow`/glutin тоже проверен и упирается в то же:
`provided display handle is not supported` — glutin требует `EGL_EXT_platform_wayland`, которого
в libhybris нет. Оба клиента ожидают стандартный Wayland-EGL, а Aurora презентует через
`android_wlegl`/`qt_hardware_integration` (так делает QtWayland).

Следствие: `wl_shell`-порт winit готов, но без правки графического слоя окно PhotoCraft не
показывает пиксели. Это не дефект winit-порта: без буфера композитор не маппит поверхность. Решение
для hybris EGL — в §11.5.

### 11.4. Дальше

1. ~~Патч `wgpu-hal`~~ — сделан, см. §11.5.
2. Форк `danilvoe/wgpu`, ветка `aurora/egl-wayland` (`bd3d36b`, §11.8–11.9), закреплён в `Cargo.toml` через
   `[patch.crates-io]` и `rev`. Upstream-PR откладывается до полной проверки форка на устройстве.
3. GPU-канвас и GPU-композитор работают на Mali/hybris после исправления `wgpu-hal` (§11.6) и
   включены по умолчанию (`set_wgpu` + `start_compositor`); `PHOTOCRAFT_CPU_CANVAS=1` оставляет
   CPU-канвас для сравнения (M0-6). `watch_window_device` и `texel_guard` в Aurora-оболочке не
   устанавливаются: с ними CPU-канвас терял каждый штрих сразу после рисования.
4. Maliit (M0-4/M2-6/M4-3): базовая версия проверена на устройстве — тап в поле показывает
   клавиатуру, набранный текст доходит до egui (`Ime::Commit`/символы в поле). Расширенный мост
   (§11.1) и `ime_keyboard_inset` проверены на хосте, а на устройстве (2026-12-29, пакет
   `0.23.1.2-1`) проверены показ клавиатуры по фокусу и inset: 0 → 520 pt → 0 pt. Остаются
   проверка курсора/цели и `updatePreedit`/`keyEvent` на устройстве, повторный показ клавиатуры
   после жеста `imInitiatedHide` по тапу, поведение без экранной/с внешней клавиатурой и
   визуальная перестройка/анимация Layout (сейчас — нижний `safe_area_insets`).
5. Полноэкранный режим, content orientation/поворот, повторный тап иконки (подъём окна) и
   `qt_extended_surface` generic properties ещё не проверялись на устройстве.

### 11.5. Патч wgpu-hal: Android-EGL на Wayland (M0-3)

Патч `wgpu-hal` 30.0.1 — 118 строк в `src/gles/egl.rs`:

1. Если `RawDisplayHandle` — Wayland, а EGL — Android-производный (`EGL_KHR_platform_android`
   или platform-wayland без desktop-платформ, §11.8), открыть дисплей через
   `eglGetPlatformDisplay`/`eglGetPlatformDisplayEXT` с `EGL_PLATFORM_WAYLAND_KHR` и существующим
   `wl_display` (символ core есть в libhybris-обёртке, хотя версия EGL 1.4; на 5.2 используется
   `EXT`-имя) и запомнить `WindowKind::Wayland`, чтобы `configure` создал `wl_egl_window` и
   `eglCreateWindowSurface`.
2. Разрешить presentation tier 1: у конфигов hybris нет `EGL_NATIVE_RENDERABLE`, а на Linux
   wgpu-hal требовал tier 2.

Первая версия использовала `eglGetDisplay(DEFAULT_DISPLAY)` — этого мало: hybris открывает **своё**
Wayland-соединение, создаёт `wl_buffer` в нём и падает в libwayland на
`wl_proxy_set_queue: proxy->display == queue->display`, привязывая буфер к чужой поверхности.
`eglGetPlatformDisplay` с уже существующим `wl_display` это лечит: второго `get_registry` в
`WAYLAND_DEBUG` нет, `android_wlegl`-буферы принадлежат тому же соединению.

Проверено на устройстве: окно 1200×2000, интерфейс PhotoCraft виден и живёт; `wl_shell_surface.ping`
получает `pong`; кадры идут (`wl_surface.attach`/`commit`, frame callbacks, `wl_buffer.release`).
Документ 1200×800 открывается через `PHOTOCRAFT_OPEN` и рисуется (`gpu_canvas` инициализируется,
кадр `on the gpu path`, `refresh gpu-full 960000 px`; первый кадр 5,8 с, полный GPU-кадр ~280 мс).
Изначально GPU-канвас на Mali показывал документ чёрным; причина и исправление — в §11.6. Сейчас
GPU-канвас работает и включён по умолчанию, `PHOTOCRAFT_CPU_CANVAS=1` возвращает CPU-путь.

Maliit (базовая версия моста) проверен там же: тап в текстовое поле показывает экранную
клавиатуру, набранный текст доходит до egui (в поле появляются символы). Расширенный мост
(`updateWidgetInformation` с курсором, `updatePreedit`, Qt `keyEvent`, `imInitiatedHide`,
`ime_keyboard_inset`) проверен на хосте (2026-12-28). На устройстве 2026-12-29 (пакет
`0.23.1.2-1`) проверены показ/скрытие клавиатуры по фокусу и `ime_keyboard_inset` (0 ↔ 520 pt);
передача курсора/цели в `updateWidgetInformation`, `updatePreedit`/`keyEvent` и жест
`imInitiatedHide` на устройстве отдельно ещё не проверялись — см. §11.1 и §9.7.

Патч (и исправления из §11.6, §11.8 и §11.9) зафиксирован в форке `danilvoe/wgpu`, ветка
`aurora/egl-wayland` (`bd3d36b`, поверх `be97dfd`, `f4d9d45`, `8d54ee1` и `61cd4f9`):

```toml
wgpu-hal = { git = "https://github.com/danilvoe/wgpu.git", rev = "bd3d36bc9267dbc416ad4920823b75e8f3f55e57" }
```

В этой ветке `wgpu-hal/Cargo.toml` использует `naga`/`wgpu-types`/`naga-types`/`wgpu-naga-bridge`
из crates.io, а не пути workspace: PhotoCraft патчит только `wgpu-hal`, и он должен делить один
`wgpu-types` с `wgpu-core` 30.0.1 с crates.io. С path-зависимостями Cargo подтянул бы вторую копию
типов из гита и сборка разошлась бы по типам.

Upstream-PR для `aurora/egl-wayland` откладывается до полной проверки форка на устройстве и в
PhotoCraft; после мержа в апстрим форк убирается.

### 11.6. Чёрный GPU-канвас на Mali: причина и исправление (M0-3/M0-6)

Симптомы на планшете (Aurora 5.1.6.110, Mali-G52 через hybris EGL): при открытии 8-битного
PNG 1200×800 сначала работает CPU-фолбэк с картинкой, затем `render path: back on the GPU`, а
текстура канваса (уровень 0 и все мипы) читается как непрозрачно-чёрная `[0, 0, 0, 255]` (для
`Rgba16Float` — `(0, 0, 0, 1)`). Эмулятор Aurora 5.2 (Mesa llvmpipe) и headless
`photocraft-cli serve --gpu` на том же Mali выдавали результат, совпадающий с CPU, поэтому дело
было не в мипах и не в самом GPU-композиторе.

Проба центра чанка композитора (`pc_compose_chunk`) показала правильный цвет, то есть ошибка была
в чтении float-текстур через `textureLoad` без привязанного сэмплера (`pc_encode`, `pc_canvas_tile`
для display curves и проходы GPU-композитора, например слой-коррекция Curves). `wgpu-hal` GLES
создаёт текстуру с GL-фильтрами по умолчанию — `NEAREST_MIPMAP_LINEAR`/`LINEAR`; раньше он
сбрасывал их в `NEAREST` только для форматов, которые считал нефильтруемыми, а `Rgba32Float` и
`Rgba16Float` на Mali в этот список не попадали. У одноуровневой immutable float-текстуры фильтр
мипмаппинга делает текстуру неполной, и `textureLoad` на Mali возвращает `(0, 0, 0, 1)`. Из-за
этого чернел и `pc_encode` (канвас), и многослойный GPU-композитор.

Исправление в `wgpu-hal` (`src/gles/device.rs`): при создании любой текстуры сразу ставятся
`TEXTURE_MIN_FILTER = NEAREST` и `TEXTURE_MAG_FILTER = NEAREST`; реальные сэмплеры WebGPU
переопределяют состояние объекта текстуры, а `textureLoad` больше не зависит от дефолтного
мипмаппинг-фильтра. Коммит `8d54ee1` в `danilvoe/wgpu` (ветка `aurora/egl-wayland`), `rev` в
`Cargo.toml` обновлён. Гипотеза про feedback loop в `separate_mip_targets` не подтвердилась:
`PHOTOCRAFT_SEPARATE_MIPS=0` на планшете даёт правильные мипы, отдельный Mali-обход убран.

Проверено на планшете:

- простой PNG 1200×800 (`PHOTOCRAFT_OPEN=...`), `render path: back on the GPU`,
  `gpu-full 960000 px`, центр уровня 0 и всех мипов совпадает с CPU;
- PSD с adjustment-слоем Curves (многослойный проход GPU-композитора): выход GPU совпадает с CPU
  (`[160, 160, 160, 255]` на уровне 0 и мипах), в том числе при принудительном `Rgba16Float`;
- `PHOTOCRAFT_SEPARATE_MIPS=0`: мипы строятся правильно без scratch-текстур.

GPU-канвас в Aurora-оболочке теперь включён по умолчанию; `PHOTOCRAFT_CPU_CANVAS=1` возвращает
CPU-канвас для сравнения.

### 11.7. Проверка на устройстве 2026-12-29 (пакет 0.23.1.2-1)

На MVK-T2101 (Aurora 5.1.6.110, armv7hl) установлен GUI-пакет
`ru.lifeteo.photocraft-0.23.1.2-1.armv7hl.rpm` через APM, пакет оставлен установленным.
Первый запуск через RuntimeManager показал системный SailJail-запрос разрешений; после
«Accept» приложение открылось и открыло `12mp.jpg`. `photocraft --version` — `0.23.1.2 (Aurora)`,
`--diagnostics` — `Aurora OS: yes`, `arch: arm (32 bit)`, `library check: ok`.

Проверка Maliit: фокус в поле поиска (кнопка Search в правом конце options bar) поднимает
экранную клавиатуру, приложение получает `WindowExtWayland::ime_keyboard_inset = 520 pt`
(лог `Maliit keyboard inset: 520 pt`); потеря фокуса возвращает `0 pt`. Передача
`cursorRectangle`/цели, `updatePreedit`/Qt `keyEvent`, `imInitiatedHide`, внешняя клавиатура и
визуальная перестройка Layout на устройстве отдельно не проверялись.

Пакет для `aarch64` (`ru.lifeteo.photocraft-0.23.1.2-1.aarch64.rpm`) собран и подписан
2026-12-29; `main` в нём экспортирован (`build.rs` теперь включает `aarch64`), на
aarch64-устройстве он ещё не запускался.

### 11.8. Aurora 5.2.1, Mali-G610: EGL 1.4 с platform-wayland (aarch64)

Лог запуска GUI-сборки `0.23.1-5` на aarch64-устройстве с Aurora 5.2.1 и Mali-G610 (ARM, EGL 1.4,
Vulkan нет) показывает ту же итоговую ошибку, что и в §11.3, но по другой причине:

- клиентские расширения EGL: `EGL_EXT_platform_base`, `EGL_KHR_platform_wayland`,
  `EGL_EXT_platform_wayland`; `EGL_KHR_platform_android` и `EGL_MESA_platform_surfaceless` **нет**;
- у дисплея `EGL_WL_bind_wayland_display`, у конфигов окна `EGL_NATIVE_RENDERABLE=0`: tier 2
  («native-render») не находит конфиг, tier 1 («presentation») находит;
- прежняя эвристика `android_egl_on_wayland` требовала `EGL_KHR_platform_android` и отсутствия
  `EGL_EXT_platform_wayland`, поэтому была ложной: tier 1 не принимался
  (`supports_native_window=false`), GL-адаптер отбрасывался
  (`gl not compatible with provided surface`);
- кроме того, при EGL 1.4 без `EGL1_5`-upcast платформенный Wayland-дисплей не открывался:
  wgpu-hal падал в `eglGetDisplay(DEFAULT_DISPLAY)` с `WindowKind::Unknown`.

Исправление в `danilvoe/wgpu`, ветка `aurora/egl-wayland` (`f4d9d45`, затем `be97dfd`):

1. `embedded_egl_on_wayland` распознаёт Android-производный EGL на Wayland и по
   `EGL_KHR_platform_android`, и по platform-wayland без desktop-платформ
   (`EGL_MESA_platform_surfaceless`, `EGL_EXT_platform_x11`, `EGL_EXT_platform_xcb`); для него
   tier 1 считается презентуемым.
2. Для такого стека дисплей открывается через `eglGetPlatformDisplay` или
   `eglGetPlatformDisplayEXT` с `EGL_PLATFORM_WAYLAND_KHR` и существующим `wl_display`; это
   работает и на EGL 1.4. Surface для Android-EGL на Wayland создаётся с `EGL_BACK_BUFFER`, как на
   Android.
3. Юнит-тест `recognises_embedded_egl_on_wayland` покрывает наборы расширений 5.1 (hybris), 5.2
   (Mali) и desktop Mesa.

Первая версия `f4d9d45` на `aarch64` дала `Segmentation fault` сразу после списка клиентских
расширений: результат `eglGetPlatformDisplay*` объявлялся как обёртка `khronos_egl::Display`
(не FFI-safe), и возврат через `extern "system"` ломал ABI на 64-битном ARM. В `be97dfd` возврат
исправлен на сырой `*mut c_void` с `Display::from_ptr`, а `eglGetPlatformDisplayEXT` пробуется
раньше core-имени `eglGetPlatformDisplay`.

Проверка: `cargo test -p wgpu-hal --features gles --lib` (в форке) и
`cargo test -p photocraft-aurora` на хосте. Пакеты `0.23.1-7` для `aarch64` и `armv7hl` собраны,
подписаны ключом lifteo.ru и прошли `rpm-validator -p regular`; `armv7hl` установлен и запущен на
MVK-T2101 (Aurora 5.1.6.110). Пакет `0.23.1-7` для `aarch64` проверен на «Квадре»
(Aurora 5.2.1, Mali-G610): окно открывается, segfault первой версии устранён.

### 11.9. TrustPhone T1 (Aurora 5.2.2, MediaTek): EGL_BAD_ATTRIBUTE на EGL_BACK_BUFFER

На TrustPhone T1 (Aurora 5.2.2.170, aarch64, MediaTek MT6771) пакет `0.23.1-8` падал при создании
окна:

```text
DEBUG wgpu_hal::gles::egl: Display vendor "Android", version (1, 4)
...
WARN wgpu_hal::gles::egl: Error in create_window_surface: BadAttribute
ERROR eframe::native::run: Exiting because of error: WGPU error: ... Invalid surface
```

EGL этого устройства (vendor `Android`, 1.4, клиентские расширения включают
`EGL_KHR_platform_android`, `EGL_EXT_platform_wayland`, `EGL_KHR_platform_wayland` и
`EGL_HYBRIS_WL_acquire_native_buffer`) отклоняет `eglCreateWindowSurface` с
`EGL_RENDER_BUFFER=EGL_BACK_BUFFER` как `EGL_BAD_ATTRIBUTE`, хотя значение по умолчанию для
window surface работает. В `danilvoe/wgpu`, ветка `aurora/egl-wayland` (`bd3d36b`) добавлен
fallback: при `BadAttribute` поверхность создаётся повторно без пары `EGL_RENDER_BUFFER`
(сохраняя color-space атрибуты), а при повторной ошибке — с одними дефолтами. Юнит-тест
`drops_only_the_render_buffer_pair_from_surface_attributes` проверяет переписывание списка
атрибутов.

Проверка: `cargo test -p wgpu-hal --features gles --lib` (5 тестов) и пакет `0.23.1-9` aarch64
(тестовая подпись `Noname developer` на T1): после установки через APM `--diagnostics` подтвердил
`arch: aarch64 (64 bit)`/`library check: ok`, приложение запускается через APM, переживает
остановку/повторный запуск и держит процесс (RSS ~269–308 МБ, 21 поток). Визуальный снимок и
`journalctl` не снимались до установки агента; затем `audb-agent` 0.4.2 установлен, снимок экрана (720×1600, rotation 0) подтвердил главный экран PhotoCraft, а `tap` закрыл диалог «Update available» и показал Home.
