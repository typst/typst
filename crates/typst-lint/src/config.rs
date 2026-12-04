use ecow::{EcoString, eco_format};
use rustc_hash::FxHashMap;

use crate::{Level, Rule};

/// Which level each rule has.
///
/// Projects configure levels in the `[tool.lint]` table of their `typst.toml`:
///
/// ```toml
/// [tool.lint]
/// unreferenced-label = "warn"
/// unused-binding = "allow"
/// unknown-font = "error"
/// ```
#[derive(Debug, Clone, Default)]
pub struct Config {
    levels: FxHashMap<&'static str, Level>,
}

impl Config {
    /// Reads the `[tool.lint]` table of a `typst.toml` manifest.
    ///
    /// A manifest without that table yields the default levels.
    pub fn from_manifest(text: &str) -> Result<Self, EcoString> {
        let manifest: toml::Table = text
            .parse()
            .map_err(|err| eco_format!("failed to parse typst.toml ({err})"))?;

        let mut config = Self::default();
        let Some(table) = manifest.get("tool").and_then(|tool| tool.get("lint")) else {
            return Ok(config);
        };
        let Some(table) = table.as_table() else {
            return Err("`tool.lint` in typst.toml must be a table".into());
        };

        for (id, value) in table {
            let level = value.as_str().and_then(|s| s.parse().ok()).ok_or_else(|| {
                eco_format!(
                    "lint level of `{id}` in typst.toml must be \
                     \"allow\", \"warn\", or \"error\""
                )
            })?;
            config.set(id, level)?;
        }

        Ok(config)
    }

    /// Sets the level of the rule with the given id.
    pub fn set(&mut self, id: &str, level: Level) -> Result<(), EcoString> {
        let rule =
            crate::rule(id).ok_or_else(|| eco_format!("unknown lint rule `{id}`"))?;
        self.levels.insert(rule.id, level);
        Ok(())
    }

    /// The level of a rule.
    pub fn level(&self, rule: &Rule) -> Level {
        self.levels.get(rule.id).copied().unwrap_or(rule.level)
    }
}
