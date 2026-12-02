use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

fn database() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE calendars(id INTEGER PRIMARY KEY,name TEXT);
        INSERT INTO calendars VALUES(1,'Familie A'),(2,'Familie B');
        CREATE TABLE users(id INTEGER PRIMARY KEY,name TEXT,email TEXT,calendar_id INTEGER,super_admin INTEGER);
        INSERT INTO users VALUES (1,'Admin','a@example.test',1,1),(2,'Kind','k@example.test',1,0),(3,'Andere','b@example.test',2,0);
        CREATE TABLE user_settings(user_id INTEGER,key TEXT,value TEXT);
    ").unwrap();
    initialize(&c).unwrap();
    c
}

fn grant(db: &Connection, id: i64, project: &str) -> rusqlite::Result<usize> {
    db.execute("INSERT INTO task_project(profile,calendar_id,project,label) SELECT id,calendar_id,?1,'Familie' FROM users WHERE id=?2", params![project,id])
}

// Each expected request consumes one response. None drops the connection after receiving the request.
fn server(sequence: Vec<(&'static str, Option<Value>)>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let thread = thread::spawn(move || {
        for (request, response) in sequence {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), format!("{request} HTTP/1.1"));
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            if let Some(data) = response {
                let body = json!({"ok":true,"data":data}).to_string();
                write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            }
        }
    });
    (format!("http://{addr}/"), thread)
}

fn projects() -> Value {
    json!([{"id":"family","title":"Familie"}])
}
fn task() -> Value {
    json!({"id":"saved","projectId":"family","title":"Einkauf","notes":"Brot","isDone":false})
}

#[test]
fn offline_draft_can_be_delivered_once_after_reconnect() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    let (api, thread) = server(vec![("GET /projects", None)]);
    let result = dispatch(
        &c,
        2,
        "POST",
        "/todos/create",
        &json!({"connectionId":SUPER,"title":"Einkauf"}),
        &api,
    )
    .unwrap();
    thread.join().unwrap();
    let id = result["draftId"].as_i64().unwrap();
    assert_eq!(status(&c, 2).unwrap()["drafts"][0]["uncertain"], false);
    let (api, thread) = server(vec![
        ("GET /projects", Some(projects())),
        ("POST /tasks", Some(task())),
    ]);
    let body = json!({"id":id});
    let sent = dispatch(&c, 2, "POST", "/desktop/tasks/send", &body, &api).unwrap();
    thread.join().unwrap();
    assert_eq!(sent["taskId"], "saved");
    assert!(dispatch(&c, 2, "POST", "/desktop/tasks/send", &body, &api).is_err());
    assert_eq!(status(&c, 2).unwrap()["drafts"], json!([]));
}

#[test]
fn lost_create_response_requires_review_and_detects_existing_archived_task() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    let (api, thread) = server(vec![
        ("GET /projects", Some(projects())),
        ("POST /tasks", None),
    ]);
    let created = dispatch(
        &c,
        2,
        "POST",
        "/todos/create",
        &json!({"title":"Einkauf"}),
        &api,
    )
    .unwrap();
    thread.join().unwrap();
    let body = json!({"id":created["draftId"]});
    assert_eq!(status(&c, 2).unwrap()["drafts"][0]["uncertain"], true);
    assert!(dispatch(&c, 2, "POST", "/desktop/tasks/send", &body, &api)
        .unwrap_err()
        .contains("unklar"));
    let (api, thread) = server(vec![
        ("GET /projects", Some(projects())),
        (
            "GET /tasks?projectId=family&includeDone=true&source=all",
            Some(json!([task()])),
        ),
    ]);
    let reviewed = json!({"id":body["id"],"reviewed":true});
    assert!(
        dispatch(&c, 2, "POST", "/desktop/tasks/send", &reviewed, &api)
            .unwrap_err()
            .contains("Gleichnamige")
    );
    thread.join().unwrap();
    assert_eq!(
        status(&c, 2).unwrap()["drafts"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn cached_project_local_tasks_and_grants_are_isolated() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    // The local API may ignore filters in a future release. Guard each returned item.
    let mut private = task();
    private["projectId"] = json!("private");
    private["title"] = json!("Privat");
    let (api, thread) = server(vec![(
        "GET /tasks?projectId=family&includeDone=true&source=active",
        Some(json!([task(), private])),
    )]);
    assert_eq!(
        dispatch(&c, 2, "GET", "/todos", &Value::Null, &api).unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    thread.join().unwrap();
    let offline = dispatch(&c, 2, "GET", "/todos", &Value::Null, &api).unwrap();
    assert_eq!(offline["items"][0]["title"], "Einkauf");
    assert!(offline["providerWarning"]["lastUpdated"].is_string());
    dispatch(
        &c,
        2,
        "POST",
        "/todos/create",
        &json!({"connectionId":LOCAL,"title":"Meine Liste"}),
        &api,
    )
    .unwrap();
    assert_eq!(
        dispatch(&c, 3, "GET", "/todos", &Value::Null, &api).unwrap()["items"],
        json!([])
    );
    let patch =
        json!({"connectionId":LOCAL,"taskId":"1","listId":"dashbo:Dashbo","completed":true});
    assert!(dispatch(&c, 3, "POST", "/todos/update", &patch, &api).is_err());
    for action in ["projects", "profile", "connect", "disconnect"] {
        let err = dispatch(
            &c,
            3,
            "POST",
            &format!("/desktop/tasks/{action}"),
            &json!({"profileId":2,"legacy":true,"projectId":"family"}),
            &api,
        )
        .unwrap_err();
        assert!(err.contains("Hauptadmin"));
    }
    assert!(grant(&c, 3, "family").is_err());
    assert!(grant(&c, 1, "family").is_ok());
    assert!(
        settings(&c, 1, "GET", "/desktop/tasks", &Value::Null, &api).unwrap()["canManage"] == true
    );
    assert!(
        settings(&c, 2, "GET", "/desktop/tasks", &Value::Null, &api).unwrap()["profiles"].is_null()
    );
    c.execute("UPDATE users SET calendar_id=2 WHERE id=2", [])
        .unwrap();
    assert!(project(&c, 2).unwrap().is_none());
}

#[test]
fn reject_cross_project_update_and_preserve_distinct_dates() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    let (api, thread) = server(vec![(
        "GET /tasks/foreign",
        Some(json!({"id":"foreign","projectId":"private"})),
    )]);
    let patch = json!({"connectionId":SUPER,"listId":"family","taskId":"foreign","completed":true});
    assert!(dispatch(&c, 2, "POST", "/todos/update", &patch, &api)
        .unwrap_err()
        .contains("anderen Projekt"));
    thread.join().unwrap();
    let modern = Project {
        id: "family".into(),
        label: "Familie".into(),
        credential: Some("credential-id".into()),
    };
    let old = json!({"id":"a","projectId":"family","title":"Einkauf","dueDay":"2026-12-03","deadlineDay":"2026-12-05"});
    let move_day = provider_patch(&json!({"startAt":"2026-12-04"}), &modern, Some(&old)).unwrap();
    assert_eq!(move_day, json!({"dueDay":"2026-12-04"}));
    let finish = provider_patch(&json!({"completed":true}), &modern, Some(&old)).unwrap();
    assert_eq!(finish, json!({"isDone":true}));
    let legacy = Project {
        credential: None,
        ..modern
    };
    assert!(provider_patch(&json!({"title":"Einkauf +Privat"}), &legacy, None).is_err());
    assert!(provider_patch(&json!({"title":"C++ lesen"}), &legacy, None).is_ok());
    assert!(provider_patch(&json!({"dueAt":"2026-12-07"}), &legacy, Some(&old)).is_err());
}

#[test]
fn failed_family_reassignment_preserves_previous_grant_and_sibling_drafts() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    grant(&c, 3, "other-family").unwrap();
    c.execute("INSERT INTO task_drafts(profile,project,payload) VALUES(2,'family','{\"title\":\"privat\"}')",[]).unwrap();
    let draft = c.last_insert_rowid();
    let (api, thread) = server(vec![("GET /projects", Some(projects()))]);
    let denied = dispatch(
        &c,
        1,
        "POST",
        "/desktop/tasks/connect",
        &json!({"profileId":3,"projectId":"family","legacy":true}),
        &api,
    );
    thread.join().unwrap();
    assert!(denied.unwrap_err().contains("Familienkalender"));
    assert_eq!(project(&c, 3).unwrap().unwrap().id, "other-family");
    let forged = json!({"id":draft,"profileId":2,"reviewed":true});
    assert!(dispatch(&c, 3, "POST", "/desktop/tasks/send", &forged, &api).is_err());
    assert!(dispatch(&c, 3, "POST", "/desktop/tasks/discard", &forged, &api).is_err());
    assert_eq!(status(&c, 2).unwrap()["drafts"][0]["id"], draft);
    let (api, thread) = server(vec![("GET /projects", Some(projects()))]);
    let assigned = dispatch(
        &c,
        1,
        "POST",
        "/desktop/tasks/connect",
        &json!({"profileId":1,"projectId":"family","legacy":true}),
        &api,
    )
    .unwrap();
    thread.join().unwrap();
    assert_eq!(assigned["project"]["id"], "family");
}

#[test]
fn configured_local_list_and_default_source_apply_to_quick_add() {
    let c = database();
    grant(&c, 2, "family").unwrap();
    c.execute_batch("INSERT INTO user_settings VALUES(2,'todo.listNames','[\"Einkauf\"]'),(2,'todo.defaultConnectionId','-1');").unwrap();
    let response = dispatch(&c, 2, "POST", "/todos/create", &json!({"title":"Brot"}), "").unwrap();
    assert!(response["taskId"].is_string());
    assert_eq!(local_items(&c, 2).unwrap()[0]["listId"], "dashbo:Einkauf");
}
