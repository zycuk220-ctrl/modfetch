# Modfetch

**Minimalist Minecraft mod downloader for Modrinth and CurseForge.**
A lightweight native Rust app for launchers without a built-in mod browser.
Open source, MIT license.

| Dark theme | Light theme |
| --- | --- |
| ![Mod search, dark theme](docs/screenshots/search-dark-v2.png) | ![Mod search, light theme](docs/screenshots/search-light-v2.png) |

| File picker | Settings |
| --- | --- |
| ![Mod file picker](docs/screenshots/files-dark-v2.png) | ![Settings](docs/screenshots/settings-light-v2.png) |

## Features

- **Two sources:** Modrinth (works out of the box, no key) and CurseForge (free personal API key).
- **Resource packs, shaders, data packs:** search and download various content types (Type switcher in the header).
- **Filters:** Minecraft version, loader (Fabric, Forge, NeoForge, Quilt), sort by relevance, downloads, or update date.
- **File selection:** list of mod versions with filters, size, release type (Release/Beta/Alpha), supported versions and loaders, download count. "Show all versions" fallback.
- **Download to a chosen folder** (default `~/mods`) in the background. File is written to a temporary `.part` and renamed only after full download.
- **Automatic dependency download:** required dependencies are downloaded automatically if missing.
- **Integrity check:** downloaded files are verified by hashes (SHA-1, SHA-512, MD5).
- **Installed mods list:** "Installed" button shows all mods in the download folder.
- **Delete installed files:** delete a single file, all at once, or by mask (with confirmation).
- **Large files:** files over 512 MB require confirmation; can be auto-allowed in settings.
- **Mod profiles:** save and load sets of favorite mods.
- **Favorites:** star button on cards and "Favorites only" filter.
- **Search history:** recent queries shown under the search bar.
- **Separate folders:** per content type (mods, resource packs, shaders, data packs).
- **Two themes:** dark and light, switch in settings, choice is remembered.
- **Two languages:** Russian and English, switch in settings.
- **Progress bar:** shows percent and size of the file being downloaded.
- **Update check:** Modfetch checks GitHub for a new version on startup.
- **Export/import favorites:** via `modfetch_favorites.json` in the download folder.
- **Category filter:** filter search results by category.
- **Notifications and status bar:** shows which files are downloading and where the finished file is saved.
- **No extra dependencies:** a single native binary without Electron, browser, or external runtime.
- **Respect for authors:** if a CurseForge author disabled third-party downloads (`downloadUrl = null`), Modfetch does not substitute the link but opens the mod page in the browser.

## Usage

1. Run `modfetch`.
2. Enter a query (or leave empty to see popular mods).
3. Optionally set Minecraft version, loader and sort. Version applies on Enter or blur; loader/sort apply immediately.
4. Click **Download** on a mod, pick a file, click **Download** again. The finished file appears in the download folder.
5. For **CurseForge**, open **Settings** and paste an API key from [console.curseforge.com](https://console.curseforge.com/) (API Keys). Free, needed only for CurseForge.
6. Download folder can be changed in settings; `~` is supported (e.g. `~/minecraft/mods`). A separate folder per content type is supported. Clicking the path in the status bar opens the folder.
7. **Installed** button in the header lists all mods in the download folder.
8. Files over 512 MB require confirmation; can be auto-allowed in settings.

> **CurseForge note:** the search API accepts a loader filter only together with a game version. If no version is set, results are not filtered by loader; in the file picker version and loader are always filtered.

## Installation

Prebuilt binaries are published in **Releases**:

| Platform | Archive |
| --- | --- |
| Linux x86_64 | `modfetch-linux-x86_64.tar.gz` |
| Windows x86_64 | `modfetch-windows-x86_64.zip` |
| macOS Apple Silicon | `modfetch-macos-aarch64.tar.gz` |
| macOS Intel | `modfetch-macos-x86_64.tar.gz` |

Unpack and run `modfetch` (`modfetch.exe` on Windows). On Linux you may need `chmod +x modfetch`. On macOS an unsigned binary may need `xattr -d com.apple.quarantine ./modfetch`.

### Build from source

Requires [Rust](https://rustup.rs) 1.81 or newer.

```bash
cargo build --release
./target/release/modfetch
```

Linux build/runtime dependencies:

```bash
# Debian / Ubuntu
sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev

# Arch Linux
sudo pacman -S --needed libxkbcommon wayland libx11 libxcursor libxi libxrandr mesa

# Fedora
sudo dnf install -y libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel mesa-libGL-devel
```

Windows and macOS need only the standard Rust toolchain. The project builds with rustls (ring), without OpenSSL, cmake or nasm.

## Data locations

| What | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Settings | `~/.config/modfetch/config.json` | `~/Library/Application Support/Modfetch/config.json` | `%APPDATA%\Modfetch\config.json` |
| Default downloads | `~/mods` | `~/mods` | `~/mods` |

`config.json` stores theme, last filters, download folder and CurseForge API key. The key is stored locally in plain text — do not share the settings file or commit it.

## Privacy

Modfetch collects no telemetry and sends data only to:
- `api.modrinth.com` — Modrinth search and version lists;
- `api.curseforge.com` — CurseForge search and file lists (with your key in the `x-api-key` header);
- Modrinth / CurseForge CDN — downloading selected files.

Modrinth requests use a meaningful `User-Agent` (`Modfetch/<version>`), as Modrinth docs request.

## Limitations

- Modfetch is a **file downloader, not a launcher**: it does not manage profiles or launch the game. Required mod dependencies are downloaded automatically.
- CurseForge is unavailable without an API key: the app shows a clear hint and a button to settings.
- The file list shows up to 150 Modrinth versions and up to 50 CurseForge files matching the filter.
- Maximum size of a single file without confirmation is 512 MB. Larger files can be downloaded with confirmation or by enabling the option in settings.
- The app is not affiliated with Modrinth, CurseForge, Overwolf, Mojang or Microsoft; all trademarks belong to their owners.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

Live tests hit the real API (internet required):

```bash
# Modrinth: search -> file list -> download to temp folder
cargo test --test live_api -- --ignored --nocapture

# CurseForge is added automatically if a key is set
CURSEFORGE_API_KEY=... cargo test --test live_api -- --ignored --nocapture
```

### Project structure

```text
src/
  main.rs            entry point, window, icon
  app.rs             egui UI and background tasks
  api/mod.rs         shared types, HTTP, download, URL helpers
  api/modrinth.rs    Modrinth API v2 client and parsers
  api/curseforge.rs  CurseForge API v1 client and parsers
  config.rs          JSON config (atomic write)
  lang.rs            i18n (ru/en)
  theme.rs           light and dark monochrome palettes
  util.rs            number formatting, paths, links
assets/icon.png      app icon
scripts/make_icon.py icon generator (optional, pygame)
tests/live_api.rs    live integration tests (--ignored)
```

### Documentation screenshots

The project ships a helper Cargo feature `autoshot` (not in release binaries). It runs the app, waits for data to load, takes a screenshot and closes the window:

```bash
MODFETCH_SHOT=/tmp/search.png MODFETCH_SHOT_SCENARIO=search cargo run --features autoshot
```

Scenarios: `search`, `files`, `files_all`, `files_empty`, `files_restricted`, `toast`, `settings`, `empty`, `cf`, `more`. You can also set `MODFETCH_SHOT_QUERY`, `MODFETCH_SHOT_VERSION`, `MODFETCH_SHOT_LOADER`, `MODFETCH_SHOT_SORT`, `MODFETCH_SHOT_THEME` (`dark` / `light`).

### Publishing

- CI (`.github/workflows/ci.yml`) checks formatting, clippy and tests on every push and pull request.
- Release (`.github/workflows/release.yml`) runs on a tag like `v0.3.0`: builds binaries for Linux x86_64, Windows x86_64, macOS aarch64 and x86_64 and attaches archives to a GitHub Release.
- After creating the repository on GitHub, uncomment `repository` and `homepage` in `Cargo.toml`.

```bash
git tag v0.3.0
git push origin v0.3.0
```

## License

[MIT](LICENSE) © Modfetch contributors

## About

The project was developed primarily with AI assistance (AI-assisted development).