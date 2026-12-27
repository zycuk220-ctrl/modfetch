//! Живые интеграционные тесты (нужен доступ в интернет).
//!
//! Запуск: `cargo test --test live_api -- --ignored --nocapture`
//! Для CurseForge дополнительно нужен `CURSEFORGE_API_KEY`.

use modfetch::api::{
    self, download_file, fetch_files, search, ContentType, Loader, SearchQuery, Sort, Source,
};

#[test]
#[ignore = "требует доступ в интернет"]
fn modrinth_search_files_and_download() {
    let query = SearchQuery {
        text: "sodium".into(),
        game_version: "1.21.1".into(),
        loader: Loader::Fabric,
        sort: Sort::Downloads,
        offset: 0,
        limit: 5,
        content_type: ContentType::Mod,
    };
    let page = search(Source::Modrinth, &query, "").expect("поиск Modrinth");
    assert!(!page.items.is_empty(), "ничего не найдено");
    assert!(page.total > 0);
    let sodium = &page.items[0];
    println!("найден мод: {} ({})", sodium.title, sodium.page_url);
    assert_eq!(sodium.source, Source::Modrinth);

    let files = fetch_files(Source::Modrinth, &sodium.id, "1.21.1", Loader::Fabric, "")
        .expect("список файлов Modrinth");
    assert!(!files.is_empty(), "нет файлов для 1.21.1 / Fabric");
    let file = files
        .iter()
        .find(|f| f.url.is_some())
        .expect("нет файла со ссылкой");
    println!("файл: {} ({} байт)", file.filename, file.size.unwrap_or(0));
    assert!(file.loaders.iter().any(|l| l == "fabric"));

    let dir = std::env::temp_dir().join(format!("modfetch-live-{}", std::process::id()));
    let downloaded = download_file(
        file.url.as_deref().unwrap(),
        &dir,
        &file.filename,
        &file.hashes,
        512 * 1024 * 1024,
        None,
    )
    .expect("скачивание файла");
    assert!(downloaded.bytes > 1000);
    assert!(downloaded.path.exists());
    assert_eq!(
        downloaded.path.file_name().unwrap().to_string_lossy(),
        file.filename
    );
    println!(
        "скачано: {} байт -> {}",
        downloaded.bytes,
        downloaded.path.display()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "требует доступ в интернет"]
fn modrinth_bad_loader_filter_returns_empty_or_error() {
    // Заведомо странная версия: API должен вернуть пустой список без падения.
    let query = SearchQuery {
        text: "sodium".into(),
        game_version: "0.0.0-nonexistent".into(),
        loader: Loader::NeoForge,
        sort: Sort::Relevance,
        offset: 0,
        limit: 5,
        content_type: ContentType::Mod,
    };
    let page = search(Source::Modrinth, &query, "").expect("поиск не должен падать");
    assert_eq!(page.items.len(), 0);
    assert_eq!(page.total, 0);
}

#[test]
#[ignore = "требует доступ в интернет и CURSEFORGE_API_KEY"]
fn curseforge_live_search_and_files_if_key_present() {
    let Ok(key) = std::env::var("CURSEFORGE_API_KEY") else {
        eprintln!("CURSEFORGE_API_KEY не задан — пропускаем живой тест CurseForge");
        return;
    };
    let query = SearchQuery {
        text: "jei".into(),
        game_version: "1.21.1".into(),
        loader: Loader::Fabric,
        sort: Sort::Downloads,
        offset: 0,
        limit: 5,
        content_type: ContentType::Mod,
    };
    let page = search(Source::CurseForge, &query, &key).expect("поиск CurseForge");
    assert!(!page.items.is_empty(), "ничего не найдено в CurseForge");
    let first = &page.items[0];
    println!("CurseForge: {} ({})", first.title, first.page_url);

    let files = fetch_files(
        Source::CurseForge,
        &first.id,
        "1.21.1",
        Loader::Fabric,
        &key,
    )
    .expect("файлы CurseForge");
    assert!(!files.is_empty(), "нет файлов CurseForge");
    println!("файлов: {} (первый: {})", files.len(), files[0].filename);
}

#[test]
fn missing_key_is_reported_without_network() {
    let query = SearchQuery {
        text: "jei".into(),
        game_version: String::new(),
        loader: Loader::Any,
        sort: Sort::Relevance,
        offset: 0,
        limit: 5,
        content_type: ContentType::Mod,
    };
    let err = search(Source::CurseForge, &query, "").unwrap_err();
    assert_eq!(err, api::CF_KEY_MISSING);
    let err = fetch_files(Source::CurseForge, "238222", "", Loader::Any, "  ").unwrap_err();
    assert_eq!(err, api::CF_KEY_MISSING);
}
