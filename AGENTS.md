# AGENTS.md — Modfetch Technical Reference

## Project Overview

**Modfetch** is a minimal open-source Minecraft mod downloader for Modrinth and CurseForge. It's a native Rust GUI application built with `eframe`/`egui`. Single binary, no Electron/browser/runtime dependencies.

- **Language**: Rust 2021 edition, MSRV 1.81
- **License**: MIT
- **Repository**: https://github.com/zycuk220-ctrl/modfetch
- **Current version**: 0.1.0

## Architecture

### Module Structure

```
src/
├── main.rs          # Entry point: window setup, icon loading, eframe::run_native
├── lib.rs           # Module declarations (api, app, config, theme, util)
├── app.rs           # Core application: UI rendering, state management, background threads (~1900 lines)
├── api/
│   ├── mod.rs       # Types, HTTP helpers, download_file, sanitize_filename, URL helpers (~470 lines)
│   ├── modrinth.rs  # Modrinth API v2 client: search, files, parse_versions, parse_search
│   └── curseforge.rs # CurseForge API v1 client: search, files, parse_files, parse_search
├── config.rs        # JSON config: load/save, atomic write, platform paths
├── lang.rs          # i18n: Lang enum, tr/tr_code translation functions
├── theme.rs         # Dark/light palettes, Visuals builder, blend()
└── util.rs          # human_count, human_size, expand_tilde, display_path, open_url
```

### Key Data Types (api/mod.rs)

- `Source` enum: `Modrinth`, `CurseForge`
- `ContentType` enum: `Mod`, `ResourcePack`, `Shader`, `DataPack` — determines search filter
- `Loader` enum: `Any`, `Fabric`, `Forge`, `NeoForge`, `Quilt` — with `.modrinth()` and `.curseforge()` converters
- `Sort` enum: `Relevance`, `Downloads`, `Updated` — with `.modrinth_index()`
- `ReleaseType` enum: `Release`, `Beta`, `Alpha`
- `ModSummary` struct: search result card (source, id, slug, title, author, description, downloads, categories, page_url)
- `ModFile` struct: downloadable file (title, filename, game_versions, loaders, release_type, downloads, size, url, dependencies, hashes)
- `Dependency` struct: (project_id, version_id, dependency_type)
- `DependencyType` enum: `Required`, `Optional`, `Incompatible`, `Embedded`
- `FileHash` struct: (algo: HashAlgo, value: String)
- `HashAlgo` enum: `Sha1`, `Sha512`, `Md5`
- `SearchQuery` struct: (text, game_version, loader, sort, offset, limit, content_type)
- `SearchPage` struct: (items: Vec<ModSummary>, total: usize)
- `Downloaded` struct: (path: PathBuf, bytes: u64)

### Threading Model

The app uses a single `mpsc::channel` for background → UI communication:

```
WorkerMsg enum:
  Search { seq, append, result }
  Files { seq, result }
  Download { id, filename, result }
```

- `start_search()` spawns a thread calling `api::search()`, sends `WorkerMsg::Search`
- `request_files()` spawns a thread calling `api::fetch_files()`, sends `WorkerMsg::Files`
- `start_download()` spawns a thread calling `api::download_file()`, sends `WorkerMsg::Download`
- `poll_workers()` processes incoming messages, checks `seq` to discard stale results

Sequence numbers (`search_seq`, `files_seq`, `download_seq`) prevent race conditions from rapid user actions.

### State Management (app.rs)

```rust
pub struct App {
    config: Config,
    palette: Palette,
    // Search state
    query_text, results: Vec<ModSummary>, total, has_searched, loading_search, loading_more,
    search_error, search_seq, result_generation, last_searched_version,
    // Files modal
    files_modal: Option<FilesModal>, files_seq,
    // Settings
    settings_open, settings_draft, settings_error, key_visible,
    // Downloads
    active_downloads: HashMap<u64, ActiveDownload>, download_seq,
    // UI
    toasts: Vec<Toast>,
    // Channels
    tx: Sender<WorkerMsg>, rx: Receiver<WorkerMsg>,
    // Feature flags
    pending_large_download, installed_mods_open,
}
```

### Config (config.rs)

Stored as JSON at platform-specific path:
- Linux: `~/.config/modfetch/config.json` (or `$XDG_CONFIG_HOME/modfetch/config.json`)
- macOS: `~/Library/Application Support/Modfetch/config.json`
- Windows: `%APPDATA%\Modfetch\config.json`

Fields: `dark`, `source`, `sort`, `loader`, `content_type`, `game_version`, `download_dir`, `curseforge_api_key`, `allow_large_files`

Atomic save: writes to `.tmp` then renames.

### HTTP Layer (api/mod.rs)

- `http_json(url, headers) -> Result<Value, HttpError>`: blocking GET via ureq, 10s connect / 30s read timeout
- `download_file(url, dir, filename, hashes, max_bytes)`: downloads to `.part` file, verifies hash, renames to final
- User-Agent: `Modfetch/{version} (open-source Minecraft mod downloader)`
- Max download: 512MB default, configurable via `max_bytes` param

### API Clients

**Modrinth (api/modrinth.rs)**:
- Base: `https://api.modrinth.com/v2`
- Search: `/search?query=...&limit=...&offset=...&index=...&facets=...`
- Files: `/project/{id}/version?game_versions=...&loaders=...`
- Facets: `["project_type:{type}"]`, `["versions:{version}"]`, `["categories:{loader}"]`
- Dependencies: from `version.dependencies` array
- Hashes: from `file.hashes` object (sha1, sha512, md5)

**CurseForge (api/curseforge.rs)**:
- Base: `https://api.curseforge.com/v1`
- Search: `/mods/search?gameId=432&classId=...&...`
- Files: `/mods/{id}/files?gameVersion=...&modLoaderType=...`
- Auth: `x-api-key` header
- Class IDs: 6 (Mods), 12 (Resource Packs)
- Dependencies: from `file.dependencies` array (relationType: 1=incompatible, 2=embedded, 3=required, 6=optional)
- Hashes: from `file.hashes` array (algo: 1=sha1, 2=md5)

### UI Patterns (app.rs)

- **Top bar**: source switch (Modrinth/CurseForge), content type (Mods/Resource Packs/Shaders/Data Packs), settings button, installed mods button
- **Search bar**: text input + "Найти" button, Enter key triggers search
- **Filters row**: version (text), loader (combo, mods only), sort (combo), reset button
- **Results**: scrollable list of mod cards, "Показать ещё" for pagination
- **Files modal**: egui::Modal with file list, filter toggle, download buttons
- **Settings modal**: download dir, CF API key, allow_large_files checkbox
- **Installed mods modal**: lists .jar/.zip files in download dir
- **Large file modal**: confirmation dialog for files > 512MB
- **Toasts**: auto-dismissing notifications (success/error)

### Key Functions

- `App::start_search(ctx)` — initiates search, spawns thread
- `App::load_more(ctx)` — pagination
- `App::open_files(ctx, item)` — opens files modal for a mod
- `App::request_files(ctx, show_all)` — fetches files with/without filters
- `App::start_download(ctx, filename, url, hashes, deps, game_version, loader)` — downloads file + dependencies
- `App::poll_workers()` — processes channel messages
- `App::files_modal_ui(ctx)` — renders files selection modal
- `App::settings_modal_ui(ctx)` — renders settings modal

### Build & Test

```bash
# Build
cargo build --release

# Tests (28 unit tests)
cargo test

# Live API tests (requires internet)
cargo test --test live_api -- --ignored --nocapture

# Clippy
cargo clippy --all-targets --all-features -- -D warnings

# Format check
cargo fmt --all -- --check

# Autoshot (screenshot generation)
MODFETCH_SHOT=/tmp/shot.png MODFETCH_SHOT_SCENARIO=search cargo run --features autoshot
```

### Dependencies (Cargo.toml)

- `eframe 0.31.1` (glow, x11, wayland, default_fonts) — GUI framework
- `ureq 2.12.1` (tls, gzip, json) — HTTP client
- `serde 1` (derive) — serialization
- `serde_json 1` — JSON parsing
- `png 0.17` — icon decoding
- `sha1 0.10`, `sha2 0.10`, `md5 0.7` — hash verification

### Platform-Specific

- Linux: requires X11/Wayland + OpenGL libs for build
- Uses `rustls` (ring), no OpenSSL/cmake/nasm
- `windows_subsystem = "windows"` on release builds
- `xdg-open` / `open` / `rundll32` for opening URLs/folders

### Testing Strategy

- **Unit tests**: in each module's `#[cfg(test)]` block
  - `api/mod.rs`: URL encoding, sanitization, error extraction
  - `api/modrinth.rs`: search parsing, version parsing, facet sanitization
  - `api/curseforge.rs`: search/file params, search/file parsing, mod ID validation
  - `config.rs`: defaults, partial JSON, roundtrip save, broken JSON
  - `theme.rs`: color inversion, blending, hover differentiation
  - `util.rs`: number formatting, size formatting, text shortening, tilde expansion
  - `app.rs`: category label formatting
- **Live tests**: `tests/live_api.rs` — real API calls (ignored by default)
- **CI**: `.github/workflows/ci.yml` runs fmt, clippy, tests on every push/PR

### Common Pitfalls

1. **Stale results**: Always check `seq` in `poll_workers()` — rapid searches can cause race conditions
2. **Modal state**: `files_modal_ui()` uses `take()`/`Some(modal)` pattern — modal is removed from state during rendering and re-inserted after
3. **Thread safety**: `Context` is cloned into threads; `Sender` is cloned; `Receiver` stays in main thread
4. **Config atomicity**: Always use `save_to()` (writes .tmp then renames), never direct file write
5. **Filename sanitization**: `sanitize_filename()` strips path separators and control chars; empty result means invalid filename
6. **CurseForge loader filter**: Only sent together with `gameVersion` (API requirement)
7. **Modrinth facets**: Must be properly formatted as JSON array string; `sanitize_facet_value()` strips dangerous chars
8. **Large files**: `download_file()` takes `max_bytes` param; use `api::MAX_DOWNLOAD_BYTES` (512MB) as default, `u64::MAX` when allowed

### File Naming Conventions

- Rust: snake_case for files, modules, functions
- Types: PascalCase (ModSummary, ModFile, SearchQuery)
- Constants: SCREAMING_SNAKE_CASE (MAX_DOWNLOAD_BYTES, CF_KEY_MISSING)
- UI labels: Russian/English (i18n via lang.rs, tr/tr_code functions)
- Code comments: Russian language

### Git Workflow

- Main branch: `main`
- Tag format: `v0.1.0`
- Release workflow triggers on tag push
- CI runs on every push and PR
- Commit messages: English, concise, descriptive