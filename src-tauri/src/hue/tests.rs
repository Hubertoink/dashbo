use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};

#[test]
fn loopback_bridge_checks_catalog_before_group_write_and_requires_matching_ack() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let bridge = Bridge {
        origin: format!("http://{}", server.local_addr().unwrap()),
        key: "fixture".into(),
        client: Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap(),
    };
    const ID: &str = "609ba9f9-ed91-4712-9bb7-66e97af0bcb2";
    let body = json!({"name":"Abend","room":null,"kind":"zone","delta":-12});
    let worker = std::thread::spawn(move || {
        for step in 0..6 {
            let (mut socket, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0);
            }
            assert!(headers
                .to_ascii_lowercase()
                .contains("hue-application-key: fixture"));
            let reply=if matches!(step,2|5) {
                assert!(headers.starts_with(&format!("PUT /clip/v2/resource/grouped_light/{ID} ")));
                let len:usize=headers.lines().find_map(|s|s.to_ascii_lowercase().strip_prefix("content-length: ").map(str::to_owned)).unwrap().parse().unwrap();
                let mut bytes=vec![0;len];
                reader.read_exact(&mut bytes).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(),json!({"dimming_delta":{"action":"down","brightness_delta":12}}));
                json!({"errors":[],"data":[{"rtype":"grouped_light","rid":if step==2{ID}else{"wrong"}}]})
            } else {
                assert!(headers.starts_with("GET /clip/v2/resource "));
                json!({"errors":[],"data":[
                    {"type":"zone","metadata":{"name":"Abend"},"children":[{"rtype":"light","rid":"l"}],"services":[{"rtype":"grouped_light","rid":ID}]},
                    {"type":"light","id":"l","metadata":{"name":"Schreibtisch"},"dimming":{}}
                ]})
            }.to_string();
            write!(socket,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",reply.len(),reply).unwrap();
        }
    });
    let targets = route(&bridge, "GET", &["targets"], &Value::Null).unwrap();
    assert_eq!(targets["targets"].as_array().unwrap().len(), 2);
    let path = ["targets", ID, "state"];
    assert_eq!(
        route(&bridge, "POST", &path, &body).unwrap(),
        json!({"ok":true})
    );
    let renamed = json!({"name":"Alt","room":null,"kind":"zone","on":false});
    assert!(route(&bridge, "POST", &path, &renamed)
        .unwrap_err()
        .to_string()
        .contains("geändert"));
    assert!(route(&bridge, "POST", &path, &body)
        .unwrap_err()
        .to_string()
        .contains("nicht bestätigt"));
    worker.join().unwrap();
}
