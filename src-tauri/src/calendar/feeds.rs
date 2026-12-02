use super::*;
use chrono::Local;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock};
use std::time::Duration as Timeout;
use uuid::Uuid;

pub(super) fn day(time: Instant) -> chrono::NaiveDate {
    time.with_timezone(&Local).date_naive()
}
pub(super) fn description(event: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(desc) = event["description"].as_str().filter(|s| !s.is_empty()) {
        parts.push(desc.to_string());
    }
    if let Some(tag) = event["tag"]["name"].as_str() {
        parts.push(format!("Kategorie: {tag}"));
    }
    if let Some(persons) = event["persons"].as_array() {
        let names = persons
            .iter()
            .filter_map(|p| p["name"].as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if !names.is_empty() {
            parts.push(format!("Personen: {names}"));
        }
    }
    parts.join("\n\n")
}
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}
fn line(output: &mut String, text: &str) {
    let mut bytes = 0;
    for ch in text.chars() {
        if bytes + ch.len_utf8() > 75 {
            output.push_str("\r\n ");
            bytes = 1;
        }
        output.push(ch);
        bytes += ch.len_utf8();
    }
    output.push_str("\r\n");
}
pub(super) fn event_day(time: Instant, zone: Option<&str>) -> Result<chrono::NaiveDate> {
    let Some(zone) = zone else {
        return Ok(day(time));
    };
    let local = civil_time(time, &TimeZone::get(zone)?)?;
    chrono::NaiveDate::from_ymd_opt(
        local.year().into(),
        local.month() as u32,
        local.day() as u32,
    )
    .ok_or_else(|| "Ungültiges lokales Datum".into())
}

fn format_date(time: Instant, all_day: bool, zone: Option<&str>) -> Result<String> {
    if all_day {
        Ok(event_day(time, zone)?.format("%Y%m%d").to_string())
    } else if let Some(zone) = zone {
        Ok(civil_time(time, &TimeZone::get(zone)?)?
            .strftime("%Y%m%dT%H%M%S")
            .to_string())
    } else {
        Ok(time.format("%Y%m%dT%H%M%SZ").to_string())
    }
}

#[derive(Deserialize)]
struct IcalZones {
    zones: HashMap<String, usize>,
    observances: Vec<String>,
}

fn write_zone(out: &mut String, zone: &str) -> Result<()> {
    static TABLE: OnceLock<IcalZones> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../backend/src/services/ical-timezones.json"
        ))
        .expect("eingebettete iCalendar-Zonendaten")
    });
    let rules = table
        .zones
        .get(&zone.to_ascii_lowercase())
        .and_then(|i| table.observances.get(*i))
        .ok_or("Unbekannte iCalendar-Zeitzone")?;
    line(out, "BEGIN:VTIMEZONE");
    line(out, &format!("TZID:{zone}"));
    for rule in rules.lines() {
        line(out, rule);
    }
    line(out, "END:VTIMEZONE");
    Ok(())
}
pub(super) fn render(db: &Connection, cal: i64) -> Result<String> {
    let mut output=String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Dashbohub//Kalender//DE\r\nCALSCALE:GREGORIAN\r\n");
    let skips = exceptions(db, cal)?;
    let events = base_events(db, cal, None)?;
    let zones: std::collections::BTreeSet<_> = events
        .iter()
        .filter(|e| e["allDay"] != true)
        .filter_map(|e| e["recurrence"]["timeZone"].as_str())
        .collect();
    for zone in zones {
        write_zone(&mut output, zone)?;
    }
    for e in events {
        let id = number(&e, "id")?;
        let start = parse(string(&e, "startAt")?)?;
        let end = e["endAt"].as_str().map(parse).transpose()?;
        let all_day = e["allDay"] == true;
        let zone = e["recurrence"]["timeZone"]
            .as_str()
            .or_else(|| all_day.then(|| e["parentTimeZone"].as_str()).flatten());
        let kind = if all_day {
            ";VALUE=DATE".into()
        } else {
            zone.map(|z| format!(";TZID={z}")).unwrap_or_default()
        };
        line(&mut output, "BEGIN:VEVENT");
        line(&mut output, &format!("UID:dashbo-{cal}-{id}@dashbo"));
        let stamp = e["updatedAt"]
            .as_str()
            .and_then(|s| parse(s).ok())
            .unwrap_or(start);
        line(
            &mut output,
            &format!("DTSTAMP:{}", format_date(stamp, false, None)?),
        );
        line(
            &mut output,
            &format!("SUMMARY:{}", escape(string(&e, "title")?)),
        );
        line(
            &mut output,
            &format!("DTSTART{kind}:{}", format_date(start, all_day, zone)?),
        );
        if all_day {
            let exclusive = event_day(end.unwrap_or(start), zone)?
                .succ_opt()
                .ok_or("Ungültiges Enddatum")?;
            line(
                &mut output,
                &format!("DTEND;VALUE=DATE:{}", exclusive.format("%Y%m%d")),
            );
        } else if let Some(t) = end {
            line(
                &mut output,
                &format!("DTEND{kind}:{}", format_date(t, false, zone)?),
            );
        }
        let desc = description(&e);
        if !desc.is_empty() {
            line(&mut output, &format!("DESCRIPTION:{}", escape(&desc)));
        }
        if let Some(loc) = e["location"].as_str() {
            line(&mut output, &format!("LOCATION:{}", escape(loc)));
        }
        if let Some(freq) = e["recurrence"]["freq"].as_str() {
            let mut rule = format!(
                "RRULE:FREQ={};INTERVAL={}",
                freq.to_ascii_uppercase(),
                e["recurrence"]["interval"]
            );
            let anchor = if all_day || zone.is_some() {
                event_day(start, zone)?.day()
            } else {
                start.day()
            };
            if freq == "monthly" && anchor > 28 {
                let days = (28..=anchor)
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                rule.push_str(&format!(";BYMONTHDAY={days};BYSETPOS=-1"));
            }
            if let Some(s) = e["recurrence"]["until"].as_str() {
                rule.push_str(&format!(
                    ";UNTIL={}",
                    format_date(parse(s)?, all_day, zone.filter(|_| all_day))?
                ));
            }
            line(&mut output, &rule);
        }
        if let Some(skipped) = skips.get(&id) {
            let mut dates = skipped
                .iter()
                .map(|t| format_date(*t, all_day, zone))
                .collect::<Result<Vec<_>>>()?;
            dates.sort();
            line(&mut output, &format!("EXDATE{kind}:{}", dates.join(",")));
        }
        line(&mut output, "END:VEVENT");
    }
    line(&mut output, "END:VCALENDAR");
    Ok(output)
}

fn serve(db_path: &str, mut stream: TcpStream) -> Result<()> {
    stream.set_read_timeout(Some(Timeout::from_secs(2)))?;
    stream.set_write_timeout(Some(Timeout::from_secs(3)))?;
    let mut first = String::new();
    BufReader::new((&stream).take(2048)).read_line(&mut first)?;
    let fields: Vec<_> = first.split_whitespace().collect();
    let mut data = None;
    if let ["GET" | "HEAD", path, "HTTP/1.1" | "HTTP/1.0"] = fields.as_slice() {
        if let Some(token) = path
            .strip_prefix("/api/calendar-sync/feeds/")
            .and_then(|s| s.strip_suffix(".ics"))
        {
            let db =
                Connection::open_with_flags(db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let id:Option<i64>=db.query_row("SELECT calendar_id FROM calendar_sync_feeds WHERE token=? AND disabled_at IS NULL",[token],|r|r.get(0)).optional()?;
            if let Some(id) = id {
                data = Some(render(&db, id)?);
            }
        }
    }
    let status = if data.is_some() {
        "200 OK"
    } else {
        "404 Not Found"
    };
    let data = data.unwrap_or_default();
    write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/calendar; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",data.len())?;
    if fields.first() != Some(&"HEAD") {
        stream.write_all(data.as_bytes())?;
    }
    Ok(())
}

fn listener(db: &Connection) -> Result<String> {
    static RUNNING: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
    let mut running = RUNNING
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| "Feed-Sperre belegt")?;
    let path = db
        .path()
        .filter(|s| !s.is_empty())
        .ok_or("Feed benötigt eine Datenbankdatei")?
        .to_owned();
    if let Some((existing, url)) = running.as_ref() {
        if existing != &path {
            return Err("Ein anderer Dashbo-Datenspeicher veröffentlicht bereits Kalender".into());
        }
        return Ok(url.clone());
    }
    let port = std::env::var("DASHBO_ICS_PORT")
        .unwrap_or_else(|_| "3877".into())
        .parse::<u16>()?;
    let socket = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("Kalenderfeed-Port {port} nicht verfügbar: {e}"))?;
    let url = match std::env::var("DASHBO_ICS_PUBLIC_URL") {
        Ok(value) if !value.is_empty() => {
            let public = Url::parse(&value)?;
            if public.scheme() != "https"
                || public.username() != ""
                || public.password().is_some()
                || public.query().is_some()
                || public.fragment().is_some()
            {
                return Err("DASHBO_ICS_PUBLIC_URL benötigt eine HTTPS-Basisadresse".into());
            }
            value.trim_end_matches('/').to_owned()
        }
        _ => format!("http://127.0.0.1:{}", socket.local_addr()?.port()),
    };
    *running = Some((path.clone(), url.clone()));
    std::thread::spawn(move || {
        for stream in socket.incoming().flatten() {
            let _ = serve(&path, stream);
        }
    });
    Ok(url)
}
pub(super) fn restore(db: &Connection) {
    if db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM calendar_sync_feeds WHERE disabled_at IS NULL)",
            [],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    {
        let _ = listener(db);
    }
}
pub(super) fn handle(db: &Connection, cal: i64, method: &str, parts: &[&str]) -> Result<Value> {
    let now = iso(Utc::now());
    match (method, parts) {
        ("GET", ["calendar-sync", "export"]) => return Ok(json!({"ics":render(db,cal)?})),
        ("GET", ["calendar-sync", "feed"]) => {}
        ("POST", ["calendar-sync", "feed"]) | ("POST", ["calendar-sync", "feed", "regenerate"]) => {
            listener(db)?;
            let regenerate = parts.len() > 2;
            db.execute("INSERT INTO calendar_sync_feeds(calendar_id,token,created_at,updated_at) VALUES(?1,?2,?3,?3)
                ON CONFLICT(calendar_id) DO UPDATE SET token=CASE WHEN disabled_at IS NULL AND NOT ?4 THEN token ELSE excluded.token END,
                updated_at=excluded.updated_at,disabled_at=NULL",params![cal,Uuid::new_v4().simple().to_string(),now,regenerate])?;
        }
        ("DELETE", ["calendar-sync", "feed"]) => {
            db.execute(
                "UPDATE calendar_sync_feeds SET disabled_at=?,updated_at=? WHERE calendar_id=?",
                params![now, now, cal],
            )?;
        }
        _ => return Err("Unbekannter Feed-Aufruf".into()),
    }
    let row=db.query_row("SELECT token,created_at,updated_at,disabled_at FROM calendar_sync_feeds WHERE calendar_id=?",[cal],
        |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?))).optional()?;
    if let Some((token, created, updated, None)) = row {
        let url = format!("{}/api/calendar-sync/feeds/{token}.ics", listener(db)?);
        return Ok(
            json!({"enabled":true,"url":url,"webcalUrl":format!("webcal:{}",url.split_once(':').unwrap().1),"createdAt":created,"updatedAt":updated,"disabledAt":null}),
        );
    }
    Ok(
        json!({"enabled":false,"url":null,"webcalUrl":null,"createdAt":null,"updatedAt":null,"disabledAt":null}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoned_series_publish_dates_rules_and_exceptions_in_matching_types() {
        let c = super::super::tests::setup();
        let timed = json!({"title":"Tennis","startAt":"2026-10-13T16:00:00Z","endAt":"2026-10-13T17:00:00Z",
            "recurrence":"weekly","recurrenceInterval":2,"recurrenceTimeZone":"Europe/Berlin","recurrenceUntil":"2026-11-10T22:59:59.999Z"});
        let weekend = json!({"title":"Wochenende","startAt":"2026-03-27T23:00:00Z","endAt":"2026-03-29T21:59:59.999Z","allDay":true,
            "recurrence":"weekly","recurrenceTimeZone":"Europe/Berlin","recurrenceUntil":"2026-04-03T22:30:00Z"});
        let q = HashMap::new();
        for event in [timed, weekend] {
            mutate(&c, 1, 1, None, "POST", &event, &q).unwrap();
        }
        mutate(&c, 1, 1, Some(1), "PUT", &json!({"scope":"occurrence","occurrenceStartAt":"2026-10-27T17:00:00Z","title":"Ersatz"}), &q).unwrap();
        mutate(&c, 1, 1, Some(2), "PUT", &json!({"scope":"occurrence","occurrenceStartAt":"2026-04-03T22:00:00Z","title":"Ostern"}), &q).unwrap();
        let ics = render(&c, 1).unwrap();
        for line in [
            "TZID:Europe/Berlin",
            "BEGIN:STANDARD",
            "BEGIN:DAYLIGHT",
            "DTSTART;TZID=Europe/Berlin:20261013T180000",
            "DTEND;TZID=Europe/Berlin:20261013T190000",
            "RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20261110T225959Z",
            "EXDATE;TZID=Europe/Berlin:20261027T180000",
            "DTSTART;VALUE=DATE:20260328",
            "DTEND;VALUE=DATE:20260330",
            "EXDATE;VALUE=DATE:20260404",
            "RRULE:FREQ=WEEKLY;INTERVAL=1;UNTIL=20260404",
            "DTSTART;VALUE=DATE:20260404",
        ] {
            assert!(ics.lines().any(|l| l == line), "{line}");
        }
        assert_eq!(ics.matches("BEGIN:VTIMEZONE").count(), 1);
    }

    #[test]
    fn feed_serves_only_an_active_token() {
        let path = std::env::temp_dir().join(format!("dashbo-feed-{}.sqlite3", Uuid::new_v4()));
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE calendars(id INTEGER PRIMARY KEY); CREATE TABLE users(id INTEGER PRIMARY KEY);
            CREATE TABLE tags(id INTEGER PRIMARY KEY,name TEXT,color TEXT,calendar_id INTEGER);
            CREATE TABLE persons(id INTEGER PRIMARY KEY,name TEXT,color TEXT,calendar_id INTEGER,sort_order INTEGER);
            INSERT INTO calendars VALUES(1);").unwrap();
        initialize(&db).unwrap();
        db.execute_batch("INSERT INTO calendar_sync_feeds(calendar_id,token,created_at,updated_at) VALUES(1,'sample','now','now');
            INSERT INTO events(calendar_id,title,start_at) VALUES(1,'Probe','2026-03-01T10:00:00Z');").unwrap();
        let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!(
            "http://{}/api/calendar-sync/feeds/sample.ics",
            socket.local_addr().unwrap()
        );
        let worker_path = path.to_str().unwrap().to_owned();
        let worker = std::thread::spawn(move || {
            for stream in socket.incoming().take(2) {
                serve(&worker_path, stream.unwrap()).unwrap();
            }
        });
        let http = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Timeout::from_secs(3))
            .build()
            .unwrap();
        let response = http.get(&url).send().unwrap().error_for_status().unwrap();
        assert!(response.text().unwrap().contains("SUMMARY:Probe\r\n"));
        db.execute("UPDATE calendar_sync_feeds SET disabled_at='now'", [])
            .unwrap();
        assert_eq!(http.get(&url).send().unwrap().status(), 404);
        worker.join().unwrap();
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
