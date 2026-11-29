use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use pel_core::db::Database;
use pel_core::schema;

#[derive(Parser)]
#[command(name = "pel-cli", about = "PEL database inspection and verification tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the tables, columns and row counts of a generated .sdb file.
    Inspect { path: PathBuf },
    /// Print the registry metadata of a generated .sdb file.
    Meta { path: PathBuf },
}

fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let cli = Cli::parse();
    match cli.command {
        Command::Inspect { path } => inspect(&path)?,
        Command::Meta { path } => {
            let db = Database::open_read_only(&path)?;
            let meta = db.meta()?;
            println!("{}", serde_json::to_string_pretty(&meta)?);
        }
    }
    Ok(())
}

fn inspect(path: &PathBuf) -> Result<()> {
    let db = Database::open_read_only(path)?;
    println!("file: {}", path.display());
    let tables = schema::verify_schema(&db.conn)?;
    println!("tables: {}", tables.len());
    for table in schema::TABLES {
        let count: i64 = db.conn.query_row(
            &format!("SELECT count(*) FROM {}", table),
            [],
            |r| r.get(0),
        )?;
        let mut stmt = db.conn.prepare(&format!("PRAGMA table_info({})", table))?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        println!("{:>10} {:>7}  {}", count, cols.len(), table);
        println!("            {}", cols.join(", "));
    }
    Ok(())
}
