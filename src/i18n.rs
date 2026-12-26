use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Locale {
    pub code: String,
    pub name: String,
    entries: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct I18n {
    locales: Vec<Locale>,
    active_code: String,
}

impl I18n {
    pub fn load(preferred_code: Option<String>) -> Self {
        let mut locales = vec![
            parse_locale(include_str!("../locales/en.lang"), "en"),
            parse_locale(include_str!("../locales/pl.lang"), "pl"),
        ];

        for directory in locale_directories() {
            let Ok(entries) = fs::read_dir(directory) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|value| value.to_str()) != Some("lang") {
                    continue;
                }
                let Ok(contents) = fs::read_to_string(&path) else { continue };
                let fallback = path.file_stem().and_then(|value| value.to_str()).unwrap_or("custom");
                let locale = parse_locale(&contents, fallback);
                if let Some(existing) = locales.iter_mut().find(|item| item.code == locale.code) {
                    *existing = locale;
                } else {
                    locales.push(locale);
                }
            }
        }

        locales.sort_by(|left, right| left.name.cmp(&right.name));
        let requested = preferred_code.unwrap_or_else(detect_system_language);
        let active_code = if locales.iter().any(|locale| locale.code == requested) {
            requested
        } else {
            "en".to_string()
        };

        Self { locales, active_code }
    }

    pub fn text(&self, key: &str) -> String {
        self.locales.iter()
            .find(|locale| locale.code == self.active_code)
            .and_then(|locale| locale.entries.get(key))
            .or_else(|| self.locales.iter().find(|locale| locale.code == "en").and_then(|locale| locale.entries.get(key)))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn active_code(&self) -> &str {
        &self.active_code
    }

    pub fn set_language(&mut self, code: &str) -> bool {
        if self.locales.iter().any(|locale| locale.code == code) {
            self.active_code = code.to_string();
            true
        } else {
            false
        }
    }

    pub fn languages(&self) -> Vec<(String, String)> {
        self.locales.iter()
            .map(|locale| (locale.code.clone(), locale.name.clone()))
            .collect()
    }
}

fn parse_locale(contents: &str, fallback_code: &str) -> Locale {
    let mut code = fallback_code.to_string();
    let mut name = fallback_code.to_string();
    let mut entries = HashMap::new();

    for raw_line in contents.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else { continue };
        let key = key.trim();
        let value = unescape_value(value.trim());
        match key {
            "code" => code = value,
            "name" => name = value,
            _ => { entries.insert(key.to_string(), value); }
        }
    }

    Locale { code, name, entries }
}

fn unescape_value(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('n') => output.push('\n'),
                Some('r') => output.push('\r'),
                Some('\\') => output.push('\\'),
                Some('=') => output.push('='),
                Some(other) => { output.push('\\'); output.push(other); }
                None => output.push('\\'),
            }
        } else {
            output.push(character);
        }
    }
    output
}

fn locale_directories() -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Ok(current) = std::env::current_dir() {
        directories.push(current.join("locales"));
    }
    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            let directory = parent.join("locales");
            if !directories.contains(&directory) {
                directories.push(directory);
            }
        }
    }
    directories
}

pub fn load_saved_language(config_directory: &Path) -> Option<String> {
    fs::read_to_string(config_directory.join("language.txt"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn save_language(config_directory: &Path, code: &str) {
    let _ = fs::create_dir_all(config_directory);
    let _ = fs::write(config_directory.join("language.txt"), code);
}

fn detect_system_language() -> String {
    // LC_ALL is often defined but empty; in that case keep checking the
    // more specific locale variables instead of prematurely falling back.
    let value = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| value.trim().to_ascii_lowercase())
        .find(|value| !value.is_empty())
        .unwrap_or_default();

    if value.starts_with("pl") { "pl".to_string() } else { "en".to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_locale_and_escaped_newlines() {
        let locale = parse_locale("code=xx\nname=Test\nhello=Line one\\nLine two\n", "fallback");
        assert_eq!(locale.code, "xx");
        assert_eq!(locale.name, "Test");
        assert_eq!(locale.entries.get("hello").map(String::as_str), Some("Line one\nLine two"));
    }

    #[test]
    fn english_and_polish_are_bundled() {
        let i18n = I18n::load(Some("pl".to_string()));
        assert_eq!(i18n.text("menu.file"), "Plik");
        assert!(i18n.languages().iter().any(|(code, _)| code == "en"));
        assert!(i18n.languages().iter().any(|(code, _)| code == "pl"));
    }

    #[test]
    fn bundled_english_and_polish_have_matching_keys() {
        let english = parse_locale(include_str!("../locales/en.lang"), "en");
        let polish = parse_locale(include_str!("../locales/pl.lang"), "pl");
        let missing_in_polish: Vec<_> = english.entries.keys()
            .filter(|key| !polish.entries.contains_key(*key))
            .cloned()
            .collect();
        let missing_in_english: Vec<_> = polish.entries.keys()
            .filter(|key| !english.entries.contains_key(*key))
            .cloned()
            .collect();
        assert!(missing_in_polish.is_empty(), "Polish translations are missing: {missing_in_polish:?}");
        assert!(missing_in_english.is_empty(), "English translations are missing: {missing_in_english:?}");
    }

    #[test]
    fn bundled_translations_keep_the_same_placeholders() {
        use std::collections::BTreeSet;

        fn placeholders(value: &str) -> BTreeSet<String> {
            let mut found = BTreeSet::new();
            let mut remaining = value;
            while let Some((_, after_open)) = remaining.split_once('{') {
                let Some((name, after_close)) = after_open.split_once('}') else { break };
                found.insert(name.to_string());
                remaining = after_close;
            }
            found
        }

        let english = parse_locale(include_str!("../locales/en.lang"), "en");
        let polish = parse_locale(include_str!("../locales/pl.lang"), "pl");
        for (key, english_value) in &english.entries {
            let polish_value = polish.entries.get(key).expect("translation key parity is tested separately");
            assert_eq!(placeholders(english_value), placeholders(polish_value), "placeholder mismatch for {key}");
        }
    }
}
