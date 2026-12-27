//! Клиент открытого API Modrinth v2 (https://docs.modrinth.com/api/).

use serde_json::Value;

use super::{
    build_url, encode_component, http_json, str_field, string_array, Dependency, DependencyType,
    FileHash, HashAlgo, HttpError, Loader, ModFile, ModSummary, ReleaseType, SearchPage,
    SearchQuery, Source,
};

const BASE: &str = "https://api.modrinth.com/v2";

/// Сколько версий максимум отдаём в окно выбора файла.
const MAX_VERSIONS: usize = 150;

fn map_http_error(err: HttpError) -> String {
    match err.status {
        Some(429) => {
            "Modrinth временно ограничил частоту запросов (HTTP 429). Попробуйте через минуту."
                .to_string()
        }
        _ => err.message,
    }
}

/// Оставить в строке только безопасные для facet/JSON символы.
fn sanitize_facet_value(input: &str) -> String {
    input
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        .collect()
}

pub fn search(query: &SearchQuery) -> Result<SearchPage, String> {
    let version = sanitize_facet_value(&query.game_version);
    let mut facets = vec![format!(
        r#"["project_type:{}"]"#,
        query.content_type.modrinth()
    )];
    if !version.is_empty() {
        facets.push(format!(r#"["versions:{version}"]"#));
    }
    if let Some(loader) = query.loader.modrinth() {
        facets.push(format!(r#"["categories:{loader}"]"#));
    }

    let url = format!(
        "{BASE}/search?query={}&limit={}&offset={}&index={}&facets={}",
        encode_component(query.text.trim()),
        query.limit.clamp(1, 100),
        query.offset,
        query.sort.modrinth_index(),
        encode_component(&format!("[{}]", facets.join(","))),
    );

    let value = http_json(&url, &[]).map_err(map_http_error)?;
    parse_search(&value)
}

pub fn files(project_id: &str, game_version: &str, loader: Loader) -> Result<Vec<ModFile>, String> {
    let version = sanitize_facet_value(game_version);
    let mut params: Vec<(&str, String)> = Vec::new();
    if !version.is_empty() {
        params.push(("game_versions", format!(r#"["{version}"]"#)));
    }
    if let Some(loader) = loader.modrinth() {
        params.push(("loaders", format!(r#"["{loader}"]"#)));
    }

    let url = build_url(
        &format!("{BASE}/project/{}/version", encode_component(project_id)),
        &params,
    );
    let value = http_json(&url, &[]).map_err(map_http_error)?;
    let mut files = parse_versions(&value);
    files.truncate(MAX_VERSIONS);
    Ok(files)
}

/// Разобрать ответ `/v2/search`.
pub fn parse_search(value: &Value) -> Result<SearchPage, String> {
    let hits = value
        .get("hits")
        .and_then(Value::as_array)
        .ok_or_else(|| "Неожиданный ответ Modrinth: нет списка hits".to_string())?;
    let total = value
        .get("total_hits")
        .and_then(Value::as_u64)
        .unwrap_or(hits.len() as u64) as usize;
    let items = hits.iter().filter_map(parse_hit).collect();
    Ok(SearchPage { items, total })
}

fn parse_hit(hit: &Value) -> Option<ModSummary> {
    let id = str_field(hit, "project_id");
    if id.is_empty() {
        return None;
    }
    let slug = str_field(hit, "slug");
    let title = {
        let title = str_field(hit, "title");
        if title.is_empty() {
            slug.clone()
        } else {
            title
        }
    };
    let author = {
        let author = str_field(hit, "author");
        if author.is_empty() {
            str_field(hit, "organization")
        } else {
            author
        }
    };
    let categories = hit
        .get("display_categories")
        .or_else(|| hit.get("categories"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let page_url = if slug.is_empty() {
        format!("https://modrinth.com/project/{id}")
    } else {
        format!("https://modrinth.com/mod/{slug}")
    };

    Some(ModSummary {
        source: Source::Modrinth,
        id,
        slug,
        title,
        author,
        description: str_field(hit, "description"),
        downloads: hit.get("downloads").and_then(Value::as_u64).unwrap_or(0),
        categories,
        page_url,
    })
}

/// Разобрать ответ `/v2/project/{id}/version`.
pub fn parse_versions(value: &Value) -> Vec<ModFile> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|version| {
            let files = version.get("files").and_then(Value::as_array)?;
            let file = files
                .iter()
                .find(|f| f.get("primary").and_then(Value::as_bool) == Some(true))
                .or_else(|| files.first())?;

            let filename = str_field(file, "filename");
            let url = str_field(file, "url");
            if filename.is_empty() || url.is_empty() {
                return None;
            }

            let version_number = str_field(version, "version_number");
            let display_name = str_field(version, "name");
            let title = if version_number.is_empty() {
                if display_name.is_empty() {
                    filename.clone()
                } else {
                    display_name
                }
            } else {
                version_number
            };

            let release_type = match str_field(version, "version_type").as_str() {
                "beta" => ReleaseType::Beta,
                "alpha" => ReleaseType::Alpha,
                _ => ReleaseType::Release,
            };

            // Извлекаем зависимости из version.dependencies.
            let dependencies = parse_dependencies(version.get("dependencies"));

            // Извлекаем хеши из file.hashes.
            let hashes = parse_hashes(file.get("hashes"));

            Some(ModFile {
                title,
                filename,
                game_versions: string_array(version.get("game_versions")),
                loaders: string_array(version.get("loaders")),
                release_type,
                downloads: version
                    .get("downloads")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                size: file.get("size").and_then(Value::as_u64),
                url: Some(url),
                dependencies,
                hashes,
            })
        })
        .collect()
}

/// Разобрать зависимости из ответа Modrinth.
fn parse_dependencies(value: Option<&Value>) -> Vec<Dependency> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|dep| {
                    let project_id = str_field(dep, "project_id");
                    if project_id.is_empty() {
                        return None;
                    }
                    let version_id = {
                        let v = str_field(dep, "version_id");
                        if v.is_empty() {
                            None
                        } else {
                            Some(v)
                        }
                    };
                    let dependency_type = match str_field(dep, "dependency_type").as_str() {
                        "required" => DependencyType::Required,
                        "optional" => DependencyType::Optional,
                        "incompatible" => DependencyType::Incompatible,
                        "embedded" => DependencyType::Embedded,
                        _ => DependencyType::Required,
                    };
                    Some(Dependency {
                        project_id,
                        version_id,
                        dependency_type,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Разобрать хеши из ответа Modrinth (file.hashes).
fn parse_hashes(value: Option<&Value>) -> Vec<FileHash> {
    let Some(obj) = value.and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut hashes = Vec::new();
    if let Some(sha1) = obj.get("sha1").and_then(Value::as_str) {
        hashes.push(FileHash {
            algo: HashAlgo::Sha1,
            value: sha1.to_string(),
        });
    }
    if let Some(sha512) = obj.get("sha512").and_then(Value::as_str) {
        hashes.push(FileHash {
            algo: HashAlgo::Sha512,
            value: sha512.to_string(),
        });
    }
    if let Some(md5) = obj.get("md5").and_then(Value::as_str) {
        hashes.push(FileHash {
            algo: HashAlgo::Md5,
            value: md5.to_string(),
        });
    }
    hashes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_response() {
        let json: Value = serde_json::from_str(
            r#"{
              "hits": [
                {
                  "project_id": "AANobbMI",
                  "slug": "sodium",
                  "title": "Sodium",
                  "author": "jellysquid3",
                  "description": "Fast rendering engine",
                  "downloads": 269823137,
                  "display_categories": ["fabric", "neoforge", "optimization"],
                  "project_type": "mod"
                },
                {"title": "Без id — пропускаем"}
              ],
              "offset": 0,
              "limit": 20,
              "total_hits": 55
            }"#,
        )
        .unwrap();

        let page = parse_search(&json).unwrap();
        assert_eq!(page.total, 55);
        assert_eq!(page.items.len(), 1);
        let item = &page.items[0];
        assert_eq!(item.source, Source::Modrinth);
        assert_eq!(item.id, "AANobbMI");
        assert_eq!(item.title, "Sodium");
        assert_eq!(item.author, "jellysquid3");
        assert_eq!(item.downloads, 269_823_137);
        assert_eq!(item.categories, vec!["fabric", "neoforge", "optimization"]);
        assert_eq!(item.page_url, "https://modrinth.com/mod/sodium");
    }

    #[test]
    fn parses_versions_and_picks_primary_file() {
        let json: Value = serde_json::from_str(
            r#"[
              {
                "name": "Sodium 0.6.5 for Fabric 1.21.1",
                "version_number": "mc1.21.1-0.6.5-fabric",
                "version_type": "release",
                "game_versions": ["1.21.1", "1.21"],
                "loaders": ["fabric"],
                "downloads": 12345,
                "files": [
                  {"filename": "sodium-extra.jar", "url": "https://cdn.example/extra.jar", "primary": false, "size": 10},
                  {"filename": "sodium-0.6.5.jar", "url": "https://cdn.example/sodium.jar", "primary": true, "size": 2048}
                ]
              },
              {
                "name": "Sodium beta",
                "version_number": "0.7.0-beta",
                "version_type": "beta",
                "game_versions": ["1.21.2"],
                "loaders": ["fabric"],
                "files": [{"filename": "sodium-beta.jar", "url": "https://cdn.example/beta.jar", "size": 4096}]
              },
              {
                "name": "Broken — без файлов",
                "version_number": "0",
                "files": []
              }
            ]"#,
        )
        .unwrap();

        let files = parse_versions(&json);
        assert_eq!(files.len(), 2);

        let first = &files[0];
        assert_eq!(first.title, "mc1.21.1-0.6.5-fabric");
        assert_eq!(first.filename, "sodium-0.6.5.jar");
        assert_eq!(first.url.as_deref(), Some("https://cdn.example/sodium.jar"));
        assert_eq!(first.size, Some(2048));
        assert_eq!(first.release_type, ReleaseType::Release);
        assert_eq!(first.game_versions, vec!["1.21.1", "1.21"]);
        assert_eq!(first.downloads, 12345);

        // Если primary не помечен, берётся первый файл.
        assert_eq!(files[1].filename, "sodium-beta.jar");
        assert_eq!(files[1].release_type, ReleaseType::Beta);
    }

    #[test]
    fn sanitizes_facets() {
        assert_eq!(sanitize_facet_value(" 1.21.1 "), "1.21.1");
        assert_eq!(sanitize_facet_value("1.21.1\"]"), "1.21.1");
    }
}
