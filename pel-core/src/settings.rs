use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Internal record of recently opened databases. It is not exposed in the UI;
/// it only lets the Open dialog show the last files used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentDatabases {
    #[serde(default)]
    pub last_database: String,
    #[serde(default)]
    pub recent_databases: Vec<String>,
}

impl Default for RecentDatabases {
    fn default() -> Self {
        Self { last_database: String::new(), recent_databases: Vec::new() }
    }
}

pub fn default_config_path() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(".pel").join("recent.json")
}

impl RecentDatabases {
    pub fn load(path: &std::path::Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }

    /// Remember a database path (most recent first).
    pub fn remember_database(&mut self, path: &str) {
        self.recent_databases.retain(|p| p != path);
        self.recent_databases.insert(0, path.to_string());
        self.recent_databases.truncate(12);
        self.last_database = path.to_string();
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
