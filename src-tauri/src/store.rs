use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{error::Error, path::Path, time::Duration};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
pub fn required<'a>(body: &'a Value, key: &str) -> Result<&'a str> {
    body[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{key} fehlt").into())
}
pub fn connect(dir: &Path) -> Result<Connection> {
    let c = Connection::open(dir.join("dashbo.sqlite3"))?;
    c.busy_timeout(Duration::from_secs(8))?;
    c.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(c)
}
pub fn initialize(dir: &Path) -> Result<()> {
    let mut directory = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        directory.mode(0o700);
    }
    directory.recursive(true).create(dir)?;
    let mut c = connect(dir)?;
    c.execute_batch("PRAGMA journal_mode=WAL;
      CREATE TABLE IF NOT EXISTS calendars(id INTEGER PRIMARY KEY,name TEXT);
      CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY AUTOINCREMENT,email TEXT NOT NULL COLLATE NOCASE UNIQUE,name TEXT NOT NULL,password_hash TEXT,calendar_id INTEGER NOT NULL REFERENCES calendars(id),role TEXT NOT NULL,is_admin INTEGER NOT NULL,super_admin INTEGER NOT NULL DEFAULT 0);
      CREATE TABLE IF NOT EXISTS sessions(digest TEXT PRIMARY KEY,user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, expires INTEGER NOT NULL);
      CREATE TABLE IF NOT EXISTS user_settings(user_id INTEGER NOT NULL REFERENCES users(id),key TEXT NOT NULL,value TEXT NOT NULL,PRIMARY KEY(user_id,key));
      CREATE TABLE IF NOT EXISTS calendar_settings(calendar_id INTEGER NOT NULL REFERENCES calendars(id),key TEXT NOT NULL,value TEXT NOT NULL,PRIMARY KEY(calendar_id,key));
      CREATE TABLE IF NOT EXISTS cache(user_id INTEGER NOT NULL,key TEXT NOT NULL,value TEXT NOT NULL,updated INTEGER NOT NULL,PRIMARY KEY(user_id,key));
      CREATE TABLE IF NOT EXISTS scribbles(id INTEGER PRIMARY KEY,calendar_id INTEGER NOT NULL REFERENCES calendars(id),user_id INTEGER NOT NULL REFERENCES users(id),image_data TEXT NOT NULL,author_name TEXT,created_at TEXT NOT NULL,expires_at TEXT,pinned INTEGER NOT NULL DEFAULT 0);")?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('scribbles') WHERE name='note_text')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute_batch("ALTER TABLE scribbles ADD COLUMN note_text TEXT")?;
    }
    tx.commit()?;
    for table in ["tags", "persons"] {
        c.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {table}(id INTEGER PRIMARY KEY,calendar_id INTEGER NOT NULL REFERENCES calendars(id),name TEXT NOT NULL,color TEXT NOT NULL,sort_order INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,updated_at TEXT NOT NULL);"))?;
    }
    crate::calendar::initialize(&c)?;
    crate::tasks::initialize(&c)?;
    crate::wakeword::initialize(&c)?;
    Ok(())
}
#[derive(Clone, Copy)]
pub struct Profile {
    pub id: i64,
    pub calendar: i64,
    pub admin: bool,
    pub super_admin: bool,
}
pub(crate) fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}
pub fn authorize(c: &Connection, token: &str) -> Result<Profile> {
    Ok(c.query_row("SELECT u.id,u.calendar_id,u.is_admin,u.super_admin FROM users u JOIN sessions s ON s.user_id=u.id WHERE s.digest=? AND s.expires>unixepoch()",[digest(token)],|r|Ok(Profile{id:r.get(0)?,calendar:r.get(1)?,admin:r.get(2)?,super_admin:r.get(3)?})).optional()?.ok_or("Bitte anmelden.")?)
}
fn user(r: &Row) -> rusqlite::Result<Value> {
    Ok(
        json!({"id":r.get::<_,i64>(0)?,"email":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"calendarId":r.get::<_,i64>(3)?,"role":r.get::<_,String>(4)?,"isAdmin":r.get::<_,bool>(5)?,"isSuperAdmin":r.get::<_,bool>(6)?,"emailVerified":true}),
    )
}
const USERS: &str = "SELECT id,email,name,calendar_id,role,is_admin,super_admin FROM users";
pub fn me(c: &Connection, id: i64) -> Result<Value> {
    Ok(c.query_row(&format!("{USERS} WHERE id=?"), [id], user)?)
}
pub fn add_user(c: &Connection, b: &Value, owner: Option<Profile>) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    if let Some(p) = owner {
        if !p.admin {
            return Err("Adminrechte erforderlich".into());
        }
    } else if !first_run(&tx)? {
        return Err("Es gibt bereits ein lokales Profil.".into());
    }
    let email = required(b, "email")?.to_lowercase();
    let name = required(b, "name")?;
    let password = b["password"].as_str().unwrap_or("");
    if !email.contains('@') || password.len() < 6 || password.len() > 72 {
        return Err("E-Mail oder Passwort ungültig (6–72 Bytes).".into());
    }
    let new_family = owner.is_none() || b["isAdmin"] == true;
    if new_family && owner.is_some_and(|p| !p.super_admin) {
        return Err("Hauptadmin erforderlich".into());
    }
    let calendar = if new_family {
        tx.execute("INSERT INTO calendars(name) VALUES(?)", [name])?;
        tx.last_insert_rowid()
    } else {
        owner.unwrap().calendar
    };
    let hash = bcrypt::hash(password, bcrypt::DEFAULT_COST)?;
    tx.execute("INSERT INTO users(email,name,password_hash,calendar_id,role,is_admin,super_admin) VALUES(?,?,?,?,?,?,?)",params![email,name,hash,calendar,if new_family{"admin"}else{"member"},new_family,owner.is_none()])?;
    let id = tx.last_insert_rowid();
    let result = if owner.is_none() {
        session(&tx, id)?
    } else {
        me(&tx, id)?
    };
    tx.commit()?;
    Ok(result)
}
pub fn first_run(c: &Connection) -> Result<bool> {
    Ok(c.query_row("SELECT NOT EXISTS(SELECT 1 FROM users)", [], |r| r.get(0))?)
}
fn session(c: &Connection, id: i64) -> Result<Value> {
    let token =
        uuid::Uuid::new_v4().simple().to_string() + &uuid::Uuid::new_v4().simple().to_string();
    c.execute("DELETE FROM sessions WHERE expires<=unixepoch()", [])?;
    c.execute(
        "INSERT INTO sessions VALUES(?,?,unixepoch()+2592000)",
        params![digest(&token), id],
    )?;
    Ok(json!({"token":token,"user":me(c,id)?}))
}
pub fn login(c: &Connection, b: &Value) -> Result<Value> {
    let ident = required(b, "email")?;
    let found=c.query_row("SELECT id,password_hash FROM users WHERE (email=?1 OR name=?1 COLLATE NOCASE) AND password_hash IS NOT NULL ORDER BY email=?1 DESC LIMIT 1",[ident],|r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).optional()?;
    if let Some((id, hash)) = found {
        if bcrypt::verify(b["password"].as_str().unwrap_or(""), &hash)? {
            return session(c, id);
        }
    }
    Err("Anmeldung fehlgeschlagen".into())
}
pub fn logout(c: &Connection, token: &str) -> Result<Value> {
    c.execute("DELETE FROM sessions WHERE digest=?", [digest(token)])?;
    Ok(json!({"ok":true}))
}
pub fn roster(c: &Connection, p: Profile) -> Result<Value> {
    let mut q = c.prepare(&format!("{USERS} WHERE calendar_id=? ORDER BY name,id"))?;
    let users = q
        .query_map([p.calendar], user)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(users))
}
pub fn labels(
    c: &Connection,
    p: Profile,
    table: &str,
    id: Option<&str>,
    method: &str,
    b: &Value,
) -> Result<Value> {
    if !["tags", "persons"].contains(&table) {
        return Err("Unbekannte Tabelle".into());
    }
    let cols = "id,name,color,sort_order,created_at,updated_at";
    let dto = |r: &Row| -> rusqlite::Result<Value> {
        Ok(
            json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"color":r.get::<_,String>(2)?,"sortOrder":r.get::<_,i64>(3)?,"createdAt":r.get::<_,String>(4)?,"updatedAt":r.get::<_,String>(5)?}),
        )
    };
    let id = id.map(str::parse::<i64>).transpose()?;
    match(method,id){
        ("GET",None)=>{let mut q=c.prepare(&format!("SELECT {cols} FROM {table} WHERE calendar_id=? ORDER BY sort_order,name"))?;let list=q.query_map([p.calendar],dto)?.collect::<rusqlite::Result<Vec<_>>>()?;Ok(json!(list))}
        ("POST",None)=>{let t=now();Ok(c.query_row(&format!("INSERT INTO {table}(calendar_id,name,color,sort_order,created_at,updated_at) VALUES(?,?,?,?,?,?) RETURNING {cols}"),params![p.calendar,required(b,"name")?,required(b,"color")?,b["sortOrder"].as_i64().unwrap_or(0),t,t],dto)?)}
        ("PUT",Some(id))=>Ok(c.query_row(&format!("UPDATE {table} SET name=coalesce(?,name),color=coalesce(?,color),sort_order=coalesce(?,sort_order),updated_at=? WHERE id=? AND calendar_id=? RETURNING {cols}"),params![b["name"].as_str(),b["color"].as_str(),b["sortOrder"].as_i64(),now(),id,p.calendar],dto)?),
        ("DELETE",Some(id))=>{c.execute(&format!("DELETE FROM {table} WHERE id=? AND calendar_id=?"),params![id,p.calendar])?;Ok(Value::Null)}
        _=>Err("Ungültiger Aufruf".into())
    }
}
pub fn scribbles(
    c: &Connection,
    p: Profile,
    parts: &[&str],
    method: &str,
    b: &Value,
) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let cols = "id,user_id,image_data,author_name,created_at,expires_at,pinned,note_text";
    let dto = |r: &Row| -> rusqlite::Result<Value> {
        Ok(
            json!({"id":r.get::<_,i64>(0)?,"userId":r.get::<_,i64>(1)?,"imageData":r.get::<_,String>(2)?,"authorName":r.get::<_,Option<String>>(3)?,"createdAt":r.get::<_,String>(4)?,"expiresAt":r.get::<_,Option<String>>(5)?,"pinned":r.get::<_,bool>(6)?,"text":r.get::<_,Option<String>>(7)?}),
        )
    };
    tx.execute(
        "DELETE FROM scribbles WHERE calendar_id=? AND julianday(expires_at)<julianday('now')",
        [p.calendar],
    )?;
    let result = match (method, parts) {
        ("GET", []) => {
            let mut q=tx.prepare(&format!("SELECT {cols} FROM scribbles WHERE calendar_id=? ORDER BY pinned DESC,created_at DESC LIMIT 10"))?;
            let rows = q
                .query_map([p.calendar], dto)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            json!({"scribbles":rows,"maxScribbles":10})
        }
        ("POST", []) => {
            let (img, text) = if b.get("text").is_some() {
                let text = required(b, "text")?;
                if b.get("imageData").is_some() || text.len() > 2 * 1024 * 1024 {
                    return Err("Ungültige Textnotiz.".into());
                }
                ("", Some(text))
            } else {
                let img = required(b, "imageData")?;
                if !img.starts_with("data:image/") || img.len() > 2 * 1024 * 1024 {
                    return Err("Ungültiges Bild".into());
                }
                (img, None)
            };
            let count: i64 = tx.query_row(
                "SELECT count(*) FROM scribbles WHERE calendar_id=?",
                [p.calendar],
                |r| r.get(0),
            )?;
            if count>=10 && tx.execute("DELETE FROM scribbles WHERE id=(SELECT id FROM scribbles WHERE calendar_id=? AND pinned=0 ORDER BY created_at,id LIMIT 1)",[p.calendar])?==0{return Err("Alle zehn Notizen sind angeheftet.".into());}
            let expires = b["expiresInDays"].as_i64().map(|n| {
                (chrono::Utc::now() + chrono::Duration::days(n.clamp(1, 30))).to_rfc3339()
            });
            let item=tx.query_row(&format!("INSERT INTO scribbles(calendar_id,user_id,image_data,note_text,author_name,created_at,expires_at) VALUES(?,?,?,?,?,?,?) RETURNING {cols}"),params![p.calendar,p.id,img,text,b["authorName"].as_str(),now(),expires],dto)?;
            json!({"scribble":item})
        }
        ("PATCH", [id, "pin"]) => {
            tx.execute(
                "UPDATE scribbles SET pinned=? WHERE calendar_id=? AND id=?",
                params![b["pinned"].as_bool().ok_or("pinned fehlt")?, p.calendar, id],
            )?;
            json!({"ok":true})
        }
        ("DELETE", [id]) => {
            tx.execute(
                "DELETE FROM scribbles WHERE calendar_id=? AND id=?",
                params![p.calendar, id],
            )?;
            json!({"ok":true})
        }
        _ => return Err("Ungültiger Aufruf".into()),
    };
    tx.commit()?;
    Ok(result)
}

pub fn manage_member(
    c: &Connection,
    dir: &Path,
    p: Profile,
    id: i64,
    password: Option<&str>,
) -> Result<Value> {
    if !p.admin {
        return Err("Adminrechte erforderlich".into());
    }
    let tx = c.unchecked_transaction()?;
    let (admin, super_admin): (bool, bool) = tx.query_row(
        "SELECT is_admin,super_admin FROM users WHERE id=? AND calendar_id=?",
        params![id, p.calendar],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if id != p.id && (super_admin || (admin && !p.super_admin)) {
        return Err("Profil ist geschützt".into());
    }
    if let Some(password) = password {
        if !(6..=72).contains(&password.len()) {
            return Err("Passwort benötigt 6–72 Bytes".into());
        }
        tx.execute(
            "UPDATE users SET password_hash=? WHERE id=?",
            params![bcrypt::hash(password, bcrypt::DEFAULT_COST)?, id],
        )?;
        tx.execute("DELETE FROM sessions WHERE user_id=?", [id])?;
    } else {
        if id == p.id || admin {
            return Err("Dieses Adminprofil kann nicht gelöscht werden.".into());
        }
        let mut keys: Vec<(&str, String)> = Vec::new();
        if let Some(key) = crate::voice::credential_id(&tx, id)? {
            keys.push((crate::voice::SERVICE, key));
        }
        if let Some(key) = tx
            .query_row(
                "SELECT credential FROM task_project WHERE profile=?",
                [id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
        {
            keys.push(("Dashbohub.SuperProductivity", key));
        }
        {
            let mut q =
                tx.prepare("SELECT secret_key FROM desktop_calendar_accounts WHERE user_id=?")?;
            for k in q.query_map([id], |r| r.get::<_, String>(0))? {
                keys.push(("Dashbohub Kalender", k?));
            }
        }
        for (table, col) in [
            ("user_settings", "user_id"),
            ("cache", "user_id"),
            ("scribbles", "user_id"),
            ("task_drafts", "profile"),
            ("task_project", "profile"),
            ("dashbo_todos", "user_id"),
        ] {
            tx.execute(&format!("DELETE FROM {table} WHERE {col}=?"), [id])?;
        }
        tx.execute("DELETE FROM users WHERE id=?", [id])?;
        tx.commit()?;
        for (service, key) in keys {
            if let Ok(entry) = keyring::Entry::new(service, &key) {
                let _ = entry.delete_credential();
            }
        }
        let media = dir.join("uploads").join(format!("u{id}"));
        if media.is_dir() {
            std::fs::remove_dir_all(media)?;
        }
        return Ok(json!({"ok":true}));
    }
    tx.commit()?;
    Ok(json!({"ok":true}))
}
