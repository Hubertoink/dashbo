use chrono::{Datelike, NaiveDate, NaiveTime};
use serde_json::{json, Value};

const TITLE: &str = "change_title";
const SOURCE: &str = "change_source";
const TARGET: &str = "change_target";

pub(super) fn tool() -> Value {
    let optional = json!({"type":["string","null"]});
    super::tool("propose_calendar_change","Einen vorhandenen Termin zum Verschieben oder Löschen suchen und die Änderung nur vorschlagen. Beispiel „Verschiebe die Lesestunde von Freitag auf Montag um 15 Uhr“: Titel Lesestunde, Quelldatum Freitag, Zieldatum Montag, Zielzeit 15:00. „Lösche die Lesestunde“: operation=delete, Daten offen lassen. Die App prüft reale Treffer und holt vor Änderungen die Bestätigung ein. Keine IDs, keine erledigte Änderung behaupten. Keine Serie aus einem Plural oder einem Datum erraten.",json!({
        "operation":{"type":"string","enum":["move","delete"]},
        "title":{"type":"string","description":"Wörtlich genannter Titel oder eindeutiger Teil davon ohne Termin/Artikel und Datumszusätze. Wenn kein Titel vorliegt, Rückfrage change_title."},
        "dateReference":{"type":["string","null"],"description":"Nur der wörtlich genannte Kalendertag des ursprünglichen Termins, sonst null. Niemals das Ziel oder einen geratenen Tag nennen."},
        "time":{"type":["string","null"],"description":"Ausdrücklich genannte Anfangszeit des ursprünglichen Termins in HH:mm, sonst null."},
        "newDateReference":{"type":["string","null"],"description":"Wörtlich genanntes Verschiebeziel (Datum). Wenn nur die Uhrzeit geändert wird, null."},
        "newTime":optional,
        "scope":{"type":["string","null"],"enum":["occurrence","series",null],"description":"Nur bei ausdrücklich genannter ganzer Serie bzw. ausdrücklich nur einem Vorkommen. Sonst null."}
    }))
}

fn question(reason: &str) -> Value {
    let (_, text) = super::CLARIFICATIONS
        .iter()
        .find(|(r, _)| *r == reason)
        .unwrap();
    json!({"name":"clarify","args":{"question":text}})
}

fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | ':' | '-'))
        .map(|w| w.trim_matches(['-', ':', '.']))
        .filter(|w| !w.is_empty())
        .flat_map(|w| match w.rsplit_once('-') {
            Some((name, suffix)) if !name.is_empty() && word_is(suffix, &["termin", "termine"]) => {
                vec![name, suffix]
            }
            _ => vec![w],
        })
        .map(str::to_owned)
        .collect()
}

fn operation(words: &[String]) -> Option<&'static str> {
    let w = words.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>();
    if w.iter().any(|w| {
        matches!(
            w.as_str(),
            "nicht"
                | "nie"
                | "keinesfalls"
                | "vielleicht"
                | "wenn"
                | "hypothetisch"
                | "wieso"
                | "warum"
                | "wie"
                | "falls"
                | "aufgabe"
                | "aufgaben"
                | "to-do"
                | "todo"
                | "notiz"
                | "notiere"
                | "notier"
                | "datei"
                | "crate"
                | "playlist"
                | "album"
                | "erinnerung"
        )
    }) {
        return None;
    }
    let mut op = None;
    for word in &w {
        let intent = match word.as_str() {
            "verschiebe" | "verschieb" | "verschieben" | "verleg" | "verlege" | "verlegen" => {
                Some("move")
            }
            "ändere" | "ändern" if w.iter().any(|s| s == "auf") => Some("move"),
            "lösche" | "lösch" | "löschen" | "loesche" | "loeschen" | "streiche" | "streich"
            | "streichen" | "entferne" | "entfernen" | "absagen" => Some("delete"),
            "sag" | "sage" if w.iter().any(|s| s == "ab") => Some("delete"),
            _ => None,
        };
        if let Some(intent) = intent {
            if op.is_some_and(|earlier| earlier != intent) {
                return None;
            }
            op = Some(intent);
        }
    }
    op
}

pub(super) struct Change {
    op: &'static str,
    text: String,
}

pub(super) fn request(transcript: &str, context: &Value) -> Option<Change> {
    let current = tokens(transcript);
    if let Some(op) = operation(&current) {
        return Some(Change {
            op,
            text: transcript.to_owned(),
        });
    }
    // A reply belongs to a previous proposal only after one of our specific edit questions.
    // Pending candidate/confirmation replies have an independent, transcription-only path.
    let history = context.as_array()?;
    let mut text = transcript.to_owned();
    for pair in history.rchunks_exact(2) {
        if pair[0]["role"] != "user" || pair[1]["role"] != "assistant" {
            return None;
        }
        let answer = &pair[1]["content"];
        let previous = pair[0]["content"].as_str()?;
        if *answer == question(TARGET)["args"]["question"] {
            text = format!("{previous} auf {text}");
        } else if *answer == question(SOURCE)["args"]["question"] {
            // Keep the new source qualifier on the source side of an existing move request.
            if let Some((head, tail)) = previous.split_once(" auf ") {
                text = format!("{head} am {text} auf {tail}");
            } else {
                text = format!("{previous} am {text}");
            }
        } else if *answer == question(TITLE)["args"]["question"] {
            text = format!("{text} {previous}");
        } else {
            return None;
        }
        if let Some(op) = operation(&tokens(previous)) {
            return Some(Change { op, text });
        }
    }
    None
}

fn word_is(word: &str, options: &[&str]) -> bool {
    options.iter().any(|s| word.eq_ignore_ascii_case(s))
}

fn scope(words: &[String]) -> Option<&'static str> {
    let phrase = words.join(" ").to_lowercase();
    if [
        "ganze serie",
        "gesamte serie",
        "komplette serie",
        "ganzen serie",
        "gesamten serie",
        "alle vorkommen",
        "ganze terminserie",
        "komplette terminserie",
        "gesamte terminserie",
    ]
    .iter()
    .any(|s| phrase.contains(s))
    {
        Some("series")
    } else if [
        "nur diesen termin",
        "nur dieses vorkommen",
        "nur diesen einen",
        "nur dieses mal",
        "nur diesmal",
        "nur die eine",
        "nur den einen",
        "nur diese eine",
    ]
    .iter()
    .any(|s| phrase.contains(s))
    {
        Some("occurrence")
    } else {
        None
    }
}

fn clock(word: &str) -> Option<String> {
    let t = NaiveTime::parse_from_str(word, "%H:%M").ok()?;
    Some(t.format("%H:%M").to_string())
}

fn day(fragment: &str, today: NaiveDate, selected: Option<NaiveDate>) -> Option<NaiveDate> {
    if let Some(d) = super::dates::resolve(fragment, today, selected) {
        return Some(d);
    }
    let lower = fragment.to_lowercase();
    let s = lower
        .trim_start_matches("am ")
        .trim_start_matches("vom ")
        .trim_start_matches("den ")
        .trim_end_matches('.');
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let mut parts = s
        .split(|c: char| c == '.' || c.is_whitespace())
        .filter(|v| !v.is_empty());
    let n = parts.next()?.parse::<u32>().ok()?;
    let m = parts.next()?;
    let month = m.parse::<u32>().ok().or_else(|| {
        [
            "januar",
            "februar",
            "märz",
            "april",
            "mai",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "dezember",
        ]
        .iter()
        .position(|v| *v == m)
        .map(|i| i as u32 + 1)
    })?;
    let y = match parts.next() {
        Some(y) if y.len() == 4 => y.parse::<i32>().ok()?,
        Some(_) => return None,
        None => today.year() + i32::from(month < today.month()),
    };
    if parts.next().is_some() {
        return None;
    }
    NaiveDate::from_ymd_opt(y, month, n)
}

#[derive(Default)]
struct Segment {
    date: Option<NaiveDate>,
    time: Option<String>,
    rest: Vec<String>,
}

fn segment(words: &[String], today: NaiveDate, selected: Option<NaiveDate>) -> Option<Segment> {
    let mut out = Segment::default();
    let mut i = 0;
    while i < words.len() {
        if let Some((count, d)) = (1..=(words.len() - i).min(5)).rev().find_map(|count| {
            day(&words[i..i + count].join(" "), today, selected).map(|d| (count, d))
        }) {
            if out.date.replace(d).is_some() {
                return None;
            }
            i += count;
            continue;
        }
        let word = &words[i];
        let followed_by_uhr = words.get(i + 1).is_some_and(|w| word_is(w, &["uhr"]));
        if let Some(t) = clock(word).or_else(|| {
            followed_by_uhr
                .then(|| {
                    word.parse::<u8>()
                        .ok()
                        .filter(|h| *h < 24)
                        .map(|h| format!("{h:02}:00"))
                })
                .flatten()
        }) {
            if out.time.replace(t).is_some() {
                return None;
            }
            i += 1 + usize::from(followed_by_uhr);
            continue;
        }
        out.rest.push(word.clone());
        i += 1;
    }
    Some(out)
}

impl Change {
    fn halves(&self) -> (Vec<String>, Vec<String>) {
        let words = tokens(&self.text);
        if self.op == "move" {
            if let Some(index) = words.iter().position(|w| word_is(w, &["auf"])) {
                return (words[..index].to_vec(), words[index + 1..].to_vec());
            }
        }
        (words, vec![])
    }

    pub(super) fn direct(&self, today: NaiveDate, selected: Option<NaiveDate>) -> Option<Value> {
        let (source, target) = self.halves();
        let first = source
            .iter()
            .find(|w| !word_is(w, &["bitte", "hey", "dashbo"]))?;
        let polite = word_is(first, &["kannst", "könntest", "würdest"])
            && source.iter().any(|w| word_is(w, &["du"]));
        if !polite
            && !word_is(
                first,
                &[
                    "verschiebe",
                    "verschieb",
                    "verlege",
                    "verleg",
                    "lösche",
                    "lösch",
                    "streiche",
                    "streich",
                    "entferne",
                ],
            )
        {
            return None;
        }
        let src = segment(&source, today, selected)?;
        let dst = segment(&target, today, selected)?;
        if dst.rest.iter().any(|w| {
            !word_is(
                w,
                &[
                    "auf",
                    "den",
                    "um",
                    "bitte",
                    "uhr",
                    "verschieben",
                    "verlegen",
                ],
            )
        }) {
            return None;
        }
        let title: Vec<_> = src
            .rest
            .iter()
            .filter(|w| {
                !word_is(
                    w,
                    &[
                        "verschiebe",
                        "verschieb",
                        "verlege",
                        "verleg",
                        "lösche",
                        "lösch",
                        "streiche",
                        "streich",
                        "entferne",
                        "kannst",
                        "könntest",
                        "würdest",
                        "du",
                        "mir",
                        "verschieben",
                        "verlegen",
                        "löschen",
                        "streichen",
                        "entfernen",
                        "bitte",
                        "dashbo",
                        "hey",
                        "den",
                        "die",
                        "das",
                        "meine",
                        "meinen",
                        "unseren",
                        "unsere",
                        "termin",
                        "termine",
                        "am",
                        "von",
                        "vom",
                        "um",
                    ],
                )
            })
            .collect();
        // A single uncomplicated name can be grounded locally. Qualifiers, quoted multiword
        // titles, series scope, or alternative word orders go through the structured model tool.
        if title.len() != 1
            || !title[0].chars().all(char::is_alphabetic)
            || word_is(
                title[0],
                &[
                    "ihn", "sie", "alles", "alle", "diesen", "diese", "es", "da", "serie",
                    "termine", "kalender", "morgen", "uhr",
                ],
            )
        {
            return None;
        }
        if self.op == "move" && dst.date.is_none() && dst.time.is_none() {
            return Some(question(TARGET));
        }
        Some(self.proposal(title[0], &src, &dst, None))
    }

    fn proposal(
        &self,
        title: &str,
        source: &Segment,
        target: &Segment,
        scope: Option<&str>,
    ) -> Value {
        json!({"name":"propose_calendar_change","args":{"operation":self.op,"title":title,"date":source.date,"time":source.time,
            "newDate":target.date,"newTime":target.time,"scope":scope}})
    }
}

fn referenced(
    raw: &Value,
    text: &str,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> Result<Option<NaiveDate>, ()> {
    let Some(s) = raw.as_str() else {
        return if raw.is_null() { Ok(None) } else { Err(()) };
    };
    let fragment = tokens(s).join(" ").to_lowercase();
    let actual = tokens(text).join(" ").to_lowercase();
    if fragment.is_empty() || !format!(" {actual} ").contains(&format!(" {fragment} ")) {
        return Err(());
    }
    day(s, today, selected).map(Some).ok_or(())
}

pub(super) fn ground(
    change: Option<&Change>,
    action: Value,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> Value {
    let Some(change) = change else {
        return super::no_command();
    };
    if let Some(plan) = change.direct(today, selected) {
        return plan;
    }
    if action["name"] == "clarify" {
        return action;
    }
    if action["name"] != "propose_calendar_change" {
        return question(TITLE);
    }
    let args = &action["args"];
    let Some(title) = args["title"].as_str().map(str::trim).filter(|s| {
        !s.is_empty()
            && !word_is(
                s,
                &[
                    "termin", "termine", "alles", "alle", "sie", "ihn", "ihm", "diesen", "serie",
                    "kalender",
                ],
            )
    }) else {
        return question(TITLE);
    };
    if !format!(" {} ", tokens(&change.text).join(" ").to_lowercase())
        .contains(&format!(" {} ", tokens(title).join(" ").to_lowercase()))
    {
        return question(TITLE);
    }
    let (src_words, dst_words) = change.halves();
    let Some(mut src) = segment(&src_words, today, selected) else {
        return question(SOURCE);
    };
    let Some(mut dst) = segment(&dst_words, today, selected) else {
        return question(TARGET);
    };
    let explicitly_split = !dst_words.is_empty();
    for (segment, date_field, time_field, reason, words) in [
        (&mut src, "dateReference", "time", SOURCE, &src_words),
        (&mut dst, "newDateReference", "newTime", TARGET, &dst_words),
    ] {
        if reason == TARGET && change.op == "delete" {
            continue;
        }
        if words.iter().any(|w| word_is(w, &["oder"])) {
            return question(reason);
        }
        let heard = if explicitly_split {
            words.join(" ")
        } else {
            change.text.clone()
        };
        match referenced(&args[date_field], &heard, today, selected) {
            Ok(Some(d)) => segment.date = Some(d),
            Ok(None) => {}
            Err(()) => return question(reason),
        }
        if segment.date.is_none()
            && segment.rest.iter().any(|w| {
                word_is(
                    w,
                    &[
                        "am",
                        "woche",
                        "monat",
                        "wochenende",
                        "weihnachten",
                        "ostern",
                        "irgendwann",
                    ],
                )
            })
        {
            return question(reason);
        }
        if let Some(time) = args[time_field].as_str() {
            let Some(t) = clock(time) else {
                return question(reason);
            };
            if segment.time.is_none() {
                if !heard
                    .to_lowercase()
                    .split_whitespace()
                    .any(|w| matches!(w, "um" | "halb" | "viertel" | "uhr"))
                {
                    return question(reason);
                }
                segment.time = Some(t);
            }
        }
    }
    if !explicitly_split && change.op == "move" {
        // The text may say "statt Freitag lieber Montag". Only explicit model references
        // can distinguish the source from destination when no "auf" separates them.
        if args["dateReference"].is_null() {
            src.date = None;
        }
        if args["time"].is_null() {
            src.time = None;
        }
    }
    if change.op == "move" && dst.date.is_none() && dst.time.is_none() {
        return question(TARGET);
    }
    change.proposal(title, &src, &dst, scope(&tokens(&change.text)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn today() -> NaiveDate {
        "2026-12-02".parse().unwrap()
    }
    fn model(title: &str) -> Value {
        json!({"name":"propose_calendar_change","args":{"operation":"delete","title":title,"dateReference":null,"time":null,"newDateReference":null,"newTime":null,"scope":"series"}})
    }
    fn run(s: &str, action: Value) -> Value {
        ground(
            request(s, &Value::Null).as_ref(),
            action,
            today(),
            Some("2027-01-11".parse().unwrap()),
        )
    }
    #[test]
    fn direct_german_requests_propose_real_lookup_instead_of_listing_or_deleting() {
        let wrong = json!({"name":"read_calendar_day","args":{"date":"2001-01-01"}});
        for wording in [
            "Verschiebe meine Lesestunde von Freitag um 10 Uhr auf Montag um 15 Uhr.",
            "Kannst du die Lesestunde Freitag um 10 Uhr auf Montag um 15 Uhr verschieben?",
        ] {
            assert_eq!(
                run(wording, wrong.clone()),
                json!({"name":"propose_calendar_change","args":{"operation":"move","title":"Lesestunde","date":"2026-12-04","time":"10:00","newDate":"2026-12-07","newTime":"15:00","scope":null}})
            );
        }
        for wording in [
            "Bitte lösche die Lesestunde!",
            "Kannst du meine Lesestunde löschen?",
            "Kannst du meine Lesestunde-Termine bitte löschen?",
            "Kannst du meine Lesestunde Termine bitte löschen?",
        ] {
            assert_eq!(
                run(wording, wrong.clone()),
                json!({"name":"propose_calendar_change","args":{"operation":"delete","title":"Lesestunde","date":null,"time":null,"newDate":null,"newTime":null,"scope":null}})
            );
        }
        assert_eq!(
            run("Verschiebe die Lesestunde auf 15:30.", wrong.clone())["args"]["newDate"],
            Value::Null
        );
        assert_eq!(
            run("Verschiebe die Lesestunde auf 15:30.", wrong.clone())["args"]["newTime"],
            "15:30"
        );
        assert_eq!(
            run("Lösche die Lesestunde am ausgewählten Tag.", wrong)["args"]["date"],
            "2027-01-11"
        );
    }

    #[test]
    fn complex_commands_ground_titles_dates_and_explicit_scope_without_model_ids() {
        let mut proposal = model("Lesestunde mit Marie");
        proposal["args"]["id"] = json!("fabricated");
        proposal["args"]["newDateReference"] = json!("14. Dezember");
        let text="Ich möchte die ganze Serie Lesestunde mit Marie von übermorgen auf den 14. Dezember verschieben.";
        let out = run(text, proposal.clone());
        assert_eq!(out["name"], "propose_calendar_change");
        assert_eq!(out["args"]["operation"], "move");
        assert_eq!(out["args"]["date"], "2026-12-04");
        assert_eq!(out["args"]["newDate"], "2026-12-14");
        assert_eq!(out["args"]["scope"], "series");
        assert!(out["args"].get("id").is_none());
        let instance = run(
            "Bitte nur diesen Termin Lesestunde mit Marie löschen.",
            model("Lesestunde mit Marie"),
        );
        assert_eq!(instance["args"]["scope"], "occurrence");
        let ordinary = run(
            "Ich möchte die Lesestunde mit Marie löschen.",
            model("Lesestunde mit Marie"),
        );
        assert_eq!(ordinary["args"]["scope"], Value::Null);
        proposal["args"]["newDateReference"] = json!("Dienstag");
        assert_eq!(run(text, proposal), question(TARGET));
        assert_eq!(run(text, model("Erfundene Person")), question(TITLE));
    }

    #[test]
    fn missing_target_and_ambiguous_dates_require_clarification() {
        let first = "Verschiebe bitte die Lesestunde.";
        assert_eq!(run(first, model("Lesestunde")), question(TARGET));
        let history = json!([{"role":"user","content":first},{"role":"assistant","content":question(TARGET)["args"]["question"]}]);
        let reply = request("Morgen um 17 Uhr.", &history).unwrap();
        let proposal = reply.direct(today(), None).unwrap();
        assert_eq!(proposal["args"]["title"], "Lesestunde");
        assert_eq!(proposal["args"]["newDate"], "2026-12-03");
        assert_eq!(proposal["args"]["newTime"], "17:00");
        assert_eq!(
            run(
                "Lösche die Lesestunde am Freitag oder Samstag.",
                model("Lesestunde")
            ),
            question(SOURCE)
        );
        assert_eq!(
            run(
                "Verschiebe die Lesestunde auf Freitag oder Samstag.",
                model("Lesestunde")
            ),
            question(TARGET)
        );
        assert_eq!(
            run(
                "Bitte die Lesestunde am 31. Februar löschen.",
                model("Lesestunde")
            ),
            question(SOURCE)
        );
        for utterance in [
            "Was steht heute im Kalender?",
            "Wie kann ich einen Termin löschen?",
            "Lösche die Lesestunde nicht.",
            "Entferne die Crate Lesestunde.",
            "Die Lesestunde wurde verschoben.",
        ] {
            assert_eq!(
                run(utterance, model("Lesestunde")),
                super::super::no_command()
            );
        }
    }
}
