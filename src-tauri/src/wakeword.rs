use crate::store::{self, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use rustpotter::{
    Rustpotter, RustpotterConfig, ScoreMode, VADMode, WakewordLoad, WakewordRef,
    WakewordRefBuildFromBuffers, WakewordSave,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};
use uuid::Uuid;
#[cfg(test)]
mod tests;

const RATE: usize = 16_000;
const MAX_EXAMPLE: usize = 3 * RATE;
const MAX_CHUNK: usize = RATE * 3 / 10;

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS wakeword_models(
        user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
        phrase TEXT NOT NULL, sample_count INTEGER NOT NULL,
        revision TEXT NOT NULL, features BLOB NOT NULL
    );",
    )?;
    Ok(())
}

struct Listener {
    id: String,
    login: String,
    revision: String,
    detector: Rustpotter,
    pending: Vec<i16>,
}

type Listeners = HashMap<(PathBuf, i64), Listener>;
fn listeners() -> Result<MutexGuard<'static, Listeners>> {
    static LIVE: OnceLock<Mutex<Listeners>> = OnceLock::new();
    LIVE.get_or_init(Mutex::default)
        .lock()
        .map_err(|_| "Aktivierungserkennung ist nicht verfügbar.".into())
}

pub(super) fn signed_out(dir: &Path, user: i64, token: &str) {
    if let Ok(mut live) = listeners() {
        let key = (dir.to_owned(), user);
        if live
            .get(&key)
            .is_some_and(|s| s.login == store::digest(token))
        {
            live.remove(&key);
        }
    }
}

fn decode(value: &Value, limit: usize) -> Result<Vec<i16>> {
    let b64 = value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= (limit * 2).div_ceil(3) * 4)
        .ok_or("Ungültige PCM-Aufnahme oder Aufnahmedauer.")?;
    let bytes = STANDARD
        .decode(b64)
        .map_err(|_| "Ungültige PCM-Kodierung.")?;
    if bytes.is_empty() || bytes.len() % 2 != 0 || bytes.len() / 2 > limit {
        return Err("Ungültige PCM-Länge.".into());
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(i16::from_le_bytes)
        .collect())
}

fn energy(samples: &[i16]) -> f32 {
    // Remove any microphone DC offset when detecting silent leading/trailing frames.
    let mean = samples.iter().map(|&s| s as f32).sum::<f32>() / samples.len() as f32;
    (samples
        .iter()
        .map(|&s| (s as f32 - mean).powi(2))
        .sum::<f32>()
        / samples.len() as f32)
        .sqrt()
}

fn example(value: &Value) -> Result<Vec<u8>> {
    let samples = decode(value, MAX_EXAMPLE)?;
    const FRAME: usize = RATE / 100;
    let levels: Vec<_> = samples.chunks(FRAME).map(energy).collect();
    let threshold = (levels.iter().copied().fold(0., f32::max) * 0.08).max(85.);
    let first = levels
        .iter()
        .position(|v| *v >= threshold)
        .ok_or("Die Aufnahme enthält kein hörbares Aktivierungswort.")?;
    let last = levels
        .iter()
        .rposition(|v| *v >= threshold)
        .unwrap_or(first);
    if levels.iter().filter(|&&v| v >= threshold).count() < 18 {
        return Err("Das Aktivierungswort ist zu kurz oder zu leise.".into());
    }
    let start = first.saturating_sub(3) * FRAME;
    let end = ((last + 4) * FRAME).min(samples.len());
    let mut wav = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut wav,
        hound::WavSpec {
            channels: 1,
            sample_rate: RATE as u32,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for &s in &samples[start..end] {
        writer.write_sample(s)?;
    }
    writer.finalize()?;
    Ok(wav.into_inner())
}

fn status(db: &Connection, user: i64) -> Result<Value> {
    let result=db.query_row("SELECT phrase,sample_count FROM wakeword_models WHERE user_id=?",[user],|r|{
        Ok(json!({"trained":true,"phrase":r.get::<_,String>(0)?,"sampleCount":r.get::<_,u32>(1)?}))
    }).optional()?;
    Ok(result.unwrap_or_else(|| json!({"trained":false,"phrase":null,"sampleCount":0})))
}

fn train(db: &Connection, dir: &Path, user: i64, token: &str, body: &Value) -> Result<Value> {
    let phrase = store::required(body, "phrase")?;
    if phrase.chars().count() > 80 || phrase.chars().any(char::is_control) {
        return Err("Das Aktivierungswort ist zu lang oder enthält Steuerzeichen.".into());
    }
    let recordings = body["samples"]
        .as_array()
        .filter(|s| (3..=8).contains(&s.len()))
        .ok_or("Sprich das Aktivierungswort drei- bis achtmal ein.")?;
    let mut examples = HashMap::new();
    for (index, s) in recordings.iter().enumerate() {
        examples.insert(
            format!("{index}"),
            example(s).map_err(|e| format!("Aufnahme {}: {e}", index + 1))?,
        );
    }
    // Rustpotter extracts MFCC templates from the provided in-memory WAVs. The
    // serialized reference contains feature matrices, never the original samples.
    let reference =
        WakewordRef::new_from_sample_buffers("dashbo".into(), None, None, examples, 16)?;
    let features = reference.save_to_buffer()?;
    let mut live = listeners()?;
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    if store::authorize(&tx, token)?.id != user {
        return Err("Bitte erneut anmelden.".into());
    }
    tx.execute("INSERT INTO wakeword_models(user_id,phrase,sample_count,revision,features) VALUES(?,?,?,?,?)
        ON CONFLICT(user_id) DO UPDATE SET phrase=excluded.phrase,sample_count=excluded.sample_count,revision=excluded.revision,features=excluded.features",
        params![user,phrase,recordings.len(),Uuid::new_v4().to_string(),features])?;
    tx.commit()?;
    live.remove(&(dir.to_owned(), user));
    status(db, user)
}

fn start(db: &Connection, dir: &Path, user: i64, token: &str) -> Result<Value> {
    let mut live = listeners()?;
    let (revision, features): (String, Vec<u8>) = db
        .query_row(
            "SELECT revision,features FROM wakeword_models WHERE user_id=?",
            [user],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or("Nimm zuerst Beispiele für das Aktivierungswort auf.")?;
    let reference = WakewordRef::load_from_buffer(&features)?;
    let mut config = RustpotterConfig::default();
    config.detector.eager = true;
    // Keep the feature window continuous, but skip template comparisons during silence.
    config.detector.vad_mode = Some(VADMode::Easy);
    // A fast rendition can match the fast examples and score poorly against
    // the slow ones. Favor the closest examples, with an averaged-template
    // prefilter and multiple matching windows to reject short sound-alikes.
    config.detector.score_mode = ScoreMode::P90;
    config.detector.threshold = 0.59;
    config.detector.avg_threshold = 0.25;
    config.detector.min_scores = 4;
    let mut detector = Rustpotter::new(&config)?;
    detector.add_wakeword_ref("dashbo", reference)?;
    let id = Uuid::new_v4().to_string();
    live.insert(
        (dir.to_owned(), user),
        Listener {
            id: id.clone(),
            login: store::digest(token),
            revision,
            detector,
            pending: Vec::new(),
        },
    );
    Ok(json!({"sessionId":id}))
}

pub(super) fn handle(
    db: &Connection,
    dir: &Path,
    user: i64,
    token: &str,
    method: &str,
    parts: &[&str],
    body: &Value,
) -> Result<Value> {
    match (method, parts) {
        ("GET", []) => status(db, user),
        ("PUT", []) => train(db, dir, user, token, body),
        ("DELETE", []) => {
            let mut live = listeners()?;
            db.execute("DELETE FROM wakeword_models WHERE user_id=?", [user])?;
            live.remove(&(dir.to_owned(), user));
            status(db, user)
        }
        ("POST", ["start"]) => start(db, dir, user, token),
        ("POST", ["process" | "stop"]) => {
            let id = store::required(body, "sessionId")?;
            let key = (dir.to_owned(), user);
            let login = store::digest(token);
            let mut live = listeners()?;
            let current = live
                .get_mut(&key)
                .filter(|s| s.id == id && s.login == login);
            if parts == ["stop"] {
                if current.is_some() {
                    live.remove(&key);
                }
                return Ok(json!({}));
            }
            let session = current.ok_or("Die lokale Aktivierungssitzung ist beendet.")?;
            // A second app process can rename, replace, or delete this profile's model.
            if !db.query_row(
                "SELECT EXISTS(SELECT 1 FROM wakeword_models WHERE user_id=? AND revision=?)",
                params![user, session.revision],
                |r| r.get::<_, bool>(0),
            )? {
                live.remove(&key);
                return Err(
                    "Das Aktivierungswort hat sich geändert. Starte die Erkennung erneut.".into(),
                );
            }
            let samples = decode(&body["pcm"], MAX_CHUNK)?;
            if body["reset"] == true {
                session.pending.clear();
                session.detector.reset();
            }
            let carried = session.pending.len();
            session.pending.extend(samples);
            let size = session.detector.get_samples_per_frame();
            let mut frames = session.pending.chunks_exact(size);
            let matched_at = frames
                .by_ref()
                .position(|frame| session.detector.process_samples(frame.to_vec()).is_some())
                .map(|index| (index + 1) * size - carried);
            if matched_at.is_some() {
                live.remove(&key);
            } else {
                let consumed = session.pending.len() - frames.remainder().len();
                session.pending.drain(..consumed);
            }
            Ok(json!({"detected":matched_at.is_some(),"matchedAt":matched_at}))
        }
        _ => Err("Unbekannte Aktivierungsfunktion.".into()),
    }
}
