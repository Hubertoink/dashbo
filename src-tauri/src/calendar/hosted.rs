//! Profile-bound access to the existing Dashbohub web session. Graph tokens stay on the web server.
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::blocking::{Client, RequestBuilder};
use rusqlite::{Transaction, TransactionBehavior};
use std::fmt;
use std::time::Duration as Timeout;
use uuid::Uuid;
#[cfg(test)]
mod tests;

const HUB: &str = "https://dashbohub.de/api";
const PROVIDER: &str = "dashbohub.de";

trait Vault {
    fn load(&self, key: &str) -> Result<String>;
    fn store(&self, key: &str, token: &str) -> Result<()>;
    fn remove(&self, key: &str) -> Result<()>;
}
struct SystemVault;
impl Vault for SystemVault {
    fn load(&self, key: &str) -> Result<String> {
        Ok(keyring::Entry::new("Dashbohub Kalender", key)?.get_password()?)
    }
    fn store(&self, key: &str, token: &str) -> Result<()> {
        Ok(keyring::Entry::new("Dashbohub Kalender", key)?.set_password(token)?)
    }
    fn remove(&self, key: &str) -> Result<()> {
        match keyring::Entry::new("Dashbohub Kalender", key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
struct Hub<'a> {
    base: &'a str,
    http: Client,
}
impl Hub<'static> {
    fn production() -> Result<Self> {
        Ok(Self {
            base: HUB,
            http: Client::builder()
                .connect_timeout(Timeout::from_secs(3))
                .timeout(Timeout::from_secs(10))
                .retry(reqwest::retry::never())
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }
}
#[derive(Debug)]
struct SignInRequired;
impl fmt::Display for SignInRequired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "Web-Sitzung abgelaufen oder Kalenderzuordnung geändert. Bitte erneut anmelden.",
        )
    }
}
impl Error for SignInRequired {}
impl Hub<'_> {
    fn request(&self, req: RequestBuilder) -> Result<Value> {
        let res = req
            .send()
            .map_err(|_| "dashbohub.de ist nicht erreichbar.")?;
        if matches!(res.status().as_u16(), 401 | 403) {
            return Err(SignInRequired.into());
        }
        if !res.status().is_success() {
            return Err(format!("dashbohub.de meldet HTTP {}.", res.status().as_u16()).into());
        }
        Ok(res
            .json()
            .map_err(|_| "Unerwartete Antwort von dashbohub.de.")?)
    }
    fn login(&self, email: &str, password: &str) -> Result<String> {
        let result = self.request(
            self.http
                .post(format!("{}/auth/login", self.base))
                .json(&json!({"email":email,"password":password})),
        );
        let v =
            match result {
                Err(e) if e.is::<SignInRequired>() => return Err(
                    "Anmeldung bei dashbohub.de fehlgeschlagen. Web-E-Mail und Passwort prüfen."
                        .into(),
                ),
                other => other?,
            };
        Ok(string(&v, "token")?.to_owned())
    }
    fn me(&self, token: &str) -> Result<Value> {
        self.request(
            self.http
                .get(format!("{}/auth/me", self.base))
                .bearer_auth(token),
        )
    }
    fn verify(&self, link: &Link, token: &str) -> Result<()> {
        let me = self.me(token)?;
        if number(&me, "id")? != link.remote_user
            || number(&me, "calendarId")? != link.remote_calendar
        {
            return Err(SignInRequired.into());
        }
        Ok(())
    }
    fn calendar_rows(
        &self,
        link: &Link,
        token: &str,
        from: Instant,
        to: Instant,
    ) -> Result<Vec<Value>> {
        let rows = self.request(
            self.http
                .get(format!("{}/events", self.base))
                .query(&[("from", iso(from)), ("to", iso(to))])
                .bearer_auth(token),
        )?;
        let mut out = Vec::new();
        for row in rows
            .as_array()
            .ok_or("Ungültige Terminliste vom Webkalender")?
        {
            if row["source"] != "outlook" {
                if row["source"].is_null() || row["source"] == "dashbo" {
                    out.push(web_event(row, link.remote_calendar)?);
                }
                continue;
            }
            let key = string(row, "occurrenceId")?;
            let start = iso(parse(string(row, "startAt")?)?);
            let end = row["endAt"].as_str().map(parse).transpose()?.map(iso);
            let tag=row.get("tag").filter(|v|v.is_object()).map(|v|json!({
                "id":0,"name":v["name"].as_str().unwrap_or("Outlook"),"color":v["color"].as_str().unwrap_or("cyan"),"sortOrder":0
            }));
            out.push(json!({"source":"outlook","id":0,"occurrenceId":format!("dashbohub:{}:{key}",link.remote_calendar),
                "externalId":row["externalId"].as_str(),"title":string(row,"title")?,"description":row["description"].as_str(),
                "location":row["location"].as_str(),"startAt":start,"endAt":end,"allDay":row["allDay"]==true,
                "tag":tag,"persons":[],"person":null,"recurrence":null,"createdAt":row["createdAt"].as_str(),"updatedAt":row["updatedAt"].as_str()}));
        }
        Ok(out)
    }
}

fn web_event(row: &Value, calendar: i64) -> Result<Value> {
    if row["source"] == "outlook" {
        return Err("Outlook-Termine sind schreibgeschützt.".into());
    }
    let id = number(row, "id")?;
    let start = iso(parse(string(row, "startAt")?)?);
    let end = row["endAt"].as_str().map(parse).transpose()?.map(iso);
    let occurrence = string(row, "occurrenceId")?;
    let title = string(row, "title")?;
    let mut event = json!({"id":id,"source":"web","webCalendarId":calendar,"occurrenceId":format!("dashbohub:{calendar}:web:{occurrence}"),
        "title":title,"description":row["description"].as_str(),"location":row["location"].as_str(),"startAt":start,"endAt":end,
        "allDay":row["allDay"]==true,"tag":row["tag"],"person":row["person"],"persons":row["persons"],"recurrence":row["recurrence"],
        "createdAt":row["createdAt"],"updatedAt":row["updatedAt"]});
    if let Some(anchor) = row["seriesStartAt"].as_str() {
        event["seriesStartAt"] = iso(parse(anchor)?).into();
        event["seriesEndAt"] = json!(row["seriesEndAt"].as_str().map(parse).transpose()?.map(iso));
    }
    Ok(event)
}

struct Link {
    id: i64,
    remote_user: i64,
    remote_calendar: i64,
    admin: bool,
    email: String,
    key: String,
    expires: Instant,
    needs_login: bool,
    error: Option<String>,
    attempt: i64,
}
fn linked(db: &Connection, profile: i64) -> Result<Option<Link>> {
    let row=db.query_row("SELECT a.id,a.account_id,h.remote_calendar_id,h.remote_admin,a.email,a.secret_key,a.expires_at,h.needs_login,h.last_error,h.last_attempt
        FROM desktop_hosted_outlook h JOIN desktop_calendar_accounts a ON a.id=h.connection_id AND a.user_id=h.profile_id
        WHERE h.profile_id=? AND a.provider=?",params![profile,PROVIDER],
        |r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,bool>(3)?,r.get::<_,String>(4)?,
            r.get::<_,String>(5)?,r.get::<_,String>(6)?,r.get::<_,bool>(7)?,r.get::<_,Option<String>>(8)?,r.get::<_,i64>(9)?))).optional()?;
    row.map(
        |(id, user, remote_calendar, admin, email, key, expires, needs_login, error, attempt)| {
            Ok(Link {
                id,
                remote_user: user.parse()?,
                remote_calendar,
                admin,
                email,
                key,
                expires: parse(&expires)?,
                needs_login,
                error,
                attempt,
            })
        },
    )
    .transpose()
}
fn status(db: &Connection, profile: i64) -> Result<Value> {
    let Some(link) = linked(db, profile)? else {
        return Ok(json!({"linked":false}));
    };
    Ok(
        json!({"linked":true,"email":link.email,"calendarId":link.remote_calendar,
        "canConnectOutlook":link.admin,"expiresAt":iso(link.expires),
        "needsLogin":link.needs_login || link.expires<=Utc::now(),"error":link.error}),
    )
}
fn expiry(token: &str) -> Result<Instant> {
    // The session has already been accepted by /auth/me over HTTPS. exp controls
    // local cache expiry only. Authentication and family membership stay server-side.
    let mut parts = token.split('.');
    let payload = parts.nth(1).ok_or("Ungültige Web-Sitzung")?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload)?)?;
    let expires = DateTime::from_timestamp(number(&claims, "exp")?, 0)
        .ok_or("Web-Sitzung ohne Ablaufzeit")?;
    if expires <= Utc::now() {
        return Err(SignInRequired.into());
    }
    Ok(expires)
}
fn connect(
    db: &Connection,
    profile: i64,
    hub: &Hub,
    vault: &dyn Vault,
    body: &Value,
) -> Result<Value> {
    let email = string(body, "email")?.trim();
    let pw = string(body, "password")?;
    if email.is_empty() || pw.is_empty() {
        return Err("Web-E-Mail und Passwort eingeben.".into());
    }
    let token = hub.login(email, pw)?;
    let me = hub.me(&token)?;
    let remote = number(&me, "id")?;
    let calendar = number(&me, "calendarId")?;
    let remote_email = string(&me, "email")?;
    if !remote_email.eq_ignore_ascii_case(email) {
        return Err(
            "Das bestätigte Webkonto entspricht nicht der eingegebenen E-Mail-Adresse.".into(),
        );
    }
    let expires = expiry(&token)?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    let old = linked(&tx, profile)?;
    if old
        .as_ref()
        .is_some_and(|l| l.remote_user != remote || l.remote_calendar != calendar)
    {
        return Err(
            "Zum Wechsel des Webkontos oder Webkalenders zuerst die bisherige Verbindung lösen."
                .into(),
        );
    }
    let key = Uuid::new_v4().to_string();
    if let Some(l) = &old {
        tx.execute("DELETE FROM desktop_calendar_accounts WHERE id=?", [l.id])?;
    }
    tx.execute("INSERT INTO desktop_calendar_accounts(provider,user_id,account_id,email,display_name,secret_key,expires_at) VALUES(?,?,?,?,?,?,?)",
        params![PROVIDER,profile,remote.to_string(),remote_email,me["name"].as_str(),key,iso(expires)])?;
    tx.execute("INSERT INTO desktop_hosted_outlook(profile_id,connection_id,remote_calendar_id,remote_admin) VALUES(?,?,?,?)",params![profile,tx.last_insert_rowid(),calendar,me["isAdmin"]==true])?;
    vault.store(&key, &token)?;
    if let Err(e) = tx.commit() {
        let _ = vault.remove(&key);
        return Err(e.into());
    }
    if let Some(l) = old {
        vault.remove(&l.key)?;
    }
    status(db, profile)
}
fn disconnect(db: &Connection, profile: i64, vault: &dyn Vault) -> Result<Value> {
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    if let Some(link) = linked(&tx, profile)? {
        vault.remove(&link.key)?;
        tx.execute(
            "DELETE FROM desktop_calendar_accounts WHERE id=? AND user_id=? AND provider=?",
            params![link.id, profile, PROVIDER],
        )?;
    }
    tx.commit()?;
    status(db, profile)
}
fn mark_error(db: &Connection, link: &Link, e: &(dyn Error + Send + Sync + 'static)) -> Result<()> {
    let needs_login = e.is::<SignInRequired>();
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    tx.execute("UPDATE desktop_hosted_outlook SET needs_login=?,last_error=?,last_attempt=unixepoch() WHERE connection_id=? AND needs_login=0",
        params![needs_login,e.to_string(),link.id])?;
    if needs_login {
        tx.execute(
            "DELETE FROM desktop_calendar_cache WHERE connection_id=?",
            [link.id],
        )?;
    }
    tx.commit()?;
    Ok(())
}
fn cached(db: &Connection, id: i64, from: &str, to: &str) -> Result<Option<(Vec<Value>, i64)>> {
    let row=db.query_row("SELECT c.events,c.fetched_at FROM desktop_calendar_cache c JOIN desktop_hosted_outlook h ON c.connection_id=h.connection_id
        WHERE c.connection_id=? AND c.range_start=? AND c.range_end=? AND h.needs_login=0",params![id,from,to],
        |r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional()?;
    row.map(|(s, t)| Ok((serde_json::from_str(&s)?, t)))
        .transpose()
}
fn read_events(
    db: &Connection,
    profile: i64,
    hub: &Hub,
    vault: &dyn Vault,
    from: Instant,
    to: Instant,
    fresh: bool,
) -> Result<Vec<Value>> {
    let Some(link) = linked(db, profile)? else {
        return Ok(vec![]);
    };
    if link.needs_login {
        if fresh {
            return Err(SignInRequired.into());
        }
        return Ok(vec![]);
    }
    if link.expires <= Utc::now() {
        mark_error(db, &link, &SignInRequired)?;
        if fresh {
            return Err(SignInRequired.into());
        }
        return Ok(vec![]);
    }
    let revision = cache_revision(db, link.id)?;
    let start = iso(from);
    let end = iso(to);
    let now = Utc::now().timestamp();
    if link.error.is_some() && link.attempt + 30 > now {
        if fresh {
            return Err("Der Familien-Webkalender ist gerade nicht erreichbar.".into());
        }
        return Ok(vec![]);
    }
    let token = vault
        .load(&link.key)
        .map_err(|_| Box::new(SignInRequired) as Box<dyn Error + Send + Sync>)
        .and_then(|token| hub.verify(&link, &token).map(|_| token));
    let token = match token {
        Ok(token) => token,
        Err(e) => {
            mark_error(db, &link, e.as_ref())?;
            if fresh {
                return Err(e);
            }
            return Ok(vec![]);
        }
    };
    let cache = cached(db, link.id, &start, &end)?;
    if !fresh && cache.as_ref().is_some_and(|(_, time)| time + 120 > now) {
        return Ok(cache.map(|(rows, _)| rows).unwrap_or_default());
    }
    let result = hub.calendar_rows(&link, &token, from, to);
    match result {
        Ok(rows) => {
            if let Err(e) = hub.verify(&link, &token) {
                mark_error(db, &link, e.as_ref())?;
                if fresh {
                    return Err(e);
                }
                return Ok(vec![]);
            }
            let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
            if cache_revision(&tx, link.id)? != revision {
                if fresh {
                    return Err("Der Familienkalender wurde während der Suche geändert. Bitte erneut suchen.".into());
                }
                return Ok(cached(&tx, link.id, &start, &end)?
                    .map(|(r, _)| r)
                    .unwrap_or_default());
            }
            let changed=tx.execute("UPDATE desktop_hosted_outlook SET last_error=NULL,last_attempt=unixepoch() WHERE profile_id=? AND connection_id=? AND NOT needs_login",params![profile,link.id])?;
            if changed == 0 {
                return Ok(vec![]);
            }
            tx.execute("INSERT OR REPLACE INTO desktop_calendar_cache(connection_id,range_start,range_end,fetched_at,events) VALUES(?,?,?,?,?)",
                params![link.id,start,end,now,serde_json::to_string(&rows)?])?;
            tx.execute("DELETE FROM desktop_calendar_cache WHERE connection_id=?1 AND rowid NOT IN (SELECT rowid FROM desktop_calendar_cache WHERE connection_id=?1 ORDER BY fetched_at DESC LIMIT 50)",[link.id])?;
            tx.commit()?;
            Ok(rows)
        }
        Err(e) => {
            mark_error(db, &link, e.as_ref())?;
            if fresh {
                return Err(e);
            }
            Ok(cached(db, link.id, &start, &end)?
                .map(|(rows, _)| rows)
                .unwrap_or_default())
        }
    }
}

fn cache_revision(db: &Connection, id: i64) -> Result<i64> {
    Ok(db.query_row(
        "SELECT COALESCE((SELECT revision FROM desktop_web_revision WHERE connection_id=?),0)",
        [id],
        |r| r.get(0),
    )?)
}
fn invalidate(db: &Connection, calendar: i64) -> Result<()> {
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO desktop_web_revision(connection_id,revision)
        SELECT connection_id,1 FROM desktop_hosted_outlook WHERE remote_calendar_id=?
        ON CONFLICT(connection_id) DO UPDATE SET revision=revision+1",
        [calendar],
    )?;
    tx.execute("DELETE FROM desktop_calendar_cache WHERE connection_id IN (SELECT connection_id FROM desktop_hosted_outlook WHERE remote_calendar_id=?)",[calendar])?;
    tx.execute("UPDATE desktop_hosted_outlook SET last_error=NULL,last_attempt=0 WHERE remote_calendar_id=? AND needs_login=0",[calendar])?;
    tx.commit()?;
    Ok(())
}
const UNCERTAIN:&str="Speicherstatus im Familien-Webkalender unklar. Kalender neu laden und das Ergebnis prüfen, bevor du den Vorgang wiederholst.";
fn send_edit(
    hub: &Hub,
    token: &str,
    link: &Link,
    method: &str,
    id: Option<i64>,
    query: &HashMap<String, String>,
    body: &Value,
) -> Result<Value> {
    // Older servers discard unknown JSON fields on /events. A distinct route
    // makes a bounded series atomic even during a rolling server upgrade.
    let series_route = match method {
        "POST" => {
            !body["recurrenceUntil"].is_null()
                || !body["recurrenceTimeZone"].is_null()
                || (!body["recurrenceInterval"].is_null() && body["recurrenceInterval"] != 1)
        }
        "PUT" => [
            "recurrenceUntil",
            "recurrenceInterval",
            "recurrenceTimeZone",
        ]
        .iter()
        .any(|key| body.get(key).is_some()),
        _ => false,
    };
    let expected = body["expectedUpdatedAt"]
        .as_str()
        .or_else(|| query.get("expectedUpdatedAt").map(String::as_str));
    let path = if expected.is_some() {
        "events/confirmed"
    } else if series_route {
        "events/series"
    } else {
        "events"
    };
    let mut url = Url::parse(&format!("{}/{path}", hub.base))?;
    if let Some(id) = id {
        url.path_segments_mut()
            .map_err(|_| "Ungültige Adresse")?
            .push(&id.to_string());
    }
    let req = match method {
        "POST" | "PUT" => {
            let mut fields = serde_json::Map::new();
            for name in [
                "title",
                "description",
                "location",
                "startAt",
                "endAt",
                "allDay",
                "tagId",
                "personId",
                "personIds",
                "recurrence",
                "recurrenceInterval",
                "recurrenceUntil",
                "recurrenceTimeZone",
                "scope",
                "occurrenceStartAt",
                "expectedUpdatedAt",
            ] {
                if let Some(v) = body.get(name) {
                    fields.insert(name.to_owned(), v.clone());
                }
            }
            if method == "POST" {
                hub.http.post(url).json(&fields)
            } else {
                hub.http.put(url).json(&fields)
            }
        }
        "DELETE" => {
            if let Some(version) = expected {
                url.query_pairs_mut()
                    .append_pair("expectedUpdatedAt", version);
            }
            match query.get("scope").map(String::as_str) {
                Some("occurrence") => {
                    let start = query
                        .get("occurrenceStartAt")
                        .ok_or("Zeitpunkt des Serienvorkommens fehlt.")?;
                    parse(start)?;
                    url.query_pairs_mut()
                        .append_pair("scope", "occurrence")
                        .append_pair("occurrenceStartAt", start);
                }
                None | Some("series") => {}
                _ => return Err("Ungültiger Löschumfang".into()),
            }
            hub.http.delete(url)
        }
        _ => return Err("Ungültige Webkalender-Methode".into()),
    };
    let row = write_response(req, token, method, series_route, expected.is_some())?;
    if method == "DELETE" {
        return Ok(Value::Null);
    }
    web_event(&row, link.remote_calendar).map_err(|_| UNCERTAIN.into())
}

fn write_response(req: RequestBuilder, token: &str, method: &str, series_route: bool, confirmed: bool) -> Result<Value> {
    // The existing server has no idempotency key and may commit before its reply
    // arrives. Never replay a mutation or replace it with a local write.
    let response = req.bearer_auth(token).send().map_err(|_| UNCERTAIN)?;
    let status = response.status();
    if matches!(status.as_u16(), 401 | 403) {
        return Err(SignInRequired.into());
    }
    if status.is_server_error() || matches!(status.as_u16(), 408 | 504) {
        return Err(UNCERTAIN.into());
    }
    if series_route && method == "POST" && matches!(status.as_u16(), 404 | 405) {
        return Err("Der Familien-Webkalender benötigt für diese Serienregel ein Serverupdate. Die Serie wurde nicht angelegt.".into());
    }
    if !status.is_success() {
        if status.as_u16() == 409 && confirmed {
            return Err("Der Termin wurde inzwischen geändert. Bitte erneut auswählen.".into());
        }
        return Err(format!(
            "Familien-Webkalender hat die Änderung abgelehnt (HTTP {}).",
            status.as_u16()
        )
        .into());
    }
    if method == "DELETE" {
        return Ok(Value::Null);
    }
    response.json().map_err(|_| UNCERTAIN.into())
}
struct CalendarRequest<'a> {
    method: &'a str,
    tail: &'a [&'a str],
    query: &'a HashMap<String, String>,
    body: &'a Value,
}
fn use_web_calendar(
    db: &Connection,
    profile: i64,
    hub: &Hub,
    vault: &dyn Vault,
    request: CalendarRequest<'_>,
) -> Result<Value> {
    let CalendarRequest {
        method,
        tail,
        query,
        body,
    } = request;
    let link = linked(db, profile)?.ok_or("Dieses Profil ist mit keinem Webkalender verbunden.")?;
    if link.needs_login || link.expires <= Utc::now() {
        mark_error(db, &link, &SignInRequired)?;
        return Err(SignInRequired.into());
    }
    let reading = method == "GET";
    let expected = query
        .get("calendarId")
        .map(|s| s.parse::<i64>())
        .transpose()?;
    if expected.is_some_and(|id| id != link.remote_calendar) || (!reading && expected.is_none()) {
        return Err("Webkalender hat sich geändert. Formular erneut öffnen.".into());
    }
    let id = match (method, tail) {
        ("POST", ["events" | "persons"]) | ("GET", ["tags" | "persons"]) => None,
        ("PUT" | "DELETE", ["events" | "persons", raw]) => Some(
            raw.parse::<i64>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or("Ungültige Kalender-ID")?,
        ),
        _ => return Err("Unbekannter Webkalender-Aufruf".into()),
    };
    let result = (|| -> Result<Value> {
        let token = vault.load(&link.key).map_err(|_| SignInRequired)?;
        hub.verify(&link, &token)?;
        if reading {
            let rows = hub.request(
                hub.http
                    .get(format!("{}/{}", hub.base, tail[0]))
                    .bearer_auth(token),
            )?;
            if !rows.is_array() {
                return Err("Ungültige Liste des Webkalenders".into());
            }
            return Ok(rows);
        }
        let result = if tail[0] == "persons" {
            let url = match id {
                Some(id) => format!("{}/persons/{id}", hub.base),
                None => format!("{}/persons", hub.base),
            };
            let req = match method {
                "POST" => hub.http.post(url).json(body),
                "PUT" => hub.http.put(url).json(body),
                "DELETE" => hub.http.delete(url),
                _ => return Err("Ungültige Methode für Personen".into()),
            };
            write_response(req, &token, method, false, false)
        } else {
            send_edit(hub, &token, &link, method, id, query, body)
        };
        invalidate(db, link.remote_calendar).map_err(|_| UNCERTAIN)?;
        result
    })();
    if let Err(e) = &result {
        if e.is::<SignInRequired>() {
            mark_error(db, &link, e.as_ref())?;
        }
    }
    result
}

fn trusted_outlook_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    let segments = url
        .path_segments()
        .map(|p| p.collect::<Vec<_>>())
        .unwrap_or_default();
    let callbacks: Vec<_> = url
        .query_pairs()
        .filter(|(k, _)| k == "redirect_uri")
        .map(|(_, v)| v.into_owned())
        .collect();
    if url.scheme() != "https"
        || url.host_str() != Some("login.microsoftonline.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(segments.as_slice(), [_, "oauth2", "v2.0", "authorize"])
        || callbacks.as_slice() != ["https://dashbohub.de/api/outlook/callback"]
        || url.fragment().is_some()
    {
        return Err(
            "Web-Anmeldung hat eine unerwartete Microsoft- oder Rückleitungsadresse geliefert."
                .into(),
        );
    }
    Ok(url)
}
pub(super) fn handle(
    db: &Connection,
    profile: i64,
    method: &str,
    tail: &[&str],
    query: &HashMap<String, String>,
    body: &Value,
) -> Result<Value> {
    match (method, tail) {
        ("POST" | "PUT" | "DELETE", ["events" | "persons", ..]) | ("GET", ["tags" | "persons"]) => {
            use_web_calendar(
                db,
                profile,
                &Hub::production()?,
                &SystemVault,
                CalendarRequest {
                    method,
                    tail,
                    query,
                    body,
                },
            )
        }
        ("GET", []) => status(db, profile),
        ("POST", ["login"]) => connect(db, profile, &Hub::production()?, &SystemVault, body),
        ("DELETE", []) => disconnect(db, profile, &SystemVault),
        ("POST", ["connect"]) => {
            let link = linked(db, profile)?.ok_or("Zuerst bei dashbohub.de anmelden.")?;
            if link.needs_login || link.expires <= Utc::now() {
                return Err(SignInRequired.into());
            }
            let hub = Hub::production()?;
            let outcome = (|| -> Result<()> {
                let token = SystemVault.load(&link.key).map_err(|_| SignInRequired)?;
                let me = hub.me(&token)?;
                if number(&me, "id")? != link.remote_user
                    || number(&me, "calendarId")? != link.remote_calendar
                {
                    return Err(SignInRequired.into());
                }
                if me["isAdmin"] != true {
                    return Err(
                        "Die Outlook-Konten des Webkalenders werden von dessen Admins verwaltet."
                            .into(),
                    );
                }
                let response = hub.request(
                    hub.http
                        .post(format!("{HUB}/outlook/auth-url"))
                        .bearer_auth(&token),
                )?;
                let url = trusted_outlook_url(string(&response, "url")?)?;
                open::that_detached(url.as_str())?;
                Ok(())
            })();
            if let Err(e) = outcome {
                mark_error(db, &link, e.as_ref())?;
                return Err(e);
            }
            db.execute(
                "DELETE FROM desktop_calendar_cache WHERE connection_id=?",
                [link.id],
            )?;
            Ok(json!({"ok":true}))
        }
        _ => Err("Unbekannter Webkalender-Aufruf".into()),
    }
}
pub(super) fn events(
    db: &Connection,
    profile: i64,
    from: Instant,
    to: Instant,
    fresh: bool,
) -> Result<Vec<Value>> {
    if !db
        .prepare("SELECT 1 FROM desktop_hosted_outlook WHERE profile_id=?")?
        .exists([profile])?
    {
        return Ok(vec![]);
    }
    read_events(
        db,
        profile,
        &Hub::production()?,
        &SystemVault,
        from,
        to,
        fresh,
    )
}
