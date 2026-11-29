//! Sales orders are kept in a local database, completely separate from the
//! head-office .sdb files. JSON is only used for export/import.

use std::path::PathBuf;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::SalesOrderDoc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesOrderSummary {
    pub id: i64,
    pub name: String,
    pub cust: String,
    pub cname: String,
    pub items: usize,
    pub updated_at: String,
}

pub struct SalesOrderStore {
    pub conn: Connection,
    pub path: PathBuf,
}

impl SalesOrderStore {
    pub fn open() -> Result<Self> {
        let base = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(".pel");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("sales-orders.sqlite");
        let conn = Connection::open(&path)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS sales_order (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               name TEXT NOT NULL,
               doc TEXT NOT NULL,
               created_at TEXT NOT NULL DEFAULT '',
               updated_at TEXT NOT NULL DEFAULT '')",
            [],
        )?;
        Ok(Self { conn, path })
    }

    fn parse(doc: &str) -> SalesOrderDoc {
        serde_json::from_str(doc).unwrap_or_default()
    }

    pub fn list(&self) -> Result<Vec<SalesOrderSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id,name,doc,updated_at FROM sales_order ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let id: i64 = r.get(0)?;
            let name: String = r.get(1)?;
            let doc: String = r.get(2)?;
            let updated_at: String = r.get(3)?;
            let parsed = Self::parse(&doc);
            Ok(SalesOrderSummary {
                id, name,
                cust: parsed.hdr.cust,
                cname: parsed.hdr.cname,
                items: parsed.itm.len(),
                updated_at,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
    }

    pub fn get(&self, id: i64) -> Result<Option<(String, SalesOrderDoc)>> {
        let row: Option<(String, String)> = self.conn.query_row(
            "SELECT name,doc FROM sales_order WHERE id=?1", params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional()?;
        Ok(row.map(|(name, doc)| (name, Self::parse(&doc))))
    }

    pub fn create(&self, name: &str, doc: &SalesOrderDoc) -> Result<i64> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let json = serde_json::to_string(doc)?;
        self.conn.execute(
            "INSERT INTO sales_order (name,doc,created_at,updated_at) VALUES (?1,?2,?3,?3)",
            params![name, json, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update(&self, id: i64, name: &str, doc: &SalesOrderDoc) -> Result<()> {
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let json = serde_json::to_string(doc)?;
        self.conn.execute(
            "UPDATE sales_order SET name=?2,doc=?3,updated_at=?4 WHERE id=?1",
            params![id, name, json, now],
        )?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM sales_order WHERE id=?1", params![id])?;
        Ok(())
    }

    /// Return a safe JSON file name and the pretty-printed document.
    pub fn export_json(&self, id: i64) -> Result<(String, String)> {
        let (name, doc) = self.get(id)?.ok_or_else(|| {
            crate::error::PelError::NotFound(format!("sales order {}", id))
        })?;
        let base: String = name.chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let base = if base.is_empty() { "sales-order".to_string() } else { base };
        Ok((format!("{}.json", base), serde_json::to_string_pretty(&doc)?))
    }
}
