use super::*;
use std::fs;

#[test]
fn desktop_notes_keep_drawings_and_dictated_text_in_the_same_collection() {
    let dir = std::env::temp_dir().join(format!("dashbo-notes-{}", uuid::Uuid::new_v4()));
    store::initialize(&dir).unwrap();
    let profile = dispatch(
        &dir,
        "POST",
        "/auth/register",
        "",
        &json!({
            "name":"Test","email":"note@example.invalid","password":"fixture-password"
        }),
    )
    .unwrap();
    let token = profile["token"].as_str().unwrap();
    let notes = |method, body| dispatch(&dir, method, "/scribbles", token, &body);
    let drawing = "data:image/png;base64,iVBORw0KGgo=";
    notes("POST", json!({"imageData":drawing})).unwrap();
    // Simulate the schema of a previously installed desktop version with its drawing.
    store::connect(&dir)
        .unwrap()
        .execute_batch("ALTER TABLE scribbles DROP COLUMN note_text")
        .unwrap();
    store::initialize(&dir).unwrap();
    let text = "Müll rausbringen & danach\nPapier wegbringen.";
    let saved = notes("POST", json!({"text":text})).unwrap()["scribble"].clone();
    assert_eq!(saved["text"], text);
    assert!(notes("POST", json!({"text":" "})).is_err());
    assert!(notes("POST", json!({"text":text,"imageData":drawing})).is_err());
    let stored = notes("GET", Value::Null).unwrap();
    let all = stored["scribbles"].as_array().unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.contains(&saved));
    assert!(all
        .iter()
        .any(|note| note["imageData"] == drawing && note["text"].is_null()));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn desktop_sessions_media_and_settings_stay_with_their_profiles() {
    let dir = std::env::temp_dir().join(format!("dashbo-test-{}", uuid::Uuid::new_v4()));
    store::initialize(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
    }
    let call = |method: &str, path: &str, token: &str, body: Value| {
        dispatch(&dir, method, path, token, &body)
    };
    let account = |name: &str| json!({"email":format!("{name}@example.invalid"),"password":"sample-pass","name":name});
    let admin = call("POST", "/auth/register", "", account("first")).unwrap();
    let t = admin["token"].as_str().unwrap();
    assert!(call("POST", "/auth/register", "", account("third")).is_err());
    let mut second = account("second");
    second["isAdmin"] = json!(true);
    call("POST", "/users", t, second.clone()).unwrap();
    let login = call("POST", "/auth/login", "", second).unwrap();
    let other = login["token"].as_str().unwrap();
    let motif_route = "/settings/background/animation-motif";
    for motif in ["alpenwolken", "morgennebel", "bahnuebergang", "waldnebel", "wasserfall"] {
        call("POST", motif_route, t, json!({"motif":motif})).unwrap();
        assert_eq!(
            call("GET", "/settings", t, Value::Null).unwrap()["backgroundAnimationMotif"],
            motif
        );
    }
    assert!(call("POST", motif_route, t, json!({"motif":"unbekannt"})).is_err());
    assert_eq!(
        call("GET", "/settings", t, Value::Null).unwrap()["backgroundAnimationMotif"],
        "wasserfall"
    );
    assert_eq!(
        call("GET", "/settings", other, Value::Null).unwrap()["backgroundAnimationMotif"],
        "alpenwolken"
    );
    for enabled in [true, false] {
        call(
            "POST",
            "/settings/background/alpine-clouds",
            t,
            json!({"enabled":enabled}),
        )
        .unwrap();
        assert_eq!(
            call("GET", "/settings", t, Value::Null).unwrap()["backgroundAlpineCloudsEnabled"],
            enabled
        );
        assert_eq!(
            call("GET", "/settings", other, Value::Null).unwrap()["backgroundAlpineCloudsEnabled"],
            false
        );
    }
    call("POST", "/settings/weather", t, json!({"location":"Bremen"})).unwrap();
    assert_eq!(
        call("GET", "/settings", other, Value::Null).unwrap()["weatherLocation"],
        Value::Null
    );
    let tag = call("POST", "/tags", t, json!({"name":"Familie","color":"sky"})).unwrap();
    assert!(call(
        "PUT",
        &format!("/tags/{}", tag["id"]),
        other,
        json!({"name":"X"})
    )
    .is_err());
    let image = call(
        "POST",
        "/settings/background/upload",
        t,
        json!({"filename":"bild.png","data":"iVBORw0KGgo="}),
    )
    .unwrap();
    let name = image["filename"].as_str().unwrap();
    call(
        "POST",
        "/settings/background/rotate",
        t,
        json!({"enabled":true}),
    )
    .unwrap();
    call(
        "POST",
        "/settings/background/rotate-images",
        t,
        json!({"images":[name]}),
    )
    .unwrap();
    let mut appearance = json!({"overlay":true,"opacity":42,"base":"#FFFFFF",
        "colors":["#101010","#2593F8","#9D09D3","#900E0E","#292C34","#B7BDC6"]});
    let route = "/settings/background/living-field/appearance";
    call("POST", route, t, json!({"appearance":appearance})).unwrap();
    appearance["speed"] = json!(2.5);
    call("POST", route, t, json!({"appearance":appearance})).unwrap();
    for (field, invalid) in [
        ("opacity", json!(101)),
        ("speed", json!(0)),
        ("speed", json!(4.25)),
        ("colors", json!(["#FFFFFF"])),
        ("base", json!("invalid")),
        ("overlay", json!("yes")),
    ] {
        let mut bad = appearance.clone();
        bad[field] = invalid;
        assert!(call("POST", route, t, json!({"appearance":bad})).is_err());
    }
    assert!(call("GET", "/settings", other, Value::Null).unwrap()
        ["backgroundLivingFieldAppearance"]
        .is_null());
    for enabled in [true, false] {
        call(
            "POST",
            "/settings/background/living-field",
            t,
            json!({"enabled":enabled}),
        )
        .unwrap();
        let settings = call("GET", "/settings", t, Value::Null).unwrap();
        assert_eq!(settings["backgroundLivingFieldAppearance"], appearance);
        assert_eq!(settings["backgroundLivingFieldEnabled"], enabled);
        assert_eq!(settings["background"], name);
        assert_eq!(settings["backgroundRotateEnabled"], true);
        assert_eq!(settings["backgroundRotateImages"], json!([name]));
        assert_eq!(
            call("GET", "/settings", other, Value::Null).unwrap()["backgroundLivingFieldEnabled"],
            false
        );
    }
    assert!(media(&dir, &format!("/{t}/{name}")).is_ok());
    // Both WebKitGTK and WebView2 pass the encoded name from the custom media URL.
    let encoded = name.replace('/', "%2F");
    assert!(media(&dir, &format!("/{t}/{encoded}")).is_ok());
    assert!(media(&dir, &format!("/{other}/{encoded}")).is_err());
    assert!(media(&dir, &format!("/{other}/{name}")).is_err());
    call("POST", "/auth/logout", t, Value::Null).unwrap();
    assert!(media(&dir, &format!("/{t}/{name}")).is_err());
    assert!(call("GET", "/settings", t, Value::Null).is_err());
    fs::remove_dir_all(dir).unwrap();
}
