use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chunk::MAX_RAW_TOKENS;
use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: u32,
    pub appearance: Appearance,
    pub provider: Provider,
    pub retrieval: Retrieval,
    pub indexing: Indexing,
    pub ui: Ui,
    pub profile: LocalProfile,
    /// Per-model temperature/top_p; a model with no entry uses the provider's.
    #[serde(default)]
    pub model_settings: HashMap<String, ModelSettings>,
    #[serde(default)]
    pub onboarded: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 3,
            appearance: Appearance::default(),
            provider: Provider::default(),
            retrieval: Retrieval::default(),
            indexing: Indexing::default(),
            ui: Ui::default(),
            profile: LocalProfile::default(),
            model_settings: HashMap::new(),
            onboarded: false,
        }
    }
}

/// No login, no avatar upload: a display name and the initials the rail shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LocalProfile {
    pub name: String,
    pub initials: String,
}

impl Default for LocalProfile {
    fn default() -> Self {
        let name = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "You".into());
        let initials: String = name
            .split(|c: char| !c.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .take(2)
            .filter_map(|part| part.chars().next())
            .flat_map(char::to_uppercase)
            .collect();
        Self {
            initials: if initials.is_empty() { "DF".into() } else { initials },
            name,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub theme: String,
    pub accent: String,
    pub ui_font_size: u32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "#0078d4".into(),
            ui_font_size: 16,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Provider {
    pub preset: String,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub top_p: f32,
    /// Opt-in for plaintext `http://` to a private LAN address, for local
    /// inference servers running on another machine.
    pub allow_private_http: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelSettings {
    pub temperature: f32,
    pub top_p: f32,
}

impl Default for ModelSettings {
    fn default() -> Self {
        Self {
            temperature: 0.2,
            top_p: 0.9,
        }
    }
}

impl Default for Provider {
    fn default() -> Self {
        Self {
            preset: "ollama".into(),
            base_url: "http://localhost:11434/v1".into(),
            model: String::new(),
            temperature: 0.2,
            top_p: 0.9,
            allow_private_http: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Compact,
    Standard,
    Roomy,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RetrievalMode {
    Hybrid,
    Fts,
    Vector,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Retrieval {
    pub profile: Profile,
    pub context_window: u32,
    pub top_k: u32,
    pub history_turns: u32,
    pub min_term_hits: u32,
    pub mode: RetrievalMode,
}

impl Default for Retrieval {
    fn default() -> Self {
        Self {
            profile: Profile::Standard,
            context_window: 4096,
            top_k: 6,
            history_turns: 4,
            min_term_hits: 1,
            mode: RetrievalMode::Hybrid,
        }
    }
}

/// The query budget. Presets win over the stored numbers so a profile switch
/// is one field, not five that can disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub context_window: u32,
    pub top_k: u32,
    pub history_turns: u32,
}

impl Retrieval {
    pub fn budget(&self) -> Budget {
        match self.profile {
            Profile::Compact => Budget {
                context_window: 2048,
                top_k: 3,
                history_turns: 1,
            },
            Profile::Standard => Budget {
                context_window: 4096,
                top_k: 6,
                history_turns: 4,
            },
            Profile::Roomy => Budget {
                context_window: 8192,
                top_k: 10,
                history_turns: 6,
            },
            Profile::Custom => Budget {
                context_window: self.context_window.clamp(1024, 32_768),
                top_k: self.top_k.clamp(1, 12),
                history_turns: self.history_turns.min(10),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Indexing {
    pub watch: bool,
    pub debounce_ms: u64,
    pub max_text_bytes: u64,
    pub max_pdf_bytes: u64,
    pub chunk_tokens: u32,
    pub overlap_tokens: u32,
    pub excludes: Vec<String>,
}

impl Default for Indexing {
    fn default() -> Self {
        Self {
            watch: true,
            debounce_ms: 500,
            max_text_bytes: 2 * 1024 * 1024,
            max_pdf_bytes: 100 * 1024 * 1024,
            chunk_tokens: 256,
            overlap_tokens: 32,
            excludes: Vec::new(),
        }
    }
}

impl Indexing {
    /// settings.json is hand-editable: an invalid pair must not turn every
    /// index run into a project error.
    pub fn clamp(&mut self) {
        self.chunk_tokens = self.chunk_tokens.clamp(1, MAX_RAW_TOKENS as u32);
        self.overlap_tokens = self.overlap_tokens.min(self.chunk_tokens - 1);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ui {
    pub sidebar_open: bool,
    pub sidebar_width: u32,
    pub projects_open: bool,
    pub expanded_projects: Vec<i64>,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            sidebar_open: true,
            sidebar_width: 220,
            projects_open: true,
            expanded_projects: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Missing file means first run: defaults, no error. A corrupt file is an
    /// error, so the caller does not silently overwrite the user's settings.
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let mut config: Self = serde_json::from_slice(&bytes)?;
                // v2: the UI scale moved from 14 px to the browser's 16 px.
                if config.version < 2 {
                    if config.appearance.ui_font_size == 14 {
                        config.appearance.ui_font_size = 16;
                    }
                    config.version = 2;
                }
                // v3: shorter chunks keep the quadratic attention affordable.
                if config.version < 3 {
                    if config.indexing.chunk_tokens == 320 {
                        config.indexing.chunk_tokens = 256;
                    }
                    if config.indexing.overlap_tokens == 45 {
                        config.indexing.overlap_tokens = 32;
                    }
                    config.version = 3;
                }
                config.indexing.clamp();
                Ok(config)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Temp file in the same directory, then rename: a crash never leaves a
    /// half-written settings.json.
    pub fn save(&self, path: &Path) -> Result<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

/// Writes bytes through a temp file in the same folder, then replaces the
/// target without ever leaving it missing or half-written.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = tmp_path(path);
    fs::write(&tmp, bytes)?;
    #[cfg(windows)]
    {
        if path.exists() {
            fs::copy(&tmp, path)?;
            fs::remove_file(&tmp)?;
        } else {
            fs::rename(&tmp, path)?;
        }
    }
    #[cfg(not(windows))]
    fs::rename(&tmp, path)?;
    Ok(())
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/settings.json");
        let config = AppConfig::default();
        config.save(&path).unwrap();
        let loaded = AppConfig::load(&path).unwrap();
        assert_eq!(loaded.provider.preset, "ollama");
        assert_eq!(loaded.retrieval.profile, Profile::Standard);
        assert!(path.exists());
        assert!(!tmp_path(&path).exists());
    }

    #[test]
    fn write_atomic_replaces_the_old_bytes_without_a_temp_leftover() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chat.md");
        write_atomic(&path, b"old").unwrap();
        write_atomic(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(!tmp_path(&path).exists());
    }

    #[test]
    fn missing_file_is_default_and_corrupt_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(AppConfig::load(&path).unwrap().version, 3);
        std::fs::write(&path, b"{not json").unwrap();
        assert!(AppConfig::load(&path).is_err());
    }

    #[test]
    fn upgrades_the_old_font_default_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old["version"] = 1.into();
        old["appearance"]["uiFontSize"] = 14.into();
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();

        let loaded = AppConfig::load(&path).unwrap();
        assert_eq!(loaded.version, 3);
        assert_eq!(loaded.appearance.ui_font_size, 16);

        let mut kept = serde_json::to_value(AppConfig::default()).unwrap();
        kept["appearance"]["uiFontSize"] = 14.into();
        std::fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap().appearance.ui_font_size, 14);
    }

    #[test]
    fn missing_project_tree_keys_get_their_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old["ui"].as_object_mut().unwrap().remove("projectsOpen");
        old["ui"].as_object_mut().unwrap().remove("expandedProjects");
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();

        let loaded = AppConfig::load(&path).unwrap();
        assert!(loaded.ui.projects_open);
        assert!(loaded.ui.expanded_projects.is_empty());
    }

    #[test]
    fn per_model_settings_default_to_empty() {
        assert!(AppConfig::default().model_settings.is_empty());
    }

    #[test]
    fn presets_decide_the_budget() {
        let mut retrieval = Retrieval::default();
        assert_eq!(retrieval.budget().context_window, 4096);
        retrieval.profile = Profile::Compact;
        assert_eq!(retrieval.budget().top_k, 3);
        retrieval.profile = Profile::Roomy;
        assert_eq!(retrieval.budget().history_turns, 6);
        retrieval.profile = Profile::Custom;
        retrieval.top_k = 99;
        assert_eq!(retrieval.budget().top_k, 12);
    }

    #[test]
    fn upgrades_the_old_chunk_defaults_but_keeps_custom_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        old["version"] = 2.into();
        old["indexing"]["chunkTokens"] = 320.into();
        old["indexing"]["overlapTokens"] = 45.into();
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        let loaded = AppConfig::load(&path).unwrap();
        assert_eq!(loaded.indexing.chunk_tokens, 256);
        assert_eq!(loaded.indexing.overlap_tokens, 32);

        old["indexing"]["chunkTokens"] = 400.into();
        old["indexing"]["overlapTokens"] = 20.into();
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        let kept = AppConfig::load(&path).unwrap();
        assert_eq!(kept.indexing.chunk_tokens, 400);
        assert_eq!(kept.indexing.overlap_tokens, 20);

        old["indexing"]["chunkTokens"] = 900.into();
        old["indexing"]["overlapTokens"] = 600.into();
        std::fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        let clamped = AppConfig::load(&path).unwrap();
        assert_eq!(clamped.indexing.chunk_tokens, 480);
        assert_eq!(clamped.indexing.overlap_tokens, 479);
    }

    #[test]
    fn overlap_never_reaches_the_chunk_size() {
        let mut indexing = Indexing {
            chunk_tokens: 16,
            overlap_tokens: 32,
            ..Indexing::default()
        };
        indexing.clamp();
        assert_eq!(indexing.chunk_tokens, 16);
        assert_eq!(indexing.overlap_tokens, 15);
    }
}
