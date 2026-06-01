// lib.rs — Provider trait, registry, and module re-exports
//
// This is the public API surface for glyph-providers. The kernel interacts
// exclusively through the `Provider` trait and `ProviderRegistry`.

pub mod anthropic;
pub mod gemini;
pub mod openai_compat;
pub mod types;

pub use types::*;

use std::collections::HashMap;
use std::pin::Pin;

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use futures_util::Stream;
use tracing::{debug, info, warn};

use crate::anthropic::AnthropicProvider;
use crate::gemini::GeminiProvider;
use crate::openai_compat::OpenAICompatProvider;

// ---------------------------------------------------------------------------
// Provider trait
// ---------------------------------------------------------------------------

/// A provider adapter that can stream chat completions from an LLM backend.
///
/// Each provider (Anthropic, Gemini, OpenRouter, etc.) implements this trait,
/// translating between GLYPH's canonical types and the provider's native API.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Unique identifier for this provider (e.g. "anthropic", "gemini").
    fn id(&self) -> &str;

    /// List all models this provider makes available.
    fn models(&self) -> Vec<ModelSpec>;

    /// Start a streaming chat completion.
    ///
    /// Returns a pinned stream of `StreamEvent`s that the caller can
    /// consume asynchronously.
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = StreamEvent> + Send>>>;

    /// Look up capabilities for a specific model by ID.
    fn capabilities(&self, model: &str) -> Option<Capabilities>;
}

// ---------------------------------------------------------------------------
// Provider registry
// ---------------------------------------------------------------------------

/// Central registry of all configured LLM providers.
///
/// Holds boxed `Provider` instances keyed by provider ID and tracks
/// which model is currently active.
pub struct ProviderRegistry {
    providers: HashMap<String, Box<dyn Provider>>,
    active_model: String,
    /// Cache of all model specs, rebuilt when providers change.
    model_cache: Vec<ModelSpec>,
}

impl ProviderRegistry {
    /// Create an empty registry with no providers.
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            active_model: String::new(),
            model_cache: Vec::new(),
        }
    }

    /// Register a provider. If this is the first provider, its first model
    /// becomes the active model.
    pub fn register(&mut self, provider: Box<dyn Provider>) {
        let id = provider.id().to_string();
        info!("Registering provider: {id}");

        // If no active model yet, default to this provider's first model.
        if self.active_model.is_empty() {
            if let Some(first) = provider.models().first() {
                self.active_model = first.id.clone();
                debug!("Default active model set to: {}", self.active_model);
            }
        }

        self.providers.insert(id, provider);
        self.rebuild_model_cache();
    }

    /// Build the registry from a `GlyphConfig`, resolving API keys from
    /// environment variables.
    ///
    /// This looks for the following environment variables:
    /// - `ANTHROPIC_API_KEY` — for the Anthropic provider
    /// - `GOOGLE_API_KEY` or `GEMINI_API_KEY` — for the Gemini provider
    /// - `OPENROUTER_API_KEY` — for the OpenRouter provider
    /// - `NEBIUS_API_KEY` — for the Nebius provider
    ///
    /// The `_config` parameter is reserved for future use when `glyph-config`
    /// exposes provider-specific configuration (custom base URLs, model
    /// overrides, etc.).
    pub fn from_config(_config: &glyph_config::GlyphConfig) -> Self {
        let mut registry = Self::new();

        // Anthropic
        if let Ok(key) = std::env::var("ANTHROPIC_API_KEY") {
            info!("Found ANTHROPIC_API_KEY, registering Anthropic provider");
            registry.register(Box::new(AnthropicProvider::new(key, None)));
        } else {
            debug!("ANTHROPIC_API_KEY not set, skipping Anthropic provider");
        }

        // Gemini
        let gemini_key = std::env::var("GOOGLE_API_KEY")
            .or_else(|_| std::env::var("GEMINI_API_KEY"));
        if let Ok(key) = gemini_key {
            info!("Found Gemini API key, registering Gemini provider");
            registry.register(Box::new(GeminiProvider::new(key)));
        } else {
            debug!("GOOGLE_API_KEY / GEMINI_API_KEY not set, skipping Gemini provider");
        }

        // OpenRouter
        if let Ok(key) = std::env::var("OPENROUTER_API_KEY") {
            info!("Found OPENROUTER_API_KEY, registering OpenRouter provider");
            registry.register(Box::new(OpenAICompatProvider::new(
                "openrouter".to_string(),
                "https://openrouter.ai/api".to_string(),
                key,
            )));
        } else {
            debug!("OPENROUTER_API_KEY not set, skipping OpenRouter provider");
        }

        // Nebius
        if let Ok(key) = std::env::var("NEBIUS_API_KEY") {
            info!("Found NEBIUS_API_KEY, registering Nebius provider");
            registry.register(Box::new(OpenAICompatProvider::new(
                "nebius".to_string(),
                "https://api.studio.nebius.ai/v1".to_string(),
                key,
            )));
        } else {
            debug!("NEBIUS_API_KEY not set, skipping Nebius provider");
        }

        if registry.providers.is_empty() {
            warn!("No LLM provider API keys found in environment — GLYPH will not be able to generate completions");
        }

        registry
    }

    /// Get a reference to the provider that owns the currently active model.
    ///
    /// # Panics
    /// Panics if no provider is registered (call `all_models()` first to check).
    pub fn active_provider(&self) -> &dyn Provider {
        self.provider_for_model(&self.active_model)
            .expect("No active provider — is any API key configured?")
    }

    /// Get the `ModelSpec` for the currently active model, if any.
    pub fn active_model_spec(&self) -> Option<&ModelSpec> {
        self.model_cache.iter().find(|m| m.id == self.active_model)
    }

    /// Get the currently active model ID.
    pub fn active_model_id(&self) -> &str {
        &self.active_model
    }

    /// Switch to a different model by ID.
    ///
    /// The model must exist in one of the registered providers.
    pub fn switch_model(&mut self, model_id: &str) -> Result<()> {
        if self.model_cache.iter().any(|m| m.id == model_id) {
            info!("Switching active model to: {model_id}");
            self.active_model = model_id.to_string();
            Ok(())
        } else {
            Err(anyhow!(
                "Unknown model '{model_id}'. Available: {}",
                self.model_cache
                    .iter()
                    .map(|m| m.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
    }

    /// Return a flat list of all models across all registered providers.
    pub fn all_models(&self) -> Vec<&ModelSpec> {
        self.model_cache.iter().collect()
    }

    /// Return only the free models across all registered providers.
    pub fn free_models(&self) -> Vec<&ModelSpec> {
        self.model_cache.iter().filter(|m| m.free).collect()
    }

    /// Look up which provider owns a given model ID.
    fn provider_for_model(&self, model_id: &str) -> Option<&dyn Provider> {
        for provider in self.providers.values() {
            if provider.models().iter().any(|m| m.id == model_id) {
                return Some(provider.as_ref());
            }
        }
        None
    }

    /// Rebuild the internal model cache from all registered providers.
    fn rebuild_model_cache(&mut self) {
        self.model_cache = self
            .providers
            .values()
            .flat_map(|p| p.models())
            .collect();
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal test provider for unit tests.
    struct TestProvider {
        name: String,
        model_list: Vec<ModelSpec>,
    }

    impl TestProvider {
        fn new(name: &str, models: Vec<ModelSpec>) -> Self {
            Self {
                name: name.to_string(),
                model_list: models,
            }
        }
    }

    #[async_trait]
    impl Provider for TestProvider {
        fn id(&self) -> &str {
            &self.name
        }

        fn models(&self) -> Vec<ModelSpec> {
            self.model_list.clone()
        }

        async fn stream(
            &self,
            _req: ChatRequest,
        ) -> Result<Pin<Box<dyn Stream<Item = StreamEvent> + Send>>> {
            Err(anyhow!("test provider does not stream"))
        }

        fn capabilities(&self, model: &str) -> Option<Capabilities> {
            self.model_list
                .iter()
                .find(|m| m.id == model)
                .map(|m| m.caps.clone())
        }
    }

    fn make_model(id: &str, provider: &str, free: bool) -> ModelSpec {
        ModelSpec {
            id: id.to_string(),
            display: id.to_string(),
            provider: provider.to_string(),
            context: 100_000,
            free,
            caps: Capabilities {
                tools: true,
                thinking: false,
                vision: false,
                max_output: 4096,
                cost_in: 1.0,
                cost_out: 2.0,
            },
        }
    }

    #[test]
    fn test_registry_register_and_list() {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(TestProvider::new(
            "test",
            vec![
                make_model("model-a", "test", false),
                make_model("model-b", "test", true),
            ],
        )));

        assert_eq!(registry.all_models().len(), 2);
        assert_eq!(registry.free_models().len(), 1);
        assert_eq!(registry.active_model_id(), "model-a");
    }

    #[test]
    fn test_switch_model() {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(TestProvider::new(
            "test",
            vec![
                make_model("model-a", "test", false),
                make_model("model-b", "test", true),
            ],
        )));

        assert!(registry.switch_model("model-b").is_ok());
        assert_eq!(registry.active_model_id(), "model-b");

        assert!(registry.switch_model("nonexistent").is_err());
    }

    #[test]
    fn test_active_model_spec() {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(TestProvider::new(
            "test",
            vec![make_model("model-a", "test", false)],
        )));

        let spec = registry.active_model_spec();
        assert!(spec.is_some());
        assert_eq!(spec.unwrap().id, "model-a");
    }

    #[test]
    fn test_empty_registry() {
        let registry = ProviderRegistry::new();
        assert!(registry.all_models().is_empty());
        assert!(registry.active_model_spec().is_none());
    }
}
