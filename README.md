# Modfetch

**Минималистичный загрузчик модов для Minecraft с Modrinth и CurseForge.**
Лёгкое нативное приложение на Rust для лаунчеров без встроенного браузера модов.
Открытый исходный код, лицензия MIT.

![License: MIT](https://img.shields.io/badge/license-MIT-black)
![Rust 1.81+](https://img.shields.io/badge/rust-1.81%2B-orange)

| Тёмная тема | Светлая тема |
| --- | --- |
| ![Поиск модов, тёмная тема](docs/screenshots/search-dark-v2.png) | ![Поиск модов, светлая тема](docs/screenshots/search-light-v2.png) |

| Выбор файла | Настройки |
| --- | --- |
| ![Выбор файла мода](docs/screenshots/files-dark-v2.png) | ![Настройки](docs/screenshots/settings-light-v2.png) |

## Возможности

- **Два источника:** Modrinth (работает сразу, без ключа и регистрации) и CurseForge (по бесплатному личному API-ключу).
- **Ресурс-паки, шейдеры, дата-паки, карты:** поддержка поиска и скачивания различных типов контента (переключатель «Тип» в шапке).
- **Фильтры:** версия Minecraft, загрузчик (Fabric, Forge, NeoForge, Quilt), сортировка по релевантности, загрузкам или дате обновления.
- **Выбор файла:** список версий мода с учётом фильтров, размер, тип релиза (Release / Beta / Alpha), поддерживаемые версии и загрузчики, число загрузок. Если ничего не подошло — кнопка «Показать все версии».
- **Скачивание в выбранную папку** (по умолчанию `~/mods`) в фоне. Файл пишется во временный `.part` и переименовывается только после полной загрузки.
- **Автоматическое скачивание зависимостей:** при скачивании мода его обязательные зависимости скачиваются автоматически (если их ещё нет в папке).
- **Проверка целостности:** скачанные файлы проверяются по хешам (SHA-1, SHA-512, MD5), предоставляемым API.
- **Список установленных модов:** кнопка «Установленные» показывает все моды в папке загрузок.
- **Большие файлы:** файлы больше 512 МБ можно скачать с подтверждением; в настройках можно включить автоматическое разрешение.
- **Две темы** — тёмная и светлая; переключатель в шапке, выбор запоминается.
- **Уведомления и строка состояния:** видно, какие файлы скачиваются и куда сохранился готовый файл.
- **Никаких лишних зависимостей:** один нативный бинарник без Electron, браузера и внешнего рантайма.
- **Уважение к авторам:** если на CurseForge автор запретил стороннее скачивание файла (`downloadUrl = null`), Modfetch не подменяет ссылку, а открывает страницу мода в браузере.

## Как пользоваться

1. Запустите `modfetch`.
2. Введите запрос в строку поиска (или оставьте её пустой, чтобы посмотреть популярные моды).
3. При желании укажите версию Minecraft (например, `1.21.1`), выберите загрузчик и сортировку. Версия применяется по Enter или при потере фокуса; загрузчик и сортировка — сразу.
4. Нажмите **«Скачать»** у нужного мода, выберите файл в списке и нажмите **«Скачать»** ещё раз. Готовый файл появится в папке загрузок.
5. Для **CurseForge** откройте **«Настройки»** и вставьте API-ключ, полученный на [console.curseforge.com](https://console.curseforge.com/) (раздел API Keys). Ключ бесплатный и нужен только для CurseForge.
6. Папку загрузок можно изменить в настройках: поддерживается `~` (например, `~/minecraft/mods`). Для каждого типа контента (моды, ресурс-паки, шейдеры, дата-паки) можно указать отдельную папку. Клик по пути в нижней строке открывает папку в файловом менеджере.
7. Кнопка **«Установленные»** в шапке показывает список всех модов в папке загрузок.
8. Файлы больше 512 МБ требуют подтверждения при скачивании; в настройках можно включить автоматическое разрешение.

> **Особенность CurseForge:** в поиске CurseForge API принимает фильтр по загрузчику только вместе с версией игры. Если версия не указана, выдача не фильтруется по загрузчику; в окне выбора файла версия и загрузчик фильтруются всегда.

## Установка

Готовые сборки публикуются в разделе **Releases** (после публикации репозитория на GitHub):

| Платформа | Архив |
| --- | --- |
| Linux x86_64 | `modfetch-linux-x86_64.tar.gz` |
| Windows x86_64 | `modfetch-windows-x86_64.zip` |
| macOS Apple Silicon | `modfetch-macos-aarch64.tar.gz` |
| macOS Intel | `modfetch-macos-x86_64.tar.gz` |

Распакуйте архив и запустите `modfetch` (`modfetch.exe` в Windows). Для Linux может понадобиться `chmod +x modfetch`. На macOS неподписанный бинарник может потребовать `xattr -d com.apple.quarantine ./modfetch`.

### Сборка из исходников

Нужен [Rust](https://rustup.rs) 1.81 или новее.

```bash
cargo build --release
./target/release/modfetch
```

На Linux для сборки и запуска обычно нужны библиотеки X11/Wayland и OpenGL:

```bash
# Debian / Ubuntu
sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev

# Arch Linux
sudo pacman -S --needed libxkbcommon wayland libx11 libxcursor libxi libxrandr mesa

# Fedora
sudo dnf install -y libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel mesa-libGL-devel
```

В Windows и macOS достаточно стандартного тулчейна Rust. Проект собирается с `rustls` (ring), без OpenSSL, cmake и nasm.

## Где хранятся данные

| Что | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Настройки | `~/.config/modfetch/config.json` | `~/Library/Application Support/Modfetch/config.json` | `%APPDATA%\Modfetch\config.json` |
| Загрузки по умолчанию | `~/mods` | `~/mods` | `~/mods` |

В `config.json` хранятся тема, последние фильтры, папка загрузок и API-ключ CurseForge. Ключ записывается локально в открытом виде — не делитесь файлом настроек и не коммитьте его.

## Приватность

Modfetch не собирает телеметрию и не отправляет данные никуда, кроме:

- `api.modrinth.com` — поиск и список версий Modrinth;
- `api.curseforge.com` — поиск и список файлов CurseForge (с вашим ключом в заголовке `x-api-key`);
- CDN Modrinth / CurseForge — скачивание выбранных файлов.

Запросы к Modrinth идут с осмысленным `User-Agent` (`Modfetch/<версия>`), как просит документация Modrinth.

## Ограничения

- Modfetch — **загрузчик файлов, а не лаунчер**: он не управляет профилями и не запускает игру. Обязательные зависимости модов скачиваются автоматически.
- CurseForge без API-ключа недоступен: приложение показывает понятную подсказку и кнопку перехода в настройки.
- В списке файлов показываются до 150 версий Modrinth и до 50 файлов CurseForge, подходящих под фильтр.
- Максимальный размер одного скачиваемого файла без подтверждения — 512 МБ. Файлы больше можно скачать с подтверждением или включив опцию в настройках.
- Приложение не связано с Modrinth, CurseForge, Overwolf, Mojang и Microsoft; все товарные знаки принадлежат их владельцам.

## Разработка

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

Живые тесты обращаются к настоящему API (нужен интернет):

```bash
# Modrinth: поиск → список файлов → скачивание во временную папку
cargo test --test live_api -- --ignored --nocapture

# CurseForge добавится автоматически, если задать ключ
CURSEFORGE_API_KEY=... cargo test --test live_api -- --ignored --nocapture
```

### Структура проекта

```text
src/
  main.rs            точка входа, окно, иконка
  app.rs             интерфейс egui и фоновые задачи
  api/mod.rs         общие типы, HTTP, скачивание, URL-хелперы
  api/modrinth.rs    клиент Modrinth API v2 и парсеры
  api/curseforge.rs  клиент CurseForge API v1 и парсеры
  config.rs          конфигурация в JSON (атомарная запись)
  theme.rs           светлая и тёмная монохромные палитры
  util.rs            форматирование чисел, пути, ссылки
assets/icon.png      иконка приложения
scripts/make_icon.py генератор иконки (необязательный, pygame)
tests/live_api.rs    живые интеграционные тесты (--ignored)
```

### Автоскриншоты для документации

В проект встроена служебная Cargo-фича `autoshot` (в релизный бинарник не попадает). Она запускает приложение, ждёт загрузки данных, делает скриншот и закрывает окно:

```bash
MODFETCH_SHOT=/tmp/search.png MODFETCH_SHOT_SCENARIO=search cargo run --features autoshot
```

Сценарии: `search`, `files`, `files_all`, `files_empty`, `files_restricted`, `toast`, `settings`, `empty`, `cf`, `more`. Дополнительно можно задать `MODFETCH_SHOT_QUERY`, `MODFETCH_SHOT_VERSION`, `MODFETCH_SHOT_LOADER`, `MODFETCH_SHOT_SORT`, `MODFETCH_SHOT_THEME` (`dark` / `light`).

### Публикация

- CI (`.github/workflows/ci.yml`) проверяет форматирование, clippy и тесты на каждый push и pull request.
- Релиз (`.github/workflows/release.yml`) запускается по тегу вида `v0.1.0`: собирает бинарники для Linux x86_64, Windows x86_64, macOS aarch64 и x86_64 и прикрепляет архивы к GitHub Release.
- После создания репозитория на GitHub раскомментируйте `repository` и `homepage` в `Cargo.toml`.

```bash
git tag v0.1.0
git push origin v0.1.0
```

## Лицензия

[MIT](LICENSE) © Modfetch contributors

## О проекте

Проект разработан преимущественно с помощью ИИ (AI-assisted development).
