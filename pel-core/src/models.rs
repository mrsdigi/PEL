use serde::{Deserialize, Serialize};

/// Keys stored in the legacy `zregistry` table. Note the trailing dot in the key.
pub const REG_SYS_DB: &str = "system.db.";
pub const REG_DB_DATE: &str = "date";
pub const REG_DB_GSTRATE: &str = "gstRate";
pub const REG_DB_REFPREFIX: &str = "refPrefix";
pub const REG_DB_VERSION: &str = "version";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RegistryMeta {
    pub db_date_raw: String,
    pub db_date: Option<String>,
    pub gst_rate: f64,
    pub ref_prefix: String,
    pub version: String,
    pub data_type: String,
    /// False when ordhdr2 has no orders from the year before the DB date.
    pub has_last_year_orders: bool,
    pub old_database: bool,
}

impl Default for RegistryMeta {
    fn default() -> Self {
        Self {
            db_date_raw: String::new(),
            db_date: None,
            gst_rate: 0.05,
            ref_prefix: String::new(),
            version: String::new(),
            data_type: String::new(),
            has_last_year_orders: true,
            old_database: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Customer {
    pub cust: String,
    pub name: String,
    pub ship_addr1: String,
    pub ship_addr2: String,
    pub ship_addr3: String,
    pub ship_pcode: String,
    pub sold_addr1: String,
    pub sold_addr2: String,
    pub sold_addr3: String,
    pub sold_pcode: String,
    pub phone1: String,
    pub phone2: String,
    pub fax: String,
    pub contact1: String,
    pub contact2: String,
    pub email: String,
    pub district: String,
    pub salesman1: String,
    pub subsman1: String,
    pub prodline1: String,
    pub salesman2: String,
    pub subsman2: String,
    pub prodline2: String,
    pub salesman3: String,
    pub subsman3: String,
    pub prodline3: String,
    pub pst_no: String,
    pub ship_via: String,
    pub ship_zone: String,
    pub ups_zone: String,
    pub flat_rate: String,
    pub comment1: String,
    pub comment2: String,
    pub send_cata: String,
    pub prt_label: String,
    pub mdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Item {
    pub item: String,
    pub supp: String,
    pub sitem: String,
    pub status: String,
    pub descrip: String,
    pub prodline: String,
    pub barcode: String,
    pub barcode2: String,
    pub catapage: String,
    pub catagory: String,
    pub casepack: i64,
    pub dispqty: i64,
    pub carton: String,
    pub inner: i64,
    pub pieces: String,
    pub gctnwt: f64,
    pub gctnlen: f64,
    pub gctnwid: f64,
    pub gctnhgh: f64,
    pub innwt: f64,
    pub innlen: f64,
    pub innwid: f64,
    pub innhgh: f64,
    pub itemwt: f64,
    pub itemlen: f64,
    pub itemwid: f64,
    pub itemhgh: f64,
    pub origin: String,
    pub shpfrom: String,
    pub itraiff: String,
    pub weight: f64,
    pub rack: String,
    pub duty: f64,
    pub fobcur: String,
    pub fobcost: f64,
    pub lancost: f64,
    pub avecost: f64,
    pub cost: f64,
    pub price: f64,
    pub minqty: i64,
    pub ohqty: i64,
    pub ooqty: i64,
    pub boqty: i64,
    pub poqty: i64,
    pub etarr1: String,
    pub etqty1: i64,
    pub etadate: String,
    pub etarr2: String,
    pub etqty2: i64,
    pub comment1: String,
    pub comment2: String,
    pub comment3: String,
    pub recqty: i64,
    pub recdate: String,
    pub projship: i64,
    pub gprofit: f64,
    pub ncustomer: i64,
    pub toqty: i64,
    pub tsqty: i64,
    pub tamt: f64,
    pub tcost: f64,
    pub tdrqty: i64,
    pub tnrqty: i64,
    pub tramt: f64,
    pub mdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RefOrderHeader {
    pub refno: String,
    pub refdate: String,
    pub salesman: String,
    pub prodline: String,
    pub cust: String,
    pub cname: String,
    pub cordno: String,
    pub cfob: String,
    pub cship: String,
    pub cterm: String,
    pub cdate: String,
    pub shpdate: String,
    pub lstdte: String,
    pub issue: String,
    pub automur: f64,
    pub bulkdisc: String,
    pub excharge: f64,
    pub noboxes: i64,
    pub boxcount: i64,
    pub comment1: String,
    pub comment2: String,
    pub comment3: String,
    pub mdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RefOrderLine {
    pub refno: String,
    pub item: String,
    /// Joined from the item master for display; not stored in orditm.
    pub descrip: String,
    pub ordqty: i64,
    pub shpqty: i64,
    pub boqty: i64,
    pub isqty: i64,
    pub price: f64,
    pub dtype1: String,
    pub disc1: i64,
    pub dtype2: String,
    pub disc2: i64,
    pub tmpquot: i64,
    pub tmpship: i64,
    pub mdate: String,
}

/// Per-item analysis for one customer, split by order date.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ItemAnalysisRow {
    pub catpage: String,
    pub key: String,
    pub name: String,
    pub last_mtd_ord: i64,
    pub last_mtd_shp: i64,
    pub last_eoy_ord: i64,
    pub last_eoy_shp: i64,
    pub cur_mtd_ord: i64,
    pub cur_mtd_shp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomerSale {
    pub cust: String,
    pub prodline: String,
    pub ndate: String,
    pub ytdord: f64,
    pub ytdshp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArInvoice {
    pub cust: String,
    pub inv1: String,
    pub inv2: String,
    pub inv3: String,
    pub inv4: String,
    pub invdate: String,
    pub shpdate: String,
    pub duedate: String,
    pub sub: f64,
    pub disc1: f64,
    pub disc2: f64,
    pub freight: f64,
    pub handle: f64,
    pub gstax: f64,
    pub pstax: f64,
    pub invamt: f64,
    pub remark: String,
    pub balanced: String,
    pub paydate: String,
    pub posted: String,
    pub mdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArPayment {
    pub cust: String,
    pub paydate: String,
    pub payamt: f64,
    pub balanced: String,
    pub invnos: String,
    pub remark: String,
    pub posted: String,
    pub mdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArCustomerBalance {
    pub cust: String,
    pub name: String,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ArCheque {
    pub cust: String,
    pub chqdate: String,
    pub chqno: String,
    pub chqamt: f64,
}

/// Reference order list row, sourced from ordhdr2/orditm2.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderListRow {
    pub refno: String,
    pub refdate: String,
    pub cust: String,
    pub cname: String,
    pub cordno: String,
    pub shpdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderItemListRow {
    pub refno: String,
    pub refdate: String,
    pub cust: String,
    pub cname: String,
    pub item: String,
    pub descrip: String,
    pub ordqty: i64,
    pub shpqty: i64,
    pub boqty: i64,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BackOrderRow {
    pub refno: String,
    pub refdate: String,
    pub status: String,
    pub item: String,
    pub descrip: String,
    pub ordqty: i64,
    pub boqty: i64,
    pub stock: i64,
    pub eta: String,
    pub cordno: String,
    pub shpdate: String,
}

/// JSON document format used by PEL's sales-order editor.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SalesOrderDoc {
    pub hdr: SalesOrderHeader,
    pub itm: Vec<SalesOrderItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SalesOrderHeader {
    #[serde(rename = "SONO", default)]
    pub sono: String,
    #[serde(rename = "SODATE", default)]
    pub sodate: String,
    #[serde(rename = "CUST", default)]
    pub cust: String,
    #[serde(rename = "CNAME", default)]
    pub cname: String,
    #[serde(rename = "CORDNO", default)]
    pub cordno: String,
    #[serde(rename = "CFOB", default)]
    pub cfob: String,
    #[serde(rename = "CSHIP", default)]
    pub cship: String,
    #[serde(rename = "REMARK", default)]
    pub remark: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SalesOrderItem {
    #[serde(rename = "ITEM", default)]
    pub item: String,
    #[serde(rename = "DESCRIP", default)]
    pub descrip: String,
    #[serde(rename = "REMARK", default)]
    pub remark: String,
    #[serde(rename = "ORDQTY", default)]
    pub ordqty: i64,
    #[serde(rename = "PRICE", default)]
    pub price: f64,
    #[serde(rename = "VOLDISC", default)]
    pub voldisc: f64,
    #[serde(rename = "SUB", default)]
    pub sub: f64,
}
