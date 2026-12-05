use serde_json::{json, Value};

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn requests_other(tokens: &[String]) -> bool {
    tokens.windows(2).any(|p| {
        matches!(
            p[0].as_str(),
            "ein" | "eine" | "einen" | "etwas" | "was" | "das" | "die" | "den" | "mal"
        ) && matches!(p[1].as_str(), "andere" | "anderes" | "anderen")
    }) || tokens
        .windows(2)
        .any(|p| p[0] == "noch" && matches!(p[1].as_str(), "eins" | "eines"))
}

// These short replies need only the local conversation state. No library IDs or album
// names go to the model to resolve an ordinal or choose another matching record.
pub(super) fn followup(text: &str, state: &Value) -> Option<Value> {
    let tokens = words(text);
    // Only the unqualified, familiar genre construction bypasses tool selection.
    // Names, years, rooms, collection labels and artist-like modifiers stay with the regular tool schema.
    let command = tokens
        .iter()
        .map(String::as_str)
        .filter(|w| !matches!(*w, "mir" | "bitte" | "doch" | "mal"))
        .collect::<Vec<_>>();
    let command = command.strip_suffix(&["ab"]).unwrap_or(&command);
    if let ["spiel" | "spiele", "ein", description @ ..] = command {
        let other = description.first() == Some(&"anderes");
        let album = description
            .strip_prefix(&["anderes"])
            .unwrap_or(description);
        let modifier = match album {
            [genre, "album"] => Some(*genre),
            [compound] => compound.strip_suffix("album"),
            _ => None,
        };
        let known_genres = [
            "Ambient", "Jazz", "Rock", "Pop", "Techno", "Metal", "Klassik", "Soul", "Funk",
            "Reggae", "House", "Blues", "Punk", "Rap",
        ];
        if let Some(genre) = modifier.and_then(|name| {
            known_genres
                .into_iter()
                .find(|genre| genre.eq_ignore_ascii_case(name))
        }) {
            return Some(
                json!({"name":"play_music","args":{"mode":"play","other":other,"genre":genre,"artist":null,"album":null,
                "year":null,"room":null,"category":null,"crateName":null}}),
            );
        }
    }
    if state["offers"] != true && state["played"] != true {
        return None;
    }
    let phrase = tokens
        .iter()
        .map(String::as_str)
        .filter(|w| {
            !matches!(
                *w,
                "bitte" | "doch" | "mal" | "spiel" | "spiele" | "nimm" | "ab"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let ordinal = matches!(
        phrase.as_str(),
        "das erste"
            | "das zweite"
            | "den ersten"
            | "den zweiten"
            | "die erste"
            | "die zweite"
            | "das erste album"
            | "das zweite album"
            | "den ersten vorschlag"
            | "den zweiten vorschlag"
    );
    if state["offerCount"].as_u64().unwrap_or_default() > 0
        && matches!(phrase.as_str(), "nein" | "lieber nicht" | "nein danke")
    {
        return Some(json!({"name":"dismiss_music_offer","args":{}}));
    }
    let accepts_single = state["offerCount"] == 1
        && matches!(
            phrase.as_str(),
            "ja" | "ja gerne" | "gerne" | "ja gern" | "gern"
        );
    if state["offers"] == true
        && matches!(
            phrase.as_str(),
            "keins davon"
                | "keines davon"
                | "weitere vorschläge"
                | "noch andere vorschläge"
                | "andere vorschläge"
        )
    {
        return Some(
            json!({"name":"play_music","args":{"mode":"suggest","other":true,"genre":null,"artist":null,"album":null,
            "year":null,"room":null,"category":null,"crateName":null}}),
        );
    }
    let other = matches!(
        phrase.as_str(),
        "ein anderes"
            | "ein anderes album"
            | "eine andere platte"
            | "etwas anderes"
            | "das andere"
            | "das andere album"
            | "den anderen"
            | "die andere"
            | "noch eins"
    );
    if !(other || accepts_single || (ordinal && state["offers"] == true)) {
        return None;
    }
    Some(
        json!({"name":"play_music","args":{"mode":"play","other":other,"genre":null,"artist":null,"album":null,
        "year":null,"room":null,"category":null,"crateName":null}}),
    )
}

pub(super) fn ground(action: &mut Value, text: &str) {
    if action["name"] != "play_music" {
        return;
    }
    let tokens = words(text);
    let has = |needle: &str| tokens.iter().any(|w| w == needle);
    let negated = ["nicht", "nichts", "keinesfalls"].iter().any(|w| has(w));
    let command = tokens.iter().find(|w| {
        !matches!(
            w.as_str(),
            "bitte" | "hey" | "dashbo" | "muso" | "jetzt" | "dann"
        )
    });
    let imperative = command.is_some_and(|w| {
        matches!(
            w.as_str(),
            "spiel" | "spiele" | "starte" | "nimm" | "lege" | "leg"
        )
    });
    let suggestion = tokens.iter().any(|w| {
        matches!(
            w.as_str(),
            "empfiehl" | "empfehle" | "empfehlen" | "vorschlagen"
        )
    }) || ((has("schlag") || has("schlage")) && has("vor"))
        || (!imperative
            && tokens.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "vorschlag" | "vorschläge" | "empfehlung" | "empfehlungen"
                )
            }));
    let args = &mut action["args"];
    if suggestion {
        args["mode"] = json!("suggest");
    } else if !negated && (imperative || has("abspielen") || has("auflegen")) {
        args["mode"] = json!("play");
    } else if negated && args["mode"] == "play" {
        *action =
            json!({"name":"clarify","args":{"question":"Möchtest du einen Musikvorschlag hören?"}});
        return;
    }
    let named_title = ["artist", "album"]
        .iter()
        .filter_map(|k| args[*k].as_str())
        .any(|name| {
            let name = words(name);
            name.len() >= 2
                && requests_other(&name)
                && tokens.windows(name.len()).any(|p| p == name)
                && !name
                    .iter()
                    .any(|w| matches!(w.as_str(), "album" | "platte" | "musik"))
        });
    args["other"] = json!(!named_title && (requests_other(&tokens) || args["other"] == true));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_independent_genre_command_always_starts_a_fresh_broad_search() {
        let after_selection = json!({"offers":true,"played":true,"offerCount":2});
        let expected = json!({"name":"play_music","args":{"mode":"play","other":false,"genre":"Ambient",
            "artist":null,"album":null,"year":null,"room":null,"category":null,"crateName":null}});
        for wording in [
            "Spiele ein Ambient-Album ab!",
            "Spiel bitte ein Ambientalbum.",
            "Spiele mir ein Ambient Album",
            "Bitte spiel ein Ambient‑Album ab.",
        ] {
            assert_eq!(followup(wording, &after_selection), Some(expected.clone()));
            assert_eq!(followup(wording, &Value::Null), Some(expected.clone()));
        }
        for qualified in [
            "Spiele ein Ambient-Album von Brian Eno ab",
            "Spiel ein Ambientalbum aus 1994",
            "Spiel ein Ambient-Album in der Küche",
            "Spiel ein Ambient-Album aus der Crate Nacht",
        ] {
            assert!(followup(qualified, &after_selection).is_none());
        }
    }
    #[test]
    fn corrects_the_wrong_provider_mode_without_trading_recommendations_for_playback() {
        let mut action =
            json!({"name":"play_music","args":{"mode":"suggest","genre":"Ambient","other":false}});
        ground(&mut action, "Spiele ein anderes Ambient-Album.");
        assert_eq!(action["args"]["mode"], "play");
        assert_eq!(action["args"]["other"], true);
        assert_eq!(action["args"]["genre"], "Ambient");
        ground(&mut action, "Empfiehl mir ein anderes Ambient-Album.");
        assert_eq!(action["args"]["mode"], "suggest");
        ground(&mut action, "Bitte nicht abspielen.");
        assert_ne!(action["args"]["mode"], "play");
    }
    #[test]
    fn ordinals_require_a_real_offer_and_other_uses_local_playback_context() {
        let direct = followup(
            "Spiel mir bitte ein anderes Ambient-Album ab!",
            &Value::Null,
        )
        .unwrap();
        assert_eq!(direct["args"]["mode"], "play");
        assert_eq!(direct["args"]["other"], true);
        assert_eq!(direct["args"]["genre"], "Ambient");
        assert_eq!(
            followup("Spiele ein anderes Ambientalbum", &Value::Null).unwrap()["args"]["genre"],
            "Ambient"
        );
        assert!(direct["args"]["artist"].is_null());
        assert!(followup("Spiele ein anderes Bowie-Album", &Value::Null).is_none());
        assert!(followup("Spiele ein anderes Ambient-Album im Bad", &Value::Null).is_none());
        assert!(followup("Empfiehl mir ein anderes Ambient-Album", &Value::Null).is_none());
        assert_eq!(
            followup("Ja bitte", &json!({"offers":true,"offerCount":1})).unwrap()["args"]["mode"],
            "play"
        );
        assert!(followup("Ja bitte", &json!({"offers":true,"offerCount":2})).is_none());
        let played = json!({"played":true});
        assert!(followup("das zweite", &played).is_none());
        assert!(followup("ein anderes Album", &Value::Null).is_none());
        assert_eq!(
            followup("ein anderes Album", &played).unwrap()["args"]["other"],
            true
        );
        assert_eq!(
            followup("Das zweite, bitte!", &json!({"offers":true})).unwrap()["args"]["mode"],
            "play"
        );
        assert!(followup("Lege einen zweiten Termin an.", &json!({"offers":true})).is_none());
    }
}
