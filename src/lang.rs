//! Система локализации.

use crate::config::Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        match code {
            "en" => Lang::En,
            _ => Lang::Ru,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ru => "ru",
            Lang::En => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
        }
    }
}

pub fn current(config: &Config) -> Lang {
    Lang::from_code(&config.language)
}

/// Перевести ключ по коду языка (для использования в замыканиях).
pub fn tr_code<'a>(lang_code: &str, key: &'a str) -> &'a str {
    let lang = Lang::from_code(lang_code);
    // Use the same match as tr() by constructing a dummy config is not possible.
    // Instead, duplicate the logic here.
    match (lang, key) {
        (Lang::Ru, "author") => "Автор:",
        (Lang::En, "author") => "Author:",
        (Lang::Ru, "version_label") => "версия {}",
        (Lang::En, "version_label") => "version {}",
        (Lang::Ru, "filter") => "Фильтр:",
        (Lang::En, "filter") => "Filter:",
        (Lang::Ru, "files_saved_in") => "Файлы сохраняются в",
        (Lang::En, "files_saved_in") => "Files are saved to",
        (Lang::Ru, "large_file_question") => "Файл «{filename}» превышает 512 МБ. Скачать?",
        (Lang::En, "large_file_question") => "File \"{filename}\" exceeds 512 MB. Download?",
        (Lang::Ru, "cf_key_storage") => "Ключ хранится локально в {} и никуда не отправляется, кроме api.curseforge.com.",
        (Lang::En, "cf_key_storage") => "Key is stored locally in {} and sent only to api.curseforge.com.",
        (Lang::Ru, "tilde_hint") => "Можно использовать ~ для домашней папки. Папка создастся при первой загрузке.",
        (Lang::En, "tilde_hint") => "You can use ~ for home folder. Folder will be created on first download.",
        (Lang::Ru, "failed_open_folder") => "Не удалось открыть папку {}",
        (Lang::En, "failed_open_folder") => "Failed to open folder {}",
        (Lang::Ru, "from_author") => "от",
        (Lang::En, "from_author") => "from",
        (Lang::Ru, "no_files_for_filter") => "Для выбранных версии и загрузчика файлов не найдено.",
        (Lang::En, "no_files_for_filter") => "No files found for the selected version and loader.",
        _ => key,
    }
}

/// Перевести ключ (статические строки).
pub fn tr<'a>(config: &Config, key: &'a str) -> &'a str {
    let lang = current(config);
    match (lang, key) {
        // Top bar
        (Lang::Ru, "app_title") => "Modfetch",
        (Lang::En, "app_title") => "Modfetch",
        (Lang::Ru, "source") => "Источник",
        (Lang::En, "source") => "Source",
        (Lang::Ru, "type") => "Тип",
        (Lang::En, "type") => "Type",
        (Lang::Ru, "ct_mod") => "Моды",
        (Lang::En, "ct_mod") => "Mods",
        (Lang::Ru, "ct_resourcepack") => "Ресурс-паки",
        (Lang::En, "ct_resourcepack") => "Resource packs",
        (Lang::Ru, "ct_shader") => "Шейдеры",
        (Lang::En, "ct_shader") => "Shaders",
        (Lang::Ru, "ct_datapack") => "Дата-паки",
        (Lang::En, "ct_datapack") => "Data packs",
        (Lang::Ru, "loader_any") => "Любой",
        (Lang::En, "loader_any") => "Any",
        (Lang::Ru, "loader_fabric") => "Fabric",
        (Lang::En, "loader_fabric") => "Fabric",
        (Lang::Ru, "loader_forge") => "Forge",
        (Lang::En, "loader_forge") => "Forge",
        (Lang::Ru, "loader_neoforge") => "NeoForge",
        (Lang::En, "loader_neoforge") => "NeoForge",
        (Lang::Ru, "loader_quilt") => "Quilt",
        (Lang::En, "loader_quilt") => "Quilt",
        (Lang::Ru, "sort_relevance") => "По релевантности",
        (Lang::En, "sort_relevance") => "By relevance",
        (Lang::Ru, "sort_downloads") => "По загрузкам",
        (Lang::En, "sort_downloads") => "By downloads",
        (Lang::Ru, "sort_updated") => "Сначала обновлённые",
        (Lang::En, "sort_updated") => "Newest first",
        (Lang::Ru, "installed") => "Установленные",
        (Lang::En, "installed") => "Installed",
        (Lang::Ru, "settings") => "Настройки",
        (Lang::En, "settings") => "Settings",
        (Lang::Ru, "profiles") => "Профили",
        (Lang::En, "profiles") => "Profiles",

        // Search
        (Lang::Ru, "search") => "Найти",
        (Lang::En, "search") => "Search",
        (Lang::Ru, "search_hint") => "Поиск модов: sodium, JEI, iris…",
        (Lang::En, "search_hint") => "Search mods: sodium, JEI, iris…",
        (Lang::Ru, "history") => "История:",
        (Lang::En, "history") => "History:",

        // Filters
        (Lang::Ru, "version") => "Версия",
        (Lang::En, "version") => "Version",
        (Lang::Ru, "release") => "Релиз",
        (Lang::En, "release") => "Release",
        (Lang::Ru, "beta") => "Бета",
        (Lang::En, "beta") => "Beta",
        (Lang::Ru, "alpha") => "Альфа",
        (Lang::En, "alpha") => "Alpha",
        (Lang::Ru, "loader") => "Загрузчик",
        (Lang::En, "loader") => "Loader",
        (Lang::Ru, "sort") => "Сортировка",
        (Lang::En, "sort") => "Sort",
        (Lang::Ru, "reset") => "Сбросить",
        (Lang::En, "reset") => "Reset",
        (Lang::Ru, "reset_filters") => "Сбросить фильтры",
        (Lang::En, "reset_filters") => "Reset filters",
        (Lang::Ru, "clear_filters") => "Очистить запрос и фильтры",
        (Lang::En, "clear_filters") => "Clear query and filters",

        // Results
        (Lang::Ru, "found") => "Найдено:",
        (Lang::En, "found") => "Found:",
        (Lang::Ru, "show_more") => "Показать ещё",
        (Lang::En, "show_more") => "Show more",
        (Lang::Ru, "show_all_results") => "Показаны все результаты",
        (Lang::En, "show_all_results") => "Showing all results",
        (Lang::Ru, "nothing_found") => "Ничего не найдено",
        (Lang::En, "nothing_found") => "Nothing found",
        (Lang::Ru, "try_change_query") => "Попробуйте изменить запрос или снять фильтры версии и загрузчика.",
        (Lang::En, "try_change_query") => "Try changing the query or removing version and loader filters.",
        (Lang::Ru, "searching") => "Ищем моды…",
        (Lang::En, "searching") => "Searching mods…",
        (Lang::Ru, "loading_more") => "Загружаем ещё…",
        (Lang::En, "loading_more") => "Loading more…",
        (Lang::Ru, "failed_load_mods") => "Не удалось загрузить моды",
        (Lang::En, "failed_load_mods") => "Failed to load mods",
        (Lang::Ru, "need_cf_key") => "Нужен API-ключ CurseForge",
        (Lang::En, "need_cf_key") => "CurseForge API key required",
        (Lang::Ru, "open_settings") => "Открыть настройки",
        (Lang::En, "open_settings") => "Open settings",
        (Lang::Ru, "retry") => "Повторить",
        (Lang::En, "retry") => "Retry",

        // Mod card
        (Lang::Ru, "downloads") => "загрузок",
        (Lang::En, "downloads") => "downloads",
        (Lang::Ru, "download") => "Скачать",
        (Lang::En, "download") => "Download",
        (Lang::Ru, "download_again") => "Скачать снова",
        (Lang::En, "download_again") => "Download again",
        (Lang::Ru, "open_page") => "Открыть страницу",
        (Lang::En, "open_page") => "Open page",
        (Lang::Ru, "choose_version") => "Выбрать версию и скачать файл",
        (Lang::En, "choose_version") => "Choose version and download file",

        // Files modal
        (Lang::Ru, "choose_file") => "выбор файла",
        (Lang::En, "choose_file") => "choose file",
        (Lang::Ru, "filter") => "Фильтр:",
        (Lang::En, "filter") => "Filter:",
        (Lang::Ru, "show_all_versions") => "Показать все версии",
        (Lang::En, "show_all_versions") => "Show all versions",
        (Lang::Ru, "all_versions") => "все версии",
        (Lang::En, "all_versions") => "all versions",
        (Lang::Ru, "loading_files") => "Загружаем список файлов…",
        (Lang::En, "loading_files") => "Loading file list…",
        (Lang::Ru, "failed_get_files") => "Не удалось получить файлы",
        (Lang::En, "failed_get_files") => "Failed to get files",
        (Lang::Ru, "no_matching_files") => "Подходящих файлов нет",
        (Lang::En, "no_matching_files") => "No matching files",
        (Lang::Ru, "no_files_for_filter") => "Для выбранных версии и загрузчика файлов не найдено.",
        (Lang::En, "no_files_for_filter") => "No files found for the selected version and loader.",
        (Lang::Ru, "files_saved_in") => "Файлы сохраняются в",
        (Lang::En, "files_saved_in") => "Files are saved to",
        (Lang::Ru, "restricted_hint") => "· файлы без прямой ссылки открываются на сайте",
        (Lang::En, "restricted_hint") => "· files without direct link open on site",
        (Lang::Ru, "downloading_status") => "Скачивается…",
        (Lang::En, "downloading_status") => "Downloading…",
        (Lang::Ru, "saved") => "сохранено",
        (Lang::En, "saved") => "saved",
        (Lang::Ru, "open_page_restricted") => "Автор запретил скачивание файла вне CurseForge — откроем страницу мода в браузере",
        (Lang::En, "open_page_restricted") => "Author disabled downloading outside CurseForge — opening mod page in browser",
        (Lang::Ru, "only_on_site") => "только на сайте",
        (Lang::En, "only_on_site") => "site only",
        (Lang::Ru, "open_mod_page") => "Открыть страницу мода",
        (Lang::En, "open_mod_page") => "Open mod page",
        (Lang::Ru, "files") => "файлов",
        (Lang::En, "files") => "files",
        (Lang::Ru, "file") => "файл",
        (Lang::En, "file") => "file",
        (Lang::Ru, "author") => "Автор:",
        (Lang::En, "author") => "Author:",

        // Settings
        (Lang::Ru, "settings_title") => "Настройки",
        (Lang::En, "settings_title") => "Settings",
        (Lang::Ru, "mods_folder") => "Папка для модов",
        (Lang::En, "mods_folder") => "Mods folder",
        (Lang::Ru, "other_folders") => "Папки для других типов контента (необязательно)",
        (Lang::En, "other_folders") => "Folders for other content types (optional)",
        (Lang::Ru, "cf_key") => "API-ключ CurseForge",
        (Lang::En, "cf_key") => "CurseForge API key",
        (Lang::Ru, "cf_key_hint") => "Нужен только для CurseForge. Бесплатный ключ:",
        (Lang::En, "cf_key_hint") => "Needed only for CurseForge. Free key:",
        (Lang::Ru, "cf_key_storage") => "Ключ хранится локально в {} и никуда не отправляется, кроме api.curseforge.com.",
        (Lang::En, "cf_key_storage") => "Key is stored locally in {} and sent only to api.curseforge.com.",
        (Lang::Ru, "allow_large") => "Разрешить скачивание файлов больше 512 МБ без подтверждения",
        (Lang::En, "allow_large") => "Allow downloading files larger than 512 MB without confirmation",
        (Lang::Ru, "theme") => "Тема",
        (Lang::En, "theme") => "Theme",
        (Lang::Ru, "dark") => "Тёмная",
        (Lang::En, "dark") => "Dark",
        (Lang::Ru, "light") => "Светлая",
        (Lang::En, "light") => "Light",
        (Lang::Ru, "language") => "Язык",
        (Lang::En, "language") => "Language",
        (Lang::Ru, "close") => "Закрыть",
        (Lang::En, "close") => "Close",
        (Lang::Ru, "save") => "Сохранить",
        (Lang::En, "save") => "Save",
        (Lang::Ru, "cancel") => "Отмена",
        (Lang::En, "cancel") => "Cancel",
        (Lang::Ru, "settings_saved") => "Настройки сохранены",
        (Lang::En, "settings_saved") => "Settings saved",
        (Lang::Ru, "tilde_hint") => "Можно использовать ~ для домашней папки. Папка создастся при первой загрузке.",
        (Lang::En, "tilde_hint") => "You can use ~ for home folder. Folder will be created on first download.",
        (Lang::Ru, "key_visible") => "Показать",
        (Lang::En, "key_visible") => "Show",
        (Lang::Ru, "key_hidden") => "Скрыть",
        (Lang::En, "key_hidden") => "Hide",

        // Installed mods
        (Lang::Ru, "installed_mods") => "Установленные моды",
        (Lang::En, "installed_mods") => "Installed mods",
        (Lang::Ru, "no_mods") => "В папке нет модов",
        (Lang::En, "no_mods") => "No mods in folder",
        (Lang::Ru, "open_folder") => "Открыть папку",
        (Lang::En, "open_folder") => "Open folder",

        // Profiles
        (Lang::Ru, "profiles_title") => "Профили модов",
        (Lang::En, "profiles_title") => "Mod profiles",
        (Lang::Ru, "save_current_favs") => "Сохранить текущие избранные как профиль",
        (Lang::En, "save_current_favs") => "Save current favorites as profile",
        (Lang::Ru, "profile_name") => "Имя профиля",
        (Lang::En, "profile_name") => "Profile name",
        (Lang::Ru, "no_profiles") => "Нет сохранённых профилей",
        (Lang::En, "no_profiles") => "No saved profiles",
        (Lang::Ru, "profile_saved") => "Профиль сохранён",
        (Lang::En, "profile_saved") => "Profile saved",
        (Lang::Ru, "profile_deleted") => "Профиль удалён",
        (Lang::En, "profile_deleted") => "Profile deleted",
        (Lang::Ru, "mods_count") => "модов",
        (Lang::En, "mods_count") => "mods",

        // Large file
        (Lang::Ru, "large_file") => "Большой файл",
        (Lang::En, "large_file") => "Large file",
        (Lang::Ru, "large_file_question") => "Файл «{filename}» превышает 512 МБ. Скачать?",
        (Lang::En, "large_file_question") => "File \"{filename}\" exceeds 512 MB. Download?",
        (Lang::Ru, "always_allow_large") => "Всегда разрешать большие файлы (сохранить в настройках)",
        (Lang::En, "always_allow_large") => "Always allow large files (save in settings)",

        // Errors
        (Lang::Ru, "failed_open_browser") => "Не удалось открыть браузер",
        (Lang::En, "failed_open_browser") => "Failed to open browser",
        (Lang::Ru, "failed_open_folder") => "Не удалось открыть папку {}",
        (Lang::En, "failed_open_folder") => "Failed to open folder {}",
        (Lang::Ru, "cf_key_missing") => "Для CurseForge нужен бесплатный API-ключ. Откройте настройки и вставьте ключ с console.curseforge.com.",
        (Lang::En, "cf_key_missing") => "CurseForge requires a free API key. Open settings and paste the key from console.curseforge.com.",
        (Lang::Ru, "specify_download_folder") => "Укажите папку для загрузок",
        (Lang::En, "specify_download_folder") => "Specify download folder",

        // Other
        (Lang::Ru, "version_hint") => "Версия Minecraft, например 1.21.1. Enter — применить",
        (Lang::En, "version_hint") => "Minecraft version, e.g. 1.21.1. Enter to apply",
        (Lang::Ru, "loader_hint") => "Для CurseForge фильтр по загрузчику применяется вместе с версией игры",
        (Lang::En, "loader_hint") => "For CurseForge, loader filter is applied together with game version",
        (Lang::Ru, "not_found") => "Ничего не найдено",
        (Lang::En, "not_found") => "Nothing found",
        (Lang::Ru, "try_change") => "Попробуйте изменить запрос или снять фильтры версии и загрузчика.",
        (Lang::En, "try_change") => "Try changing the query or removing version and loader filters.",
        (Lang::Ru, "failed_load") => "Не удалось загрузить моды",
        (Lang::En, "failed_load") => "Failed to load mods",
        (Lang::Ru, "need_cf_key_title") => "Нужен API-ключ CurseForge",
        (Lang::En, "need_cf_key_title") => "CurseForge API key required",
        (Lang::Ru, "version_label") => "версия {}",
        (Lang::En, "version_label") => "version {}",
        (Lang::Ru, "no_size") => "размер неизвестен",
        (Lang::En, "no_size") => "size unknown",
        (Lang::Ru, "no_downloads") => "загрузок нет",
        (Lang::En, "no_downloads") => "no downloads",
        (Lang::Ru, "saved_status") => "сохранено",
        (Lang::En, "saved_status") => "saved",
        (Lang::Ru, "cf_key_hint2") => "Вставьте ключ сюда",
        (Lang::En, "cf_key_hint2") => "Paste key here",
        (Lang::Ru, "new_version_available") => "Доступна новая версия Modfetch",
        (Lang::En, "new_version_available") => "New Modfetch version available",

        (Lang::Ru, "delete") => "Удалить",
        (Lang::En, "delete") => "Delete",
        (Lang::Ru, "mods_list_hint") => "Список модов в папке загрузок",
        (Lang::En, "mods_list_hint") => "List of mods in download folder",
        (Lang::Ru, "profiles_hint") => "Управление профилями модов",
        (Lang::En, "profiles_hint") => "Manage mod profiles",
        (Lang::Ru, "settings_hint") => "Папка загрузок и ключ CurseForge",
        (Lang::En, "settings_hint") => "Download folder and CurseForge key",
        (Lang::Ru, "show") => "Показать",
        (Lang::En, "show") => "Show",
        (Lang::Ru, "open_folder_hover") => "Открыть папку загрузок",
        (Lang::En, "open_folder_hover") => "Open download folder",
        (Lang::Ru, "russian") => "Русский",
        (Lang::En, "russian") => "Russian",

        (Lang::Ru, "any") => "любая",
        (Lang::En, "any") => "any",
        (Lang::Ru, "datapacks") => "Дата-паки",
        (Lang::En, "datapacks") => "Data packs",
        (Lang::Ru, "download_dir") => "Папка для модов",
        (Lang::En, "download_dir") => "Mods folder",
        (Lang::Ru, "downloading") => "Скачиваем",
        (Lang::En, "downloading") => "Downloading",
        (Lang::Ru, "folder") => "Папка",
        (Lang::En, "folder") => "Folder",
        (Lang::Ru, "from_author") => "от",
        (Lang::En, "from_author") => "from",
        (Lang::Ru, "open_cf_key_page") => "Открыть страницу получения API-ключа в браузере",
        (Lang::En, "open_cf_key_page") => "Open API key page in browser",
        (Lang::Ru, "resource_packs") => "Ресурс-паки",
        (Lang::En, "resource_packs") => "Resource packs",
        (Lang::Ru, "shaders") => "Шейдеры",
        (Lang::En, "shaders") => "Shaders",

        // Defaults
        _ => key,
    }
}