use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use reqwest::blocking::Client;
use reqwest::{Method, Url};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::time::Duration;

#[cfg(test)]
#[path = "tasks/tests.rs"]
mod tests;

const LOCAL: i64 = -1;
const SUPER: i64 = -2;
const API: &str = "http://127.0.0.1:3876/";
type TaskResult<T> = Result<T, String>;
fn message(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn initialize(db: &Connection) -> TaskResult<()> {
    db.execute_batch("
        CREATE TABLE IF NOT EXISTS dashbo_todos (
            id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, list_name TEXT NOT NULL DEFAULT 'Dashbo',
            title TEXT NOT NULL, description TEXT, start_at TEXT, due_at TEXT,
            completed INTEGER NOT NULL DEFAULT 0, completed_at TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS dashbo_todos_user ON dashbo_todos(user_id);
        CREATE TABLE IF NOT EXISTS task_project (
            profile INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, project TEXT NOT NULL, label TEXT NOT NULL,
            calendar_id INTEGER NOT NULL, credential TEXT, snapshot TEXT, fetched_at TEXT
        );
        CREATE TABLE IF NOT EXISTS task_drafts (
            id INTEGER PRIMARY KEY, profile INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, project TEXT NOT NULL,
            payload TEXT NOT NULL, uncertain INTEGER NOT NULL DEFAULT 0,
            revision INTEGER NOT NULL DEFAULT 0, send_started INTEGER
        );
        CREATE TRIGGER IF NOT EXISTS task_project_family BEFORE INSERT ON task_project
        WHEN EXISTS (SELECT 1 FROM task_project WHERE project=NEW.project AND calendar_id<>NEW.calendar_id)
        BEGIN SELECT RAISE(ABORT,'Dieses Projekt ist bereits für einen anderen Familienkalender freigegeben.'); END;
    ").map_err(message)
}

struct Project {
    id: String,
    label: String,
    credential: Option<String>,
}

fn project(db: &Connection, profile: i64) -> TaskResult<Option<Project>> {
    db.query_row("SELECT project,label,credential FROM task_project JOIN users ON users.id=profile AND users.calendar_id=task_project.calendar_id WHERE profile=?1", [profile], |r|
        Ok(Project { id:r.get(0)?, label:r.get(1)?, credential:r.get(2)? })
    ).optional().map_err(message)
}

fn entry(id: &str) -> TaskResult<keyring::Entry> {
    keyring::Entry::new("Dashbohub.SuperProductivity", id).map_err(message)
}

struct Remote {
    client: Client,
    base: Url,
    token: Option<String>,
}

impl Remote {
    fn new(base: &str, token: Option<String>) -> TaskResult<Self> {
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(message)?;
        Ok(Self {
            client,
            base: Url::parse(base).map_err(message)?,
            token,
        })
    }

    fn for_project(base: &str, p: &Project) -> TaskResult<Self> {
        let token = p
            .credential
            .as_deref()
            .map(|id| {
                entry(id)?.get_password().map_err(|_| {
                    "Zugriffsschlüssel fehlt. Bitte Super Productivity erneut verbinden."
                        .to_string()
                })
            })
            .transpose()?;
        Self::new(base, token)
    }

    fn request(
        &self,
        method: Method,
        parts: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> TaskResult<Value> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| "Ungültige lokale Adresse")?
            .clear()
            .extend(parts.iter().copied());
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query.iter().copied());
        }
        let mut req = self.client.request(method, url);
        if let Some(token) = &self.token {
            req = req.bearer_auth(token);
        }
        if let Some(body) = body {
            req = req.json(body);
        }
        let response = req.send().map_err(|_| "Super Productivity ist nicht erreichbar. App starten und lokale REST-API aktivieren.".to_string())?;
        let status = response.status();
        if status.as_u16() == 401 {
            return Err("Super Productivity verlangt einen gültigen Zugriffsschlüssel.".into());
        }
        let envelope: Value = response.json().map_err(|_| {
            format!(
                "Ungültige Antwort von Super Productivity (HTTP {}).",
                status.as_u16()
            )
        })?;
        if !status.is_success() || envelope["ok"] != true {
            return Err(format!(
                "Super Productivity (HTTP {}): {}",
                status.as_u16(),
                envelope["error"]["message"]
                    .as_str()
                    .unwrap_or("Anfrage fehlgeschlagen")
            ));
        }
        envelope
            .get("data")
            .cloned()
            .ok_or_else(|| "Super Productivity lieferte keine Daten.".into())
    }

    fn projects(&self) -> TaskResult<Vec<Value>> {
        let data = self.request(Method::GET, &["projects"], &[], None)?;
        let list = data.as_array().ok_or("Ungültige Projektliste.")?;
        Ok(list
            .iter()
            .filter(|p| p["isArchived"] != true)
            .filter_map(|p| Some(json!({"id": p["id"].as_str()?, "name":p["title"].as_str()?})))
            .collect())
    }

    fn tasks(&self, p: &Project, source: &str) -> TaskResult<Vec<Value>> {
        let data = self.request(
            Method::GET,
            &["tasks"],
            &[
                ("projectId", &p.id),
                ("includeDone", "true"),
                ("source", source),
            ],
            None,
        )?;
        data.as_array()
            .ok_or_else(|| "Ungültige Aufgabenliste.".to_string())?
            .iter()
            .filter(|t| t["projectId"].as_str() == Some(p.id.as_str()))
            .map(|t| to_item(t, p))
            .collect()
    }
}

fn required<'a>(body: &'a Value, field: &str) -> TaskResult<&'a str> {
    body[field]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Das Feld „{field}“ fehlt."))
}

fn day(input: &str) -> TaskResult<NaiveDate> {
    if let Ok(date) = NaiveDate::parse_from_str(input, "%Y-%m-%d") {
        return Ok(date);
    }
    DateTime::parse_from_rfc3339(input)
        .map(|d| d.with_timezone(&Local).date_naive())
        .map_err(|_| "Ungültiges Aufgabendatum.".into())
}

fn iso(ms: &Value) -> Option<String> {
    Utc.timestamp_millis_opt(ms.as_i64()?)
        .single()
        .map(|d| d.to_rfc3339())
}

fn task_date(t: &Value, day_key: &str, time_key: &str) -> Option<String> {
    iso(&t[time_key]).or_else(|| {
        let noon = day(t[day_key].as_str()?).ok()?.and_hms_opt(12, 0, 0)?;
        Local
            .from_local_datetime(&noon)
            .earliest()
            .map(|d| d.to_rfc3339())
    })
}

fn to_item(t: &Value, p: &Project) -> TaskResult<Value> {
    let done = t["isDone"].as_bool().unwrap_or(false);
    Ok(json!({
        "connectionId":SUPER, "connectionLabel":p.label, "color":"sky", "listId":p.id,
        "taskId":required(t,"id")?, "title":required(t,"title")?, "bodyPreview":t["notes"], "completed":done,
        "status":if done {"completed"} else {"notStarted"},
        "startAt":task_date(t,"dueDay","dueWithTime"), "dueAt":task_date(t,"deadlineDay","deadlineWithTime"),
        "completedAt":iso(&t["doneOn"]), "updatedAt":iso(&t["modified"])
    }))
}

fn local_items(db: &Connection, profile: i64) -> TaskResult<Vec<Value>> {
    let mut q = db.prepare("SELECT id,list_name,title,description,start_at,due_at,completed,completed_at,updated_at
                             FROM dashbo_todos WHERE user_id=?1").map_err(message)?;
    let rows = q.query_map([profile], |r| {
        let id:i64 = r.get(0)?;
        let name:String = r.get(1)?;
        let done:bool = r.get(6)?;
        Ok(json!({"connectionId":LOCAL, "connectionLabel":"Dashbo", "color":"emerald",
            "listId":format!("dashbo:{name}"),"taskId":id.to_string(),"title":r.get::<_,String>(2)?,
            "bodyPreview":r.get::<_,Option<String>>(3)?,"startAt":r.get::<_,Option<String>>(4)?,
            "dueAt":r.get::<_,Option<String>>(5)?,"completed":done,"status":if done {"completed"} else {"notStarted"},
            "completedAt":r.get::<_,Option<String>>(7)?,"updatedAt":r.get::<_,Option<String>>(8)?}))
    }).map_err(message)?;
    rows.collect::<Result<_, _>>().map_err(message)
}

fn configured_lists(db: &Connection, profile: i64) -> TaskResult<Vec<String>> {
    let setting: Option<String> = db
        .query_row(
            "SELECT value FROM user_settings WHERE user_id=?1 AND key='todo.listNames'",
            [profile],
            |r| r.get(0),
        )
        .optional()
        .map_err(message)?;
    let mut names: Vec<String> = setting
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    names.retain(|n| !n.trim().is_empty());
    Ok(names)
}

fn preferred_source(db: &Connection, profile: i64) -> TaskResult<i64> {
    let setting: Option<String> = db
        .query_row(
            "SELECT value FROM user_settings WHERE user_id=?1 AND key='todo.defaultConnectionId'",
            [profile],
            |row| row.get(0),
        )
        .optional()
        .map_err(message)?;
    Ok(if setting.as_deref() == Some("-1") {
        LOCAL
    } else {
        SUPER
    })
}

fn list(db: &Connection, profile: i64, base: &str) -> TaskResult<Value> {
    let mut items = local_items(db, profile)?;
    let mut names = configured_lists(db, profile)?;
    if names.is_empty() {
        names.push("Dashbo".into());
        for t in &items {
            if let Some(n) = t["listId"].as_str().and_then(|s| s.strip_prefix("dashbo:")) {
                if !names.iter().any(|name| name == n) {
                    names.push(n.to_owned());
                }
            }
        }
    } else {
        items.retain(|t| {
            t["listId"]
                .as_str()
                .and_then(|s| s.strip_prefix("dashbo:"))
                .is_some_and(|n| names.iter().any(|name| name == n))
        });
    }
    let mut sources = Vec::new();
    let mut warning = None;
    if let Some(p) = project(db, profile)? {
        sources.push(json!({"id":SUPER,"displayName":format!("Super Productivity · {}",p.label),"color":"sky",
            "email":null,"scope":null,"expiresAt":null,"preferred":preferred_source(db,profile)?==SUPER}));
        let fetched = Remote::for_project(base, &p).and_then(|r| r.tasks(&p, "active"));
        match fetched {
            Ok(remote) => {
                let updated = db.execute("UPDATE task_project SET snapshot=?1,fetched_at=?2 WHERE profile=?3 AND project=?4",
                    params![json!(remote).to_string(),Utc::now().to_rfc3339(),profile,p.id]).map_err(message)?;
                if updated != 1 {
                    return Err("Die Projektfreigabe wurde geändert.".into());
                }
                items.extend(remote);
            }
            Err(error) => {
                let (cache,time):(Option<String>,Option<String>) = db.query_row(
                    "SELECT snapshot,fetched_at FROM task_project WHERE profile=?1 AND project=?2",
                    params![profile,p.id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(message)?;
                if let Some(cache) = cache {
                    items.extend(serde_json::from_str::<Vec<Value>>(&cache).map_err(message)?);
                }
                warning = Some(json!({"message":error,"lastUpdated":time}));
            }
        }
    }
    items.sort_by(|a, b| {
        let key = |t: &Value| t["completed"].as_bool().unwrap_or(false);
        key(a)
            .cmp(&key(b))
            .then_with(|| {
                a["dueAt"]
                    .as_str()
                    .unwrap_or("~")
                    .cmp(b["dueAt"].as_str().unwrap_or("~"))
            })
            .then_with(|| a["title"].as_str().cmp(&b["title"].as_str()))
    });
    Ok(
        json!({"listName":names[0],"listNames":names,"items":items,"sources":sources,"providerWarning":warning}),
    )
}

fn validate_patch(body: &Value) -> TaskResult<()> {
    if body.get("title").is_some() {
        required(body, "title")?;
    }
    for key in ["startAt", "dueAt"] {
        if let Some(v) = body.get(key).filter(|v| !v.is_null()) {
            day(v.as_str().ok_or("Ungültiges Datum.")?)?;
        }
    }
    if body.get("completed").is_some_and(|v| !v.is_boolean()) {
        return Err("Ungültiger Aufgabenstatus.".into());
    }
    Ok(())
}

fn local_write(db: &Connection, profile: i64, body: &Value, create: bool) -> TaskResult<Value> {
    validate_patch(body)?;
    if create {
        let name = match body["listName"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(name) => name.to_owned(),
            None => configured_lists(db, profile)?
                .into_iter()
                .next()
                .unwrap_or_else(|| "Dashbo".into()),
        };
        db.execute("INSERT INTO dashbo_todos(user_id,list_name,title,description,start_at,due_at) VALUES(?1,?2,?3,?4,?5,?6)",
            params![profile,name,required(body,"title")?,body["description"].as_str(),body["startAt"].as_str(),body["dueAt"].as_str()]).map_err(message)?;
        return Ok(json!({"ok":true,"taskId":db.last_insert_rowid().to_string()}));
    }
    let list = required(body, "listId")?
        .strip_prefix("dashbo:")
        .ok_or("Unbekannte Liste.")?;
    let count = db.execute("UPDATE dashbo_todos SET title=COALESCE(?1,title),
        description=CASE WHEN ?2 THEN ?3 ELSE description END,start_at=CASE WHEN ?4 THEN ?5 ELSE start_at END,
        due_at=CASE WHEN ?6 THEN ?7 ELSE due_at END,completed=COALESCE(?8,completed),
        completed_at=CASE WHEN ?8 AND NOT completed THEN ?9 WHEN ?8=0 THEN NULL ELSE completed_at END,
        updated_at=?9 WHERE user_id=?10 AND list_name=?11 AND id=?12",
        params![body["title"].as_str().map(str::trim), body.get("description").is_some(),body["description"].as_str(),
            body.get("startAt").is_some(),body["startAt"].as_str(),body.get("dueAt").is_some(),body["dueAt"].as_str(),
            body["completed"].as_bool(),Utc::now().to_rfc3339(),profile,list,required(body,"taskId")?]).map_err(message)?;
    if count == 0 {
        return Err("Aufgabe in diesem Profil nicht gefunden.".into());
    }
    Ok(json!({"ok":true}))
}

fn provider_patch(body: &Value, p: &Project, old: Option<&Value>) -> TaskResult<Value> {
    validate_patch(body)?;
    let mut patch = Map::new();
    if old.is_none() {
        patch.insert("projectId".into(), json!(p.id));
        required(body, "title")?;
    }
    if let Some(title) = body.get("title").and_then(Value::as_str) {
        // Earlier desktop builds interpret explicit +Project tokens even for API callers.
        // Keep placement controlled by the approved project for those builds.
        if p.credential.is_none()
            && title
                .split_whitespace()
                .any(|word| word.starts_with('+') && word.len() > 1)
        {
            return Err("Diese Super-Productivity-Version interpretiert „+Projekt“ im Titel als Projektwechsel. Bitte die Projektangabe aus dem Titel entfernen.".into());
        }
        patch.insert("title".into(), json!(title.trim()));
        patch.insert("isIgnoreShortSyntax".into(), json!(true));
    }
    if let Some(notes) = body.get("description") {
        patch.insert("notes".into(), json!(notes.as_str().unwrap_or("")));
    }
    if let Some(done) = body.get("completed") {
        patch.insert("isDone".into(), done.clone());
    }
    for (field, day_key, time_key) in [
        ("startAt", "dueDay", "dueWithTime"),
        ("dueAt", "deadlineDay", "deadlineWithTime"),
    ] {
        let Some(v) = body.get(field) else {
            continue;
        };
        let target = v.as_str().map(day).transpose()?;
        let current = old
            .and_then(|t| task_date(t, day_key, time_key))
            .as_deref()
            .map(day)
            .transpose()?;
        if target == current {
            continue;
        }
        if field == "dueAt" && p.credential.is_none() {
            return Err("Diese Super-Productivity-Version unterstützt in der lokalen API nur den geplanten Tag. Zum Ändern der Fälligkeit bitte die App aktualisieren und mit Zugriffsschlüssel verbinden.".into());
        }
        patch.insert(day_key.into(), json!(target.map(|d| d.to_string())));
        if old.is_some_and(|t| t[time_key].is_number()) {
            patch.insert(time_key.into(), Value::Null);
        }
    }
    Ok(Value::Object(patch))
}

fn remote_write(
    db: &Connection,
    profile: i64,
    body: &Value,
    p: &Project,
    create: bool,
    base: &str,
) -> TaskResult<Value> {
    if create {
        let payload = provider_patch(body, p, None)?;
        db.execute(
            "INSERT INTO task_drafts(profile,project,payload) VALUES(?1,?2,?3)",
            params![profile, p.id, payload.to_string()],
        )
        .map_err(message)?;
        let id = db.last_insert_rowid();
        // A creation attempt always has a durable draft, including a crash after the remote commit.
        return match send_draft(db, profile, p, id, false, base) {
            Ok(result) => Ok(result),
            Err(reason) => Ok(
                json!({"ok":true,"draftId":id,"notice":format!("Entwurf gespeichert. {reason}")}),
            ),
        };
    }
    if required(body, "listId")? != p.id {
        return Err("Aufgabe gehört zu einem anderen Projekt.".into());
    }
    let id = required(body, "taskId")?;
    let remote = Remote::for_project(base, p)?;
    let old = remote.request(Method::GET, &["tasks", id], &[], None)?;
    if old["projectId"].as_str() != Some(&p.id) {
        return Err("Aufgabe gehört zu einem anderen Projekt.".into());
    }
    let patch = provider_patch(body, p, Some(&old))?;
    if !patch.as_object().is_some_and(Map::is_empty) {
        remote.request(Method::PATCH, &["tasks", id], &[], Some(&patch))?;
    }
    Ok(json!({"ok":true,"taskId":id}))
}

fn send_draft(
    db: &Connection,
    profile: i64,
    p: &Project,
    id: i64,
    reviewed: bool,
    base: &str,
) -> TaskResult<Value> {
    let (payload,uncertain,revision):(String,bool,i64) = db.query_row("SELECT payload,uncertain,revision FROM task_drafts WHERE id=?1 AND profile=?2 AND project=?3",
        params![id,profile,p.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(message)?.ok_or("Entwurf nicht gefunden.")?;
    if uncertain && !reviewed {
        return Err("Übertragung unklar. Bitte zuerst die Projektaufgaben abgleichen.".into());
    }
    let payload: Value = serde_json::from_str(&payload).map_err(message)?;
    let remote = Remote::for_project(base, p)?;
    if !remote.projects()?.iter().any(|item| item["id"] == p.id) {
        return Err("Das freigegebene Projekt ist nicht verfügbar.".into());
    }
    if uncertain {
        let existing = remote.tasks(p, "all")?;
        if existing.iter().any(|t| t["title"] == payload["title"]) {
            return Err("Gleichnamige Aufgabe gefunden. Bitte den Entwurf mit dem Projekt vergleichen und bei Übereinstimmung verwerfen.".into());
        }
    }
    // Reserve before POST. Never replay a possibly committed creation automatically.
    let changed = db.execute("UPDATE task_drafts SET uncertain=1,revision=revision+1,send_started=unixepoch()
         WHERE id=?1 AND profile=?2 AND project=?3 AND revision=?4 AND COALESCE(send_started,0)<unixepoch()-30
         AND EXISTS (SELECT 1 FROM task_project WHERE profile=?2 AND project=?3)",
        params![id,profile,p.id,revision]).map_err(message)?;
    if changed != 1 {
        return Err("Der Entwurf wurde inzwischen geändert.".into());
    }
    let created = remote.request(Method::POST, &["tasks"], &[], Some(&payload))?;
    let task_id = required(&created, "id")?;
    if created["projectId"].as_str() != Some(&p.id) {
        return Err("Die App hat ein anderes Projekt zurückgemeldet. Bitte die Aufgabe in Super Productivity prüfen.".into());
    }
    db.execute(
        "DELETE FROM task_drafts WHERE id=?1 AND profile=?2 AND project=?3",
        params![id, profile, p.id],
    )
    .map_err(message)?;
    Ok(json!({"ok":true,"taskId":task_id}))
}

fn status(db: &Connection, profile: i64) -> TaskResult<Value> {
    let Some(p) = project(db, profile)? else {
        return Ok(json!({"project":null,"drafts":[]}));
    };
    let mut stmt=db.prepare("SELECT id,payload,uncertain FROM task_drafts WHERE profile=?1 AND project=?2 ORDER BY id").map_err(message)?;
    let rows = stmt
        .query_map(params![profile, p.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })
        .map_err(message)?;
    let mut drafts = Vec::new();
    for row in rows {
        let (id, raw, uncertain) = row.map_err(message)?;
        let data: Value = serde_json::from_str(&raw).map_err(message)?;
        drafts.push(json!({"id":id,"title":data["title"],"uncertain":uncertain}));
    }
    Ok(json!({"project":{"id":p.id,"name":p.label},"drafts":drafts}))
}

fn connection_request(body: &Value, base: &str) -> TaskResult<Remote> {
    if body["legacy"] == true {
        return Remote::new(base, None);
    }
    Remote::new(base, Some(required(body, "token")?.to_owned()))
}

fn configure(db: &Connection, profile: i64, body: &Value, base: &str) -> TaskResult<()> {
    let id = required(body, "projectId")?;
    let remote = connection_request(body, base)?;
    let projects = remote.projects()?;
    let current = projects
        .iter()
        .find(|p| p["id"] == id)
        .ok_or("Bitte ein vorhandenes Projekt auswählen.")?;
    let credential = if let Some(token) = remote.token {
        let key = db
            .query_row("SELECT lower(hex(randomblob(16)))", [], |r| {
                r.get::<_, String>(0)
            })
            .map_err(message)?;
        entry(&key)?.set_password(&token).map_err(message)?;
        Some(key)
    } else {
        None
    };
    let replace = || -> rusqlite::Result<Option<String>> {
        let tx = db.unchecked_transaction()?;
        let old = tx
            .query_row(
                "DELETE FROM task_project WHERE profile=?1 RETURNING credential",
                [profile],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        tx.execute(
            "INSERT INTO task_project(profile,project,label,credential,calendar_id)
        VALUES(?1,?2,?3,?4,(SELECT calendar_id FROM users WHERE id=?1))",
            params![profile, id, current["name"].as_str(), credential],
        )?;
        tx.commit()?;
        Ok(old)
    };
    match replace() {
        Ok(Some(key)) => {
            let _ = entry(&key)?.delete_credential();
        }
        Ok(None) => {}
        Err(e) => {
            if let Some(key) = &credential {
                let _ = entry(key)?.delete_credential();
            }
            return Err(message(e));
        }
    }
    Ok(())
}

pub fn handle(
    db: &Connection,
    profile: i64,
    method: &str,
    path: &str,
    body: &Value,
) -> TaskResult<Value> {
    dispatch(db, profile, method, path, body, API)
}

fn dispatch(
    db: &Connection,
    profile: i64,
    method: &str,
    path: &str,
    body: &Value,
    base: &str,
) -> TaskResult<Value> {
    if path.starts_with("/desktop/tasks")
        && !matches!(path, "/desktop/tasks/send" | "/desktop/tasks/discard")
    {
        return settings(db, profile, method, path, body, base);
    }
    match (method, path) {
        ("GET", "/todos") => list(db, profile, base),
        ("POST", "/todos/create" | "/todos/update") => {
            let create = path.ends_with("/create");
            let p = project(db, profile)?;
            let source = match body["connectionId"].as_i64() {
                Some(id) => id,
                None if create && p.is_some() => preferred_source(db, profile)?,
                None => LOCAL,
            };
            match source {
                LOCAL => local_write(db, profile, body, create),
                SUPER => remote_write(
                    db,
                    profile,
                    body,
                    &p.ok_or("Kein Aufgabenprojekt verbunden.")?,
                    create,
                    base,
                ),
                _ => Err("Unbekannte Aufgabenquelle.".into()),
            }
        }
        ("POST", "/desktop/tasks/send" | "/desktop/tasks/discard") => {
            let p = project(db, profile)?.ok_or("Kein Aufgabenprojekt verbunden.")?;
            let id = body["id"].as_i64().ok_or("Ungültiger Entwurf.")?;
            if path.ends_with("/send") {
                send_draft(db, profile, &p, id, body["reviewed"] == true, base)
            } else {
                let count = db.execute("DELETE FROM task_drafts WHERE id=?1 AND profile=?2 AND project=?3 AND COALESCE(send_started,0)<unixepoch()-30",params![id,profile,p.id]).map_err(message)?;
                if count == 0 {
                    return Err("Entwurf fehlt oder wird gerade übertragen.".into());
                }
                Ok(json!({"ok":true}))
            }
        }
        _ => Err("Unbekannte Aufgabenaktion.".into()),
    }
}

fn settings(
    db: &Connection,
    actor: i64,
    method: &str,
    path: &str,
    body: &Value,
    base: &str,
) -> TaskResult<Value> {
    let can_manage: bool = db
        .query_row("SELECT super_admin FROM users WHERE id=?1", [actor], |r| {
            r.get(0)
        })
        .map_err(message)?;
    let target = body["profileId"].as_i64().unwrap_or(actor);
    if !can_manage && (target != actor || (method, path) != ("GET", "/desktop/tasks")) {
        return Err("Nur der Hauptadmin kann Aufgabenprojekte freigeben.".into());
    }
    match (method, path) {
        ("GET", "/desktop/tasks") | ("POST", "/desktop/tasks/profile") => {}
        ("POST", "/desktop/tasks/projects") => {
            return Ok(json!(connection_request(body, base)?.projects()?))
        }
        ("POST", "/desktop/tasks/connect") => {
            configure(db, target, body, base)?;
        }
        ("POST", "/desktop/tasks/disconnect") => {
            let old = db
                .query_row(
                    "DELETE FROM task_project WHERE profile=?1 RETURNING credential",
                    [target],
                    |row| row.get::<_, Option<String>>(0),
                )
                .optional()
                .map_err(message)?
                .flatten();
            if let Some(key) = old {
                let _ = entry(&key)?.delete_credential();
            }
        }
        _ => return Err("Unbekannte Aufgabeneinstellung.".into()),
    }
    let mut result = status(db, target)?;
    result["profileId"] = json!(target);
    result["ownProfile"] = json!(target == actor);
    result["canManage"] = json!(can_manage);
    if actor != target {
        result["drafts"] = json!([]);
    }
    if can_manage {
        let mut stmt=db.prepare("SELECT u.id,u.name,u.email,c.name FROM users u JOIN calendars c ON c.id=u.calendar_id ORDER BY c.id,u.id").map_err(message)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(
                    json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,Option<String>>(1)?,
            "email":r.get::<_,String>(2)?,"family":r.get::<_,Option<String>>(3)?}),
                )
            })
            .map_err(message)?;
        result["profiles"] = json!(rows.collect::<Result<Vec<_>, _>>().map_err(message)?);
    }
    Ok(result)
}
