use super::oauth::{client, request, token, GOOGLE, GRAPH};
use super::*;
use reqwest::blocking::Client;
use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use std::sync::{Mutex, OnceLock};
use std::time::Duration as Timeout;
use uuid::Uuid;

fn lock() -> &'static Mutex<()> {
    static LOCK: Mutex<()> = Mutex::new(());
    &LOCK
}
fn targets(db: &Connection, cal: i64) -> Result<Vec<Value>> {
    let mut q=db.prepare("SELECT t.id,t.provider,t.provider_connection_id,t.provider_user_id,
        COALESCE(a.display_name,a.email,'Konto'),a.email,t.external_calendar_id,t.external_calendar_name,t.last_synced_at,t.last_error,t.created_at,t.updated_at
        FROM calendar_sync_targets t LEFT JOIN desktop_calendar_accounts a ON a.id=t.provider_connection_id AND a.provider=t.provider AND a.user_id=t.provider_user_id
        WHERE t.calendar_id=? AND t.enabled ORDER BY t.id")?;
    let rows=q.query_map([cal],|r|Ok(json!({
        "id":r.get::<_,i64>(0)?,"provider":r.get::<_,String>(1)?,"providerConnectionId":r.get::<_,i64>(2)?,"providerUserId":r.get::<_,i64>(3)?,
        "connectionLabel":r.get::<_,String>(4)?,"connectionEmail":r.get::<_,Option<String>>(5)?,"externalCalendarId":r.get::<_,Option<String>>(6)?,
        "externalCalendarName":r.get::<_,String>(7)?,"lastSyncedAt":r.get::<_,Option<String>>(8)?,"lastError":r.get::<_,Option<String>>(9)?,
        "enabled":true,"createdAt":r.get::<_,String>(10)?,"updatedAt":r.get::<_,String>(11)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
fn calendar_url(base: &str, ids: &[&str]) -> Result<Url> {
    let mut url = Url::parse(base)?;
    url.path_segments_mut()
        .map_err(|_| "Ungültige Kalender-URL")?
        .extend(ids.iter().copied());
    Ok(url)
}
fn ensure_calendar(http: &Client, auth: &str, provider: &str) -> Result<String> {
    let outlook = provider == "outlook";
    let initial = if outlook {
        format!("{GRAPH}/me/calendars?$select=id,name&$top=100")
    } else {
        format!("{GOOGLE}/users/me/calendarList?minAccessRole=writer")
    };
    let mut url = Url::parse(&initial)?;
    loop {
        let page = request(http.get(url).bearer_auth(auth))?;
        let rows = page[if outlook { "value" } else { "items" }]
            .as_array()
            .ok_or("Ungültige Kalenderliste")?;
        if let Some(item) = rows
            .iter()
            .find(|r| r[if outlook { "name" } else { "summary" }] == "Dashbo")
        {
            return Ok(string(item, "id")?.into());
        }
        let Some(next) = page[if outlook {
            "@odata.nextLink"
        } else {
            "nextPageToken"
        }]
        .as_str() else {
            break;
        };
        url = if outlook {
            let link = Url::parse(next)?;
            if link.scheme() != "https" || link.host_str() != Some("graph.microsoft.com") {
                return Err("Ungültige Outlook-Folgeseite".into());
            }
            link
        } else {
            let mut link = Url::parse(&initial)?;
            link.query_pairs_mut().append_pair("pageToken", next);
            link
        };
    }
    let (url, body) = if outlook {
        (format!("{GRAPH}/me/calendars"), json!({"name":"Dashbo"}))
    } else {
        (
            format!("{GOOGLE}/calendars"),
            json!({"summary":"Dashbo","timeZone":"UTC"}),
        )
    };
    Ok(string(
        &request(http.post(url).bearer_auth(auth).json(&body))?,
        "id",
    )?
    .into())
}
fn make_payload(provider: &str, e: &Value, key: &str) -> Result<Value> {
    let start = parse(string(e, "startAt")?)?;
    let end = e["endAt"].as_str().map(parse).transpose()?;
    let all_day = e["allDay"] == true;
    let zone = e["recurrence"]["timeZone"]
        .as_str()
        .or_else(|| e["parentTimeZone"].as_str());
    let start_day = feeds::event_day(start, zone)?;
    let next_day = feeds::event_day(end.unwrap_or(start), zone)?
        .succ_opt()
        .ok_or("Ungültiges Enddatum")?;
    let desc = feeds::description(e);
    let desc = format!(
        "{}{}Dashbo Sync-ID: {key}",
        desc,
        if desc.is_empty() { "" } else { "\n\n" }
    );
    let (s, f) = if all_day {
        (
            format!("{start_day}T00:00:00"),
            format!("{next_day}T00:00:00"),
        )
    } else {
        (
            start.format("%Y-%m-%dT%H:%M:%S").to_string(),
            end.unwrap_or(start + Duration::minutes(30))
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string(),
        )
    };
    Ok(if provider == "outlook" {
        json!({"subject":e["title"],"body":{"contentType":"text","content":desc},
        "location":{"displayName":e["location"].as_str().unwrap_or("")},"isAllDay":all_day,
        "start":{"dateTime":s,"timeZone":"UTC"},"end":{"dateTime":f,"timeZone":"UTC"}})
    } else {
        json!({"summary":e["title"],"description":desc,"location":e["location"].as_str().unwrap_or(""),
        "extendedProperties":{"private":{"dashboSyncKey":key}},
        "start":if all_day{json!({"date":start_day.to_string()})}else{json!({"dateTime":format!("{s}Z")})},
        "end":if all_day{json!({"date":next_day.to_string()})}else{json!({"dateTime":format!("{f}Z")})}})
    })
}

struct Remote {
    http: Client,
    auth: String,
    provider: String,
    calendar: String,
    api: String,
}
impl Remote {
    fn events(&self, id: Option<&str>) -> Result<Url> {
        let mut path = vec![];
        if self.provider == "outlook" {
            path.push("me");
        }
        path.extend(["calendars", self.calendar.as_str(), "events"]);
        if let Some(id) = id {
            path.push(id);
        }
        calendar_url(&self.api, &path)
    }
    fn upsert(&self, payload: &Value, id: Option<&str>, request_id: &str) -> Result<String> {
        if let Some(id) = id {
            let response = self
                .http
                .patch(self.events(Some(id))?)
                .bearer_auth(&self.auth)
                .json(payload)
                .send()?;
            if !matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::GONE) {
                response.error_for_status()?;
                return Ok(id.into());
            }
        }
        let mut body = payload.clone();
        let outlook = self.provider == "outlook";
        let uuid = Uuid::parse_str(request_id)?;
        if outlook {
            body["transactionId"] = uuid.to_string().into();
        } else {
            body["id"] = uuid.simple().to_string().into();
        }
        let response = self
            .http
            .post(self.events(None)?)
            .bearer_auth(&self.auth)
            .json(&body)
            .send()?;
        if !outlook && response.status() == StatusCode::CONFLICT {
            let key = uuid.simple().to_string();
            let url = self.events(Some(&key))?;
            let saved = request(self.http.get(url.clone()).bearer_auth(&self.auth))?;
            if saved["extendedProperties"]["private"]["dashboSyncKey"]
                != payload["extendedProperties"]["private"]["dashboSyncKey"]
            {
                return Err("Externe Kalender-ID ist bereits belegt".into());
            }
            self.http
                .patch(url)
                .bearer_auth(&self.auth)
                .json(payload)
                .send()?
                .error_for_status()?;
            return Ok(key);
        }
        let value: Value = response.error_for_status()?.json()?;
        Ok(string(&value, "id")?.into())
    }
    fn delete(&self, id: &str) -> Result<()> {
        let response = self
            .http
            .delete(self.events(Some(id))?)
            .bearer_auth(&self.auth)
            .send()?;
        if !matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::GONE) {
            response.error_for_status()?;
        }
        Ok(())
    }
}
fn run(db: &Connection, cal: i64, target: &Value) -> Result<usize> {
    let id = number(target, "id")?;
    let provider = string(target, "provider")?;
    let removing = db
        .prepare("SELECT 1 FROM desktop_sync_removals WHERE target_id=?")?
        .exists([id])?;
    if removing && target["externalCalendarId"].is_null() {
        db.execute("DELETE FROM calendar_sync_targets WHERE id=?", [id])?;
        return Ok(0);
    }
    let auth = token(
        db,
        number(target, "providerUserId")?,
        provider,
        number(target, "providerConnectionId")?,
    )?;
    let http = client()?;
    let calendar = if let Some(c) = target["externalCalendarId"].as_str() {
        c.to_owned()
    } else {
        let key = ensure_calendar(&http, &auth, provider)?;
        db.execute(
            "UPDATE calendar_sync_targets SET external_calendar_id=? WHERE id=?",
            params![key, id],
        )?;
        key
    };
    let remote = Remote {
        http,
        auth,
        provider: provider.into(),
        calendar,
        api: if provider == "outlook" { GRAPH } else { GOOGLE }.into(),
    };
    let now = Utc::now();
    let events = if removing {
        vec![]
    } else {
        occurrences(
            db,
            cal,
            now - Duration::days(365),
            now + Duration::days(365 * 3),
        )?
    };
    let mut q=db.prepare("SELECT sync_key,external_event_id,COALESCE(payload_hash,'') FROM calendar_sync_event_mappings WHERE target_id=?")?;
    let mut maps: HashMap<_, _> = q
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let count = events.len();
    for e in events {
        let key = if e["recurrence"].is_null() {
            format!("event:{}", number(&e, "id")?)
        } else {
            format!("occurrence:{}", string(&e, "occurrenceId")?)
        };
        let payload = make_payload(provider, &e, &key)?;
        let hash = format!("{:x}", Sha256::digest(serde_json::to_vec(&payload)?));
        let mapping = maps.remove(&key);
        if mapping.as_ref().is_some_and(|(_, h)| *h == hash)
            && !db
                .prepare_cached(
                    "SELECT 1 FROM desktop_sync_creates WHERE target_id=? AND sync_key=?",
                )?
                .exists(params![id, key])?
        {
            continue;
        }
        // Persist an idempotency key before the provider call. If the process stops after
        // remote creation, the next run reuses the same Google ID or Graph transactionId.
        let fresh=db.execute("INSERT OR IGNORE INTO desktop_sync_creates(target_id,sync_key,request_id,payload) VALUES(?,?,?,?)",
            params![id,key,Uuid::new_v4().to_string(),serde_json::to_string(&payload)?])?;
        let request_id: String = db.query_row(
            "SELECT request_id FROM desktop_sync_creates WHERE target_id=? AND sync_key=?",
            params![id, key],
            |r| r.get(0),
        )?;
        let external = remote.upsert(
            &payload,
            mapping.as_ref().map(|(s, _)| s.as_str()),
            &request_id,
        )?;
        if fresh == 0 {
            // A replayed Graph POST can refer to an older version of the payload.
            remote
                .http
                .patch(remote.events(Some(&external))?)
                .bearer_auth(&remote.auth)
                .json(&payload)
                .send()?
                .error_for_status()?;
        }
        let tx = db.unchecked_transaction()?;
        tx.execute("INSERT INTO calendar_sync_event_mappings(target_id,sync_key,external_event_id,payload_hash,last_synced_at)
            VALUES(?,?,?,?,?) ON CONFLICT(target_id,sync_key) DO UPDATE SET external_event_id=excluded.external_event_id,payload_hash=excluded.payload_hash,last_synced_at=excluded.last_synced_at",
            params![id,key,external,hash,iso(now)])?;
        tx.execute(
            "DELETE FROM desktop_sync_creates WHERE target_id=? AND sync_key=?",
            params![id, key],
        )?;
        tx.commit()?;
    }
    // A previous POST may have succeeded immediately before a crash, followed by
    // a local deletion. Resolve the saved request before dropping the association.
    let mut pending = db.prepare(
        "SELECT sync_key,request_id,payload FROM desktop_sync_creates WHERE target_id=?",
    )?;
    let orphans = pending
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (key, request_id, payload) in orphans {
        let current = maps.get(&key).map(|(s, _)| s.as_str());
        let external = remote.upsert(&serde_json::from_str(&payload)?, current, &request_id)?;
        db.execute("INSERT INTO calendar_sync_event_mappings(target_id,sync_key,external_event_id) VALUES(?,?,?)
           ON CONFLICT(target_id,sync_key) DO UPDATE SET external_event_id=excluded.external_event_id",
           params![id,key,external])?;
        db.execute(
            "DELETE FROM desktop_sync_creates WHERE target_id=? AND sync_key=?",
            params![id, key],
        )?;
        maps.insert(key, (external, String::new()));
    }
    for (key, (external, _)) in maps {
        remote.delete(&external)?;
        db.execute(
            "DELETE FROM calendar_sync_event_mappings WHERE target_id=? AND sync_key=?",
            params![id, key],
        )?;
    }
    if removing {
        db.execute("DELETE FROM calendar_sync_targets WHERE id=?", [id])?;
        return Ok(0);
    }
    db.execute(
        "UPDATE calendar_sync_targets SET last_synced_at=?,last_error=NULL WHERE id=?",
        params![iso(Utc::now()), id],
    )?;
    Ok(count)
}
fn sync_target(db: &Connection, cal: i64, target: &Value) -> Result<usize> {
    let result = run(db, cal, target);
    if let Err(e) = &result {
        db.execute(
            "UPDATE calendar_sync_targets SET last_error=? WHERE id=?",
            params![e.to_string(), number(target, "id")?],
        )?;
    }
    result
}

pub(super) fn mark_pending(db: &Connection, cal: i64) -> Result<()> {
    db.execute("INSERT INTO desktop_sync_pending(calendar_id,revision)
        SELECT ?1,1 WHERE EXISTS(SELECT 1 FROM calendar_sync_targets WHERE enabled AND calendar_id=?1)
        ON CONFLICT(calendar_id) DO UPDATE SET revision=revision+1", [cal])?;
    Ok(())
}
pub(super) fn wake(db: &Connection, cal: i64) {
    static ACTIVE: OnceLock<Mutex<HashSet<(String, i64)>>> = OnceLock::new();
    let Some(path) = db.path().filter(|s| !s.is_empty()).map(str::to_owned) else {
        return;
    };
    if !db.query_row("SELECT EXISTS(SELECT 1 FROM desktop_sync_pending WHERE calendar_id=? AND next_try<=unixepoch())",[cal],|r|r.get::<_,bool>(0)).unwrap_or(false){return;}
    let active = ACTIVE.get_or_init(Mutex::default);
    if !active
        .lock()
        .is_ok_and(|mut a| a.insert((path.clone(), cal)))
    {
        return;
    }
    std::thread::spawn(move || {
        let _ = (|| -> Result<()> {
            let _guard = lock().lock().map_err(|_| "Synchronisierung belegt")?;
            let db = Connection::open(&path)?;
            db.busy_timeout(Timeout::from_secs(8))?;
            db.pragma_update(None, "foreign_keys", true)?;
            loop {
                let Some(rev)=db.query_row("SELECT revision FROM desktop_sync_pending WHERE calendar_id=? AND next_try<=unixepoch()",[cal],|r|r.get::<_,i64>(0)).optional()? else{break};
                let mut failed = false;
                for target in targets(&db, cal)? {
                    if sync_target(&db, cal, &target).is_err() {
                        failed = true;
                    }
                }
                if failed {
                    db.execute("UPDATE desktop_sync_pending SET next_try=unixepoch()+120 WHERE calendar_id=?",[cal])?;
                    break;
                }
                db.execute(
                    "DELETE FROM desktop_sync_pending WHERE calendar_id=? AND revision=?",
                    params![cal, rev],
                )?;
            }
            Ok(())
        })();
        if let Ok(mut a) = active.lock() {
            a.remove(&(path, cal));
        }
    });
}
pub(super) fn handle(
    db: &Connection,
    user: i64,
    cal: i64,
    method: &str,
    parts: &[&str],
    body: &Value,
) -> Result<Value> {
    match (method, &parts[2..]) {
        ("GET", []) => Ok(targets(db, cal)?.into()),
        ("POST", []) => {
            let p = string(body, "provider")?;
            if !matches!(p, "outlook" | "google") {
                return Err("Unbekannter Kalenderanbieter".into());
            }
            let id = number(body, "connectionId")?;
            if !db.prepare("SELECT 1 FROM desktop_calendar_accounts WHERE user_id=? AND id=? AND provider=? AND expires_at IS NOT NULL")?.exists(params![user,id,p])?{
                return Err("Kalenderkonto erneut verbinden".into());
            }
            let tx =
                rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
            tx.execute("INSERT INTO calendar_sync_targets(calendar_id,provider,provider_user_id,provider_connection_id) VALUES(?,?,?,?)
                ON CONFLICT(calendar_id,provider,provider_user_id,provider_connection_id) DO UPDATE SET enabled=1",params![cal,p,user,id])?;
            mark_pending(&tx, cal)?;
            tx.commit()?;
            wake(db, cal);
            Ok(targets(db, cal)?.into())
        }
        ("POST", [id, "sync"]) => {
            let _guard = lock().lock().map_err(|_| "Synchronisierung belegt")?;
            let id = id.parse::<i64>()?;
            let target = targets(db, cal)?
                .into_iter()
                .find(|t| t["id"] == id)
                .ok_or("Ziel nicht gefunden")?;
            let count = sync_target(db, cal, &target)?;
            Ok(json!({"ok":true,"result":{"synced":count},"targets":targets(db,cal)?}))
        }
        ("DELETE", [id]) => {
            let _guard = lock().lock().map_err(|_| "Synchronisierung belegt")?;
            let id = id.parse::<i64>()?;
            let target = targets(db, cal)?
                .into_iter()
                .find(|t| t["id"] == id)
                .ok_or("Ziel nicht gefunden")?;
            db.execute(
                "INSERT OR IGNORE INTO desktop_sync_removals VALUES(?)",
                [id],
            )?;
            sync_target(db, cal, &target)?;
            Ok(json!({"ok":true,"targets":targets(db,cal)?}))
        }
        _ => Err("Unbekannter Sync-Aufruf".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    #[test]
    fn all_day_occurrences_use_the_series_date_for_both_providers() {
        for meta in [
            json!({"recurrence":{"timeZone":"Pacific/Auckland"}}),
            json!({"parentTimeZone":"Pacific/Auckland"}),
        ] {
            let mut e = json!({"title":"Fest","startAt":"2026-03-27T11:00:00Z","endAt":"2026-03-29T10:59:59.999Z","allDay":true});
            for (key, value) in meta.as_object().unwrap() {
                e[key] = value.clone();
            }
            let google = make_payload("google", &e, "test").unwrap();
            let outlook = make_payload("outlook", &e, "test").unwrap();
            assert_eq!(google["start"]["date"], "2026-03-28");
            assert_eq!(google["end"]["date"], "2026-03-30");
            assert_eq!(outlook["start"]["dateTime"], "2026-03-28T00:00:00");
            assert_eq!(outlook["end"]["dateTime"], "2026-03-30T00:00:00");
        }
    }
    #[test]
    fn provider_requests_reuse_ids_and_only_reconcile_owned_google_events() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let uuid = Uuid::new_v4();
        let key = uuid.simple().to_string();
        let expected_key = key.clone();
        let worker = std::thread::spawn(move || {
            for (method, status, response) in [
                ("POST", "409 Conflict", "{}"),
                (
                    "GET",
                    "200 OK",
                    r#"{"extendedProperties":{"private":{"dashboSyncKey":"event:1"}}}"#,
                ),
                ("PATCH", "200 OK", "{}"),
                ("DELETE", "404 Not Found", "{}"),
                ("POST", "201 Created", r#"{"id":"graph-event"}"#),
            ] {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Timeout::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&socket);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                assert!(first.starts_with(&format!("{method} ")), "{first}");
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(size) = line.to_lowercase().strip_prefix("content-length: ") {
                        length = size.trim().parse::<usize>().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                if method == "POST" {
                    let body: Value = serde_json::from_slice(&body).unwrap();
                    if first.contains("/me/calendars") {
                        assert_eq!(body["transactionId"], uuid.to_string());
                        assert_ne!(body["start"]["dateTime"], body["end"]["dateTime"]);
                    } else {
                        assert_eq!(body["id"], expected_key);
                    }
                }
                write!(socket,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{response}",response.len()).unwrap();
            }
        });
        let mut remote = Remote {
            http: Client::builder()
                .no_proxy()
                .timeout(Timeout::from_secs(4))
                .build()
                .unwrap(),
            provider: "google".into(),
            auth: "local-test".into(),
            calendar: "Shared/Calendar".into(),
            api,
        };
        let event = json!({"title":"Probe","startAt":"2026-03-26T14:00:00Z","allDay":false});
        let google = make_payload("google", &event, "event:1").unwrap();
        let graph = make_payload("outlook", &event, "event:1").unwrap();
        assert_eq!(
            remote.upsert(&google, None, &uuid.to_string()).unwrap(),
            key
        );
        remote.delete(&key).unwrap();
        remote.provider = "outlook".into();
        assert_eq!(
            remote.upsert(&graph, None, &uuid.to_string()).unwrap(),
            "graph-event"
        );
        worker.join().unwrap();
    }
}
