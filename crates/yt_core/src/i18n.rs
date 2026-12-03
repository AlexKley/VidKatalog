use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

const BUILTIN_PT_BR: &str = include_str!("../../../locales/pt-BR.json");
const BUILTIN_EN: &str = include_str!("../../../locales/en.json");
const APP_DATA_DIR: &str = "vidkatalog";
const LOCALES_SUBDIR: &str = "locales";
const SAVED_LOCALE_FILE: &str = "language.txt";
const MAX_LOCALE_FILE_BYTES: u64 = 512 * 1024;
pub const DEFAULT_LOCALE_CODE: &str = "pt-BR";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalePack {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub code: String,
    pub name: String,
    pub native_name: String,
    #[serde(default)]
    pub author: String,
    pub strings: BTreeMap<String, String>,
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleOption {
    pub code: String,
    pub label: String,
    pub author: String,
    pub is_external: bool,
}

impl fmt::Display for LocaleOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub struct I18n {
    active_code: String,
    fallback: LocalePack,
    packs: BTreeMap<String, (LocalePack, bool)>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::load()
    }
}

impl I18n {
    /// Loads only built-in locale packs (`pt-BR`, `en`) without reading user disk state.
    pub fn load_builtin() -> Self {
        let fallback: LocalePack =
            serde_json::from_str(BUILTIN_PT_BR).expect("built-in pt-BR.json must be valid");
        let en_pack: LocalePack =
            serde_json::from_str(BUILTIN_EN).expect("built-in en.json must be valid");

        let mut packs: BTreeMap<String, (LocalePack, bool)> = BTreeMap::new();
        packs.insert(fallback.code.clone(), (fallback.clone(), false));
        packs.insert(en_pack.code.clone(), (en_pack, false));

        Self {
            active_code: DEFAULT_LOCALE_CODE.to_string(),
            fallback,
            packs,
        }
    }

    /// Loads built-in (`pt-BR`, `en`) and external community JSON locale packs from:
    /// 1. `./locales/*.json` (current working directory)
    /// 2. `<exe_dir>/../share/vidkatalog/locales/*.json` (AppImage / installed bundles)
    /// 3. `~/.local/share/vidkatalog/locales/*.json` (user community overrides)
    pub fn load() -> Self {
        let mut i18n = Self::load_builtin();

        for dir in locale_search_dirs() {
            load_packs_from_dir(&dir, &mut i18n.packs);
        }

        let preferred = load_saved_locale_code().unwrap_or_else(|| DEFAULT_LOCALE_CODE.to_string());
        if i18n.packs.contains_key(&preferred) {
            i18n.active_code = preferred;
        }

        i18n
    }

    pub fn active_code(&self) -> &str {
        &self.active_code
    }

    pub fn active_option(&self) -> LocaleOption {
        self.available_locales()
            .into_iter()
            .find(|opt| opt.code == self.active_code)
            .unwrap_or_else(|| LocaleOption {
                code: DEFAULT_LOCALE_CODE.to_string(),
                label: "Português (Brasil) [pt-BR]".to_string(),
                author: "VidKatalog".to_string(),
                is_external: false,
            })
    }

    pub fn set_locale_in_memory(&mut self, code: &str) -> bool {
        if self.packs.contains_key(code) {
            self.active_code = code.to_string();
            true
        } else {
            false
        }
    }

    pub fn set_locale(&mut self, code: &str) -> bool {
        if self.set_locale_in_memory(code) {
            let _ = save_locale_code(code);
            true
        } else {
            false
        }
    }

    pub fn available_locales(&self) -> Vec<LocaleOption> {
        self.packs
            .values()
            .map(|(pack, is_external)| {
                let tag = if *is_external { " • externo" } else { "" };
                LocaleOption {
                    code: pack.code.clone(),
                    label: format!("{} [{}]{tag}", pack.native_name, pack.code),
                    author: pack.author.clone(),
                    is_external: *is_external,
                }
            })
            .collect()
    }

    /// Translates `key` using the active locale pack, falling back to `pt-BR`,
    /// and finally to `key` itself if unknown.
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some((pack, _)) = self.packs.get(&self.active_code) {
            if let Some(value) = pack.strings.get(key) {
                if !value.trim().is_empty() {
                    return value.as_str();
                }
            }
        }
        if let Some(value) = self.fallback.strings.get(key) {
            return value.as_str();
        }
        key
    }
}

pub fn user_locales_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DATA_DIR)
        .join(LOCALES_SUBDIR)
}

pub fn ensure_user_locales_dir_with_template() -> CoreResult<PathBuf> {
    let dir = user_locales_dir();
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    if let Some(app_dir) = dir.parent() {
        if app_dir.file_name().and_then(|n| n.to_str()) == Some(APP_DATA_DIR) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(app_dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    let template_path = dir.join("template.json");
    let template = include_str!("../../../locales/template.json");
    let _ = std::fs::write(&template_path, template);
    Ok(dir)
}

fn locale_search_dirs() -> Vec<PathBuf> {
    let mut dirs_to_scan = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs_to_scan.push(parent.join("locales"));
            if let Some(prefix) = parent.parent() {
                dirs_to_scan.push(prefix.join("share").join(APP_DATA_DIR).join(LOCALES_SUBDIR));
                dirs_to_scan.push(prefix.join("Resources").join(LOCALES_SUBDIR));
            }
        }
    }

    #[cfg(debug_assertions)]
    if let Ok(cwd) = std::env::current_dir() {
        dirs_to_scan.push(cwd.join(LOCALES_SUBDIR));
    }

    dirs_to_scan.push(user_locales_dir());
    dirs_to_scan
}

fn load_packs_from_dir(dir: &Path, packs: &mut BTreeMap<String, (LocalePack, bool)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".json") || name.eq_ignore_ascii_case("template.json") {
            continue;
        }

        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let mut buf = Vec::new();
        if file
            .take(MAX_LOCALE_FILE_BYTES + 1)
            .read_to_end(&mut buf)
            .is_err()
            || buf.len() as u64 > MAX_LOCALE_FILE_BYTES
        {
            continue;
        }

        if let Ok(raw) = String::from_utf8(buf) {
            if let Ok(pack) = serde_json::from_str::<LocalePack>(&raw) {
                let code = pack.code.trim();
                if !code.is_empty() && !code.eq_ignore_ascii_case("xx-XX") {
                    let is_user_dir = dir == user_locales_dir();
                    packs.insert(code.to_string(), (pack, is_user_dir));
                }
            }
        }
    }
}

fn saved_locale_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DATA_DIR)
        .join(SAVED_LOCALE_FILE)
}

fn load_saved_locale_code() -> Option<String> {
    let raw = std::fs::read_to_string(saved_locale_path()).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn save_locale_code(code: &str) -> CoreResult<()> {
    let path = saved_locale_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        #[cfg(unix)]
        if parent.file_name().and_then(|n| n.to_str()) == Some(APP_DATA_DIR) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
        }
    }
    std::fs::write(path, code.trim())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_locales_and_template_have_identical_keys() {
        let pt: LocalePack = serde_json::from_str(BUILTIN_PT_BR).unwrap();
        let en: LocalePack = serde_json::from_str(BUILTIN_EN).unwrap();
        let tpl: LocalePack =
            serde_json::from_str(include_str!("../../../locales/template.json")).unwrap();

        let pt_keys: Vec<&String> = pt.strings.keys().collect();
        let en_keys: Vec<&String> = en.strings.keys().collect();
        let tpl_keys: Vec<&String> = tpl.strings.keys().collect();

        assert_eq!(pt_keys, en_keys, "pt-BR.json and en.json keys diverged");
        assert_eq!(
            pt_keys, tpl_keys,
            "pt-BR.json and template.json keys diverged"
        );
        assert!(pt.strings.len() >= 60);
    }

    #[test]
    fn switches_locale_and_falls_back_gracefully() {
        let mut i18n = I18n::load_builtin();
        assert_eq!(i18n.active_code(), "pt-BR");

        assert!(i18n.set_locale_in_memory("en"));
        assert_eq!(i18n.active_code(), "en");
        assert_eq!(i18n.t("header.settings"), "Settings");
        assert_eq!(i18n.t("sidebar.all_videos"), "All Videos");

        // Unknown locale code is rejected and preserves current selection
        assert!(!i18n.set_locale_in_memory("xx-unknown"));
        assert_eq!(i18n.active_code(), "en");

        assert!(i18n.set_locale_in_memory("pt-BR"));
        assert_eq!(i18n.t("header.settings"), "Configurações");
        assert_eq!(i18n.t("unknown.key"), "unknown.key");
    }

    #[test]
    fn loads_external_community_locale_pack_from_directory() {
        let temp_dir =
            std::env::temp_dir().join(format!("vidkatalog_i18n_test_valid_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let es_json = r#"{
            "schema_version": 1,
            "code": "es",
            "name": "Spanish",
            "native_name": "Español",
            "author": "Comunidad",
            "strings": {
                "header.settings": "Configuración",
                "header.help": "   "
            }
        }"#;
        std::fs::write(temp_dir.join("es.json"), es_json).unwrap();

        let mut i18n = I18n::load_builtin();
        load_packs_from_dir(&temp_dir, &mut i18n.packs);
        assert!(i18n.set_locale_in_memory("es"));
        assert_eq!(i18n.t("header.settings"), "Configuración");
        // Blank translation string falls back to pt-BR
        assert_eq!(i18n.t("header.help"), "Ajuda");
        // Missing key automatically falls back to pt-BR
        assert_eq!(i18n.t("sidebar.catalog"), "CATÁLOGO");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn load_packs_from_dir_skips_template_placeholder_and_invalid_json() {
        let temp_dir = std::env::temp_dir().join(format!(
            "vidkatalog_i18n_test_invalid_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        // template.json must be skipped even if it has a valid code
        std::fs::write(
            temp_dir.join("template.json"),
            r#"{"code":"fr","name":"French","native_name":"Français","strings":{}}"#,
        )
        .unwrap();
        // Placeholder xx-XX code must be skipped
        std::fs::write(
            temp_dir.join("placeholder.json"),
            r#"{"code":"xx-XX","name":"Placeholder","native_name":"XX","strings":{}}"#,
        )
        .unwrap();
        // Empty code and broken JSON must be skipped silently
        std::fs::write(
            temp_dir.join("empty.json"),
            r#"{"code":"   ","name":"Empty","native_name":"Empty","strings":{}}"#,
        )
        .unwrap();
        std::fs::write(temp_dir.join("broken.json"), "{ invalid json").unwrap();
        // Non-JSON file must be skipped
        std::fs::write(temp_dir.join("notes.txt"), "not a locale").unwrap();

        let mut i18n = I18n::load_builtin();
        load_packs_from_dir(&temp_dir, &mut i18n.packs);

        let codes: Vec<String> = i18n
            .available_locales()
            .into_iter()
            .map(|opt| opt.code)
            .collect();
        assert_eq!(codes, vec!["en".to_string(), "pt-BR".to_string()]);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn builtin_locales_use_vidkatalog_branding_and_paths() {
        for raw in [
            BUILTIN_PT_BR,
            BUILTIN_EN,
            include_str!("../../../locales/template.json"),
        ] {
            let pack: LocalePack = serde_json::from_str(raw).unwrap();
            assert!(
                !raw.to_ascii_lowercase().contains("beyondyoutube"),
                "locale {} still contains legacy BeyondYouTube branding",
                pack.code
            );
            assert!(
                pack.strings
                    .get("modal.help_title")
                    .is_some_and(|title| title.contains("VidKatalog")),
                "locale {} help title missing VidKatalog branding",
                pack.code
            );
        }

        let dir = user_locales_dir();
        assert!(
            dir.ends_with(Path::new("vidkatalog").join("locales")),
            "unexpected user_locales_dir: {}",
            dir.display()
        );
    }
}
