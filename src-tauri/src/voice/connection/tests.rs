use super::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread::{self, JoinHandle},
};

const KEY: &str = "sk-fixture-synthetic-only";

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires an unlocked disposable desktop Secret Service"]
fn system_secret_service_roundtrip() {
    let id = uuid::Uuid::new_v4().to_string();
    SystemVault.write(&id, KEY).unwrap();
    let result = SystemVault.read(&id);
    SystemVault.delete(&id).unwrap();
    assert_eq!(result.unwrap(), KEY);
    assert!(matches!(
        keyring::Entry::new(SERVICE, &id).unwrap().get_password(),
        Err(keyring::Error::NoEntry)
    ));
}

#[derive(Default)]
struct MemoryVault(RefCell<HashMap<String, String>>);
impl Vault for MemoryVault {
    fn read(&self, id: &str) -> Result<String> {
        self.0
            .borrow()
            .get(id)
            .cloned()
            .ok_or_else(|| "missing fixture".into())
    }
    fn write(&self, id: &str, key: &str) -> Result<()> {
        self.0.borrow_mut().insert(id.into(), key.into());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<()> {
        self.0.borrow_mut().remove(id);
        Ok(())
    }
}

fn db() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE user_settings(user_id INTEGER, key TEXT, value TEXT, PRIMARY KEY(user_id,key));").unwrap();
    c
}
fn client() -> Client {
    Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap()
}
fn mock(code: u16, reply: Value) -> (String, JoinHandle<(String, Value)>) {
    mock_bytes(code, "application/json", reply.to_string().into_bytes())
}

fn mock_bytes(
    code: u16,
    mime: &'static str,
    data: Vec<u8>,
) -> (String, JoinHandle<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&socket);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut headers).unwrap() > 0);
        }
        let length: usize = headers
            .to_ascii_lowercase()
            .lines()
            .find_map(|s| {
                s.strip_prefix("content-length: ")
                    .and_then(|n| n.parse().ok())
            })
            .unwrap_or(0);
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let body = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).unwrap()
        };
        write!(socket,"HTTP/1.1 {code} Mock\r\nContent-Type: {mime}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",data.len()).unwrap();
        socket.write_all(&data).unwrap();
        (headers, body)
    });
    (base, worker)
}
fn metadata() -> Value {
    json!({"object":"model","id":MODEL})
}

#[test]
fn only_invalid_or_revoked_replacements_preserve_the_previous_key() {
    let db = db();
    let vault = MemoryVault::default();
    let client = client();
    db.execute(
        "INSERT INTO user_settings VALUES(1,'voice.credential','legacy-id')",
        [],
    )
    .unwrap();
    vault.write("legacy-id", "old-fixture-key").unwrap();
    assert_eq!(
        state(&db, 1).unwrap(),
        json!({"configured":true,"verification":null})
    );
    let invalid = configure(&db, 1, &vault, &client, "http://127.0.0.1:0", "bad").unwrap();
    assert_eq!(invalid["saved"], false);
    assert_eq!(invalid["attempt"]["status"], "invalid");
    assert_eq!(vault.read("legacy-id").unwrap(), "old-fixture-key");
    for (http, reply, status) in [
        (401, json!({"error":KEY}), "invalid"),
        (403, json!({"error":KEY}), "forbidden"),
        (404, json!({"error":KEY}), "forbidden"),
        (429, json!({"error":KEY}), "unavailable"),
        (503, json!({"error":KEY}), "unavailable"),
        (200, json!({"id":"wrong"}), "unavailable"),
    ] {
        let (base, server) = mock(http, reply);
        let result = configure(&db, 1, &vault, &client, &base, KEY).unwrap();
        let (headers, body) = server.join().unwrap();
        assert!(headers.starts_with(&format!("GET /models/{MODEL} ")));
        assert!(headers
            .to_ascii_lowercase()
            .contains(&format!("authorization: bearer {KEY}")));
        assert!(body.is_null());
        assert!(!result.to_string().contains(KEY));
        if http == 401 {
            assert_eq!(result["saved"], false);
            assert_eq!(result["attempt"]["status"], status);
            assert!(state(&db, 1).unwrap()["verification"].is_null());
            assert_eq!(vault.read("legacy-id").unwrap(), "old-fixture-key");
        } else {
            assert_eq!(result["saved"], true);
            assert_eq!(result["verification"]["status"], status);
            assert_eq!(
                state(&db, 1).unwrap()["verification"],
                result["verification"]
            );
            assert_eq!(
                vault
                    .read(&credential_id(&db, 1).unwrap().unwrap())
                    .unwrap(),
                KEY
            );
        }
    }
    let (base, server) = mock(200, metadata());
    let result = configure(&db, 1, &vault, &client, &base, KEY).unwrap();
    server.join().unwrap();
    assert_eq!(result["verification"]["status"], "verified");
    assert_eq!(result["saved"], true);
    assert_eq!(
        state(&db, 1).unwrap()["verification"],
        result["verification"]
    );
    assert_eq!(state(&db, 2).unwrap()["configured"], false);
    assert!(vault.read("legacy-id").is_err());
    assert_eq!(vault.0.borrow().len(), 1);
    let persisted: String = db
        .query_row("SELECT group_concat(value) FROM user_settings", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(!persisted.contains(KEY));
    let (base, server) = mock(401, json!({"error":KEY}));
    assert_eq!(
        check_saved(&db, 1, &vault, &client, &base).unwrap()["verification"]["status"],
        "invalid"
    );
    let (headers, _) = server.join().unwrap();
    assert!(headers
        .to_ascii_lowercase()
        .contains(&format!("authorization: bearer {KEY}")));
    assert_eq!(state(&db, 1).unwrap()["verification"]["status"], "invalid");
    let removed = configure(&db, 1, &vault, &client, &base, "").unwrap();
    assert_eq!(removed["configured"], false);
    assert_eq!(state(&db, 1).unwrap()["verification"], Value::Null);
    assert!(vault.0.borrow().is_empty());
}

#[test]
fn offline_storage_and_subsequent_use_only_confirm_the_active_profile_credential() {
    let db = db();
    let vault = MemoryVault::default();
    let offline_endpoint = TcpListener::bind("127.0.0.1:0").unwrap();
    let offline = format!("http://{}", offline_endpoint.local_addr().unwrap());
    drop(offline_endpoint);
    let result = configure(&db, 1, &vault, &client(), &offline, KEY).unwrap();
    assert_eq!(result["saved"], true);
    assert_eq!(result["verification"]["status"], "unavailable");
    let id = credential_id(&db, 1).unwrap().unwrap();
    confirm_after_use(&db, 2, &id).unwrap();
    confirm_after_use(&db, 1, "old-id").unwrap();
    assert!(state(&db, 2).unwrap()["verification"].is_null());
    assert_eq!(
        state(&db, 1).unwrap()["verification"]["status"],
        "unavailable"
    );
    confirm_after_use(&db, 1, &id).unwrap();
    let verified = state(&db, 1).unwrap()["verification"].clone();
    assert_eq!(verified["status"], "verified");
    confirm_after_use(&db, 1, &id).unwrap();
    assert_eq!(state(&db, 1).unwrap()["verification"], verified);
    configure(&db, 1, &vault, &client(), &offline, "").unwrap();
    confirm_after_use(&db, 1, &id).unwrap();
    assert!(state(&db, 1).unwrap()["verification"].is_null());
}

#[test]
fn direct_speech_reads_the_exact_toast_instead_of_starting_a_conversation() {
    let bytes = b"ID3\x04\x00\x00\x00\x00\x00\x00fixture";
    let (base, server) = mock_bytes(200, "audio/mpeg", bytes.to_vec());
    let toast = "Freitag, 09:00 Uhr: Zahnarzt, danach „Morgen“.";
    let result = direct_speech(&client(), &base, KEY, toast).unwrap();
    let (headers, body) = server.join().unwrap();
    assert!(headers.starts_with("POST /audio/speech "));
    assert!(headers
        .to_ascii_lowercase()
        .contains(&format!("authorization: bearer {KEY}")));
    assert_eq!(body["model"], TTS_MODEL);
    assert_eq!(body["input"], toast);
    assert_eq!(body["response_format"], "mp3");
    assert!(body.get("messages").is_none());
    assert_eq!(
        result,
        json!({"audio":STANDARD.encode(bytes),"mime":"audio/mpeg"})
    );
}

#[test]
fn malformed_audio_and_provider_errors_stay_private() {
    for (status, reply) in [
        (401, json!({"error":KEY})),
        (429, json!({"error":KEY})),
        (503, json!({"error":KEY})),
        (200, json!({"choices":[{"finish_reason":"length"}]})),
        (
            200,
            json!({"choices":[{"finish_reason":"stop","message":{"audio":{"data":STANDARD.encode("private-json")}}}]}),
        ),
    ] {
        let (base, server) = mock(status, reply);
        let error = direct_speech(&client(), &base, KEY, "Termin")
            .unwrap_err()
            .to_string();
        server.join().unwrap();
        assert!(!error.contains(KEY) && !error.contains("private-json"));
    }
}
