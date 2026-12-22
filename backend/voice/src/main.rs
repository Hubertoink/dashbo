use dashbo_voice::{client, recognize, synthesize, verify, Result, BASE};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io;

#[derive(Deserialize)]
struct Request {
    action: String,
    key: String,
    body: Value,
}

fn run() -> Result<Value> {
    let request: Request = serde_json::from_reader(io::stdin().lock())?;
    let client = client()?;
    match request.action.as_str() {
        "check" => Ok(serde_json::to_value(verify(&client, BASE, &request.key))?),
        "live" => dashbo_voice::live_session(&client, BASE, &request.key, &request.body),
        "command" => recognize(&client, BASE, &request.key, &request.body),
        "speak" => {
            let text = request.body["text"]
                .as_str()
                .filter(|s| !s.trim().is_empty() && s.len() <= 16000)
                .ok_or("Ungültiger Antworttext.")?;
            synthesize(&client, BASE, &request.key, text)
        }
        _ => Err("Unbekannte Sprachfunktion.".into()),
    }
}

fn main() {
    let result = match run() {
        Ok(value) => json!({"value": value}),
        Err(error) => json!({"error": error.to_string()}),
    };
    println!("{result}");
}
