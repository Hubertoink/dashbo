use super::*;
use std::{fs, time::Instant};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("dashbo-wake-test-{}", Uuid::new_v4()));
        store::initialize(&dir).unwrap();
        let db = store::connect(&dir).unwrap();
        db.execute_batch("INSERT INTO calendars(id,name) VALUES(1,'Test');")
            .unwrap();
        for (id, name) in [(1, "one"), (2, "two")] {
            db.execute("INSERT INTO users(id,email,name,calendar_id,role,is_admin) VALUES(?,?,?,1,'member',0)",params![id,name,name]).unwrap();
        }
        for (id, token) in [(1, "a"), (1, "a2"), (2, "b")] {
            db.execute(
                "INSERT INTO sessions VALUES(?,?,unixepoch()+600)",
                params![store::digest(token), id],
            )
            .unwrap();
        }
        Self(dir)
    }
    fn call(&self, token: &str, method: &str, part: &str, body: Value) -> Result<Value> {
        crate::dispatch(
            &self.0,
            method,
            &format!("/desktop/wakeword{part}"),
            token,
            &body,
        )
    }
    fn start(&self) -> String {
        self.call("a", "POST", "/start", json!({})).unwrap()["sessionId"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn feed(&self, id: &str, samples: &[i16]) -> bool {
        samples.chunks(1536).any(|s| {
            let (carried, frame_size) = {
                let sessions = listeners().unwrap();
                let listener = &sessions[&(self.0.clone(), 1)];
                (
                    listener.pending.len(),
                    listener.detector.get_samples_per_frame(),
                )
            };
            let reply = self
                .call(
                    "a",
                    "POST",
                    "/process",
                    json!({"sessionId":id,"pcm":pcm(s)}),
                )
                .unwrap();
            let detected = reply["detected"].as_bool().unwrap();
            if detected {
                let offset = reply["matchedAt"].as_u64().unwrap() as usize;
                assert!((1..=s.len()).contains(&offset));
                assert_eq!((carried + offset) % frame_size, 0);
            } else {
                assert_eq!(reply.get("matchedAt"), Some(&Value::Null));
            }
            detected
        })
    }
    fn train(&self, recordings: &[Vec<i16>]) -> Result<Value> {
        self.call("a","PUT","",json!({"phrase":"Hey Dashbo","samples":recordings.iter().map(|s|pcm(s)).collect::<Vec<_>>()}))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Ok(mut live) = listeners() {
            live.retain(|(dir, _), _| dir != &self.0);
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn pcm(s: &[i16]) -> String {
    STANDARD.encode(s.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>())
}
fn pattern(variation: f32, reverse: bool) -> Vec<i16> {
    timed_pattern(variation, reverse, 1920)
}
fn timed_pattern(variation: f32, reverse: bool, segment_samples: usize) -> Vec<i16> {
    let segments = [
        (250., 1150.),
        (620., 1750.),
        (310., 830.),
        (850., 2200.),
        (420., 1300.),
    ];
    let mut out = vec![0; RATE / 5];
    for (i, &(low, high)) in segments.iter().enumerate() {
        let (low, high) = if reverse {
            segments[segments.len() - i - 1]
        } else {
            (low, high)
        };
        for sample in 0..segment_samples {
            let t = sample as f32 / RATE as f32;
            let angle = std::f32::consts::TAU * t;
            let envelope = (std::f32::consts::PI * sample as f32 / segment_samples as f32).sin();
            out.push(
                (((angle * low * variation).sin() * 0.7 + (angle * high * variation).sin() * 0.3)
                    * envelope
                    * 13000.) as i16,
            );
        }
    }
    out.extend(vec![0; RATE / 2]);
    out
}

#[test]
fn eight_mixed_tempo_examples_recognize_a_held_out_fast_rendition() {
    let f = Fixture::new();
    let words: Vec<_> = [1300, 1400, 1650, 1800, 2000, 2150, 2300, 2500]
        .into_iter()
        .map(|length| timed_pattern(1., false, length))
        .collect();
    f.train(&words).unwrap();
    let id = f.start();
    assert!(!f.feed(&id, &timed_pattern(1.002, true, 1340)));
    assert!(f.feed(&id, &timed_pattern(1.002, false, 1340)));
}

#[test]
fn skipping_backlogged_audio_resets_the_partial_word_and_pcm_remainder() {
    let f = Fixture::new();
    let words: Vec<_> = [0.99, 1., 1.01]
        .into_iter()
        .map(|v| pattern(v, false))
        .collect();
    f.train(&words).unwrap();
    let id = f.start();
    let utterance = pattern(1.002, false);
    let split = RATE / 2 + 17;
    assert!(!f.feed(&id, &utterance[..split]));
    let response = f
        .call(
            "a",
            "POST",
            "/process",
            json!({
                "sessionId":id, "reset":true, "pcm":pcm(&utterance[split..split+100])
            }),
        )
        .unwrap();
    assert_eq!(response["detected"], false);
    assert_eq!(listeners().unwrap()[&(f.0.clone(), 1)].pending.len(), 100);
    assert!(!f.feed(&id, &utterance[split + 100..]));
    assert!(f.feed(&id, &utterance));
}

#[test]
fn persistent_features_authentication_and_stream_lifecycle() {
    let f = Fixture::new();
    assert_eq!(
        f.call("a", "GET", "", Value::Null).unwrap()["trained"],
        false
    );
    assert!(f.call("a", "POST", "/start", Value::Null).is_err());
    assert!(f.train(&[]).is_err());
    assert!(f.train(&vec![vec![0; RATE / 2]; 3]).is_err());
    let words: Vec<_> = [0.99, 1., 1.01]
        .into_iter()
        .map(|v| pattern(v, false))
        .collect();
    let saved = f.train(&words).unwrap();
    assert_eq!(
        saved,
        json!({"trained":true,"phrase":"Hey Dashbo","sampleCount":3})
    );
    assert_eq!(
        f.call("b", "GET", "", Value::Null).unwrap()["trained"],
        false
    );
    assert!(f.train(&vec![vec![0; MAX_EXAMPLE + 1]; 3]).is_err());
    assert_eq!(f.call("a", "GET", "", Value::Null).unwrap(), saved);
    let id = f.start();
    let body = json!({"sessionId":id,"pcm":pcm(&vec![0;1536])});
    assert!(f.call("b", "POST", "/process", body.clone()).is_err());
    assert!(f.call("a2", "POST", "/process", body.clone()).is_err());
    assert!(!f.feed(&id, &vec![0; RATE * 2]));
    assert!(!f.feed(&id, &pattern(1., true)));
    assert!(f.feed(&id, &pattern(1.002, false)));
    assert!(f.call("a", "POST", "/process", body.clone()).is_err());
    let fresh = f.start();
    f.call("a", "POST", "/stop", json!({"sessionId":id}))
        .unwrap();
    assert!(!f.feed(&fresh, &[0; 85]));
    f.call("a", "POST", "/stop", json!({"sessionId":fresh}))
        .unwrap();
    assert!(f
        .call(
            "a",
            "POST",
            "/process",
            json!({"sessionId":fresh,"pcm":pcm(&[0;100])})
        )
        .is_err());
    let old = f.start();
    f.train(&words).unwrap();
    assert!(f
        .call(
            "a",
            "POST",
            "/process",
            json!({"sessionId":old,"pcm":pcm(&[0;100])})
        )
        .is_err());
    let logged_out = f.start();
    crate::dispatch(&f.0, "POST", "/auth/logout", "a", &Value::Null).unwrap();
    for token in ["a", "a2"] {
        assert!(f
            .call(
                token,
                "POST",
                "/process",
                json!({"sessionId":logged_out,"pcm":pcm(&[0;100])})
            )
            .is_err());
    }
    assert_eq!(
        f.call("a2", "DELETE", "", Value::Null).unwrap()["trained"],
        false
    );
    assert!(f.call("a2", "POST", "/start", Value::Null).is_err());
}

// Supply three PCM16 mono/16 kHz training WAVs plus a held-out rendering of the
// phrase and two unrelated phrases. The fixture contains no personal recordings.
#[test]
#[ignore = "set DASHBO_WAKE_TEST_AUDIO to the local synthetic speech fixture directory"]
fn held_out_spoken_phrase_and_idle_cost() {
    let dir = PathBuf::from(std::env::var_os("DASHBO_WAKE_TEST_AUDIO").unwrap());
    let wav = |name: &str| {
        let reader = hound::WavReader::open(dir.join(format!("{name}.wav"))).unwrap();
        assert_eq!(reader.spec().sample_rate, 16_000);
        assert_eq!(reader.spec().channels, 1);
        reader
            .into_samples::<i16>()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap()
    };
    let f = Fixture::new();
    f.train(&[wav("train1"), wav("train2"), wav("train3")])
        .unwrap();
    let id = f.start();
    let mut timings = Vec::new();
    for chunk in vec![0; RATE * 5].chunks(1536) {
        let t = Instant::now();
        assert!(!f.feed(&id, chunk));
        timings.push(t.elapsed());
    }
    timings.sort();
    eprintln!(
        "5 s silence / {} 96-ms chunks incl. SQLite: total {:?}, p95 {:?}, max {:?}",
        timings.len(),
        timings.iter().sum::<std::time::Duration>(),
        timings[timings.len() * 95 / 100],
        timings.last().unwrap()
    );
    for name in ["negative", "similar"] {
        assert!(!f.feed(&id, &wav(name)), "unrelated phrase: {name}");
    }
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if let Some(name) = path
            .file_stem()
            .and_then(|n| n.to_str())
            .filter(|n| n.starts_with("negative_"))
        {
            assert!(!f.feed(&id, &wav(name)), "unrelated phrase: {name}");
        }
    }
    assert!(
        f.feed(&id, &wav("positive")),
        "held-out pronunciation must activate"
    );
}
