//! User settings: one flat JSON file, atomically replaced. Secrets never live
//! here — only the keyring (or the session fallback) holds them.

use crate::retrieve::RetrievalMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "settings.json";
/// Reserve for the prompt wrapper around the sources (instructions, `[n] path`
/// headers, the question). Same value the retrieval budget documents.
pub const PROMPT_RESERVE_TOKENS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Compact,
    #[default]
    Standard,
    Roomy,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileParams {
    pub context_tokens: u32,
    pub top_k: usize,
    pub max_out: u32,
    pub history_turns: usize,
}

impl Profile {
    pub fn params(self) -> ProfileParams {
        match self {
            Profile::Compact => ProfileParams {
                context_tokens: 2048,
                top_k: 3,
                max_out: 320,
                history_turns: 1,
            },
            Profile::Standard => ProfileParams {
                context_tokens: 4096,
                top_k: 6,
                max_out: 512,
                history_turns: 4,
            },
            Profile::Roomy => ProfileParams {
                context_tokens: 8192,
                top_k: 10,
                max_out: 768,
                history_turns: 6,
            },
            // Custom reads top_k / max_tokens / context from the settings.
            Profile::Custom => ProfileParams {
                context_tokens: 4096,
                top_k: 6,
                max_out: 512,
                history_turns: 4,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderSettings {
    pub preset: String,
    pub base_url: String,
    pub model: String,
    /// Optional vision model on the same base URL and key.
    pub vision_model: String,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            preset: "ollama".into(),
            base_url: "http://localhost:11434/v1".into(),
            model: "qwen2.5:1.5b".into(),
            vision_model: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerationSettings {
    pub profile: Profile,
    pub context_tokens: u32,
    pub temperature: f32,
    pub max_tokens: u32,
    pub system_prompt: String,
}

impl Default for GenerationSettings {
    fn default() -> Self {
        Self {
            profile: Profile::Standard,
            context_tokens: 4096,
            temperature: 0.2,
            max_tokens: 512,
            system_prompt: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RetrievalSettings {
    pub top_k: usize,
    pub expand_neighbors: bool,
    pub mode: RetrievalMode,
}

impl Default for RetrievalSettings {
    fn default() -> Self {
        Self {
            top_k: 6,
            expand_neighbors: true,
            mode: RetrievalMode::Hybrid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndexSettings {
    pub max_file_size_mb: u64,
    pub exclude: Vec<String>,
    pub watcher_paused: bool,
}

impl Default for IndexSettings {
    fn default() -> Self {
        Self {
            max_file_size_mb: 5,
            exclude: Vec::new(),
            watcher_paused: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedSettings {
    pub chunk_size: usize,
    pub chunk_overlap: usize,
    pub timeout_secs: u64,
    pub merge_system: bool,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            chunk_size: crate::model::MAX_CHUNK_TOKENS,
            chunk_overlap: 45,
            timeout_secs: 600,
            merge_system: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub accent: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "cairn-dark".into(),
            accent: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VisionSettings {
    pub enabled: bool,
    /// project id → normalised `host:port` the user consented to. A changed
    /// endpoint invalidates consent instead of silently reusing it.
    pub consent: BTreeMap<String, String>,
}

impl VisionSettings {
    /// Consent is per project *and* per endpoint. Disabling vision, switching
    /// project or editing the base URL all close the gate.
    pub fn allows(&self, project_id: i64, base_url: &str) -> bool {
        self.enabled
            && host_key(base_url)
                .is_some_and(|host| self.consent.get(&project_id.to_string()) == Some(&host))
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: ProviderSettings,
    pub generation: GenerationSettings,
    pub retrieval: RetrievalSettings,
    pub index: IndexSettings,
    pub advanced: AdvancedSettings,
    pub appearance: AppearanceSettings,
    pub vision: VisionSettings,
}

impl Settings {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(SETTINGS_FILE)
    }

    /// A missing or corrupt file yields defaults: a broken settings.json must
    /// never stop the app from starting.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Write to a sibling temp file, then rename. A crash leaves either the old
    /// file or the new one, never a half-written one.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }

    /// Clamp values that would make the UI or the provider unhappy. Called on
    /// save, so the file on disk is always usable.
    pub fn clamp(&mut self) {
        self.retrieval.top_k = self.retrieval.top_k.clamp(3, 12);
        self.generation.temperature = self.generation.temperature.clamp(0.0, 2.0);
        self.generation.max_tokens = self.generation.max_tokens.clamp(64, 8192);
        self.generation.context_tokens = self.generation.context_tokens.clamp(1024, 131072);
        self.advanced.chunk_size = self.advanced.chunk_size.clamp(64, crate::model::MAX_CHUNK_TOKENS);
        self.advanced.chunk_overlap = self
            .advanced
            .chunk_overlap
            .min(self.advanced.chunk_size.saturating_sub(8));
        self.advanced.timeout_secs = self.advanced.timeout_secs.clamp(10, 900);
        self.index.max_file_size_mb = self.index.max_file_size_mb.clamp(1, 1024);
        self.provider.base_url = normalize_base_url(&self.provider.base_url);
        self.provider.model = self.provider.model.trim().to_string();
        self.provider.vision_model = self.provider.vision_model.trim().to_string();
    }

    pub fn profile(&self) -> ProfileParams {
        self.generation.profile.params()
    }

    pub fn effective_context(&self) -> u32 {
        match self.generation.profile {
            Profile::Custom => self.generation.context_tokens,
            _ => self.profile().context_tokens,
        }
    }

    pub fn effective_top_k(&self) -> usize {
        match self.generation.profile {
            Profile::Custom => self.retrieval.top_k,
            _ => self.profile().top_k,
        }
    }

    pub fn effective_max_out(&self) -> u32 {
        match self.generation.profile {
            Profile::Custom => self.generation.max_tokens,
            _ => self.profile().max_out,
        }
    }
}

/// `http://host:11434` and `http://host:11434/v1/` are the same endpoint; a
/// provider that uses a custom path (`/api/v1`) keeps it.
pub fn normalize_base_url(input: &str) -> String {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let has_path = after_scheme.contains('/');
    if has_path {
        trimmed.to_string()
    } else {
        format!("{trimmed}/v1")
    }
}

/// Consent key for vision: scheme dropped, default ports made explicit, case
/// folded. `http://Example.com:80/v1` and `https://example.com` differ.
pub fn host_key(base_url: &str) -> Option<String> {
    let (scheme, rest) = base_url.split_once("://")?;
    let authority = rest.split('/').next()?.trim();
    if authority.is_empty() {
        return None;
    }
    let scheme = scheme.to_lowercase();
    let default_port = if scheme == "https" { 443 } else { 80 };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => {
            (host.to_string(), port.parse::<u16>().ok()?)
        }
        _ => (authority.to_string(), default_port),
    };
    Some(format!("{}:{port}", host.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let dir = std::env::temp_dir().join("cairn-settings-test");
        let path = Settings::path(&dir);
        let mut settings = Settings::default();
        settings.provider.model = "m".into();
        settings.retrieval.top_k = 9;
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_is_atomic_and_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join("cairn-settings-atomic");
        let path = Settings::path(&dir);
        Settings::default().save(&path).unwrap();
        assert!(path.exists());
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn base_url_is_normalised() {
        assert_eq!(normalize_base_url("http://localhost:11434"), "http://localhost:11434/v1");
        assert_eq!(normalize_base_url("http://localhost:11434/v1/"), "http://localhost:11434/v1");
        assert_eq!(normalize_base_url("https://api.example.com/api/v1"), "https://api.example.com/api/v1");
        assert_eq!(normalize_base_url("  "), "");
    }

    #[test]
    fn consent_key_includes_the_port() {
        assert_eq!(host_key("http://Example.com/v1").as_deref(), Some("example.com:80"));
        assert_eq!(host_key("https://example.com:8443/v1").as_deref(), Some("example.com:8443"));
        assert_ne!(host_key("http://h:11434/v1"), host_key("http://h:11435/v1"));
        assert_eq!(host_key("nonsense"), None);
    }

    #[test]
    fn vision_consent_is_per_project_and_per_host() {
        let mut vision = VisionSettings {
            enabled: true,
            ..Default::default()
        };
        vision.consent.insert("2".into(), "127.0.0.1:18080".into());
        assert!(vision.allows(2, "http://127.0.0.1:18080/v1"));
        assert!(!vision.allows(1, "http://127.0.0.1:18080/v1"));
        assert!(!vision.allows(2, "http://127.0.0.1:18081/v1"));
        vision.enabled = false;
        assert!(!vision.allows(2, "http://127.0.0.1:18080/v1"));
    }

    #[test]
    fn clamp_keeps_the_file_usable() {
        let mut s = Settings::default();
        s.retrieval.top_k = 99;
        s.advanced.chunk_size = 4000;
        s.advanced.chunk_overlap = 9000;
        s.generation.temperature = -1.0;
        s.provider.base_url = "http://x:1/".into();
        s.clamp();
        assert_eq!(s.retrieval.top_k, 12);
        assert_eq!(s.advanced.chunk_size, crate::model::MAX_CHUNK_TOKENS);
        assert!(s.advanced.chunk_overlap < s.advanced.chunk_size);
        assert_eq!(s.generation.temperature, 0.0);
        assert_eq!(s.provider.base_url, "http://x:1/v1");
    }
}
