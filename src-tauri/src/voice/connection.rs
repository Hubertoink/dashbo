use super::{credential_id, SERVICE};
use crate::store::Result;
#[cfg(test)]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(test)]
use dashbo_voice::provider::{direct_speech, MODEL, TTS_MODEL};
use dashbo_voice::provider::{verify, Status, Verification};
use reqwest::blocking::Client;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
#[cfg(test)]
use std::{io::Read, time::Duration};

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

#[cfg(test)]
mod tests;
