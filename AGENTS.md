# AGENTS.md — Modfetch

Native Rust GUI (eframe/egui) Minecraft mod downloader for Modrinth and CurseForge. Single binary, Rust 2021, MSRV 1.81. Entry: `src/main.rs` → `modfetch::app::App::new`; modules declared in `src/lib.rs`.

## Commands

CI runs in this order (`.github/workflows/ci.yml`); use `--locked` to match CI:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
```

- Build: `cargo build --release` (Linux needs X11/Wayland+OpenGL dev libs; see README)
- Single test: `cargo test --all-features --locked -- <test_name>`
- Live API tests (internet): `cargo test --test live_api -- --ignored --nocapture`; CurseForge cases run only if `CURSEFORGE_API_KEY` is set
- Autoshot: `MODFETCH_SHOT=/tmp/shot.png MODFETCH_SHOT_SCENARIO=search cargo run --features autoshot` (scenarios: search, files, files_all, files_empty, files_restricted, toast, settings, empty, cf, more; extra `MODFETCH_SHOT_*` env vars documented in README)

## Architecture notes

- `src/app.rs` (~3200 lines) holds UI + background tasks. Background work goes over one `mpsc` channel as `WorkerMsg::{Search,Files,Download,ModUpdates}`, each carrying a `seq`; `poll_workers()` discards stale results by seq. Guard seq when touching rapid-action code paths.
- `files_modal_ui()` uses a take()/`Some(modal)` pattern: modal is removed from state during rendering and re-inserted after. Don't hold borrows across that.
- Config (`src/config.rs`) is JSON at the platform path and uses `#[serde(default)]`. Fields include per-content-type download dirs (`resolved_download_dir_for`), `profiles`, `favorites`, `search_history`, `language`. Default download dir is `~/Downloads` (XDG_DOWNLOAD_DIR on Linux). Save via `save_to()` (writes `.tmp` then rename; includes a Windows rename fallback). Never write the file directly.
- HTTP (`src/api/mod.rs`): ureq blocking, 10s connect / 30s read. `download_file` writes `.part`, verifies hash, renames. Default cap `MAX_DOWNLOAD_BYTES` = 512MB; pass `u64::MAX` when `allow_large_files`.
- CurseForge loader filter is only sent together with `gameVersion` (API requirement). Modrinth facets must be a JSON array string; `sanitize_facet_value` strips dangerous chars. `sanitize_filename` empty result means invalid filename.
- Mod update check (`api/modrinth.rs::check_updates_for_dir`) works only for Modrinth (by SHA-1); CurseForge is not supported. Replaced files are deleted after successful download via `pending_old_files`.

## Gotchas

- Linux build/runtime needs: `libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev`.
- Uses rustls (ring); no OpenSSL/cmake/nasm. Release builds set `windows_subsystem = "windows"`.
- Folders/URLs opened via `xdg-open` / `open` / `rundll32`.
- Release workflow triggers on `v*` tags. Commit messages English, concise. Code comments are Russian.