//! Клиент API CurseForge (https://docs.curseforge.com/rest-api).
//!
//! Для запросов нужен личный API-ключ (заголовок `x-api-key`).

use serde_json::Value;

#[allow(unused_imports)]
use super::{
    build_url, http_json, str_field, string_array, ContentType, Dependency, DependencyType, FileHash,
    HashAlgo, HttpError, Loader, ModFile, ModSummary, ReleaseType, SearchPage, SearchQuery, Sort,
    Source,
};

const BASE: &str = "https://api.curseforge.com/v1";
/// Minecraft в классификации CurseForge.
const MINECRAFT_GAME_ID: u32 = 432;

const PAGE_SIZE_MAX: usize = 50;

fn map_http_error(err: HttpError) -> String {
    match err.status {
        Some(code @ (401 | 403)) => format!(
            "CurseForge отклонил API-ключ (HTTP {code}). Проверьте ключ в настройках — его можно бесплатно получить на console.curseforge.com."
        ),
        Some(429) => "CurseForge временно ограничил частоту запросов (HTTP 429). Попробуйте позже.".to_string(),
        _ => err.message,
    }
}

/// Поле сортировки CurseForge (`ModsSearchSortField`).
fn sort_field(sort: Sort, has_text_query: bool) -> u32 {
    match sort {
        // 13 = Relevancy (актуально для текстового поиска), 2 = Popularity.
        Sort::Relevance => {
            if has_text_query {
                13
            } else {
                2
            }
        }
        Sort::Downloads => 6,
        Sort::Updated => 3,
    }
}

fn search_params(query: &SearchQuery) -> Vec<(&'static str, String)> {
    let text = query.text.trim();
    let game_version = query.game_version.trim();
    let mut params: Vec<(&'static str, String)> = vec![
        ("gameId", MINECRAFT_GAME_ID.to_string()),
        ("classId", query.content_type.curseforge().to_string()),
        ("index", query.offset.to_string()),
        ("pageSize", query.limit.clamp(1, PAGE_SIZE_MAX).to_string()),
        (
            "sortField",
            sort_field(query.sort, !text.is_empty()).to_string(),
        ),
        ("sortOrder", "desc".to_string()),
    ];
    if !text.is_empty() {
        params.push(("searchFilter", text.to_string()));
    }
    if !game_version.is_empty() {
        params.push(("gameVersion", game_version.to_string()));
        // API требует, чтобы фильтр по загрузчику в поиске шёл вместе с gameVersion.
        if let Some(loader) = query.loader.curseforge() {
            params.push(("modLoaderType", loader.to_string()));
        }
    }
    params
}

fn files_params(game_version: &str, loader: Loader) -> Vec<(&'static str, String)> {
    let mut params: Vec<(&'static str, String)> = vec![
        ("index", "0".to_string()),
        ("pageSize", PAGE_SIZE_MAX.to_string()),
    ];
    let game_version = game_version.trim();
    if !game_version.is_empty() {
        params.push(("gameVersion", game_version.to_string()));
    }
    if let Some(loader) = loader.curseforge() {
        params.push(("modLoaderType", loader.to_string()));
    }
    params
}

pub fn search(query: &SearchQuery, api_key: &str) -> Result<SearchPage, String> {
    let url = build_url(&format!("{BASE}/mods/search"), &search_params(query));
    let value = http_json(&url, &[("x-api-key", api_key)]).map_err(map_http_error)?;
    parse_search(&value)
}

pub fn files(
    mod_id: &str,
    game_version: &str,
    loader: Loader,
    api_key: &str,
) -> Result<Vec<ModFile>, String> {
    if mod_id.is_empty() || !mod_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("Некорректный ID мода CurseForge".to_string());
    }
    let url = build_url(
        &format!("{BASE}/mods/{mod_id}/files"),
        &files_params(game_version, loader),
    );
    let value = http_json(&url, &[("x-api-key", api_key)]).map_err(map_http_error)?;
    Ok(parse_files(&value))
}

fn id_to_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

/// Разобрать ответ `/v1/mods/search`.
pub fn parse_search(value: &Value) -> Result<SearchPage, String> {
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| "Неожиданный ответ CurseForge: нет списка data".to_string())?;
    let total = value
        .pointer("/pagination/totalCount")
        .and_then(Value::as_u64)
        .unwrap_or(data.len() as u64) as usize;

    let items = data
        .iter()
        .filter_map(|item| {
            let id = id_to_string(item.get("id"))?;
            let slug = str_field(item, "slug");
            let title = {
                let name = str_field(item, "name");
                if name.is_empty() {
                    slug.clone()
                } else {
                    name
                }
            };
            let author = item
                .get("authors")
                .and_then(Value::as_array)
                .and_then(|authors| {
                    authors.iter().find_map(|a| {
                        let name = str_field(a, "name");
                        if name.is_empty() {
                            None
                        } else {
                            Some(name)
                        }
                    })
                })
                .unwrap_or_else(|| "—".to_string());
            let categories = item
                .get("categories")
                .and_then(Value::as_array)
                .map(|categories| {
                    categories
                        .iter()
                        .filter_map(|c| {
                            let name = str_field(c, "name");
                            if name.is_empty() {
                                None
                            } else {
                                Some(name)
                            }
                        })
                        .take(6)
                        .collect()
                })
                .unwrap_or_default();
            let page_url = {
                let from_api = item
                    .pointer("/links/websiteUrl")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if from_api.starts_with("http") {
                    from_api
                } else {
                    format!("https://www.curseforge.com/minecraft/mc-mods/{slug}")
                }
            };

            Some(ModSummary {
                source: Source::CurseForge,
                id,
                slug,
                title,
                author,
                description: str_field(item, "summary"),
                downloads: item
                    .get("downloadCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                categories,
                page_url,
            })
        })
        .collect();

    Ok(SearchPage { items, total })
}

/// Разобрать ответ `/v1/mods/{id}/files`.
pub fn parse_files(value: &Value) -> Vec<ModFile> {
    let Some(data) = value.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };

    data.iter()
        .filter_map(|file| {
            let filename = str_field(file, "fileName");
            if filename.is_empty() {
                return None;
            }
            let display_name = str_field(file, "displayName");
            let title = if display_name.is_empty() {
                filename.clone()
            } else {
                display_name
            };

            // В gameVersions CurseForge смешивает версии игры, загрузчики и версию Java.
            let mut game_versions = Vec::new();
            let mut loaders = Vec::new();
            for entry in string_array(file.get("gameVersions")) {
                if is_java_version(&entry) {
                    continue;
                }
                if let Some(loader) = loader_from_cf_name(&entry) {
                    if !loaders.contains(&loader) {
                        loaders.push(loader);
                    }
                } else {
                    game_versions.push(entry);
                }
            }

            let release_type = match file.get("releaseType").and_then(Value::as_u64) {
                Some(2) => ReleaseType::Beta,
                Some(3) => ReleaseType::Alpha,
                _ => ReleaseType::Release,
            };

            // Если downloadUrl = null, автор запретил стороннее скачивание — откроем страницу в браузере.
            let url = file
                .get("downloadUrl")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .map(str::to_string);

            // Извлекаем зависимости из file.dependencies.
            let dependencies = parse_dependencies(file.get("dependencies"));

            // Извлекаем хеши из file.hashes.
            let hashes = parse_hashes(file.get("hashes"));

            Some(ModFile {
                title,
                filename,
                game_versions,
                loaders,
                release_type,
                downloads: file
                    .get("downloadCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                size: file.get("fileLength").and_then(Value::as_u64),
                url,
                dependencies,
                hashes,
            })
        })
        .collect()
}

fn is_java_version(entry: &str) -> bool {
    entry
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("java "))
}

fn loader_from_cf_name(name: &str) -> Option<String> {
    match name.to_ascii_lowercase().as_str() {
        "fabric" => Some("fabric".to_string()),
        "forge" => Some("forge".to_string()),
        "neoforge" => Some("neoforge".to_string()),
        "quilt" => Some("quilt".to_string()),
        _ => None,
    }
}

/// Разобрать зависимости из ответа CurseForge.
fn parse_dependencies(value: Option<&Value>) -> Vec<Dependency> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|dep| {
                    let mod_id = id_to_string(dep.get("modId"))?;
                    let dependency_type = match dep.get("relationType").and_then(Value::as_u64) {
                        Some(1) => DependencyType::Incompatible,
                        Some(2) => DependencyType::Embedded,
                        Some(3) => DependencyType::Required,
                        Some(4) => DependencyType::Embedded, // tool
                        Some(5) => DependencyType::Embedded, // include
                        Some(6) => DependencyType::Optional,
                        _ => DependencyType::Required,
                    };
                    Some(Dependency {
                        project_id: mod_id,
                        version_id: None,
                        dependency_type,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Разобрать хеши из ответа CurseForge (file.hashes).
fn parse_hashes(value: Option<&Value>) -> Vec<FileHash> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let algo = match item.get("algo").and_then(Value::as_u64) {
                Some(1) => HashAlgo::Sha1,
                Some(2) => HashAlgo::Md5,
                _ => return None,
            };
            let value = item.get("value").and_then(Value::as_str)?.to_string();
            if value.is_empty() {
                return None;
            }
            Some(FileHash { algo, value })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str, version: &str, loader: Loader) -> SearchQuery {
        SearchQuery {
            text: text.to_string(),
            game_version: version.to_string(),
            loader,
            sort: Sort::Relevance,
            offset: 20,
            limit: 20,
            content_type: ContentType::Mod,
        }
    }

    fn param<'a>(params: &'a [(&str, String)], key: &str) -> Option<&'a str> {
        params
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn builds_search_params_with_version_and_loader() {
        let params = search_params(&query("jei", "1.21.1", Loader::Fabric));
        assert_eq!(param(&params, "gameId"), Some("432"));
        assert_eq!(param(&params, "classId"), Some("6"));
        assert_eq!(param(&params, "index"), Some("20"));
        assert_eq!(param(&params, "pageSize"), Some("20"));
        assert_eq!(param(&params, "searchFilter"), Some("jei"));
        assert_eq!(param(&params, "gameVersion"), Some("1.21.1"));
        assert_eq!(param(&params, "modLoaderType"), Some("4"));
        assert_eq!(param(&params, "sortField"), Some("13"));
        assert_eq!(param(&params, "sortOrder"), Some("desc"));
    }

    #[test]
    fn loader_is_only_sent_with_game_version_in_search() {
        let params = search_params(&query("", "", Loader::NeoForge));
        assert_eq!(param(&params, "modLoaderType"), None);
        assert_eq!(param(&params, "gameVersion"), None);
        assert_eq!(param(&params, "searchFilter"), None);
        // Пустой запрос + релевантность = популярность.
        assert_eq!(param(&params, "sortField"), Some("2"));
    }

    #[test]
    fn sort_fields() {
        assert_eq!(sort_field(Sort::Downloads, true), 6);
        assert_eq!(sort_field(Sort::Updated, true), 3);
        assert_eq!(sort_field(Sort::Relevance, true), 13);
        assert_eq!(sort_field(Sort::Relevance, false), 2);
    }

    #[test]
    fn files_params_include_filters() {
        let params = files_params("1.21.1", Loader::Quilt);
        assert_eq!(param(&params, "pageSize"), Some("50"));
        assert_eq!(param(&params, "gameVersion"), Some("1.21.1"));
        assert_eq!(param(&params, "modLoaderType"), Some("5"));

        let params = files_params("", Loader::Any);
        assert_eq!(param(&params, "gameVersion"), None);
        assert_eq!(param(&params, "modLoaderType"), None);
    }

    #[test]
    fn parses_search_response() {
        let json: Value = serde_json::from_str(
            r#"{
              "data": [
                {
                  "id": 238222,
                  "name": "Just Enough Items (JEI)",
                  "slug": "jei",
                  "summary": "View Items and Recipes",
                  "downloadCount": 123456789,
                  "authors": [{"name": "mezz"}, {"name": "other"}],
                  "categories": [{"name": "API and Library"}, {"name": "Map and Information"}],
                  "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/jei"}
                },
                {
                  "id": 999,
                  "name": "No Links Mod",
                  "slug": "no-links",
                  "summary": "summary",
                  "downloadCount": 1
                }
              ],
              "pagination": {"index": 0, "pageSize": 20, "resultCount": 2, "totalCount": 42}
            }"#,
        )
        .unwrap();

        let page = parse_search(&json).unwrap();
        assert_eq!(page.total, 42);
        assert_eq!(page.items.len(), 2);

        let jei = &page.items[0];
        assert_eq!(jei.source, Source::CurseForge);
        assert_eq!(jei.id, "238222");
        assert_eq!(jei.title, "Just Enough Items (JEI)");
        assert_eq!(jei.author, "mezz");
        assert_eq!(jei.downloads, 123_456_789);
        assert_eq!(
            jei.categories,
            vec!["API and Library", "Map and Information"]
        );
        assert_eq!(
            jei.page_url,
            "https://www.curseforge.com/minecraft/mc-mods/jei"
        );

        let fallback = &page.items[1];
        assert_eq!(fallback.author, "—");
        assert_eq!(
            fallback.page_url,
            "https://www.curseforge.com/minecraft/mc-mods/no-links"
        );
    }

    #[test]
    fn parses_files_response() {
        let json: Value = serde_json::from_str(
            r#"{
              "data": [
                {
                  "id": 5678901,
                  "modId": 238222,
                  "displayName": "JEI 19.0.0.1 for 1.21.1",
                  "fileName": "jei-1.21.1-19.0.0.1.jar",
                  "releaseType": 1,
                  "fileLength": 1234567,
                  "downloadCount": 1000,
                  "downloadUrl": "https://edge.forgecdn.net/files/5678/901/jei.jar",
                  "gameVersions": ["1.21.1", "NeoForge", "Java 21"]
                },
                {
                  "id": 123,
                  "displayName": "Old beta",
                  "fileName": "jei-old.jar",
                  "releaseType": 2,
                  "fileLength": 100,
                  "downloadCount": 5,
                  "downloadUrl": null,
                  "gameVersions": ["1.20.1", "Forge", "Java 17"]
                },
                {
                  "displayName": "No file name",
                  "fileName": ""
                }
              ]
            }"#,
        )
        .unwrap();

        let files = parse_files(&json);
        assert_eq!(files.len(), 2);

        let first = &files[0];
        assert_eq!(first.title, "JEI 19.0.0.1 for 1.21.1");
        assert_eq!(first.filename, "jei-1.21.1-19.0.0.1.jar");
        assert_eq!(first.release_type, ReleaseType::Release);
        assert_eq!(first.size, Some(1_234_567));
        assert_eq!(first.game_versions, vec!["1.21.1"]);
        assert_eq!(first.loaders, vec!["neoforge"]);
        assert_eq!(
            first.url.as_deref(),
            Some("https://edge.forgecdn.net/files/5678/901/jei.jar")
        );

        let second = &files[1];
        assert_eq!(second.release_type, ReleaseType::Beta);
        assert_eq!(second.url, None);
        assert_eq!(second.game_versions, vec!["1.20.1"]);
        assert_eq!(second.loaders, vec!["forge"]);
    }

    #[test]
    fn rejects_non_numeric_mod_id() {
        let err = files("../etc/passwd", "", Loader::Any, "key").unwrap_err();
        assert!(err.contains("Некорректный ID"));
    }
}
