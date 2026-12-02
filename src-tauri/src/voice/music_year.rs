use serde_json::{json, Value};

const QUESTION: &str = "Welches Erscheinungsjahr meinst du?";

enum Mention {
    Absent,
    Exact(i64),
    Unclear,
}

fn number_word(value: i64) -> String {
    const UNITS: [&str; 20] = [
        "",
        "eins",
        "zwei",
        "drei",
        "vier",
        "fünf",
        "sechs",
        "sieben",
        "acht",
        "neun",
        "zehn",
        "elf",
        "zwölf",
        "dreizehn",
        "vierzehn",
        "fünfzehn",
        "sechzehn",
        "siebzehn",
        "achtzehn",
        "neunzehn",
    ];
    const TENS: [&str; 10] = [
        "", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig",
        "neunzig",
    ];
    if value < 20 {
        return UNITS[value as usize].into();
    }
    let tail = TENS[(value / 10) as usize];
    match value % 10 {
        0 => tail.into(),
        1 => format!("einund{tail}"),
        n => format!("{}und{tail}", UNITS[n as usize]),
    }
}

fn spoken_year(word: &str) -> Option<i64> {
    let (base, suffix) = [
        ("zweitausend", 2000),
        ("neunzehnhundert", 1900),
        ("achtzehnhundert", 1800),
    ]
    .into_iter()
    .find_map(|(prefix, base)| word.strip_prefix(prefix).map(|s| (base, s)))?;
    (0..100)
        .find(|n| number_word(*n) == suffix)
        .map(|n| base + n)
}

// Keep duplicate mentions of the same year, but never silently choose one of two years.
fn mention(text: &str, args: &Value, answering: bool) -> Mention {
    let text = text
        .to_lowercase()
        .replace("zwei tausend", "zweitausend")
        .replace("neunzehn hundert", "neunzehnhundert")
        .replace("achtzehn hundert", "achtzehnhundert");
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let proposed = args["year"].as_i64();
    let mut found = None;
    for (i, word) in words.iter().enumerate() {
        let last = i.checked_sub(1).map(|index| words[index]);
        let year_cue = matches!(
            last,
            Some(
                "aus"
                    | "von"
                    | "jahr"
                    | "jahre"
                    | "jahres"
                    | "jahrgang"
                    | "erschienen"
                    | "veröffentlicht"
            )
        );
        let filter_cue = year_cue
            || answering
            || words.len() == 1
            || found.is_some()
            || matches!(last, Some("musik" | "songs" | "lieder" | "platten"))
            || args["genre"]
                .as_str()
                .is_some_and(|genre| Some(genre.to_lowercase().as_str()) == last);
        // "von 808 State" names the artist; "Jazz von 225" leaves the year unclear.
        // Match the exact sequence around this occurrence, as a title may also contain
        // the same number as a separately requested release year.
        let in_title = ["artist", "album", "room", "crateName"]
            .iter()
            .filter_map(|k| args[*k].as_str())
            .any(|title| {
                let title = title.to_lowercase();
                let parts: Vec<_> = title
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|s| !s.is_empty())
                    .collect();
                !parts.is_empty()
                    && (parts.len() > 1 || !year_cue)
                    && words
                        .windows(parts.len())
                        .enumerate()
                        .any(|(start, actual)| {
                            actual == parts && (start..start + parts.len()).contains(&i)
                        })
            });
        if in_title && !answering {
            continue;
        }
        let year = if let Ok(n) = word.parse::<i64>() {
            if args["category"] == "new"
                && words
                    .get(i + 1)
                    .is_some_and(|unit| matches!(*unit, "tage" | "tagen" | "wochen"))
            {
                continue;
            }
            if !filter_cue && proposed != Some(n) {
                continue;
            }
            let confirmed_literal = words
                .iter()
                .any(|w| matches!(*w, "genau" | "exakt" | "wörtlich"));
            if !(1..=9999).contains(&n) || (word.len() != 4 && !confirmed_literal) {
                return Mention::Unclear;
            }
            n
        } else if word.ends_with("er")
            && word.trim_end_matches("er").parse::<u16>().is_ok()
            && !in_title
        {
            return Mention::Unclear;
        } else if let Some(n) = spoken_year(word) {
            // Some transcripts separate the millennium and the suffix.
            if n % 100 == 0 {
                if let Some(next) = words.get(i + 1) {
                    if let Some(tail) = (1..100).find(|v| number_word(*v) == *next) {
                        if found.replace(n + tail).is_some_and(|old| old != n + tail) {
                            return Mention::Unclear;
                        }
                        continue;
                    }
                }
            }
            n
        } else if year_cue
            && (word.contains("hundert") || (1..100).any(|n| number_word(n) == *word))
        {
            return Mention::Unclear;
        } else {
            continue;
        };
        if found.replace(year).is_some_and(|old| old != year) {
            return Mention::Unclear;
        }
    }
    found.map_or(Mention::Absent, Mention::Exact)
}

pub(super) fn ground(action: &mut Value, transcript: &str, context: &Value) {
    if action["name"] != "play_music" {
        return;
    }
    let turns = context.as_array().map(Vec::as_slice).unwrap_or_default();
    let answering = turns
        .last()
        .is_some_and(|t| t["role"] == "assistant" && t["content"] == QUESTION);
    let args = &mut action["args"];
    let mut evidence = mention(transcript, args, answering);
    let spoken = transcript.to_lowercase();
    let followup = answering
        || !args["year"].is_null()
        || spoken.split(|c: char| !c.is_alphanumeric()).any(|w| {
            matches!(
                w,
                "davon" | "erste" | "erstes" | "zweite" | "zweites" | "letzte" | "letztes" | "ja"
            )
        })
        || turns
            .last()
            .and_then(|turn| turn["content"].as_str())
            .is_some_and(|last| {
                last == "In welchem Raum möchtest du Musik hören?"
                    || args["album"]
                        .as_str()
                        .is_some_and(|album| last.to_lowercase().contains(&album.to_lowercase()))
            });
    if matches!(evidence, Mention::Absent) && followup {
        // A follow-up can select an album or supply the room for an earlier year request.
        // Assistant text does not establish a year that the listener never requested.
        for turn in turns.iter().rev().filter(|turn| turn["role"] == "user") {
            evidence = mention(turn["content"].as_str().unwrap_or_default(), args, false);
            if !matches!(evidence, Mention::Absent) {
                break;
            }
        }
    }
    match evidence {
        Mention::Exact(year) => args["year"] = json!(year),
        Mention::Absent if args["year"].is_null() || args["category"] == "new" => {
            args["year"] = Value::Null
        }
        _ => *action = json!({"name":"clarify","args":{"question":QUESTION}}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn music(year: Value) -> Value {
        json!({"name":"play_music","args":{"mode":"play","genre":"Jazz","year":year}})
    }
    #[test]
    fn explicit_years_override_wrong_model_guesses_and_damaged_years_ask() {
        for (text, expected) in [
            ("Spiele Jazz aus dem Jahr 2025", 2025),
            ("Jazz von zweitausendfünfundzwanzig", 2025),
            ("Spiele Jazz von neunzehn hundert einundneunzig", 1991),
        ] {
            let mut action = music(json!(2010));
            ground(&mut action, text, &Value::Null);
            assert_eq!(action["args"]["year"], expected);
            assert_eq!(action["args"]["genre"], "Jazz");
        }
        for text in [
            "Spiel Jazz von 225",
            "Spiele Jazz aus dem Jahr zweihundertfünfundzwanzig",
            "Jazz aus 2020 oder 2025",
            "Jazz aus den 90er Jahren",
            "Spiel Jazz",
        ] {
            let mut action = music(json!(2010));
            ground(&mut action, text, &Value::Null);
            assert_eq!(action["args"]["question"], QUESTION);
        }
        let mut action = music(Value::Null);
        ground(&mut action, "Spiel Jazz aus 225", &Value::Null);
        assert_eq!(action["args"]["question"], QUESTION);
    }
    #[test]
    fn explicit_followup_replaces_a_damaged_year_and_selection_inherits_an_actual_year() {
        let mut action = music(json!(2010));
        ground(
            &mut action,
            "2025",
            &json!([{"role":"user","content":"Spiel Jazz aus 225"},{"role":"assistant","content":QUESTION}]),
        );
        assert_eq!(action["args"]["year"], 2025);
        let mut chosen = music(Value::Null);
        ground(
            &mut chosen,
            "Das zweite bitte",
            &json!([{"role":"user","content":"Empfiehl mir Jazz aus 1964"}]),
        );
        assert_eq!(chosen["args"]["year"], 1964);
        let mut named = json!({"name":"play_music","args":{"artist":"Taylor Swift","album":"1989","year":null}});
        ground(&mut named, "Spiel 1989 von Taylor Swift", &Value::Null);
        assert!(named["args"]["year"].is_null());
    }
    #[test]
    fn numbers_inside_album_and_artist_names_do_not_change_the_query() {
        for artist in ["808 State", "2 Unlimited", "50 Cent"] {
            let mut action = json!({"name":"play_music","args":{"artist":artist,"year":null}});
            ground(
                &mut action,
                &format!("Spiel Musik von {artist}"),
                &Value::Null,
            );
            assert_eq!(action["name"], "play_music");
            assert!(action["args"]["year"].is_null());
        }
        let mut action =
            json!({"name":"play_music","args":{"album":"225","genre":"Ambient","year":null}});
        ground(&mut action, "Spiel ein Ambient-Album von 225", &Value::Null);
        assert_eq!(action["name"], "clarify");
    }
}
