mod common;

use axum::http::StatusCode;
use cashcalibur::log;
use common::{Client, Fake};
use serde_json::{Value, json};

const LATEST: &str = "GET /repos/junkerderprovinz/cashcalibur/releases/latest";

#[tokio::test]
async fn a_newer_release_is_known_once_somebody_looked() {
    let fake = Fake::start().await;
    fake.answer(LATEST, json!({ "tag_name": "v9.1.0", "name": "9.1.0" }));
    let c = Client::with(&fake).begun().await;
    let before = c.ok("GET", "/version", Value::Null).await;
    assert_eq!(before["version"], env!("CARGO_PKG_VERSION"));
    for (part, begins) in [("Argon2", "0."), ("aws-lc-rs", "1."), ("ChaCha20-Poly1305", "0."), ("SQLCipher", "4."), ("SQLite", "3.")] {
        let version = before["parts"][part].as_str().unwrap_or_default();
        assert!(version.starts_with(begins) && !version.contains(' '), "{part} in {before}");
    }
    assert_eq!(before["newest"], Value::Null);
    assert!(fake.asked().is_empty(), "nothing is asked for by itself");

    let looked = c.ok("POST", "/version", Value::Null).await;
    assert_eq!(looked["newest"], "9.1.0");
    assert!(looked["checkedAt"].as_str().unwrap().ends_with('Z'), "{looked}");
    assert_eq!(c.ok("GET", "/version", Value::Null).await, looked);

    fake.refuse(LATEST, 500);
    assert_eq!(c.send("POST", "/version", Value::Null).await.0, StatusCode::BAD_GATEWAY);
    assert_eq!(c.ok("GET", "/version", Value::Null).await, looked);
}

#[tokio::test]
async fn a_report_says_what_went_wrong_and_nothing_about_the_money() {
    log::start();
    let fake = Fake::start().await;
    fake.refuse(LATEST, 503);
    let c = Client::with(&fake).begun().await;
    c.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-39,99"]).await;
    c.act(json!({ "do": "prefs", "patch": { "dense": true, "me": { "name": "Lina Beispiel" } } })).await;
    c.act(json!({ "do": "ki", "patch": { "on": true, "service": "ollama", "address": "ki-server.local", "model": "qwen3:14b", "key": "geheim" } })).await;
    c.app.db().execute("INSERT INTO bank (name, way, trouble) VALUES ('Nordbank', 'fints', 'pin_wrong')", []).unwrap();
    c.send("POST", "/version", Value::Null).await;
    fake.refuse("POST /api/chat", 500);
    c.send("POST", "/ki/check", json!({})).await;

    let report = c.ok("GET", "/report", Value::Null).await;
    let report = report.as_str().unwrap();
    for told in [
        env!("CARGO_PKG_VERSION"),
        "SQLite 3.",
        "SQLCipher 4.",
        "account: 1",
        "booking: 1",
        "fints: pin_wrong",
        "qwen3:14b",
        "\"dense\":true",
        "answered 503",
        "ollama answered 500",
    ] {
        assert!(report.contains(told), "{told} is missing in {report}");
    }
    for hidden in ["Giro", "Bio-Eck", "39,99", "3999", "Lina", "ki-server", "geheim", "Nordbank", "\u{1b}"] {
        assert!(!report.contains(hidden), "{hidden} stands in {report}");
    }
}

#[tokio::test]
async fn a_report_leaves_out_the_connections_of_the_others() {
    let c = Client::new().await.locked("correct horse battery").await;
    c.invites("Mara", &[]).await;
    c.app.db().execute("INSERT INTO bank (name, way, holder) VALUES ('Nordbank', 'fints', 1), ('Hafenbank', 'monobank', 2)", []).unwrap();
    let report = c.ok("GET", "/report", Value::Null).await;
    let report = report.as_str().unwrap();
    assert!(report.contains("fints: ok") && !report.contains("monobank"), "{report}");
}
