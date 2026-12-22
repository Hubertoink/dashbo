use crate::store::Result;
use dashbo_voice::{client, recognize, synthesize, BASE};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

mod connection;

pub const SERVICE: &str = "Dashbohub.OpenAI";
pub fn credential_id(db: &Connection, user: i64) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT value FROM user_settings WHERE user_id=? AND key='voice.credential'",
        [user],
        |r| r.get(0),
    )
    .optional()
}

pub fn handle(
    db: &Connection,
    user: i64,
    method: &str,
    route: &str,
    body: &Value,
) -> Result<Value> {
    if (method, route) == ("GET", "config") {
        return connection::state(db, user);
    }
    let client = client()?;
    let vault = connection::SystemVault;
    match (method, route) {
        ("PUT", "config") => connection::configure(
            db,
            user,
            &vault,
            &client,
            BASE,
            body["key"].as_str().ok_or("Schlüssel fehlt.")?.trim(),
        ),
        ("POST", "check") => connection::check_saved(db, user, &vault, &client, BASE),
        ("POST", "speak" | "command" | "live") => {
            let id = credential_id(db, user)?
                .ok_or("Hinterlege zuerst deinen OpenAI-Schlüssel in den Einstellungen.")?;
            let key = connection::Vault::read(&vault, &id)?;
            let result = if route == "live" {
                dashbo_voice::live_session(&client, BASE, &key, body)
            } else if route == "speak" {
                let text = body["text"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("Der Antworttext fehlt.")?;
                synthesize(&client, BASE, &key, text)
            } else {
                recognize(&client, BASE, &key, body)
            }?;
            let _ = connection::confirm_after_use(db, user, &id);
            Ok(result)
        }
        _ => Err("Unbekannte Sprachfunktion.".into()),
    }
}
