//! Configuration system for GLYPH.
//!
//! Reads `~/.glyph/config.toml` to hydrate [`GlyphConfig`], which
//! centralizes provider credentials, model defaults, and the
//! permission policy.

pub mod palette;
pub mod permissions;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub use permissions::{PermissionsConfig, PermitPolicy, RiskTier};

// ── Provider Config ─────────────────────────────────────────────────────────

/// Configuration for a single LLM / API provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Name of the environment variable that holds the API key.
    pub key_env: String,

    /// Optional base URL override (e.g. for local proxies).
    #[serde(default)]
    pub base_url: Option<String>,

    /// Optional provider kind discriminator (e.g. `"openai"`, `"anthropic"`).
    #[serde(default)]
    pub kind: Option<String>,
}

// ── Defaults Config ─────────────────────────────────────────────────────────

/// Default model selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultsConfig {
    /// Primary model identifier (e.g. `"gpt-4o"`).
    pub model: String,

    /// Optional fallback model when the primary is unavailable.
    #[serde(default)]
    pub fallback: Option<String>,
}

impl Default for DefaultsConfig {
    fn default() -> Self {
        Self {
            model: "gpt-4o".into(),
            fallback: None,
        }
    }
}

// ── Glyph Config ────────────────────────────────────────────────────────────

/// Top-level GLYPH configuration, parsed from `~/.glyph/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphConfig {
    /// Provider configurations keyed by name.
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,

    /// Default model settings.
    #[serde(default)]
    pub defaults: DefaultsConfig,

    /// Permission lists (auto / ask / block).
    #[serde(default)]
    pub permissions: PermissionsConfig,
}

impl Default for GlyphConfig {
    fn default() -> Self {
        Self {
            providers: HashMap::new(),
            defaults: DefaultsConfig::default(),
            permissions: PermissionsConfig::default(),
        }
    }
}

impl GlyphConfig {
    /// Returns the canonical config file path: `~/.glyph/config.toml`.
    fn config_path() -> Result<PathBuf> {
        let home = dirs::home_dir().context("could not determine home directory")?;
        Ok(home.join(".glyph").join("config.toml"))
    }

    /// Loads configuration from `~/.glyph/config.toml`.
    ///
    /// Returns an error if the file exists but cannot be read or parsed.
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;
        let contents = fs::read_to_string(&path)
            .with_context(|| format!("failed to read config at {}", path.display()))?;
        let config: GlyphConfig = toml::from_str(&contents)
            .with_context(|| format!("failed to parse config at {}", path.display()))?;
        Ok(config)
    }

    /// Loads configuration from disk, falling back to [`Default`] if the
    /// config file does not exist.
    ///
    /// Errors are still returned if the file exists but is malformed.
    pub fn load_or_default() -> Result<Self> {
        let path = Self::config_path()?;
        if path.exists() {
            Self::load()
        } else {
            Ok(Self::default())
        }
    }

    /// Resolves the API key for `provider_name` by reading the environment
    /// variable named in the provider's `key_env` field.
    ///
    /// Returns `Ok(key)` on success, or an error if the provider is unknown
    /// or the environment variable is not set.
    pub fn resolve_api_key(&self, provider_name: &str) -> Result<String> {
        let provider = self
            .providers
            .get(provider_name)
            .with_context(|| format!("unknown provider: {provider_name}"))?;

        std::env::var(&provider.key_env).with_context(|| {
            format!(
                "environment variable `{}` is not set (required by provider `{}`)",
                provider.key_env, provider_name,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = GlyphConfig::default();
        assert_eq!(cfg.defaults.model, "gpt-4o");
        assert!(cfg.providers.is_empty());
        assert!(!cfg.permissions.auto.is_empty());
    }

    #[test]
    fn round_trip_toml() {
        let cfg = GlyphConfig::default();
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let deserialized: GlyphConfig = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(deserialized.defaults.model, cfg.defaults.model);
    }

    #[test]
    fn resolve_api_key_unknown_provider() {
        let cfg = GlyphConfig::default();
        assert!(cfg.resolve_api_key("nonexistent").is_err());
    }

    #[test]
    fn resolve_api_key_from_env() {
        let mut cfg = GlyphConfig::default();
        cfg.providers.insert(
            "test_provider".into(),
            ProviderConfig {
                key_env: "GLYPH_TEST_KEY_12345".into(),
                base_url: None,
                kind: None,
            },
        );

        // Not set → error
        assert!(cfg.resolve_api_key("test_provider").is_err());

        // Set → success
        unsafe { std::env::set_var("GLYPH_TEST_KEY_12345", "sk-secret") };
        let key = cfg.resolve_api_key("test_provider").expect("should resolve");
        assert_eq!(key, "sk-secret");
        unsafe { std::env::remove_var("GLYPH_TEST_KEY_12345") };
    }

    #[test]
    fn parse_minimal_toml() {
        let toml_str = r#"
[defaults]
model = "claude-sonnet-4-20250514"
"#;
        let cfg: GlyphConfig = toml::from_str(toml_str).expect("parse");
        assert_eq!(cfg.defaults.model, "claude-sonnet-4-20250514");
        assert!(cfg.providers.is_empty());
    }
}
