use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OpenFlags};

use crate::error::{PelError, Result};
use crate::models::{RegistryMeta, REG_DB_DATE, REG_DB_GSTRATE, REG_DB_REFPREFIX, REG_DB_VERSION, REG_SYS_DB};
use crate::schema;

pub struct Database {
    pub conn: Connection,
    pub path: PathBuf,
    pub read_only: bool,
}

impl Database {
    /// Open a generated .sdb file for read/write. The file must already exist;
    /// this never creates or modifies the schema.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Err(PelError::InvalidDatabase(format!("not a file: {}", path.display())));
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let conn = Connection::open_with_flags(&path, flags)?;
        let found = schema::verify_schema(&conn)
            .map_err(|e| PelError::InvalidDatabase(e.to_string()))?;
        tracing::debug!("opened {} with {} tables", path.display(), found.len());
        Ok(Self { conn, path, read_only: false })
    }

    /// Open a generated .sdb file strictly for reading (discovery, reports).
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Err(PelError::InvalidDatabase(format!("not a file: {}", path.display())));
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let conn = Connection::open_with_flags(&path, flags)?;
        let found = schema::verify_schema(&conn)
            .map_err(|e| PelError::InvalidDatabase(e.to_string()))?;
        tracing::debug!("opened read-only {} with {} tables", path.display(), found.len());
        Ok(Self { conn, path, read_only: true })
    }

    /// Open an in-memory database with the exact legacy schema (tests only).
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        schema::create_schema(&conn)?;
        Ok(Self { conn, path: PathBuf::from(":memory:"), read_only: false })
    }

    pub fn registry_value(&self, key: &str, name: &str) -> Result<Option<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT value FROM zregistry WHERE key=?1 AND name=?2 ORDER BY value LIMIT 1",
        )?;
        let mut rows = stmt.query(params![key, name])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get::<_, String>(0)?)),
            None => Ok(None),
        }
    }

    pub fn set_registry_value(&self, key: &str, name: &str, value: &str) -> Result<()> {
        if self.read_only {
            return Err(PelError::Validation("database is read-only".into()));
        }
        let exists = self.registry_value(key, name)?.is_some();
        if exists {
            self.conn.execute(
                "UPDATE zregistry SET value=?3 WHERE key=?1 AND name=?2",
                params![key, name, value],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO zregistry (key,name,value) VALUES (?1,?2,?3)",
                params![key, name, value],
            )?;
        }
        Ok(())
    }

    /// Read the metadata used by the main form on open.
    pub fn meta(&self) -> Result<RegistryMeta> {
        let date_raw = self.registry_value(REG_SYS_DB, REG_DB_DATE)?.unwrap_or_default();
        let gst_rate = self
            .registry_value(REG_SYS_DB, REG_DB_GSTRATE)?
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.05);
        let ref_prefix = self
            .registry_value(REG_SYS_DB, REG_DB_REFPREFIX)?
            .unwrap_or_default();
        let version = self
            .registry_value(REG_SYS_DB, REG_DB_VERSION)?
            .unwrap_or_default();
        let data_type = self
            .registry_value(REG_SYS_DB, "type")?
            .unwrap_or_default();

        // Legacy DBF import stores the date as a TDateTime serial number
        // (OLE automation date, epoch 1899-12-30). Older files may store text.
        let db_date = if date_raw.is_empty() {
            None
        } else if let Ok(serial) = date_raw.parse::<i64>() {
            NaiveDate::from_ymd_opt(1899, 12, 30)
                .and_then(|epoch| epoch.checked_add_signed(Duration::days(serial)))
                .map(|d| d.format("%Y-%m-%d").to_string())
        } else {
            Some(date_raw.clone())
        };

        // A database that has no prior-year orders is likely an older export
        // that was generated before the history tables were included.
        let has_last_year_orders = db_date.as_ref()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .map(|d| {
                let year = d.year();
                let from = format!("{:04}-01-01", year - 1);
                let to = format!("{:04}-01-01", year);
                match self.conn.query_row(
                    "SELECT 1 FROM ordhdr2 WHERE REFDATE>=?1 AND REFDATE<?2 LIMIT 1",
                    params![from, to], |_| Ok(1),
                ).optional() {
                    Ok(Some(_)) => true,
                    Ok(None) => false,
                    Err(_) => true, // don't warn on a query problem
                }
            })
            .unwrap_or(true);

        // Warn when the file is more than a year behind the current date.
        let old_database = db_date.as_ref()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .map(|d| d < chrono::Utc::now().date_naive() - chrono::Duration::days(365))
            .unwrap_or(false);

        Ok(RegistryMeta {
            db_date_raw: date_raw,
            db_date,
            gst_rate,
            ref_prefix,
            version,
            data_type,
            has_last_year_orders,
            old_database,
        })
    }

    /// Port of TdbNumber::GetNextNumber for the embedded SQLite branch.
    /// The legacy code stores `n+1` while returning `n`; that behavior is
    /// deliberately preserved for file compatibility.
    pub fn next_number(&self, ctrlid: &str, len: usize) -> Result<String> {
        if self.read_only {
            return Err(PelError::Validation("database is read-only".into()));
        }
        let current: Option<i64> = self
            .conn
            .query_row(
                "SELECT number FROM znumber WHERE ctrlid=?1",
                params![ctrlid],
                |r| r.get(0),
            )
            .optional()?;
        let s = match current {
            Some(v) => {
                let n = v + 1;
                self.conn.execute(
                    "UPDATE znumber SET number=?2 WHERE ctrlid=?1",
                    params![ctrlid, n + 1],
                )?;
                format_number(n, len)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO znumber (ctrlid, number) VALUES (?1, '1')",
                    params![ctrlid],
                )?;
                format_number(1, len)
            }
        };
        Ok(s)
    }
}

fn format_number(n: i64, len: usize) -> String {
    let raw = n.to_string();
    if len == 0 || raw.len() >= len {
        raw
    } else {
        format!("{}{}", "0".repeat(len - raw.len()), raw)
    }
}

/// Small extension trait to make query_row's Optional extension available.
trait OptionalExt<T> {
    fn optional(self) -> Result<Option<T>>;
}

impl<T> OptionalExt<T> for std::result::Result<T, rusqlite::Error> {
    fn optional(self) -> Result<Option<T>> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
