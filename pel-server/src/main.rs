use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use tower_http::services::ServeDir;
use pel_core::db::Database;
use pel_core::logic::{aging_report, ar_history};
use pel_core::models::{RefOrderHeader, RefOrderLine, SalesOrderDoc};
use pel_core::repo::{self, ListFilter};
use pel_core::settings::{default_config_path, Settings};
use pel_core::Result;
use serde_json::{json, Value};

struct AppState {
    db: Mutex<Option<Database>>,
    settings: Mutex<Settings>,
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
    let settings = Settings::load(&config_path)?;
    let state = Arc::new(AppState {
        db: Mutex::new(None),
        settings: Mutex::new(settings),
        config_path,
    });

    let api = Router::new()
        .route("/api/health", get(|| async { Json(json!({ "ok": true })) }))
        .route("/api/status", get(status))
        .route("/api/db/open", post(open_db))
        .route("/api/db/close", post(close_db))
        .route("/api/db/recent", get(recent_databases))
        .route("/api/files/browse", get(browse_files))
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
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/export", get(export_csv))
        .route("/api/sales-orders", get(list_sales_orders))
        .route("/api/sales-orders/open", get(open_sales_order))
        .route("/api/sales-orders/save", post(save_sales_order))
        .with_state(state.clone());

    let app = Router::new()
        .route("/", get(spa))
        .nest_service("/assets", ServeDir::new("pel-web/dist/assets"))
        .merge(api)
        .fallback(spa);

    let port = std::env::var("PEL_PORT").ok().and_then(|s| s.parse::<u16>().ok()).unwrap_or(7878);
    let url = format!("http://127.0.0.1:{}", port);
    println!("PEL server listening on {}", url);

    // Open in the system browser for a local desktop-style experience.
    if std::env::var("PEL_NO_BROWSER").unwrap_or_default() != "1" {
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn spa() -> Response {
    let html = std::fs::read("pel-web/dist/index.html").unwrap_or_else(|_| {
        b"<h1>PEL web UI is not built. Run 'npm run build' in pel-web.</h1>".to_vec()
    });
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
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
    Json(json!({ "open": info.is_some(), "database": info }))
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
        settings.last_database = path.to_string();
        settings.remember_database(path);
        settings.save(&s.config_path)?;
    }
    Ok(Json(json!({ "ok": true, "meta": meta })))
}

async fn recent_databases(State(s): State<Arc<AppState>>) -> Json<Value> {
    let list = s.settings.lock().unwrap().recent_databases.clone();
    Json(json!(list))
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
        let header = repo::get_order(&db.conn, &no)?;
        let lines = repo::get_order_lines(&db.conn, &no)?;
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
    let f = filter_from(&q);
    state_db(&s, |db| repo::analysis_items(&db.conn, &f)).map(as_json)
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

async fn get_settings(State(s): State<Arc<AppState>>) -> Json<Value> {
    let settings = s.settings.lock().unwrap().clone();
    Json(serde_json::to_value(settings).unwrap_or_default())
}

async fn put_settings(State(s): State<Arc<AppState>>, Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let settings: Settings = json_body(body)?;
    settings.save(&s.config_path)?;
    *s.settings.lock().unwrap() = settings;
    Ok(Json(json!({ "ok": true })))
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

async fn list_sales_orders(Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let dir = q.get("dir").cloned().unwrap_or_else(|| ".".into());
    let mut files: Vec<Value> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("sdb") {
                if let Ok(text) = std::fs::read_to_string(&p) {
                    if text.trim_start().starts_with('{') {
                        files.push(json!({ "path": p.to_string_lossy(), "name": p.file_name().unwrap_or_default().to_string_lossy() }));
                    }
                }
            }
        }
    }
    files.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(Json(json!(files)))
}

async fn open_sales_order(Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Value>> {
    let path = q.get("path").cloned()
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "path is required".into()))?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
    let doc: SalesOrderDoc = serde_json::from_str(&text)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(serde_json::to_value(doc).unwrap_or_default()))
}

async fn save_sales_order(Json(body): Json<Value>) -> ApiResult<Json<Value>> {
    let path = body.get("path").and_then(|v| v.as_str())
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "path is required".into()))?;
    let doc: SalesOrderDoc = json_body(body.get("doc").cloned().unwrap_or(body.clone()))?;
    let p = PathBuf::from(path);
    if p.exists() {
        let mut bak = p.clone();
        bak.set_extension("BAK");
        let _ = std::fs::remove_file(&bak);
        std::fs::rename(&p, &bak).map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }
    let text = serde_json::to_string_pretty(&doc)
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    std::fs::write(&p, text)
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}
