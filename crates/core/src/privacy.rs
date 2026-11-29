//! Privacy filters applied before persisting clipboard captures.

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

/// Privacy-related configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    /// Honor OS “do not store / exclude from monitoring” clipboard formats.
    pub respect_os_formats: bool,
    /// Case-insensitive substrings matched against the source app path/name.
    pub blocked_apps: Vec<String>,
    /// Regex patterns; if any matches `searchable_text`, the capture is dropped.
    pub ignore_regexes: Vec<String>,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            respect_os_formats: true,
            blocked_apps: Vec::new(),
            ignore_regexes: Vec::new(),
        }
    }
}

/// Why a capture was rejected by privacy policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivacyDropReason {
    OsPrivacyFormat,
    BlockedApp { app: String },
    IgnoreRegex { pattern: String },
}

impl PrivacyDropReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OsPrivacyFormat => "os_privacy_format",
            Self::BlockedApp { .. } => "blocked_app",
            Self::IgnoreRegex { .. } => "ignore_regex",
        }
    }
}

/// Compiled privacy rules ready for hot-path checks.
#[derive(Debug, Clone)]
pub struct PrivacyFilters {
    blocked_apps: Vec<String>,
    ignore_regexes: Vec<(String, Regex)>,
}

impl PrivacyFilters {
    /// Build filters from config, compiling regexes once.
    pub fn from_config(config: &PrivacyConfig) -> CoreResult<Self> {
        let mut ignore_regexes = Vec::with_capacity(config.ignore_regexes.len());
        for pattern in &config.ignore_regexes {
            let trimmed = pattern.trim();
            if trimmed.is_empty() {
                continue;
            }
            let re = Regex::new(trimmed).map_err(|err| {
                CoreError::Config(format!("privacy.ignore_regexes invalid `{trimmed}`: {err}"))
            })?;
            ignore_regexes.push((trimmed.to_string(), re));
        }
        Ok(Self {
            blocked_apps: config
                .blocked_apps
                .iter()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
            ignore_regexes,
        })
    }

    /// Return a drop reason if the source app is blocked.
    pub fn check_app(&self, source_app: Option<&str>) -> Option<PrivacyDropReason> {
        let app = source_app.map(str::trim).filter(|s| !s.is_empty())?;
        let lower = app.to_ascii_lowercase();
        for blocked in &self.blocked_apps {
            if lower.contains(blocked) {
                return Some(PrivacyDropReason::BlockedApp {
                    app: app.to_string(),
                });
            }
        }
        None
    }

    /// Return a drop reason if searchable text matches an ignore regex.
    pub fn check_text(&self, text: &str) -> Option<PrivacyDropReason> {
        if text.is_empty() {
            return None;
        }
        for (pattern, re) in &self.ignore_regexes {
            if re.is_match(text) {
                return Some(PrivacyDropReason::IgnoreRegex {
                    pattern: pattern.clone(),
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_app_substring() {
        let filters = PrivacyFilters::from_config(&PrivacyConfig {
            blocked_apps: vec!["KeePass".into()],
            ..PrivacyConfig::default()
        })
        .expect("filters");
        assert!(filters
            .check_app(Some(r"C:\Program Files\KeePass\KeePass.exe"))
            .is_some());
        assert!(filters.check_app(Some("notepad.exe")).is_none());
    }

    #[test]
    fn ignore_regex_matches_secret() {
        let filters = PrivacyFilters::from_config(&PrivacyConfig {
            ignore_regexes: vec![r"(?i)password\s*[:=]".into()],
            ..PrivacyConfig::default()
        })
        .expect("filters");
        assert!(filters.check_text("Password: hunter2").is_some());
        assert!(filters.check_text("hello world").is_none());
    }

    #[test]
    fn invalid_regex_errors() {
        let err = PrivacyFilters::from_config(&PrivacyConfig {
            ignore_regexes: vec!["(".into()],
            ..PrivacyConfig::default()
        })
        .expect_err("bad regex");
        assert!(matches!(err, CoreError::Config(_)));
    }
}
