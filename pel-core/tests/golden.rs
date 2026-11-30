//! Golden checks against the generated databases supplied with the project.
//! Set PEL_TEST_DBS to a semicolon-separated list of .sdb paths, or leave it
//! unset to use the sample files in C:\rust\tmp when present.

use std::path::PathBuf;

use pel_core::db::Database;
use pel_core::logic::{aging_report, order_totals, round2};
use pel_core::repo;

fn sample_dbs() -> Vec<PathBuf> {
    if let Ok(v) = std::env::var("PEL_TEST_DBS") {
        return v.split(';').filter(|s| !s.is_empty()).map(PathBuf::from).collect();
    }
    let dir = PathBuf::from(r"C:\rust\tmp");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sdb"))
        .collect();
    files.sort();
    files
}

#[test]
fn generated_databases_are_readable_and_have_expected_metadata() {
    let files = sample_dbs();
    assert!(!files.is_empty(), "no sample .sdb files available");
    for path in files {
        let db = Database::open_read_only(&path).expect("open");
        let meta = db.meta().expect("metadata");
        assert!(!meta.db_date_raw.is_empty(), "{}", path.display());
        assert!(meta.db_date.is_some(), "{}", path.display());
        assert_eq!(meta.gst_rate, 0.05, "{}", path.display());
        assert_eq!(meta.version, "", "{}", path.display());
    }
}

#[test]
fn order_database_exposes_carry_over_back_orders_from_ordhdr2() {
    for path in sample_dbs() {
        let db = Database::open_read_only(&path).expect("open");
        let carry: String = db.conn.query_row(
            "SELECT group_concat(REFNO) FROM (SELECT REFNO FROM ordhdr2 EXCEPT SELECT REFNO FROM ordhdr)",
            [],
            |r| r.get::<_, Option<String>>(0),
        ).unwrap().unwrap_or_default();
        if carry.is_empty() {
            continue;
        }
        for refno in carry.split(',') {
            let lines = repo::get_order_lines(&db.conn, refno).expect("lines");
            assert!(lines.is_empty(), "carry-over {} must not be in editable orditm", refno);
        }
        let back = repo::list_back_orders(&db.conn, &Default::default()).expect("back orders");
        assert!(back.iter().any(|b| carry.contains(&b.refno)),
            "carry-over order must appear in back-order list for {}", path.display());
    }
}

#[test]
fn order_totals_and_analysis_work_on_real_lines() {
    for path in sample_dbs() {
        let db = Database::open_read_only(&path).expect("open");
        let headers: Vec<String> = db.conn.prepare("SELECT REFNO FROM ordhdr LIMIT 20")
            .unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap();
        for refno in headers {
            let lines = repo::get_order_lines(&db.conn, &refno).unwrap();
            let totals = order_totals(&lines, 0.05, true);
            let expected = round2(lines.iter().map(|l| l.ordqty as f64 * l.price).sum());
            assert_eq!(totals.subtotal, expected, "{} {}", path.display(), refno);
        }
        let analysis = repo::analysis_customers(&db.conn).unwrap();
        assert!(analysis.iter().all(|r| r.ytd_ord >= 0.0 && r.ytd_shp >= 0.0));
    }
}

#[test]
fn ar_aging_handles_balance_forward_and_post_dated_cheques() {
    for path in sample_dbs() {
        let db = Database::open_read_only(&path).expect("open");
        let meta = db.meta().unwrap();
        let as_of = meta.db_date.unwrap_or_default();
        let customers: Vec<String> = db.conn.prepare("SELECT CUST FROM cust LIMIT 10")
            .unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap();
        for cust in customers {
            let invoices = repo::ar_invoices(&db.conn, &cust, None).unwrap();
            let payments = repo::ar_payments(&db.conn, &cust, None).unwrap();
            let cheques = repo::ar_cheques(&db.conn, &cust).unwrap();
            let report = aging_report(&cust, "", &invoices, &payments, &cheques, &[], &as_of);
            assert!(report.net_ar.is_finite(), "{} {}", path.display(), cust);
            assert_eq!(report.cheques.len(), cheques.len());
        }
    }
}

#[test]
fn customer_ytd_only_counts_current_year_orders() {
    let db = Database::in_memory().unwrap();
    let c = &db.conn;
    let serial = (chrono::NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()
        - chrono::NaiveDate::from_ymd_opt(1899, 12, 30).unwrap()).num_days();
    c.execute("INSERT INTO zregistry (key,name,value) VALUES ('system.db.','date',?1)",
        rusqlite::params![serial.to_string()]).unwrap();
    c.execute("INSERT INTO cust (CUST,NAME) VALUES ('C1','Test')", []).unwrap();
    c.execute("INSERT INTO item (ITEM,DESCRIP,PRICE,CATAPAGE) VALUES ('I1','Test',2.0,'P1')", []).unwrap();
    for (refno, date) in [("R1", "2025-06-01"), ("R2", "2026-01-15")] {
        c.execute("INSERT INTO ordhdr2 (REFNO,REFDATE,CUST) VALUES (?1,?2,'C1')",
            rusqlite::params![refno, date]).unwrap();
        c.execute("INSERT INTO orditm2 (REFNO,ITEM,ORDQTY,SHPQTY,PRICE,DISC1,DISC2) VALUES (?1,'I1',10,10,2.0,0,0)",
            rusqlite::params![refno]).unwrap();
    }
    let rows = pel_core::repo::analysis_customers(c).unwrap();
    let r = rows.iter().find(|x| x.key == "C1").unwrap();
    assert_eq!(r.ytd_ord, 20.0); // only the 2026 order: 10 * 2.0
}

#[test]
fn order_detail_falls_back_to_ord2() {
    for path in sample_dbs() {
        let db = Database::open_read_only(&path).unwrap();
        for no in ["00043090", "00050134"] {
            let header = match pel_core::repo::get_order_any(&db.conn, no).unwrap() {
                Some(h) => h,
                None => continue, // order not present in this database
            };
            let lines = pel_core::repo::get_order_lines_any(&db.conn, no).unwrap();
            assert_eq!(header.refno, no);
            assert!(!lines.is_empty(), "{} should have lines in ord2", no);
        }
    }
}

#[test]
fn item_analysis_windows_use_order_dates() {
    let db = Database::in_memory().unwrap();
    let c = &db.conn;
    let as_of = chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
    let serial = (as_of - chrono::NaiveDate::from_ymd_opt(1899, 12, 30).unwrap()).num_days();
    c.execute("INSERT INTO zregistry (key,name,value) VALUES ('system.db.','date',?1)",
        rusqlite::params![serial.to_string()]).unwrap();
    c.execute("INSERT INTO cust (CUST,NAME) VALUES ('C1','Test Customer')", []).unwrap();
    c.execute("INSERT INTO item (ITEM,DESCRIP,CATAPAGE) VALUES ('I1','Test item','P1')", []).unwrap();
    for (refno, date) in [
        ("R1", "2025-06-01"), ("R2", "2025-11-01"), ("R3", "2025-12-01"),
        ("R4", "2026-01-15"), ("R5", "2026-11-20"),
    ] {
        c.execute("INSERT INTO ordhdr2 (REFNO,REFDATE,CUST) VALUES (?1,?2,'C1')",
            rusqlite::params![refno, date]).unwrap();
    }
    for (refno, ord, shp) in [("R1", 10, 5), ("R2", 20, 10), ("R3", 30, 15), ("R4", 40, 20), ("R5", 50, 25)] {
        c.execute("INSERT INTO orditm2 (REFNO,ITEM,ORDQTY,SHPQTY) VALUES (?1,'I1',?2,?3)",
            rusqlite::params![refno, ord, shp]).unwrap();
    }
    let rows = pel_core::repo::analysis_customer_items(c, "C1").unwrap();
    let r = rows.iter().find(|x| x.key == "I1").unwrap();
    assert_eq!(r.catpage, "P1");
    assert_eq!((r.last_mtd_ord, r.last_mtd_shp), (30, 15));
    assert_eq!((r.last_eoy_ord, r.last_eoy_shp), (60, 30));
    assert_eq!((r.cur_mtd_ord, r.cur_mtd_shp), (90, 45));
}

#[test]
fn in_memory_database_uses_legacy_schema() {
    let db = Database::in_memory().unwrap();
    let tables: Vec<String> = db.conn.prepare("SELECT name FROM sqlite_master WHERE type='table'")
        .unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap()
        .collect::<rusqlite::Result<Vec<_>>>().unwrap();
    assert_eq!(tables.len(), pel_core::schema::TABLES.len());
    for t in pel_core::schema::TABLES {
        assert!(tables.contains(&t.to_string()), "missing {}", t);
    }
}

#[test]
fn next_number_preserves_legacy_increment() {
    let db = Database::in_memory().unwrap();
    assert_eq!(db.next_number("RefOrder", 6).unwrap(), "000001");
    assert_eq!(db.next_number("RefOrder", 6).unwrap(), "000002");
    assert_eq!(db.next_number("RefOrder", 6).unwrap(), "000004");
}
