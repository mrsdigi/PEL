use chrono::Datelike;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::{PelError, Result};
use crate::logic::{discounted_amount, round2};
use crate::models::*;

/// Legacy imports sometimes stored text (e.g. the default 'f') in columns
/// declared as integer/double. Convert defensively instead of failing.
trait LegacyValue: Sized {
    fn from_value(v: rusqlite::types::Value) -> Self;
}

impl LegacyValue for String {
    fn from_value(v: rusqlite::types::Value) -> Self {
        match v {
            rusqlite::types::Value::Text(s) => s,
            rusqlite::types::Value::Integer(n) => n.to_string(),
            rusqlite::types::Value::Real(x) => x.to_string(),
            rusqlite::types::Value::Blob(b) => String::from_utf8_lossy(&b).to_string(),
            rusqlite::types::Value::Null => String::new(),
        }
    }
}

impl LegacyValue for i64 {
    fn from_value(v: rusqlite::types::Value) -> Self {
        match v {
            rusqlite::types::Value::Integer(n) => n,
            rusqlite::types::Value::Real(x) => x as i64,
            rusqlite::types::Value::Text(s) => s.trim().parse().unwrap_or(0),
            _ => 0,
        }
    }
}

impl LegacyValue for f64 {
    fn from_value(v: rusqlite::types::Value) -> Self {
        match v {
            rusqlite::types::Value::Real(x) => x,
            rusqlite::types::Value::Integer(n) => n as f64,
            rusqlite::types::Value::Text(s) => s.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }
}

fn gv<T: LegacyValue>(row: &Row<'_>, col: &str) -> rusqlite::Result<T> {
    let v: rusqlite::types::Value = row.get(col)?;
    Ok(T::from_value(v))
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ListFilter {
    pub code: String,
    pub name: String,
    pub phone: String,
    pub from: String,
    pub to: String,
    pub customer: String,
    pub item: String,
    pub descrip: String,
    pub cordno: String,
    pub limit: i64,
}

impl ListFilter {
    fn sql_limit(&self) -> i64 {
        if self.limit <= 0 { 5000 } else { self.limit.min(50000) }
    }
}

// ---------------------------------------------------------------------------
// Customers

macro_rules! customer_map {
    ($row:expr) => {
        Ok(Customer {
            cust: gv($row, "CUST")?,
            name: gv($row, "NAME")?,
            ship_addr1: gv($row, "SHIP_ADDR1")?,
            ship_addr2: gv($row, "SHIP_ADDR2")?,
            ship_addr3: gv($row, "SHIP_ADDR3")?,
            ship_pcode: gv($row, "SHIP_PCODE")?,
            sold_addr1: gv($row, "SOLD_ADDR1")?,
            sold_addr2: gv($row, "SOLD_ADDR2")?,
            sold_addr3: gv($row, "SOLD_ADDR3")?,
            sold_pcode: gv($row, "SOLD_PCODE")?,
            phone1: gv($row, "PHONE1")?,
            phone2: gv($row, "PHONE2")?,
            fax: gv($row, "FAX")?,
            contact1: gv($row, "CONTACT1")?,
            contact2: gv($row, "CONTACT2")?,
            email: gv($row, "EMAIL")?,
            district: gv($row, "DISTRICT")?,
            salesman1: gv($row, "SALESMAN1")?,
            subsman1: gv($row, "SUB_SMAN1")?,
            prodline1: gv($row, "PRODLINE1")?,
            salesman2: gv($row, "SALESMAN2")?,
            subsman2: gv($row, "SUB_SMAN2")?,
            prodline2: gv($row, "PRODLINE2")?,
            salesman3: gv($row, "SALESMAN3")?,
            subsman3: gv($row, "SUB_SMAN3")?,
            prodline3: gv($row, "PRODLINE3")?,
            pst_no: gv($row, "PST_NO")?,
            ship_via: gv($row, "SHIP_VIA")?,
            ship_zone: gv($row, "SHIP_ZONE")?,
            ups_zone: gv($row, "UPS_ZONE")?,
            flat_rate: gv($row, "FLAT_RATE")?,
            comment1: gv($row, "COMMENT1")?,
            comment2: gv($row, "COMMENT2")?,
            send_cata: gv($row, "SEND_CATA")?,
            prt_label: gv($row, "PRT_LABEL")?,
            mdate: gv($row, "MDATE")?,
        })
    };
}

pub fn get_customer(conn: &Connection, code: &str) -> Result<Option<Customer>> {
    conn.query_row("SELECT * FROM cust WHERE CUST=?1", params![code], |r| customer_map!(r))
        .optional()
        .map_err(Into::into)
}

/// fmCustomerList.cpp actFindExecute().
pub fn list_customers(conn: &Connection, f: &ListFilter) -> Result<Vec<Customer>> {
    let mut sql = String::from("SELECT * FROM cust WHERE 1=1");
    let mut args: Vec<String> = Vec::new();
    if !f.name.is_empty() {
        sql.push_str(" AND UPPER(NAME) LIKE ?");
        args.push(format!("%{}%", f.name.to_uppercase()));
    }
    if !f.phone.is_empty() {
        sql.push_str(" AND PHONE1 LIKE ?");
        args.push(format!("%{}%", f.phone));
    }
    if !f.code.is_empty() {
        sql.push_str(" AND CUST LIKE ?");
        args.push(format!("{}%", f.code));
    }
    sql.push_str(" ORDER BY CUST LIMIT ?");
    args.push(f.sql_limit().to_string());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| customer_map!(r),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn upsert_customer(conn: &Connection, c: &Customer) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO cust (
          CUST,NAME,SHIP_ADDR1,SHIP_ADDR2,SHIP_ADDR3,SHIP_PCODE,
          SOLD_ADDR1,SOLD_ADDR2,SOLD_ADDR3,SOLD_PCODE,PHONE1,PHONE2,FAX,
          CONTACT1,CONTACT2,EMAIL,DISTRICT,SALESMAN1,SUB_SMAN1,PRODLINE1,
          SALESMAN2,SUB_SMAN2,PRODLINE2,SALESMAN3,SUB_SMAN3,PRODLINE3,
          PST_NO,SHIP_VIA,SHIP_ZONE,UPS_ZONE,FLAT_RATE,COMMENT1,COMMENT2,
          SEND_CATA,PRT_LABEL,MDATE)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,
                 ?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,
                 ?34,?35,?36)",
        params![c.cust,c.name,c.ship_addr1,c.ship_addr2,c.ship_addr3,c.ship_pcode,
                c.sold_addr1,c.sold_addr2,c.sold_addr3,c.sold_pcode,c.phone1,c.phone2,c.fax,
                c.contact1,c.contact2,c.email,c.district,c.salesman1,c.subsman1,c.prodline1,
                c.salesman2,c.subsman2,c.prodline2,c.salesman3,c.subsman3,c.prodline3,
                c.pst_no,c.ship_via,c.ship_zone,c.ups_zone,c.flat_rate,c.comment1,c.comment2,
                c.send_cata,c.prt_label,c.mdate],
    )?;
    Ok(())
}

pub fn delete_customer(conn: &Connection, code: &str) -> Result<()> {
    conn.execute("DELETE FROM cust WHERE CUST=?1", params![code])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Items

fn map_item(r: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        item: gv(r, "ITEM")?, supp: gv(r, "SUPP")?, sitem: gv(r, "SITEM")?,
        status: gv(r, "STATUS")?, descrip: gv(r, "DESCRIP")?, prodline: gv(r, "PRODLINE")?,
        barcode: gv(r, "BARCODE")?, barcode2: gv(r, "BARCODE2")?, catapage: gv(r, "CATAPAGE")?,
        catagory: gv(r, "CATAGORY")?, casepack: gv(r, "CASEPACK")?, dispqty: gv(r, "DISPQTY")?,
        carton: gv(r, "CARTON")?, inner: gv(r, "INNER")?, pieces: gv(r, "PIECES")?,
        gctnwt: gv(r, "GCTNWT")?, gctnlen: gv(r, "GCTNLEN")?, gctnwid: gv(r, "GCTNWID")?,
        gctnhgh: gv(r, "GCTNHGH")?, innwt: gv(r, "INNWT")?, innlen: gv(r, "INNLEN")?,
        innwid: gv(r, "INNWID")?, innhgh: gv(r, "INNHGH")?, itemwt: gv(r, "ITEMWT")?,
        itemlen: gv(r, "ITEMLEN")?, itemwid: gv(r, "ITEMWID")?, itemhgh: gv(r, "ITEMHGH")?,
        origin: gv(r, "ORIGIN")?, shpfrom: gv(r, "SHPFROM")?, itraiff: gv(r, "ITRAIFF")?,
        weight: gv(r, "WEIGHT")?, rack: gv(r, "RACK")?, duty: gv(r, "DUTY")?,
        fobcur: gv(r, "FOBCUR")?, fobcost: gv(r, "FOBCOST")?, lancost: gv(r, "LANCOST")?,
        avecost: gv(r, "AVECOST")?, cost: gv(r, "COST")?, price: gv(r, "PRICE")?,
        minqty: gv(r, "MINQTY")?, ohqty: gv(r, "OHQTY")?, ooqty: gv(r, "OOQTY")?,
        boqty: gv(r, "BOQTY")?, poqty: gv(r, "POQTY")?, etarr1: gv(r, "ETARR1")?,
        etqty1: gv(r, "ETQTY1")?, etadate: gv(r, "ETADATE")?, etarr2: gv(r, "ETARR2")?,
        etqty2: gv(r, "ETQTY2")?, comment1: gv(r, "COMMENT1")?, comment2: gv(r, "COMMENT2")?,
        comment3: gv(r, "COMMENT3")?, recqty: gv(r, "RECQTY")?, recdate: gv(r, "RECDATE")?,
        projship: gv(r, "PROJSHIP")?, gprofit: gv(r, "GPROFIT")?, ncustomer: gv(r, "NCUSTOMER")?,
        toqty: gv(r, "TOQTY")?, tsqty: gv(r, "TSQTY")?, tamt: gv(r, "TAMT")?,
        tcost: gv(r, "TCOST")?, tdrqty: gv(r, "TDRQTY")?, tnrqty: gv(r, "TNRQTY")?,
        tramt: gv(r, "TRAMT")?, mdate: gv(r, "MDATE")?,
    })
}

pub fn get_item(conn: &Connection, code: &str) -> Result<Option<Item>> {
    conn.query_row("SELECT * FROM item WHERE ITEM=?1", params![code], map_item)
        .optional()
        .map_err(Into::into)
}

/// fmItemList.cpp actFindExecute().
pub fn list_items(conn: &Connection, f: &ListFilter) -> Result<Vec<Item>> {
    let mut sql = String::from("SELECT * FROM item WHERE 1=1");
    let mut args: Vec<String> = Vec::new();
    if !f.code.is_empty() {
        sql.push_str(" AND ITEM LIKE ?");
        args.push(format!("{}%", f.code));
    }
    if !f.name.is_empty() {
        sql.push_str(" AND UPPER(DESCRIP) LIKE ?");
        args.push(format!("%{}%", f.name.to_uppercase()));
    }
    sql.push_str(" ORDER BY ITEM LIMIT ?");
    args.push(f.sql_limit().to_string());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        map_item,
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn upsert_item(conn: &Connection, x: &Item) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO item (
          ITEM,SUPP,SITEM,STATUS,DESCRIP,PRODLINE,BARCODE,BARCODE2,CATAPAGE,CATAGORY,
          CASEPACK,DISPQTY,CARTON,INNER,PIECES,GCTNWT,GCTNLEN,GCTNWID,GCTNHGH,
          INNWT,INNLEN,INNWID,INNHGH,ITEMWT,ITEMLEN,ITEMWID,ITEMHGH,ORIGIN,SHPFROM,
          ITRAIFF,WEIGHT,RACK,DUTY,FOBCUR,FOBCOST,LANCOST,AVECOST,COST,PRICE,
          MINQTY,OHQTY,OOQTY,BOQTY,POQTY,ETARR1,ETQTY1,ETADATE,ETARR2,ETQTY2,
          COMMENT1,COMMENT2,COMMENT3,RECQTY,RECDATE,PROJSHIP,GPROFIT,NCUSTOMER,
          TOQTY,TSQTY,TAMT,TCOST,TDRQTY,TNRQTY,TRAMT,MDATE)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,
                 ?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,
                 ?37,?38,?39,?40,?41,?42,?43,?44,?45,?46,?47,?48,?49,?50,?51,?52,?53,
                 ?54,?55,?56,?57,?58,?59,?60,?61,?62,?63,?64)",
        params![x.item,x.supp,x.sitem,x.status,x.descrip,x.prodline,x.barcode,x.barcode2,
                x.catapage,x.catagory,x.casepack,x.dispqty,x.carton,x.inner,x.pieces,
                x.gctnwt,x.gctnlen,x.gctnwid,x.gctnhgh,x.innwt,x.innlen,x.innwid,x.innhgh,
                x.itemwt,x.itemlen,x.itemwid,x.itemhgh,x.origin,x.shpfrom,x.itraiff,
                x.weight,x.rack,x.duty,x.fobcur,x.fobcost,x.lancost,x.avecost,x.cost,x.price,
                x.minqty,x.ohqty,x.ooqty,x.boqty,x.poqty,x.etarr1,x.etqty1,x.etadate,
                x.etarr2,x.etqty2,x.comment1,x.comment2,x.comment3,x.recqty,x.recdate,
                x.projship,x.gprofit,x.ncustomer,x.toqty,x.tsqty,x.tamt,x.tcost,x.tdrqty,
                x.tnrqty,x.tramt,x.mdate],
    )?;
    Ok(())
}

pub fn delete_item(conn: &Connection, code: &str) -> Result<()> {
    conn.execute("DELETE FROM item WHERE ITEM=?1", params![code])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Reference orders (editable tables: ordhdr / orditm)

fn map_header(r: &Row<'_>) -> rusqlite::Result<RefOrderHeader> {
    Ok(RefOrderHeader {
        refno: gv(r, "REFNO")?, refdate: gv(r, "REFDATE")?, salesman: gv(r, "SALESMAN")?,
        prodline: gv(r, "PRODLINE")?, cust: gv(r, "CUST")?, cname: gv(r, "CNAME")?,
        cordno: gv(r, "CORDNO")?, cfob: gv(r, "CFOB")?, cship: gv(r, "CSHIP")?,
        cterm: gv(r, "CTERM")?, cdate: gv(r, "CDATE")?, shpdate: gv(r, "SHPDATE")?,
        lstdte: gv(r, "LSTDATE")?, issue: gv(r, "ISSUE")?, automur: gv(r, "AUTOMUR")?,
        bulkdisc: gv(r, "BULKDISC")?, excharge: gv(r, "EXCHARGE")?, noboxes: gv(r, "NOBOXES")?,
        boxcount: gv(r, "BOXCOUNT")?, comment1: gv(r, "COMMENT1")?, comment2: gv(r, "COMMENT2")?,
        comment3: gv(r, "COMMENT3")?, mdate: gv(r, "MDATE")?,
    })
}

fn map_line(r: &Row<'_>) -> rusqlite::Result<RefOrderLine> {
    Ok(RefOrderLine {
        refno: gv(r, "REFNO")?, item: gv(r, "ITEM")?, descrip: gv(r, "DESCRIP")?, ordqty: gv(r, "ORDQTY")?,
        shpqty: gv(r, "SHPQTY")?, boqty: gv(r, "BOQTY")?, isqty: gv(r, "ISQTY")?,
        price: gv(r, "PRICE")?, dtype1: gv(r, "DTYPE1")?, disc1: gv(r, "DISC1")?,
        dtype2: gv(r, "DTYPE2")?, disc2: gv(r, "DISC2")?, tmpquot: gv(r, "TMPQUOT")?,
        tmpship: gv(r, "TMPSHIP")?, mdate: gv(r, "MDATE")?,
    })
}

pub fn get_order(conn: &Connection, refno: &str) -> Result<Option<RefOrderHeader>> {
    conn.query_row("SELECT * FROM ordhdr WHERE REFNO=?1", params![refno], map_header)
        .optional()
        .map_err(Into::into)
}

pub fn get_order_lines(conn: &Connection, refno: &str) -> Result<Vec<RefOrderLine>> {
    let mut stmt = conn.prepare(
        "SELECT o.*, i.DESCRIP AS DESCRIP FROM orditm o \
         LEFT JOIN item i ON o.ITEM=i.ITEM WHERE o.REFNO=?1 ORDER BY o.rowid",
    )?;
    let rows = stmt.query_map(params![refno], map_line)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Order detail is read from ordhdr2/orditm2 — the fuller order set used by
/// the list and back-order screens (the editable ordhdr/orditm copy omits
/// older orders).
pub fn get_order_any(conn: &Connection, refno: &str) -> Result<Option<RefOrderHeader>> {
    conn.query_row("SELECT * FROM ordhdr2 WHERE REFNO=?1", params![refno], map_header)
        .optional()
        .map_err(Into::into)
}

/// Matching line query for get_order_any().
pub fn get_order_lines_any(conn: &Connection, refno: &str) -> Result<Vec<RefOrderLine>> {
    let mut stmt = conn.prepare(
        "SELECT o.*, i.DESCRIP AS DESCRIP FROM orditm2 o \
         LEFT JOIN item i ON o.ITEM=i.ITEM WHERE o.REFNO=?1 ORDER BY o.rowid",
    )?;
    let rows = stmt.query_map(params![refno], map_line)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// fmRefOrderList.cpp: list headers from ordhdr2.
pub fn list_orders(conn: &Connection, f: &ListFilter) -> Result<Vec<OrderListRow>> {
    let mut sql = String::from(
        "SELECT REFNO,REFDATE,CUST,CNAME,CORDNO,SHPDATE FROM ordhdr2 WHERE 1=1",
    );
    let mut args: Vec<String> = Vec::new();
    if !f.code.is_empty() {
        sql.push_str(" AND REFNO LIKE ?");
        args.push(format!("{}%", f.code));
    }
    if !f.customer.is_empty() {
        sql.push_str(" AND CUST LIKE ?");
        args.push(format!("{}%", f.customer));
    }
    if !f.cordno.is_empty() {
        sql.push_str(" AND CORDNO LIKE ?");
        args.push(format!("{}%", f.cordno));
    }
    if !f.name.is_empty() {
        sql.push_str(" AND UPPER(CNAME) LIKE ?");
        args.push(format!("%{}%", f.name.to_uppercase()));
    }
    if !f.from.is_empty() {
        sql.push_str(" AND REFDATE >= ?");
        args.push(f.from.clone());
    }
    if !f.to.is_empty() {
        sql.push_str(" AND REFDATE <= ?");
        args.push(f.to.clone());
    }
    sql.push_str(" ORDER BY REFNO LIMIT ?");
    args.push(f.sql_limit().to_string());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| Ok(OrderListRow {
            refno: gv(r, "REFNO")?, refdate: gv(r, "REFDATE")?, cust: gv(r, "CUST")?,
            cname: gv(r, "CNAME")?, cordno: gv(r, "CORDNO")?, shpdate: gv(r, "SHPDATE")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// fmRefOrderList.cpp: item lines from orditm2 joined to ordhdr2 and item.
pub fn list_order_items(conn: &Connection, f: &ListFilter) -> Result<Vec<OrderItemListRow>> {
    let mut sql = String::from(
        "SELECT o2.REFNO, h2.REFDATE, h2.CUST, h2.CNAME, o2.ITEM, i.DESCRIP, \
         o2.ORDQTY, o2.SHPQTY, o2.BOQTY, o2.PRICE \
         FROM orditm2 o2 \
         JOIN ordhdr2 h2 ON o2.REFNO=h2.REFNO \
         JOIN item i ON o2.ITEM=i.ITEM WHERE 1=1",
    );
    let mut args: Vec<String> = Vec::new();
    if !f.code.is_empty() {
        sql.push_str(" AND o2.REFNO LIKE ?");
        args.push(format!("{}%", f.code));
    }
    if !f.customer.is_empty() {
        sql.push_str(" AND h2.CUST LIKE ?");
        args.push(format!("{}%", f.customer));
    }
    if !f.item.is_empty() {
        sql.push_str(" AND o2.ITEM LIKE ?");
        args.push(format!("{}%", f.item));
    }
    if !f.name.is_empty() {
        sql.push_str(" AND UPPER(h2.CNAME) LIKE ?");
        args.push(format!("%{}%", f.name.to_uppercase()));
    }
    if !f.descrip.is_empty() {
        sql.push_str(" AND UPPER(i.DESCRIP) LIKE ?");
        args.push(format!("%{}%", f.descrip.to_uppercase()));
    }
    sql.push_str(" ORDER BY o2.ITEM LIMIT ?");
    args.push(f.sql_limit().to_string());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| Ok(OrderItemListRow {
            refno: gv(r, "REFNO")?, refdate: gv(r, "REFDATE")?, cust: gv(r, "CUST")?,
            cname: gv(r, "CNAME")?, item: gv(r, "ITEM")?, descrip: gv(r, "DESCRIP")?,
            ordqty: gv(r, "ORDQTY")?, shpqty: gv(r, "SHPQTY")?, boqty: gv(r, "BOQTY")?,
            price: gv(r, "PRICE")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// fmRefBackOrder.cpp actFindExecute(): orditm2 with BOQTY>0.
pub fn list_back_orders(conn: &Connection, f: &ListFilter) -> Result<Vec<BackOrderRow>> {
    let mut sql = String::from(
        "SELECT o2.REFNO, h2.REFDATE, i.STATUS, o2.ITEM, i.DESCRIP, o2.ORDQTY, \
         o2.BOQTY, i.OHQTY, i.ETARR1, h2.CORDNO, h2.SHPDATE \
         FROM orditm2 o2 \
         JOIN ordhdr2 h2 ON o2.REFNO=h2.REFNO \
         JOIN item i ON o2.ITEM=i.ITEM \
         WHERE o2.BOQTY>0",
    );
    let mut args: Vec<String> = Vec::new();
    if !f.customer.is_empty() {
        sql.push_str(" AND h2.CUST LIKE ?");
        args.push(format!("{}%", f.customer));
    }
    if !f.item.is_empty() {
        sql.push_str(" AND o2.ITEM LIKE ?");
        args.push(format!("{}%", f.item));
    }
    if !f.name.is_empty() {
        sql.push_str(" AND UPPER(h2.CNAME) LIKE ?");
        args.push(format!("%{}%", f.name.to_uppercase()));
    }
    if !f.descrip.is_empty() {
        sql.push_str(" AND UPPER(i.DESCRIP) LIKE ?");
        args.push(format!("%{}%", f.descrip.to_uppercase()));
    }
    sql.push_str(" ORDER BY o2.ITEM LIMIT ?");
    args.push(f.sql_limit().to_string());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| Ok(BackOrderRow {
            refno: gv(r, "REFNO")?, refdate: gv(r, "REFDATE")?, status: gv(r, "STATUS")?,
            item: gv(r, "ITEM")?, descrip: gv(r, "DESCRIP")?, ordqty: gv(r, "ORDQTY")?,
            boqty: gv(r, "BOQTY")?, stock: gv(r, "OHQTY")?, eta: gv(r, "ETARR1")?,
            cordno: gv(r, "CORDNO")?, shpdate: gv(r, "SHPDATE")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// Transactional save of a reference order header plus its line items.
/// Mirrors fmRefOrder.cpp actSaveExecute(): header first, then all lines.
pub fn save_order(conn: &mut Connection, header: &RefOrderHeader, lines: &[RefOrderLine]) -> Result<()> {
    let tx = conn.transaction()?;
    let exists: Option<String> = tx.query_row(
        "SELECT REFNO FROM ordhdr WHERE REFNO=?1", params![header.refno], |r| r.get(0),
    ).optional()?;
    if exists.is_some() {
        tx.execute(
            "UPDATE ordhdr SET REFDATE=?2,SALESMAN=?3,PRODLINE=?4,CUST=?5,CNAME=?6,\
             CORDNO=?7,CFOB=?8,CSHIP=?9,CTERM=?10,CDATE=?11,SHPDATE=?12,LSTDATE=?13,\
             ISSUE=?14,AUTOMUR=?15,BULKDISC=?16,EXCHARGE=?17,NOBOXES=?18,BOXCOUNT=?19,\
             COMMENT1=?20,COMMENT2=?21,COMMENT3=?22,MDATE=?23 WHERE REFNO=?1",
            params![header.refno,header.refdate,header.salesman,header.prodline,header.cust,
                    header.cname,header.cordno,header.cfob,header.cship,header.cterm,
                    header.cdate,header.shpdate,header.lstdte,header.issue,header.automur,
                    header.bulkdisc,header.excharge,header.noboxes,header.boxcount,
                    header.comment1,header.comment2,header.comment3,header.mdate],
        )?;
        tx.execute("DELETE FROM orditm WHERE REFNO=?1", params![header.refno])?;
    } else {
        tx.execute(
            "INSERT INTO ordhdr (REFNO,REFDATE,SALESMAN,PRODLINE,CUST,CNAME,CORDNO,CFOB,CSHIP,\
             CTERM,CDATE,SHPDATE,LSTDATE,ISSUE,AUTOMUR,BULKDISC,EXCHARGE,NOBOXES,BOXCOUNT,\
             COMMENT1,COMMENT2,COMMENT3,MDATE) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,\
             ?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)",
            params![header.refno,header.refdate,header.salesman,header.prodline,header.cust,
                    header.cname,header.cordno,header.cfob,header.cship,header.cterm,
                    header.cdate,header.shpdate,header.lstdte,header.issue,header.automur,
                    header.bulkdisc,header.excharge,header.noboxes,header.boxcount,
                    header.comment1,header.comment2,header.comment3,header.mdate],
        )?;
    }
    for l in lines {
        tx.execute(
            "INSERT INTO orditm (REFNO,ITEM,ORDQTY,SHPQTY,BOQTY,ISQTY,PRICE,DTYPE1,DISC1,\
             DTYPE2,DISC2,TMPQUOT,TMPSHIP,MDATE) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,\
             ?11,?12,?13,?14)",
            params![header.refno,l.item,l.ordqty,l.shpqty,l.boqty,l.isqty,l.price,l.dtype1,
                    l.disc1,l.dtype2,l.disc2,l.tmpquot,l.tmpship,l.mdate],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn delete_order(conn: &Connection, refno: &str) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM orditm WHERE REFNO=?1", params![refno])?;
    tx.execute("DELETE FROM ordhdr WHERE REFNO=?1", params![refno])?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// A/R

pub fn ar_invoices(conn: &Connection, cust: &str, balanced: Option<&str>) -> Result<Vec<ArInvoice>> {
    let mut sql = String::from("SELECT * FROM arinv WHERE cust=?1");
    let mut args: Vec<String> = vec![cust.to_string()];
    if let Some(b) = balanced {
        sql.push_str(" AND balanced=?2");
        args.push(b.to_string());
    }
    sql.push_str(" ORDER BY invdate");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| Ok(ArInvoice {
            cust: gv(r, "cust")?, inv1: gv(r, "inv1")?, inv2: gv(r, "inv2")?,
            inv3: gv(r, "inv3")?, inv4: gv(r, "inv4")?, invdate: gv(r, "invdate")?,
            shpdate: gv(r, "shpdate")?, duedate: gv(r, "duedate")?, sub: gv(r, "sub")?,
            disc1: gv(r, "disc1")?, disc2: gv(r, "disc2")?, freight: gv(r, "freight")?,
            handle: gv(r, "handle")?, gstax: gv(r, "gstax")?, pstax: gv(r, "pstax")?,
            invamt: gv(r, "invamt")?, remark: gv(r, "remark")?, balanced: gv(r, "balanced")?,
            paydate: gv(r, "paydate")?, posted: gv(r, "posted")?, mdate: gv(r, "mdate")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn ar_payments(conn: &Connection, cust: &str, balanced: Option<&str>) -> Result<Vec<ArPayment>> {
    let mut sql = String::from("SELECT * FROM arpay WHERE cust=?1");
    let mut args: Vec<String> = vec![cust.to_string()];
    if let Some(b) = balanced {
        sql.push_str(" AND balanced=?2");
        args.push(b.to_string());
    }
    sql.push_str(" ORDER BY paydate");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|s| s.as_str())),
        |r| Ok(ArPayment {
            cust: gv(r, "cust")?, paydate: gv(r, "paydate")?, payamt: gv(r, "payamt")?,
            balanced: gv(r, "balanced")?, invnos: gv(r, "invnos")?, remark: gv(r, "remark")?,
            posted: gv(r, "posted")?, mdate: gv(r, "mdate")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// Net A/R per customer (all invoices minus all payments), used by the
/// A/R aging customer list.
pub fn ar_customer_balances(conn: &Connection) -> Result<Vec<ArCustomerBalance>> {
    let mut stmt = conn.prepare(
        "SELECT c.CUST AS cust, c.NAME AS name, \
         (SELECT coalesce(sum(invamt),0) FROM arinv WHERE cust=c.CUST) - \
         (SELECT coalesce(sum(payamt),0) FROM arpay WHERE cust=c.CUST) AS balance \
         FROM cust c ORDER BY c.CUST",
    )?;
    let rows = stmt.query_map([], |r| Ok(ArCustomerBalance {
        cust: gv(r, "cust")?, name: gv(r, "name")?, balance: round2(gv::<f64>(r, "balance")?),
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn ar_cheques(conn: &Connection, cust: &str) -> Result<Vec<ArCheque>> {
    let mut stmt = conn.prepare("SELECT * FROM archq WHERE cust=?1 ORDER BY chqdate")?;
    let rows = stmt.query_map(params![cust], |r| Ok(ArCheque {
        cust: gv(r, "cust")?, chqdate: gv(r, "chqdate")?, chqno: gv(r, "chqno")?,
        chqamt: gv(r, "chqamt")?,
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

pub fn customer_sale_dates(conn: &Connection) -> Result<Vec<CustomerSale>> {
    let mut stmt = conn.prepare(
        "SELECT CUST,PRODLINE,NDATE,YTDORD,YTDSHP FROM custsale ORDER BY NDATE",
    )?;
    let rows = stmt.query_map([], |r| Ok(CustomerSale {
        cust: gv(r, "CUST")?, prodline: gv(r, "PRODLINE")?, ndate: gv(r, "NDATE")?,
        ytdord: gv(r, "YTDORD")?, ytdshp: gv(r, "YTDSHP")?,
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AnalysisRow {
    pub key: String,
    pub name: String,
    pub prodline: String,
    pub ytd_ord: f64,
    pub ytd_shp: f64,
    pub last_year: f64,
    pub this_year: f64,
    pub latest: f64,
    /// Snapshot dates used for the three legacy comparison columns.
    pub last_label: String,
    pub this_label: String,
    pub eoy_label: String,
    pub db_year: i32,
}

/// fmRefOrderAnalysis.cpp: customer analysis. Uses the same SQL aggregates as
/// the legacy form, including the two discount factors.
pub fn analysis_customers(conn: &Connection) -> Result<Vec<AnalysisRow>> {
    // Legacy date columns are derived from custsale.NDATE relative to the
    // database date (fmRefOrderAnalysis.cpp setSqlConnect).
    let date_raw: Option<String> = conn.query_row(
        "SELECT value FROM zregistry WHERE key='system.db.' AND name='date'",
        [], |r| r.get(0),
    ).optional()?;
    // YTD counts only orders dated in the database's current year.
    let db_year = date_raw.as_ref()
        .and_then(|v| v.parse::<i64>().ok())
        .and_then(|n| chrono::NaiveDate::from_ymd_opt(1899, 12, 30)
            .and_then(|e| e.checked_add_signed(chrono::Duration::days(n))))
        .map(|d| d.year())
        .unwrap_or_else(|| chrono::Utc::now().year());
    let current_year = db_year.to_string();
    let mut stmt = conn.prepare(
        "SELECT c.CUST AS cust, c.NAME AS name, h.PRODLINE AS prodline, \
         sum(o.ORDQTY*o.PRICE*((100-o.DISC1)/100.0)*((100-o.DISC2)/100.0)) AS tord, \
         sum(o.SHPQTY*o.PRICE*((100-o.DISC1)/100.0)*((100-o.DISC2)/100.0)) AS tshp \
         FROM cust c \
         LEFT JOIN ordhdr2 h ON h.CUST=c.CUST AND substr(h.REFDATE,1,4)=?1 \
         LEFT JOIN orditm2 o ON o.REFNO=h.REFNO \
         GROUP BY c.CUST ORDER BY c.CUST",
    )?;
    let rows = stmt.query_map(params![current_year], |r| Ok(AnalysisRow {
        key: gv(r, "cust")?, name: gv(r, "name")?, prodline: gv(r, "prodline")?,
        ytd_ord: round2(gv(r, "tord")?), ytd_shp: round2(gv(r, "tshp")?),
        db_year,
        ..Default::default()
    }))?;
    let mut rows: Vec<AnalysisRow> = rows.collect::<rusqlite::Result<Vec<_>>>()?;

    if let Some(raw) = date_raw {
        let oadate = raw.parse::<i64>().ok();
        let db_date = oadate.and_then(|n| {
            chrono::NaiveDate::from_ymd_opt(1899, 12, 30)
                .and_then(|e| e.checked_add_signed(chrono::Duration::days(n)))
        });
        if let Some(db_date) = db_date {
            let year = db_date.year() - 1;
            let anniversary = format!("{:04}-{:02}-{:02}", year, db_date.month(), db_date.day());
            let d1: Option<String> = conn.query_row(
                "SELECT max(NDATE) FROM custsale WHERE NDATE < ?1", params![anniversary],
                |r| r.get(0),
            ).optional()?.flatten();
            let d2: Option<String> = conn.query_row(
                "SELECT min(NDATE) FROM custsale WHERE NDATE >= ?1", params![anniversary],
                |r| r.get(0),
            ).optional()?.flatten();
            let d3: Option<String> = conn.query_row(
                "SELECT max(NDATE) FROM custsale WHERE strftime('%Y',NDATE)=?1",
                params![year.to_string()], |r| r.get(0),
            ).optional()?.flatten();
            for row in rows.iter_mut() {
                row.db_year = db_year;
                row.last_label = d1.clone().unwrap_or_default();
                row.this_label = d2.clone().unwrap_or_default();
                row.eoy_label = d3.clone().unwrap_or_default();
                for (date, target) in [(&d1, 0), (&d2, 1), (&d3, 2)] {
                    if let Some(date) = date {
                        let v: Option<f64> = conn.query_row(
                            "SELECT YTDORD FROM custsale WHERE CUST=?1 AND NDATE=?2 LIMIT 1",
                            params![row.key, date], |r| r.get(0),
                        ).optional()?.flatten();
                        let v = v.unwrap_or(0.0);
                        match target {
                            0 => row.last_year = v,
                            1 => row.this_year = v,
                            _ => row.latest = v,
                        }
                    }
                }
            }
        }
    }

    // fmRefOrderAnalysis.cpp appends an ** ALL ** totals row.
    let all = AnalysisRow {
        key: "** ALL **".into(),
        name: String::new(),
        prodline: String::new(),
        ytd_ord: round2(rows.iter().map(|r| r.ytd_ord).sum()),
        ytd_shp: round2(rows.iter().map(|r| r.ytd_shp).sum()),
        last_year: round2(rows.iter().map(|r| r.last_year).sum()),
        this_year: round2(rows.iter().map(|r| r.this_year).sum()),
        latest: round2(rows.iter().map(|r| r.latest).sum()),
        last_label: rows.first().map(|r| r.last_label.clone()).unwrap_or_default(),
        this_label: rows.first().map(|r| r.this_label.clone()).unwrap_or_default(),
        eoy_label: rows.first().map(|r| r.eoy_label.clone()).unwrap_or_default(),
        db_year,
    };
    rows.push(all);
    Ok(rows)
}

/// fmRefOrderAnalysis.cpp item tab.
/// Per-item figures for one customer, split by order date relative to the
/// database's "as of" date. Last-year data is expected to be present in
/// ordhdr/orditm once the head-office file carries it.
pub fn analysis_customer_items(conn: &Connection, customer: &str) -> Result<Vec<ItemAnalysisRow>> {
    let as_of = conn.query_row(
        "SELECT value FROM zregistry WHERE key='system.db.' AND name='date'",
        [], |r| r.get::<_, String>(0),
    ).optional()?
        .and_then(|v| v.parse::<i64>().ok())
        .and_then(|n| chrono::NaiveDate::from_ymd_opt(1899, 12, 30)
            .and_then(|e| e.checked_add_signed(chrono::Duration::days(n))))
        .unwrap_or_else(|| chrono::Utc::now().date_naive());

    let year = as_of.year();
    let last = year - 1;
    let last_start = format!("{:04}-01-01", last);
    let last_end = format!("{:04}-12-31", last);
    let anniversary = format!("{:04}-{:02}-{:02}", last, as_of.month(), as_of.day());
    let cur_start = format!("{:04}-01-01", year);
    let as_of_str = as_of.format("%Y-%m-%d").to_string();

    let mut stmt = conn.prepare(
        "SELECT i.CATAPAGE AS catpage, o.ITEM AS item, i.DESCRIP AS descrip, \
         sum(CASE WHEN h.REFDATE>=?1 AND h.REFDATE<=?2 THEN o.ORDQTY ELSE 0 END) AS lmo, \
         sum(CASE WHEN h.REFDATE>=?1 AND h.REFDATE<=?2 THEN o.SHPQTY ELSE 0 END) AS lms, \
         sum(CASE WHEN h.REFDATE>=?3 AND h.REFDATE<=?4 THEN o.ORDQTY ELSE 0 END) AS leo, \
         sum(CASE WHEN h.REFDATE>=?3 AND h.REFDATE<=?4 THEN o.SHPQTY ELSE 0 END) AS les, \
         sum(CASE WHEN h.REFDATE>=?5 AND h.REFDATE<=?6 THEN o.ORDQTY ELSE 0 END) AS cmo, \
         sum(CASE WHEN h.REFDATE>=?5 AND h.REFDATE<=?6 THEN o.SHPQTY ELSE 0 END) AS cms \
         FROM orditm2 o JOIN ordhdr2 h ON o.REFNO=h.REFNO \
         JOIN item i ON o.ITEM=i.ITEM \
         WHERE h.CUST LIKE ?7 \
         GROUP BY o.ITEM ORDER BY i.CATAPAGE, o.ITEM",
    )?;
    let rows = stmt.query_map(
        params![last_start, anniversary, last_start, last_end, cur_start, as_of_str, format!("{}%", customer)],
        |r| Ok(ItemAnalysisRow {
            catpage: gv(r, "catpage")?, key: gv(r, "item")?, name: gv(r, "descrip")?,
            last_mtd_ord: gv(r, "lmo")?, last_mtd_shp: gv(r, "lms")?,
            last_eoy_ord: gv(r, "leo")?, last_eoy_shp: gv(r, "les")?,
            cur_mtd_ord: gv(r, "cmo")?, cur_mtd_shp: gv(r, "cms")?,
        }),
    )?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}

/// Port of TdbNumber helper used by settings/document numbering.
pub fn next_ref_number(conn: &Connection, prefix: &str) -> Result<String> {
    let n = conn.query_row(
        "SELECT number FROM znumber WHERE ctrlid='RefOrder'",
        [],
        |r| r.get::<_, i64>(0),
    ).optional()?;
    let value = match n {
        Some(v) => v + 1,
        None => 1,
    };
    Ok(format!("{}{:06}", prefix, value))
}

/// Convenience for tests and CLI: sum analysis values using the pure helper.
pub fn analysis_total(lines: &[RefOrderLine]) -> f64 {
    round2(lines.iter().map(|l| discounted_amount(l.ordqty, l.price, l.disc1, l.disc2)).sum())
}

pub fn ensure_writable(db: &crate::db::Database) -> Result<()> {
    if db.read_only {
        Err(PelError::Validation("database is read-only".into()))
    } else {
        Ok(())
    }
}
