use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::blocking::{Client, RequestBuilder};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration as Timeout, Instant as Clock};
use uuid::Uuid;

pub(super) const GRAPH: &str = "https://graph.microsoft.com/v1.0";
pub(super) const GOOGLE: &str = "https://www.googleapis.com/calendar/v3";
const GOOGLE_SCOPES: &str = "openid email profile https://www.googleapis.com/auth/calendar";
const MS_SCOPES: &str = "offline_access User.Read Calendars.ReadWrite";
pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .connect_timeout(Timeout::from_secs(5))
        .timeout(Timeout::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}
pub(super) fn request(req: RequestBuilder) -> Result<Value> {
    let res = req.send()?.error_for_status()?;
    if res.status() == 204 {
        return Ok(Value::Null);
    }
    Ok(res.json()?)
}
fn entry(key: &str) -> Result<keyring::Entry> {
    Ok(keyring::Entry::new("Dashbohub Kalender", key)?)
}
struct Config {
    client: String,
    secret: Option<String>,
    auth: String,
    token: String,
    scopes: &'static str,
}
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}
fn setting(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT value FROM desktop_oauth_config WHERE name=?",
            [name],
            |r| r.get(0),
        )
        .optional()?)
}
fn config(db: &Connection, provider: &str) -> Result<Config> {
    let outlook = provider == "outlook";
    let key = if outlook {
        "OUTLOOK_CLIENT_ID"
    } else {
        "GOOGLE_CLIENT_ID"
    };
    let client = setting(db, key)?
        .or_else(|| env(&format!("DASHBO_{key}")))
        .ok_or_else(|| format!("{provider}_not_configured"))?;
    let secret = if outlook {
        None
    } else if let Some(key) = setting(db, "GOOGLE_SECRET_KEY")? {
        Some(entry(&key)?.get_password()?)
    } else {
        env("DASHBO_GOOGLE_CLIENT_SECRET")
    };
    let (auth, token, scopes) = if outlook {
        (
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            MS_SCOPES,
        )
    } else {
        (
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            GOOGLE_SCOPES,
        )
    };
    Ok(Config {
        client,
        secret,
        auth: auth.into(),
        token: token.into(),
        scopes,
    })
}
pub(super) fn configure(db: &Connection, method: &str, body: &Value) -> Result<Value> {
    if method == "PUT" {
        let tx = db.unchecked_transaction()?;
        for (k, name) in [
            ("outlookClientId", "OUTLOOK_CLIENT_ID"),
            ("googleClientId", "GOOGLE_CLIENT_ID"),
        ] {
            if let Some(s) = body[k].as_str() {
                let s = s.trim();
                if s.is_empty() {
                    tx.execute("DELETE FROM desktop_oauth_config WHERE name=?", [name])?;
                } else {
                    tx.execute(
                        "INSERT OR REPLACE INTO desktop_oauth_config(name,value) VALUES(?,?)",
                        params![name, s],
                    )?;
                }
            }
        }
        if let Some(s) = body["googleClientSecret"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
        {
            let key =
                setting(&tx, "GOOGLE_SECRET_KEY")?.unwrap_or_else(|| Uuid::new_v4().to_string());
            entry(&key)?.set_password(s.trim())?;
            tx.execute("INSERT OR REPLACE INTO desktop_oauth_config(name,value) VALUES('GOOGLE_SECRET_KEY',?)",[key])?;
        }
        tx.commit()?;
    } else if method != "GET" {
        return Err("Ungültige Konfigurationsmethode".into());
    }
    Ok(
        json!({"outlookClientId":setting(db,"OUTLOOK_CLIENT_ID")?.or_else(||env("DASHBO_OUTLOOK_CLIENT_ID")),
        "googleClientId":setting(db,"GOOGLE_CLIENT_ID")?.or_else(||env("DASHBO_GOOGLE_CLIENT_ID")),
        "googleHasSecret":setting(db,"GOOGLE_SECRET_KEY")?.is_some() || env("DASHBO_GOOGLE_CLIENT_SECRET").is_some()}),
    )
}
fn accounts(db: &Connection, profile: i64, provider: &str) -> Result<Vec<Value>> {
    let mut q=db.prepare("SELECT id,email,display_name,color,expires_at,scope FROM desktop_calendar_accounts WHERE user_id=? AND provider=? AND expires_at IS NOT NULL ORDER BY id")?;
    let rows=q.query_map(params![profile,provider],|r|Ok(json!({
        "id":r.get::<_,i64>(0)?,"email":r.get::<_,Option<String>>(1)?,"displayName":r.get::<_,Option<String>>(2)?,
        "color":r.get::<_,String>(3)?,"expiresAt":r.get::<_,Option<String>>(4)?,"scope":r.get::<_,Option<String>>(5)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub(super) fn handle(
    db: &Connection,
    profile: i64,
    method: &str,
    parts: &[&str],
    body: &Value,
) -> Result<Value> {
    let provider = parts[0];
    match (method, &parts[1..]) {
        ("GET", ["status"]) => {
            let list = accounts(db, profile, provider)?;
            let first = list.first().unwrap_or(&Value::Null);
            Ok(
                json!({"connected":first["expiresAt"].is_string(),"expiresAt":first["expiresAt"],"scope":first["scope"]}),
            )
        }
        ("GET", ["connections"]) => Ok(accounts(db, profile, provider)?.into()),
        ("POST", ["auth-url"]) => start(db, profile, provider),
        ("POST", ["connections", id, "color"]) if provider == "outlook" => {
            let color = string(body, "color")?;
            if ![
                "fuchsia", "cyan", "emerald", "amber", "rose", "violet", "sky", "lime",
            ]
            .contains(&color)
            {
                return Err("Ungültige Kalenderfarbe".into());
            }
            if db.execute("UPDATE desktop_calendar_accounts SET color=? WHERE id=? AND provider=? AND user_id=?",params![color,id,provider,profile])?==0{return Err("Konto nicht gefunden".into());}
            db.execute(
                "DELETE FROM desktop_calendar_cache WHERE connection_id=?",
                [id],
            )?;
            Ok(json!({"ok":true}))
        }
        ("POST", ["connections", _, "disconnect"]) | ("POST", ["disconnect"]) => {
            let ids = if parts.len() == 4 {
                vec![parts[2].parse::<i64>()?]
            } else {
                accounts(db, profile, provider)?
                    .iter()
                    .filter_map(|v| v["id"].as_i64())
                    .collect()
            };
            for id in ids {
                let mut cache = access_cache()
                    .lock()
                    .map_err(|_| "Kalenderkonto beschäftigt")?;
                let key:String=db.query_row("SELECT secret_key FROM desktop_calendar_accounts WHERE id=? AND user_id=? AND provider=?",params![id,profile,provider],|r|r.get(0))?;
                let tx = db.unchecked_transaction()?;
                tx.execute("UPDATE calendar_sync_targets SET enabled=0 WHERE provider=? AND provider_user_id=? AND provider_connection_id=?",params![provider,profile,id])?;
                // Retain the identity and sync mappings for a later consent flow.
                tx.execute(
                    "UPDATE desktop_calendar_accounts SET expires_at=NULL,scope=NULL WHERE id=?",
                    [id],
                )?;
                tx.execute(
                    "DELETE FROM desktop_calendar_cache WHERE connection_id=?",
                    [id],
                )?;
                match entry(&key)?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(e) => return Err(e.into()),
                };
                cache.remove(&key);
                tx.commit()?;
            }
            Ok(json!({"ok":true}))
        }
        _ => Err("Unbekannter Kontoaufruf".into()),
    }
}
fn start(db: &Connection, user: i64, provider: &str) -> Result<Value> {
    let cfg = config(db, provider)?;
    let socket = TcpListener::bind(("127.0.0.1", 0))?;
    socket.set_nonblocking(true)?;
    let redirect = format!(
        "http://{}:{}",
        if provider == "outlook" {
            "localhost"
        } else {
            "127.0.0.1"
        },
        socket.local_addr()?.port()
    );
    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let nonce = Uuid::new_v4().simple().to_string();
    let mut auth = Url::parse(&cfg.auth)?;
    auth.query_pairs_mut().extend_pairs([
        ("client_id", cfg.client.as_str()),
        ("response_type", "code"),
        ("scope", cfg.scopes),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", nonce.as_str()),
        ("redirect_uri", redirect.as_str()),
        (
            "prompt",
            if provider == "google" {
                "consent"
            } else {
                "select_account"
            },
        ),
    ]);
    if provider == "google" {
        auth.query_pairs_mut().append_pair("access_type", "offline");
    }
    let path = db
        .path()
        .filter(|p| !p.is_empty())
        .ok_or("Dateibasierte Datenbank erforderlich")?
        .to_owned();
    let provider = provider.to_string();
    open::that(auth.as_str())
        .map_err(|e| format!("Systembrowser konnte nicht geöffnet werden: {e}"))?;
    std::thread::spawn(move || {
        let until = Clock::now() + Timeout::from_secs(300);
        while Clock::now() < until {
            match socket.accept() {
                Ok((mut stream, _)) => {
                    let result = (|| -> Result<bool> {
                        let Some(code) = read_callback(&mut stream, &nonce)? else {
                            return Ok(false);
                        };
                        let db = Connection::open(&path)?;
                        db.busy_timeout(Timeout::from_secs(5))?;
                        db.pragma_update(None, "foreign_keys", true)?;
                        let mut form = vec![
                            ("grant_type", "authorization_code"),
                            ("code", &code),
                            ("client_id", &cfg.client),
                            ("redirect_uri", &redirect),
                            ("code_verifier", &verifier),
                        ];
                        if let Some(secret) = &cfg.secret {
                            form.push(("client_secret", secret));
                        }
                        let token = request(client()?.post(&cfg.token).form(&form))?;
                        persist_account(&db, user, &provider, &token, cfg.scopes)?;
                        Ok(true)
                    })();
                    let message=match &result {Ok(true)=>"Kalender verbunden. Sie können dieses Fenster schließen und zu Dashbo zurückkehren.".into(),
                        Ok(false)=>"Keine Kalenderanmeldung für diese Anfrage.".into(),Err(e)=>format!("Kalenderanmeldung fehlgeschlagen: {e}")};
                    let _=write!(stream,"HTTP/1.1 {}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{message}",if matches!(&result,Ok(true)){"200 OK"}else{"400 Bad Request"},message.len());
                    if !matches!(result, Ok(false)) {
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Timeout::from_millis(100))
                }
                Err(_) => return,
            }
        }
    });
    Ok(json!({"url":""}))
}
fn read_callback(stream: &mut TcpStream, nonce: &str) -> Result<Option<String>> {
    stream.set_read_timeout(Some(Timeout::from_secs(3)))?;
    let mut first = String::new();
    BufReader::new((&*stream).take(16 * 1024)).read_line(&mut first)?;
    let mut words = first.split_whitespace();
    if words.next() != Some("GET") {
        return Ok(None);
    }
    let Some(path) = words.next().filter(|s| s.starts_with("/?")) else {
        return Ok(None);
    };
    let u = Url::parse(&format!("http://localhost{path}"))?;
    let args: HashMap<_, _> = u.query_pairs().into_owned().collect();
    if args.get("state").is_none_or(|s| s != nonce) {
        return Ok(None);
    }
    args.get("code")
        .cloned()
        .map(Some)
        .ok_or_else(|| "Anmeldung abgebrochen oder vom Anbieter abgelehnt".into())
}
type TokenCache = Mutex<HashMap<String, (String, Instant)>>;
fn access_cache() -> &'static TokenCache {
    static CACHE: OnceLock<TokenCache> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}
fn expiry(v: &Value) -> Instant {
    Utc::now() + Duration::seconds(v["expires_in"].as_i64().unwrap_or(3600).clamp(60, 86400))
}
fn persist_account(
    db: &Connection,
    user: i64,
    provider: &str,
    token: &Value,
    scopes: &str,
) -> Result<()> {
    let access = string(token, "access_token")?;
    let info_url = if provider == "google" {
        "https://openidconnect.googleapis.com/v1/userinfo"
    } else {
        "https://graph.microsoft.com/v1.0/me"
    };
    let info = request(client()?.get(info_url).bearer_auth(access))?;
    let account = string(&info, if provider == "google" { "sub" } else { "id" })?;
    let email = info["email"]
        .as_str()
        .or(info["mail"].as_str())
        .or(info["userPrincipalName"].as_str());
    let name = info["name"].as_str().or(info["displayName"].as_str());
    let tx = db.unchecked_transaction()?;
    let key:String=tx.query_row("SELECT secret_key FROM desktop_calendar_accounts WHERE provider=? AND user_id=? AND account_id=?",params![provider,user,account],|r|r.get(0)).optional()?.unwrap_or_else(||Uuid::new_v4().to_string());
    let expire = expiry(token);
    tx.execute("INSERT INTO desktop_calendar_accounts(provider,user_id,account_id,email,display_name,secret_key,expires_at,scope)
        VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(provider,user_id,account_id) DO UPDATE SET email=excluded.email,display_name=excluded.display_name,
        expires_at=excluded.expires_at,scope=excluded.scope",params![provider,user,account,email,name,key,iso(expire),token["scope"].as_str().unwrap_or(scopes)])?;
    if let Some(refresh) = token["refresh_token"].as_str() {
        entry(&key)?.set_password(refresh)?;
    } else {
        entry(&key)?.get_password()?;
    }
    tx.commit()?;
    access_cache()
        .lock()
        .map_err(|_| "Kalenderkonto beschäftigt")?
        .insert(key, (access.to_owned(), expire));
    Ok(())
}
pub(super) fn token(db: &Connection, user: i64, provider: &str, id: i64) -> Result<String> {
    if !matches!(provider, "outlook" | "google") {
        return Err("Unbekannter Kalenderanbieter".into());
    }
    let key:String=db.query_row("SELECT secret_key FROM desktop_calendar_accounts WHERE id=? AND user_id=? AND provider=? AND expires_at IS NOT NULL",params![id,user,provider],|r|r.get(0))
        .optional()?.ok_or("Kalenderkonto erneut verbinden")?;
    let mut cache = access_cache().lock().map_err(|_| "Token-Sperre belegt")?;
    if let Some((token, until)) = cache.get(&key) {
        if *until > Utc::now() + Duration::seconds(60) {
            return Ok(token.clone());
        }
    }
    let cfg = config(db, provider)?;
    let secret = entry(&key)?;
    let refresh = secret.get_password()?;
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("client_id", cfg.client.as_str()),
        ("refresh_token", &refresh),
    ];
    if let Some(s) = &cfg.secret {
        form.push(("client_secret", s));
    }
    let response = request(client()?.post(cfg.token).form(&form))?;
    let token = string(&response, "access_token")?.to_owned();
    let until = expiry(&response);
    if let Some(refresh) = response["refresh_token"].as_str() {
        secret.set_password(refresh)?;
    }
    db.execute(
        "UPDATE desktop_calendar_accounts SET expires_at=? WHERE id=?",
        params![iso(until), id],
    )?;
    cache.insert(key, (token.clone(), until));
    Ok(token)
}

fn graph_time(data: &Value) -> Result<Instant> {
    let raw = string(data, "dateTime")?;
    parse(raw).or_else(|_| parse(&format!("{raw}Z")))
}
fn fetch_outlook(
    db: &Connection,
    user: i64,
    id: i64,
    from: Instant,
    to: Instant,
    label: &str,
    color: &str,
) -> Result<Vec<Value>> {
    let token = token(db, user, "outlook", id)?;
    let mut url = Url::parse(&format!("{GRAPH}/me/calendarView"))?;
    url.query_pairs_mut().extend_pairs([
        ("startDateTime", iso(from).as_str()),
        ("endDateTime", iso(to).as_str()),
        ("$top", "200"),
        (
            "$select",
            "id,subject,bodyPreview,location,start,end,isAllDay",
        ),
    ]);
    let http = client()?;
    let mut out = Vec::new();
    loop {
        let page = request(
            http.get(url)
                .bearer_auth(&token)
                .header("Prefer", "outlook.timezone=\"UTC\""),
        )?;
        for v in page["value"]
            .as_array()
            .ok_or("Ungültige Outlook-Antwort")?
        {
            let start = graph_time(&v["start"])?;
            let all = v["isAllDay"] == true;
            let end = graph_time(&v["end"])?;
            let inclusive_end = if all && end > start && end.time() == chrono::NaiveTime::MIN {
                if end - start == Duration::days(1) {
                    None
                } else {
                    Some(end - Duration::days(1))
                }
            } else {
                Some(end)
            };
            let external = string(v, "id")?;
            out.push(json!({"id":0,"occurrenceId":format!("outlook:{id}:{external}:{}",iso(start)),"source":"outlook",
                "externalId":external,"title":v["subject"].as_str().unwrap_or("Outlook-Termin"),"description":v["bodyPreview"],"location":v["location"]["displayName"],
                "startAt":iso(start),"endAt":inclusive_end.map(iso),"allDay":all,"tag":{"id":0,"name":label,"color":color,"sortOrder":0},"persons":[],"person":null,
                "recurrence":null,"createdAt":iso(start),"updatedAt":iso(start)}));
        }
        let Some(next) = page["@odata.nextLink"].as_str() else {
            break;
        };
        url = Url::parse(next)?;
        if url.scheme() != "https" || url.host_str() != Some("graph.microsoft.com") {
            return Err("Ungültige Outlook-Folgeseite".into());
        }
    }
    Ok(out)
}

pub(super) fn outlook_events(
    db: &Connection,
    cal: i64,
    from: Instant,
    to: Instant,
) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT a.id,a.user_id,COALESCE(a.display_name,a.email,'Outlook'),a.color FROM desktop_calendar_accounts a
        JOIN users u ON a.user_id=u.id WHERE u.calendar_id=? AND u.is_admin AND a.provider='outlook' AND a.expires_at IS NOT NULL")?;
    let accounts = stmt
        .query_map([cal], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, user, label, color) in accounts {
        let start = iso(from);
        let end = iso(to);
        let cached=db.query_row("SELECT events,fetched_at FROM desktop_calendar_cache WHERE connection_id=? AND range_start=? AND range_end=?",params![id,start,end],
            |r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional()?;
        let fresh = cached
            .as_ref()
            .is_some_and(|(_, at)| *at + 120 > Utc::now().timestamp());
        if !fresh {
            if let Ok(rows) = fetch_outlook(db, user, id, from, to, &label, &color) {
                db.execute("INSERT OR REPLACE INTO desktop_calendar_cache(connection_id,range_start,range_end,fetched_at,events) VALUES(?,?,?,?,?)",
                    params![id,start,end,Utc::now().timestamp(),serde_json::to_string(&rows)?])?;
                db.execute("DELETE FROM desktop_calendar_cache WHERE connection_id=? AND rowid NOT IN (SELECT rowid FROM desktop_calendar_cache WHERE connection_id=? ORDER BY fetched_at DESC LIMIT 50)",params![id,id])?;
                out.extend(rows);
                continue;
            }
        }
        if let Some((text, _)) = cached {
            out.extend(serde_json::from_str::<Vec<Value>>(&text)?);
        }
    }
    Ok(out)
}
