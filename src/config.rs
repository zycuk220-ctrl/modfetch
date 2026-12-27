//! Настройки приложения: хранятся в JSON в системной папке конфигурации.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::api::{ContentType, Loader, Sort, Source};
use crate::util::{expand_tilde, home_dir};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Тёмная тема (по умолчанию).
    pub dark: bool,
    /// Последний выбранный источник модов.
    pub source: Source,
    /// Сортировка результатов.
    pub sort: Sort,
    /// Фильтр загрузчика.
    pub loader: Loader,
    /// Тип контента: моды или ресурс-паки.
    pub content_type: ContentType,
    /// Фильтр версии игры (пустая строка = любая).
    pub game_version: String,
    /// Папка для сохранения модов (по умолчанию).
    pub download_dir: String,
    /// Папка для сохранения ресурс-паков (если пустая — используется download_dir).
    pub download_dir_resourcepacks: String,
    /// Папка для сохранения шейдеров (если пустая — используется download_dir).
    pub download_dir_shaders: String,
    /// Папка для сохранения дата-паков (если пустая — используется download_dir).
    pub download_dir_datapacks: String,
    /// Личный API-ключ CurseForge (не обязателен для Modrinth).
    pub curseforge_api_key: String,
    /// Разрешать скачивание файлов больше 512 МБ без подтверждения.
    pub allow_large_files: bool,
    /// История поиска (последние запросы).
    pub search_history: Vec<String>,
    /// Избранные моды (id мода + источник).
    pub favorites: Vec<String>,
    /// Профили модов (имя + список id модов).
    pub profiles: Vec<(String, Vec<String>)>,
    /// Язык интерфейса ("ru" или "en").
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dark: true,
            source: Source::Modrinth,
            sort: Sort::Relevance,
            loader: Loader::Any,
            content_type: ContentType::Mod,
            game_version: String::new(),
            download_dir: default_download_dir().to_string_lossy().into_owned(),
            download_dir_resourcepacks: String::new(),
            download_dir_shaders: String::new(),
            download_dir_datapacks: String::new(),
            curseforge_api_key: String::new(),
            allow_large_files: false,
            search_history: Vec::new(),
            favorites: Vec::new(),
            profiles: Vec::new(),
            language: "en".to_string(),
        }
    }
}

impl Config {
    /// Загрузить конфиг; при любой ошибке вернуть настройки по умолчанию.
    pub fn load() -> Self {
        Self::load_from(&config_path()).unwrap_or_default()
    }

    pub fn load_from(path: &std::path::Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str::<Config>(&text).ok()
    }

    /// Атомарно сохранить конфиг.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать папку настроек: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Не удалось сериализовать настройки: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("Не удалось записать настройки: {e}"))?;
        if fs::rename(&tmp, path).is_err() {
            // Windows не перезаписывает существующий файл через rename.
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|e| format!("Не удалось сохранить настройки: {e}"))?;
        }
        Ok(())
    }

    /// Папка загрузки с раскрытым `~`.
    pub fn resolved_download_dir(&self) -> PathBuf {
        expand_tilde(&self.download_dir)
    }

    /// Папка загрузки для конкретного типа контента.
    pub fn resolved_download_dir_for(&self, content_type: ContentType) -> PathBuf {
        let dir = match content_type {
            ContentType::Mod => &self.download_dir,
            ContentType::ResourcePack => {
                if self.download_dir_resourcepacks.trim().is_empty() {
                    &self.download_dir
                } else {
                    &self.download_dir_resourcepacks
                }
            }
            ContentType::Shader => {
                if self.download_dir_shaders.trim().is_empty() {
                    &self.download_dir
                } else {
                    &self.download_dir_shaders
                }
            }
            ContentType::DataPack => {
                if self.download_dir_datapacks.trim().is_empty() {
                    &self.download_dir
                } else {
                    &self.download_dir_datapacks
                }
            }
        };
        expand_tilde(dir)
    }
}

/// Папка «Загрузки» по умолчанию с учётом ОС.
pub fn default_download_dir() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        // Учитываем XDG_DOWNLOAD_DIR, если задан.
        if let Some(path) = xdg_download_dir() {
            return path;
        }
    }
    home_dir().join("Downloads")
}

#[cfg(target_os = "linux")]
fn xdg_download_dir() -> Option<PathBuf> {
    // Читаем ~/.config/user-dirs.dirs
    let home = home_dir();
    let file = home.join(".config/user-dirs.dirs");
    let text = std::fs::read_to_string(file).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("XDG_DOWNLOAD_DIR=") {
            let val = rest.trim().trim_matches('"');
            if val.is_empty() {
                return None;
            }
            // $HOME подстановка
            if let Some(rest) = val.strip_prefix("$HOME/") {
                return Some(home.join(rest));
            }
            if val == "$HOME" {
                return Some(home.clone());
            }
            return Some(PathBuf::from(val));
        }
    }
    None
}

/// Папка конфигурации приложения по правилам ОС.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join("AppData/Roaming"));
        base.join("Modfetch")
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Library/Application Support/Modfetch")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        match std::env::var_os("XDG_CONFIG_HOME") {
            Some(xdg) if !xdg.is_empty() => PathBuf::from(xdg).join("modfetch"),
            _ => home_dir().join(".config/modfetch"),
        }
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let cfg = Config::default();
        assert!(cfg.dark);
        assert_eq!(cfg.source, Source::Modrinth);
        assert_eq!(cfg.loader, Loader::Any);
        assert_eq!(cfg.sort, Sort::Relevance);
        assert!(cfg.curseforge_api_key.is_empty());
        assert!(cfg.download_dir.ends_with("Downloads"));
    }

    #[test]
    fn partial_json_fills_defaults() {
        let cfg: Config = serde_json::from_str(r#"{"dark": false}"#).unwrap();
        assert!(!cfg.dark);
        assert_eq!(cfg.source, Source::Modrinth);
        assert_eq!(cfg.loader, Loader::Any);
    }

    #[test]
    fn roundtrip_and_atomic_save() {
        let dir = std::env::temp_dir().join(format!("modfetch-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut cfg = Config {
            dark: false,
            source: Source::CurseForge,
            sort: Sort::Downloads,
            loader: Loader::NeoForge,
            content_type: ContentType::Mod,
            game_version: "1.21.1".into(),
            download_dir: "/tmp/my mods".into(),
            download_dir_resourcepacks: String::new(),
            download_dir_shaders: String::new(),
            download_dir_datapacks: String::new(),
            curseforge_api_key: "secret-key".into(),
            allow_large_files: false,
            search_history: Vec::new(),
            favorites: Vec::new(),
            profiles: Vec::new(),
            language: "ru".to_string(),
        };

        cfg.save_to(&path).unwrap();
        let loaded = Config::load_from(&path).unwrap();
        assert!(!loaded.dark);
        assert_eq!(loaded.source, Source::CurseForge);
        assert_eq!(loaded.loader, Loader::NeoForge);
        assert_eq!(loaded.sort, Sort::Downloads);
        assert_eq!(loaded.game_version, "1.21.1");
        assert_eq!(loaded.download_dir, "/tmp/my mods");
        assert_eq!(loaded.curseforge_api_key, "secret-key");

        // Сохранение поверх существующего файла тоже должно работать.
        cfg.dark = true;
        cfg.save_to(&path).unwrap();
        assert!(Config::load_from(&path).unwrap().dark);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_json_returns_none() {
        let dir = std::env::temp_dir().join(format!("modfetch-broken-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        fs::write(&path, "{not json").unwrap();
        assert!(Config::load_from(&path).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
