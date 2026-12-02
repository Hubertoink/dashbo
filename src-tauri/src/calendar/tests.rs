use super::*;

#[test]
fn confirmed_series_edits_preserve_exceptions_and_reject_stale_answers() {
    let c = setup();
    let row = handle(&c, 1, 1, "POST", "/events", &json!({"title":"Lesestunde","startAt":"2026-01-31T17:00:00Z","recurrence":"monthly","recurrenceTimeZone":"Europe/Berlin"})).unwrap();
    let patch = json!({"scope":"occurrence","occurrenceStartAt":"2026-02-28T17:00:00Z","startAt":"2026-02-27T17:00:00Z","expectedUpdatedAt":row["updatedAt"]});
    let moved = handle(&c, 1, 1, "PUT", "/events/1", &patch).unwrap();
    assert_ne!(row["id"], moved["id"]);
    assert!(handle(&c, 1, 1, "PUT", "/events/1", &patch).is_err());
    let stale = format!(
        "/events/1?expectedUpdatedAt={}",
        row["updatedAt"].as_str().unwrap()
    );
    assert!(handle(&c, 1, 1, "DELETE", &stale, &Value::Null).is_err());
    let start = parse("2026-02-01T00:00:00Z").unwrap();
    let end = parse("2026-04-01T00:00:00Z").unwrap();
    let march = occurrences(&c, 1, start, end)
        .unwrap()
        .into_iter()
        .find(|e| e["id"] == row["id"])
        .unwrap();
    assert_eq!(march["seriesStartAt"], "2026-01-31T17:00:00.000Z");
    let saved = handle(
        &c,
        1,
        1,
        "PUT",
        "/events/1",
        &json!({"startAt":"2026-01-20T19:00:00Z","expectedUpdatedAt":march["updatedAt"]}),
    )
    .unwrap();
    let rows = occurrences(&c, 1, start, end).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .any(|e| e["startAt"] == "2026-03-20T19:00:00.000Z"));
    assert!(rows.iter().any(|e| e["id"] == moved["id"]));
    let delete = format!(
        "/events/1?expectedUpdatedAt={}",
        saved["updatedAt"].as_str().unwrap()
    );
    handle(&c, 1, 1, "DELETE", &delete, &Value::Null).unwrap();
    assert!(occurrences(&c, 1, start, end).unwrap().is_empty());
}

#[test]
fn mirrored_outlook_rows_require_an_identifiable_original() {
    let web = json!({"id":8,"source":"web","title":"Tennis","startAt":"2026-03-26T14:00:00Z","recurrence":{"freq":"weekly"}});
    let mirror = json!({"id":0,"source":"outlook","title":"Tennis","startAt":"2026-03-26T14:00:00Z","externalId":"m","description":"Personen: Anne\r\n\r\nDashbo Sync-ID: occurrence:8:2026-03-26T14:00:00.000Z"});
    let mut distinct = mirror.clone();
    distinct["externalId"] = "another".into();
    distinct["description"] = "Eigener Outlook-Termin".into();
    let mut events = vec![mirror, distinct.clone(), web.clone(), distinct.clone()];
    remove_outlook_duplicates(&mut events);
    assert_eq!(events, vec![distinct, web]);
}
pub(super) fn setup() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE calendars(id INTEGER PRIMARY KEY,name TEXT);
        CREATE TABLE users(id INTEGER PRIMARY KEY,calendar_id INTEGER,is_admin INTEGER,super_admin INTEGER);
        CREATE TABLE tags(id INTEGER PRIMARY KEY,calendar_id INTEGER,name TEXT,color TEXT);
        CREATE TABLE persons(id INTEGER PRIMARY KEY,calendar_id INTEGER,name TEXT,color TEXT,sort_order INTEGER);
        INSERT INTO calendars VALUES(1,'Familie A'),(2,'Familie B');
        INSERT INTO users VALUES(1,1,1,1),(2,2,1,0),(3,1,0,0);
        INSERT INTO persons VALUES(1,1,'Anna','blue',0),(2,2,'Ben','green',0);
        INSERT INTO tags VALUES(1,1,'Sport','red');").unwrap();
    initialize(&c).unwrap();
    c
}
#[test]
fn series_exceptions_are_atomic_and_family_scoped() {
    let c = setup();
    let event = json!({"title":"Probe","startAt":"2026-03-22T09:00:00+01:00","endAt":"2026-03-22T09:30:00+01:00",
        "recurrence":"weekly","personIds":[1],"tagId":1});
    let created = handle(&c, 1, 1, "POST", "/events", &event).unwrap();
    assert_eq!(created["person"]["name"], "Anna");
    let range = "/events?from=2026-03-22T00:00:00Z&to=2026-03-30T00:00:00Z";
    let rows = handle(&c, 1, 1, "GET", range, &Value::Null).unwrap();
    // Legacy weekly series advance by seven UTC days, also over Berlin's DST transition.
    assert_eq!(rows[1]["startAt"], "2026-03-29T08:00:00.000Z");
    let patch =
        json!({"scope":"occurrence","occurrenceStartAt":rows[1]["startAt"],"title":"Ersatz"});
    let updated = handle(&c, 1, 1, "PUT", "/events/1", &patch).unwrap();
    assert_eq!(updated["endAt"], "2026-03-29T08:30:00.000Z");
    let retried = handle(&c, 1, 1, "PUT", "/events/1", &patch).unwrap();
    assert_eq!(updated["id"], retried["id"]);
    let bad = json!({"scope":"occurrence","occurrenceStartAt":rows[1]["startAt"],"personIds":[2]});
    assert!(handle(&c, 1, 1, "PUT", "/events/1", &bad).is_err());
    let after = handle(&c, 1, 1, "GET", range, &Value::Null).unwrap();
    assert_eq!(after.as_array().unwrap().len(), 2);
    assert_eq!(after[1]["title"], "Ersatz");
    assert_eq!(
        handle(&c, 2, 2, "GET", range, &Value::Null).unwrap(),
        json!([])
    );
    assert!(handle(&c, 2, 2, "DELETE", "/events/1", &Value::Null).is_err());
    let ics = feeds::render(&c, 1).unwrap();
    assert!(ics.contains("EXDATE:20260329T080000Z\r\n"));
    assert!(ics.contains("SUMMARY:Ersatz\r\n"));
    handle(
        &c,
        1,
        1,
        "DELETE",
        "/events/1?scope=occurrence&occurrenceStartAt=2026-03-29T08%3A00%3A00.000Z",
        &Value::Null,
    )
    .unwrap();
    assert_eq!(
        handle(&c, 1, 1, "GET", range, &Value::Null)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    handle(&c, 1, 1, "DELETE", "/events/1", &Value::Null).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT COUNT(*) FROM event_recurrence_exceptions",
            [],
            |r| r.get::<_, usize>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn monthly_range_is_stable_and_ics_uses_exclusive_end() {
    use chrono::{Local, TimeZone};
    let c = setup();
    let start = Local
        .with_ymd_and_hms(2026, 1, 31, 0, 0, 0)
        .single()
        .unwrap();
    let e = json!({"title":"Januar, Ende\nFamilie","startAt":start.to_rfc3339(),"allDay":true});
    handle(&c, 1, 1, "POST", "/events", &e).unwrap();
    let ics = feeds::render(&c, 1).unwrap();
    assert!(ics.contains("DTSTART;VALUE=DATE:20260131\r\nDTEND;VALUE=DATE:20260201"));
    assert!(ics.contains("SUMMARY:Januar\\, Ende\\nFamilie"));
    handle(
        &c,
        1,
        1,
        "POST",
        "/events",
        &json!({"title":"Report","startAt":"2026-01-31T12:00:00Z","recurrence":"monthly"}),
    )
    .unwrap();
    let spring = handle(
        &c,
        1,
        1,
        "GET",
        "/events?from=2026-02-01T00:00:00Z&to=2026-04-01T00:00:00Z",
        &Value::Null,
    )
    .unwrap();
    assert_eq!(spring[0]["startAt"], "2026-02-28T12:00:00.000Z");
    assert_eq!(spring[1]["startAt"], "2026-03-31T12:00:00.000Z");
    assert!(feeds::render(&c, 1)
        .unwrap()
        .contains("BYMONTHDAY=28,29,30,31;BYSETPOS=-1"));
}

#[test]
fn limited_series_keeps_local_time_and_survives_partial_edits() {
    let c = setup();
    let payload = json!({"title":"Probe","startAt":"2026-10-13T16:00:00Z","endAt":"2026-10-13T17:00:00Z",
        "recurrence":"weekly","recurrenceInterval":2,"recurrenceUntil":"2026-11-10T17:00:00Z",
        "recurrenceTimeZone":"Europe/Berlin"});
    let saved = handle(&c, 1, 1, "POST", "/events", &payload).unwrap();
    assert_eq!(
        saved["recurrence"],
        json!({"freq":"weekly","interval":2,"until":"2026-11-10T17:00:00.000Z","timeZone":"Europe/Berlin"})
    );
    let changed = handle(&c, 1, 1, "PUT", "/events/1", &json!({"title":"Konzert"})).unwrap();
    assert_eq!(saved["recurrence"], changed["recurrence"]);
    for bad in [
        json!({"recurrenceInterval":0}),
        json!({"recurrenceTimeZone":"Foo/Bar"}),
        json!({"recurrenceUntil":"2026-01-01T00:00:00Z"}),
    ] {
        assert!(handle(&c, 1, 1, "PUT", "/events/1", &bad).is_err());
    }
    let rows = occurrences(
        &c,
        1,
        parse("2026-10-01T00:00:00Z").unwrap(),
        parse("2026-12-01T00:00:00Z").unwrap(),
    )
    .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["startAt"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "2026-10-13T16:00:00.000Z",
            "2026-10-27T17:00:00.000Z",
            "2026-11-10T17:00:00.000Z"
        ]
    );
    assert_eq!(rows[1]["endAt"], "2026-10-27T18:00:00.000Z");
    let plain = handle(&c, 1, 1, "PUT", "/events/1", &json!({"recurrence":null})).unwrap();
    assert!(plain["recurrence"].is_null());
    let weekly = handle(
        &c,
        1,
        1,
        "PUT",
        "/events/1",
        &json!({"recurrence":"weekly"}),
    )
    .unwrap();
    assert_eq!(
        weekly["recurrence"],
        json!({"freq":"weekly","interval":1,"until":null,"timeZone":null})
    );
}

#[test]
fn monthly_local_anchor_and_overlapping_all_day_spring_weekend() {
    let c = setup();
    let monthly = json!({"title":"Monatsende","startAt":"2026-01-31T17:00:00Z","recurrence":"monthly","recurrenceTimeZone":"Europe/Berlin"});
    handle(&c, 1, 1, "POST", "/events", &monthly).unwrap();
    let spring = occurrences(
        &c,
        1,
        parse("2026-02-01T00:00:00Z").unwrap(),
        parse("2026-04-01T00:00:00Z").unwrap(),
    )
    .unwrap();
    assert_eq!(spring[0]["startAt"], "2026-02-28T17:00:00.000Z");
    assert_eq!(spring[1]["startAt"], "2026-03-31T16:00:00.000Z");
    let weekend = json!({"title":"Wochenende","allDay":true,"startAt":"2026-03-20T23:00:00Z","endAt":"2026-03-22T22:59:59.999Z",
        "recurrence":"weekly","recurrenceTimeZone":"Europe/Berlin","recurrenceUntil":"2026-03-27T23:00:00Z"});
    handle(&c, 1, 1, "POST", "/events", &weekend).unwrap();
    let read = || {
        occurrences(
            &c,
            1,
            parse("2026-03-29T11:00:00Z").unwrap(),
            parse("2026-03-29T13:00:00Z").unwrap(),
        )
        .unwrap()
    };
    assert_eq!(read().len(), 1);
    assert_eq!(read()[0]["endAt"], "2026-03-29T21:59:59.999Z");
    let replacement = handle(
        &c,
        1,
        1,
        "PUT",
        "/events/2",
        &json!({"title":"Einmal", "scope":"occurrence","occurrenceStartAt":"2026-03-27T23:00:00Z"}),
    )
    .unwrap();
    assert_eq!(replacement["endAt"], "2026-03-29T21:59:59.999Z");
    assert_eq!(read().len(), 1);
    assert_eq!(read()[0]["title"], "Einmal");
}

#[test]
fn oauth_configuration_is_reserved_for_owner() {
    let c = setup();
    let data = json!({"outlookClientId":"test-client"});
    assert!(handle(&c, 3, 1, "GET", "/calendar-sync/config", &Value::Null).is_err());
    assert!(handle(&c, 2, 2, "PUT", "/calendar-sync/config", &data).is_err());
    assert_eq!(
        handle(&c, 1, 1, "PUT", "/calendar-sync/config", &data).unwrap()["outlookClientId"],
        "test-client"
    );
    assert_eq!(
        handle(&c, 2, 2, "GET", "/calendar-sync/config", &Value::Null).unwrap()["canEdit"],
        false
    );
}
