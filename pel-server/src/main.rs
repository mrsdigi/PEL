use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use pel_core::db::Database;
use pel_core::logic::{aging_report, ar_history};
use pel_core::models::{RefOrderHeader, RefOrderLine, SalesOrderDoc};
use pel_core::repo::{self, ListFilter};
use pel_core::sales_order_db::SalesOrderStore;
use pel_core::settings::{default_config_path, RecentDatabases};
use pel_core::Result;
use serde_json::{json, Value};

mod updater;
use updater::UpdateInfo;

/// The web UI is compiled into the binary so a release is a single file.
static WEB_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../pel-web/dist");

struct AppState {
    db: Mutex<Option<Database>>,
    settings: Mutex<RecentDatabases>,
    sales: Mutex<SalesOrderStore>,
    update: Mutex<Option<UpdateInfo>>,
    config_path: PathBuf,
}

#[derive(Debug)]
struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<pel_core::PelError> for ApiError {
    fn from(e: pel_core::PelError) -> Self {
        let status = match e {
            pel_core::PelError::NotOpen => StatusCode::CONFLICT,
            pel_core::PelError::NotFound(_) => StatusCode::NOT_FOUND,
            pel_core::PelError::Validation(_) | pel_core::PelError::InvalidDatabase(_) => {
                StatusCode::BAD_REQUEST
            }
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(status, e.to_string())
    }
}

type ApiResult<T> = std::result::Result<T, ApiError>;

fn state_db<T>(state: &AppState, f: impl FnOnce(&Database) -> Result<T>) -> ApiResult<T> {
    let guard = state.db.lock().unwrap();
    let db = guard.as_ref().ok_or_else(|| ApiError(StatusCode::CONFLICT, "no database open".into()))?;
    Ok(f(db)?)
}

fn state_db_mut<T>(state: &AppState, f: impl FnOnce(&mut Database) -> Result<T>) -> ApiResult<T> {
    let mut guard = state.db.lock().unwrap();
    let db = guard.as_mut().ok_or_else(|| ApiError(StatusCode::CONFLICT, "no database open".into()))?;
    Ok(f(db)?)
}

fn filter_from(q: &HashMap<String, String>) -> ListFilter {
    ListFilter {
        code: q.get("code").cloned().unwrap_or_default(),
        name: q.get("name").cloned().unwrap_or_default(),
        phone: q.get("phone").cloned().unwrap_or_default(),
        from: q.get("from").cloned().unwrap_or_default(),
        to: q.get("to").cloned().unwrap_or_default(),
        customer: q.get("customer").cloned().unwrap_or_default(),
        item: q.get("item").cloned().unwrap_or_default(),
        descrip: q.get("descrip").cloned().unwrap_or_default(),
        cordno: q.get("cordno").cloned().unwrap_or_default(),
        limit: q.get("limit").and_then(|s| s.parse().ok()).unwrap_or(5000),
    }
}

fn json_body<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))
}

fn as_json<T: serde::Serialize>(v: T) -> Json<Value> {
    Json(serde_json::to_value(v).unwrap_or(Value::Null))
}

fn default_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Local file-browser used by the "Open database" dialog. Browsers do not
/// expose real filesystem paths, so the server lists directories instead.
async fn browse_files(Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let requested = q.get("path").cloned().unwrap_or_default();
    let path = if requested.is_empty() { default_home() } else { PathBuf::from(&requested) };
    if !path.is_dir() {
        return Err(ApiError(StatusCode::BAD_REQUEST, format!("not a directory: {}", path.display())));
    }
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&path)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?
        .flatten()
    {
        let p = entry.path();
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let normalized = p.to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            dirs.push(json!({ "name": name, "path": normalized, "dir": true }));
        } else {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            if ext == "sdb" || ext == "dat" {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                files.push(json!({ "name": name, "path": normalized, "dir": false, "size": size }));
            }
        }
    }
    dirs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    files.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let mut entries = dirs;
    entries.extend(files);
    let mut roots = Vec::new();
    for c in b'A'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", c as char));
        if drive.is_dir() {
            roots.push(json!({ "name": format!("{}:/", c as char), "path": format!("{}:/", c as char) }));
        }
    }
    Ok(Json(json!({
        "path": path.to_string_lossy().replace('\\', "/"),
        "parent": path.parent().map(|p| p.to_string_lossy().replace('\\', "/")),
        "home": default_home().to_string_lossy().replace('\\', "/"),
        "roots": roots,
        "entries": entries,
    })))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_target(false).init();

    let config_path = default_config_path();
    let settings = RecentDatabases::load(&config_path)?;
    let sales = SalesOrderStore::open()?;
    let state = Arc::new(AppState {
        db: Mutex::new(None),
        settings: Mutex::new(settings),
        sales: Mutex::new(sales),
        update: Mutex::new(None),
        config_path,
    });

    // Check for a newer release in the background on startup.
    {
        let state_for_check = state.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            match updater::check().await {
                Ok(Some(info)) => {
                    tracing::info!("update available: {}", info.version);
                    *state_for_check.update.lock().unwrap() = Some(info);
                }
                Ok(None) => tracing::info!("already up to date"),
                Err(e) => tracing::warn!("update check failed: {}", e),
            }
        });
    }

    let api = Router::new()
        .route("/api/health", get(|| async { Json(json!({ "ok": true })) }))
        .route("/api/status", get(status))
        .route("/api/db/open", post(open_db))
        .route("/api/db/close", post(close_db))
        .route("/api/db/recent", get(recent_databases))
        .route("/api/files/browse", get(browse_files))
        .route("/api/update/check", post(update_check))
        .route("/api/update/install", post(update_install))
        .route("/api/meta", get(meta))
        .route("/api/customers", get(list_customers))
        .route("/api/customers/{code}", get(get_customer).put(put_customer).delete(delete_customer))
        .route("/api/items", get(list_items))
        .route("/api/items/{code}", get(get_item).put(put_item).delete(delete_item))
        .route("/api/orders", get(list_orders))
        .route("/api/orders/next-number", get(next_order_number))
        .route("/api/orders/{no}", get(get_order).put(put_order).delete(delete_order))
        .route("/api/order-items", get(list_order_items))
        .route("/api/back-orders", get(list_back_orders))
        .route("/api/analysis/customers", get(analysis_customers))
        .route("/api/analysis/items", get(analysis_items))
        .route("/api/ar/customers", get(ar_customers))
        .route("/api/ar/aging", get(ar_aging))
        .route("/api/ar/history", get(ar_history_handler))
        .route("/api/export", get(export_csv))
        .route("/api/sales-orders", get(sales_list).post(sales_create))
        .route("/api/sales-orders/{id}", get(sales_get).put(sales_put).delete(sales_delete))
        .route("/api/sales-orders/{id}/export", get(sales_export))
        .with_state(state.clone());

    let app = Router::new()
        .route("/", get(spa))
        .route("/assets/{path}", get(asset))
        .merge(api)
        .fallback(spa);

    let port = std::env::var("PEL_PORT").ok().and_then(|s| s.parse::<u16>().ok()).unwrap_or(7878);
    let url = format!("http://127.0.0.1:{}", port);
    println!();
    println!("================================================================");
    println!("  PEL Offline Browser - version {}", env!("CARGO_PKG_VERSION"));
    println!("================================================================");
    println!();
    println!("  Open this address in your web browser:");
    println!();
    println!("      {}", url);
    println!();
    println!("  If the browser does not open by itself, copy the address above");
    println!("  and paste it into Chrome, Edge, Firefox or Safari.");
    println!();
    println!("  First use: click 'Open database...' in the app and select your .sdb file.");
    println!("  Keep this window open while using PEL. Press Ctrl+C to stop.");
    println!("================================================================");
    println!();

    // Open in the system browser for a local desktop-style experience.
    if std::env::var("PEL_NO_BROWSER").unwrap_or_default() == "1" {
        println!("Automatic browser opening is disabled (PEL_NO_BROWSER=1).");
    } else {
        println!("Opening browser...");
        #[cfg(target_os = "windows")]
        let opened = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn().is_ok();
        #[cfg(target_os = "macos")]
        let opened = std::process::Command::new("open").arg(&url).spawn().is_ok();
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let opened = std::process::Command::new("xdg-open").arg(&url).spawn().is_ok();
        if !opened {
            println!("Could not start the browser automatically - open {} yourself.", url);
        }
    }

    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!();
            eprintln!("ERROR: could not start on port {} ({})", port, e);
            eprintln!("Another copy of PEL may already be running, or the port is in use.");
            eprintln!("Set PEL_PORT to another port, for example: PEL_PORT=7879");
            return Err(e.into());
        }
    };
    println!("Server ready - waiting for requests...");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn spa() -> Response {
    let html = WEB_DIR.get_file("index.html")
        .map(|f| f.contents())
        .unwrap_or(b"<h1>PEL web UI is not available.</h1>" as &[u8]);
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

async fn asset(Path(path): Path<String>) -> Response {
    let key = format!("assets/{}", path);
    match WEB_DIR.get_file(&key) {
        Some(file) => {
            let mime = mime_guess::from_path(&key).first_or_octet_stream();
            (StatusCode::OK, [(header::CONTENT_TYPE, mime.as_ref())], file.contents()).into_response()
        }
        None => spa().await,
    }
}

async fn status(State(s): State<Arc<AppState>>) -> Json<Value> {
    let guard = s.db.lock().unwrap();
    let info = guard.as_ref().map(|db| {
        let meta = db.meta().ok();
        json!({
            "path": db.path.to_string_lossy(),
            "read_only": db.read_only,
            "meta": meta,
        })
    });
    let update = s.update.lock().unwrap().clone();
    Json(json!({
        "open": info.is_some(),
        "database": info,
        "version": env!("CARGO_PKG_VERSION"),
        "update": update,
    }))
}

async fn update_check(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let found = updater::check().await.map_err(|e| {
        ApiError(StatusCode::BAD_GATEWAY, e.to_string())
    })?;
    *s.update.lock().unwrap() = found.clone();
    Ok(Json(json!({ "update": found })))
}

async fn update_install(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let info = s.update.lock().unwrap().clone()
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no update available".into()))?;
    updater::download_and_install(&info).await.map_err(|e| {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    })?;
    // Let the HTTP response flush before terminating for the restart.
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        std::process::exit(0);
    });
    Ok(Json(json!({ "ok": true })))
}

async fn open_db(State(s): State<Arc<AppState>>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let path = body.get("path").and_then(|v| v.as_str())
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "path is required".into()))?;
    let read_only = body.get("read_only").and_then(|v| v.as_bool()).unwrap_or(false);
    let db = if read_only { Database::open_read_only(path)? } else { Database::open(path)? };
    let meta = db.meta()?;
    *s.db.lock().unwrap() = Some(db);
    {
        let mut settings = s.settings.lock().unwrap();
        settings.remember_database(path);
        settings.save(&s.config_path)?;
    }
    Ok(Json(json!({ "ok": true, "meta": meta })))
}

async fn recent_databases(State(s): State<Arc<AppState>>) -> Json<Value> {
    let settings = s.settings.lock().unwrap();
    let folder = PathBuf::from(&settings.last_database)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    Json(json!({
        "recent": settings.recent_databases,
        "folder": folder,
    }))
}

async fn close_db(State(s): State<Arc<AppState>>) -> Json<Value> {
    *s.db.lock().unwrap() = None;
    Json(json!({ "ok": true }))
}

async fn meta(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| db.meta()).map(as_json)
}

async fn list_customers(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let f = filter_from(&q);
    state_db(&s, |db| repo::list_customers(&db.conn, &f)).map(as_json)
}

async fn get_customer(State(s): State<Arc<AppState>>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| repo::get_customer(&db.conn, &code))?
        .map(as_json)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("customer {}", code)))
}

async fn put_customer(State(s): State<Arc<AppState>>, Path(code): Path<String>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let mut c: pel_core::models::Customer = json_body(body)?;
    c.cust = code;
    state_db_mut(&s, |db| { repo::ensure_writable(db)?; repo::upsert_customer(&db.conn, &c) })?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_customer(State(s): State<Arc<AppState>>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    state_db_mut(&s, |db| { repo::ensure_writable(db)?; repo::delete_customer(&db.conn, &code) })?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_items(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let f = filter_from(&q);
    state_db(&s, |db| repo::list_items(&db.conn, &f)).map(as_json)
}

async fn get_item(State(s): State<Arc<AppState>>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| repo::get_item(&db.conn, &code))?
        .map(as_json)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("item {}", code)))
}

async fn put_item(State(s): State<Arc<AppState>>, Path(code): Path<String>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let mut x: pel_core::models::Item = json_body(body)?;
    x.item = code;
    state_db_mut(&s, |db| { repo::ensure_writable(db)?; repo::upsert_item(&db.conn, &x) })?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_item(State(s): State<Arc<AppState>>, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    state_db_mut(&s, |db| { repo::ensure_writable(db)?; repo::delete_item(&db.conn, &code) })?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_orders(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let f = filter_from(&q);
    state_db(&s, |db| repo::list_orders(&db.conn, &f)).map(as_json)
}

async fn get_order(State(s): State<Arc<AppState>>, Path(no): Path<String>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| {
        let header = repo::get_order_any(&db.conn, &no)?;
        let lines = repo::get_order_lines_any(&db.conn, &no)?;
        Ok(json!({ "header": header, "lines": lines }))
    }).map(as_json)
}

async fn put_order(State(s): State<Arc<AppState>>, Path(no): Path<String>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let mut header: RefOrderHeader = json_body(body.get("header").cloned().unwrap_or(body.clone()))?;
    header.refno = no;
    let lines: Vec<RefOrderLine> = body.get("lines")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?
        .unwrap_or_default();
    state_db_mut(&s, |db| {
        repo::ensure_writable(db)?;
        for l in &lines { /* validated by serde */ let _ = l; }
        repo::save_order(&mut db.conn, &header, &lines)
    })?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_order(State(s): State<Arc<AppState>>, Path(no): Path<String>) -> ApiResult<Json<Value>> {
    state_db_mut(&s, |db| { repo::ensure_writable(db)?; repo::delete_order(&db.conn, &no) })?;
    Ok(Json(json!({ "ok": true })))
}

async fn next_order_number(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let prefix = state_db(&s, |db| {
        let meta = db.meta()?;
        Ok::<_, pel_core::PelError>(meta.ref_prefix)
    })?;
    let number = state_db(&s, |db| repo::next_ref_number(&db.conn, &prefix))?;
    Ok(Json(json!({ "number": number })))
}

async fn list_order_items(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let f = filter_from(&q);
    state_db(&s, |db| repo::list_order_items(&db.conn, &f)).map(as_json)
}

async fn list_back_orders(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let f = filter_from(&q);
    state_db(&s, |db| repo::list_back_orders(&db.conn, &f)).map(as_json)
}

async fn analysis_customers(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| repo::analysis_customers(&db.conn)).map(as_json)
}

async fn analysis_items(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let customer = q.get("customer").cloned().unwrap_or_default();
    state_db(&s, |db| repo::analysis_customer_items(&db.conn, &customer)).map(as_json)
}

async fn ar_customers(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    state_db(&s, |db| repo::ar_customer_balances(&db.conn)).map(as_json)
}

async fn ar_aging(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let customer = q.get("customer").cloned().unwrap_or_default();
    state_db(&s, |db| {
        let meta = db.meta()?;
        let as_of = meta.db_date.unwrap_or_default();
        let c = repo::get_customer(&db.conn, &customer)?;
        let name = c.as_ref().map(|x| x.name.clone()).unwrap_or_default();
        let invoices = repo::ar_invoices(&db.conn, &customer, None)?;
        let payments = repo::ar_payments(&db.conn, &customer, None)?;
        let cheques = repo::ar_cheques(&db.conn, &customer)?;
        let comments = c.map(|x| vec![x.comment1, x.comment2]).unwrap_or_default();
        Ok(aging_report(&customer, &name, &invoices, &payments, &cheques, &comments, &as_of))
    }).map(as_json)
}

async fn ar_history_handler(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let customer = q.get("customer").cloned().unwrap_or_default();
    let from = q.get("from").cloned().unwrap_or_default();
    state_db(&s, |db| {
        let invoices = repo::ar_invoices(&db.conn, &customer, None)?;
        let payments = repo::ar_payments(&db.conn, &customer, None)?;
        Ok(ar_history(&invoices, &payments, &customer, &from))
    }).map(as_json)
}

fn to_csv(rows: &[Value]) -> String {
    if rows.is_empty() { return String::new(); }
    let mut keys: Vec<String> = Vec::new();
    for row in rows {
        if let Some(obj) = row.as_object() {
            for k in obj.keys() {
                if !keys.contains(k) { keys.push(k.clone()); }
            }
        }
    }
    let quote = |v: &str| -> String {
        if v.contains(',') || v.contains('"') || v.contains('\n') {
            format!("\"{}\"", v.replace('"', "\"\""))
        } else { v.to_string() }
    };
    let mut out = keys.iter().map(|k| quote(k)).collect::<Vec<_>>().join(",");
    out.push('\n');
    for row in rows {
        let cells: Vec<String> = keys.iter().map(|k| {
            let v = row.get(k).cloned().unwrap_or(Value::Null);
            let s = match v {
                Value::String(s) => s,
                Value::Null => String::new(),
                other => other.to_string(),
            };
            quote(&s)
        }).collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

async fn export_csv(State(s): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Response> {
    let f = filter_from(&q);
    let kind = q.get("kind").cloned().unwrap_or_else(|| "customers".into());
    let rows = state_db(&s, |db| -> Result<Value> {
        let v = match kind.as_str() {
            "customers" => serde_json::to_value(repo::list_customers(&db.conn, &f)?)?,
            "items" => serde_json::to_value(repo::list_items(&db.conn, &f)?)?,
            "orders" => serde_json::to_value(repo::list_orders(&db.conn, &f)?)?,
            "order-items" => serde_json::to_value(repo::list_order_items(&db.conn, &f)?)?,
            "back-orders" => serde_json::to_value(repo::list_back_orders(&db.conn, &f)?)?,
            _ => return Err(pel_core::PelError::Validation(format!("unknown export {}", kind))),
        };
        Ok(v)
    })?;
    let arr = rows.as_array().cloned().unwrap_or_default();
    let mut resp = to_csv(&arr).into_response();
    resp.headers_mut().insert(header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap());
    Ok(resp)
}

async fn sales_list(State(s): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let rows = s.sales.lock().unwrap().list()?;
    Ok(as_json(rows))
}

async fn sales_get(State(s): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let got = s.sales.lock().unwrap().get(id)?;
    got.map(|(name, doc)| as_json(json!({ "name": name, "doc": doc })))
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("sales order {}", id)))
}

async fn sales_create(State(s): State<Arc<AppState>>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("Sales order").to_string();
    let doc: SalesOrderDoc = match body.get("doc") {
        Some(v) => json_body(v.clone())?,
        None => SalesOrderDoc::default(),
    };
    let id = s.sales.lock().unwrap().create(&name, &doc)?;
    Ok(Json(json!({ "id": id })))
}

async fn sales_put(State(s): State<Arc<AppState>>, Path(id): Path<i64>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("Sales order").to_string();
    let doc: SalesOrderDoc = json_body(body.get("doc").cloned().unwrap_or(body.clone()))?;
    s.sales.lock().unwrap().update(id, &name, &doc)?;
    Ok(Json(json!({ "ok": true })))
}

async fn sales_delete(State(s): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    s.sales.lock().unwrap().delete(id)?;
    Ok(Json(json!({ "ok": true })))
}

async fn sales_export(State(s): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult<Response> {
    let (filename, text) = s.sales.lock().unwrap().export_json(id)?;
    let mut resp = text.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/json; charset=utf-8".parse().unwrap(),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{}\"", filename).parse().unwrap(),
    );
    Ok(resp)
}
