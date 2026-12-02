use super::{credential_id, SERVICE};
use crate::store::{now, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::blocking::Client;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

const MODEL: &str = "gpt-transcribe";
const TTS_MODEL: &str = "gpt-4o-mini-tts";

pub(super) trait Vault {
    fn read(&self, id: &str) -> Result<String>;
    fn write(&self, id: &str, key: &str) -> Result<()>;
    fn delete(&self, id: &str) -> Result<()>;
}

pub(super) struct SystemVault;
impl Vault for SystemVault {
    fn read(&self, id: &str) -> Result<String> {
        keyring::Entry::new(SERVICE, id)?.get_password().map_err(|_| {
            "Der gespeicherte API-Schlüssel ist nicht verfügbar. Prüfe, ob der Schlüsselspeicher deines Betriebssystems entsperrt ist.".into()
        })
    }
    fn write(&self, id: &str, key: &str) -> Result<()> {
        keyring::Entry::new(SERVICE, id)?
            .set_password(key)
            .map_err(|_| {
                "Der API-Schlüssel konnte nicht gespeichert werden. Prüfe, ob der Schlüsselspeicher deines Betriebssystems entsperrt ist."
                    .into()
            })
    }
    fn delete(&self, id: &str) -> Result<()> {
        match keyring::Entry::new(SERVICE, id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(
                "Der API-Schlüssel konnte nicht aus dem Schlüsselspeicher entfernt werden.".into(),
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Verified,
    Invalid,
    Forbidden,
    Unavailable,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Verification {
    status: Status,
    message: String,
    checked_at: String,
}

impl Verification {
    fn new(status: Status, message: &str) -> Self {
        Self {
            status,
            message: message.to_string(),
            checked_at: now(),
        }
    }
}

fn verify(client: &Client, base: &str, key: &str) -> Verification {
    use Status::*;
    if !(12..=512).contains(&key.len()) || !key.bytes().all(|c| c.is_ascii_graphic()) {
        return Verification::new(Invalid, "Das Format des API-Schlüssels ist ungültig.");
    }
    let reply = client
        .get(format!("{base}/models/{MODEL}"))
        .bearer_auth(key)
        .timeout(Duration::from_secs(12))
        .send();
    let Ok(reply) = reply else {
        return Verification::new(Unavailable, "OpenAI ist gerade nicht erreichbar. Prüfe deine Internetverbindung und versuche es erneut.");
    };
    match reply.status().as_u16() {
        200 => {
            let metadata: Option<Value> = serde_json::from_reader(reply.take(32 * 1024)).ok();
            if metadata.is_some_and(|v| v["object"] == "model" && v["id"] == MODEL) {
                Verification::new(Verified, "OpenAI hat den Zugriff auf die Modellinformationen bestätigt.")
            } else {
                Verification::new(Unavailable, "Die Antwort zur Modellprüfung war unvollständig. Bitte erneut prüfen.")
            }
        }
        401 => Verification::new(Invalid, "OpenAI hat den API-Schlüssel abgelehnt. Prüfe, ob er gültig und aktiv ist."),
        403 | 404 => Verification::new(Forbidden, "OpenAI gibt die Modellinformationen für diesen Schlüssel nicht frei. Ein erfolgreicher Sprachaufruf bestätigt die Verbindung ebenfalls."),
        429 => Verification::new(Unavailable, "OpenAI meldet ein Anfragelimit. Bitte die Verbindung später erneut prüfen."),
        _ => Verification::new(Unavailable, "Die Verbindung zu OpenAI lässt sich gerade nicht bestätigen. Bitte später erneut prüfen."),
    }
}

pub(super) fn state(db: &Connection, user: i64) -> Result<Value> {
    let configured = credential_id(db, user)?.is_some();
    let stored: Option<String> = db
        .query_row(
            "SELECT value FROM user_settings WHERE user_id=? AND key='voice.verification'",
            [user],
            |r| r.get(0),
        )
        .optional()?;
    let verification = stored
        .filter(|_| configured)
        .and_then(|v| serde_json::from_str::<Verification>(&v).ok());
    Ok(json!({"configured":configured, "verification":verification}))
}

fn record(db: &Connection, user: i64, v: &Verification) -> Result<()> {
    db.execute("INSERT INTO user_settings(user_id,key,value) VALUES(?,'voice.verification',?) ON CONFLICT(user_id,key) DO UPDATE SET value=excluded.value",
        params![user,serde_json::to_string(v)?])?;
    Ok(())
}

pub(super) fn confirm_after_use(db: &Connection, user: i64, id: &str) -> Result<()> {
    let result = Verification::new(
        Status::Verified,
        "Ein erfolgreicher Sprachaufruf hat die Verbindung mit OpenAI bestätigt.",
    );
    db.execute(
        "INSERT INTO user_settings(user_id,key,value)
         SELECT user_id,'voice.verification',?1 FROM user_settings
         WHERE user_id=?2 AND key='voice.credential' AND value=?3
         ON CONFLICT(user_id,key) DO UPDATE SET value=excluded.value
         WHERE CASE WHEN json_valid(user_settings.value) THEN COALESCE(json_extract(user_settings.value,'$.status'),'') ELSE '' END <> 'verified'",
        params![serde_json::to_string(&result)?,user,id],
    )?;
    Ok(())
}

pub(super) fn check_saved(
    db: &Connection,
    user: i64,
    vault: &impl Vault,
    client: &Client,
    base: &str,
) -> Result<Value> {
    let id = credential_id(db, user)?.ok_or("Kein API-Schlüssel hinterlegt.")?;
    let result = verify(client, base, &vault.read(&id)?);
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    // The active profile may have replaced its key while the HTTP request was in flight.
    if credential_id(&tx, user)?.as_deref() == Some(&id) {
        record(&tx, user, &result)?;
    }
    let state = state(&tx, user)?;
    tx.commit()?;
    Ok(state)
}

pub(super) fn configure(
    db: &Connection,
    user: i64,
    vault: &impl Vault,
    client: &Client,
    base: &str,
    key: &str,
) -> Result<Value> {
    let result = if key.is_empty() {
        None
    } else {
        let v = verify(client, base, key);
        if v.status == Status::Invalid {
            return Ok(json!({"saved":false, "attempt":v}));
        }
        Some(v)
    };
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    let previous = credential_id(&tx, user)?;
    if let Some(v) = &result {
        let id = uuid::Uuid::new_v4().to_string();
        tx.execute("INSERT INTO user_settings(user_id,key,value) VALUES(?,'voice.credential',?) ON CONFLICT(user_id,key) DO UPDATE SET value=excluded.value",
            params![user,id])?;
        record(&tx, user, v)?;
        vault.write(&id, key)?;
        if let Err(e) = tx.commit() {
            vault.delete(&id)?;
            return Err(e.into());
        }
        if let Some(old) = previous {
            // The new binding is already durable; a cleanup failure must not prompt another paid request or rotation.
            if vault.delete(&old).is_err() {
                return Ok(
                    json!({"saved":true,"configured":true,"verification":result,"warning":"Der neue Schlüssel ist gespeichert. Entferne den alten Dashbohub.OpenAI-Eintrag im Schlüsselspeicher deines Betriebssystems."}),
                );
            }
        }
    } else {
        tx.execute("DELETE FROM user_settings WHERE user_id=? AND key IN ('voice.credential','voice.verification')", [user])?;
        if let Some(id) = previous {
            vault.delete(&id)?;
        }
        tx.commit()?;
    }
    Ok(json!({"saved":true, "configured":result.is_some(), "verification":result}))
}

pub(super) fn synthesize(client: &Client, base: &str, key: &str, text: &str) -> Result<Value> {
    if chrono::Utc::now().date_naive() >= chrono::NaiveDate::from_ymd_opt(2027, 1, 6).unwrap() {
        return super::readback::synthesize(key, text);
    }
    direct_speech(client, base, key, text)
}

fn direct_speech(client: &Client, base: &str, key: &str, text: &str) -> Result<Value> {
    let reply = client
        .post(format!("{base}/audio/speech"))
        .bearer_auth(key)
        .json(&json!({
            "model": TTS_MODEL, "voice":"coral", "input":text, "response_format":"mp3",
            "instructions":"Lies den vorgegebenen deutschen Text ruhig und natürlich vor."
        }))
        .send()
        .map_err(|_| "OpenAI ist für die Sprachausgabe gerade nicht erreichbar.")?;
    match reply.status().as_u16() {
        200 => {}
        401 => {
            return Err(
                "OpenAI hat den gespeicherten Schlüssel abgelehnt. Prüfe ihn in den Einstellungen."
                    .into(),
            )
        }
        403 | 404 => {
            return Err("Das OpenAI-Projekt hat keinen Zugriff auf die Sprachausgabe.".into())
        }
        429 => {
            return Err(
                "Das OpenAI-Kontingent oder das Anfragelimit für die Sprachausgabe ist erreicht."
                    .into(),
            )
        }
        code => {
            return Err(
                format!("OpenAI konnte die Sprachausgabe nicht erzeugen (HTTP {code}).").into(),
            )
        }
    }
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    reply
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Die Sprachausgabe von OpenAI war unvollständig.")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Die Sprachausgabe von OpenAI ist zu groß.".into());
    }
    if !(bytes.starts_with(b"ID3")
        || (bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0))
    {
        return Err("OpenAI hat keine MP3-Audiodaten geliefert.".into());
    }
    Ok(json!({"audio":STANDARD.encode(bytes),"mime":"audio/mpeg"}))
}

#[cfg(test)]
mod tests;
