use crate::store::{Profile, Result};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{net::Ipv4Addr, time::Duration};
mod targets;
#[cfg(test)]
mod tests;

struct Bridge {
    origin: String,
    key: String,
    client: Client,
}
fn bridge_client() -> Result<Client> {
    // Hue issues bridge certificates to bridge IDs, while discovery returns their LAN IPs.
    let ca = reqwest::Certificate::from_pem(include_bytes!("hue-ca.pem"))?;
    Ok(Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .tls_built_in_root_certs(false)
        .add_root_certificate(ca)
        .danger_accept_invalid_hostnames(true)
        .timeout(Duration::from_secs(5))
        .build()?)
}
impl Bridge {
    fn resource(&self, kind: &str) -> Result<Vec<Value>> {
        let suffix = if kind.is_empty() {
            String::new()
        } else {
            format!("/{kind}")
        };
        let r: Value = self
            .client
            .get(format!("{}/clip/v2/resource{suffix}", self.origin))
            .header("hue-application-key", &self.key)
            .send()?
            .error_for_status()?
            .json()?;
        check(&r)?;
        Ok(r["data"].as_array().ok_or("Hue-Daten fehlen")?.clone())
    }
    fn update(&self, path: &str, data: &Value) -> Result<Value> {
        let r: Value = self
            .client
            .put(format!("{}/clip/v2/resource/{path}", self.origin))
            .header("hue-application-key", &self.key)
            .json(data)
            .send()?
            .error_for_status()?
            .json()?;
        check(&r)?;
        if !r["data"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["rid"]
                    .as_str()
                    .is_some_and(|id| path.rsplit('/').next() == Some(id))
            })
        }) {
            return Err("Die Hue Bridge hat den Schaltbefehl nicht bestätigt.".into());
        }
        Ok(json!({"ok":true}))
    }
}
fn check(r: &Value) -> Result<()> {
    if let Some(e) = r["errors"].get(0) {
        Err(e["description"].as_str().unwrap_or("Hue-Fehler").into())
    } else {
        Ok(())
    }
}
fn xy(hex: &str) -> Result<Value> {
    let s = hex
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Farbe ungültig")?;
    let linear = |i: usize| -> Result<f64> {
        let c = u8::from_str_radix(&s[i..i + 2], 16)? as f64 / 255.;
        Ok(if c > 0.04045 {
            ((c + 0.055) / 1.055).powf(2.4)
        } else {
            c / 12.92
        })
    };
    let (r, g, b) = (linear(0)?, linear(2)?, linear(4)?);
    let x = r * 0.664511 + g * 0.154324 + b * 0.162028;
    let y = r * 0.283881 + g * 0.668433 + b * 0.047685;
    let total = x + y + r * 0.000088 + g * 0.072310 + b * 0.986039;
    Ok(if total > 0. {
        json!({"x":x/total,"y":y/total})
    } else {
        json!({"x":0.3227,"y":0.329})
    })
}
fn color(light: &Value) -> Option<String> {
    let x = light.pointer("/color/xy/x")?.as_f64()?;
    let y = light.pointer("/color/xy/y")?.as_f64()?;
    if y <= 0. {
        return None;
    }
    let xx = x / y;
    let z = (1. - x - y) / y;
    let channel = |v: f64| -> u8 {
        let n = if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (n.clamp(0., 1.) * 255.).round() as u8
    };
    Some(format!(
        "#{:02X}{:02X}{:02X}",
        channel(1.656492 * xx - 0.354851 - 0.255038 * z),
        channel(-0.707196 * xx + 1.655397 + 0.036152 * z),
        channel(0.051713 * xx - 0.121364 + 1.01153 * z)
    ))
}
pub fn handle(
    c: &rusqlite::Connection,
    profile: Profile,
    method: &str,
    parts: &[&str],
    b: &Value,
) -> Result<Value> {
    use rusqlite::OptionalExtension;
    let saved: Option<String> = c
        .query_row(
            "SELECT value FROM calendar_settings WHERE calendar_id=? AND key='hue.credential'",
            [profile.calendar],
            |r| r.get(0),
        )
        .optional()?;
    if saved.is_none() && method == "GET" && parts == ["status"] {
        return Ok(json!({"configured":false,"available":false,"bridgeUrl":null}));
    }
    if saved.is_none() && parts.first() == Some(&"targets") {
        return Err("Verbinde zuerst deine Hue Bridge in den Einstellungen.".into());
    }
    let credential = saved.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let entry = keyring::Entry::new("de.dashbohub.hue", &credential)?;
    if method == "POST" && parts == ["pair"] {
        if !profile.admin {
            return Err("Adminrechte erforderlich".into());
        }
        let address = if let Some(s) = b["bridgeUrl"].as_str() {
            s.trim_start_matches("https://")
                .trim_end_matches('/')
                .to_owned()
        } else {
            let bridges: Value = Client::builder()
                .timeout(Duration::from_secs(5))
                .build()?
                .get("https://discovery.meethue.com/")
                .send()?
                .error_for_status()?
                .json()?;
            bridges[0]["internalipaddress"]
                .as_str()
                .ok_or("hue_bridge_not_found")?
                .to_owned()
        };
        let ip: Ipv4Addr = address.parse()?;
        if !ip.is_private() {
            return Err("Lokale Bridge-Adresse erforderlich".into());
        }
        let reply: Value = bridge_client()?
            .post(format!("https://{ip}/api"))
            .json(&json!({"devicetype":"dashbohub#desktop"}))
            .send()?
            .error_for_status()?
            .json()?;
        let key = reply[0]["success"]["username"]
            .as_str()
            .ok_or("hue_link_button_required")?;
        entry.set_password(&json!({"ip":ip,"key":key}).to_string())?;
        c.execute("INSERT INTO calendar_settings(calendar_id,key,value) VALUES(?,'hue.credential',?) ON CONFLICT(calendar_id,key) DO UPDATE SET value=excluded.value",rusqlite::params![profile.calendar,credential])?;
        return Ok(
            json!({"ok":true,"bridgeUrl":format!("https://{ip}"),"status":handle(c,profile,"GET",&["status"],&Value::Null)?}),
        );
    }
    let raw = match entry.get_password() {
        Ok(v) => v,
        Err(keyring::Error::NoEntry) if parts == ["status"] => {
            return Ok(json!({"configured":false,"available":false,"bridgeUrl":null}))
        }
        Err(keyring::Error::NoEntry) if parts.first() == Some(&"targets") => {
            return Err("Verbinde die Hue Bridge erneut in den Einstellungen.".into())
        }
        Err(e) => return Err(e.into()),
    };
    let cfg: Value = serde_json::from_str(&raw)?;
    let ip: Ipv4Addr = cfg["ip"].as_str().ok_or("Bridge fehlt")?.parse()?;
    let bridge = Bridge {
        origin: format!("https://{ip}"),
        key: cfg["key"].as_str().ok_or("Bridge-Schlüssel fehlt")?.into(),
        client: bridge_client()?,
    };
    route(&bridge, method, parts, b).map_err(|e| {
        if parts.first() == Some(&"targets") && e.downcast_ref::<reqwest::Error>().is_some() {
            "Die Hue Bridge ist nicht erreichbar oder hat den Befehl nicht bestätigt.".into()
        } else {
            e
        }
    })
}
fn route(bridge: &Bridge, method: &str, parts: &[&str], b: &Value) -> Result<Value> {
    match (method, parts) {
        ("GET", ["targets"]) => Ok(json!({"targets":targets::catalog(&bridge.resource("")?)})),
        ("POST", ["targets", id, "state"]) => {
            // Re-read the local bridge before writing: an old spoken choice may have
            // disappeared or changed room, name or capabilities during the follow-up.
            let id = uuid::Uuid::parse_str(id)?.to_string();
            let resources = bridge.resource("")?;
            let target = targets::catalog(&resources)
                .into_iter()
                .find(|t| t["id"] == id)
                .ok_or("Dieses Hue-Ziel ist nicht mehr verfügbar.")?;
            if target["name"] != b["name"]
                || target["kind"] != b["kind"]
                || target["room"] != b["room"]
            {
                return Err("Das Hue-Ziel hat sich geändert. Bitte nenne es erneut.".into());
            }
            let data = targets::command(&target, b)?;
            let kind = if target["kind"] == "light" {
                "light"
            } else {
                "grouped_light"
            };
            bridge.update(&format!("{kind}/{id}"), &data)
        }
        ("GET", ["status"]) => {
            let lights = bridge.resource("light");
            Ok(
                json!({"configured":true,"available":lights.is_ok(),"bridgeUrl":bridge.origin,"lightsCount":lights.as_ref().map(Vec::len).ok(),"error":lights.err().map(|e|e.to_string())}),
            )
        }
        ("GET", ["lights"]) => Ok(
            json!({"lights":bridge.resource("light")?.iter().map(|v|json!({"id":v["id"],"name":v["metadata"]["name"],"on":v["on"]["on"],"brightness":v["dimming"]["brightness"],"colorHex":color(v)})).collect::<Vec<_>>()}),
        ),
        ("GET", ["rooms"]) => {
            let grouped = bridge.resource("grouped_light")?;
            let mut rooms = vec![];
            for room in bridge.resource("room")? {
                let group = room["services"]
                    .as_array()
                    .and_then(|s| s.iter().find(|v| v["rtype"] == "grouped_light"))
                    .and_then(|s| grouped.iter().find(|v| v["id"] == s["rid"]));
                if let Some(g) = group {
                    rooms.push(json!({"id":room["id"],"name":room["metadata"]["name"],"on":g["on"]["on"],"brightness":g["dimming"]["brightness"],"groupedLightId":g["id"],"lightCount":room["children"].as_array().map(Vec::len)}));
                }
            }
            Ok(json!({"rooms":rooms}))
        }
        ("POST", [kind @ ("rooms" | "lights"), id, "state"]) => {
            let id = uuid::Uuid::parse_str(id)?;
            let resource = if *kind == "rooms" {
                "grouped_light"
            } else {
                "light"
            };
            let mut data = json!({});
            if let Some(on) = b["on"].as_bool() {
                data["on"] = json!({"on":on});
            }
            if let Some(v) = b["brightness"].as_f64() {
                data["dimming"] = json!({"brightness":v.clamp(1.,100.)});
            }
            if let Some(s) = b["hexColor"].as_str() {
                data["color"] = json!({"xy":xy(s)?});
            }
            if data == json!({}) {
                return Err("Leerer Schaltbefehl".into());
            }
            bridge.update(&format!("{resource}/{id}"), &data)
        }
        _ => Err("Hue-Aufruf unbekannt".into()),
    }
}
