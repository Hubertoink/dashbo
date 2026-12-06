use crate::store::{required, Profile, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

// HTTP suffix, request property, stored key, response property, default as JSON.
const FIELDS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "weather",
        "location",
        "weather.location",
        "weatherLocation",
        "null",
    ),
    (
        "holidays",
        "enabled",
        "holidays.enabled",
        "holidaysEnabled",
        "false",
    ),
    ("todo", "enabled", "todo.enabled", "todoEnabled", "true"),
    ("hue", "enabled", "hue.enabled", "hueEnabled", "false"),
    ("news", "enabled", "news.enabled", "newsEnabled", "false"),
    (
        "news/feeds",
        "feeds",
        "news.feeds",
        "newsFeeds",
        r#"["zeit"]"#,
    ),
    (
        "news/link-target",
        "target",
        "news.linkTarget",
        "newsLinkTarget",
        r#""same""#,
    ),
    (
        "scribble",
        "enabled",
        "scribble.enabled",
        "scribbleEnabled",
        "true",
    ),
    (
        "scribble/standby-seconds",
        "seconds",
        "scribble.standbySeconds",
        "scribbleStandbySeconds",
        "20",
    ),
    (
        "scribble/paper-look",
        "enabled",
        "scribble.standbyPaperLook",
        "scribblePaperLook",
        "true",
    ),
    (
        "clock/style",
        "style",
        "clock.style",
        "clockStyle",
        r#""modern""#,
    ),
    (
        "todo/list-names",
        "listNames",
        "todo.listNames",
        "todoListNames",
        r#"["Dashbo"]"#,
    ),
    (
        "todo/default-connection",
        "connectionId",
        "todo.defaultConnectionId",
        "todoDefaultConnectionId",
        "null",
    ),
    ("background", "filename", "background", "background", "null"),
    (
        "background/animation-motif",
        "motif",
        "background.animationMotif",
        "backgroundAnimationMotif",
        r#""alpenwolken""#,
    ),
    (
        "background/alpine-clouds",
        "enabled",
        "background.alpineClouds",
        "backgroundAlpineCloudsEnabled",
        "false",
    ),
    (
        "background/living-field/appearance",
        "appearance",
        "background.livingFieldAppearance",
        "backgroundLivingFieldAppearance",
        "null",
    ),
    (
        "background/living-field",
        "enabled",
        "background.livingField",
        "backgroundLivingFieldEnabled",
        "false",
    ),
    (
        "background/rotate",
        "enabled",
        "background.rotate",
        "backgroundRotateEnabled",
        "false",
    ),
    (
        "background/rotate-images",
        "images",
        "background.rotateImages",
        "backgroundRotateImages",
        "[]",
    ),
    (
        "recurring-suggestions",
        "enabled",
        "planner.recurringSuggestions",
        "recurringSuggestionsEnabled",
        "false",
    ),
    (
        "recurring-suggestions",
        "weekly",
        "planner.recurringSuggestions.weekly",
        "recurringSuggestionsWeekly",
        "true",
    ),
    (
        "recurring-suggestions",
        "biweekly",
        "planner.recurringSuggestions.biweekly",
        "recurringSuggestionsBiweekly",
        "true",
    ),
    (
        "recurring-suggestions",
        "monthly",
        "planner.recurringSuggestions.monthly",
        "recurringSuggestionsMonthly",
        "true",
    ),
    (
        "recurring-suggestions",
        "birthdays",
        "planner.recurringSuggestions.birthdays",
        "recurringSuggestionsBirthdays",
        "true",
    ),
];
fn storage(p: Profile, key: &str) -> (&'static str, &'static str, i64) {
    if key.starts_with("planner.recurringSuggestions") && !key.ends_with(".dismissed") {
        ("calendar_settings", "calendar_id", p.calendar)
    } else {
        ("user_settings", "user_id", p.id)
    }
}
pub fn get(c: &Connection, p: Profile, key: &str) -> Result<Option<String>> {
    let (table, id, owner) = storage(p, key);
    Ok(c.query_row(
        &format!("SELECT value FROM {table} WHERE {id}=? AND key=?"),
        params![owner, key],
        |r| r.get(0),
    )
    .optional()?)
}
fn put(c: &Connection, p: Profile, key: &str, v: &Value) -> Result<()> {
    let (table, id, owner) = storage(p, key);
    let s = v
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string());
    c.execute(&format!("INSERT INTO {table}({id},key,value) VALUES(?,?,?) ON CONFLICT({id},key) DO UPDATE SET value=excluded.value"),params![owner,key,s])?;
    Ok(())
}
fn image_dir(dir: &Path, id: i64) -> PathBuf {
    dir.join("uploads").join(format!("u{id}"))
}
pub fn image_path(dir: &Path, id: i64, name: &str) -> Result<PathBuf> {
    let leaf = name.strip_prefix(&format!("u{id}/")).unwrap_or(name);
    if leaf.is_empty()
        || leaf.contains(['/', '\\', ':'])
        || leaf.contains("..")
        || mime(leaf).is_none()
    {
        return Err("Ungültiger Bildname".into());
    }
    Ok(image_dir(dir, id).join(leaf))
}
pub fn mime(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}
pub fn decode_name(s: &str) -> Result<String> {
    Ok(percent_encoding::percent_decode_str(s)
        .decode_utf8()?
        .to_string())
}
// The JPG is the gallery entry and the reduced-motion poster. Publish it last so
// readers never select a wallpaper before the matching animation is available.
fn import_wallpaper(folder: &Path, stem: &str, bytes: &[u8]) -> Result<()> {
    let staging = tempfile::tempdir_in(folder)?;
    fs::write(staging.path().join("input.mp4"), bytes)?;
    let args: Vec<&str> = serde_json::from_str(include_str!(
        "../../backend/src/services/wallpaper-ffmpeg.json"
    ))?;
    let mut ffmpeg = std::process::Command::new("ffmpeg");
    // Use the host tool with its own libraries, not the AppImage's private GTK runtime.
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPDIR").is_some() {
        ffmpeg.env_remove("LD_LIBRARY_PATH");
    }
    let status = ffmpeg
        .current_dir(staging.path())
        .args(args)
        .status()
        .map_err(|e| format!("FFmpeg wird für den MP4-Import benötigt: {e}"))?;
    let motion = staging.path().join("motion.webp");
    let poster = staging.path().join("poster.jpg");
    if !status.success() || !poster.is_file() || !motion.is_file() {
        return Err("Die MP4-Datei enthält kein lesbares Video.".into());
    }
    let published = folder.join(format!("{stem}.live.webp"));
    fs::rename(motion, &published)?;
    if let Err(e) = fs::rename(poster, folder.join(format!("{stem}.live.jpg"))) {
        fs::remove_file(published)?;
        return Err(e.into());
    }
    Ok(())
}

pub fn handle(
    dir: &Path,
    c: &Connection,
    p: Profile,
    method: &str,
    path: &str,
    b: &Value,
) -> Result<Value> {
    let dir_images = image_dir(dir, p.id);
    fs::create_dir_all(&dir_images)?;
    if path.is_empty() && method == "GET" {
        let mut out = json!({"dataRefreshMs":std::env::var("DASHBO_DATA_REFRESH_MS").ok().and_then(|v|v.parse::<u64>().ok()).unwrap_or(60000)});
        for &(_, _, key, field, default) in FIELDS {
            out[field] = match get(c, p, key)? {
                Some(text) if !text.is_empty() => {
                    if [
                        "weatherLocation",
                        "background",
                        "backgroundAnimationMotif",
                        "newsLinkTarget",
                        "clockStyle",
                    ]
                    .contains(&field)
                    {
                        json!(text)
                    } else {
                        serde_json::from_str(&text).unwrap_or(serde_json::from_str(default)?)
                    }
                }
                _ => serde_json::from_str(default)?,
            };
        }
        let dismissed = get(c, p, "planner.recurringSuggestions.dismissed")?.unwrap_or_default();
        out["recurringSuggestionsDismissed"] =
            serde_json::from_str(&dismissed).unwrap_or(json!([]));
        out["dismissedSuggestions"] = out["recurringSuggestionsDismissed"].clone();
        let mut images = Vec::new();
        for f in fs::read_dir(dir_images)? {
            let f = f?;
            let n = f.file_name().to_string_lossy().to_string();
            if f.file_type()?.is_file() && mime(&n).is_some() && !n.ends_with(".live.webp") {
                images.push(format!("u{}/{n}", p.id));
            }
        }
        images.sort();
        out["images"] = json!(images);
        out["todoListName"] = out["todoListNames"][0].clone();
        out["backgroundUrl"] = out["background"]
            .as_str()
            .map(|n| json!(format!("/media/{n}")))
            .unwrap_or(Value::Null);
        return Ok(out);
    }
    if path == "background/upload" && method == "POST" {
        let data = required(b, "data")?;
        if data.len() > 32 * 1024 * 1024 {
            return Err("Datei ist zu groß".into());
        }
        let bytes = STANDARD.decode(data)?;
        let video = b["filename"]
            .as_str()
            .is_some_and(|name| name.to_ascii_lowercase().ends_with(".mp4"));
        let ext = if video {
            if bytes.get(4..8) != Some(b"ftyp") {
                return Err("Ungültige MP4-Datei.".into());
            }
            "live.jpg"
        } else if bytes.starts_with(&[255, 216, 255]) {
            "jpg"
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "webp"
        } else {
            return Err("JPEG, PNG, WebP oder MP4 erforderlich".into());
        };
        let stem = uuid::Uuid::new_v4().to_string();
        let name = format!("u{}/{stem}.{ext}", p.id);
        let path = image_path(dir, p.id, &name)?;
        if video {
            import_wallpaper(&dir_images, &stem, &bytes)?;
        } else {
            fs::write(&path, bytes)?;
        }
        if let Err(e) = put(c, p, "background", &json!(name)) {
            if video {
                fs::remove_file(path.with_extension("webp"))?;
            }
            fs::remove_file(path)?;
            return Err(e);
        }
        return Ok(json!({"filename":name,"url":format!("/media/{name}")}));
    }
    if method == "DELETE" && path.starts_with("background/") {
        let name = decode_name(&path["background/".len()..])?;
        let file = image_path(dir, p.id, &name)?;
        let tx = c.unchecked_transaction()?;
        if get(&tx, p, "background")?.as_deref() == Some(&name) {
            put(&tx, p, "background", &json!(""))?;
        }
        if let Some(raw) = get(&tx, p, "background.rotateImages")? {
            let mut items: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
            items.retain(|v| v != &name);
            put(&tx, p, "background.rotateImages", &json!(items))?;
        }
        if name.ends_with(".live.jpg") && file.with_extension("webp").is_file() {
            fs::remove_file(file.with_extension("webp"))?;
        }
        if file.exists() {
            fs::remove_file(file)?;
        }
        tx.commit()?;
        return Ok(json!({"ok":true}));
    }
    if method != "POST" {
        return Err("Einstellung unbekannt".into());
    }
    let tx = c.unchecked_transaction()?;
    if path == "recurring-suggestions/dismiss" {
        let key = required(b, "key")?;
        let mut list: Vec<String> = serde_json::from_str(
            &get(&tx, p, "planner.recurringSuggestions.dismissed")?.unwrap_or_default(),
        )
        .unwrap_or_default();
        if !list.iter().any(|k| k == key) {
            list.push(key.into());
        }
        put(
            &tx,
            p,
            "planner.recurringSuggestions.dismissed",
            &json!(list),
        )?;
    } else {
        let mut changed = false;
        for &(route, input, key, _, _) in FIELDS {
            if route != path {
                continue;
            }
            if let Some(v) = b.get(input) {
                if key == "background.livingFieldAppearance" {
                    if let Some(speed) = v.get("speed") {
                        if !speed.as_f64().is_some_and(|n| (0.25..=4.0).contains(&n)) {
                            return Err(
                                "Ungültige Animationsgeschwindigkeit für Living Field.".into()
                            );
                        }
                    }
                    let color = |value: &Value| {
                        value.as_str().is_some_and(|s| {
                            s.len() == 7
                                && s.starts_with('#')
                                && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
                        })
                    };
                    if !v["overlay"].is_boolean()
                        || !v["opacity"].as_u64().is_some_and(|n| n <= 100)
                        || !color(&v["base"])
                        || !v["colors"]
                            .as_array()
                            .is_some_and(|a| a.len() == 6 && a.iter().all(color))
                    {
                        return Err("Ungültige Farben oder Deckkraft für Living Field.".into());
                    }
                }
                if key == "background.livingField" && !v.is_boolean() {
                    return Err("Für Living Field muss ein Schaltzustand angegeben werden.".into());
                }
                if key == "background.alpineClouds" && !v.is_boolean() {
                    return Err("Für Alpenwolken muss ein Schaltzustand angegeben werden.".into());
                }
                if key == "background.animationMotif"
                    && !matches!(
                        v.as_str(),
                        Some(
                            "alpenwolken"
                                | "morgennebel"
                                | "bahnuebergang"
                                | "waldnebel"
                                | "wasserfall"
                        )
                    )
                {
                    return Err("Unbekanntes Hintergrundmotiv.".into());
                }
                if storage(p, key).0 == "calendar_settings" && !p.admin {
                    return Err("Adminrechte erforderlich".into());
                }
                if key == "background"
                    && !image_path(dir, p.id, v.as_str().unwrap_or(""))?.is_file()
                {
                    return Err("Bild fehlt".into());
                }
                put(&tx, p, key, v)?;
                changed = true;
            }
        }
        if !changed {
            return Err("Einstellung unbekannt".into());
        }
    }
    tx.commit()?;
    Ok(json!({"ok":true}))
}
