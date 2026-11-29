//! Exact legacy schema. These statements are only used to build test fixtures;
//! they are never executed against a generated .sdb file.

pub const TABLES: &[&str] = &[
    "arinv", "archq", "arlnk", "arpay", "cust", "custsale", "item", "ordhdr",
    "ordhdr2", "orditm", "orditm2", "znumber", "zregistry",
];

pub const DDL: &[&str] = &[
    r#"CREATE TABLE zregistry (key text DEFAULT '',name text DEFAULT '',value text DEFAULT '',data1 text DEFAULT '',data2 text DEFAULT '')"#,
    r#"CREATE TABLE znumber (ctrlid text PRIMARY KEY NOT NULL,number int4 DEFAULT '0',descrip text)"#,
    r#"CREATE TABLE item (ITEM text PRIMARY KEY NOT NULL,SUPP text DEFAULT '',SITEM text DEFAULT '',STATUS text DEFAULT '',DESCRIP text DEFAULT '',PRODLINE text DEFAULT '',BARCODE text DEFAULT '',BARCODE2 text DEFAULT '',CATAPAGE text DEFAULT '',CATAGORY text DEFAULT '',CASEPACK integer DEFAULT '0',DISPQTY integer DEFAULT '0',CARTON text DEFAULT '',INNER integer DEFAULT '',PIECES text DEFAULT '',GCTNWT double DEFAULT '0',GCTNLEN double DEFAULT '0',GCTNWID double DEFAULT '0',GCTNHGH double DEFAULT '0',INNWT double DEFAULT '0',INNLEN double DEFAULT '0',INNWID double DEFAULT '0',INNHGH double DEFAULT '0',ITEMWT double DEFAULT '0',ITEMLEN double DEFAULT '0',ITEMWID double DEFAULT '0',ITEMHGH double DEFAULT '0',ORIGIN text DEFAULT '',SHPFROM text DEFAULT '',ITRAIFF text DEFAULT '',WEIGHT double DEFAULT '0',RACK text DEFAULT '',DUTY double DEFAULT '',FOBCUR text DEFAULT '',FOBCOST double DEFAULT '0',LANCOST double DEFAULT '',AVECOST double DEFAULT '',COST double DEFAULT '',PRICE double DEFAULT '',MINQTY integer DEFAULT '',OHQTY integer DEFAULT '',OOQTY integer DEFAULT '',BOQTY integer DEFAULT '',POQTY integer DEFAULT 'f',ETARR1 text DEFAULT 'f',ETQTY1 integer DEFAULT 'f',ETADATE date DEFAULT 'f',ETARR2 text DEFAULT 'f',ETQTY2 integer DEFAULT 'f',COMMENT1 text DEFAULT 'f',COMMENT2 text DEFAULT 'f',COMMENT3 text DEFAULT 'f',RECQTY integer DEFAULT 'f',RECDATE date DEFAULT 'f',PROJSHIP integer DEFAULT 'f',GPROFIT double DEFAULT 'f',NCUSTOMER integer DEFAULT 'f',TOQTY integer DEFAULT 'f',TSQTY integer DEFAULT 'f',TAMT double DEFAULT 'f',TCOST double DEFAULT 'f',TDRQTY integer DEFAULT 'f',TNRQTY integer DEFAULT 'f',TRAMT double DEFAULT 'f',MDATE date)"#,
    r#"CREATE TABLE cust (CUST text PRIMARY KEY NOT NULL,NAME text DEFAULT '',SHIP_ADDR1 text DEFAULT '',SHIP_ADDR2 text DEFAULT '',SHIP_ADDR3 text DEFAULT '',SHIP_PCODE text DEFAULT '',SOLD_ADDR1 text DEFAULT '',SOLD_ADDR2 text DEFAULT '',SOLD_ADDR3 text DEFAULT '',SOLD_PCODE text DEFAULT '',PHONE1 text DEFAULT '',PHONE2 text DEFAULT '',FAX text DEFAULT '',CONTACT1 text DEFAULT '',CONTACT2 text DEFAULT '',EMAIL text DEFAULT '',DISTRICT text DEFAULT '',SALESMAN1 text DEFAULT '',SUB_SMAN1 text DEFAULT '',PRODLINE1 text DEFAULT '',SALESMAN2 text DEFAULT '',SUB_SMAN2 text DEFAULT '',PRODLINE2 text DEFAULT '',SALESMAN3 text DEFAULT '',SUB_SMAN3 text DEFAULT '',PRODLINE3 text DEFAULT '',PST_NO text DEFAULT '',SHIP_VIA text DEFAULT '',SHIP_ZONE text DEFAULT '',UPS_ZONE text DEFAULT '',FLAT_RATE text DEFAULT '',COMMENT1 text DEFAULT '',COMMENT2 text DEFAULT '',SEND_CATA boolean DEFAULT 'f',PRT_LABEL boolean DEFAULT 'f',MDATE date)"#,
    r#"CREATE TABLE custsale (CUST text DEFAULT '',PRODLINE text DEFAULT '',NDATE date,YTDORD double DEFAULT '0',YTDSHP double DEFAULT '0')"#,
    r#"CREATE TABLE arinv (cust text DEFAULT '',inv1 text DEFAULT '',inv2 text DEFAULT '',inv3 text DEFAULT '',inv4 text DEFAULT '',invdate date DEFAULT '',shpdate date DEFAULT '',duedate date DEFAULT '0',sub double DEFAULT '0',disc1 double DEFAULT '',disc2 double DEFAULT '',freight double DEFAULT '',handle double DEFAULT '',gstax double DEFAULT '',pstax double DEFAULT '',invamt double DEFAULT '0',remark text DEFAULT '',balanced boolean DEFAULT '',paydate date DEFAULT '',posted boolean DEFAULT '0',mdate date)"#,
    r#"CREATE TABLE arpay (cust text DEFAULT '',paydate date DEFAULT '',payamt double DEFAULT '',balanced boolean DEFAULT '',invnos text DEFAULT '',remark text DEFAULT '',posted boolean DEFAULT '0',mdate date)"#,
    r#"CREATE TABLE arlnk (cust text DEFAULT '',ilnk text DEFAULT '',plnk date DEFAULT '',invno text DEFAULT '',void boolean)"#,
    r#"CREATE TABLE archq (cust text DEFAULT '',chqdate date DEFAULT '',chqno text DEFAULT '',chqamt double)"#,
    r#"CREATE TABLE ordhdr (REFNO text PRIMARY KEY NOT NULL,REFDATE date DEFAULT '',SALESMAN text DEFAULT '',PRODLINE text DEFAULT '',CUST text DEFAULT '',CNAME text DEFAULT '',CORDNO text DEFAULT '',CFOB text DEFAULT '',CSHIP text DEFAULT '',CTERM text DEFAULT '',CDATE date DEFAULT '',SHPDATE date DEFAULT '',LSTDATE date DEFAULT '',ISSUE boolean DEFAULT 'f',AUTOMUR double DEFAULT '0',BULKDISC boolean DEFAULT 'f',EXCHARGE double DEFAULT '',NOBOXES integer DEFAULT '0',BOXCOUNT integer DEFAULT '0',COMMENT1 text DEFAULT '',COMMENT2 text DEFAULT '',COMMENT3 text DEFAULT '',MDATE date)"#,
    r#"CREATE TABLE orditm (REFNO text NOT NULL,ITEM text NOT NULL,ORDQTY integer DEFAULT '0',SHPQTY integer DEFAULT '0',BOQTY integer DEFAULT '0',ISQTY integer DEFAULT '0',PRICE double DEFAULT '0',DTYPE1 text DEFAULT '',DISC1 integer DEFAULT '0',DTYPE2 text DEFAULT '',DISC2 integer DEFAULT '0',TMPQUOT integer DEFAULT '0',TMPSHIP integer DEFAULT '0',MDATE date)"#,
    r#"CREATE TABLE ordhdr2 (REFNO text PRIMARY KEY NOT NULL,REFDATE date DEFAULT '',SALESMAN text DEFAULT '',PRODLINE text DEFAULT '',CUST text DEFAULT '',CNAME text DEFAULT '',CORDNO text DEFAULT '',CFOB text DEFAULT '',CSHIP text DEFAULT '',CTERM text DEFAULT '',CDATE date DEFAULT '',SHPDATE date DEFAULT '',LSTDATE date DEFAULT '',ISSUE boolean DEFAULT 'f',AUTOMUR double DEFAULT '0',BULKDISC boolean DEFAULT 'f',EXCHARGE double DEFAULT '',NOBOXES integer DEFAULT '0',BOXCOUNT integer DEFAULT '0',COMMENT1 text DEFAULT '',COMMENT2 text DEFAULT '',COMMENT3 text DEFAULT '',MDATE date)"#,
    r#"CREATE TABLE orditm2 (REFNO text NOT NULL,ITEM text NOT NULL,ORDQTY integer DEFAULT '0',SHPQTY integer DEFAULT '0',BOQTY integer DEFAULT '0',ISQTY integer DEFAULT '0',PRICE double DEFAULT '0',DTYPE1 text DEFAULT '',DISC1 integer DEFAULT '0',DTYPE2 text DEFAULT '',DISC2 integer DEFAULT '0',TMPQUOT integer DEFAULT '0',TMPSHIP integer DEFAULT '0',MDATE date)"#,
];

/// Build an empty database with the exact legacy schema (test fixtures only).
pub fn create_schema(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    for ddl in DDL {
        conn.execute(ddl, [])?;
    }
    Ok(())
}

/// Verify that a database opened by the application has the expected legacy schema.
pub fn verify_schema(conn: &rusqlite::Connection) -> anyhow::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type='table'")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut found = Vec::new();
    for r in rows {
        found.push(r?);
    }
    let mut missing = Vec::new();
    for table in TABLES {
        if !found.iter().any(|f| f == table) {
            missing.push((*table).to_string());
        }
    }
    if missing.is_empty() {
        Ok(found)
    } else {
        anyhow::bail!("missing legacy tables: {}", missing.join(", "))
    }
}
