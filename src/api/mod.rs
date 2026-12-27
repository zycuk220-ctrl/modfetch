//! Сетевой слой: поиск и скачивание модов с Modrinth и CurseForge.

//! Все функции этого модуля требуют внимания к результату (используйте `?` или `.unwrap()`).

pub mod curseforge;
pub mod modrinth;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Описание клиента для User-Agent (Modrinth просит осмысленный User-Agent).
pub const USER_AGENT: &str = concat!(
    "Modfetch/",
    env!("CARGO_PKG_VERSION"),
    " (open-source Minecraft mod downloader)"
);

/// Сообщение, если пользователь пытается работать с CurseForge без API-ключа.
pub const CF_KEY_MISSING: &str = "Для CurseForge нужен бесплатный API-ключ. Откройте настройки и вставьте ключ с console.curseforge.com.";

/// Максимальный размер скачиваемого файла (защита от гигантских ответов).
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Modrinth,
    CurseForge,
}

/// Тип контента для поиска.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    #[default]
    Mod,
    ResourcePack,
    Shader,
    DataPack,
}

impl ContentType {
    pub fn label(self) -> &'static str {
        match self {
            ContentType::Mod => "Моды",
            ContentType::ResourcePack => "Ресурс-паки",
            ContentType::Shader => "Шейдеры",
            ContentType::DataPack => "Дата-паки",
        }
    }

    /// project_type для Modrinth API.
    pub fn modrinth(self) -> &'static str {
        match self {
            ContentType::Mod => "mod",
            ContentType::ResourcePack => "resourcepack",
            ContentType::Shader => "shader",
            ContentType::DataPack => "datapack",
        }
    }

    /// classId для CurseForge API.
    pub fn curseforge(self) -> u32 {
        match self {
            ContentType::Mod => 6,
            ContentType::ResourcePack => 12,
            ContentType::Shader => 6552,
            ContentType::DataPack => 6945, // may vary
        }
    }

    /// Имеет ли тип контента загрузчики (Fabric, Forge и т.д.).
    pub fn has_loaders(self) -> bool {
        matches!(self, ContentType::Mod)
    }
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Modrinth => "Modrinth",
            Source::CurseForge => "CurseForge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    #[default]
    Any,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
}

impl Loader {
    pub const ALL: [Loader; 5] = [
        Loader::Any,
        Loader::Fabric,
        Loader::Forge,
        Loader::NeoForge,
        Loader::Quilt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Loader::Any => "Любой",
            Loader::Fabric => "Fabric",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Quilt => "Quilt",
        }
    }

    pub fn modrinth(self) -> Option<&'static str> {
        match self {
            Loader::Any => None,
            Loader::Fabric => Some("fabric"),
            Loader::Forge => Some("forge"),
            Loader::NeoForge => Some("neoforge"),
            Loader::Quilt => Some("quilt"),
        }
    }

    /// ModLoaderType из CurseForge API: 1 Forge, 4 Fabric, 5 Quilt, 6 NeoForge.
    pub fn curseforge(self) -> Option<u32> {
        match self {
            Loader::Any => None,
            Loader::Forge => Some(1),
            Loader::Fabric => Some(4),
            Loader::NeoForge => Some(6),
            Loader::Quilt => Some(5),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Relevance,
    Downloads,
    Updated,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Relevance, Sort::Downloads, Sort::Updated];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Relevance => "По релевантности",
            Sort::Downloads => "По загрузкам",
            Sort::Updated => "Сначала обновлённые",
        }
    }

    pub fn modrinth_index(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Updated => "updated",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseType {
    Release,
    Beta,
    Alpha,
}

impl ReleaseType {
    pub fn label(self) -> &'static str {
        match self {
            ReleaseType::Release => "Релиз",
            ReleaseType::Beta => "Бета",
            ReleaseType::Alpha => "Альфа",
        }
    }
}

/// Карточка мода в результатах поиска.
#[derive(Clone, Debug)]
pub struct ModSummary {
    pub source: Source,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub page_url: String,
}

/// Тип зависимости мода.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyType {
    Required,
    Optional,
    Incompatible,
    Embedded,
}

impl DependencyType {
    pub fn label(self) -> &'static str {
        match self {
            DependencyType::Required => "обязательная",
            DependencyType::Optional => "опциональная",
            DependencyType::Incompatible => "несовместимая",
            DependencyType::Embedded => "встроенная",
        }
    }
}

/// Зависимость мода.
#[derive(Clone, Debug)]
pub struct Dependency {
    pub project_id: String,
    pub version_id: Option<String>,
    pub dependency_type: DependencyType,
}

/// Алгоритм хеширования для проверки целостности.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgo {
    Sha1,
    Sha512,
    Md5,
}

impl HashAlgo {
    pub fn label(self) -> &'static str {
        match self {
            HashAlgo::Sha1 => "SHA-1",
            HashAlgo::Sha512 => "SHA-512",
            HashAlgo::Md5 => "MD5",
        }
    }
}

/// Хеш файла для проверки целостности.
#[derive(Clone, Debug)]
pub struct FileHash {
    pub algo: HashAlgo,
    pub value: String,
}

/// Файл (версия) мода, доступный для скачивания.
#[derive(Clone, Debug)]
pub struct ModFile {
    pub title: String,
    pub filename: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub release_type: ReleaseType,
    pub downloads: u64,
    pub size: Option<u64>,
    /// Прямая ссылка на файл; `None`, если автор запретил стороннее скачивание.
    pub url: Option<String>,
    /// Зависимости мода (требуемые, опциональные и т.д.).
    pub dependencies: Vec<Dependency>,
    /// Хеши файла для проверки целостности.
    pub hashes: Vec<FileHash>,
}

#[derive(Clone, Debug)]
pub struct SearchQuery {
    pub text: String,
    pub game_version: String,
    pub loader: Loader,
    pub sort: Sort,
    pub offset: usize,
    pub limit: usize,
    pub content_type: ContentType,
}

#[derive(Clone, Debug)]
pub struct SearchPage {
    pub items: Vec<ModSummary>,
    pub total: usize,
}

#[derive(Clone, Debug)]
pub struct Downloaded {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct ModUpdate {
    pub old_filename: String,
    pub new_file: ModFile,
    pub new_version: String,
}

/// Поиск модов в выбранном источнике.
///
/// # Returns
/// `Ok(SearchPage)` с результатами или `Err(String)` в случае ошибки API.
#[must_use = "проверьте результат поиска на наличие ошибок"]
pub fn search(source: Source, query: &SearchQuery, cf_api_key: &str) -> Result<SearchPage, String> {
    match source {
        Source::Modrinth => modrinth::search(query),
        Source::CurseForge => {
            let key = cf_api_key.trim();
            if key.is_empty() {
                return Err(CF_KEY_MISSING.to_string());
            }
            curseforge::search(query, key)
        }
    }
}

/// Список файлов (версий) конкретного мода.
///
/// # Returns
/// `Ok(Vec<ModFile>)` с найденными файлами или `Err(String)` при ошибке.
#[must_use = "проверьте результат на наличие ошибок API"]
pub fn fetch_files(
    source: Source,
    mod_id: &str,
    game_version: &str,
    loader: Loader,
    cf_api_key: &str,
) -> Result<Vec<ModFile>, String> {
    match source {
        Source::Modrinth => modrinth::files(mod_id, game_version, loader),
        Source::CurseForge => {
            let key = cf_api_key.trim();
            if key.is_empty() {
                return Err(CF_KEY_MISSING.to_string());
            }
            curseforge::files(mod_id, game_version, loader, key)
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub(crate) struct HttpError {
    pub status: Option<u16>,
    pub message: String,
}

pub(crate) fn http_json(url: &str, headers: &[(&str, &str)]) -> Result<Value, HttpError> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build();

    let mut request = agent.get(url).set("Accept", "application/json");
    for (name, value) in headers {
        request = request.set(name, value);
    }

    match request.call() {
        Ok(response) => response.into_json::<Value>().map_err(|e| HttpError {
            status: None,
            message: format!("Некорректный ответ сервера: {e}"),
        }),
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            let detail = extract_api_error(&body);
            let message = if detail.is_empty() {
                format!("Сервер вернул ошибку HTTP {code}")
            } else {
                format!("Сервер вернул ошибку HTTP {code}: {detail}")
            };
            Err(HttpError {
                status: Some(code),
                message,
            })
        }
        Err(ureq::Error::Transport(err)) => Err(HttpError {
            status: None,
            message: format!("Нет соединения с сервером: {err}"),
        }),
    }
}

/// Достать человекочитаемое сообщение об ошибке из тела ответа API.
fn extract_api_error(body: &str) -> String {
    let parsed = serde_json::from_str::<Value>(body).ok();
    if let Some(value) = parsed {
        let candidate = value
            .get("errorMessage")
            .and_then(Value::as_str)
            .or_else(|| value.get("error").and_then(Value::as_str))
            .or_else(|| value.get("message").and_then(Value::as_str))
            .or_else(|| value.pointer("/errors/0/message").and_then(Value::as_str))
            .or_else(|| value.pointer("/errors/0").and_then(Value::as_str))
            .or_else(|| value.get("detail").and_then(Value::as_str));
        if let Some(text) = candidate {
            return truncate_chars(text.trim(), 200);
        }
    }
    truncate_chars(body.trim(), 160)
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max).collect();
        out.push('…');
        out
    }
}

/// Скачать файл во временный `.part`, затем переименовать в итоговый.
///
/// После загрузки, если переданы хеши, проверяет целостность файла.
///
/// # Returns
/// `Ok(Downloaded)` с сохраненным файлом или `Err(String)` при ошибке.
#[must_use = "проверьте результат загрузки"]
pub fn download_file(
    url: &str,
    dir: &Path,
    filename: &str,
    hashes: &[FileHash],
    max_bytes: u64,
    progress: Option<std::sync::mpsc::Sender<(u64, u64)>>,
) -> Result<Downloaded, String> {
    let safe_name = sanitize_filename(filename);
    if safe_name.is_empty() {
        return Err("Некорректное имя файла".to_string());
    }

    fs::create_dir_all(dir)
        .map_err(|e| format!("Не удалось создать папку {}: {e}", dir.display()))?;

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(USER_AGENT)
        .build();

    let response = agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(404, _) => "Файл не найден на сервере (404)".to_string(),
        ureq::Error::Status(403, _) => "Сервер запретил скачивание (403)".to_string(),
        ureq::Error::Status(code, _) => format!("Сервер вернул ошибку HTTP {code}"),
        other => format!("Ошибка загрузки: {other}"),
    })?;

    let content_length = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(len) = content_length {
        if len > max_bytes {
            return Err("Файл слишком большой для загрузки".to_string());
        }
    }

    let capacity = content_length.unwrap_or(0).min(16 * 1024 * 1024) as usize;
    let mut bytes = Vec::with_capacity(capacity);
    let mut reader = response.into_reader();
    let mut buf = [0u8; 8192];
    let total = content_length.unwrap_or(0);
    let mut downloaded: u64 = 0;
    loop {
        if downloaded > max_bytes {
            return Err("Файл слишком большой для загрузки".to_string());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Обрыв соединения при загрузке: {e}"))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        downloaded += n as u64;
        if let Some(ref tx) = progress {
            let _ = tx.send((downloaded, total));
        }
    }
    if downloaded > max_bytes {
        return Err("Файл слишком большой для загрузки".to_string());
    }

    if bytes.is_empty() {
        return Err("Сервер вернул пустой файл".to_string());
    }
    if bytes.is_empty() {
        return Err("Сервер вернул пустой файл".to_string());
    }

    let dest = dir.join(&safe_name);
    let part = dir.join(format!("{safe_name}.part"));
    fs::write(&part, &bytes).map_err(|e| format!("Не удалось записать файл: {e}"))?;

    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    if let Err(e) = fs::rename(&part, &dest) {
        let _ = fs::remove_file(&part);
        return Err(format!("Не удалось сохранить файл: {e}"));
    }

    // Проверка целостности файла по хешу.
    if !hashes.is_empty() {
        if let Err(err) = verify_file_hash(&dest, hashes) {
            // Удаляем поврежденный файл.
            let _ = fs::remove_file(&dest);
            return Err(format!("Файл повреждён: {err}"));
        }
    }

    Ok(Downloaded {
        path: dest,
        bytes: bytes.len() as u64,
    })
}

/// Проверить целостность файла по одному из хешей.
pub fn verify_file_hash(path: &Path, hashes: &[FileHash]) -> Result<(), String> {
    use sha1::Sha1;
    use sha2::{Digest, Sha512};

    let data = fs::read(path).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;

    for hash in hashes {
        let computed = match hash.algo {
            HashAlgo::Sha1 => {
                let mut hasher = Sha1::new();
                hasher.update(&data);
                format!("{:x}", hasher.finalize())
            }
            HashAlgo::Sha512 => {
                let mut hasher = Sha512::new();
                hasher.update(&data);
                format!("{:x}", hasher.finalize())
            }
            HashAlgo::Md5 => {
                let hash = md5::compute(&data);
                format!("{:x}", hash)
            }
        };
        if computed.eq_ignore_ascii_case(&hash.value) {
            return Ok(());
        }
    }

    Err("Хеш не совпал ни с одним из ожидаемых".to_string())
}

/// Проверить, существует ли файл в папке загрузки.
pub fn file_exists_in_dir(dir: &Path, filename: &str) -> bool {
    let safe_name = sanitize_filename(filename);
    if safe_name.is_empty() {
        return false;
    }
    dir.join(&safe_name).exists()
}

/// Получить список установленных модов (jar-файлов) в папке.
pub fn list_installed_mods(dir: &Path) -> Vec<String> {
    let mut mods = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension() {
                    if ext == "jar" || ext == "zip" {
                        if let Some(name) = path.file_name() {
                            mods.push(name.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }
    mods.sort();
    mods
}

/// Удалить один установленный файл (только .jar/.zip, безопасное имя).
pub fn delete_installed_file(dir: &Path, filename: &str) -> Result<(), String> {
    let safe = sanitize_filename(filename);
    if safe.is_empty() {
        return Err("Некорректное имя файла".to_string());
    }
    let path = dir.join(&safe);
    if !path.is_file() {
        return Err("Файл не найден".to_string());
    }
    // Разрешаем удалять только jar/zip, как и в list_installed_mods.
    match path.extension().and_then(|e| e.to_str()) {
        Some("jar") | Some("zip") => {}
        _ => return Err("Неподдерживаемый тип файла".to_string()),
    }
    fs::remove_file(&path).map_err(|e| format!("Не удалось удалить: {e}"))
}

/// Оставить от имени файла только безопасное имя без каталогов.
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        String::new()
    } else {
        trimmed.to_string()
    }
}

// ---------------------------------------------------------------------------
// URL helpers
// ---------------------------------------------------------------------------

/// Проверить последнюю версию Modfetch на GitHub.
pub fn check_latest_version() -> Option<String> {
    let url = "https://api.github.com/repos/zycuk220-ctrl/modfetch/releases/latest";
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .user_agent(USER_AGENT)
        .build();
    let response = agent
        .get(url)
        .set("Accept", "application/json")
        .call()
        .ok()?;
    let value: Value = response.into_json().ok()?;
    value
        .get("tag_name")
        .and_then(Value::as_str)
        .map(|s| s.trim_start_matches('v').to_string())
}

/// Percent-encoding для значений query-параметров (RFC 3986 unreserved).
pub fn encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

/// Собрать URL с query-параметрами.
///
/// Процент-encoding производится в соответствии с RFC 3986 для неу escape-символов.
/// Пустые параметры возвращают базовый URL без изменений.
pub(crate) fn build_url(base: &str, params: &[(&str, String)]) -> String {
    if params.is_empty() {
        return base.to_string();
    }
    let query = params
        .iter()
        .map(|(key, value)| format!("{}={}", encode_component(key), encode_component(value)))
        .collect::<Vec<_>>()
        .join("&");
    if base.contains('?') {
        format!("{base}&{query}")
    } else {
        format!("{base}?{query}")
    }
}

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

pub(crate) fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub(crate) fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_components() {
        assert_eq!(encode_component("sodium extra"), "sodium%20extra");
        assert_eq!(encode_component("1.21.1"), "1.21.1");
        assert_eq!(encode_component("a+b&c=d"), "a%2Bb%26c%3Dd");
        assert_eq!(encode_component("π"), "%CF%80");
    }

    #[test]
    fn builds_urls() {
        assert_eq!(build_url("https://x.test/a", &[]), "https://x.test/a");
        assert_eq!(
            build_url(
                "https://x.test/a",
                &[("q", "hello world".into()), ("limit", "20".into())]
            ),
            "https://x.test/a?q=hello%20world&limit=20"
        );
    }

    #[test]
    fn sanitizes_filenames() {
        assert_eq!(
            sanitize_filename("sodium-fabric-0.6.jar"),
            "sodium-fabric-0.6.jar"
        );
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("dir\\evil?.jar"), "evil_.jar");
        assert_eq!(sanitize_filename(".."), "");
        assert_eq!(sanitize_filename(""), "");
    }

    #[test]
    fn extracts_api_errors() {
        assert_eq!(
            extract_api_error(r#"{"error":"not found","description":"..."}"#),
            "not found"
        );
        assert_eq!(
            extract_api_error(r#"{"errors":[{"message":"invalid key"}]}"#),
            "invalid key"
        );
        assert_eq!(
            extract_api_error(r#"{"errorMessage":"API key required"}"#),
            "API key required"
        );
        assert_eq!(extract_api_error("plain error"), "plain error");
    }

    #[test]
    fn loaders_and_sort_map_to_api_values() {
        assert_eq!(Loader::Fabric.modrinth(), Some("fabric"));
        assert_eq!(Loader::NeoForge.curseforge(), Some(6));
        assert_eq!(Loader::Any.modrinth(), None);
        assert_eq!(Sort::Relevance.modrinth_index(), "relevance");
        assert_eq!(Sort::Downloads.modrinth_index(), "downloads");
        assert_eq!(Sort::Updated.modrinth_index(), "updated");
    }
}
