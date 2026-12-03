use crate::{
    settings,
    store::{now, Profile, Result},
};
use chrono::{DateTime, Datelike, Local};
use reqwest::blocking::Client;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::time::Duration;

fn cached(
    c: &Connection,
    id: i64,
    key: &str,
    ttl: i64,
    fetch: impl FnOnce() -> Result<Value>,
) -> Result<Value> {
    let previous = c
        .query_row(
            "SELECT value,updated FROM cache WHERE user_id=? AND key=?",
            params![id, key],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()?;
    if let Some((raw, at)) = &previous {
        if chrono::Utc::now().timestamp() - at < ttl {
            return Ok(serde_json::from_str(raw)?);
        }
    }
    match fetch() {
        Ok(data) => {
            c.execute("INSERT INTO cache(user_id,key,value,updated) VALUES(?,?,?,unixepoch()) ON CONFLICT(user_id,key) DO UPDATE SET value=excluded.value,updated=excluded.updated",params![id,key,data.to_string()])?;
            Ok(data)
        }
        Err(e) => {
            if let Some((raw, _)) = previous {
                let mut data: Value = serde_json::from_str(&raw)?;
                if data.is_object() {
                    data["stale"] = json!(true);
                }
                Ok(data)
            } else {
                Err(e)
            }
        }
    }
}
fn geo(c: &Connection, p: Profile, client: &Client, city: &str) -> Result<Value> {
    cached(c, p.id, &format!("geo/{city}"), 86400 * 30, || {
        let r: Value = client
            .get("https://geocoding-api.open-meteo.com/v1/search")
            .query(&[("name", city), ("count", "1"), ("language", "de")])
            .send()?
            .error_for_status()?
            .json()?;
        r["results"]
            .get(0)
            .cloned()
            .ok_or("Ort nicht gefunden".into())
    })
}
fn description(code: Option<i64>) -> &'static str {
    match code {
        Some(0) => "Klar",
        Some(1..=2) => "Leicht bewölkt",
        Some(3) => "Bedeckt",
        Some(45 | 48) => "Nebel",
        Some(51..=57) => "Nieselregen",
        Some(61..=67) => "Regen",
        Some(71..=77 | 85 | 86) => "Schnee",
        Some(80..=82) => "Regenschauer",
        Some(95..=99) => "Gewitter",
        _ => "Wetter",
    }
}
fn weather(
    c: &Connection,
    p: Profile,
    client: &Client,
    city: &str,
    forecast: bool,
) -> Result<Value> {
    let key = std::env::var("OWM_API_KEY").ok().filter(|s| !s.is_empty());
    let coords = std::env::var("OWM_LAT")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .zip(
            std::env::var("OWM_LON")
                .ok()
                .and_then(|s| s.parse::<f64>().ok()),
        );
    if city.trim().is_empty() && coords.is_none() {
        return Ok(json!({"ok":false,"error":"weather_not_configured","fetchedAt":now()}));
    }
    cached(
        c,
        p.id,
        &format!("weather/{city}/{forecast}/{coords:?}/{}", key.is_some()),
        600,
        || {
            let g = if let Some((lat, lon)) = coords {
                json!({"latitude":lat,"longitude":lon,"name":city})
            } else {
                geo(c, p, client, city)?
            };
            let lat = g["latitude"]
                .as_f64()
                .ok_or("Breitengrad fehlt")?
                .to_string();
            let lon = g["longitude"]
                .as_f64()
                .ok_or("Längengrad fehlt")?
                .to_string();
            if let Some(key) = key.filter(|_| !forecast) {
                let response = client
                    .get("https://api.openweathermap.org/data/2.5/weather")
                    .query(&[
                        ("lat", lat.as_str()),
                        ("lon", &lon),
                        ("units", "metric"),
                        ("lang", "de"),
                        ("appid", &key),
                    ])
                    .send()
                    .map_err(|e| e.without_url())?
                    .error_for_status()
                    .map_err(|e| e.without_url())?;
                let weather: Value = response.json()?;
                return Ok(
                    json!({"ok":true,"city":weather["name"],"temp":weather["main"]["temp"],"description":weather["weather"][0]["description"],"icon":weather["weather"][0]["icon"],"fetchedAt":now()}),
                );
            }
            let mut req = client
                .get("https://api.open-meteo.com/v1/forecast")
                .query(&[("latitude", lat), ("longitude", lon)])
                .query(&[("timezone", "auto")]);
            req = if forecast {
                req.query(&[
                    (
                        "daily",
                        "temperature_2m_max,temperature_2m_min,weather_code",
                    ),
                    ("forecast_days", "7"),
                ])
            } else {
                req.query(&[("current", "temperature_2m,weather_code")])
            };
            let v: Value = req.send()?.error_for_status()?.json()?;
            if forecast {
                let d = &v["daily"];
                let days=d["time"].as_array().ok_or("Keine Vorhersage")?.iter().enumerate().map(|(i,date)|json!({"date":date,"tempMax":d["temperature_2m_max"][i],"tempMin":d["temperature_2m_min"][i],"code":d["weather_code"][i],"description":description(d["weather_code"][i].as_i64())})).collect::<Vec<_>>();
                Ok(json!({"ok":true,"city":g["name"],"days":days,"fetchedAt":now()}))
            } else {
                let d = &v["current"];
                Ok(
                    json!({"ok":true,"city":g["name"],"temp":d["temperature_2m"],"code":d["weather_code"],"description":description(d["weather_code"].as_i64()),"icon":null,"fetchedAt":now()}),
                )
            }
        },
    )
}
const STATES: [(&str, &str); 16] = [
    ("Baden-Württemberg", "BW"),
    ("Bayern", "BY"),
    ("Berlin", "BE"),
    ("Brandenburg", "BB"),
    ("Bremen", "HB"),
    ("Hamburg", "HH"),
    ("Hessen", "HE"),
    ("Mecklenburg-Vorpommern", "MV"),
    ("Niedersachsen", "NI"),
    ("Nordrhein-Westfalen", "NW"),
    ("Rheinland-Pfalz", "RP"),
    ("Saarland", "SL"),
    ("Sachsen", "SN"),
    ("Sachsen-Anhalt", "ST"),
    ("Schleswig-Holstein", "SH"),
    ("Thüringen", "TH"),
];
fn holidays(c: &Connection, p: Profile, client: &Client, city: &str, path: &str) -> Result<Value> {
    if settings::get(c, p, "holidays.enabled")?.as_deref() != Some("true") {
        return Ok(json!({"ok":true,"enabled":false,"location":city,"holidays":[]}));
    }
    let url = reqwest::Url::parse(&format!("http://localhost{path}"))?;
    let date = |key: &str| -> Result<chrono::NaiveDate> {
        let (_, v) = url
            .query_pairs()
            .find(|(k, _)| k == key)
            .ok_or("Zeitraum fehlt")?;
        Ok(DateTime::parse_from_rfc3339(&v)?
            .with_timezone(&Local)
            .date_naive())
    };
    let (from, to) = (date("from")?, date("to")?);
    if to < from || to.year() - from.year() > 5 {
        return Err("Zeitraum ungültig".into());
    }
    let g = if city.is_empty() {
        Value::Null
    } else {
        geo(c, p, client, city)?
    };
    let state = if g["country_code"] == "DE" {
        g["admin1"].as_str()
    } else {
        None
    };
    let code = state.and_then(|label| {
        STATES.iter().find_map(|&(name, code)| {
            let prefix = label.strip_suffix(name)?;
            (prefix.is_empty() || prefix.ends_with(' ')).then_some(code)
        })
    });
    let county = code.map(|s| format!("DE-{s}"));
    let mut list = vec![];
    for year in from.year()..=to.year() {
        let data = cached(c, p.id, &format!("holidays/{year}"), 86400, || {
            Ok(client
                .get(format!(
                    "https://date.nager.at/api/v3/PublicHolidays/{year}/DE"
                ))
                .send()?
                .error_for_status()?
                .json()?)
        })?;
        for day in data.as_array().ok_or("Feiertage fehlen")? {
            let Some(d) = day["date"]
                .as_str()
                .and_then(|s| s.parse::<chrono::NaiveDate>().ok())
            else {
                continue;
            };
            if d < from || d > to {
                continue;
            }
            if let Some(codes) = day["counties"].as_array() {
                if !codes.is_empty() && !codes.iter().any(|v| v.as_str() == county.as_deref()) {
                    continue;
                }
            }
            list.push(json!({"date":d,"title":day["localName"]}));
        }
    }
    Ok(
        json!({"ok":true,"enabled":true,"location":city,"stateCode":code,"stateName":state,"holidays":list}),
    )
}
const FEEDS: [(&str, &str); 4] = [
    ("zeit", "https://newsfeed.zeit.de/index"),
    ("guardian", "https://www.theguardian.com/international/rss"),
    ("newyorker", "https://www.newyorker.com/feed/rss"),
    ("sz", "https://rss.sueddeutsche.de/rss/Topthemen"),
];
fn parse_feed(xml: &str, source: &str) -> Result<Vec<Value>> {
    let doc = roxmltree::Document::parse(xml)?;
    let mut items = vec![];
    for item in doc
        .descendants()
        .filter(|n| n.has_tag_name("item"))
        .take(25)
    {
        let field = |tag: &str| {
            item.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .map(str::trim)
        };
        let (Some(link), Some(title)) = (field("link"), field("title")) else {
            continue;
        };
        if !reqwest::Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
            continue;
        }
        let date = field("pubDate")
            .and_then(|s| DateTime::parse_from_rfc2822(s).ok())
            .map(|d| d.to_utc().to_rfc3339());
        let img = item
            .descendants()
            .filter(|n| ["thumbnail", "enclosure", "content"].contains(&n.tag_name().name()))
            .find_map(|n| n.attribute("url"))
            .filter(|s| s.starts_with("https://"));
        items.push(json!({"source":source,"title":title,"url":link,"publishedAt":date,"teaser":field("description"),"imageUrl":img}));
    }
    Ok(items)
}
fn news(c: &Connection, p: Profile, client: &Client) -> Result<Value> {
    if settings::get(c, p, "news.enabled")?.as_deref() != Some("true") {
        return Ok(json!({"enabled":false,"source":"zeit","items":[]}));
    }
    let names: Vec<String> = serde_json::from_str(
        &settings::get(c, p, "news.feeds")?.unwrap_or_else(|| r#"["zeit"]"#.into()),
    )?;
    let mut items = vec![];
    let mut stamp = None;
    let mut stale = false;
    for (name, url) in FEEDS.iter().filter(|(n, _)| names.iter().any(|s| s == n)) {
        let response = cached(c, p.id, &format!("news/{name}"), 300, || {
            let xml = client.get(*url).send()?.error_for_status()?.text()?;
            Ok(json!({"items":parse_feed(&xml,name)?,"fetchedAt":now()}))
        });
        if let Ok(v) = response {
            if let Some(rows) = v["items"].as_array() {
                items.extend(rows.iter().cloned());
            }
            stale |= v["stale"] == true;
            stamp = v["fetchedAt"].as_str().map(str::to_owned);
        }
    }
    items.sort_by(|a, b| b["publishedAt"].as_str().cmp(&a["publishedAt"].as_str()));
    let mut seen = std::collections::HashSet::new();
    items.retain(|v| seen.insert(v["url"].to_string()));
    items.truncate(12);
    Ok(
        json!({"enabled":true,"source":if names.len()==1{names[0].as_str()}else{"mixed"},"items":items,"fetchedAt":stamp,"stale":stale}),
    )
}
pub fn handle(c: &Connection, p: Profile, path: &str) -> Result<Value> {
    let client = Client::builder()
        .user_agent("Dashbohub Desktop/0.1")
        .timeout(Duration::from_secs(6))
        .build()?;
    let city = settings::get(c, p, "weather.location")?.unwrap_or_default();
    match path.split('?').next().unwrap_or(path) {
        "/holidays" => holidays(c, p, &client, &city, path),
        "/news" => news(c, p, &client),
        "/weather" | "/weather/forecast" => {
            Ok(weather(c, p, &client, &city, path == "/weather/forecast")
                .unwrap_or_else(|e| json!({"ok":false,"fetchedAt":now(),"error":e.to_string()})))
        }
        _ => Err("Widget unbekannt".into()),
    }
}
