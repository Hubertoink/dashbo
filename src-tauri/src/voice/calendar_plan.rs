use chrono::{Datelike, Days, Months, NaiveDate};
use serde_json::{json, Value};

type PlanResult<T> = Result<T, &'static str>;

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | ':' | '-'))
        .map(|w| w.trim_matches(|c| c == '-' || c == ':'))
        .filter(|w| !w.is_empty())
        .map(|w| {
            if w.starts_with(|c: char| c.is_alphabetic()) {
                w.trim_end_matches('.')
            } else {
                w
            }
            .to_owned()
        })
        .collect()
}

fn month(word: &str) -> Option<u32> {
    let names = [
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
    ];
    if word == "maerz" {
        return Some(3);
    }
    names.iter().position(|m| *m == word).map(|i| i as u32 + 1)
}

fn weekday(word: &str) -> Option<u32> {
    let names = [
        "montag",
        "dienstag",
        "mittwoch",
        "donnerstag",
        "freitag",
        "samstag",
        "sonntag",
    ];
    let word = word.trim_end_matches(['s', 'e']);
    if word == "sonnabend" {
        return Some(5);
    }
    names.iter().position(|d| *d == word).map(|i| i as u32)
}

fn number(word: &str) -> Option<u32> {
    let stems = [
        "ein",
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
        "zwanzig",
    ];
    let word = word.trim_end_matches('.');
    word.parse()
        .ok()
        .or_else(|| stems.iter().position(|s| *s == word).map(|i| i as u32 + 1))
        .or_else(|| match word {
            "dreißig" | "dreissig" => Some(30),
            "einunddreißig" | "einunddreissig" => Some(31),
            _ => word
                .strip_suffix("undzwanzig")
                .and_then(|unit| stems[..9].iter().position(|s| *s == unit))
                .map(|i| 21 + i as u32),
        })
}

fn ordinal(word: &str) -> Option<u32> {
    if let Some(number) = word.strip_suffix('.') {
        return number.parse().ok().filter(|n| *n > 0);
    }
    let stem = word.trim_end_matches(['n', 'r', 'm']).trim_end_matches('e');
    match stem {
        "erst" => Some(1),
        "zweit" => Some(2),
        "dritt" => Some(3),
        "viert" => Some(4),
        "fünft" => Some(5),
        "siebt" => Some(7),
        _ => stem
            .strip_suffix("st")
            .or_else(|| stem.strip_suffix('t'))
            .and_then(number),
    }
}

fn question(reason: &str) -> Value {
    let text = super::CLARIFICATIONS
        .iter()
        .find(|(r, _)| *r == reason)
        .unwrap()
        .1;
    json!({"name":"clarify","args":{"question":text}})
}

// A reply such as "im Dezember" supplies the missing part of the same event. Only
// join turns connected by our own calendar questions, never unrelated playback history.
fn request_text(transcript: &str, context: &Value) -> String {
    let mut parts = vec![transcript];
    if let Some(turns) = context.as_array() {
        let mut end = turns.len();
        while end >= 2 {
            let (user, reply) = (&turns[end - 2], &turns[end - 1]);
            let calendar_question = super::CLARIFICATIONS.iter().any(|(reason, text)| {
                matches!(
                    *reason,
                    "month"
                        | "range"
                        | "date"
                        | "time"
                        | "end_time"
                        | "title"
                        | "person"
                        | "category"
                        | "recurrence"
                ) && reply["content"].as_str() == Some(text)
            });
            if !calendar_question || reply["role"] != "assistant" || user["role"] != "user" {
                break;
            }
            if let Some(text) = user["content"].as_str() {
                parts.push(text);
            }
            end -= 2;
        }
    }
    parts.reverse();
    parts.join(" ")
}

#[derive(Clone, Copy)]
struct DayParts {
    day: u32,
    month: Option<u32>,
    year: Option<i32>,
}

impl DayParts {
    fn full(date: NaiveDate) -> Self {
        Self {
            day: date.day(),
            month: Some(date.month()),
            year: Some(date.year()),
        }
    }
    fn resolve(self, month: u32, year: i32) -> PlanResult<NaiveDate> {
        NaiveDate::from_ymd_opt(
            self.year.unwrap_or(year),
            self.month.unwrap_or(month),
            self.day,
        )
        .ok_or("range")
    }
}

fn named_month(
    words: &[String],
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> Option<(u32, i32)> {
    for (i, word) in words.iter().enumerate() {
        if let Some(m) = month(word) {
            let year = words
                .get(i + 1)
                .and_then(|w| w.trim_end_matches('.').parse::<i32>().ok())
                .filter(|n| (1000..=9999).contains(n));
            return Some((
                m,
                year.unwrap_or(today.year() + i32::from(m < today.month())),
            ));
        }
        if word == "monat" && i > 0 {
            let d = match words[i - 1].as_str() {
                "ausgewählten" | "ausgewählter" | "markierten" => selected?,
                "diesen" | "diesem" => today,
                "nächsten" | "nächster" => today.checked_add_months(Months::new(1))?,
                _ => continue,
            };
            return Some((d.month(), d.year()));
        }
    }
    None
}

// Date fragments immediately after a range marker. Clock times are deliberately
// excluded: "Dienstags von 18 bis 20 Uhr" does not impose a series end date.
fn day_parts(words: &[String], today: NaiveDate, selected: Option<NaiveDate>) -> Option<DayParts> {
    let start = words.iter().position(|w| {
        !matches!(
            w.as_str(),
            "zum" | "zumindest" | "einschließlich" | "inklusive" | "am" | "dem" | "den" | "an"
        )
    })?;
    let words = &words[start..];
    let word = words.first()?.trim_end_matches('.');
    if word == "heute" {
        return Some(DayParts::full(today));
    }
    if word == "morgen" {
        return today.succ_opt().map(DayParts::full);
    }
    if let Some(w) = weekday(word) {
        let delta = (7 + w - today.weekday().num_days_from_monday()) % 7;
        return today
            .checked_add_days(Days::new(u64::from(delta)))
            .map(DayParts::full);
    }
    if matches!(word, "diesem" | "ausgewählten" | "markierten")
        && words.get(1).is_some_and(|w| w == "tag")
    {
        return selected.map(DayParts::full);
    }
    if let Ok(date) = NaiveDate::parse_from_str(word, "%Y-%m-%d") {
        return Some(DayParts::full(date));
    }
    if words.get(1).is_some_and(|w| w == "uhr") {
        return None;
    }
    let mut dotted = word.split('.');
    let day = number(dotted.next()?).or_else(|| ordinal(word))?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let numeric_month = dotted.next();
    let m = if let Some(m) = numeric_month {
        Some(m.parse().ok()?)
    } else {
        words.get(1).and_then(|w| month(w))
    };
    let year = dotted.next().and_then(|v| v.parse().ok()).or_else(|| {
        m.and_then(|_| words.get(2)?.trim_end_matches('.').parse().ok())
            .filter(|n: &i32| (1000..=9999).contains(n))
    });
    Some(DayParts {
        day,
        month: m,
        year,
    })
}

fn range_dates(
    first: DayParts,
    last: DayParts,
    hint: Option<(u32, i32)>,
    today: NaiveDate,
) -> PlanResult<(NaiveDate, NaiveDate)> {
    let first_month = first
        .month
        .or(last.month)
        .or(hint.map(|p| p.0))
        .ok_or("month")?;
    let last_month = last.month.unwrap_or(first_month);
    let roll = i32::from(first_month > last_month);
    let bare_year = today.year() + i32::from(first_month < today.month());
    let year = first
        .year
        .or(last.year.map(|y| y - roll))
        .unwrap_or_else(|| {
            hint.filter(|(m, _)| *m == first_month)
                .map_or(bare_year, |(_, y)| y)
        });
    let start = first.resolve(first_month, year)?;
    let end = last.resolve(last_month, year + roll)?;
    if end < start {
        return Err("range");
    }
    Ok((start, end))
}

fn has(words: &[String], values: &[&str]) -> bool {
    words.iter().any(|w| values.contains(&w.as_str()))
}

fn cadence(words: &[String]) -> PlanResult<Option<(&'static str, u32)>> {
    for p in words.windows(3) {
        if matches!(p[0].as_str(), "jeden" | "jede" | "jedem")
            && (weekday(&p[2]).is_some() || matches!(p[2].as_str(), "woche" | "monat"))
            && ordinal(&p[1]).is_none()
        {
            return Err("unsupported_recurrence");
        }
    }
    let repeats = has(
        words,
        &[
            "wöchentlich",
            "monatlich",
            "wiederholen",
            "wiederkehrend",
            "regelmäßig",
            "zweiwöchentlich",
            "vierzehntägig",
        ],
    ) || words.windows(2).any(|p| {
        matches!(p[0].as_str(), "jeden" | "jede" | "jeder" | "jedem" | "alle")
            && (weekday(&p[1]).is_some()
                || number(&p[1]).is_some()
                || ordinal(&p[1]).is_some()
                || matches!(p[1].as_str(), "woche" | "monat" | "letzten" | "letzte"))
    }) || words
        .iter()
        .any(|w| weekday(w).is_some() && w.ends_with('s'))
        || words
            .windows(2)
            .any(|p| p[0] == "immer" && weekday(&p[1]).is_some());
    let phrase = words.join(" ");
    if has(
        words,
        &[
            "täglich",
            "taeglich",
            "werktags",
            "wochentags",
            "jährlich",
            "quartalsweise",
            "arbeitstäglich",
            "stündlich",
            "zweimal",
            "dreimal",
            "viermal",
        ],
    ) || [
        "jeden tag",
        "jeden werktag",
        "jedes jahr",
        "jedes wochenende",
        "mal wiederholen",
        "alle tage",
        "an jedem werktag",
        "jede stunde",
        "jeden morgen",
        "jeden abend",
        "alle paar",
    ]
    .iter()
    .any(|s| phrase.contains(s))
    {
        return Err("unsupported_recurrence");
    }
    if !repeats {
        return Ok(None);
    }
    if has(
        words,
        &[
            "außer",
            "ausser",
            "ausgenommen",
            "ausnahmsweise",
            "feiertags",
            "abwechselnd",
        ],
    ) {
        return Err("unsupported_recurrence");
    }
    let mut weekdays = words.iter().filter_map(|w| weekday(w)).collect::<Vec<_>>();
    weekdays.sort_unstable();
    weekdays.dedup();
    if weekdays.len() > 1 {
        return Err("unsupported_recurrence");
    }
    let monthly = has(words, &["monatlich", "monate", "monaten"])
        || words.windows(3).any(|p| {
            matches!(p[0].as_str(), "jeden" | "jedem")
                && ordinal(&p[1]).is_some()
                && p[2] == "monat"
        })
        || words
            .windows(2)
            .any(|p| matches!(p[0].as_str(), "jeden" | "jedem") && p[1] == "monat");
    if monthly && !weekdays.is_empty() {
        return Err("unsupported_recurrence");
    }
    if !weekdays.is_empty()
        && (phrase.contains("im monat")
            || phrase.contains("des monats")
            || phrase.contains("eines monats"))
    {
        return Err("unsupported_recurrence");
    }
    let weekly = !weekdays.is_empty()
        || has(
            words,
            &[
                "wöchentlich",
                "woche",
                "wochen",
                "zweiwöchentlich",
                "vierzehntägig",
            ],
        );
    if !weekly && !monthly {
        return Err("recurrence");
    }
    let mut interval = if has(words, &["zweiwöchentlich", "vierzehntägig"]) {
        2
    } else {
        1
    };
    for (i, word) in words.iter().enumerate() {
        if word == "alle" {
            if words.get(i + 1).is_some_and(|w| weekday(w).is_some()) {
                continue;
            }
            interval = words
                .get(i + 1)
                .and_then(|n| number(n))
                .filter(|n| *n > 0)
                .ok_or("recurrence")?;
            if !words
                .get(i + 2)
                .is_some_and(|w| matches!(w.as_str(), "wochen" | "monate"))
            {
                return Err("unsupported_recurrence");
            }
        } else if matches!(word.as_str(), "jeden" | "jede" | "jedem") {
            if let Some(n) = words.get(i + 1).and_then(|w| ordinal(w)) {
                interval = n;
            }
        }
    }
    Ok(Some((if monthly { "monthly" } else { "weekly" }, interval)))
}

fn apply(
    action: &mut Value,
    words: &[String],
    today: NaiveDate,
    selected: Option<NaiveDate>,
) -> PlanResult<()> {
    let rule = cadence(words)?;
    let args = &mut action["args"];
    if rule.is_none() && !args["recurrence"].is_null() {
        return Err("recurrence");
    }
    let hint = named_month(words, today, selected);
    let mut date_ends = words
        .iter()
        .enumerate()
        .filter(|(i, w)| {
            w.as_str() == "bis"
                && !words[i + 1..]
                    .iter()
                    .take(2)
                    .any(|w| w == "uhr" || w.contains(':'))
        })
        .map(|(i, _)| i);
    let bis = date_ends.next();
    if date_ends.next().is_some() {
        return Err("range");
    }
    let start_at = words.iter().enumerate().find_map(|(i, w)| {
        if w == "von"
            && words.get(i + 2).is_some_and(|w| w == "bis")
            && words.get(i + 4).is_some_and(|w| w == "uhr")
        {
            return None;
        }
        matches!(w.as_str(), "vom" | "von" | "ab")
            .then(|| day_parts(&words[i + 1..], today, selected))
            .flatten()
    });
    let stop = bis.and_then(|i| {
        let tail = &words[i + 1..];
        // A weekday named as the end of a range follows its start, also across Sunday.
        let relative_to = if tail.iter().take(3).any(|w| weekday(w).is_some()) {
            start_at
                .and_then(|p| resolve_single(p, hint, today).ok())
                .unwrap_or(today)
        } else {
            today
        };
        day_parts(tail, relative_to, selected)
    });
    let common_range = match (start_at, stop) {
        (Some(a), Some(b)) => Some(range_dates(a, b, hint, today)?),
        _ => None,
    };
    if let Some((freq, interval)) = rule {
        if start_at.is_none() && has(words, &["ab", "vom"]) {
            return Err("date");
        }
        if words
            .windows(2)
            .any(|p| p[0] == "und" && month(&p[1]).is_some())
        {
            return Err("range");
        }
        let mut start = today;
        let mut until = None;
        if let Some((a, b)) = common_range {
            start = a;
            until = Some(b);
        } else {
            // "im Dezember" describes a whole calendar month, including its first occurrence.
            if let Some((m, y)) = hint {
                let month_scope = words.windows(2).any(|p| {
                    (p[0] == "im" && month(&p[1]).is_some())
                        || (p[1] == "monat"
                            && matches!(
                                p[0].as_str(),
                                "diesen" | "diesem" | "nächsten" | "ausgewählten" | "markierten"
                            ))
                });
                if month_scope {
                    start = NaiveDate::from_ymd_opt(y, m, 1).ok_or("range")?;
                    until = Some(
                        start
                            .checked_add_months(Months::new(1))
                            .and_then(|d| d.pred_opt())
                            .ok_or("range")?,
                    );
                }
            }
            if let Some(parts) = start_at {
                start = resolve_single(parts, hint, today)?;
            }
            if let Some(end) = stop {
                until = Some(resolve_single(end, hint, start)?);
            } else if bis.is_some() {
                return Err("range");
            }
            if words
                .windows(2)
                .any(|p| matches!(p[0].as_str(), "für" | "noch") && number(&p[1]).is_some())
            {
                return Err("range");
            }
        }
        let first = if freq == "weekly" {
            if let Some(w) = words.iter().find_map(|w| weekday(w)) {
                let delta = (7 + w - start.weekday().num_days_from_monday()) % 7;
                start
                    .checked_add_days(Days::new(u64::from(delta)))
                    .ok_or("range")?
            } else if start_at.is_some() {
                start
            } else {
                return Err("recurrence");
            }
        } else {
            let monthday = words.windows(2).find_map(|p| {
                (p[0] == "am")
                    .then(|| number(&p[1]).or_else(|| ordinal(&p[1])))
                    .flatten()
            });
            if let Some(n) = monthday {
                if !(1..=31).contains(&n) {
                    return Err("range");
                }
                (0..=2)
                    .find_map(|offset| {
                        start
                            .with_day(1)?
                            .checked_add_months(Months::new(offset))?
                            .with_day(n)
                            .filter(|d| *d >= start)
                    })
                    .ok_or("range")?
            } else if start_at.is_some() {
                start
            } else {
                return Err("recurrence");
            }
        };
        if until.is_some_and(|end| end < first) {
            return Err("range");
        }
        args["date"] = json!(first);
        args["endDate"] = Value::Null;
        args["recurrence"] = json!({"freq":freq,"interval":interval,"until":until});
    } else {
        args["recurrence"] = Value::Null;
        if let Some((a, b)) = common_range {
            args["date"] = json!(a);
            args["endDate"] = json!(b);
        } else if bis.is_some()
            && has(words, &["vom", "von", "ab"])
            && !words.iter().any(|w| w == "uhr" || w.contains(':'))
        {
            return Err("range");
        }
    }
    let phrase = words.join(" ");
    let vacation = has(words, &["urlaub", "ferien"])
        && !has(words, &["uhr"])
        && !words.iter().any(|w| w.contains(':'));
    if words
        .iter()
        .any(|w| w.starts_with("ganztägig") || w.starts_with("ganztaegig"))
        || phrase.contains("ganzen tag")
        || vacation
    {
        args["allDay"] = json!(true);
        args["time"] = Value::Null;
        args["endTime"] = Value::Null;
    }
    if args["date"].as_str().is_none() {
        return Err("date");
    }
    if !args["allDay"].as_bool().unwrap_or(false) {
        if args["time"].is_null() {
            return Err("time");
        }
        if args["endDate"]
            .as_str()
            .is_some_and(|d| Some(d) != args["date"].as_str())
            && args["endTime"].is_null()
        {
            return Err("end_time");
        }
    }
    Ok(())
}

fn resolve_single(
    parts: DayParts,
    hint: Option<(u32, i32)>,
    base: NaiveDate,
) -> PlanResult<NaiveDate> {
    let m = parts.month.or(hint.map(|p| p.0)).ok_or("month")?;
    let y = hint
        .filter(|(month, _)| *month == m)
        .map_or(base.year() + i32::from(m < base.month()), |(_, year)| year);
    parts.resolve(m, y)
}

pub(super) fn ground(
    action: &mut Value,
    transcript: &str,
    context: &Value,
    today: NaiveDate,
    selected: Option<NaiveDate>,
) {
    if !matches!(
        action["name"].as_str(),
        Some("create_calendar_event" | "clarify" | "read_calendar_day")
    ) {
        return;
    }
    let text = request_text(transcript, context);
    let words = tokens(&text);
    if action["name"] == "create_calendar_event"
        && (words.starts_with(&["habe".into(), "ich".into()])
            || words.starts_with(&["haben".into(), "wir".into()]))
    {
        *action = question("date");
        return;
    }
    let dictation = plain_dictation(&text, &words);
    if action["name"] != "create_calendar_event" {
        // Only override a generic question when the whole dictation has a known,
        // unambiguous grammar. A person, place or category remains the model's job.
        let Some(fallback) = dictation else {
            return;
        };
        *action = fallback;
    } else if let Some(dictation) = dictation {
        action["args"]["title"] = dictation["args"]["title"].clone();
        action["args"]["time"] = dictation["args"]["time"].clone();
        action["args"]["allDay"] = dictation["args"]["allDay"].clone();
    }
    if let Err(reason) = apply(action, &words, today, selected) {
        *action = question(reason);
    }
}

fn plain_dictation(text: &str, words: &[String]) -> Option<Value> {
    if text.contains('?') {
        return None;
    }
    let (title, time) = if words.first()? == "urlaub"
        && words.get(1)? == "vom"
        && words.iter().any(|w| w == "bis")
        && words[2..].iter().all(|w| {
            matches!(
                w.as_str(),
                "bis" | "zum" | "im" | "einschließlich" | "inklusive"
            ) || month(w).is_some()
                || w.starts_with(|c: char| c.is_ascii_digit())
                || ordinal(w).is_some()
        }) {
        ("Urlaub".to_owned(), None)
    } else {
        // "Ich habe jeden Dienstag im Dezember einen Termin, Tennis, immer Dienstag 18 Uhr."
        let w = words;
        if w.len() < 13
            || w[0] != "ich"
            || w[1] != "habe"
            || w[2] != "jeden"
            || weekday(&w[3]).is_none()
            || w[4] != "im"
            || month(&w[5]).is_none()
        {
            return None;
        }
        let after_month = if w[6].parse::<u16>().is_ok() { 7 } else { 6 };
        if w.get(after_month)? != "einen" || w.get(after_month + 1)? != "termin" {
            return None;
        }
        let title_pos = after_month + 2;
        let repeat = w.iter().position(|v| v == "immer")?;
        if repeat != title_pos + 1
            || w.get(repeat + 1)? != &w[3]
            || w.get(repeat + 3)? != "uhr"
            || w.len() != repeat + 4
        {
            return None;
        }
        let hour = w[repeat + 2].parse::<u8>().ok().filter(|h| *h < 24)?;
        let title = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .nth(title_pos)?;
        (title.to_owned(), Some(format!("{hour:02}:00")))
    };
    Some(
        json!({"name":"create_calendar_event","args":{"title":title,"date":null,"endDate":null,"recurrence":null,"time":time,"endTime":null,"allDay":time.is_none(),"location":null,"personNames":[],"category":null}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }
    fn event() -> Value {
        json!({"name":"create_calendar_event","args":{"date":"2001-01-01","title":"Tennis","allDay":false,"time":"10:00","endTime":null,"personNames":["Lena"],"category":"Sport","location":"Halle"}})
    }
    fn resolve(mut action: Value, text: &str, history: &Value) -> Value {
        ground(
            &mut action,
            text,
            history,
            d("2026-12-02"),
            Some(d("2028-02-13")),
        );
        action
    }
    const TENNIS: &str =
        "Ich habe jeden Dienstag im Dezember einen Termin, Tennis, immer Dienstag 18 Uhr.";
    #[test]
    fn december_tuesdays_repair_single_event_and_preserve_assignments() {
        let out = resolve(event(), TENNIS, &Value::Null);
        assert_eq!(out["name"], "create_calendar_event");
        let args = &out["args"];
        assert_eq!(args["date"], "2026-12-01");
        assert_eq!(
            args["recurrence"],
            json!({"freq":"weekly","interval":1,"until":"2026-12-31"})
        );
        assert_eq!(args["endDate"], Value::Null);
        assert_eq!(args["time"], "18:00");
        assert_eq!(args["personNames"], json!(["Lena"]));
        assert_eq!(args["category"], "Sport");
        assert_eq!(args["location"], "Halle");
        let repaired = resolve(question("time"), TENNIS, &Value::Null);
        assert_eq!(repaired["args"]["title"], "Tennis");
        assert_eq!(repaired["args"]["time"], "18:00");
        // A question or a request with an unresolved person cannot trigger the narrow fallback.
        for text in ["Habe ich jeden Dienstag im Dezember Tennis?", "Ich habe jeden Dienstag im Dezember einen Termin, Tennis für Kim, immer Dienstag 18 Uhr."] {
            assert_eq!(resolve(question("person"),text,&Value::Null),question("person"));
        }
    }

    #[test]
    fn month_reply_completes_the_whole_vacation_even_if_model_calls_it_a_single_day() {
        let text = "Urlaub vom 14. bis 20.";
        for initial in [event(), question("time")] {
            assert_eq!(resolve(initial, text, &Value::Null), question("month"));
        }
        let history = json!([{"role":"user","content":text},{"role":"assistant","content":question("month")["args"]["question"]}]);
        for proposed in [event(), question("date")] {
            let out = resolve(proposed, "Im Dezember.", &history);
            assert_eq!(out["args"]["date"], "2026-12-14");
            assert_eq!(out["args"]["endDate"], "2026-12-20");
            assert_eq!(out["args"]["allDay"], true);
            assert!(out["args"]["recurrence"].is_null() && out["args"]["time"].is_null());
        }
    }

    #[test]
    fn calendar_boundaries_and_relative_anchors() {
        for (text, start, end) in [
            (
                "Urlaub vom 28. Dezember bis zum 3. Januar 2027",
                "2026-12-28",
                "2027-01-03",
            ),
            (
                "Urlaub vom 28.02.2028 bis einschließlich 29.02.2028",
                "2028-02-28",
                "2028-02-29",
            ),
            (
                "Urlaub vom 1. bis 4. im ausgewählten Monat",
                "2028-02-01",
                "2028-02-04",
            ),
            ("Urlaub von Freitag bis Montag", "2026-12-04", "2026-12-07"),
            (
                "Urlaub vom vierzehnten bis zum zwanzigsten Dezember",
                "2026-12-14",
                "2026-12-20",
            ),
        ] {
            let out = resolve(event(), text, &Value::Null);
            assert_eq!(out["args"]["date"], start, "{text}");
            assert_eq!(out["args"]["endDate"], end, "{text}");
        }
        for (text, start, until, interval) in [
            (
                "Tennis jeden Dienstag ab heute im Dezember",
                "2026-12-08",
                json!("2026-12-31"),
                1,
            ),
            (
                "Tennis jeden Dienstag im Januar",
                "2027-01-05",
                json!("2027-01-31"),
                1,
            ),
            (
                "Tennis jeden zweiten Dienstag im Februar 2028",
                "2028-02-01",
                json!("2028-02-29"),
                2,
            ),
            (
                "Tennis alle 3 Wochen dienstags vom 9. Dezember bis 31. Dezember",
                "2026-12-15",
                json!("2026-12-31"),
                3,
            ),
            (
                "Tennis jeden Dienstag ab dem ausgewählten Tag",
                "2028-02-15",
                Value::Null,
                1,
            ),
            (
                "Tennis jeden Dienstag von 18 bis 20 Uhr",
                "2026-12-08",
                Value::Null,
                1,
            ),
        ] {
            let out = resolve(event(), text, &Value::Null);
            assert_eq!(out["args"]["date"], start, "{text}");
            assert_eq!(
                out["args"]["recurrence"],
                json!({"freq":"weekly","interval":interval,"until":until}),
                "{text}"
            );
        }
        let monthly = resolve(
            event(),
            "Training monatlich am 14. bis 14. Januar 2027",
            &Value::Null,
        );
        assert_eq!(monthly["args"]["date"], "2026-12-14");
        assert_eq!(
            monthly["args"]["recurrence"],
            json!({"freq":"monthly","interval":1,"until":"2027-01-14"})
        );
    }

    #[test]
    fn unsupported_or_ambiguous_never_silently_save_a_single_or_open_ended_event() {
        for (text, reason) in [
            ("Training jeden Tag", "unsupported_recurrence"),
            ("Training werktags", "unsupported_recurrence"),
            (
                "Training jeden letzten Dienstag im Dezember",
                "unsupported_recurrence",
            ),
            (
                "Training jeden Dienstag und Donnerstag",
                "unsupported_recurrence",
            ),
            (
                "Training jeden ersten Dienstag im Monat",
                "unsupported_recurrence",
            ),
            (
                "Training dienstags außer an Feiertagen",
                "unsupported_recurrence",
            ),
            ("Training wöchentlich", "recurrence"),
            ("Training jeden Dienstag bis Weihnachten", "range"),
            ("Training jeden Dienstag für vier Wochen", "range"),
            ("Urlaub vom 24. bis 21. Januar", "range"),
            ("Urlaub vom 28. Februar 2027 bis 29. Februar 2027", "range"),
        ] {
            assert_eq!(
                resolve(event(), text, &Value::Null),
                question(reason),
                "{text}"
            );
        }
        let mut timed = event();
        let text = "Seminar vom 14. Dezember um 16 Uhr bis 15. Dezember um 10 Uhr";
        assert_eq!(
            resolve(timed.clone(), text, &Value::Null),
            question("end_time")
        );
        timed["args"]["time"] = json!("16:00");
        timed["args"]["endTime"] = json!("10:00");
        let out = resolve(timed, text, &Value::Null);
        assert_eq!(out["args"]["date"], "2026-12-14");
        assert_eq!(out["args"]["endDate"], "2026-12-15");
        assert_eq!(out["args"]["time"], "16:00");
        assert_eq!(out["args"]["endTime"], "10:00");
    }
}
