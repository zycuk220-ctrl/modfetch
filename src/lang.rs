//! Простая система локализации.

use crate::config::Config;

/// Поддерживаемые языки.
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

/// Получить текущий язык из конфига.
pub fn current(config: &Config) -> Lang {
    Lang::from_code(&config.language)
}

/// Перевести ключ.
pub fn tr<'a>(config: &Config, key: &'a str) -> &'a str {
    let lang = current(config);
    match (lang, key) {
        // Top bar
        (Lang::Ru, "settings") => "Настройки",
        (Lang::En, "settings") => "Settings",
        (Lang::Ru, "installed") => "Установленные",
        (Lang::En, "installed") => "Installed",
        (Lang::Ru, "source") => "Источник",
        (Lang::En, "source") => "Source",
        (Lang::Ru, "type") => "Тип",
        (Lang::En, "type") => "Type",
        (Lang::Ru, "search") => "Найти",
        (Lang::En, "search") => "Search",
        (Lang::Ru, "search_hint") => "Поиск модов: sodium, JEI, iris…",
        (Lang::En, "search_hint") => "Search mods: sodium, JEI, iris…",

        // Filters
        (Lang::Ru, "version") => "Версия",
        (Lang::En, "version") => "Version",
        (Lang::Ru, "loader") => "Загрузчик",
        (Lang::En, "loader") => "Loader",
        (Lang::Ru, "sort") => "Сортировка",
        (Lang::En, "sort") => "Sort",
        (Lang::Ru, "reset") => "Сбросить",
        (Lang::En, "reset") => "Reset",

        // Settings
        (Lang::Ru, "settings_title") => "Настройки",
        (Lang::En, "settings_title") => "Settings",
        (Lang::Ru, "download_dir") => "Папка для модов",
        (Lang::En, "download_dir") => "Mods folder",
        (Lang::Ru, "cf_key") => "API-ключ CurseForge",
        (Lang::En, "cf_key") => "CurseForge API key",
        (Lang::Ru, "save") => "Сохранить",
        (Lang::En, "save") => "Save",
        (Lang::Ru, "cancel") => "Отмена",
        (Lang::En, "cancel") => "Cancel",
        (Lang::Ru, "close") => "Закрыть",
        (Lang::En, "close") => "Close",
        (Lang::Ru, "theme") => "Тема",
        (Lang::En, "theme") => "Theme",
        (Lang::Ru, "dark") => "Тёмная",
        (Lang::En, "dark") => "Dark",
        (Lang::Ru, "light") => "Светлая",
        (Lang::En, "light") => "Light",
        (Lang::Ru, "language") => "Язык",
        (Lang::En, "language") => "Language",

        // Status
        (Lang::Ru, "downloading") => "Скачиваем",
        (Lang::En, "downloading") => "Downloading",
        (Lang::Ru, "searching") => "Ищем моды…",
        (Lang::En, "searching") => "Searching mods…",
        (Lang::Ru, "loading_more") => "Загружаем ещё…",
        (Lang::En, "loading_more") => "Loading more…",
        (Lang::Ru, "folder") => "Папка",
        (Lang::En, "folder") => "Folder",

        // Defaults
        _ => key,
    }
}