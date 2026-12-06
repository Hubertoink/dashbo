// Browse the local library without starting the player. Muso still resolves the
// selected release ID for playback. Artwork is read only for visible sleeves.
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Album {
    album_id: String,
    album: String,
    artist: String,
    cover_file: Option<String>,
    genre: Option<String>,
    first_seen: i64,
}

#[derive(Default, Serialize)]
pub(crate) struct Catalog {
    albums: Vec<Album>,
    genres: Vec<String>,
}

fn thumbnail(dir: &Path, filename: &str) -> Option<String> {
    let name = Path::new(filename);
    if name.file_name()?.to_str()? != filename || name.extension()?.to_str()? != "jpg" {
        return None;
    }
    let mut bytes = Vec::new();
    const LIMIT: u64 = 512 * 1024;
    File::open(dir.join("thumb").join(name))
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > LIMIT as usize || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}

fn genre_key(tag: &str) -> String {
    tag.to_lowercase()
        .replace('&', " and ")
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn catalog(db: &Connection) -> rusqlite::Result<Catalog> {
    let has_table = |name: &str| {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )
    };
    let mut parents = HashMap::new();
    let mut tags = HashMap::new();
    let mut overrides = HashMap::new();
    let mut genres = Vec::new();
    if has_table("genres")? {
        let mut stmt = db.prepare("SELECT name,parent FROM genres ORDER BY pos,name")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            if let Some(parent) = row.get::<_, Option<String>>(1)? {
                parents.insert(name, parent);
            } else {
                genres.push(name);
            }
        }
        let pairs = |sql: &str| -> rusqlite::Result<HashMap<String, String>> {
            db.prepare(sql)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        };
        tags = pairs("SELECT tag,genre FROM genre_map")?;
        overrides = pairs("SELECT album_id,genre FROM album_genre")?;
    }
    let mut arrivals = HashMap::new();
    if has_table("album_arrivals")? {
        arrivals = db
            .prepare("SELECT id,first_seen FROM album_arrivals")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
    }
    let mut query = db.prepare("SELECT a.id,a.title,a.artist,a.genre,
        CASE WHEN a.has_art=1 OR s.has_art=1 THEN
          COALESCE(a.cover_file,s.cover_file,CASE WHEN s.has_art=1 THEN s.id END || '.jpg',a.id || '.jpg') END
        FROM albums a LEFT JOIN albums s ON s.id=a.art_source
        WHERE a.id NOT IN (SELECT t.album_id FROM release_tracks r JOIN tracks t ON t.path=r.path)
        ORDER BY a.sort_key,a.id")?;
    let albums = query
        .query_map([], |row| {
            let album_id: String = row.get(0)?;
            let tag: Option<String> = row.get(3)?;
            let raw = tag.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let genre = overrides
                .get(&album_id)
                .map(String::as_str)
                .or_else(|| {
                    raw.and_then(|t| tags.get(&genre_key(t)))
                        .map(String::as_str)
                })
                .or_else(|| if genres.is_empty() { raw } else { None });
            Ok(Album {
                genre: genre.map(|g| parents.get(g).map(String::as_str).unwrap_or(g).to_owned()),
                first_seen: arrivals.get(&album_id).copied().unwrap_or(0),
                album_id,
                album: row.get(1)?,
                artist: row.get(2)?,
                cover_file: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Catalog { albums, genres })
}

fn music_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .data_dir()
        .map(|dir| dir.join("app.muso.player"))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn muso_albums(app: tauri::AppHandle) -> Result<Catalog, String> {
    let path = music_dir(&app)?.join("muso.db");
    tauri::async_runtime::spawn_blocking(move || {
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Catalog::default());
        }
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| e.to_string())?;
        catalog(&db).map_err(|_| "Die Muso-Bibliothek konnte nicht gelesen werden.".to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn muso_thumbnail(
    app: tauri::AppHandle,
    filename: String,
) -> Result<Option<String>, String> {
    let dir = music_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || thumbnail(&dir, &filename))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_complete_releases_inherited_art_and_saved_genres() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE albums(id TEXT PRIMARY KEY,title TEXT,artist TEXT,genre TEXT,has_art INTEGER,cover_file TEXT,art_source TEXT,sort_key TEXT);
            CREATE TABLE release_tracks(path TEXT,release_id TEXT);
            CREATE TABLE tracks(path TEXT,album_id TEXT);
            INSERT INTO albums VALUES ('member','Teil','Ärztin',NULL,1,NULL,NULL,'0'),('group','Platte','Ärztin','Drum & Bass',0,NULL,'member','0');
            INSERT INTO tracks VALUES ('track','member');
            INSERT INTO release_tracks VALUES ('track','group');").unwrap();
        let old = catalog(&db).unwrap();
        assert_eq!(old.albums.len(), 1);
        assert_eq!(old.albums[0].genre.as_deref(), Some("Drum & Bass"));
        assert_eq!(old.albums[0].cover_file.as_deref(), Some("member.jpg"));
        db.execute_batch(
            "CREATE TABLE genres(name TEXT,parent TEXT,pos INTEGER);
            INSERT INTO genres VALUES('Electronic',NULL,1),('Jungle','Electronic',2);
            CREATE TABLE genre_map(tag TEXT,genre TEXT);
            INSERT INTO genre_map VALUES('drum and bass','Jungle');
            CREATE TABLE album_genre(album_id TEXT,genre TEXT);
            CREATE TABLE album_arrivals(id TEXT,first_seen INTEGER);
            INSERT INTO album_arrivals VALUES('group',100);",
        )
        .unwrap();
        let current = catalog(&db).unwrap();
        assert_eq!(current.genres, ["Electronic"]);
        assert_eq!(current.albums[0].genre.as_deref(), Some("Electronic"));
        assert_eq!(current.albums[0].first_seen, 100);
        db.execute("INSERT INTO album_genre VALUES('group','Ambient')", [])
            .unwrap();
        assert_eq!(
            catalog(&db).unwrap().albums[0].genre.as_deref(),
            Some("Ambient")
        );
    }
}
