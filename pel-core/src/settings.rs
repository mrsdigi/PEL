use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Cross-platform replacement for the legacy Windows-registry settings
/// (`\Software\Ordering\Main`) and per-form column layouts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub last_database: String,
    #[serde(default)]
    pub recent_databases: Vec<String>,
    pub log_statements: bool,
    pub smtp: SmtpSettings,
    /// Per-form column configuration: form name -> column -> visible/width.
    pub columns: BTreeMap<String, BTreeMap<String, ColumnSetting>>,
    /// Last selected page for tabbed forms.
    pub tabs: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub from: String,
    pub use_tls: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColumnSetting {
    pub visible: bool,
    pub width: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            last_database: String::new(),
            recent_databases: Vec::new(),
            log_statements: false,
            smtp: SmtpSettings { port: 25, ..Default::default() },
            columns: BTreeMap::new(),
            tabs: BTreeMap::new(),
        }
    }
}

pub fn default_config_path() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(".pel").join("settings.json")
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }

    /// Remember a database path in the recent list (most recent first).
    pub fn remember_database(&mut self, path: &str) {
        self.recent_databases.retain(|p| p != path);
        self.recent_databases.insert(0, path.to_string());
        self.recent_databases.truncate(12);
    }

    pub fn save(&self, path: &std::path::Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(path, text)?;
        Ok(())
    }
}
