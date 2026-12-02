use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Value};

const DAYS: [&str; 7] = [
    "montag",
    "dienstag",
    "mittwoch",
    "donnerstag",
    "freitag",
    "samstag",
    "sonntag",
];

pub(super) fn selected(body: &Value) -> Option<NaiveDate> {
    let text = body["selectedDate"].as_str()?;
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    (text == date.to_string()).then_some(date)
}

pub(super) fn context(today: NaiveDate, selected: Option<NaiveDate>) -> String {
    let days = (0..=7)
        .map(|offset| {
            let day = today + Duration::days(offset);
            format!(
                "{} {}",
                DAYS[day.weekday().num_days_from_monday() as usize],
                day
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("Lokales Heute: {today}. Kalenderdaten ab heute: {days}. Ausgewählter Tag: {}. Benutze den ausgewählten Tag nur für Verweise wie „an diesem/ausgewählten Tag“. „Freitag“ ist der nächste Freitag ab heute, einschließlich heute. „Nächsten Freitag“ liegt strikt nach heute.", selected.map(|d| d.to_string()).unwrap_or_else(||"keiner".into()))
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

pub(super) fn resolve(
    reference: &str,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> Option<NaiveDate> {
    let words = words(reference);
    let phrase = words.join(" ");
    if matches!(
        phrase.as_str(),
        "an diesem tag"
            | "diesem tag"
            | "dieser tag"
            | "ausgewählter tag"
            | "ausgewählten tag"
            | "am ausgewählten tag"
            | "an dem ausgewählten tag"
            | "am markierten tag"
    ) {
        return selected;
    }
    let offset = match phrase.as_str() {
        "heute" => Some(0),
        "gestern" => Some(-1),
        "vorgestern" => Some(-2),
        "morgen" => Some(1),
        "übermorgen" => Some(2),
        _ => None,
    };
    if let Some(offset) = offset {
        return Some(today + Duration::days(offset));
    }
    if matches!(
        words.last()?.as_str(),
        "am" | "an" | "dem" | "den" | "der" | "in"
    ) {
        return None;
    }
    let name = words
        .iter()
        .find(|word| DAYS.contains(&word.as_str()) || *word == "sonnabend")?;
    let weekday = if name == "sonnabend" {
        5
    } else {
        DAYS.iter().position(|d| *d == name)? as i64
    };
    let delta = weekday - i64::from(today.weekday().num_days_from_monday());
    let rest = words
        .iter()
        .filter(|w| *w != name && !matches!(w.as_str(), "am" | "an" | "dem" | "den" | "der" | "in"))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let strict_next = delta.rem_euclid(7);
    let offset = match rest.as_str() {
        "" | "kommenden" | "kommender" => strict_next,
        "nächsten" | "nächster" => {
            if strict_next == 0 {
                7
            } else {
                strict_next
            }
        }
        "letzten" | "letzter" | "vergangenen" | "vorigen" => {
            if strict_next == 0 {
                -7
            } else {
                strict_next - 7
            }
        }
        "diesen" | "dieser" | "diese woche" | "dieser woche" => delta,
        "nächste woche" | "nächster woche" => delta + 7,
        "letzte woche" | "letzter woche" | "vergangene woche" | "vergangener woche" => delta - 7,
        "übernächste woche" | "übernächster woche" => delta + 14,
        _ => return None,
    };
    Some(today + Duration::days(offset))
}

pub(super) fn ground(
    action: &mut Value,
    transcript: &str,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) {
    if !matches!(
        action["name"].as_str(),
        Some("read_calendar_day" | "create_calendar_event")
    ) {
        return;
    }
    let args = &mut action["args"];
    let Some(reference) = args.as_object_mut().and_then(|o| o.remove("dateReference")) else {
        return;
    };
    let Some(reference) = reference.as_str() else {
        return;
    };
    let spoken = words(transcript);
    let fragment = words(reference);
    if fragment.is_empty() || !spoken.windows(fragment.len()).any(|w| w == fragment) {
        return;
    }
    if let Some(day) = resolve(reference, today, selected) {
        args["date"] = json!(day.to_string());
    }
}

// Only unqualified requests start at the actual current time, independent of the selected date.
pub(super) fn next_event(transcript: &str) -> Option<Value> {
    let tokens = words(transcript);
    let phrase = tokens
        .iter()
        .map(String::as_str)
        .filter(|s| !matches!(*s, "bitte" | "mal" | "denn" | "eigentlich"))
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        phrase.as_str(),
        "was ist mein nächster termin"
            | "was ist unser nächster termin"
            | "wann ist mein nächster termin"
            | "wann ist der nächste termin"
            | "wann habe ich meinen nächsten termin"
            | "was ist der nächste termin"
            | "welcher termin steht als nächstes an"
            | "welcher termin kommt als nächstes"
            | "was steht als nächstes in meinem kalender"
            | "wann ist unser nächster termin"
            | "zeig mir meinen nächsten termin"
            | "nenne mir meinen nächsten termin"
    )
    .then(|| json!({"name":"next_calendar_event","args":{}}))
}

pub(super) fn day_overview(
    transcript: &str,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> Option<Value> {
    let tokens = words(transcript);
    let mut remaining = Vec::new();
    let mut date = None;
    let mut pos = 0;
    while pos < tokens.len() {
        let found = (1..=5.min(tokens.len() - pos)).rev().find_map(|n| {
            let phrase = tokens[pos..pos + n].join(" ");
            resolve(&phrase, today, selected).map(|d| (d, n))
        });
        if let Some((day, consumed)) = found {
            if date.is_some_and(|earlier| earlier != day) {
                return None;
            }
            date = Some(day);
            pos += consumed;
        } else {
            remaining.push(tokens[pos].as_str());
            pos += 1;
        }
    }
    let date = date?;
    const REQUEST: &str = "habe hab haben gibt steht stehen liegt liegen ist sind zeig zeige sag nenne welche welchen welcher welches kannst könntest was";
    const AGENDA: &str = "termin termine termineinträge terminen kalender tagesplan agenda";
    const OTHER: &str = "hallo hey also bitte mal denn eigentlich irgendwelche alles etwas irgendwas du mir sagen zeigen nennen vorlesen auflisten nachschauen schauen ob ich wir für am an im in auf dem der die den das einen ein es zu meinen meine mein meinem unseren unsere unserem unser mich uns vor";
    let contains =
        |dictionary: &str, word: &str| dictionary.split_whitespace().any(|entry| entry == word);
    let is_request = remaining.iter().any(|w| contains(REQUEST, w));
    let is_agenda = remaining.iter().any(|w| contains(AGENDA, w))
        || (remaining.contains(&"an")
            && remaining
                .iter()
                .any(|w| matches!(*w, "steht" | "stehen" | "liegt")))
        || (remaining.contains(&"vor")
            && remaining
                .iter()
                .any(|w| matches!(*w, "hab" | "habe" | "haben")));
    let allowed = remaining
        .iter()
        .all(|w| contains(REQUEST, w) || contains(AGENDA, w) || contains(OTHER, w));
    if !(is_request && is_agenda && allowed) {
        return None;
    }
    Some(json!({"name":"read_calendar_day","args":{"date":date.to_string()}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }
    #[test]
    fn next_event_has_no_day_argument_and_never_reroutes_edits() {
        assert_eq!(
            next_event("Was ist denn mein nächster Termin?").unwrap(),
            json!({"name":"next_calendar_event","args":{}})
        );
        assert!(next_event("Lösche meinen nächsten Termin").is_none());
        assert!(next_event("Was ist mein nächster Termin am Freitag?").is_none());
    }
    #[test]
    fn weekdays_are_calculated_locally_even_when_the_model_returns_the_wrong_day() {
        let today = d("2026-12-01");
        let selected = Some(d("2027-01-21"));
        for (reference, expect) in [
            ("am Freitag", "2026-12-04"),
            ("letzten Freitag", "2026-11-27"),
            ("Freitag nächste Woche", "2026-12-11"),
            ("morgen", "2026-12-02"),
            ("an diesem Tag", "2027-01-21"),
        ] {
            for name in ["read_calendar_day", "create_calendar_event"] {
                let mut action =
                    json!({"name":name,"args":{"date":"2000-01-01","dateReference":reference}});
                ground(
                    &mut action,
                    &format!("Was steht {reference} im Kalender?"),
                    today,
                    selected,
                );
                assert_eq!(action["args"]["date"], expect);
                assert!(action["args"].get("dateReference").is_none());
            }
        }
        let friday = d("2027-01-01");
        assert_eq!(resolve("Freitag", friday, None), Some(friday));
        assert_eq!(
            resolve("nächsten Freitag", friday, None),
            Some(d("2027-01-08"))
        );
        assert_eq!(
            resolve("letzten Freitag", friday, None),
            Some(d("2026-12-25"))
        );
        assert_eq!(resolve("Freitag in drei Wochen", friday, None), None);
    }

    #[test]
    fn plain_friday_requests_do_not_need_model_clarification() {
        let today = d("2026-12-01");
        let selected = Some(d("2026-12-24"));
        for request in [
            "Habe ich Freitag Termine?",
            "Kannst du mir meinen Termin für Freitag, ob ich für Freitag Termin habe.",
            "Was steht am Freitag an?",
            "Zeig mir bitte meine Termine am kommenden Freitag.",
        ] {
            assert_eq!(
                day_overview(request, today, selected).unwrap()["args"]["date"],
                "2026-12-04"
            );
        }
        assert_eq!(
            day_overview("Welche Termine habe ich an diesem Tag?", today, selected).unwrap()
                ["args"]["date"],
            "2026-12-24"
        );
        for request in [
            "Erstelle Freitag einen Termin.",
            "Welche Termine hat Ulla am Freitag?",
            "Welche Termine habe ich Freitag in Berlin?",
            "Habe ich Freitag oder Samstag Termine?",
            "Habe ich Freitag Termine und spiele Jazz?",
            "Habe ich Freitag um neun einen Termin?",
            "Lösche meinen Termin für Freitag.",
            "Verschiebe meinen Termin auf Freitag.",
        ] {
            assert!(
                day_overview(request, today, selected).is_none(),
                "{request}"
            );
        }
    }
}
