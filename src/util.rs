//! Форматирование чисел, работа с путями и открытие ссылок в браузере.

use std::path::{Path, PathBuf};

/// Компактное число загрузок: 1234 -> "1,2 тыс.", 269823137 -> "269,8 млн".
pub fn human_count(n: u64) -> String {
    if n >= 1_000_000_000 {
        format_decimal(n as f64 / 1_000_000_000.0, "млрд")
    } else if n >= 1_000_000 {
        format_decimal(n as f64 / 1_000_000.0, "млн")
    } else if n >= 1_000 {
        format_decimal(n as f64 / 1_000.0, "тыс.")
    } else {
        n.to_string()
    }
}

fn format_decimal(value: f64, suffix: &str) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    let text = format!("{rounded:.1}").replace('.', ",");
    let text = text.trim_end_matches(",0").to_string();
    format!("{text} {suffix}")
}

/// Размер файла: 2228088 -> "2,1 МБ".
pub fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} МБ", b / MB).replace('.', ",")
    } else if b >= KB {
        format!("{:.0} КБ", b / KB)
    } else {
        format!("{bytes} Б")
    }
}

/// Убрать переносы строк и лишние пробелы.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Обрезать текст до `max_chars` символов по границе слова, добавив многоточие.
pub fn shorten(text: &str, max_chars: usize) -> String {
    let text = one_line(text);
    if text.chars().count() <= max_chars {
        return text;
    }
    let mut out = String::new();
    for ch in text.chars().take(max_chars) {
        out.push(ch);
    }
    if let Some(pos) = out.rfind(' ') {
        if pos > max_chars / 2 {
            out.truncate(pos);
        }
    }
    out.push('…');
    out
}

/// Домашняя директория пользователя.
pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    let key = "USERPROFILE";
    #[cfg(not(windows))]
    let key = "HOME";

    std::env::var_os(key)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Превратить "~/mods" в "/home/user/mods". Остальные пути не трогаем.
pub fn expand_tilde(path: &str) -> PathBuf {
    let path = path.trim();
    if path == "~" {
        return home_dir();
    }
    if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(path)
}

/// Показать путь пользователю, заменив домашнюю директорию на `~`.
pub fn display_path(path: &Path) -> String {
    let home = home_dir();
    if let Ok(rest) = path.strip_prefix(&home) {
        if rest.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

/// Открыть ссылку в системном браузере. Возвращает true, если удалось запустить.
pub fn open_url(url: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn().is_ok()
    }
    #[cfg(windows)]
    {
        // rundll32 не требует экранирования & в URL, в отличие от cmd start.
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .is_ok()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = url;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(human_count(0), "0");
        assert_eq!(human_count(999), "999");
        assert_eq!(human_count(1_000), "1 тыс.");
        assert_eq!(human_count(1_250), "1,3 тыс.");
        assert_eq!(human_count(269_823_137), "269,8 млн");
        assert_eq!(human_count(2_500_000_000), "2,5 млрд");
    }

    #[test]
    fn sizes() {
        assert_eq!(human_size(512), "512 Б");
        assert_eq!(human_size(2048), "2 КБ");
        assert_eq!(human_size(2_228_088), "2,1 МБ");
    }

    #[test]
    fn shortens_text() {
        assert_eq!(shorten("hello   world", 20), "hello world");
        let s = shorten(
            "A very long description that should be shortened nicely",
            24,
        );
        assert!(s.ends_with('…'));
        assert!(s.chars().count() <= 25);
    }

    #[test]
    fn one_line_collapses_whitespace() {
        assert_eq!(one_line("a\n b\t c"), "a b c");
    }

    #[test]
    fn tilde_expansion() {
        assert_eq!(expand_tilde("~/mods"), home_dir().join("mods"));
        assert_eq!(expand_tilde("/tmp/mods"), PathBuf::from("/tmp/mods"));
    }
}
