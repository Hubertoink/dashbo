use super::*;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

#[derive(Default)]
struct MemoryVault(RefCell<HashMap<String, String>>);
impl Vault for MemoryVault {
    fn load(&self, k: &str) -> Result<String> {
        self.0
            .borrow()
            .get(k)
            .cloned()
            .ok_or_else(|| "missing".into())
    }
    fn store(&self, k: &str, s: &str) -> Result<()> {
        self.0.borrow_mut().insert(k.into(), s.into());
        Ok(())
    }
    fn remove(&self, k: &str) -> Result<()> {
        self.0.borrow_mut().remove(k);
        Ok(())
    }
}
struct Reply {
    path: &'static str,
    code: u16,
    value: Value,
}
fn server(token: String, replies: Vec<Reply>) -> (String, std::thread::JoinHandle<()>) {
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        for expected in replies {
            let (mut stream, _) = socket.accept().unwrap();
            stream
                .set_read_timeout(Some(Timeout::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert!(first.starts_with(expected.path), "{first}");
            let mut headers = HashMap::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                let (k, v) = line.trim().split_once(':').unwrap();
                headers.insert(k.to_lowercase(), v.trim().to_owned());
            }
            let mut raw = vec![
                0;
                headers
                    .get("content-length")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_default()
            ];
            reader.read_exact(&mut raw).unwrap();
            if expected.path.starts_with("POST /auth/login ") {
                assert!(!headers.contains_key("authorization"));
                let body: Value = serde_json::from_slice(&raw).unwrap();
                assert_eq!(body["password"], "fixture-password");
            } else {
                assert_eq!(headers["authorization"], format!("Bearer {token}"));
                if expected.path == "POST /events/series " {
                    let body: Value = serde_json::from_slice(&raw).unwrap();
                    assert_eq!(body["recurrence"], "weekly");
                    assert_eq!(body["recurrenceUntil"], "2026-12-31T22:59:59.999Z");
                    assert_eq!(body["recurrenceInterval"], 1);
                    assert_eq!(body["recurrenceTimeZone"], "Europe/Berlin");
                } else if expected.path.starts_with("PUT /events/") {
                    let body: Value = serde_json::from_slice(&raw).unwrap();
                    if expected.path.starts_with("PUT /events/confirmed/") {
                        assert_eq!(body["expectedUpdatedAt"], "2026-03-26T14:00:00Z");
                    }
                    assert_eq!(body["scope"], "occurrence");
                    assert_eq!(body["occurrenceStartAt"], "2026-03-26T14:00:00Z");
                    assert_eq!(body["personIds"], json!([8]));
                    assert!(body.get("webCalendarId").is_none());
                }
            }
            if expected.code == 0 {
                continue;
            }
            let text = expected.value.to_string();
            write!(stream,"HTTP/1.1 {} Test\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}",expected.code,text.len()).unwrap();
        }
    });
    (base, worker)
}

#[test]
fn web_account_is_private_filtered_and_rejects_an_expired_session() {
    let db = super::super::tests::setup();
    let vault = MemoryVault::default();
    let claim = json!({"exp":(Utc::now()+Duration::days(1)).timestamp()}).to_string();
    let token = format!(
        "eyJhbGciOiJIUzI1NiJ9.{}.fixture",
        URL_SAFE_NO_PAD.encode(claim)
    );
    let identity = json!({"id":8,"calendarId":42,"email":"test@example.org","isAdmin":true});
    let (base, worker) = server(
        token.clone(),
        vec![
            Reply {
                path: "POST /auth/login ",
                code: 200,
                value: json!({"token":token}),
            },
            Reply {
                path: "GET /auth/me ",
                code: 200,
                value: identity.clone(),
            },
            Reply {
                path: "GET /auth/me ",
                code: 200,
                value: identity.clone(),
            },
            Reply {
                path: "GET /events?",
                code: 200,
                value: json!([
                    {"id":1,"title":"Familientermin","occurrenceId":"1:2026-03-26T14:00:00.000Z","startAt":"2026-03-26T14:00:00.000Z","recurrence":{"freq":"weekly","interval":1,"until":null},"tag":{"id":4,"name":"Sport","color":"rose"},"persons":[{"id":8,"name":"Anne","color":"cyan"}],"person":{"id":8,"name":"Anne","color":"cyan"}},
                    {"id":0,"source":"outlook","title":"Outlook Probe","occurrenceId":"outlook:7:abc:start","externalId":"abc","startAt":"2026-03-26T14:00:00Z"}
                ]),
            },
            Reply {
                path: "GET /auth/me ",
                code: 200,
                value: identity.clone(),
            },
            Reply {
                path: "GET /auth/me ",
                code: 200,
                value: identity,
            },
            Reply {
                path: "GET /auth/me ",
                code: 401,
                value: json!({"error":"unauthorized"}),
            },
        ],
    );
    let hub = Hub {
        base: &base,
        http: Client::builder()
            .no_proxy()
            .timeout(Timeout::from_secs(3))
            .build()
            .unwrap(),
    };
    let status = connect(
        &db,
        1,
        &hub,
        &vault,
        &json!({"email":"test@example.org","password":"fixture-password"}),
    )
    .unwrap();
    assert_eq!(status["linked"], true);
    assert!(!status.to_string().contains(&token));
    assert!(!status.to_string().contains("fixture-password"));
    let stored: String = db
        .query_row(
            "SELECT secret_key FROM desktop_calendar_accounts",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_ne!(stored, token);
    assert_eq!(vault.load(&stored).unwrap(), token);
    let from = parse("2026-03-26T00:00:00Z").unwrap();
    let to = from + Duration::days(1);
    assert!(read_events(&db, 2, &hub, &vault, from, to, false)
        .unwrap()
        .is_empty());
    let events = read_events(&db, 1, &hub, &vault, from, to, false).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["source"], "web");
    assert_eq!(events[0]["webCalendarId"], 42);
    assert_eq!(events[0]["persons"][0]["id"], 8);
    assert_eq!(events[0]["tag"]["id"], 4);
    assert_eq!(events[0]["recurrence"]["freq"], "weekly");
    assert_eq!(events[1]["title"], "Outlook Probe");
    assert_eq!(
        read_events(&db, 1, &hub, &vault, from, to, false).unwrap(),
        events
    );
    db.execute("UPDATE desktop_calendar_cache SET fetched_at=0", [])
        .unwrap();
    assert!(read_events(&db, 1, &hub, &vault, from, to, false)
        .unwrap()
        .is_empty());
    assert_eq!(super::status(&db, 1).unwrap()["needsLogin"], true);
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM desktop_calendar_cache", [], |r| r
            .get::<_, usize>(
            0
        ))
        .unwrap(),
        0
    );
    worker.join().unwrap();
    disconnect(&db, 1, &vault).unwrap();
    assert!(vault.0.borrow().is_empty());
    assert_eq!(super::status(&db, 1).unwrap()["linked"], false);
}

#[test]
fn local_expiry_and_oauth_callback_are_checked() {
    let claim = json!({"exp":(Utc::now()-Duration::seconds(1)).timestamp()}).to_string();
    let expired = format!("header.{}.sig", URL_SAFE_NO_PAD.encode(claim));
    assert!(expiry(&expired).unwrap_err().is::<SignInRequired>());
    let microsoft = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
    let good =
        format!("{microsoft}?redirect_uri=https%3A%2F%2Fdashbohub.de%2Fapi%2Foutlook%2Fcallback");
    assert!(trusted_outlook_url(&good).is_ok());
    assert!(trusted_outlook_url(&good.replace("dashbohub.de", "example.org")).is_err());
    assert!(
        trusted_outlook_url(&good.replace("login.microsoftonline.com", "example.org")).is_err()
    );
    assert!(trusted_outlook_url(&format!("{good}&redirect_uri=https://example.org")).is_err());
}

#[test]
fn changing_web_family_invalidates_even_a_fresh_cache() {
    let db = super::super::tests::setup();
    let vault = MemoryVault::default();
    let future = iso(Utc::now() + Duration::days(1));
    db.execute("INSERT INTO desktop_calendar_accounts(provider,user_id,account_id,email,secret_key,expires_at) VALUES(?,1,'8','me@example.org','test-key',?)",
        params![PROVIDER,future]).unwrap();
    let id = db.last_insert_rowid();
    db.execute("INSERT INTO desktop_hosted_outlook(profile_id,connection_id,remote_calendar_id,remote_admin) VALUES(1,?,42,1)",[id]).unwrap();
    let start = parse("2026-03-26T14:00:00Z").unwrap();
    let end = start + Duration::days(1);
    db.execute(
        "INSERT INTO desktop_calendar_cache VALUES(?,?,?,?,?)",
        params![
            id,
            iso(start),
            iso(end),
            Utc::now().timestamp(),
            "[{\"secret\":\"old-family\"}]"
        ],
    )
    .unwrap();
    vault.store("test-key", "session").unwrap();
    let (base, worker) = server(
        "session".into(),
        vec![Reply {
            path: "GET /auth/me ",
            code: 200,
            value: json!({"id":8,"calendarId":77}),
        }],
    );
    let hub = Hub {
        base: &base,
        http: Client::builder()
            .no_proxy()
            .timeout(Timeout::from_secs(2))
            .build()
            .unwrap(),
    };
    assert!(read_events(&db, 1, &hub, &vault, start, end, false)
        .unwrap()
        .is_empty());
    assert_eq!(super::status(&db, 1).unwrap()["needsLogin"], true);
    assert!(cached(&db, id, &iso(start), &iso(end)).unwrap().is_none());
    worker.join().unwrap();
}

#[test]
fn web_writes_use_the_confirmed_family_and_never_repeat_an_uncertain_create() {
    let db = super::super::tests::setup();
    let vault = MemoryVault::default();
    let token = "test-session";
    let future = iso(Utc::now() + Duration::days(1));
    db.execute("INSERT INTO desktop_calendar_accounts(provider,user_id,account_id,email,secret_key,expires_at) VALUES(?,1,'8','me@example.org','test-key',?)",
        params![PROVIDER,future]).unwrap();
    db.execute("INSERT INTO desktop_hosted_outlook(profile_id,connection_id,remote_calendar_id,remote_admin) VALUES(1,?,42,1)",[db.last_insert_rowid()]).unwrap();
    vault.store("test-key", token).unwrap();
    let me = || Reply {
        path: "GET /auth/me ",
        code: 200,
        value: json!({"id":8,"calendarId":42}),
    };
    let event =
        json!({"id":9,"title":"Familie","startAt":"2026-03-26T14:00:00Z","occurrenceId":"9:t"});
    let (base, worker) = server(
        token.into(),
        vec![
            me(),
            Reply {
                path: "GET /persons ",
                code: 200,
                value: json!([{"id":8,"name":"Anne"}]),
            },
            me(),
            Reply {path: "POST /persons ", code: 201, value: json!({"id":12,"name":"Anne"})},
            me(),
            Reply {path: "PUT /persons/12 ", code: 200, value: json!({"id":12,"name":"Anna"})},
            me(),
            Reply {path: "DELETE /persons/12 ", code: 204, value: Value::Null},
            me(),
            Reply {
                path: "POST /events ",
                code: 201,
                value: event.clone(),
            },
            me(),
            Reply {
                path: "POST /events/series ",
                code: 404,
                value: Value::Null,
            },
            me(),
            Reply {
                path: "PUT /events/9 ",
                code: 200,
                value: event,
            },
            me(),
            Reply {
                path:
                    "DELETE /events/9?scope=occurrence&occurrenceStartAt=2026-03-26T14%3A00%3A00Z ",
                code: 204,
                value: Value::Null,
            },
            me(),
            Reply {path: "PUT /events/confirmed/9 ", code: 409, value: json!({"error":"event_changed"})},
            me(),
            Reply {path: "DELETE /events/confirmed/9?expectedUpdatedAt=2026-03-26T14%3A00%3A00Z&scope=occurrence&occurrenceStartAt=2026-03-26T14%3A00%3A00Z ",code:204,value:Value::Null},
            me(),
            Reply {
                path: "POST /events ",
                code: 0,
                value: Value::Null,
            },
        ],
    );
    let hub = Hub {
        base: &base,
        http: Client::builder()
            .no_proxy()
            .timeout(Timeout::from_secs(2))
            .retry(reqwest::retry::never())
            .build()
            .unwrap(),
    };
    let call = |method: &str, tail: &[&str], q: &HashMap<String, String>, body: &Value| {
        use_web_calendar(
            &db,
            1,
            &hub,
            &vault,
            CalendarRequest {
                method,
                tail,
                query: q,
                body,
            },
        )
    };
    let mut target = HashMap::from([("calendarId".to_string(), "42".to_string())]);
    let wrong = HashMap::from([("calendarId".to_string(), "19".to_string())]);
    assert!(call("POST", &["events"], &wrong, &Value::Null).is_err());
    assert!(call("POST", &["events"], &HashMap::new(), &Value::Null).is_err());
    assert_eq!(
        call("GET", &["persons"], &target, &Value::Null).unwrap()[0]["id"],
        8
    );
    let person = json!({"name":"Anne","color":"rose"});
    assert!(call("POST", &["persons"], &wrong, &person).is_err());
    assert_eq!(call("POST", &["persons"], &target, &person).unwrap()["id"], 12);
    assert_eq!(call("PUT", &["persons","12"], &target, &json!({"name":"Anna"})).unwrap()["name"], "Anna");
    assert!(call("DELETE", &["persons","12"], &target, &Value::Null).unwrap().is_null());
    let body = json!({"title":"Familie","startAt":"2026-03-26T14:00:00Z","personIds":[8]});
    let created = call("POST", &["events"], &target, &body).unwrap();
    assert_eq!(
        (
            created["id"].as_i64(),
            created["source"].as_str(),
            created["webCalendarId"].as_i64()
        ),
        (Some(9), Some("web"), Some(42))
    );
    let bounded = json!({"title":"Tennis","startAt":"2026-12-01T17:00:00Z","recurrence":"weekly",
        "recurrenceInterval":1,"recurrenceUntil":"2026-12-31T22:59:59.999Z","recurrenceTimeZone":"Europe/Berlin"});
    assert!(call("POST", &["events"], &target, &bounded)
        .unwrap_err()
        .to_string()
        .contains("Serverupdate"));
    let patch = json!({"title":"Ausnahme","scope":"occurrence","occurrenceStartAt":"2026-03-26T14:00:00Z","personIds":[8],"webCalendarId":42});
    call("PUT", &["events", "9"], &target, &patch).unwrap();
    target.insert("scope".into(), "occurrence".into());
    target.insert("occurrenceStartAt".into(), "2026-03-26T14:00:00Z".into());
    assert!(call("DELETE", &["events", "9"], &target, &Value::Null)
        .unwrap()
        .is_null());
    let mut confirmed = patch.clone();
    confirmed["expectedUpdatedAt"] = "2026-03-26T14:00:00Z".into();
    assert!(call("PUT", &["events", "9"], &target, &confirmed)
        .unwrap_err()
        .to_string()
        .contains("inzwischen geändert"));
    let mut versioned_target = target.clone();
    versioned_target.insert("expectedUpdatedAt".into(), "2026-03-26T14:00:00Z".into());
    assert!(
        call("DELETE", &["events", "9"], &versioned_target, &Value::Null)
            .unwrap()
            .is_null()
    );
    assert_eq!(
        call("POST", &["events"], &target, &body)
            .unwrap_err()
            .to_string(),
        UNCERTAIN
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM events", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        0
    );
    worker.join().unwrap();
}
