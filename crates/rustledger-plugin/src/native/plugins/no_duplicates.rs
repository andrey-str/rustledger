//! Hash-based duplicate transaction detection.
//!
//! Thin wrapper around [`rustledger_ops::dedup::find_structural_duplicates`].
//! The core hashing and dedup logic lives in `rustledger-ops`; this plugin
//! adapts it to the `NativePlugin` interface.
//!
//! Mirrors Python beancount's `beancount.plugins.noduplicates`.

use crate::types::{PluginInput, PluginOp, PluginOutput};

use super::super::{NativePlugin, RegularPlugin};

/// Plugin that detects duplicate transactions based on structural hash.
pub struct NoDuplicatesPlugin;

#[derive(Debug, Clone, Copy, Default)]
struct NoDuplicatesConfig {
    exclude_narration: bool,
}

impl NoDuplicatesConfig {
    fn parse(config: Option<&str>) -> Self {
        let Some(config) = config else {
            return Self::default();
        };

        let mut parsed = Self::default();
        parsed.exclude_narration =
            config_enables_any(config, &["exclude_narration", "ignore_narration"]);
        parsed
    }
}

impl From<NoDuplicatesConfig> for rustledger_ops::dedup::StructuralDedupConfig {
    fn from(config: NoDuplicatesConfig) -> Self {
        Self {
            exclude_narration: config.exclude_narration,
        }
    }
}

fn config_enables_any(config: &str, keys: &[&str]) -> bool {
    let normalized = config.to_ascii_lowercase().replace('-', "_");
    let trimmed = normalized.trim();
    if matches!(trimmed, "true" | "yes" | "on" | "1") {
        return true;
    }

    keys.iter().any(|key| config_key_enabled(trimmed, key))
}

fn config_key_enabled(config: &str, key: &str) -> bool {
    let Some(index) = config.find(key) else {
        return false;
    };
    let tail = config[index + key.len()..]
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\'' || c == '"');
    if tail.is_empty() || tail.starts_with(',') || tail.starts_with(';') || tail.starts_with('}') {
        return true;
    }

    let value = tail
        .trim_start_matches(|c: char| {
            c.is_whitespace() || c == ':' || c == '=' || c == '\'' || c == '"'
        })
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\'' || c == '"');
    let value = value
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default();

    matches!(value, "true" | "yes" | "on" | "1")
}

impl NativePlugin for NoDuplicatesPlugin {
    fn name(&self) -> &'static str {
        "noduplicates"
    }

    fn description(&self) -> &'static str {
        "Hash-based duplicate transaction detection"
    }

    fn process(&self, input: PluginInput) -> PluginOutput {
        let config = NoDuplicatesConfig::parse(input.config.as_deref()).into();
        let duplicates = rustledger_ops::dedup::find_structural_duplicates_with_config(
            &input.directives,
            config,
        );
        let errors = duplicates
            .iter()
            .map(rustledger_ops::dedup::StructuralDuplicate::to_plugin_error)
            .collect();

        PluginOutput {
            ops: (0..input.directives.len()).map(PluginOp::Keep).collect(),
            errors,
        }
    }
}

impl RegularPlugin for NoDuplicatesPlugin {}
