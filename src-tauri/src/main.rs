#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod calendar;
#[cfg(test)]
mod desktop_tests;
mod hue;
#[cfg(target_os = "linux")]
mod linux_webview;
mod muso;
mod muso_catalog;
mod settings;
mod store;
mod tasks;
mod updates;
mod voice;
mod wakeword;
mod widgets;
#[cfg(windows)]
mod windows_caption;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{http::Response, Manager};

struct DataDir(PathBuf);

fn dispatch(
    dir: &Path,
    method: &str,
    path: &str,
    token: &str,
    body: &Value,
) -> store::Result<Value> {
    let c = store::connect(dir)?;
    match (method, path) {
        ("GET", "/desktop/first-run") => return Ok(json!(store::first_run(&c)?)),
        ("POST", "/auth/register") => return store::add_user(&c, body, None),
        ("POST", "/auth/login") => return store::login(&c, body),
        _ => {}
    }
    let p = store::authorize(&c, token)?;
    let route = path.split('?').next().unwrap_or(path).trim_matches('/');
    let parts: Vec<_> = route.split('/').collect();
    match (method, parts.as_slice()) {
        ("GET", ["auth", "me"]) => store::me(&c, p.id),
        ("POST", ["auth", "logout"]) => {
            let result = store::logout(&c, token)?;
            wakeword::signed_out(dir, p.id, token);
            Ok(result)
        }
        ("GET", ["users", "roster"]) => store::roster(&c, p),
        ("GET", ["users"]) if p.admin => store::roster(&c, p),
        ("POST", ["users"]) => store::add_user(&c, body, Some(p)),
        ("POST", ["users", id, "reset-password"]) => store::manage_member(
            &c,
            dir,
            p,
            id.parse()?,
            Some(body["password"].as_str().ok_or("Passwort fehlt")?),
        ),
        ("DELETE", ["users", id]) => store::manage_member(&c, dir, p, id.parse()?, None),
        (_, ["events" | "calendar-sync" | "outlook" | "google", ..]) => {
            Ok(calendar::handle(&c, p.id, p.calendar, method, path, body)?)
        }
        (_, ["todos", ..] | ["desktop", "tasks", ..]) => {
            Ok(tasks::handle(&c, p.id, method, path, body)?)
        }
        (_, ["tags" | "persons", ..]) if parts.len() <= 2 => {
            store::labels(&c, p, parts[0], parts.get(1).copied(), method, body)
        }
        (_, ["settings", ..]) => settings::handle(
            dir,
            &c,
            p,
            method,
            route
                .strip_prefix("settings")
                .unwrap()
                .trim_start_matches('/'),
            body,
        ),
        (_, ["scribbles", rest @ ..]) => store::scribbles(&c, p, rest, method, body),
        (_, ["hue", rest @ ..]) => hue::handle(&c, p, method, rest, body),
        (_, ["desktop", "voice", action]) => voice::handle(&c, p.id, method, action, body),
        (_, ["desktop", "wakeword", rest @ ..]) => {
            wakeword::handle(&c, dir, p.id, token, method, rest, body)
        }
        ("GET", ["weather" | "news" | "holidays", ..]) => widgets::handle(&c, p, path),
        ("POST", ["desktop", "open-article"]) => {
            let url = reqwest::Url::parse(store::required(body, "url")?)?;
            if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
                return Err("Ungültiger Artikellink".into());
            }
            open::that_detached(url.as_str())?;
            Ok(Value::Null)
        }
        _ => Err(format!("Unbekannter Desktop-Aufruf: {method} {route}").into()),
    }
}
#[tauri::command]
async fn desktop_request(
    state: tauri::State<'_, DataDir>,
    method: String,
    path: String,
    token: Option<String>,
    body: Value,
) -> Result<Value, String> {
    let dir = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        dispatch(&dir, &method, &path, token.as_deref().unwrap_or(""), &body)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
fn media(dir: &Path, path: &str) -> store::Result<Response<Vec<u8>>> {
    let (token, name) = path
        .trim_start_matches('/')
        .split_once('/')
        .ok_or("Bild fehlt")?;
    let profile = store::authorize(&store::connect(dir)?, token)?;
    let name = settings::decode_name(name)?;
    let file = settings::image_path(dir, profile.id, &name)?;
    Ok(Response::builder()
        .header(
            "Content-Type",
            settings::mime(&name).ok_or("Bildtyp fehlt")?,
        )
        .header("Cache-Control", "no-store")
        .header("Access-Control-Allow-Origin", "*")
        .body(std::fs::read(file)?)?)
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    #[cfg(target_os = "linux")]
    if command.as_deref() == Some(std::ffi::OsStr::new("--open-muso")) {
        let error = muso::exec_linux_player(args.next());
        eprintln!("Muso konnte nicht gestartet werden: {error}");
        std::process::exit(1);
    }
    if command.is_some_and(|s| s == "--init-data-dir") {
        let result = args
            .next()
            .ok_or_else(|| String::from("Zielverzeichnis fehlt"))
            .and_then(|dir| store::initialize(Path::new(&dir)).map_err(|e| e.to_string()));
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = std::env::var_os("DASHBO_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(app.path().app_data_dir()?);
            store::initialize(&dir)?;
            calendar::start_services(&store::connect(&dir)?);
            app.manage(DataDir(dir));
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                window.set_decorations(false)?;
            }
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                window
                    .with_webview(|platform| linux_webview::enable_microphone(&platform.inner()))?;
            }
            Ok(())
        })
        .register_uri_scheme_protocol("dashbo-media", |ctx, request| {
            let dir = ctx.app_handle().state::<DataDir>();
            media(&dir.0, request.uri().path())
                .unwrap_or_else(|_| Response::builder().status(404).body(vec![]).unwrap())
        })
        .invoke_handler(tauri::generate_handler![
            desktop_request,
            #[cfg(windows)]
            windows_caption::set_caption_color,
            updates::check_desktop_update,
            updates::cancel_desktop_update,
            updates::install_desktop_update,
            muso_catalog::muso_albums,
            muso_catalog::muso_thumbnail,
            muso::muso_command
        ])
        .build(tauri::generate_context!())
        .expect("Dashbohub konnte nicht starten")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                muso::end_session(app);
            }
        });
}
