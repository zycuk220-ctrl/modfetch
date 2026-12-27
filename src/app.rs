//! Интерфейс приложения: поиск, карточки модов, выбор файлов, настройки и загрузки.

use std::collections::{HashMap, HashSet};
#[cfg(feature = "autoshot")]
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Area, Button, CentralPanel, Color32, ComboBox, Context, CornerRadius,
    Frame, Id, Key, Label, Layout, Margin, Order, RichText, ScrollArea, Shadow, Spinner, Stroke,
    TextEdit, TopBottomPanel, Ui, Vec2,
};

use crate::api::{
    self, ContentType, Dependency, DependencyType, Downloaded, FileHash, Loader, ModFile,
    ModSummary, ModUpdate, ReleaseType, SearchPage, SearchQuery, Sort, Source,
};
use crate::config::{config_path, Config};
use crate::theme::{self, blend, Palette};
use crate::util;

const PAGE_SIZE: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToastKind {
    Success,
    Error,
}

struct Toast {
    kind: ToastKind,
    text: String,
    created: Instant,
}

struct ActiveDownload {
    filename: String,
    downloaded: u64,
    total: u64,
}

/// Параметры отложенной загрузки большого файла.
type PendingLargeDownload = (
    String,
    String,
    Vec<FileHash>,
    Vec<Dependency>,
    String,
    Loader,
);

struct FilesModal {
    source: Source,
    mod_id: String,
    title: String,
    author: String,
    description: String,
    page_url: String,
    restrict_version: String,
    restrict_loader: Loader,
    show_all: bool,
    seq: u64,
    state: FilesState,
    downloading: HashMap<String, u64>,
    downloaded: HashSet<String>,
}

enum FilesState {
    Loading,
    Ready(Vec<ModFile>),
    Error(String),
}

struct SettingsDraft {
    download_dir: String,
    download_dir_resourcepacks: String,
    download_dir_shaders: String,
    download_dir_datapacks: String,
    curseforge_api_key: String,
    allow_large_files: bool,
    dark: bool,
    language: String,
}

enum WorkerMsg {
    Search {
        seq: u64,
        append: bool,
        result: Result<SearchPage, String>,
    },
    Files {
        seq: u64,
        result: Result<Vec<ModFile>, String>,
    },
    Download {
        id: u64,
        filename: String,
        result: Result<Downloaded, String>,
    },
    ModUpdates {
        seq: u64,
        result: Result<Vec<ModUpdate>, String>,
    },
    DownloadProgress {
        id: u64,
        downloaded: u64,
        total: u64,
    },
    UpdateAvailable(String),
}

enum CardAction {
    OpenFiles,
    OpenPage,
    ToggleFavorite,
}

pub struct App {
    config: Config,
    palette: Palette,
    applied_dark: Option<bool>,

    query_text: String,
    results: Vec<ModSummary>,
    show_favorites_only: bool,
    category_filter: String,
    total: usize,
    search_cache: HashMap<String, SearchPage>,
    last_search_key: String,
    has_searched: bool,
    loading_search: bool,
    loading_more: bool,
    search_error: Option<String>,
    search_seq: u64,
    result_generation: u64,
    last_searched_version: String,

    files_modal: Option<FilesModal>,
    files_seq: u64,
    pending_large_download: Option<PendingLargeDownload>,

    settings_open: bool,
    installed_mods_open: bool,
    pending_delete_installed: Option<String>,
    pending_delete_all_installed: bool,
    pending_delete_mask: Option<Vec<String>>,
    installed_delete_mask: String,
    mod_updates: Vec<ModUpdate>,
    checking_updates: bool,
    update_seq: u64,
    pending_old_files: HashMap<String, String>,
    profiles_open: bool,
    settings_draft: SettingsDraft,
    settings_error: Option<String>,
    key_visible: bool,

    active_downloads: HashMap<u64, ActiveDownload>,
    download_seq: u64,

    toasts: Vec<Toast>,

    latest_version: Option<String>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,

    #[cfg(feature = "autoshot")]
    autoshot: Option<AutoShot>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config_path_existed = config_path().exists();
        let mut config = Config::load();
        if !config_path_existed {
            config.dark = util::system_prefers_dark();
            config.language = "en".to_string();
            let _ = config.save();
        }
        let palette = Palette::new(config.dark);
        theme::apply(&cc.egui_ctx, config.dark);

        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            settings_draft: SettingsDraft {
                download_dir: config.download_dir.clone(),
                download_dir_resourcepacks: config.download_dir_resourcepacks.clone(),
                download_dir_shaders: config.download_dir_shaders.clone(),
                download_dir_datapacks: config.download_dir_datapacks.clone(),
                curseforge_api_key: config.curseforge_api_key.clone(),
                allow_large_files: config.allow_large_files,
                dark: config.dark,
                language: config.language.clone(),
            },
            palette,
            applied_dark: Some(config.dark),
            config,
            query_text: String::new(),
            results: Vec::new(),
            show_favorites_only: false,
            category_filter: String::new(),
            total: 0,
            search_cache: HashMap::new(),
            last_search_key: String::new(),
            has_searched: false,
            loading_search: false,
            loading_more: false,
            search_error: None,
            search_seq: 0,
            result_generation: 0,
            last_searched_version: String::new(),
            files_modal: None,
            files_seq: 0,
            pending_large_download: None,
            settings_open: false,
            installed_mods_open: false,
            pending_delete_installed: None,
            pending_delete_all_installed: false,
            pending_delete_mask: None,
            installed_delete_mask: String::new(),
            mod_updates: Vec::new(),
            checking_updates: false,
            update_seq: 0,
            pending_old_files: HashMap::new(),
            profiles_open: false,
            settings_error: None,
            key_visible: false,
            active_downloads: HashMap::new(),
            download_seq: 0,
            toasts: Vec::new(),
            latest_version: None,
            tx,
            rx,
            #[cfg(feature = "autoshot")]
            autoshot: AutoShot::from_env(),
        };

        #[cfg(feature = "autoshot")]
        app.autoshot_prepare();

        // Проверка обновлений Modfetch в фоне.
        let tx = app.tx.clone();
        let ctx = cc.egui_ctx.clone();
        thread::spawn(move || {
            if let Some(version) = api::check_latest_version() {
                let current = env!("CARGO_PKG_VERSION");
                if version != current {
                    let _ = tx.send(WorkerMsg::UpdateAvailable(version));
                    ctx.request_repaint();
                }
            }
        });

        app.start_search(&cc.egui_ctx);
        app
    }

    // -----------------------------------------------------------------------
    // Служебные действия
    // -----------------------------------------------------------------------

    fn persist(&mut self) {
        if let Err(err) = self.config.save() {
            self.toast(ToastKind::Error, err);
        }
    }

    fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toasts.push(Toast {
            kind,
            text: text.into(),
            created: Instant::now(),
        });
    }

    fn reset_filters(&mut self) {
        self.query_text.clear();
        self.config.game_version.clear();
        self.config.loader = Loader::Any;
        self.config.sort = Sort::Relevance;
    }

    // -----------------------------------------------------------------------
    // Поиск и файлы (фоновые потоки)
    // -----------------------------------------------------------------------

    fn start_search(&mut self, ctx: &Context) {
        self.config.game_version = self.config.game_version.trim().to_string();
        // Сохраняем запрос в историю.
        let q = self.query_text.trim().to_string();
        if !q.is_empty() {
            self.config.search_history.retain(|h| h != &q);
            self.config.search_history.insert(0, q);
            self.config.search_history.truncate(10);
        }
        self.search_seq += 1;
        let seq = self.search_seq;
        self.result_generation += 1;
        self.results.clear();
        self.total = 0;
        self.loading_more = false;
        self.search_error = None;
        self.has_searched = true;
        self.last_searched_version = self.config.game_version.clone();

        let source = self.config.source;
        let key = self.config.curseforge_api_key.clone();
        if source == Source::CurseForge && key.trim().is_empty() {
            self.loading_search = false;
            self.search_error = Some(api::CF_KEY_MISSING.to_string());
            return;
        }

        self.loading_search = true;
        let query = SearchQuery {
            text: self.query_text.trim().to_string(),
            game_version: self.config.game_version.clone(),
            loader: self.config.loader,
            sort: self.config.sort,
            offset: 0,
            limit: PAGE_SIZE,
            content_type: self.config.content_type,
        };
        let cache_key = format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}",
            source,
            query.text,
            query.game_version,
            query.loader,
            query.sort,
            query.content_type,
            query.limit
        );
        self.last_search_key = cache_key.clone();
        if let Some(page) = self.search_cache.get(&cache_key).cloned() {
            self.results = page.items;
            self.total = page.total;
            self.loading_search = false;
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = api::search(source, &query, &key);
            let _ = tx.send(WorkerMsg::Search {
                seq,
                append: false,
                result,
            });
            ctx.request_repaint();
        });
    }

    fn load_more(&mut self, ctx: &Context) {
        if self.loading_search || self.loading_more || self.results.len() >= self.total {
            return;
        }
        let source = self.config.source;
        let key = self.config.curseforge_api_key.clone();
        if source == Source::CurseForge && key.trim().is_empty() {
            return;
        }
        self.search_seq += 1;
        let seq = self.search_seq;
        self.loading_more = true;
        let query = SearchQuery {
            text: self.query_text.trim().to_string(),
            game_version: self.config.game_version.clone(),
            loader: self.config.loader,
            sort: self.config.sort,
            offset: self.results.len(),
            limit: PAGE_SIZE,
            content_type: self.config.content_type,
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = api::search(source, &query, &key);
            let _ = tx.send(WorkerMsg::Search {
                seq,
                append: true,
                result,
            });
            ctx.request_repaint();
        });
    }

    fn open_files(&mut self, ctx: &Context, item: &ModSummary) {
        self.files_modal = Some(FilesModal {
            source: item.source,
            mod_id: item.id.clone(),
            title: item.title.clone(),
            author: item.author.clone(),
            description: item.description.clone(),
            page_url: item.page_url.clone(),
            restrict_version: self.config.game_version.trim().to_string(),
            restrict_loader: self.config.loader,
            show_all: false,
            seq: 0,
            state: FilesState::Loading,
            downloading: HashMap::new(),
            downloaded: HashSet::new(),
        });
        self.request_files(ctx, false);
    }

    fn request_files(&mut self, ctx: &Context, show_all: bool) {
        let Some(modal) = self.files_modal.as_mut() else {
            return;
        };
        self.files_seq += 1;
        let seq = self.files_seq;
        modal.seq = seq;
        modal.show_all = show_all;
        modal.state = FilesState::Loading;

        let source = modal.source;
        let mod_id = modal.mod_id.clone();
        let (version, loader) = if show_all {
            (String::new(), Loader::Any)
        } else {
            (modal.restrict_version.clone(), modal.restrict_loader)
        };
        let key = self.config.curseforge_api_key.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = api::fetch_files(source, &mod_id, &version, loader, &key);
            let _ = tx.send(WorkerMsg::Files { seq, result });
            ctx.request_repaint();
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn start_download(
        &mut self,
        ctx: &Context,
        filename: String,
        url: String,
        hashes: Vec<FileHash>,
        deps: Vec<Dependency>,
        game_version: String,
        loader: Loader,
    ) {
        if self
            .active_downloads
            .values()
            .any(|download| download.filename == filename)
        {
            self.toast(ToastKind::Error, format!("{filename} уже скачивается"));
            return;
        }
        let dir = self
            .config
            .resolved_download_dir_for(self.config.content_type);
        self.download_seq += 1;
        let id = self.download_seq;
        self.active_downloads.insert(
            id,
            ActiveDownload {
                filename: filename.clone(),
                downloaded: 0,
                total: 0,
            },
        );
        if let Some(modal) = self.files_modal.as_mut() {
            modal.downloading.insert(filename.clone(), id);
        }
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let source = self.config.source;
        let key = self.config.curseforge_api_key.clone();
        let dir_clone = dir.clone();
        let allow_large = self.config.allow_large_files;
        let (progress_tx, progress_rx) = std::sync::mpsc::channel();
        let progress_id = id;
        let tx_progress = tx.clone();
        thread::spawn(move || {
            while let Ok((downloaded, total)) = progress_rx.recv() {
                let _ = tx_progress.send(WorkerMsg::DownloadProgress {
                    id: progress_id,
                    downloaded,
                    total,
                });
            }
        });
        thread::spawn(move || {
            let max_bytes = if allow_large {
                u64::MAX
            } else {
                api::MAX_DOWNLOAD_BYTES
            };
            let result =
                api::download_file(&url, &dir, &filename, &hashes, max_bytes, Some(progress_tx));
            let _ = tx.send(WorkerMsg::Download {
                id,
                filename: filename.clone(),
                result,
            });
            ctx_clone.request_repaint();
        });

        // Скачивание зависимостей (в отдельном потоке).
        let required_deps: Vec<Dependency> = deps
            .into_iter()
            .filter(|d| d.dependency_type == DependencyType::Required)
            .collect();
        if !required_deps.is_empty() {
            let ctx = ctx.clone();
            let dir = dir_clone;
            thread::spawn(move || {
                for dep in required_deps {
                    // Получаем файлы зависимости.
                    let files = match api::fetch_files(
                        source,
                        &dep.project_id,
                        &game_version,
                        loader,
                        &key,
                    ) {
                        Ok(f) => f,
                        Err(_) => continue,
                    };
                    // Берём первый подходящий файл.
                    let Some(file) = files.into_iter().next() else {
                        continue;
                    };
                    // Проверяем, есть ли файл уже в папке.
                    if api::file_exists_in_dir(&dir, &file.filename) {
                        continue;
                    }
                    // Скачиваем.
                    if let Some(url) = &file.url {
                        let max_bytes = if allow_large {
                            u64::MAX
                        } else {
                            api::MAX_DOWNLOAD_BYTES
                        };
                        let _ = api::download_file(
                            url,
                            &dir,
                            &file.filename,
                            &file.hashes,
                            max_bytes,
                            None,
                        );
                    }
                }
                ctx.request_repaint();
            });
        }
    }

    fn poll_workers(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                WorkerMsg::Search {
                    seq,
                    append,
                    result,
                } => {
                    if seq != self.search_seq {
                        continue;
                    }
                    if append {
                        self.loading_more = false;
                        match result {
                            Ok(page) => {
                                self.total = page.total;
                                self.results.extend(page.items);
                            }
                            Err(err) => {
                                self.toast(ToastKind::Error, err);
                            }
                        }
                    } else {
                        self.loading_search = false;
                        match result {
                            Ok(page) => {
                                self.total = page.total;
                                self.results = page.items.clone();
                                self.search_error = None;
                                self.search_cache.insert(self.last_search_key.clone(), page);
                            }
                            Err(err) => {
                                self.results.clear();
                                self.total = 0;
                                self.search_error = Some(err);
                            }
                        }
                    }
                }
                WorkerMsg::Files { seq, result } => {
                    if let Some(modal) = self.files_modal.as_mut() {
                        if modal.seq == seq {
                            modal.state = match result {
                                Ok(files) => FilesState::Ready(files),
                                Err(err) => FilesState::Error(err),
                            };
                        }
                    }
                }
                WorkerMsg::Download {
                    id,
                    filename,
                    result,
                } => {
                    self.active_downloads.remove(&id);
                    if let Some(modal) = self.files_modal.as_mut() {
                        modal
                            .downloading
                            .retain(|_, download_id| *download_id != id);
                    }
                    match result {
                        Ok(download) => {
                            if let Some(modal) = self.files_modal.as_mut() {
                                modal.downloaded.insert(filename.clone());
                            }
                            if let Some(old) = self.pending_old_files.remove(&filename) {
                                let dir =
                                    download.path.parent().unwrap_or(std::path::Path::new("."));
                                let _ = api::delete_installed_file(dir, &old);
                            }
                            let dir = download
                                .path
                                .parent()
                                .map(util::display_path)
                                .unwrap_or_default();
                            self.toast(ToastKind::Success, format!("{filename} сохранён в {dir}"));
                        }
                        Err(err) => {
                            self.toast(ToastKind::Error, format!("{filename}: {err}"));
                        }
                    }
                }
                WorkerMsg::ModUpdates { seq, result } => {
                    if seq != self.update_seq {
                        continue;
                    }
                    self.checking_updates = false;
                    match result {
                        Ok(updates) => {
                            self.mod_updates = updates;
                            if self.mod_updates.is_empty() {
                                self.toast(ToastKind::Success, "Обновлений не найдено");
                            }
                        }
                        Err(err) => {
                            self.toast(ToastKind::Error, err);
                        }
                    }
                }
                WorkerMsg::DownloadProgress {
                    id,
                    downloaded,
                    total,
                } => {
                    if let Some(dl) = self.active_downloads.get_mut(&id) {
                        dl.downloaded = downloaded;
                        dl.total = total;
                    }
                }
                WorkerMsg::UpdateAvailable(version) => {
                    self.latest_version = Some(version.clone());
                    self.toast(
                        ToastKind::Success,
                        format!(
                            "{}: {}",
                            crate::lang::tr(&self.config, "new_version_available"),
                            version
                        ),
                    );
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Настройки
    // -----------------------------------------------------------------------

    fn open_settings(&mut self) {
        self.settings_draft = SettingsDraft {
            download_dir: self.config.download_dir.clone(),
            download_dir_resourcepacks: self.config.download_dir_resourcepacks.clone(),
            download_dir_shaders: self.config.download_dir_shaders.clone(),
            download_dir_datapacks: self.config.download_dir_datapacks.clone(),
            curseforge_api_key: self.config.curseforge_api_key.clone(),
            allow_large_files: self.config.allow_large_files,
            dark: self.config.dark,
            language: self.config.language.clone(),
        };
        self.settings_error = None;
        self.key_visible = false;
        self.settings_open = true;
    }

    fn apply_settings(&mut self, ctx: &Context) {
        let dir = self.settings_draft.download_dir.trim().to_string();
        if dir.is_empty() {
            self.settings_error =
                Some(crate::lang::tr(&self.config, "specify_download_folder").to_string());
            return;
        }
        let key = self.settings_draft.curseforge_api_key.trim().to_string();
        let key_changed = key != self.config.curseforge_api_key;

        self.config.download_dir = dir;
        self.config.download_dir_resourcepacks = self
            .settings_draft
            .download_dir_resourcepacks
            .trim()
            .to_string();
        self.config.download_dir_shaders =
            self.settings_draft.download_dir_shaders.trim().to_string();
        self.config.download_dir_datapacks = self
            .settings_draft
            .download_dir_datapacks
            .trim()
            .to_string();
        self.config.curseforge_api_key = key;
        self.config.allow_large_files = self.settings_draft.allow_large_files;
        let lang_changed = self.settings_draft.language != self.config.language;
        self.config.language = self.settings_draft.language.clone();
        let theme_changed = self.settings_draft.dark != self.config.dark;
        self.config.dark = self.settings_draft.dark;
        self.settings_open = false;
        self.settings_error = None;
        self.persist();
        if theme_changed {
            theme::apply(ctx, self.config.dark);
            self.palette = Palette::new(self.config.dark);
            self.applied_dark = Some(self.config.dark);
        }
        if lang_changed {
            self.toast(
                ToastKind::Success,
                "Language changed. Some elements may require restart.",
            );
        } else {
            self.toast(
                ToastKind::Success,
                crate::lang::tr(&self.config, "settings_saved"),
            );
        }

        // Если ключ изменился, а выбран CurseForge — сразу обновляем выдачу
        // (в том числе чтобы показать ошибку, если ключ стёрли).
        if key_changed && self.config.source == Source::CurseForge {
            self.start_search(ctx);
        }
    }

    // -----------------------------------------------------------------------
    // Верхняя панель
    // -----------------------------------------------------------------------

    fn top_bar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let mut start_search = false;
        let mut save = false;
        let mut open_settings = false;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Modfetch").size(20.0).strong().color(p.text));
            ui.add_space(2.0);
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .size(11.5)
                    .color(p.faint),
            );
            rtl_row(ui, |ui| {
                if ghost_button(ui, &p, crate::lang::tr(&self.config, "installed"))
                    .on_hover_text(crate::lang::tr(&self.config, "mods_list_hint"))
                    .clicked()
                {
                    self.installed_mods_open = true;
                }
                if ghost_button(ui, &p, crate::lang::tr(&self.config, "profiles"))
                    .on_hover_text(crate::lang::tr(&self.config, "profiles_hint"))
                    .clicked()
                {
                    self.profiles_open = true;
                }
                if ghost_button(ui, &p, crate::lang::tr(&self.config, "settings"))
                    .on_hover_text(crate::lang::tr(&self.config, "settings_hint"))
                    .clicked()
                {
                    open_settings = true;
                }
                for source in [Source::CurseForge, Source::Modrinth] {
                    let selected = self.config.source == source;
                    if seg_button(ui, &p, source.label(), selected).clicked() && !selected {
                        self.config.source = source;
                        save = true;
                        start_search = true;
                    }
                }
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "source"))
                        .size(12.0)
                        .color(p.faint),
                );

                ui.add_space(12.0);

                // Тип контента: моды, ресурс-паки, шейдеры и т.д.
                let mut ct = self.config.content_type;
                ComboBox::from_id_salt("content_type_combo")
                    .width(130.0)
                    .selected_text(match ct {
                        ContentType::Mod => crate::lang::tr(&self.config, "ct_mod"),
                        ContentType::ResourcePack => {
                            crate::lang::tr(&self.config, "ct_resourcepack")
                        }
                        ContentType::Shader => crate::lang::tr(&self.config, "ct_shader"),
                        ContentType::DataPack => crate::lang::tr(&self.config, "ct_datapack"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut ct,
                            ContentType::Mod,
                            crate::lang::tr(&self.config, "ct_mod"),
                        );
                        ui.selectable_value(
                            &mut ct,
                            ContentType::ResourcePack,
                            crate::lang::tr(&self.config, "ct_resourcepack"),
                        );
                        ui.selectable_value(
                            &mut ct,
                            ContentType::Shader,
                            crate::lang::tr(&self.config, "ct_shader"),
                        );
                        ui.selectable_value(
                            &mut ct,
                            ContentType::DataPack,
                            crate::lang::tr(&self.config, "ct_datapack"),
                        );
                    });
                if ct != self.config.content_type {
                    self.config.content_type = ct;
                    if !ct.has_loaders() {
                        self.config.loader = Loader::Any;
                    }
                    save = true;
                    start_search = true;
                }
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "type"))
                        .size(12.0)
                        .color(p.faint),
                );
            });
        });

        ui.add_space(10.0);

        // Строка поиска
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let edit_w = (ui.available_width() - 100.0 - gap).max(140.0);
            let response = ui.add_sized(
                [edit_w, 38.0],
                TextEdit::singleline(&mut self.query_text)
                    .hint_text(crate::lang::tr(&self.config, "search_hint"))
                    .margin(Margin::symmetric(12, 9)),
            );
            if (response.has_focus() || response.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter))
            {
                start_search = true;
            }
            if primary_button_sized(
                ui,
                &p,
                crate::lang::tr(&self.config, "search"),
                Vec2::new(100.0, 38.0),
            )
            .clicked()
            {
                start_search = true;
            }
        });

        // История поиска
        if !self.config.search_history.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "history"))
                        .size(11.5)
                        .color(p.faint),
                );
                for q in self.config.search_history.iter().take(5) {
                    if ghost_button(ui, &p, q).clicked() {
                        self.query_text = q.clone();
                        start_search = true;
                    }
                }
            });
            ui.add_space(4.0);
        }

        ui.add_space(8.0);

        // Фильтры
        ui.horizontal(|ui| {
            ui.add_sized(
                [0.0, 30.0],
                Label::new(
                    RichText::new(crate::lang::tr(&self.config, "version"))
                        .size(12.5)
                        .color(p.muted),
                ),
            );
            let any_hint = crate::lang::tr(&self.config, "any").to_string();
            let version_resp = ui.add_sized(
                [104.0, 30.0],
                TextEdit::singleline(&mut self.config.game_version)
                    .hint_text(&any_hint)
                    .margin(Margin::symmetric(8, 6)),
            );
            let enter = (version_resp.has_focus() || version_resp.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter));
            let version_typed = self.config.game_version.trim() != self.last_searched_version;
            if version_typed && (enter || version_resp.lost_focus()) {
                save = true;
                start_search = true;
            }
            version_resp.on_hover_text(crate::lang::tr(&self.config, "version_hint"));

            if self.config.content_type.has_loaders() {
                ui.add_space(6.0);
                ui.add_sized(
                    [0.0, 30.0],
                    Label::new(
                        RichText::new(crate::lang::tr(&self.config, "loader"))
                            .size(12.5)
                            .color(p.muted),
                    ),
                );
                let mut loader = self.config.loader;
                let loader_combo = ComboBox::from_id_salt("loader_combo")
                    .width(112.0)
                    .selected_text(match loader {
                        Loader::Any => crate::lang::tr(&self.config, "loader_any"),
                        Loader::Fabric => crate::lang::tr(&self.config, "loader_fabric"),
                        Loader::Forge => crate::lang::tr(&self.config, "loader_forge"),
                        Loader::NeoForge => crate::lang::tr(&self.config, "loader_neoforge"),
                        Loader::Quilt => crate::lang::tr(&self.config, "loader_quilt"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut loader,
                            Loader::Any,
                            crate::lang::tr(&self.config, "loader_any"),
                        );
                        ui.selectable_value(
                            &mut loader,
                            Loader::Fabric,
                            crate::lang::tr(&self.config, "loader_fabric"),
                        );
                        ui.selectable_value(
                            &mut loader,
                            Loader::Forge,
                            crate::lang::tr(&self.config, "loader_forge"),
                        );
                        ui.selectable_value(
                            &mut loader,
                            Loader::NeoForge,
                            crate::lang::tr(&self.config, "loader_neoforge"),
                        );
                        ui.selectable_value(
                            &mut loader,
                            Loader::Quilt,
                            crate::lang::tr(&self.config, "loader_quilt"),
                        );
                    });
                loader_combo
                    .response
                    .on_hover_text(crate::lang::tr(&self.config, "loader_hint"));
                if loader != self.config.loader {
                    self.config.loader = loader;
                    save = true;
                    start_search = true;
                }
            }

            ui.add_space(6.0);
            ui.add_sized(
                [0.0, 30.0],
                Label::new(
                    RichText::new(crate::lang::tr(&self.config, "sort"))
                        .size(12.5)
                        .color(p.muted),
                ),
            );
            let mut sort = self.config.sort;
            ComboBox::from_id_salt("sort_combo")
                .width(196.0)
                .selected_text(match sort {
                    Sort::Relevance => crate::lang::tr(&self.config, "sort_relevance"),
                    Sort::Downloads => crate::lang::tr(&self.config, "sort_downloads"),
                    Sort::Updated => crate::lang::tr(&self.config, "sort_updated"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut sort,
                        Sort::Relevance,
                        crate::lang::tr(&self.config, "sort_relevance"),
                    );
                    ui.selectable_value(
                        &mut sort,
                        Sort::Downloads,
                        crate::lang::tr(&self.config, "sort_downloads"),
                    );
                    ui.selectable_value(
                        &mut sort,
                        Sort::Updated,
                        crate::lang::tr(&self.config, "sort_updated"),
                    );
                });
            if sort != self.config.sort {
                self.config.sort = sort;
                save = true;
                start_search = true;
            }

            // Фильтр по категории/тегу (клиентский, по результатам).
            let mut cats: Vec<String> = self
                .results
                .iter()
                .flat_map(|m| m.categories.clone())
                .collect();
            cats.sort();
            cats.dedup();
            if !cats.is_empty() {
                ui.add_space(6.0);
                ui.add_sized(
                    [0.0, 30.0],
                    Label::new(
                        RichText::new(crate::lang::tr(&self.config, "category"))
                            .size(12.5)
                            .color(p.muted),
                    ),
                );
                ComboBox::from_id_salt("category_combo")
                    .width(140.0)
                    .selected_text(if self.category_filter.is_empty() {
                        crate::lang::tr(&self.config, "all").to_string()
                    } else {
                        self.category_filter.clone()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.category_filter,
                            String::new(),
                            crate::lang::tr(&self.config, "all"),
                        );
                        for c in &cats {
                            ui.selectable_value(&mut self.category_filter, c.clone(), c.clone());
                        }
                    });
            }

            let has_filters = !self.query_text.trim().is_empty()
                || !self.config.game_version.trim().is_empty()
                || self.config.loader != Loader::Any
                || self.config.sort != Sort::Relevance;
            if has_filters {
                ui.add_space(6.0);
                if ghost_button(ui, &p, crate::lang::tr(&self.config, "reset"))
                    .on_hover_text(crate::lang::tr(&self.config, "clear_filters"))
                    .clicked()
                {
                    self.reset_filters();
                    save = true;
                    start_search = true;
                }
            }
            // Фильтр избранных.
            ui.add_space(6.0);
            let show_fav = self.show_favorites_only;
            let fav_label = if show_fav {
                format!("★ {}", crate::lang::tr(&self.config, "favorites"))
            } else {
                format!("☆ {}", crate::lang::tr(&self.config, "favorites"))
            };
            if ghost_button(ui, &p, &fav_label).clicked() {
                self.show_favorites_only = !self.show_favorites_only;
            }
        });

        ui.add_space(8.0);
        ui.separator();

        if save {
            self.persist();
        }
        if open_settings {
            self.open_settings();
        }
        if start_search {
            self.start_search(ui.ctx());
        }
    }

    // -----------------------------------------------------------------------
    // Центральная область: результаты
    // -----------------------------------------------------------------------

    fn central(&mut self, ui: &mut Ui) {
        let p = self.palette;

        if self.loading_search && self.results.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.22).max(24.0));
                ui.add(Spinner::new().size(30.0).color(p.muted));
                ui.add_space(10.0);
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "searching"))
                        .size(14.0)
                        .color(p.muted),
                );
            });
            return;
        }

        if let Some(err) = self.search_error.clone() {
            let key_missing = err == api::CF_KEY_MISSING
                || (self.config.source == Source::CurseForge
                    && self.config.curseforge_api_key.trim().is_empty());
            let mut retry = false;
            let mut open_settings = false;
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.18).max(20.0));
                let title = if key_missing {
                    crate::lang::tr(&self.config, "need_cf_key_title")
                } else {
                    crate::lang::tr(&self.config, "failed_load")
                };
                ui.label(RichText::new(title).size(18.0).strong().color(p.text));
                ui.add_space(6.0);
                let max_w = ui.available_width().min(520.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(max_w, 0.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        ui.set_width(max_w);
                        ui.add(Label::new(RichText::new(&err).size(13.5).color(p.muted)).wrap());
                    },
                );
                ui.add_space(14.0);
                let labels: &[&str] = if key_missing {
                    &[
                        crate::lang::tr(&self.config, "open_settings"),
                        crate::lang::tr(&self.config, "retry"),
                    ]
                } else {
                    &[
                        crate::lang::tr(&self.config, "retry"),
                        crate::lang::tr(&self.config, "settings"),
                    ]
                };
                centered_row(ui, row_width(ui, labels), |ui| {
                    if key_missing {
                        if primary_button(ui, &p, crate::lang::tr(&self.config, "open_settings"))
                            .clicked()
                        {
                            open_settings = true;
                        }
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "retry")).clicked() {
                            retry = true;
                        }
                    } else {
                        if primary_button(ui, &p, crate::lang::tr(&self.config, "retry")).clicked()
                        {
                            retry = true;
                        }
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "settings")).clicked()
                        {
                            open_settings = true;
                        }
                    }
                });
            });
            if retry {
                self.start_search(ui.ctx());
            }
            if open_settings {
                self.open_settings();
            }
            return;
        }

        if !self.loading_search && self.results.is_empty() {
            let mut reset = false;
            let any_filter = !self.query_text.trim().is_empty()
                || !self.config.game_version.trim().is_empty()
                || self.config.loader != Loader::Any;
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.2).max(20.0));
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "not_found"))
                        .size(18.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "try_change"))
                        .size(13.5)
                        .color(p.muted),
                );
                if any_filter {
                    ui.add_space(14.0);
                    if primary_button(ui, &p, crate::lang::tr(&self.config, "reset_filters"))
                        .clicked()
                    {
                        reset = true;
                    }
                }
            });
            if reset {
                self.reset_filters();
                self.persist();
                self.start_search(ui.ctx());
            }
            return;
        }

        // Заголовок списка
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    crate::lang::tr(&self.config, "found"),
                    self.total
                ))
                .size(12.5)
                .color(p.muted),
            );
            if self.loading_search {
                ui.add(Spinner::new().size(12.0).color(p.muted));
            }
        });
        ui.add_space(6.0);

        let mut open_item: Option<ModSummary> = None;
        let mut open_page: Option<String> = None;
        let mut load_more = false;
        let mut toggle_favorite: Option<ModSummary> = None;

        // Фильтр избранных.
        let show_fav = self.show_favorites_only;
        let cat_filter = self.category_filter.clone();
        let display_results: Vec<&ModSummary> = self
            .results
            .iter()
            .filter(|m| {
                if show_fav {
                    let key = format!("{}:{}", m.source.label(), m.id);
                    if !self.config.favorites.contains(&key) {
                        return false;
                    }
                }
                !(!cat_filter.is_empty() && !m.categories.iter().any(|c| c == &cat_filter))
            })
            .collect();

        let display_len = display_results.len();
        ScrollArea::vertical()
            .id_salt(("results", self.result_generation))
            .auto_shrink([false, false])
            .show_rows(ui, 150.0, display_len, |ui, range| {
                let show_footer = range.end >= display_len;
                for i in range {
                    let item = display_results[i];
                    let fav_key = format!("{}:{}", item.source.label(), item.id);
                    let is_fav = self.config.favorites.contains(&fav_key);
                    match mod_card(ui, &p, item, is_fav, &self.config) {
                        Some(CardAction::OpenFiles) => open_item = Some(item.clone()),
                        Some(CardAction::OpenPage) => open_page = Some(item.page_url.clone()),
                        Some(CardAction::ToggleFavorite) => toggle_favorite = Some(item.clone()),
                        None => {}
                    }
                    ui.add_space(4.0);
                }
                if show_footer {
                    if self.results.len() < self.total {
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            if self.loading_more {
                                ui.add(Spinner::new().size(18.0).color(p.muted));
                                ui.label(
                                    RichText::new(crate::lang::tr(&self.config, "loading_more"))
                                        .size(12.0)
                                        .color(p.muted),
                                );
                            } else if ghost_button(
                                ui,
                                &p,
                                crate::lang::tr(&self.config, "show_more"),
                            )
                            .clicked()
                            {
                                load_more = true;
                            }
                        });
                    } else if !self.results.is_empty() {
                        ui.add_space(8.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({})",
                                    crate::lang::tr(&self.config, "show_all_results"),
                                    self.results.len()
                                ))
                                .size(11.5)
                                .color(p.faint),
                            );
                        });
                    }
                    ui.add_space(8.0);
                }
            });

        if let Some(item) = open_item {
            self.open_files(ui.ctx(), &item);
        }
        if let Some(url) = open_page {
            if !util::open_url(&url) {
                self.toast(
                    ToastKind::Error,
                    crate::lang::tr(&self.config, "failed_open_browser").to_string(),
                );
            }
        }
        if let Some(item) = toggle_favorite {
            let key = format!("{}:{}", item.source.label(), item.id);
            if self.config.favorites.contains(&key) {
                self.config.favorites.retain(|f| f != &key);
            } else {
                self.config.favorites.push(key);
            }
            self.persist();
        }
        if load_more {
            self.load_more(ui.ctx());
        }
    }

    // -----------------------------------------------------------------------
    // Модальное окно выбора файла
    // -----------------------------------------------------------------------

    fn files_modal_ui(&mut self, ctx: &Context) {
        let Some(modal) = self.files_modal.take() else {
            return;
        };
        let p = self.palette;
        let lang = self.config.language.clone();
        let has_filter = !modal.restrict_version.is_empty() || modal.restrict_loader != Loader::Any;
        let active_names: HashSet<String> = self
            .active_downloads
            .values()
            .map(|download| download.filename.clone())
            .collect();

        let mut close = false;
        let mut reload: Option<bool> = None;
        let mut download: Option<(String, String, Vec<FileHash>, Vec<Dependency>)> = None;
        let mut open_url: Option<String> = None;
        let mut open_settings = false;

        let response = egui::Modal::new(Id::new("files_modal"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(ui.available_width().clamp(400.0, 660.0));

                // Заголовок
                ui.horizontal_top(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let btn_w = 90.0;
                    let left_w = (ui.available_width() - btn_w - gap).max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(left_w);
                            ui.add(
                                Label::new(
                                    RichText::new(&modal.title)
                                        .size(19.0)
                                        .strong()
                                        .color(p.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&modal.title);
                            ui.label(
                                RichText::new(format!("{} · выбор файла", modal.source.label()))
                                    .size(12.5)
                                    .color(p.muted),
                            );
                            if !modal.author.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        crate::lang::tr_code(&lang, "author"),
                                        modal.author
                                    ))
                                    .size(12.0)
                                    .color(p.muted),
                                );
                            }
                            if !modal.description.is_empty() {
                                ui.add_space(4.0);
                                ui.add(
                                    Label::new(
                                        RichText::new(util::shorten(&modal.description, 200))
                                            .size(12.5)
                                            .color(p.muted),
                                    )
                                    .wrap(),
                                );
                            }
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(btn_w, 0.0),
                        Layout::top_down(Align::RIGHT),
                        |ui| {
                            ui.set_width(btn_w);
                            if ghost_button(ui, &p, crate::lang::tr(&self.config, "close"))
                                .clicked()
                            {
                                close = true;
                            }
                        },
                    );
                });

                ui.add_space(10.0);

                // Строка фильтра
                ui.horizontal_wrapped(|ui| {
                    let mut parts: Vec<String> = Vec::new();
                    if modal.show_all || !has_filter {
                        parts.push(crate::lang::tr(&self.config, "all_versions").to_string());
                    } else {
                        if !modal.restrict_version.is_empty() {
                            parts.push(format!(
                                "{} {}",
                                crate::lang::tr_code(&lang, "version_label"),
                                modal.restrict_version
                            ));
                        }
                        if modal.restrict_loader != Loader::Any {
                            parts.push(modal.restrict_loader.label().to_string());
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            crate::lang::tr_code(&lang, "filter"),
                            parts.join(" · ")
                        ))
                        .size(12.5)
                        .color(p.muted),
                    );
                    if has_filter {
                        let mut show_all = modal.show_all;
                        if ui
                            .checkbox(
                                &mut show_all,
                                RichText::new(crate::lang::tr(&self.config, "show_all_versions"))
                                    .size(12.5)
                                    .color(p.muted),
                            )
                            .changed()
                        {
                            reload = Some(show_all);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                match &modal.state {
                    FilesState::Loading => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(60.0);
                            ui.add(Spinner::new().size(26.0).color(p.muted));
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(crate::lang::tr(&self.config, "loading_files"))
                                    .size(13.0)
                                    .color(p.muted),
                            );
                            ui.add_space(60.0);
                        });
                    }
                    FilesState::Error(err) => {
                        let key_missing = *err == api::CF_KEY_MISSING;
                        ui.vertical_centered(|ui| {
                            ui.add_space(36.0);
                            ui.label(
                                RichText::new(crate::lang::tr(&self.config, "failed_get_files"))
                                    .size(15.0)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.add_space(4.0);
                            let max_w = ui.available_width().min(520.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(max_w, 0.0),
                                Layout::top_down(Align::Center),
                                |ui| {
                                    ui.set_width(max_w);
                                    ui.add(
                                        Label::new(RichText::new(err).size(13.0).color(p.muted))
                                            .wrap(),
                                    );
                                },
                            );
                            ui.add_space(12.0);
                            let labels: &[&str] = if key_missing {
                                &[
                                    crate::lang::tr(&self.config, "open_settings"),
                                    crate::lang::tr(&self.config, "open_mod_page"),
                                ]
                            } else {
                                &[
                                    crate::lang::tr(&self.config, "retry"),
                                    crate::lang::tr(&self.config, "open_mod_page"),
                                ]
                            };
                            centered_row(ui, row_width(ui, labels), |ui| {
                                if key_missing {
                                    if primary_button(
                                        ui,
                                        &p,
                                        crate::lang::tr(&self.config, "open_settings"),
                                    )
                                    .clicked()
                                    {
                                        open_settings = true;
                                    }
                                } else if primary_button(
                                    ui,
                                    &p,
                                    crate::lang::tr(&self.config, "retry"),
                                )
                                .clicked()
                                {
                                    reload = Some(modal.show_all);
                                }
                                if ghost_button(
                                    ui,
                                    &p,
                                    crate::lang::tr(&self.config, "open_mod_page"),
                                )
                                .clicked()
                                {
                                    open_url = Some(modal.page_url.clone());
                                }
                            });
                            ui.add_space(36.0);
                        });
                    }
                    FilesState::Ready(files) if files.is_empty() => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(36.0);
                            ui.label(
                                RichText::new(crate::lang::tr(&self.config, "no_matching_files"))
                                    .size(15.0)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(crate::lang::tr(&self.config, "no_files_for_filter"))
                                    .size(13.0)
                                    .color(p.muted),
                            );
                            ui.add_space(12.0);
                            let can_show_all = has_filter && !modal.show_all;
                            let labels: &[&str] = if can_show_all {
                                &[
                                    crate::lang::tr(&self.config, "show_all_versions"),
                                    crate::lang::tr(&self.config, "open_mod_page"),
                                ]
                            } else {
                                &[crate::lang::tr(&self.config, "open_mod_page")]
                            };
                            centered_row(ui, row_width(ui, labels), |ui| {
                                if can_show_all
                                    && primary_button(
                                        ui,
                                        &p,
                                        crate::lang::tr(&self.config, "show_all_versions"),
                                    )
                                    .clicked()
                                {
                                    reload = Some(true);
                                }
                                if ghost_button(
                                    ui,
                                    &p,
                                    crate::lang::tr(&self.config, "open_mod_page"),
                                )
                                .clicked()
                                {
                                    open_url = Some(modal.page_url.clone());
                                }
                            });
                            ui.add_space(36.0);
                        });
                    }
                    FilesState::Ready(files) => {
                        let count_text = if files.len() == 1 {
                            "1 файл".to_string()
                        } else {
                            format!("{} файлов", files.len())
                        };
                        ui.label(RichText::new(count_text).size(12.0).color(p.faint));
                        ui.add_space(6.0);

                        ScrollArea::vertical()
                            .id_salt(("files_list", modal.seq))
                            .max_height(400.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for file in files {
                                    let is_downloading =
                                        modal.downloading.contains_key(&file.filename)
                                            || active_names.contains(&file.filename);
                                    let is_downloaded = modal.downloaded.contains(&file.filename);
                                    let mut want_download = false;
                                    let mut want_open_page = false;

                                    Frame::new()
                                        .fill(p.panel_alt)
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            let total_w = ui.available_width();
                                            let gap = ui.spacing().item_spacing.x;
                                            let btn_w = 160.0;
                                            let left_w = (total_w - btn_w - gap).max(140.0);

                                            ui.horizontal_top(|ui| {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(left_w, 0.0),
                                                    Layout::top_down(Align::LEFT),
                                                    |ui| {
                                                        ui.set_width(left_w);
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 4.0);
                                                            ui.add(
                                                                Label::new(
                                                                    RichText::new(&file.filename)
                                                                        .size(14.0)
                                                                        .strong()
                                                                        .color(p.text),
                                                                )
                                                                .wrap(),
                                                            );
                                                            if is_downloaded {
                                                                ui.label(
                                                                    RichText::new(crate::lang::tr(
                                                                        &self.config,
                                                                        "saved",
                                                                    ))
                                                                    .size(11.5)
                                                                    .color(p.success),
                                                                );
                                                            }
                                                        });
                                                        if file.title != file.filename
                                                            && !file.title.trim().is_empty()
                                                        {
                                                            ui.add(
                                                                Label::new(
                                                                    RichText::new(&file.title)
                                                                        .size(12.0)
                                                                        .color(p.muted),
                                                                )
                                                                .wrap(),
                                                            );
                                                        }
                                                        ui.add_space(6.0);
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 4.0);
                                                            release_badge(
                                                                ui,
                                                                &p,
                                                                file.release_type,
                                                                &lang,
                                                            );
                                                            let max_versions = 4;
                                                            for version in file
                                                                .game_versions
                                                                .iter()
                                                                .take(max_versions)
                                                            {
                                                                chip(ui, &p, version);
                                                            }
                                                            if file.game_versions.len()
                                                                > max_versions
                                                            {
                                                                chip(
                                                                    ui,
                                                                    &p,
                                                                    &format!(
                                                                        "+{}",
                                                                        file.game_versions.len()
                                                                            - max_versions
                                                                    ),
                                                                );
                                                            }
                                                            for loader in &file.loaders {
                                                                chip(
                                                                    ui,
                                                                    &p,
                                                                    &category_label(loader),
                                                                );
                                                            }
                                                        });
                                                        ui.add_space(4.0);
                                                        let size_text = match file.size {
                                                            Some(size) => util::human_size_lang(
                                                                size,
                                                                &self.config.language,
                                                            ),
                                                            None => crate::lang::tr(
                                                                &self.config,
                                                                "no_size",
                                                            )
                                                            .to_string(),
                                                        };
                                                        let downloads_text = if file.downloads > 0 {
                                                            format!(
                                                                "{} {}",
                                                                util::human_count_lang(
                                                                    file.downloads,
                                                                    &self.config.language
                                                                ),
                                                                crate::lang::tr(
                                                                    &self.config,
                                                                    "downloads"
                                                                )
                                                            )
                                                        } else {
                                                            crate::lang::tr(
                                                                &self.config,
                                                                "no_downloads",
                                                            )
                                                            .to_string()
                                                        };
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{size_text} · {downloads_text}"
                                                            ))
                                                            .size(11.5)
                                                            .color(p.faint),
                                                        );
                                                    },
                                                );

                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(btn_w, 0.0),
                                                    Layout::top_down(Align::RIGHT),
                                                    |ui| {
                                                        ui.set_width(btn_w);
                                                        if is_downloading {
                                                            ui.horizontal(|ui| {
                                                                ui.add(
                                                                    Spinner::new()
                                                                        .size(13.0)
                                                                        .color(p.muted),
                                                                );
                                                                ui.label(
                                                                    RichText::new(crate::lang::tr(
                                                                        &self.config,
                                                                        "downloading_status",
                                                                    ))
                                                                    .size(12.5)
                                                                    .color(p.muted),
                                                                );
                                                            });
                                                        } else if file.url.is_some() {
                                                            let label = if is_downloaded {
                                                                crate::lang::tr_code(
                                                                    &lang,
                                                                    "download_again",
                                                                )
                                                            } else {
                                                                crate::lang::tr_code(
                                                                    &lang, "download",
                                                                )
                                                            };
                                                            let clicked = if is_downloaded {
                                                                ghost_button(ui, &p, label)
                                                                    .clicked()
                                                            } else {
                                                                primary_button(ui, &p, label)
                                                                    .clicked()
                                                            };
                                                            if clicked {
                                                                want_download = true;
                                                            }
                                                        } else {
                                                            if ghost_button(
                                                                ui,
                                                                &p,
                                                                crate::lang::tr_code(
                                                                    &lang,
                                                                    "open_page",
                                                                ),
                                                            )
                                                            .on_hover_text(crate::lang::tr_code(
                                                                &lang,
                                                                "open_page_restricted",
                                                            ))
                                                            .clicked()
                                                            {
                                                                want_open_page = true;
                                                            }
                                                            ui.add_space(4.0);
                                                            ui.label(
                                                                RichText::new(crate::lang::tr(
                                                                    &self.config,
                                                                    "only_on_site",
                                                                ))
                                                                .size(11.0)
                                                                .color(p.faint),
                                                            );
                                                        }
                                                    },
                                                );
                                            });
                                        });

                                    if want_download {
                                        if let Some(url) = &file.url {
                                            download = Some((
                                                file.filename.clone(),
                                                url.clone(),
                                                file.hashes.clone(),
                                                file.dependencies.clone(),
                                            ));
                                        }
                                    }
                                    if want_open_page {
                                        open_url = Some(modal.page_url.clone());
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                    }
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    let download_dir = util::display_path(
                        &self
                            .config
                            .resolved_download_dir_for(self.config.content_type),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            crate::lang::tr(&self.config, "files_saved_in"),
                            download_dir
                        ))
                        .size(11.5)
                        .color(p.faint),
                    );
                    if self_cf_restricted_hint(&modal) {
                        ui.label(
                            RichText::new("· файлы без прямой ссылки открываются на сайте")
                                .size(11.5)
                                .color(p.faint),
                        );
                    }
                });
            });

        if response.backdrop_response.clicked() {
            close = true;
        }
        if !response.any_popup_open
            && !self.settings_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            close = true;
        }

        if close {
            self.files_modal = None;
            return;
        }
        let restrict_version = modal.restrict_version.clone();
        let restrict_loader = modal.restrict_loader;
        self.files_modal = Some(modal);

        if let Some(show_all) = reload {
            self.request_files(ctx, show_all);
        }
        if let Some((filename, url, hashes, deps)) = download {
            // Проверяем размер файла.
            let file_size = self
                .files_modal
                .as_ref()
                .and_then(|m| {
                    if let FilesState::Ready(files) = &m.state {
                        files
                            .iter()
                            .find(|f| f.filename == filename)
                            .map(|f| f.size)
                    } else {
                        None
                    }
                })
                .flatten();
            let is_large = file_size
                .map(|s| s > api::MAX_DOWNLOAD_BYTES)
                .unwrap_or(false);
            if is_large && !self.config.allow_large_files {
                self.pending_large_download = Some((
                    filename,
                    url,
                    hashes,
                    deps,
                    restrict_version.clone(),
                    restrict_loader,
                ));
            } else {
                self.start_download(
                    ctx,
                    filename,
                    url,
                    hashes,
                    deps,
                    restrict_version,
                    restrict_loader,
                );
            }
        }
        if let Some(url) = open_url {
            if !util::open_url(&url) {
                self.toast(
                    ToastKind::Error,
                    crate::lang::tr(&self.config, "failed_open_browser").to_string(),
                );
            }
        }
        if open_settings {
            self.open_settings();
        }
    }

    // -----------------------------------------------------------------------
    // Модальное окно подтверждения большого файла
    // -----------------------------------------------------------------------

    fn large_file_modal_ui(&mut self, ctx: &Context) {
        let Some((filename, url, hashes, deps, version, loader)) =
            self.pending_large_download.clone()
        else {
            return;
        };
        let p = self.palette;
        let lang = self.config.language.clone();
        let mut confirm = false;
        let mut cancel = false;
        let mut always_allow = self.config.allow_large_files;

        let response = egui::Modal::new(Id::new("large_file_modal"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(460.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "large_file"))
                            .size(19.0)
                            .strong()
                            .color(p.text),
                    );
                    rtl_row(ui, |ui| {
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "close")).clicked() {
                            cancel = true;
                        }
                    });
                });
                ui.add_space(10.0);

                ui.label(
                    RichText::new(
                        crate::lang::tr_code(&lang, "large_file_question")
                            .replace("{filename}", &filename),
                    )
                    .size(14.0)
                    .color(p.text),
                );
                ui.add_space(12.0);

                ui.checkbox(
                    &mut always_allow,
                    RichText::new(crate::lang::tr(&self.config, "always_allow_large"))
                        .size(12.5)
                        .color(p.muted),
                );
                ui.add_space(12.0);

                rtl_row(ui, |ui| {
                    if primary_button(ui, &p, crate::lang::tr_code(&lang, "download")).clicked() {
                        confirm = true;
                    }
                    if ghost_button(ui, &p, crate::lang::tr(&self.config, "cancel")).clicked() {
                        cancel = true;
                    }
                });
            });

        if response.backdrop_response.clicked() {
            cancel = true;
        }
        if !response.any_popup_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }

        if confirm {
            self.config.allow_large_files = always_allow;
            if always_allow {
                self.persist();
            }
            self.pending_large_download = None;
            self.start_download(ctx, filename, url, hashes, deps, version, loader);
        } else if cancel {
            self.pending_large_download = None;
        }
    }

    // -----------------------------------------------------------------------
    // Модальное окно профилей
    // -----------------------------------------------------------------------

    fn profiles_modal_ui(&mut self, ctx: &Context) {
        if !self.profiles_open {
            return;
        }
        let p = self.palette;
        let mut close = false;
        let mut new_profile_name = String::new();
        let mut save_current = false;
        let mut delete_idx: Option<usize> = None;

        let response = egui::Modal::new(Id::new("profiles_modal"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(460.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "profiles_title"))
                            .size(19.0)
                            .strong()
                            .color(p.text),
                    );
                    rtl_row(ui, |ui| {
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "close")).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(10.0);

                // Сохранить текущие избранные как профиль.
                ui.label(
                    RichText::new(crate::lang::tr(&self.config, "save_current_favs"))
                        .size(13.0)
                        .color(p.text),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [260.0, 30.0],
                        TextEdit::singleline(&mut new_profile_name)
                            .hint_text(crate::lang::tr(&self.config, "profile_name"))
                            .margin(Margin::symmetric(8, 6)),
                    );
                    if primary_button(ui, &p, crate::lang::tr(&self.config, "save")).clicked()
                        && !new_profile_name.trim().is_empty()
                    {
                        save_current = true;
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                if self.config.profiles.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "no_profiles"))
                                .size(13.0)
                                .color(p.muted),
                        );
                        ui.add_space(20.0);
                    });
                } else {
                    for (idx, (name, mods)) in self.config.profiles.clone().iter().enumerate() {
                        Frame::new()
                            .fill(p.panel_alt)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(name).size(14.0).strong().color(p.text));
                                    ui.label(
                                        RichText::new(format!("({} модов)", mods.len()))
                                            .size(11.5)
                                            .color(p.faint),
                                    );
                                    rtl_row(ui, |ui| {
                                        if ghost_button(
                                            ui,
                                            &p,
                                            crate::lang::tr(&self.config, "delete"),
                                        )
                                        .clicked()
                                        {
                                            delete_idx = Some(idx);
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ghost_button(ui, &p, "Экспорт избранного").clicked() {
                        let dir = self.config.resolved_download_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let path = dir.join("modfetch_favorites.json");
                        if let Ok(json) = serde_json::to_string_pretty(&self.config.favorites) {
                            if std::fs::write(&path, json).is_ok() {
                                self.toast(ToastKind::Success, "Экспортировано");
                            }
                        }
                    }
                    if ghost_button(ui, &p, "Импорт избранного").clicked() {
                        let dir = self.config.resolved_download_dir();
                        let path = dir.join("modfetch_favorites.json");
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            if let Ok(list) = serde_json::from_str::<Vec<String>>(&text) {
                                for f in list {
                                    if !self.config.favorites.contains(&f) {
                                        self.config.favorites.push(f);
                                    }
                                }
                                self.persist();
                                self.toast(ToastKind::Success, "Импортировано");
                            }
                        }
                    }
                });
            });

        if response.backdrop_response.clicked() {
            close = true;
        }
        if !response.any_popup_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }

        if save_current {
            let name = new_profile_name.trim().to_string();
            if !name.is_empty() {
                self.config
                    .profiles
                    .push((name, self.config.favorites.clone()));
                self.persist();
                self.toast(
                    ToastKind::Success,
                    crate::lang::tr(&self.config, "profile_saved"),
                );
            }
        }
        if let Some(idx) = delete_idx {
            if idx < self.config.profiles.len() {
                self.config.profiles.remove(idx);
                self.persist();
                self.toast(
                    ToastKind::Success,
                    crate::lang::tr(&self.config, "profile_deleted"),
                );
            }
        }
        if close {
            self.profiles_open = false;
        }
    }

    // -----------------------------------------------------------------------
    // Модальное окно установленных модов
    // -----------------------------------------------------------------------

    fn installed_mods_modal_ui(&mut self, ctx: &Context) {
        if !self.installed_mods_open {
            return;
        }
        let p = self.palette;
        let dir = self.config.resolved_download_dir();
        let mods = api::list_installed_mods(&dir);
        let mut close = false;
        let mut delete_one: Option<String> = None;
        let mut delete_all = false;

        let response = egui::Modal::new(Id::new("installed_mods_modal"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(520.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "installed_mods"))
                            .size(19.0)
                            .strong()
                            .color(p.text),
                    );
                    rtl_row(ui, |ui| {
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "close")).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        crate::lang::tr(&self.config, "folder"),
                        util::display_path(&dir)
                    ))
                    .size(12.0)
                    .color(p.faint),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                if mods.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "no_mods"))
                                .size(14.0)
                                .color(p.muted),
                        );
                        ui.add_space(40.0);
                    });
                } else {
                    ui.label(
                        RichText::new(format!("{} файлов", mods.len()))
                            .size(12.0)
                            .color(p.faint),
                    );
                    ui.add_space(6.0);
                    ScrollArea::vertical()
                        .id_salt("installed_mods_list")
                        .max_height(400.0)
                        .show(ui, |ui| {
                            for name in &mods {
                                Frame::new()
                                    .fill(p.panel_alt)
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(name).size(13.0).color(p.text));
                                            rtl_row(ui, |ui| {
                                                if ghost_button(
                                                    ui,
                                                    &p,
                                                    crate::lang::tr(&self.config, "delete"),
                                                )
                                                .clicked()
                                                {
                                                    delete_one = Some(name.clone());
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        });
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [220.0, 26.0],
                        TextEdit::singleline(&mut self.installed_delete_mask)
                            .hint_text("маска (например sodium)"),
                    );
                    if !mods.is_empty()
                        && !self.installed_delete_mask.trim().is_empty()
                        && ghost_button(ui, &p, "Удалить по маске").clicked()
                    {
                        let m = self.installed_delete_mask.trim().to_lowercase();
                        let matches: Vec<String> = mods
                            .iter()
                            .filter(|n| n.to_lowercase().contains(&m))
                            .cloned()
                            .collect();
                        if !matches.is_empty() {
                            self.pending_delete_mask = Some(matches);
                        }
                    }
                });
                if !self.mod_updates.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("Найдено обновлений: {}", self.mod_updates.len()))
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    );
                    if primary_button(ui, &p, "Обновить все").clicked() {
                        for upd in self.mod_updates.clone() {
                            let filename = upd.new_file.filename.clone();
                            let url = upd.new_file.url.clone().unwrap_or_default();
                            if url.is_empty() {
                                continue;
                            }
                            self.pending_old_files
                                .insert(filename.clone(), upd.old_filename.clone());
                            self.start_download(
                                ctx,
                                filename,
                                url,
                                upd.new_file.hashes.clone(),
                                upd.new_file.dependencies.clone(),
                                upd.new_file
                                    .game_versions
                                    .first()
                                    .cloned()
                                    .unwrap_or_default(),
                                upd.new_file
                                    .loaders
                                    .first()
                                    .cloned()
                                    .map(|s| match s.as_str() {
                                        "fabric" => Loader::Fabric,
                                        "forge" => Loader::Forge,
                                        "neoforge" => Loader::NeoForge,
                                        "quilt" => Loader::Quilt,
                                        _ => Loader::Any,
                                    })
                                    .unwrap_or(Loader::Any),
                            );
                        }
                        self.mod_updates.clear();
                    }
                }

                ui.horizontal(|ui| {
                    if ghost_button(ui, &p, "Проверить обновления").clicked()
                        && !self.checking_updates
                    {
                        self.checking_updates = true;
                        self.mod_updates.clear();
                        self.update_seq += 1;
                        let seq = self.update_seq;
                        let dir = dir.clone();
                        let tx = self.tx.clone();
                        let ctx = ctx.clone();
                        thread::spawn(move || {
                            let result = api::modrinth::check_updates_for_dir(&dir);
                            let _ = tx.send(WorkerMsg::ModUpdates { seq, result });
                            ctx.request_repaint();
                        });
                    }
                    if self.checking_updates {
                        ui.add(Spinner::new().size(14.0).color(p.muted));
                    }
                    if !mods.is_empty()
                        && ghost_button(ui, &p, crate::lang::tr(&self.config, "delete_all"))
                            .clicked()
                    {
                        delete_all = true;
                    }
                    rtl_row(ui, |ui| {
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "open_folder"))
                            .clicked()
                        {
                            let _ = util::open_url(&format!("file://{}", dir.display()));
                        }
                    });
                });
            });

        if response.backdrop_response.clicked() {
            close = true;
        }
        if !response.any_popup_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if let Some(name) = delete_one {
            self.pending_delete_installed = Some(name);
        }
        if delete_all {
            self.pending_delete_all_installed = true;
        }
        if close {
            self.installed_mods_open = false;
        }
    }

    // -----------------------------------------------------------------------
    // Подтверждение удаления установленных файлов
    // -----------------------------------------------------------------------

    fn delete_installed_confirm_modal_ui(&mut self, ctx: &Context) {
        let single = self.pending_delete_installed.clone();
        let all = self.pending_delete_all_installed;
        let mask_files = self.pending_delete_mask.clone();
        if single.is_none() && !all && mask_files.is_none() {
            return;
        }
        let p = self.palette;
        let dir = self.config.resolved_download_dir();
        let mods = api::list_installed_mods(&dir);
        let mut confirm = false;
        let mut cancel = false;

        let title = if let Some(name) = &single {
            crate::lang::tr(&self.config, "delete_file_confirm").replace("{}", name)
        } else if let Some(files) = &mask_files {
            format!("Удалить {} файлов по маске?", files.len())
        } else {
            crate::lang::tr(&self.config, "delete_all_confirm")
                .replace("{}", &mods.len().to_string())
        };

        let response = egui::Modal::new(Id::new("delete_installed_confirm"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new(title).size(15.0).strong().color(p.text));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &p, crate::lang::tr(&self.config, "delete")).clicked() {
                        confirm = true;
                    }
                    if ghost_button(ui, &p, crate::lang::tr(&self.config, "cancel")).clicked() {
                        cancel = true;
                    }
                });
            });

        if response.backdrop_response.clicked() {
            cancel = true;
        }

        if confirm {
            if let Some(name) = single.clone() {
                match api::delete_installed_file(&dir, &name) {
                    Ok(()) => {
                        self.toast(ToastKind::Success, crate::lang::tr(&self.config, "deleted"))
                    }
                    Err(e) => self.toast(
                        ToastKind::Error,
                        crate::lang::tr(&self.config, "delete_failed").replace("{}", &e),
                    ),
                }
            } else if let Some(files) = mask_files.clone() {
                let mut failed = 0;
                for name in &files {
                    if api::delete_installed_file(&dir, name).is_err() {
                        failed += 1;
                    }
                }
                if failed == 0 {
                    self.toast(ToastKind::Success, crate::lang::tr(&self.config, "deleted"));
                } else {
                    self.toast(
                        ToastKind::Error,
                        crate::lang::tr(&self.config, "delete_failed")
                            .replace("{}", &format!("{} файлов", failed)),
                    );
                }
            } else if all {
                let mut failed = 0;
                for name in &mods {
                    if api::delete_installed_file(&dir, name).is_err() {
                        failed += 1;
                    }
                }
                if failed == 0 {
                    self.toast(ToastKind::Success, crate::lang::tr(&self.config, "deleted"));
                } else {
                    self.toast(
                        ToastKind::Error,
                        crate::lang::tr(&self.config, "delete_failed")
                            .replace("{}", &format!("{} файлов", failed)),
                    );
                }
            }
            self.pending_delete_installed = None;
            self.pending_delete_all_installed = false;
            self.pending_delete_mask = None;
        }
        if cancel {
            self.pending_delete_installed = None;
            self.pending_delete_all_installed = false;
            self.pending_delete_mask = None;
        }
    }

    // -----------------------------------------------------------------------
    // Модальное окно настроек
    // -----------------------------------------------------------------------

    fn settings_modal_ui(&mut self, ctx: &Context) {
        if !self.settings_open {
            return;
        }
        let p = self.palette;
        let lang = self.config.language.clone();
        let mut apply = false;
        let mut cancel = false;
        let mut open_key_page = false;

        let response = egui::Modal::new(Id::new("settings_modal"))
            .frame(modal_frame(&p))
            .backdrop_color(backdrop_color(&p))
            .show(ctx, |ui| {
                ui.set_width(520.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "settings_title"))
                            .size(19.0)
                            .strong()
                            .color(p.text),
                    );
                    rtl_row(ui, |ui| {
                        if ghost_button(ui, &p, crate::lang::tr(&self.config, "close")).clicked() {
                            cancel = true;
                        }
                    });
                });
                ui.add_space(12.0);

                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .max_height(400.0)
                    .show(ui, |ui| {
                        // Папка загрузок
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "download_dir"))
                                .size(13.0)
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        let width = ui.available_width();
                        ui.add_sized(
                            [width, 34.0],
                            TextEdit::singleline(&mut self.settings_draft.download_dir)
                                .hint_text("~/mods")
                                .margin(Margin::symmetric(10, 7)),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            Label::new(
                                RichText::new(crate::lang::tr(&self.config, "tilde_hint"))
                                    .size(11.5)
                                    .color(p.faint),
                            )
                            .wrap(),
                        );

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "other_folders"))
                                .size(12.5)
                                .color(p.muted),
                        );
                        ui.add_space(2.0);

                        let labels = [
                            (
                                crate::lang::tr(&self.config, "resource_packs"),
                                &mut self.settings_draft.download_dir_resourcepacks,
                                "~/resourcepacks",
                            ),
                            (
                                crate::lang::tr(&self.config, "shaders"),
                                &mut self.settings_draft.download_dir_shaders,
                                "~/shaders",
                            ),
                            (
                                crate::lang::tr(&self.config, "datapacks"),
                                &mut self.settings_draft.download_dir_datapacks,
                                "~/datapacks",
                            ),
                        ];
                        for (label, field, hint) in labels {
                            ui.label(RichText::new(label).size(12.0).color(p.text));
                            ui.add_space(2.0);
                            let w = ui.available_width();
                            ui.add_sized(
                                [w, 30.0],
                                TextEdit::singleline(field)
                                    .hint_text(hint)
                                    .margin(Margin::symmetric(10, 6)),
                            );
                            ui.add_space(4.0);
                        }

                        ui.add_space(10.0);

                        // Ключ CurseForge
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "cf_key"))
                                .size(13.0)
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            let gap = ui.spacing().item_spacing.x;
                            let edit_w = (ui.available_width() - 84.0 - gap).max(120.0);
                            ui.add_sized(
                                [edit_w, 34.0],
                                TextEdit::singleline(&mut self.settings_draft.curseforge_api_key)
                                    .password(!self.key_visible)
                                    .hint_text(crate::lang::tr(&self.config, "cf_key_hint2"))
                                    .margin(Margin::symmetric(10, 7)),
                            );
                            let toggle_label = if self.key_visible {
                                crate::lang::tr(&self.config, "key_hidden")
                            } else {
                                crate::lang::tr(&self.config, "show")
                            };
                            if ghost_button(ui, &p, toggle_label).clicked() {
                                self.key_visible = !self.key_visible;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(crate::lang::tr(&self.config, "cf_key_hint"))
                                    .size(11.5)
                                    .color(p.faint),
                            );
                            if ghost_button(ui, &p, "console.curseforge.com")
                                .on_hover_text(crate::lang::tr(&self.config, "open_cf_key_page"))
                                .clicked()
                            {
                                open_key_page = true;
                            }
                        });
                        ui.add_space(2.0);
                        ui.add(
                            Label::new(
                                RichText::new(
                                    crate::lang::tr_code(&lang, "cf_key_storage")
                                        .replace("{}", &util::display_path(&config_path())),
                                )
                                .size(11.5)
                                .color(p.faint),
                            )
                            .wrap(),
                        );

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);

                        ui.checkbox(
                            &mut self.settings_draft.allow_large_files,
                            RichText::new(crate::lang::tr(&self.config, "allow_large"))
                                .size(12.5)
                                .color(p.muted),
                        );

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "theme"))
                                .size(13.0)
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        let mut dark = self.settings_draft.dark;
                        ComboBox::from_id_salt("theme_combo")
                            .width(160.0)
                            .selected_text(if dark {
                                crate::lang::tr(&self.config, "dark")
                            } else {
                                crate::lang::tr(&self.config, "light")
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut dark,
                                    true,
                                    crate::lang::tr(&self.config, "dark"),
                                );
                                ui.selectable_value(
                                    &mut dark,
                                    false,
                                    crate::lang::tr(&self.config, "light"),
                                );
                            });
                        if dark != self.settings_draft.dark {
                            self.settings_draft.dark = dark;
                        }

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(crate::lang::tr(&self.config, "language"))
                                .size(13.0)
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        let mut lang_code = self.settings_draft.language.clone();
                        ComboBox::from_id_salt("lang_combo")
                            .width(160.0)
                            .selected_text(if lang_code == "en" {
                                "English"
                            } else {
                                crate::lang::tr(&self.config, "russian")
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut lang_code,
                                    "ru".to_string(),
                                    crate::lang::tr(&self.config, "russian"),
                                );
                                ui.selectable_value(&mut lang_code, "en".to_string(), "English");
                            });
                        if lang_code != self.settings_draft.language {
                            self.settings_draft.language = lang_code;
                        }

                        if let Some(err) = &self.settings_error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(err).size(12.5).color(p.danger));
                        }
                    });
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(6.0);
                rtl_row(ui, |ui| {
                    if primary_button(ui, &p, crate::lang::tr(&self.config, "save")).clicked() {
                        apply = true;
                    }
                    if ghost_button(ui, &p, crate::lang::tr(&self.config, "cancel")).clicked() {
                        cancel = true;
                    }
                });
            });

        if response.backdrop_response.clicked() {
            cancel = true;
        }
        if !response.any_popup_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        if open_key_page && !util::open_url("https://console.curseforge.com/") {
            self.toast(
                ToastKind::Error,
                crate::lang::tr(&self.config, "failed_open_browser").to_string(),
            );
        }
        if apply {
            self.apply_settings(ctx);
        } else if cancel {
            self.settings_open = false;
            self.settings_error = None;
        }
    }

    // -----------------------------------------------------------------------
    // Нижняя строка состояния и уведомления
    // -----------------------------------------------------------------------

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let lang = self.config.language.clone();
        let mut open_dir = false;
        ui.horizontal(|ui| {
            let dir_text = format!(
                "{}: {}",
                crate::lang::tr(&self.config, "folder"),
                util::display_path(
                    &self
                        .config
                        .resolved_download_dir_for(self.config.content_type)
                )
            );
            if ui
                .add(Button::new(RichText::new(dir_text).size(12.0).color(p.muted)).frame(false))
                .on_hover_text(crate::lang::tr(&self.config, "open_folder_hover"))
                .clicked()
            {
                open_dir = true;
            }

            rtl_row(ui, |ui| {
                if !self.active_downloads.is_empty() {
                    ui.add(Spinner::new().size(13.0).color(p.muted));
                    if self.active_downloads.len() == 1 {
                        let dl = self.active_downloads.values().next().unwrap();
                        let name = &dl.filename;
                        if dl.total > 0 {
                            let pct = (dl.downloaded as f64 / dl.total as f64 * 100.0) as u32;
                            let size_text = format!(
                                "{} / {}",
                                util::human_size_lang(dl.downloaded, &self.config.language),
                                util::human_size_lang(dl.total, &self.config.language)
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{}: {name} ({pct}%)",
                                    crate::lang::tr(&self.config, "downloading")
                                ))
                                .size(12.0)
                                .color(p.text),
                            );
                            ui.label(RichText::new(size_text).size(11.0).color(p.faint));
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{}: {name}",
                                    crate::lang::tr(&self.config, "downloading")
                                ))
                                .size(12.0)
                                .color(p.text),
                            );
                        }
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                crate::lang::tr(&self.config, "downloading"),
                                self.active_downloads.len()
                            ))
                            .size(12.0)
                            .color(p.text),
                        );
                    }
                } else if self.loading_search {
                    ui.add(Spinner::new().size(13.0).color(p.muted));
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "searching"))
                            .size(12.0)
                            .color(p.muted),
                    );
                } else if self.loading_more {
                    ui.add(Spinner::new().size(13.0).color(p.muted));
                    ui.label(
                        RichText::new(crate::lang::tr(&self.config, "loading_more"))
                            .size(12.0)
                            .color(p.muted),
                    );
                }
            });
        });

        if open_dir {
            let dir = self.config.resolved_download_dir();
            let opened =
                std::fs::create_dir_all(&dir).is_ok() && util::open_url(&dir.to_string_lossy());
            if !opened {
                self.toast(
                    ToastKind::Error,
                    crate::lang::tr_code(&lang, "failed_open_folder")
                        .replace("{}", &dir.display().to_string()),
                );
            }
        }
    }

    fn toasts_ui(&mut self, ctx: &Context) {
        const LIFETIME: Duration = Duration::from_secs(4);

        let now = Instant::now();
        let before = self.toasts.len();
        self.toasts
            .retain(|toast| now.duration_since(toast.created) < LIFETIME);
        if self.toasts.len() != before {
            ctx.request_repaint();
        }
        let Some(oldest) = self.toasts.first() else {
            return;
        };
        let elapsed = now.duration_since(oldest.created);
        if let Some(remaining) = LIFETIME.checked_sub(elapsed) {
            ctx.request_repaint_after(remaining.min(Duration::from_millis(100)));
        }

        let p = self.palette;
        Area::new(Id::new("toasts"))
            .order(Order::Tooltip)
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -46.0])
            .interactable(false)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    for toast in &self.toasts {
                        let tint = match toast.kind {
                            ToastKind::Success => p.success,
                            ToastKind::Error => p.danger,
                        };
                        let bg = blend(p.panel, tint, if p.dark { 0.16 } else { 0.10 });
                        Frame::new()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, blend(p.panel, tint, 0.55)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .shadow(Shadow {
                                offset: [0, 6],
                                blur: 18,
                                spread: 0,
                                color: Color32::from_black_alpha(if p.dark { 110 } else { 28 }),
                            })
                            .show(ui, |ui| {
                                ui.set_max_width(420.0);
                                ui.add(
                                    Label::new(RichText::new(&toast.text).size(12.5).color(p.text))
                                        .wrap(),
                                );
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }
}

fn self_cf_restricted_hint(modal: &FilesModal) -> bool {
    modal.source == Source::CurseForge
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.applied_dark != Some(self.config.dark) {
            theme::apply(ctx, self.config.dark);
            self.palette = Palette::new(self.config.dark);
            self.applied_dark = Some(self.config.dark);
        }

        self.poll_workers();

        TopBottomPanel::top("top_panel")
            .frame(
                Frame::new()
                    .fill(self.palette.bg)
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                self.top_bar(ui);
            });

        TopBottomPanel::bottom("status_panel")
            .frame(
                Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(Margin::symmetric(20, 7)),
            )
            .show(ctx, |ui| {
                self.status_bar(ui);
            });

        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(self.palette.bg)
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                self.central(ui);
            });

        self.files_modal_ui(ctx);
        self.large_file_modal_ui(ctx);
        self.installed_mods_modal_ui(ctx);
        self.delete_installed_confirm_modal_ui(ctx);
        self.profiles_modal_ui(ctx);
        self.settings_modal_ui(ctx);
        self.toasts_ui(ctx);

        #[cfg(feature = "autoshot")]
        self.autoshot_tick(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Err(err) = self.config.save() {
            eprintln!("modfetch: {err}");
        }
    }
}

// ---------------------------------------------------------------------------
// Автоскриншоты для разработки (`cargo run --features autoshot`)
// ---------------------------------------------------------------------------

#[cfg(feature = "autoshot")]
#[derive(Clone)]
enum ShotWait {
    SearchDone,
    FilesReady,
    DownloadDone,
    MoreLoaded,
}

#[cfg(feature = "autoshot")]
struct AutoShot {
    path: PathBuf,
    scenario: String,
    started: Instant,
    stage: u8,
    wait: ShotWait,
    requested: bool,
    ready_since: Option<Instant>,
    close_sent: bool,
}

#[cfg(feature = "autoshot")]
impl AutoShot {
    fn from_env() -> Option<Self> {
        let path = PathBuf::from(std::env::var_os("MODFETCH_SHOT")?);
        Some(Self {
            path,
            scenario: std::env::var("MODFETCH_SHOT_SCENARIO").unwrap_or_else(|_| "search".into()),
            started: Instant::now(),
            stage: 0,
            wait: ShotWait::SearchDone,
            requested: false,
            ready_since: None,
            close_sent: false,
        })
    }
}

#[cfg(feature = "autoshot")]
impl App {
    fn autoshot_prepare(&mut self) {
        let Some(shot) = &self.autoshot else {
            return;
        };
        let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
        if let Some(query) = env("MODFETCH_SHOT_QUERY") {
            self.query_text = query;
        } else if matches!(
            shot.scenario.as_str(),
            "files" | "toast" | "files_empty" | "files_all" | "files_restricted"
        ) {
            self.query_text = "sodium".into();
        }
        if let Some(version) = env("MODFETCH_SHOT_VERSION") {
            self.config.game_version = version;
        }
        if let Some(loader) = env("MODFETCH_SHOT_LOADER") {
            self.config.loader = match loader.to_ascii_lowercase().as_str() {
                "fabric" => Loader::Fabric,
                "forge" => Loader::Forge,
                "neoforge" => Loader::NeoForge,
                "quilt" => Loader::Quilt,
                _ => Loader::Any,
            };
        }
        if let Some(sort) = env("MODFETCH_SHOT_SORT") {
            self.config.sort = match sort.to_ascii_lowercase().as_str() {
                "downloads" => Sort::Downloads,
                "updated" => Sort::Updated,
                _ => Sort::Relevance,
            };
        }
        if let Some(theme) = env("MODFETCH_SHOT_THEME") {
            self.config.dark = theme != "light";
        }
        match shot.scenario.as_str() {
            "empty" => self.query_text = "zzzzzznotarealmod98765".into(),
            "cf" => {
                self.config.source = Source::CurseForge;
                self.config.curseforge_api_key.clear();
            }
            "toast" => {
                self.config.download_dir = env("MODFETCH_SHOT_DOWNLOAD_DIR")
                    .unwrap_or_else(|| "/tmp/modfetch-autoshot-mods".into());
            }
            _ => {}
        }
    }

    fn autoshot_tick(&mut self, ctx: &Context) {
        let Some(mut shot) = self.autoshot.take() else {
            return;
        };

        if shot.close_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Ловим готовый скриншот из события.
        let captured = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = captured {
            match save_screenshot(&shot.path, &image) {
                Ok(()) => {
                    eprintln!(
                        "autoshot: saved {} ({}x{})",
                        shot.path.display(),
                        image.size[0],
                        image.size[1],
                    );
                    shot.close_sent = true;
                    self.autoshot = Some(shot);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(err) => {
                    eprintln!("autoshot: save failed: {err}");
                    std::process::exit(3);
                }
            }
            return;
        }

        if shot.started.elapsed() > Duration::from_secs(45) {
            eprintln!(
                "autoshot: timeout in scenario '{}' at stage {}",
                shot.scenario, shot.stage
            );
            std::process::exit(2);
        }

        // Переходы между стадиями сценария.
        match (shot.scenario.as_str(), shot.stage) {
            ("files" | "toast" | "files_empty" | "files_all" | "files_restricted", 0) => {
                if !self.loading_search && self.has_searched {
                    if let Some(item) = self.results.first().cloned() {
                        self.open_files(ctx, &item);
                        if matches!(shot.scenario.as_str(), "files_empty" | "files_all") {
                            if let Some(modal) = self.files_modal.as_mut() {
                                modal.restrict_version = "0.0.0-none".into();
                                modal.restrict_loader = Loader::Any;
                            }
                            self.request_files(ctx, false);
                        } else if shot.scenario == "files_restricted" {
                            // Синтетический файл CurseForge без прямой ссылки — проверка вёрстки.
                            self.files_seq += 1;
                            if let Some(modal) = self.files_modal.as_mut() {
                                modal.seq = self.files_seq;
                                modal.source = Source::CurseForge;
                                modal.title = "Example Mod".into();
                                modal.restrict_version = "1.21.1".into();
                                modal.restrict_loader = Loader::Fabric;
                                modal.show_all = true;
                                modal.state = FilesState::Ready(vec![ModFile {
                                    title: "Example Mod 2.4.1 for 1.21.1".into(),
                                    filename: "examplemod-fabric-1.21.1-2.4.1.jar".into(),
                                    game_versions: vec!["1.21.1".into(), "1.21".into()],
                                    loaders: vec!["fabric".into()],
                                    release_type: ReleaseType::Release,
                                    downloads: 1_234_567,
                                    size: Some(2_345_678),
                                    url: None,
                                    dependencies: vec![],
                                    hashes: vec![],
                                }]);
                            }
                        }
                        shot.stage = 1;
                        shot.wait = ShotWait::FilesReady;
                        shot.ready_since = None;
                    } else if !self.loading_search {
                        // Нет результатов — просто снимаем текущий экран.
                        shot.wait = ShotWait::SearchDone;
                    }
                }
            }
            ("files_all", 1) => {
                let empty_ready = matches!(
                    self.files_modal.as_ref().map(|m| &m.state),
                    Some(FilesState::Ready(files)) if files.is_empty()
                );
                if empty_ready {
                    // То же, что нажатие «Показать все версии».
                    self.request_files(ctx, true);
                    shot.stage = 2;
                    shot.ready_since = None;
                }
            }
            ("toast", 1) => {
                let ready = matches!(
                    self.files_modal.as_ref().map(|m| &m.state),
                    Some(FilesState::Ready(_))
                );
                if ready {
                    let file = self
                        .files_modal
                        .as_ref()
                        .and_then(|modal| match &modal.state {
                            FilesState::Ready(files) => files
                                .iter()
                                .find(|f| f.url.is_some())
                                .map(|f| (f.filename.clone(), f.url.clone().unwrap_or_default())),
                            _ => None,
                        });
                    if let Some((filename, url)) = file {
                        eprintln!("autoshot: downloading {filename}");
                        self.start_download(
                            ctx,
                            filename,
                            url,
                            vec![],
                            vec![],
                            String::new(),
                            Loader::Any,
                        );
                        shot.stage = 2;
                        shot.wait = ShotWait::DownloadDone;
                        shot.ready_since = None;
                    } else {
                        shot.wait = ShotWait::FilesReady;
                    }
                }
            }
            ("more", 0) => {
                if !self.loading_search && self.has_searched && !self.results.is_empty() {
                    let before = self.results.len();
                    self.load_more(ctx);
                    shot.stage = 1;
                    shot.wait = ShotWait::MoreLoaded;
                    shot.ready_since = None;
                    eprintln!("autoshot: loaded {before} results, requesting more");
                }
            }
            ("settings", 0) if !self.loading_search && self.has_searched && !self.settings_open => {
                self.open_settings();
            }
            _ => {}
        }

        // Проверяем, готов ли кадр.
        let ready = match shot.wait {
            ShotWait::SearchDone => !self.loading_search && self.has_searched,
            ShotWait::FilesReady => match self.files_modal.as_ref() {
                Some(modal) => match &modal.state {
                    FilesState::Loading => false,
                    FilesState::Ready(files) => {
                        // Для toast ждём начала загрузки, для files_all — результата «все версии».
                        let wait_toast = shot.scenario == "toast" && shot.stage < 2;
                        let wait_all = shot.scenario == "files_all" && shot.stage < 2;
                        !(wait_toast || wait_all && files.is_empty())
                    }
                    FilesState::Error(_) => true,
                },
                None => true,
            },
            ShotWait::DownloadDone => {
                self.active_downloads.is_empty()
                    && self
                        .files_modal
                        .as_ref()
                        .map(|m| !m.downloaded.is_empty())
                        .unwrap_or(true)
                    && !self.toasts.is_empty()
            }
            ShotWait::MoreLoaded => !self.loading_more && self.results.len() > PAGE_SIZE,
        };
        if matches!(shot.wait, ShotWait::MoreLoaded) && ready && !shot.requested {
            // Прокручиваем вниз, чтобы в кадр попали добавленные результаты.
            eprintln!("autoshot: results after load more: {}", self.results.len());
        }

        if ready {
            let since = *shot.ready_since.get_or_insert_with(Instant::now);
            if !shot.requested && since.elapsed() >= Duration::from_millis(450) {
                shot.requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            ctx.request_repaint_after(Duration::from_millis(80));
        } else {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        self.autoshot = Some(shot);
    }
}

#[cfg(feature = "autoshot")]
fn save_screenshot(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, image.size[0] as u32, image.size[1] as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let mut data = Vec::with_capacity(image.pixels.len() * 4);
    for px in &image.pixels {
        data.extend_from_slice(&px.to_array());
    }
    writer.write_image_data(&data).map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Вспомогательные элементы оформления
// ---------------------------------------------------------------------------

fn modal_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .shadow(Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(if p.dark { 150 } else { 36 }),
        })
}

fn backdrop_color(p: &Palette) -> Color32 {
    Color32::from_black_alpha(if p.dark { 130 } else { 64 })
}

/// Основная кнопка: контрастная заливка, инверсия относительно темы.
fn primary_button(ui: &mut Ui, p: &Palette, label: &str) -> egui::Response {
    primary_button_sized(ui, p, label, Vec2::ZERO)
}

fn primary_button_sized(ui: &mut Ui, p: &Palette, label: &str, min_size: Vec2) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        for widget in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.fg_stroke = Stroke::new(1.0_f32, p.on_accent);
            widget.bg_stroke = Stroke::NONE;
        }
        v.widgets.inactive.weak_bg_fill = p.accent;
        v.widgets.hovered.weak_bg_fill = p.accent_hover;
        v.widgets.active.weak_bg_fill = p.accent_active;
        v.widgets.open.weak_bg_fill = p.accent_active;
        let mut button = Button::new(RichText::new(label).strong()).corner_radius(8);
        if min_size.x > 0.0 || min_size.y > 0.0 {
            button = button.min_size(min_size);
        }
        ui.add(button)
    })
    .inner
}

/// Строка, прижатая к правому краю: сначала добавляются правые элементы.
fn rtl_row<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        Layout::right_to_left(Align::Center),
        add_contents,
    )
    .inner
}

/// Ширина ряда кнопок с указанными подписями (для центрирования).
fn row_width(ui: &Ui, labels: &[&str]) -> f32 {
    let font = egui::FontId::proportional(14.0);
    let mut total = 0.0_f32;
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            total += 8.0;
        }
        let text_w = ui.fonts(|fonts| {
            fonts
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        });
        total += text_w + ui.spacing().button_padding.x * 2.0;
    }
    total
}

/// Горизонтальный ряд, который центрируется в родительском `vertical_centered`.
fn centered_row(ui: &mut Ui, width: f32, add_contents: impl FnOnce(&mut Ui)) {
    let width = width.min(ui.available_width());
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            add_contents(ui);
        },
    );
}

/// Нейтральная кнопка с рамкой.
fn ghost_button(ui: &mut Ui, _p: &Palette, label: &str) -> egui::Response {
    ui.add(Button::new(RichText::new(label)).corner_radius(8))
}

/// Кнопка переключателя источника: выбранная выглядит как основная.
fn seg_button(ui: &mut Ui, p: &Palette, label: &str, selected: bool) -> egui::Response {
    if selected {
        primary_button(ui, p, label)
    } else {
        ui.scope(|ui| {
            let v = ui.visuals_mut();
            v.widgets.inactive.weak_bg_fill = p.panel_alt;
            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.muted);
            v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
            ui.add(Button::new(RichText::new(label)).corner_radius(8))
        })
        .inner
    }
}

fn chip(ui: &mut Ui, p: &Palette, text: &str) {
    Frame::new()
        .fill(p.chip_bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(p.muted));
        });
}

fn release_badge(ui: &mut Ui, p: &Palette, release: ReleaseType, lang: &str) {
    let color = match release {
        ReleaseType::Release => p.success,
        ReleaseType::Beta => p.warning,
        ReleaseType::Alpha => p.danger,
    };
    let fill = blend(p.panel_alt, color, if p.dark { 0.16 } else { 0.10 });
    let label = match release {
        ReleaseType::Release => crate::lang::tr_code(lang, "release"),
        ReleaseType::Beta => crate::lang::tr_code(lang, "beta"),
        ReleaseType::Alpha => crate::lang::tr_code(lang, "alpha"),
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.5).color(color));
        });
}

/// Названия загрузчиков и категорий приводим к аккуратному виду.
fn category_label(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "fabric" => return "Fabric".to_string(),
        "forge" => return "Forge".to_string(),
        "neoforge" => return "NeoForge".to_string(),
        "quilt" => return "Quilt".to_string(),
        _ => {}
    }
    let spaced = trimmed.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Карточка мода в списке результатов.
fn mod_card(
    ui: &mut Ui,
    p: &Palette,
    item: &ModSummary,
    is_favorite: bool,
    config: &Config,
) -> Option<CardAction> {
    let mut action = None;
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal_top(|ui| {
                let gap = ui.spacing().item_spacing.x;
                let right_w = 140.0;
                let left_w = (ui.available_width() - right_w - gap).max(120.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(left_w);
                        ui.horizontal(|ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(&item.title).size(16.5).strong().color(p.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&item.title);
                            if !item.author.is_empty() {
                                ui.add(
                                    Label::new(
                                        RichText::new(format!(
                                            "{} {}",
                                            crate::lang::tr_code(&config.language, "from_author"),
                                            item.author
                                        ))
                                        .size(12.5)
                                        .color(p.muted),
                                    )
                                    .truncate(),
                                );
                            }
                        });
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::RIGHT),
                    |ui| {
                        ui.set_width(right_w);
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "{} {}",
                                    util::human_count_lang(item.downloads, &config.language),
                                    crate::lang::tr_code(&config.language, "downloads")
                                ))
                                .size(12.0)
                                .color(p.muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(format!(
                            "{} {}",
                            item.downloads,
                            crate::lang::tr_code(&config.language, "downloads")
                        ));
                        // Star button for favorites
                        if ui
                            .add(Button::new(if is_favorite { "★" } else { "☆" }).frame(false))
                            .clicked()
                        {
                            action = Some(CardAction::ToggleFavorite);
                        }
                    },
                );
            });

            if !item.description.trim().is_empty() {
                ui.add_space(4.0);
                ui.add(
                    Label::new(
                        RichText::new(util::shorten(&item.description, 240))
                            .size(13.5)
                            .color(p.muted),
                    )
                    .wrap(),
                );
            }

            if !item.categories.is_empty() {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    for category in item.categories.iter().take(5) {
                        chip(ui, p, &category_label(category));
                    }
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, p, crate::lang::tr_code(&config.language, "download"))
                    .on_hover_text(crate::lang::tr(config, "choose_version"))
                    .clicked()
                {
                    action = Some(CardAction::OpenFiles);
                }
                if ghost_button(ui, p, crate::lang::tr_code(&config.language, "open_page"))
                    .on_hover_text(&item.page_url)
                    .clicked()
                {
                    action = Some(CardAction::OpenPage);
                }
            });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_labels_are_pretty() {
        assert_eq!(category_label("fabric"), "Fabric");
        assert_eq!(category_label("neoforge"), "NeoForge");
        assert_eq!(category_label("game-mechanics"), "Game mechanics");
        assert_eq!(category_label("cursed"), "Cursed");
        assert_eq!(category_label("API and Library"), "API and Library");
        assert_eq!(category_label("  "), "");
    }
}
