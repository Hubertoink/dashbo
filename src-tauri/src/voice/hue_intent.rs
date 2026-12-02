use serde_json::{json, Value};

/// An explicit local back-reference with a single dimming direction needs no model
/// selection. More complicated commands go through the normal structured tool.
pub(super) fn relative_followup(text: &str) -> Option<Value> {
    let words = text.to_lowercase();
    let mut direction = None;
    let mut amount = None;
    let mut reference = false;
    for word in words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        match word {
            "dort" | "da" => reference = true,
            "heller" | "dunkler" if direction.is_none() => {
                direction = Some(if word == "heller" { 1 } else { -1 })
            }
            "mach" | "mache" | "stelle" | "stell" | "es" | "das" | "licht" | "bitte" | "doch"
            | "mal" | "etwas" | "ein" | "bisschen" | "und" | "jetzt" | "noch" | "um"
            | "prozent" | "prozentpunkte" => (),
            _ if amount.is_none() => amount = Some(word.parse::<u32>().ok()?.min(100) as i32),
            _ => return None,
        }
    }
    if !reference {
        return None;
    }
    let delta = direction? * amount.unwrap_or(10);
    Some(
        json!({"name":"control_hue","args":{"targetKind":null,"targetName":null,"roomName":null,"on":null,"brightness":null,"delta":delta,"hex":null,"colorName":null,"kelvin":null}}),
    )
}

#[test]
fn narrow_follow_up_preserves_the_spoken_direction_and_does_not_assume_here() {
    assert_eq!(
        relative_followup("Mach es dort dunkler.").unwrap()["args"]["delta"],
        -10
    );
    assert_eq!(
        relative_followup("Und da bitte 25 Prozent heller!").unwrap()["args"]["delta"],
        25
    );
    for text in [
        "Mach es hier dunkler.",
        "Nicht dort heller.",
        "Dort heller und in der Küche dunkler.",
        "Dort auf 30 Prozent dimmen.",
    ] {
        assert!(relative_followup(text).is_none());
    }
}
