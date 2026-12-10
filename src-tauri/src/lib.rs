// MyRoots © 2026 Jarek Hirsch, https://hirsch.lt
// SPDX-License-Identifier: GPL-3.0-or-later (with additional terms, see NOTICE.md)

//! MyRoots desktop / mobile shell.
//!
//! The web UI talks to the same Rust engine as the browser version, but here
//! it runs natively: records are kept in SQLite and photos as files in the
//! app's data folder (see `myroots-store`).

use myroots_core::{archive, site, Ctx, Engine};
use myroots_store::{Store, StoreMedia};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::io::Cursor;
use std::sync::Mutex;
use tauri::http::{header, Response as HttpResponse, StatusCode};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State};

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Inner {
    engine: Engine,
    store: Store,
}

#[derive(Default)]
struct AppState(Mutex<Option<Inner>>);

impl AppState {
    /// The lock of the open tree. After a panic in an earlier call the lock is
    /// "poisoned": the tree in memory may be half changed, so it is dropped and
    /// opened again from the disk on the next use instead of failing until restart.
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Inner>> {
        match self.0.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                let mut g = poisoned.into_inner();
                *g = None;
                self.0.clear_poison();
                g
            }
        }
    }
}

fn ctx() -> Ctx {
    let now = chrono::Local::now();
    Ctx::new(now.timestamp_millis(), now.date_naive())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/* ------------------------------------------------------------------ */
/*  Several family trees                                               */
/* ------------------------------------------------------------------ */

// Each tree is a store of its own (SQLite + media folder). The first tree
// ("default") lives straight in the app data folder, where 3.0 kept its only
// tree, so existing data opens unchanged; others live in trees/<id>/.
// trees.json lists them and remembers the one that is open.

const DEFAULT_TREE: &str = "default";
const REGISTRY: &str = "trees.json";

#[derive(Serialize, Deserialize, Clone)]
struct TreeEntry {
    id: String,
    name: String,
    #[serde(default)]
    created: i64,
}

#[derive(Serialize, Deserialize, Default)]
struct Registry {
    #[serde(default)]
    current: String,
    #[serde(default)]
    trees: Vec<TreeEntry>,
}

fn data_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(err)
}

fn tree_dir(root: &Path, id: &str) -> PathBuf {
    if id == DEFAULT_TREE {
        root.to_path_buf()
    } else {
        root.join("trees").join(id)
    }
}

fn load_registry(root: &Path) -> Registry {
    let mut r: Registry = fs::read(root.join(REGISTRY)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if r.trees.is_empty() {
        r.trees.push(TreeEntry { id: DEFAULT_TREE.into(), name: String::new(), created: 0 });
    }
    if r.current.is_empty() || !r.trees.iter().any(|t| t.id == r.current) {
        r.current = r.trees[0].id.clone();
    }
    r
}

fn save_registry(root: &Path, r: &Registry) -> Result<(), String> {
    fs::create_dir_all(root).map_err(err)?;
    let tmp = root.join("trees.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(r).map_err(err)?).map_err(err)?;
    fs::rename(&tmp, root.join(REGISTRY)).map_err(err)
}

/// A safe folder name for a new tree.
fn new_tree_id(r: &Registry) -> String {
    let base = format!("t{}", chrono::Local::now().timestamp_millis());
    let mut id = base.clone();
    let mut n = 1;
    while r.trees.iter().any(|t| t.id == id) {
        n += 1;
        id = format!("{base}-{n}");
    }
    id
}

fn open_inner(app: &AppHandle) -> Result<Inner, String> {
    let root = data_root(app)?;
    let reg = load_registry(&root);
    let dir = tree_dir(&root, &reg.current);
    let mut store = Store::open(&dir).map_err(err)?;
    let mut engine = Engine::new(store.database(ctx().now).map_err(err)?, VERSION);
    // a brand-new tree: persist the initial meta / settings records
    store.apply(engine.take_changes()).map_err(err)?;
    Ok(Inner { engine, store })
}

fn with<T>(app: &AppHandle, state: &State<AppState>, f: impl FnOnce(&mut Inner) -> Result<T, String>) -> Result<T, String> {
    let mut g = state.lock();
    if g.is_none() {
        *g = Some(open_inner(app)?);
    }
    f(g.as_mut().unwrap())
}

/// The trees and the open one: `{ current, trees: [{ id, name, created }] }`.
#[tauri::command]
fn trees_list(app: AppHandle) -> Result<Value, String> {
    let root = data_root(&app)?;
    serde_json::to_value(load_registry(&root)).map_err(err)
}

/// A new, empty tree (not opened). Returns its id.
#[tauri::command]
fn tree_create(app: AppHandle, name: String) -> Result<String, String> {
    let root = data_root(&app)?;
    let mut reg = load_registry(&root);
    let id = new_tree_id(&reg);
    fs::create_dir_all(tree_dir(&root, &id)).map_err(err)?;
    reg.trees.push(TreeEntry { id: id.clone(), name: name.trim().to_string(), created: chrono::Local::now().timestamp_millis() });
    save_registry(&root, &reg)?;
    Ok(id)
}

#[tauri::command]
fn tree_rename(app: AppHandle, id: String, name: String) -> Result<(), String> {
    let root = data_root(&app)?;
    let mut reg = load_registry(&root);
    let t = reg.trees.iter_mut().find(|t| t.id == id).ok_or("no such tree")?;
    t.name = name.trim().to_string();
    save_registry(&root, &reg)
}

/// Deletes a tree with its photos. The open tree cannot be deleted.
#[tauri::command]
fn tree_delete(app: AppHandle, id: String) -> Result<(), String> {
    let root = data_root(&app)?;
    let mut reg = load_registry(&root);
    if reg.current == id {
        return Err("open another tree first".into());
    }
    if !reg.trees.iter().any(|t| t.id == id) || reg.trees.len() < 2 {
        return Err("no such tree".into());
    }
    if id == DEFAULT_TREE {
        // the first tree shares the data folder with the list of trees: remove only its files
        for f in [myroots_store::DB_FILE.to_string(), format!("{}-wal", myroots_store::DB_FILE), format!("{}-shm", myroots_store::DB_FILE)] {
            let _ = fs::remove_file(root.join(f));
        }
        let _ = fs::remove_dir_all(root.join(myroots_store::MEDIA_DIR));
    } else {
        let dir = tree_dir(&root, &id);
        if dir.starts_with(root.join("trees")) {
            let _ = fs::remove_dir_all(&dir);
        }
    }
    reg.trees.retain(|t| t.id != id);
    save_registry(&root, &reg)
}

/// Opens another tree (the UI reloads afterwards).
#[tauri::command]
fn tree_open(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let root = data_root(&app)?;
    let mut reg = load_registry(&root);
    if !reg.trees.iter().any(|t| t.id == id) {
        return Err("no such tree".into());
    }
    reg.current = id;
    save_registry(&root, &reg)?;
    let mut g = state.lock();
    *g = None; // closes the old database before the new one opens
    *g = Some(open_inner(&app)?);
    Ok(())
}

#[tauri::command]
fn engine_open(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    with(&app, &state, |_| Ok(()))
}

/// Every engine method (see crates/myroots-core/src/engine.rs). Errors are `{code, message}`.
#[tauri::command]
fn engine_call(app: AppHandle, state: State<AppState>, method: String, params: Value) -> Result<Value, Value> {
    let mut g = state.lock();
    if g.is_none() {
        *g = Some(open_inner(&app).map_err(Value::String)?);
    }
    let inner = g.as_mut().unwrap();
    // a bug in the engine (e.g. damaged data) must not take the app down with it
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inner.engine.call(&method, params, &ctx())));
    let res = match run {
        Ok(r) => r,
        Err(_) => {
            // the tree in memory may be half changed: opened again from the disk
            *g = None;
            return Err(serde_json::json!({ "code": "internal", "message": format!("internal error in {method}") }));
        }
    };
    let changes = inner.engine.take_changes();
    if let Err(e) = inner.store.apply(changes) {
        // not saved (e.g. full disk): memory goes back to what is on the disk, so both agree
        *g = None;
        return Err(serde_json::json!({ "code": "storage", "message": e.to_string() }));
    }
    res.map_err(|e| serde_json::to_value(&e).unwrap_or(Value::Null))
}

fn header_str<'a>(req: &'a Request<'_>, name: &str) -> Option<&'a str> {
    req.headers().get(name).and_then(|v| v.to_str().ok())
}

fn raw_body<'a>(req: &'a Request<'_>) -> Result<&'a [u8], String> {
    match req.body() {
        InvokeBody::Raw(b) => Ok(b),
        _ => Err("expected raw bytes".into()),
    }
}

/// Stores media bytes. Headers: `x-id`, `x-thumb` ("1" for the thumbnail).
#[tauri::command]
fn media_put(app: AppHandle, state: State<AppState>, request: Request) -> Result<(), String> {
    let id: u64 = header_str(&request, "x-id").and_then(|v| v.parse().ok()).ok_or("missing x-id")?;
    let thumb = header_str(&request, "x-thumb") == Some("1");
    let bytes = raw_body(&request)?.to_vec();
    with(&app, &state, |i| i.store.put_media(id, thumb, &bytes).map_err(err))
}

/// Media bytes (empty when missing).
#[tauri::command]
fn media_get(app: AppHandle, state: State<AppState>, id: u64, thumb: bool) -> Result<Response, String> {
    with(&app, &state, |i| Ok(Response::new(i.store.get_media(id, thumb).unwrap_or_default())))
}

/// The whole tree as a `.myroots` archive (the UI saves it where the user chose).
#[tauri::command]
fn archive_bytes(app: AppHandle, state: State<AppState>) -> Result<Response, String> {
    with(&app, &state, |i| {
        let mut m = StoreMedia(&i.store);
        archive::write_vec(&i.engine.db, &mut m, VERSION, ctx().now).map(Response::new).map_err(|e| serde_json::to_string(&e).unwrap_or_default())
    })
}

/// Replaces everything with the content of a `.myroots` archive (raw body).
#[tauri::command]
fn archive_import(app: AppHandle, state: State<AppState>, request: Request) -> Result<(), String> {
    let bytes = raw_body(&request)?.to_vec();
    with(&app, &state, |i| {
        let dir = i.store.dir().to_path_buf();
        let tmp = dir.join("media-import");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).map_err(err)?;
        let db = archive::read_slice(&bytes, |id, thumb, b| {
            let name = if thumb { format!("{id}_t") } else { id.to_string() };
            fs::write(tmp.join(name), b).map_err(|e| myroots_core::Error::new("archive", e.to_string()))
        })
        .map_err(|e| {
            let _ = fs::remove_dir_all(&tmp);
            serde_json::to_string(&e).unwrap_or_default()
        })?;
        // Archive is valid: swap the media folder and the records. The old photos are
        // only moved aside until the new records are saved, and come back on any error.
        let media = dir.join(myroots_store::MEDIA_DIR);
        let old = dir.join("media-old");
        let _ = fs::remove_dir_all(&old);
        if media.exists() {
            fs::rename(&media, &old).map_err(err)?;
        }
        let restore = |e: String| {
            let _ = fs::remove_dir_all(&media);
            if old.exists() {
                let _ = fs::rename(&old, &media);
            }
            let _ = fs::remove_dir_all(&tmp);
            e
        };
        fs::rename(&tmp, &media).map_err(|e| restore(err(e)))?;
        // replace_all runs in one transaction: on an error the old records stay
        i.store.replace_all(&db.all_records()).map_err(|e| restore(err(e)))?;
        let _ = fs::remove_dir_all(&old);
        i.engine = Engine::new(db, VERSION);
        let _ = i.engine.take_changes();
        Ok(())
    })
}

/// The read-only family website as a ZIP (viewer template + public data + media).
/// The print dialog for the page (window.print() does nothing in WKWebView).
#[tauri::command]
fn print_page(webview: tauri::Webview) -> Result<(), String> {
    #[cfg(desktop)]
    {
        webview.print().map_err(|e| e.to_string())
    }
    #[cfg(not(desktop))]
    {
        let _ = webview;
        Err("not supported".into())
    }
}

#[tauri::command]
fn site_bytes(app: AppHandle, state: State<AppState>) -> Result<Response, String> {
    let resolver = app.asset_resolver();
    let list = resolver.get("viewer/files.json".into()).ok_or("viewer template is missing")?;
    let names: Vec<String> = serde_json::from_slice(&list.bytes).map_err(err)?;
    let mut files = Vec::new();
    for n in names {
        let a = resolver.get(format!("viewer/{n}")).ok_or_else(|| format!("missing viewer/{n}"))?;
        files.push((n, a.bytes));
    }
    with(&app, &state, |i| {
        let mut m = StoreMedia(&i.store);
        let (w, _) = site::write(Cursor::new(Vec::new()), &i.engine.db, &ctx(), &files, &mut m, VERSION).map_err(|e| serde_json::to_string(&e).unwrap_or_default())?;
        Ok(Response::new(w.into_inner()))
    })
}

/// `media://localhost/<id>` and `<id>_t` → image bytes for <img src>.
fn media_protocol(app: &AppHandle, path: &str) -> HttpResponse<Vec<u8>> {
    let not_found = || HttpResponse::builder().status(StatusCode::NOT_FOUND).body(Vec::new()).unwrap();
    let name = path.trim_start_matches('/');
    let (id_s, thumb) = match name.strip_suffix("_t") {
        Some(x) => (x, true),
        None => (name, false),
    };
    let Ok(id) = id_s.parse::<u64>() else { return not_found() };
    let state = app.state::<AppState>();
    let g = state.lock();
    let Some(inner) = g.as_ref() else { return not_found() };
    let bytes = inner.store.get_media(id, thumb).or_else(|| if thumb { inner.store.get_media(id, false) } else { None });
    let Some(bytes) = bytes else { return not_found() };
    let mime = if thumb && inner.store.media_path(id, true).exists() {
        "image/jpeg".to_string()
    } else {
        inner.engine.db.media.get(&id).map(|m| m.mime.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| "application/octet-stream".into())
    };
    // only pictures, sound, video and PDF are served as such; never as a page or a script
    let mime = myroots_core::model::safe_mime(&mime);
    HttpResponse::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; sandbox")
        .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(bytes)
        .unwrap()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // updates are checked by the UI (Settings → Updates); the plugin verifies
    // the signature of every update with the public key in tauri.conf.json
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build()).plugin(tauri_plugin_process::init());
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .register_uri_scheme_protocol("media", |ctx, req| media_protocol(ctx.app_handle(), req.uri().path()))
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let inner = open_inner(&handle).map_err(|e| Box::<dyn std::error::Error>::from(e))?;
            *state.lock() = Some(inner);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![trees_list, tree_create, tree_rename, tree_delete, tree_open, engine_open, engine_call, media_put, media_get, archive_bytes, archive_import, site_bytes, print_page])
        .run(tauri::generate_context!())
        .expect("error while running MyRoots");
}
