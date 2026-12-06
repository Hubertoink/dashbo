use serde_json::{json, Value};
use std::{
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
    time::Duration,
};
use tauri::Manager;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    time::{sleep, timeout},
};

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum RoomAction {
    Refresh {
        address: Option<std::net::Ipv4Addr>,
    },
    Group {
        members: Vec<i64>,
        previous: Vec<i64>,
    },
    Preset {
        id: String,
    },
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MusicQuery {
    artist: Option<String>,
    genre: Option<String>,
    room: Option<String>,
    album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<Collection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    crate_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    album_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_album_ids: Option<Vec<String>>,
}

#[derive(Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Collection {
    New,
    Crates,
}

impl MusicQuery {
    fn valid(&self, action: &str) -> bool {
        let scoped = matches!(action, "findCollectionMusic" | "playCollectionMusic");
        let other = matches!(action, "findOtherMusic" | "playOtherMusic");
        let exact = action == "playMusicById";
        (other || exact || self.category.is_some() == scoped)
            && (self.crate_name.is_none() || self.category == Some(Collection::Crates))
            && (!exact || self.album_id.is_some())
            && self.album_id.as_deref().is_none_or(|id| {
                (other || exact || matches!(action, "findMusic" | "findCollectionMusic"))
                    && valid_album_id(id)
            })
            && self.exclude_album_ids.as_ref().is_none_or(|ids| {
                other && ids.len() <= 128 && ids.iter().all(|id| valid_album_id(id))
            })
            && (action != "playArtist" || self.artist.is_some())
            && self.year.is_none_or(|year| (1..=9999).contains(&year))
            && (action == "findMusic"
                || other
                || exact
                || scoped
                || self.artist.is_some()
                || self.genre.is_some()
                || self.album.is_some()
                || self.year.is_some())
            && [
                &self.artist,
                &self.genre,
                &self.album,
                &self.room,
                &self.crate_name,
            ]
            .into_iter()
            .flatten()
            .all(|text| {
                !text.trim().is_empty()
                    && text.chars().count() <= 160
                    && !text.chars().any(char::is_control)
            })
    }

    fn confirms_album(&self, record: &Value) -> bool {
        record["albumId"].as_str().is_some_and(|id| {
            valid_album_id(id)
                && self
                    .album_id
                    .as_deref()
                    .is_none_or(|expected| id == expected)
                && !self
                    .exclude_album_ids
                    .iter()
                    .flatten()
                    .any(|excluded| id == excluded)
        })
    }
}

fn valid_album_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160 && id.trim() == id && !id.chars().any(char::is_control)
}

fn library_request(action: &str, query: Option<&MusicQuery>) -> Result<bool, String> {
    let valid = match action {
        "listCrates" => query.is_none(),
        "playArtist"
        | "playMusic"
        | "findMusic"
        | "findOtherMusic"
        | "playOtherMusic"
        | "playMusicById"
        | "playCollectionMusic"
        | "findCollectionMusic" => query.is_some_and(|q| q.valid(action)),
        "status" | "open" | "play" | "pause" | "previous" | "next" | "volume" | "setVolume"
        | "cover" | "outputs" | "selectOutput" | "audioRooms"
            if query.is_none() =>
        {
            return Ok(false)
        }
        _ => return Err("Unbekannter oder ungültiger Muso-Befehl.".into()),
    };
    if valid {
        Ok(true)
    } else {
        Err("Ungültige Muso-Suchanfrage.".into())
    }
}

const MAX_REPLY: u64 = 1100 * 1024;
static LAUNCHED: Mutex<Option<Child>> = Mutex::new(None);

// Only explicit playback commands or a visit to the full player attach music
// to this dashboard. Polling and browsing a standalone Muso do not.
static SESSION: tokio::sync::Mutex<Option<String>> = tokio::sync::Mutex::const_new(None);
static CLOSING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn end_session(app: &tauri::AppHandle) {
    use std::sync::atomic::Ordering;
    CLOSING.store(true, Ordering::SeqCst);
    let Ok(data) = app.path().data_dir() else {
        return;
    };
    let dir = data.join("app.muso.player");
    tauri::async_runtime::block_on(async {
        let _ = timeout(Duration::from_secs(5), async {
            let session = SESSION.lock().await.take()?;
            let (id, stream) = connect(&dir).await.ok()?;
            if id != session {
                return None;
            }
            exchange(stream, "pause", None, None, None, None).await.ok()
        })
        .await;
    });
}

fn endpoint(dir: &Path) -> io::Result<String> {
    let id = std::fs::read_to_string(dir.join("desktop-control-v1"))?;
    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Ungültige Muso-Verbindungsdatei",
        ));
    }
    Ok(id)
}

#[cfg(windows)]
async fn connect(
    dir: &Path,
) -> io::Result<(String, tokio::net::windows::named_pipe::NamedPipeClient)> {
    use tokio::net::windows::named_pipe::ClientOptions;
    let id = endpoint(dir)?;
    let path = format!(r"\\.\pipe\muso-v1-{id}");
    for _ in 0..40 {
        // SECURITY_IDENTIFICATION: the server cannot impersonate the Dashbo process.
        match ClientOptions::new()
            .security_qos_flags(0x0001_0000)
            .open(&path)
        {
            Err(e) if e.raw_os_error() == Some(231) => sleep(Duration::from_millis(50)).await,
            result => return result.map(|stream| (id, stream)),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "Muso bearbeitet noch einen Befehl",
    ))
}

#[cfg(unix)]
async fn connect(dir: &Path) -> io::Result<(String, tokio::net::UnixStream)> {
    let id = endpoint(dir)?;
    let address = std::env::temp_dir()
        .join(format!("muso-v1-{id}"))
        .join("socket");
    tokio::net::UnixStream::connect(address)
        .await
        .map(|stream| (id, stream))
}

async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    action: &str,
    value: Option<i64>,
    query: Option<MusicQuery>,
    audio: Option<RoomAction>,
    session: Option<(tokio::sync::MutexGuard<'_, Option<String>>, String)>,
) -> Result<Value, String> {
    let mut message =
        json!({"version":1,"action":action,"value":value,"query":query,"audio":audio});
    if cfg!(target_os = "linux") && action == "open" {
        message["returnToDashbo"] = Value::Bool(true);
    }
    let mut request = serde_json::to_vec(&message).map_err(|e| e.to_string())?;
    request.push(b'\n');
    let reply: io::Result<Value> = async {
        stream.write_all(&request).await?;
        // Queue shutdown pause after the play request, without waiting for a
        // slow decoder or remote speaker to confirm playback.
        if let Some((mut owner, id)) = session {
            *owner = Some(id);
        }
        let mut bytes = vec![];
        let mut reader = BufReader::new(&mut stream).take(MAX_REPLY);
        reader.read_until(b'\n', &mut bytes).await?;
        if bytes.last() != Some(&b'\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unvollständige Antwort von Muso",
            ));
        }
        let _ = stream.write_u8(1).await;
        Ok(serde_json::from_slice(&bytes)?)
    }
    .await;
    let reply = reply.map_err(|e| format!("Muso-Verbindung unterbrochen: {e}"))?;
    if reply["version"] != 1 {
        return Err("Diese Muso-Steuerschnittstelle ist inkompatibel.".into());
    }
    if let Some(e) = reply["error"].as_str() {
        if action == "audioRooms" && e == "Invalid Muso control request" {
            return Err("Für die Raumverwaltung wird Muso 0.1.64 oder neuer benötigt.".into());
        }
        if matches!(
            action,
            "findOtherMusic" | "playOtherMusic" | "playMusicById"
        ) && e == "Invalid Muso control request"
        {
            return Err("Diese Muso-Version unterstützt diese Albumauswahl noch nicht. Bitte Muso aktualisieren.".into());
        }
        if matches!(
            action,
            "listCrates" | "findCollectionMusic" | "playCollectionMusic"
        ) && e == "Invalid Muso control request"
        {
            return Err("Diese Muso-Version unterstützt keine Bibliotheksabfragen für NEU oder Crates. Bitte Muso aktualisieren.".into());
        }
        return Err(e.strip_prefix("Error: ").unwrap_or(e).into());
    }
    let data = reply
        .get("data")
        .ok_or("Muso hat kein Ergebnis bestätigt.")?;
    if let Some(q) = query {
        match action {
            "playOtherMusic" | "playMusicById" if !q.confirms_album(data) => {
                return Err(
                    "Muso hat die Wiedergabe des gewünschten Albums nicht bestätigt.".into(),
                );
            }
            "findMusic" | "findCollectionMusic" | "findOtherMusic"
                if (q.album_id.is_some() || action == "findOtherMusic")
                    && !data.as_array().is_some_and(|rows| {
                        rows.len() <= 3 && rows.iter().all(|row| q.confirms_album(row))
                    }) =>
            {
                return Err("Ungültige Suchergebnisse von Muso.".into());
            }
            _ => {}
        }
    }
    Ok(data.clone())
}

#[cfg(windows)]
fn registered_player() -> Option<PathBuf> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
        RegKey,
    };
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|hive| {
            let key = RegKey::predef(hive)
                .open_subkey_with_flags(r"Software\muso\Muso", KEY_READ | KEY_WOW64_64KEY)
                .ok()?;
            let path =
                PathBuf::from(key.get_value::<std::ffi::OsString, _>("").ok()?).join("muso.exe");
            (path.is_absolute() && path.is_file()).then_some(path)
        })
}

#[cfg(target_os = "linux")]
fn app_image_usr(dashboard: &Path) -> Option<PathBuf> {
    let usr = std::fs::canonicalize(std::env::var_os("APPDIR")?)
        .ok()?
        .join("usr");
    // An inherited APPDIR (for example from a terminal in another AppImage)
    // must never select that image's binaries.
    (usr.join("bin/dashbohub") == dashboard).then_some(usr)
}

#[cfg(target_os = "linux")]
fn linux_player_command(dashboard: &Path) -> Command {
    if let Some(exe) = std::env::var_os("MUSO_EXECUTABLE") {
        return Command::new(exe);
    }
    let player = dashboard.with_file_name("dashbo-muso");
    if !player.is_file() {
        return Command::new("muso");
    }
    let mut command = Command::new(player);
    if let Some(usr) = app_image_usr(dashboard) {
        // The bundled WebKit resolves its Network and Web processes as ./lib/...
        // relative to the AppRun working directory. Retain its library environment.
        command.current_dir(usr);
    }
    command
}

#[cfg(target_os = "linux")]
pub(crate) fn exec_linux_player(ipc_tmp: Option<std::ffi::OsString>) -> io::Error {
    use std::os::unix::process::CommandExt;
    let dashboard = match std::env::current_exe() {
        Ok(dashboard) => dashboard,
        Err(error) => return error,
    };
    let mut command = linux_player_command(&dashboard);
    if let Some(ipc_tmp) = ipc_tmp {
        command.env("TMPDIR", ipc_tmp);
    }
    command.exec()
}

#[cfg(target_os = "linux")]
fn linux_launch(app: &tauri::AppHandle) -> Result<Command, String> {
    use std::os::unix::fs::MetadataExt;
    let dashboard = std::env::current_exe().map_err(|e| e.to_string())?;
    let usr = app_image_usr(&dashboard);
    let is_extracted = usr
        .as_ref()
        .and_then(|u| u.parent()?.file_name()?.to_str())
        .is_some_and(|name| name.starts_with("appimage_extracted_"));
    if std::env::var_os("MUSO_EXECUTABLE").is_some() || !is_extracted {
        // On FUSE the child also inherits the runtime's mount keep-alive FD.
        return Ok(linux_player_command(&dashboard));
    }
    // In extract-and-run mode the outer runtime removes the entire extraction
    // when its direct child exits. Give the player its own extraction, including
    // when the mode was selected by CLI flag instead of environment variable.
    let image = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or("Dashbos AppImage wurde nicht gefunden.")?;
    let status = std::fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    let parent = status
        .lines()
        .find_map(|s| s.strip_prefix("PPid:"))
        .and_then(|s| s.trim().parse::<u32>().ok())
        .ok_or("AppImage-Prozess nicht gefunden.")?;
    let wrapper = std::fs::metadata(format!("/proc/{parent}/exe")).map_err(|e| e.to_string())?;
    let original = std::fs::metadata(&image).map_err(|e| e.to_string())?;
    if (original.dev(), original.ino()) != (wrapper.dev(), wrapper.ino()) {
        return Err("Das laufende Dashbo-AppImage konnte nicht zugeordnet werden.".into());
    }
    let extraction = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("muso-runtime");
    std::fs::create_dir_all(&extraction).map_err(|e| e.to_string())?;
    let mut command = Command::new(image);
    command
        .env("TMPDIR", extraction)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .arg("--open-muso")
        .arg(std::env::temp_dir());
    Ok(command)
}

fn launch(_app: &tauri::AppHandle) -> Result<(), String> {
    let mut child = LAUNCHED
        .lock()
        .map_err(|_| "Muso-Startstatus nicht verfügbar")?;
    if let Some(process) = child.as_mut() {
        if process.try_wait().map_err(|e| e.to_string())?.is_none() {
            return Ok(());
        }
    }
    #[cfg(not(target_os = "linux"))]
    let configured = std::env::var_os("MUSO_EXECUTABLE").map(PathBuf::from);
    #[cfg(windows)]
    let installed = registered_player().or_else(|| {
        ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|p| PathBuf::from(p).join("Muso").join("muso.exe"))
            .find(|p| p.is_file())
    });
    #[cfg(all(unix, not(target_os = "linux")))]
    let installed = Some(PathBuf::from("muso"));
    #[cfg(not(target_os = "linux"))]
    let exe = configured.or(installed).ok_or(
        "Muso wurde nicht gefunden. Bitte die Desktop-Version mit Dashbo-Steuerung installieren.",
    )?;
    #[cfg(not(target_os = "linux"))]
    let mut command = Command::new(exe);
    #[cfg(target_os = "linux")]
    let mut command = linux_launch(_app)?;
    // All dashboard launches start with an unmapped player. Only the explicit
    // IPC "open" below may present it, even when requests arrive concurrently.
    command.env("DASHBO_MUSO_BACKGROUND", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW for console/debug launchers
    }
    *child = Some(
        command
            .spawn()
            .map_err(|e| format!("Muso konnte nicht gestartet werden: {e}"))?,
    );
    Ok(())
}

#[tauri::command]
pub async fn muso_command(
    app: tauri::AppHandle,
    action: String,
    value: Option<i64>,
    query: Option<MusicQuery>,
    audio: Option<RoomAction>,
) -> Result<Value, String> {
    if (action == "audioRooms") != audio.is_some() {
        return Err("Ungültige Raumaktion.".into());
    }
    let library_action = library_request(&action, query.as_ref())?;
    if library_action && value.is_some() {
        return Err("Ein numerischer Steuerwert ist für Muso-Bibliotheksabfragen ungültig.".into());
    }
    if action == "setVolume" && !matches!(value, Some(0..=100)) {
        return Err("Die Lautstärke muss zwischen 0 und 100 liegen.".into());
    }
    let dir = app
        .path()
        .data_dir()
        .map_err(|e| e.to_string())?
        .join("app.muso.player");
    let (id, mut stream) = match connect(&dir).await {
        Ok(stream) => stream,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            if action != "open" && !library_action {
                return Err("Muso ist nicht verbunden.".into());
            }
            launch(&app)?;
            let mut connection = None;
            // A cold Linux AppImage may need to extract its runtime before the
            // player can create its socket. Connected calls incur no extra delay.
            let attempts = if cfg!(target_os = "linux") { 120 } else { 30 };
            for _ in 0..attempts {
                sleep(Duration::from_millis(250)).await;
                if let Ok(stream) = connect(&dir).await {
                    connection = Some(stream);
                    break;
                }
            }
            connection.ok_or("Muso wurde geöffnet. Für das Widget wird eine Muso-Version mit Dashbo-Steuerung benötigt.")?
        }
        Err(e) => return Err(format!("Muso-Verbindung fehlgeschlagen: {e}")),
    };
    let controls_playback = matches!(
        action.as_str(),
        "open"
            | "play"
            | "previous"
            | "next"
            | "playArtist"
            | "playMusic"
            | "playMusicById"
            | "playOtherMusic"
            | "playCollectionMusic"
    );
    let session = if controls_playback {
        Some((SESSION.lock().await, id))
    } else {
        None
    };
    if CLOSING.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("Dashbo wird beendet.".into());
    }
    #[cfg(windows)]
    if action == "open" {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            System::Pipes::GetNamedPipeServerProcessId,
            UI::WindowsAndMessaging::AllowSetForegroundWindow,
        };
        // The dashboard received the click. Let the connected Muso process take focus.
        let mut pid = 0;
        unsafe {
            if GetNamedPipeServerProcessId(stream.as_raw_handle(), &mut pid) != 0 && pid != 0 {
                AllowSetForegroundWindow(pid);
            }
        }
    }
    let deadline = if library_action || action == "audioRooms" {
        60
    } else {
        22
    };
    let result = timeout(
        Duration::from_secs(deadline),
        exchange(&mut stream, &action, value, query, audio, session),
    )
    .await
    .map_err(|_| "Muso hat den Befehl nicht rechtzeitig bestätigt.".to_owned())??;
    #[cfg(target_os = "linux")]
    if action == "open" {
        // This open connection identifies the exact dashboard window to return to,
        // even when both a test build and the regular app are installed.
        tauri::async_runtime::spawn(async move {
            if stream.read_u8().await.ok() == Some(2) {
                let presented = app.get_webview_window("main").is_some_and(|window| {
                    window
                        .unminimize()
                        .and_then(|_| window.show())
                        .and_then(|_| window.set_focus())
                        .is_ok()
                });
                let _ = stream.write_u8(u8::from(presented)).await;
            }
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(value: Value) -> MusicQuery {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn rejects_scope_mismatches_before_connecting_or_starting_muso() {
        let crates = query(json!({"category":"crates","crateName":"Nachts","year":1994}));
        for action in ["findCollectionMusic", "playCollectionMusic"] {
            assert!(library_request(action, Some(&crates)).unwrap());
            assert!(library_request(action, Some(&query(json!({"category":"new"})))).unwrap());
            assert!(library_request(action, Some(&query(json!({"year":1994})))).is_err());
            for invalid in [
                json!({"crateName":"A"}),
                json!({"category":"new","crateName":"A"}),
                json!({"category":"crates","crateName":" "}),
                json!({"category":"crates","crateName":"A\n"}),
                json!({"category":"crates","crateName":"ü".repeat(161)}),
            ] {
                assert!(library_request(action, Some(&query(invalid))).is_err());
            }
        }
        for action in [
            "findMusic",
            "playMusic",
            "playArtist",
            "listCrates",
            "play",
            "unknown",
        ] {
            assert!(library_request(action, Some(&crates)).is_err());
        }
        assert!(library_request("listCrates", None).unwrap());
        assert!(serde_json::from_value::<MusicQuery>(json!({"category":"all"})).is_err());
        assert!(serde_json::from_value::<MusicQuery>(
            json!({"category":"crates","crate_name":"A"})
        )
        .is_err());
        let old = query(json!({"artist":"Test"}));
        assert_eq!(
            serde_json::to_value(old).unwrap(),
            json!({"artist":"Test","genre":null,"room":null,"album":null})
        );
    }

    #[test]
    fn validates_exact_and_alternative_album_queries_before_starting_muso() {
        let valid = json!({"albumId":"db:next","excludeAlbumIds":["db:prev"],"category":"crates","crateName":"Fixture"});
        for action in ["findOtherMusic", "playOtherMusic"] {
            assert!(library_request(action, Some(&query(valid.clone()))).unwrap());
            assert!(library_request(action, Some(&query(json!({})))).unwrap());
            for bad in [
                json!({"category":"new","crateName":"Fixture"}),
                json!({"albumId":" x"}),
                json!({"excludeAlbumIds":["x\n"]}),
                json!({"excludeAlbumIds":["ü".repeat(81)]}),
                json!({"excludeAlbumIds":vec!["x";129]}),
            ] {
                assert!(library_request(action, Some(&query(bad))).is_err());
            }
        }
        for action in [
            "playMusic",
            "findMusic",
            "playCollectionMusic",
            "playMusicById",
        ] {
            assert!(library_request(action, Some(&query(valid.clone()))).is_err());
        }
        let exact = query(json!({"albumId":"db:next","category":"new"}));
        assert!(library_request("playMusicById", Some(&exact)).unwrap());
        assert!(library_request("playCollectionMusic", Some(&exact)).is_err());
        assert!(
            library_request("playMusicById", Some(&query(json!({"album":"Fixture"})))).is_err()
        );
    }

    #[test]
    fn alternatives_require_the_distinct_local_id_in_the_reply() {
        let q = query(json!({"excludeAlbumIds":["local:1"]}));
        for reply in [
            json!({"albumId":"local:1","album":"Different title"}),
            json!({"album":"local:2"}),
            json!({"albumId":null}),
            json!({"albumId":" local:2"}),
        ] {
            assert!(!q.confirms_album(&reply));
        }
        assert!(q.confirms_album(&json!({"albumId":"local:2"})));
        let exact = query(json!({"albumId":"local:1"}));
        assert!(!exact.confirms_album(&json!({"albumId":"local:2","album":"Same title"})));
        assert!(exact.confirms_album(&json!({"albumId":"local:1"})));
    }

    #[test]
    fn collection_wire_protocol_preserves_scope_and_surfaces_legacy_rejections() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                for (action, input, reply) in [
                    (
                        "findCollectionMusic",
                        Some(json!({"category":"crates","crateName":"Nachts","year":1994})),
                        json!({"data":[]}),
                    ),
                    (
                        "playCollectionMusic",
                        Some(json!({"category":"new"})),
                        json!({"error":"Invalid Muso control request"}),
                    ),
                    (
                        "playCollectionMusic",
                        Some(json!({"category":"crates","crateName":"Leer"})),
                        json!({"error":"Kiste ist leer"}),
                    ),
                    ("listCrates", None, json!({"data":["Nachts"]})),
                    (
                        "findOtherMusic",
                        Some(json!({"category":"crates","crateName":"Nachts","excludeAlbumIds":["a"]})),
                        json!({"data":[{"albumId":"b"}]}),
                    ),
                    ("findOtherMusic", Some(json!({})), json!({"data":[]})),
                    ("playOtherMusic", Some(json!({"excludeAlbumIds":["a"]})), json!({"data":{"albumId":"b"}})),
                    ("playOtherMusic", Some(json!({})), json!({"error":"Invalid Muso control request"})),
                    ("playMusicById", Some(json!({"albumId":"b"})), json!({"error":"Invalid Muso control request"})),
                    ("playMusicById", Some(json!({"albumId":"b"})), json!({"data":{"albumId":"b"}})),
                ] {
                    let (client, server) = tokio::io::duplex(8192);
                    let mut envelope = reply.clone();
                    envelope["version"] = json!(1);
                    let expected = input.clone();
                    let peer = tokio::spawn(async move {
                        let mut stream = BufReader::new(server);
                        let mut line = String::new();
                        stream.read_line(&mut line).await.unwrap();
                        let request: Value = serde_json::from_str(&line).unwrap();
                        assert_eq!(request["action"], action);
                        if let Some(fields) = expected {
                            assert_eq!(request["query"]["category"], fields["category"]);
                            assert_eq!(request["query"].get("crateName"), fields.get("crateName"));
                            assert_eq!(request["query"].get("year"), fields.get("year"));
                            assert_eq!(request["query"].get("albumId"), fields.get("albumId"));
                            assert_eq!(request["query"].get("excludeAlbumIds"), fields.get("excludeAlbumIds"));
                        } else {
                            assert!(request["query"].is_null());
                        }
                        let response = format!("{envelope}\n");
                        stream
                            .get_mut()
                            .write_all(response.as_bytes())
                            .await
                            .unwrap();
                        assert_eq!(stream.read_u8().await.unwrap(), 1);
                    });
                    let result = exchange(client, action, None, input.map(query), None, None).await;
                    peer.await.unwrap();
                    if reply["error"] == "Invalid Muso control request" {
                        assert!(result.unwrap_err().contains("Muso aktualisieren"));
                    } else if let Some(error) = reply["error"].as_str() {
                        assert_eq!(result.unwrap_err(), error);
                    } else {
                        assert_eq!(result.unwrap(), reply["data"]);
                    }
                }
            });
    }
}
