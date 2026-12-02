use serde_json::{json, Value};

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn contains(text: &[String], name: &[String]) -> bool {
    !name.is_empty() && text.windows(name.len()).any(|part| part == name)
}

pub(super) fn list_request(transcript: &str) -> Option<Value> {
    let tokens = words(transcript);
    let phrase = tokens
        .iter()
        .map(String::as_str)
        .filter(|w| !matches!(*w, "bitte" | "denn" | "mal" | "eigentlich"))
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        phrase.as_str(),
        "welche crates habe ich"
            | "welche crates gibt es"
            | "welche crates gibt es in muso"
            | "was für crates habe ich"
            | "nenne mir meine crates"
            | "liste meine crates auf"
            | "wie heißen meine crates"
            | "welche weiteren crates gibt es"
            | "welche crates gibt es noch"
            | "welche crates habe ich noch"
    )
    .then(|| json!({"name":"list_music_crates","args":{}}))
}

pub(super) fn ground(action: &mut Value, transcript: &str, context: &Value) {
    if action["name"] != "play_music" {
        return;
    }
    let spoken = words(transcript);
    let phrase = format!(" {} ", spoken.join(" "));
    let args = &mut action["args"];
    let ask = || json!({"name":"clarify","args":{"question":"Welche Crate meinst du?"}});
    let category = args["category"].as_str().unwrap_or_default();
    if !args["category"].is_null() && !matches!(category, "new" | "crates") {
        *action = ask();
        return;
    }
    let name = args["crateName"]
        .as_str()
        .map(str::trim)
        .unwrap_or_default();
    let crate_token = spoken.iter().position(|w| w == "crate" || w == "crates");
    // Artist or album names can contain "Crate(s)" too. An explicit source reference
    // such as "aus meiner Crate" still binds the requested source.
    let named_record = ["artist", "album"]
        .iter()
        .filter_map(|k| args[*k].as_str())
        .any(|s| {
            let tokens = words(s);
            tokens.iter().any(|w| w == "crate" || w == "crates") && contains(&spoken, &tokens)
        });
    let explicit_source = [
        " meiner crate",
        " meinen crates ",
        " der crate",
        " den crates ",
        " aus crates ",
    ]
    .iter()
    .any(|cue| phrase.contains(cue));
    let crate_token = crate_token.filter(|_| !named_record || explicit_source);
    let specific = crate_token.is_some_and(|i| {
        spoken[i] == "crate"
            && (i.checked_sub(1).is_some_and(|before| {
                matches!(spoken[before].as_str(), "meiner" | "meine" | "der" | "die")
            }) || spoken.get(i + 1).is_some_and(|w| {
                !matches!(
                    w.as_str(),
                    "an" | "ab"
                        | "auf"
                        | "vor"
                        | "vorschlagen"
                        | "abspielen"
                        | "spielen"
                        | "hören"
                        | "im"
                        | "in"
                        | "mit"
                        | "für"
                        | "von"
                        | "bitte"
                )
            }))
    });
    if !args["crateName"].is_null() {
        let prior = context
            .as_array()
            .into_iter()
            .flatten()
            .filter(|turn| turn["role"] == "user")
            .filter_map(|turn| turn["content"].as_str())
            .any(|text| contains(&words(text), &words(name)));
        if name.is_empty()
            || category != "crates"
            || !(contains(&spoken, &words(name)) || (prior && crate_token.is_none()))
        {
            *action = ask();
            return;
        }
    } else if specific {
        *action = ask();
        return;
    }
    if crate_token.is_some() {
        args["category"] = json!("crates");
    } else if [
        " aus neu ",
        " unter neu ",
        " kategorie neu ",
        " rubrik neu ",
        " neu hinzugefügt",
        " neu hinzugekommen",
        " neuzugänge ",
    ]
    .iter()
    .any(|needle| phrase.contains(needle))
        && args["crateName"].is_null()
    {
        args["category"] = json!("new");
    }
    if let Some(genre) = args["genre"].as_str() {
        if (args["category"] == "new" && genre.eq_ignore_ascii_case("neu"))
            || (args["category"] == "crates" && genre.eq_ignore_ascii_case("crates"))
        {
            args["genre"] = Value::Null;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn query(category: Value, name: Value) -> Value {
        json!({"name":"play_music","args":{"mode":"suggest","category":category,"crateName":name,"genre":null,"year":null}})
    }
    #[test]
    fn list_is_a_read_only_action_and_collection_filters_cannot_silently_disappear() {
        assert_eq!(
            list_request("Welche Crates habe ich denn?").unwrap()["name"],
            "list_music_crates"
        );
        assert!(list_request("Welche Alben habe ich in meinen Crates?").is_none());
        let mut no_filter = query(Value::Null, Value::Null);
        ground(
            &mut no_filter,
            "Empfiehl mir etwas aus meinen Crates",
            &Value::Null,
        );
        assert_eq!(no_filter["args"]["category"], "crates");
        let mut recent = query(Value::Null, Value::Null);
        ground(&mut recent, "Was gibt es unter NEU?", &Value::Null);
        assert_eq!(recent["args"]["category"], "new");
        assert!(recent["args"]["year"].is_null());
        let mut ordinary = query(Value::Null, Value::Null);
        ground(&mut ordinary, "Spiele Ambient", &Value::Null);
        assert!(ordinary["args"]["category"].is_null());
    }
    #[test]
    fn named_crates_must_be_grounded_and_only_apply_to_crates() {
        let transcript = "Spiele etwas aus der Crate Nachtfahrt";
        for (category, name) in [
            (json!("crates"), Value::Null),
            (json!("crates"), json!("Erfunden")),
            (json!("new"), json!("Nachtfahrt")),
        ] {
            let mut action = query(category, name);
            ground(
                &mut action,
                transcript,
                &json!([{"role":"user","content":"Crate Erfunden"}]),
            );
            assert_eq!(action["name"], "clarify");
        }
        let mut action = query(json!("crates"), json!("Nachtfahrt"));
        ground(&mut action, transcript, &Value::Null);
        assert_eq!(action["args"]["crateName"], "Nachtfahrt");
    }
}
