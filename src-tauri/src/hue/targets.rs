use super::{xy, Result};
use serde_json::{json, Value};

fn name(value: &Value) -> Option<&str> {
    value
        .pointer("/metadata/name")?
        .as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
}

fn contains(group: &Value, lamp: &Value) -> bool {
    group["type"] == "bridge_home"
        || group["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|child| {
                (child["rtype"] == "device" && child["rid"] == lamp["owner"]["rid"])
                    || (child["rtype"] == "light" && child["rid"] == lamp["id"])
            })
}

fn target(id: &str, kind: &str, title: &str, room: Option<&str>, lamps: &[&Value]) -> Value {
    let bounds = lamps
        .iter()
        .filter_map(|lamp| {
            let ct = lamp.get("color_temperature")?.as_object()?;
            let schema = ct.get("mirek_schema");
            Some((
                schema
                    .and_then(|s| s["mirek_minimum"].as_u64())
                    .unwrap_or(153),
                schema
                    .and_then(|s| s["mirek_maximum"].as_u64())
                    .unwrap_or(500),
            ))
        })
        .reduce(|(a, b), (c, d)| (a.max(c), b.min(d)));
    let bounds = bounds.filter(|(lo, hi)| *lo > 0 && lo <= hi);
    json!({"id":id,"kind":kind,"name":title,"room":room,
        "dimming":lamps.iter().any(|l| l["dimming"].is_object()),
        "color":lamps.iter().any(|l| l["color"].is_object()),
        "mirekMin":bounds.map(|b|b.0),"mirekMax":bounds.map(|b|b.1)})
}

pub(super) fn catalog(resources: &[Value]) -> Vec<Value> {
    let lights: Vec<_> = resources.iter().filter(|v| v["type"] == "light").collect();
    let mut list = Vec::new();
    for light in &lights {
        let device = resources
            .iter()
            .find(|r| r["type"] == "device" && r["id"] == light["owner"]["rid"]);
        let room = resources
            .iter()
            .find(|r| r["type"] == "room" && contains(r, light))
            .and_then(name);
        if let (Some(id), Some(title)) = (
            light["id"].as_str(),
            name(light).or_else(|| device.and_then(name)),
        ) {
            list.push(target(id, "light", title, room, &[light]));
        }
    }
    for group in resources {
        let (kind, title) = match group["type"].as_str() {
            Some("room") => ("room", name(group)),
            Some("zone") => ("zone", name(group)),
            Some("bridge_home") => ("all", Some("Alle Lichter")),
            _ => continue,
        };
        let service = group["services"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| s["rtype"] == "grouped_light");
        let Some(id) = service.and_then(|s| s["rid"].as_str()) else {
            continue;
        };
        let members: Vec<_> = lights
            .iter()
            .copied()
            .filter(|l| contains(group, l))
            .collect();
        if let Some(title) = title.filter(|_| !members.is_empty()) {
            list.push(target(id, kind, title, None, &members));
        }
    }
    list
}

pub(super) fn command(target: &Value, b: &Value) -> Result<Value> {
    let mut data = json!({});
    if let Some(on) = b["on"].as_bool() {
        data["on"] = json!({"on":on});
    }
    if !b["brightness"].is_null() && !b["delta"].is_null()
        || !b["hex"].is_null() && !b["mirek"].is_null()
    {
        return Err("Der Lichtbefehl enthält widersprüchliche Einstellungen.".into());
    }
    for field in ["brightness", "delta"] {
        if b[field].is_null() {
            continue;
        }
        let v = b[field].as_i64().ok_or("Ungültige Helligkeit.")?;
        if target["dimming"] != true {
            return Err("Dieses Hue-Ziel lässt sich nicht dimmen.".into());
        }
        if field == "brightness" && (1..=100).contains(&v) {
            data["dimming"] = json!({"brightness":v});
        } else if field == "delta" && v != 0 && (-100..=100).contains(&v) {
            // A native delta retains the relative brightness of different lamps.
            data["dimming_delta"] =
                json!({"action":if v>0 {"up"} else {"down"},"brightness_delta":v.abs()});
        } else {
            return Err("Die Helligkeit liegt außerhalb des Hue-Bereichs.".into());
        }
    }
    if let Some(hex) = b["hex"].as_str() {
        if target["color"] != true {
            return Err("Dieses Hue-Ziel unterstützt keine Farben.".into());
        }
        data["color"] = json!({"xy":xy(hex)?});
    }
    if !b["mirek"].is_null() {
        let valid = target["mirekMin"]
            .as_u64()
            .zip(target["mirekMax"].as_u64())
            .zip(b["mirek"].as_u64())
            .filter(|((lo, hi), value)| (lo..=hi).contains(&value));
        let Some((_, mirek)) = valid else {
            return Err("Diese Farbtemperatur unterstützt das Hue-Ziel nicht.".into());
        };
        data["color_temperature"] = json!({"mirek":mirek});
    }
    if data == json!({}) {
        return Err("Der Lichtbefehl ist leer.".into());
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_resources_resolve_lamps_rooms_zones_and_home_with_real_capabilities() {
        let rows = json!([
            {"type":"device","id":"d","metadata":{"name":"Sofa"}},
            {"type":"light","id":"l","owner":{"rid":"d"},"color":{},"dimming":{},"color_temperature":{"mirek_schema":{"mirek_minimum":154,"mirek_maximum":454}}},
            {"type":"room","metadata":{"name":"Salon"},"children":[{"rtype":"device","rid":"d"}],"services":[{"rtype":"grouped_light","rid":"r"}]},
            {"type":"zone","metadata":{"name":"Abend"},"children":[{"rtype":"light","rid":"l"}],"services":[{"rtype":"grouped_light","rid":"z"}]},
            {"type":"bridge_home","services":[{"rtype":"grouped_light","rid":"h"}]}
        ]);
        let targets = catalog(rows.as_array().unwrap());
        assert_eq!(targets.len(), 4);
        assert_eq!(targets[0]["room"], "Salon");
        assert_eq!(targets[0]["name"], "Sofa");
        for t in targets {
            assert_eq!(t["mirekMax"], 454);
            assert_eq!(
                command(&t, &json!({"delta":-20})).unwrap(),
                json!({"dimming_delta":{"action":"down","brightness_delta":20}})
            );
            assert!(command(&t, &json!({"mirek":455})).is_err());
            assert!(
                command(&t, &json!({"hex":"#FF0000","brightness":71,"on":true})).unwrap()["color"]
                    ["xy"]["x"]
                    .as_f64()
                    .unwrap()
                    > 0.6
            );
            assert_eq!(
                command(&t, &json!({"mirek":400})).unwrap(),
                json!({"color_temperature":{"mirek":400}})
            );
        }
        let none = json!({});
        for cmd in [
            json!({"delta":10}),
            json!({"hex":"#FF0000"}),
            json!({"mirek":250}),
            json!({}),
        ] {
            assert!(command(&none, &cmd).is_err());
        }
        assert_eq!(
            command(&none, &json!({"on":false})).unwrap(),
            json!({"on":{"on":false}})
        );
    }
}
