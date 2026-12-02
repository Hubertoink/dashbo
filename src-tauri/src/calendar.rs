//! Desktop calendar API. Event mutations and recurrence exceptions share a transaction.
mod feeds;
mod hosted;
mod oauth;
mod sync;
#[cfg(test)]
mod tests;

use chrono::{DateTime, Datelike, Duration, SecondsFormat, Utc};
use jiff::{tz::TimeZone, Span, Timestamp};
use reqwest::Url;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
type Instant = DateTime<Utc>;

fn iso(time: Instant) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}
fn parse(s: &str) -> Result<Instant> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}
fn number(v: &Value, name: &str) -> Result<i64> {
    v[name]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("{name} fehlt").into())
}
fn string<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v[name]
        .as_str()
        .ok_or_else(|| format!("{name} fehlt").into())
}

pub fn initialize(db: &Connection) -> std::result::Result<(), String> {
    (|| -> Result<()> {
        let tx = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("calendar/schema.sql"))?;
        let has_zone: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('events') WHERE name='recurrence_time_zone')", [], |row| row.get(0))?;
        if !has_zone {
            tx.execute_batch("ALTER TABLE events ADD COLUMN recurrence_time_zone TEXT")?;
        }
        tx.commit()?;
        Ok(())
    })()
    .map_err(|e| e.to_string())
}

pub fn start_services(db: &Connection) {
    feeds::restore(db);
}

pub fn handle(
    db: &Connection,
    profile: i64,
    calendar: i64,
    method: &str,
    path: &str,
    body: &Value,
) -> std::result::Result<Value, String> {
    dispatch(db, profile, calendar, method, path, body).map_err(|e| e.to_string())
}

fn dispatch(
    db: &Connection,
    profile: i64,
    calendar: i64,
    method: &str,
    path: &str,
    body: &Value,
) -> Result<Value> {
    let url = Url::parse(&format!("http://localhost{path}"))?;
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    if parts.first() == Some(&"calendar-sync") {
        let admin: bool = db.query_row(
            "SELECT is_admin FROM users WHERE id=? AND calendar_id=?",
            params![profile, calendar],
            |r| r.get(0),
        )?;
        if !admin {
            return Err("Nur Kalenderadmins können die Synchronisierung verwalten.".into());
        }
    }
    match (method, parts.as_slice()) {
        ("GET", ["events"]) => {
            sync::wake(db, calendar);
            let from = query
                .get("from")
                .map(|v| parse(v))
                .transpose()?
                .unwrap_or_else(|| Utc::now() - Duration::days(7));
            let to = query
                .get("to")
                .map(|v| parse(v))
                .transpose()?
                .unwrap_or_else(|| Utc::now() + Duration::days(30));
            let mut rows = occurrences(db, calendar, from, to)?;
            rows.extend(oauth::outlook_events(db, calendar, from, to)?);
            rows.extend(hosted::events(
                db,
                profile,
                from,
                to,
                query.get("fresh").is_some_and(|v| v == "1"),
            )?);
            remove_outlook_duplicates(&mut rows);
            rows.sort_by(|a, b| a["startAt"].as_str().cmp(&b["startAt"].as_str()));
            Ok(rows.into())
        }
        ("POST", ["events"]) | ("PUT" | "DELETE", ["events", _]) => {
            let tx =
                rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
            let id = parts.get(1).map(|s| s.parse::<i64>()).transpose()?;
            let result = mutate(&tx, profile, calendar, id, method, body, &query)?;
            sync::mark_pending(&tx, calendar)?;
            tx.commit()?;
            sync::wake(db, calendar);
            Ok(result)
        }
        (_, ["outlook", "dashbohub", tail @ ..]) => {
            hosted::handle(db, profile, method, tail, &query, body)
        }
        (_, ["outlook" | "google", ..]) => oauth::handle(db, profile, method, &parts, body),
        (_, ["calendar-sync", "config"]) => {
            let owner: bool =
                db.query_row("SELECT super_admin FROM users WHERE id=?", [profile], |r| {
                    r.get(0)
                })?;
            if method == "PUT" && !owner {
                return Err("Nur der Hauptadmin kann Desktop-Registrierungen ändern".into());
            }
            let mut config = oauth::configure(db, method, body)?;
            config["canEdit"] = owner.into();
            Ok(config)
        }
        (_, ["calendar-sync", "targets", ..]) => {
            sync::handle(db, profile, calendar, method, &parts, body)
        }
        (_, ["calendar-sync", ..]) => feeds::handle(db, calendar, method, &parts),
        _ => Err("Unbekannter Kalenderaufruf".into()),
    }
}

fn remove_outlook_duplicates(events: &mut Vec<Value>) {
    // Both publishing implementations include this marker in the provider body.
    // Outlook can truncate bodyPreview, so an unmarked item stays independently visible.
    let mut originals = HashSet::new();
    for row in events
        .iter()
        .filter(|v| matches!(v["source"].as_str(), Some("web" | "dashbo")))
    {
        let (Some(id), Some(s), Some(title)) = (
            row["id"].as_i64(),
            row["startAt"].as_str(),
            row["title"].as_str(),
        ) else {
            continue;
        };
        let Ok(start) = parse(s) else { continue };
        let key = if row["recurrence"].is_null() {
            format!("event:{id}")
        } else {
            format!("occurrence:{id}:{}", iso(start))
        };
        if row["allDay"] == true {
            originals.insert((key.clone(), title.to_owned(), feeds::day(start).to_string()));
            originals.insert((key, title.to_owned(), start.date_naive().to_string()));
        } else {
            originals.insert((key, title.to_owned(), start.timestamp().to_string()));
        }
    }
    let mut outlook_ids = HashSet::new();
    events.retain(|row| {
        if row["source"] != "outlook" {
            return true;
        }
        let marker = row["description"]
            .as_str()
            .and_then(|s| s.rsplit_once("Dashbo Sync-ID: "))
            .map(|(_, key)| key.trim());
        if let (Some(key), Some(title), Some(start)) = (
            marker,
            row["title"].as_str(),
            row["startAt"].as_str().and_then(|s| parse(s).ok()),
        ) {
            let time = if row["allDay"] == true {
                start.date_naive().to_string()
            } else {
                start.timestamp().to_string()
            };
            if originals.contains(&(key.to_owned(), title.to_owned(), time)) {
                return false;
            }
        }
        match (row["externalId"].as_str(), row["startAt"].as_str()) {
            (Some(id), Some(time)) => outlook_ids.insert((id.to_owned(), time.to_owned())),
            _ => true,
        }
    });
}

fn base_events(db: &Connection, calendar: i64, id: Option<i64>) -> Result<Vec<Value>> {
    let mut stmt = db.prepare("SELECT e.id,e.title,e.description,e.location,e.start_at,e.end_at,e.all_day,
        e.recurrence_freq,e.recurrence_interval,e.recurrence_until,e.created_at,e.updated_at,t.id,t.name,t.color,
        COALESCE(p.id,legacy.id),COALESCE(p.name,legacy.name),COALESCE(p.color,legacy.color),e.recurrence_time_zone,parent.recurrence_time_zone
        FROM events e LEFT JOIN tags t ON t.id=e.tag_id AND t.calendar_id=e.calendar_id
        LEFT JOIN event_recurrence_exceptions x ON x.replacement_event_id=e.id AND x.calendar_id=e.calendar_id
        LEFT JOIN events parent ON parent.id=x.event_id AND parent.calendar_id=e.calendar_id
        LEFT JOIN event_persons ep ON ep.event_id=e.id
        LEFT JOIN persons p ON p.id=ep.person_id AND p.calendar_id=e.calendar_id
        LEFT JOIN persons legacy ON ep.person_id IS NULL AND legacy.id=e.person_id AND legacy.calendar_id=e.calendar_id
        WHERE e.calendar_id=?1 AND (?2 IS NULL OR e.id=?2) ORDER BY e.id,p.sort_order,p.name")?;
    let mut rows = stmt.query(params![calendar, id])?;
    let mut map = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        if let std::collections::btree_map::Entry::Vacant(slot) = map.entry(id) {
            let start = iso(parse(&r.get::<_, String>(4)?)?);
            let end = r
                .get::<_, Option<String>>(5)?
                .map(|s| parse(&s).map(iso))
                .transpose()?;
            let freq: Option<String> = r.get(7)?;
            let interval: i64 = r.get(8)?;
            let until: Option<String> = r.get(9)?;
            let zone: Option<String> = r.get(18)?;
            let tag_id: Option<i64> = r.get(12)?;
            let tag_name: Option<String> = r.get(13)?;
            let tag_color: Option<String> = r.get(14)?;
            let item = slot.insert(json!({
                "id":id,"occurrenceId":format!("{id}:{start}"),"source":"dashbo",
                "title":r.get::<_,String>(1)?,"description":r.get::<_,Option<String>>(2)?,
                "location":r.get::<_,Option<String>>(3)?,"startAt":start,"endAt":end,"allDay":r.get::<_,bool>(6)?,
                "recurrence":freq.map(|f|json!({"freq":f,"interval":interval,"until":until,"timeZone":zone})),
                "createdAt":r.get::<_,String>(10)?,"updatedAt":r.get::<_,String>(11)?,
                "tag":tag_id.map(|t|json!({"id":t,"name":tag_name,"color":tag_color})),
                "persons":[],"person":Value::Null
            }));
            if let Some(zone) = r.get::<_, Option<String>>(19)? {
                item["parentTimeZone"] = zone.into();
            }
        }
        if let Some(pid) = r.get::<_, Option<i64>>(15)? {
            let item =
                json!({"id":pid,"name":r.get::<_,String>(16)?,"color":r.get::<_,String>(17)?});
            let event = map.get_mut(&id).unwrap();
            if event["person"].is_null() {
                event["person"] = item.clone();
            }
            event["persons"].as_array_mut().unwrap().push(item);
        }
    }
    Ok(map.into_values().collect())
}
fn base(db: &Connection, calendar: i64, id: i64) -> Result<Value> {
    base_events(db, calendar, Some(id))?
        .pop()
        .ok_or_else(|| "Termin nicht gefunden".into())
}

fn exceptions(db: &Connection, calendar: i64) -> Result<HashMap<i64, HashSet<Instant>>> {
    let mut stmt = db.prepare(
        "SELECT event_id, occurrence_start_at FROM event_recurrence_exceptions WHERE calendar_id=?",
    )?;
    let mut rows = stmt.query([calendar])?;
    let mut map = HashMap::<i64, HashSet<Instant>>::new();
    while let Some(r) = rows.next()? {
        map.entry(r.get(0)?)
            .or_default()
            .insert(parse(&r.get::<_, String>(1)?)?);
    }
    Ok(map)
}

fn civil_time(time: Instant, zone: &TimeZone) -> Result<jiff::civil::DateTime> {
    Ok(zone.to_datetime(Timestamp::from_millisecond(time.timestamp_millis())?))
}

fn resolve_time(time: jiff::civil::DateTime, zone: &TimeZone) -> Result<Instant> {
    Instant::from_timestamp_millis(zone.to_timestamp(time)?.as_millisecond())
        .ok_or_else(|| "Ungültige Terminzeit".into())
}

fn occurrences(db: &Connection, calendar: i64, from: Instant, to: Instant) -> Result<Vec<Value>> {
    if to < from {
        return Err("Ungültiger Zeitraum".into());
    }
    let skipped = exceptions(db, calendar)?;
    let mut out = Vec::new();
    for e in base_events(db, calendar, None)? {
        let start = parse(string(&e, "startAt")?)?;
        let end = e["endAt"].as_str().map(parse).transpose()?;
        if e["recurrence"].is_null() {
            if start <= to && end.unwrap_or(start) >= from {
                out.push(e);
            }
            continue;
        }
        let rec = &e["recurrence"];
        let until = rec["until"]
            .as_str()
            .map(parse)
            .transpose()?
            .unwrap_or(to)
            .min(to);
        let id = number(&e, "id")?;
        let step = rec["interval"].as_u64().unwrap_or(1).max(1);
        let weekly = rec["freq"] == "weekly";
        let duration = end.map(|t| t - start);
        let zone = TimeZone::get(rec["timeZone"].as_str().unwrap_or("UTC"))?;
        let anchor = civil_time(start, &zone)?;
        let wall_duration = end
            .map(|t| civil_time(t, &zone).map(|local| local - anchor))
            .transpose()?;
        let earliest = from
            .checked_sub_signed(duration.unwrap_or_default())
            .unwrap_or(from);
        let rough = if weekly {
            (earliest - start).num_weeks()
        } else {
            i64::from(
                (earliest.year() - start.year()) * 12 + earliest.month() as i32
                    - start.month() as i32,
            )
        };
        let mut n = (rough.max(0) as u64 / step).saturating_sub(1);
        while let Some(offset) = n.checked_mul(step).and_then(|v| u32::try_from(v).ok()) {
            let shift = if weekly {
                Span::new().try_weeks(offset)
            } else {
                Span::new().try_months(offset)
            };
            let Ok(local) = shift.and_then(|span| anchor.checked_add(span)) else {
                break;
            };
            let time = if offset == 0 {
                start
            } else {
                resolve_time(local, &zone)?
            };
            if time > until {
                break;
            }
            let end = if offset == 0 {
                end
            } else if let Some(span) = wall_duration {
                let wall_end = resolve_time(local.checked_add(span)?, &zone)?;
                Some(if wall_end < time {
                    time + duration.unwrap_or_default()
                } else {
                    wall_end
                })
            } else {
                None
            };
            if end.unwrap_or(time) >= from
                && !skipped.get(&id).is_some_and(|set| set.contains(&time))
            {
                let mut occurrence = e.clone();
                occurrence["seriesStartAt"] = e["startAt"].clone();
                occurrence["seriesEndAt"] = e["endAt"].clone();
                occurrence["startAt"] = iso(time).into();
                occurrence["endAt"] = json!(end.map(iso));
                occurrence["occurrenceId"] = format!("{id}:{}", iso(time)).into();
                out.push(occurrence);
            }
            n += 1;
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventInput {
    title: String,
    description: Option<String>,
    location: Option<String>,
    start_at: String,
    end_at: Option<String>,
    #[serde(default)]
    all_day: bool,
    tag_id: Option<i64>,
    person_ids: Option<Vec<i64>>,
    recurrence: Option<String>,
    recurrence_interval: Option<i32>,
    recurrence_until: Option<String>,
    recurrence_time_zone: Option<String>,
}
fn save(
    db: &Connection,
    profile: i64,
    calendar: i64,
    id: Option<i64>,
    input: Value,
) -> Result<Value> {
    let e: EventInput = serde_json::from_value(input)?;
    if e.title.trim().is_empty()
        || e.title.chars().count() > 200
        || e.description
            .as_ref()
            .is_some_and(|s| s.chars().count() > 2000)
        || e.location.as_ref().is_some_and(|s| s.chars().count() > 200)
    {
        return Err("Titel, Beschreibung oder Ort ist ungültig".into());
    }
    if e.recurrence
        .as_deref()
        .is_some_and(|s| !matches!(s, "monthly" | "weekly"))
    {
        return Err("Unbekannte Wiederholung".into());
    }
    let start = parse(&e.start_at)?;
    let end = e.end_at.as_deref().map(parse).transpose()?;
    let interval = e.recurrence_interval.unwrap_or(1);
    let until = e.recurrence_until.as_deref().map(parse).transpose()?;
    if interval < 1
        || until.is_some_and(|t| t < start)
        || (e.recurrence.is_none()
            && (interval != 1 || until.is_some() || e.recurrence_time_zone.is_some()))
    {
        return Err("Intervall oder Ende der Terminserie ist ungültig".into());
    }
    if let Some(zone) = &e.recurrence_time_zone {
        TimeZone::get(zone).map_err(|_| "Unbekannte Zeitzone für die Terminserie")?;
    }
    if end.is_some_and(|t| t < start) {
        return Err("Ende liegt vor dem Beginn".into());
    }
    let mut persons = e.person_ids.unwrap_or_default();
    let mut seen = HashSet::new();
    persons.retain(|v| seen.insert(*v));
    if persons.len() > 20 {
        return Err("Höchstens 20 Personen pro Termin".into());
    }
    for (table, ids) in [
        ("tags", e.tag_id.as_slice()),
        ("persons", persons.as_slice()),
    ] {
        let mut q = db.prepare(&format!(
            "SELECT 1 FROM {table} WHERE id=? AND calendar_id=?"
        ))?;
        for key in ids {
            if !q.exists(params![key, calendar])? {
                return Err("Zuordnung gehört zu einem anderen Kalender".into());
            }
        }
    }
    let now = iso(Utc::now());
    let insert = id.is_none();
    let id = if let Some(id) = id {
        id
    } else {
        db.execute("INSERT INTO events(calendar_id,user_id,title,start_at,created_at,updated_at) VALUES(?,?,?,?,?,?)",
        params![calendar,profile,e.title,iso(start),now,now])?;
        db.last_insert_rowid()
    };
    db.execute("UPDATE events SET title=?,description=?,location=?,start_at=?,end_at=?,all_day=?,tag_id=?,person_id=?,recurrence_freq=?,recurrence_interval=?,recurrence_until=?,recurrence_time_zone=?,updated_at=? WHERE id=? AND calendar_id=?",
        params![e.title.trim(),e.description,e.location,iso(start),end.map(iso),e.all_day,e.tag_id,persons.first(),e.recurrence,interval,until.map(iso),e.recurrence_time_zone,now,id,calendar])?;
    if !insert {
        db.execute("DELETE FROM event_persons WHERE event_id=?", [id])?;
    }
    for pid in persons {
        db.execute(
            "INSERT INTO event_persons(event_id,person_id) VALUES(?,?)",
            params![id, pid],
        )?;
    }
    base(db, calendar, id)
}

fn next_revision(event: &Value) -> String {
    let now = Utc::now();
    iso(event["updatedAt"]
        .as_str()
        .and_then(|value| parse(value).ok())
        .and_then(|t| t.checked_add_signed(Duration::milliseconds(1)))
        .map_or(now, |later| later.max(now)))
}

fn move_exceptions(db: &Connection, calendar: i64, old: &Value, new_start: Instant) -> Result<()> {
    let id = number(old, "id")?;
    let mut statement = db.prepare("SELECT occurrence_start_at,replacement_event_id FROM event_recurrence_exceptions WHERE calendar_id=? AND event_id=?")?;
    let exceptions = statement
        .query_map(params![calendar, id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if exceptions.is_empty() {
        return Ok(());
    }
    let rule = &old["recurrence"];
    let zone = TimeZone::get(rule["timeZone"].as_str().unwrap_or("UTC"))?;
    let anchor = civil_time(parse(string(old, "startAt")?)?, &zone)?;
    let target = civil_time(new_start, &zone)?;
    db.execute(
        "DELETE FROM event_recurrence_exceptions WHERE calendar_id=? AND event_id=?",
        params![calendar, id],
    )?;
    for (start, replacement) in exceptions {
        let occurrence = civil_time(parse(&start)?, &zone)?;
        let offset = if rule["freq"] == "weekly" {
            let days = anchor.date().until(occurrence.date())?.get_days();
            Span::new().try_weeks((f64::from(days) / 7.0).round() as i64)?
        } else {
            Span::new().try_months(
                12 * (i32::from(occurrence.year()) - i32::from(anchor.year()))
                    + i32::from(occurrence.month())
                    - i32::from(anchor.month()),
            )?
        };
        let moved = if offset.is_zero() {
            new_start
        } else {
            resolve_time(target.checked_add(offset)?, &zone)?
        };
        db.execute("INSERT INTO event_recurrence_exceptions(calendar_id,event_id,occurrence_start_at,replacement_event_id) VALUES(?,?,?,?)",params![calendar,id,iso(moved),replacement])?;
    }
    Ok(())
}

fn mutate(
    db: &Connection,
    profile: i64,
    calendar: i64,
    id: Option<i64>,
    method: &str,
    body: &Value,
    query: &HashMap<String, String>,
) -> Result<Value> {
    let Some(id) = id else {
        let mut data = body.clone();
        if data.get("personIds").is_none() {
            data["personIds"] = json!(data["personId"].as_i64().into_iter().collect::<Vec<_>>());
        }
        return save(db, profile, calendar, None, data);
    };
    let event = base(db, calendar, id)?;
    let expected = body["expectedUpdatedAt"]
        .as_str()
        .or_else(|| query.get("expectedUpdatedAt").map(String::as_str));
    if expected.is_some_and(|version| event["updatedAt"].as_str() != Some(version)) {
        return Err("Der Termin wurde inzwischen geändert. Bitte erneut auswählen.".into());
    }
    let single = if method == "DELETE" {
        query.get("scope").is_some_and(|s| s == "occurrence")
    } else {
        body["scope"] == "occurrence"
    };
    let mut input = json!({"title":event["title"],"description":event["description"],"location":event["location"],
        "startAt":event["startAt"],"endAt":event["endAt"],"allDay":event["allDay"],"tagId":event["tag"]["id"],
        "personIds":event["persons"].as_array().unwrap().iter().map(|p|p["id"].clone()).collect::<Vec<_>>(),
        "recurrence":event["recurrence"]["freq"],"recurrenceInterval":event["recurrence"]["interval"],
        "recurrenceUntil":event["recurrence"]["until"],"recurrenceTimeZone":event["recurrence"]["timeZone"]});
    let mut dest = Some(id);
    let mut occ = None;
    if single {
        if event["recurrence"].is_null() {
            return Err("Termin ist keine Serie".into());
        }
        let raw = query
            .get("occurrenceStartAt")
            .map(String::as_str)
            .or_else(|| body["occurrenceStartAt"].as_str())
            .ok_or("Vorkommen fehlt")?;
        let t = parse(raw)?;
        let canonical = iso(t);
        let existing:Option<Option<i64>>=db.query_row("SELECT replacement_event_id FROM event_recurrence_exceptions WHERE calendar_id=? AND event_id=? AND julianday(occurrence_start_at)=julianday(?)",
            params![calendar,id,canonical],|r|r.get(0)).optional()?;
        let hit = occurrences(db, calendar, t, t)?
            .into_iter()
            .find(|e| e["id"] == id && e["startAt"] == canonical);
        if (expected.is_some() && existing.is_some()) || (existing.is_none() && hit.is_none()) {
            return Err("Vorkommen gehört nicht zur Serie".into());
        }
        db.execute("DELETE FROM event_recurrence_exceptions WHERE event_id=? AND julianday(occurrence_start_at)=julianday(?)", params![id,canonical])?;
        dest = existing.flatten();
        input["startAt"] = canonical.clone().into();
        if let Some(hit) = hit {
            input["endAt"] = hit["endAt"].clone();
        } else if let Some(dest) = dest {
            input["endAt"] = base(db, calendar, dest)?["endAt"].clone();
        } else if let Some(end) = event["endAt"].as_str() {
            input["endAt"] = iso(t + (parse(end)? - parse(string(&event, "startAt")?)?)).into();
        }
        occ = Some(canonical);
    }
    let result = if method == "DELETE" {
        if let Some(d) = dest {
            if !single {
                db.execute("DELETE FROM events WHERE calendar_id=? AND id IN (SELECT replacement_event_id FROM event_recurrence_exceptions WHERE event_id=?)",params![calendar,d])?;
            }
            db.execute(
                "DELETE FROM events WHERE id=? AND calendar_id=?",
                params![d, calendar],
            )?;
        }
        Value::Null
    } else {
        for (k, v) in body.as_object().ok_or("Ungültiger Termin")? {
            input[k] = v.clone();
        }
        if body.get("personId").is_some() && body.get("personIds").is_none() {
            input["personIds"] = json!(body["personId"].as_i64().into_iter().collect::<Vec<_>>());
        }
        if single {
            input["recurrence"] = Value::Null;
        }
        if single || body.get("recurrence").is_some_and(Value::is_null) {
            for key in [
                "recurrenceInterval",
                "recurrenceUntil",
                "recurrenceTimeZone",
            ] {
                if single || body.get(key).is_none() {
                    input[key] = Value::Null;
                }
            }
        }
        if !single
            && !event["recurrence"].is_null()
            && input["startAt"] != event["startAt"]
            && input["recurrence"] == event["recurrence"]["freq"]
            && input["recurrenceInterval"] == event["recurrence"]["interval"]
            && input["recurrenceTimeZone"] == event["recurrence"]["timeZone"]
        {
            move_exceptions(db, calendar, &event, parse(string(&input, "startAt")?)?)?;
        }
        let mut saved = save(db, profile, calendar, dest, input)?;
        if !single {
            let version = next_revision(&event);
            db.execute(
                "UPDATE events SET updated_at=? WHERE calendar_id=? AND id=?",
                params![version, calendar, id],
            )?;
            saved["updatedAt"] = version.into();
        }
        saved
    };
    if let Some(occ) = occ {
        db.execute("INSERT INTO event_recurrence_exceptions(calendar_id,event_id,occurrence_start_at,replacement_event_id) VALUES(?,?,?,?)",params![calendar,id,occ,result["id"].as_i64()])?;
        db.execute(
            "UPDATE events SET updated_at=? WHERE calendar_id=? AND id=?",
            params![next_revision(&event), calendar, id],
        )?;
    }
    Ok(result)
}
