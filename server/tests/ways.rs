mod common;

use common::{Client, Fake, named};
use serde_json::{Value, json};

fn day(d: i64) -> i64 {
    // The first of December 2026, noon.
    1_796_126_400 + (d - 1) * 86_400
}

fn bridge(list: Value) -> Value {
    json!({
        "errlist": [],
        "connections": [{ "conn_id": "c1", "name": "First Harbor Bank", "org_id": "o1", "sfin_url": "x" }],
        "accounts": [
            { "id": "a1", "conn_id": "c1", "name": "Checking", "currency": "EUR", "balance": "500.00", "balance-date": day(20), "transactions": list },
            { "id": "a2", "conn_id": "c1", "name": "Savings", "currency": "EUR", "balance": "9000.00", "balance-date": day(20), "transactions": [] },
        ],
    })
}

async fn connected() -> (Client, Fake) {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    fake.answer(
        "GET /simplefin/accounts",
        bridge(json!([
            { "id": "t1", "posted": day(2), "amount": "-42.50", "description": "REWE Markt" },
            { "id": "t2", "posted": 0, "amount": "-9.00", "description": "Kiosk", "pending": true },
        ])),
    );
    let c = Client::with(&fake);
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    connect(&c).await;
    (c, fake)
}

async fn connect(c: &Client) {
    // https://bridge.test/claim/demo
    c.ok("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v" } }))
        .await;
}

#[tokio::test]
async fn a_connected_bank_brings_its_accounts_and_bookings() {
    let (c, fake) = connected().await;
    let state = c.state().await;
    assert_eq!(
        (named(&state["accounts"], "Checking")["balance"].as_i64(), named(&state["accounts"], "Savings")["balance"].as_i64()),
        (Some(50000), Some(900000))
    );
    assert_eq!(state["bookings"].as_array().unwrap().len(), 1, "what is only announced does not count yet");
    assert_eq!(c.booking("REWE Markt").await["category"], "Lebensmittel");
    let bank = &state["banks"][0];
    assert_eq!((&bank["name"], &bank["via"], &bank["trouble"]), (&json!("SimpleFIN"), &json!("simplefin"), &Value::Null));
    assert_eq!(fake.last("GET /simplefin/accounts").authorization, "Basic dXNlcjpwYXNz");
    assert!(!state.to_string().contains("pass@"), "the way in stays on the server");
}

#[tokio::test]
async fn fetching_again_adds_what_is_new_and_leaves_out_a_deleted_account() {
    let (c, fake) = connected().await;
    c.act(json!({ "do": "deleteAccount", "id": c.account("Savings").await["id"] })).await;
    c.act(json!({ "do": "patchAccount", "id": c.account("Checking").await["id"], "name": "Haushalt" })).await;
    fake.answer(
        "GET /simplefin/accounts",
        bridge(json!([
            { "id": "t1", "posted": day(2), "amount": "-42.50", "description": "REWE Markt" },
            { "id": "t2", "posted": day(3), "amount": "-9.00", "description": "Kiosk" },
        ])),
    );
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let state = c.state().await;
    let names: Vec<&str> = state["accounts"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!((names, state["bookings"].as_array().unwrap().len()), (vec!["Haushalt"], 2));
}

#[tokio::test]
async fn a_refused_way_in_is_said_and_nothing_is_lost() {
    let (c, fake) = connected().await;
    fake.refuse("GET /simplefin/accounts", 403);
    let (_, answer) = c.send("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!(answer, json!({ "error": "access_refused" }));
    let state = c.state().await;
    assert_eq!((&state["banks"][0]["trouble"], state["bookings"].as_array().unwrap().len()), (&json!("access_refused"), 1));

    c.act(json!({ "do": "dropBank", "name": "SimpleFIN" })).await;
    let state = c.state().await;
    assert_eq!((&state["banks"], state["bookings"].as_array().unwrap().len()), (&json!([]), 1));
}

#[tokio::test]
async fn a_foreign_account_is_shown_in_the_main_currency_and_counted_once() {
    let (c, fake) = connected().await;
    let dollars = |rate: &str| format!("<gesmes:Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='{rate}'/></Cube></Cube></gesmes:Envelope>");
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.25"));
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [
        { "id": "u1", "name": "Dollars", "currency": "USD", "balance": "125.00", "balance-date": day(20), "transactions": [{ "id": "x", "posted": day(4), "amount": "-10.00", "description": "Diner" }] },
    ] }));
    // https://other.test/claim/other
    c.ok("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": "aHR0cHM6Ly9vdGhlci50ZXN0L2NsYWltL290aGVy" } }))
        .await;
    assert_eq!((&c.account("Dollars").await["balance"], &c.booking("Diner").await["amount"]), (&json!(10000), &json!(-800)));
    assert_eq!(c.account("Dollars").await["bank"], "SimpleFIN 2");

    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.00"));
    c.ok("POST", "/banks/SimpleFIN%202/fetch", json!({ "since": 0 })).await;
    assert_eq!(c.bookings().await.iter().filter(|b| b["name"] == "Diner").count(), 1);
}

#[tokio::test]
async fn an_archived_account_comes_back_with_a_new_connection_only() {
    let (c, _fake) = connected().await;
    let archive = async |name: &str| {
        c.act(json!({ "do": "patchAccount", "id": c.account(name).await["id"], "archived": true })).await;
    };
    archive("Savings").await;
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    connect(&c).await;
    assert_eq!(c.account("Savings").await["archived"], true, "its bank was never gone");

    c.act(json!({ "do": "dropBank", "name": "SimpleFIN" })).await;
    connect(&c).await;
    assert_eq!(c.account("Savings").await["archived"], false);
}

#[tokio::test]
async fn only_the_owner_connects() {
    let (c, _) = connected().await;
    let owner = c.locked("correct horse").await;
    let code = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await;
    let mara = c.accept(&code, "mara mag meer").await;
    assert_eq!(mara.send("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await.1, json!({ "error": "owner_only" }));
    assert_eq!(mara.state().await["banks"], json!([]));
}

#[tokio::test]
async fn a_setup_token_does_not_lead_into_the_home_network() {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@router.lan/simplefin"));
    let c = Client::with(&fake).begun().await;
    let connect = async |claim: &str| {
        use base64::Engine;
        let token = base64::engine::general_purpose::STANDARD.encode(claim);
        c.send("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": token } })).await.1
    };
    assert_eq!(connect("https://192.168.1.1/claim/demo").await, json!({ "error": "token_wrong" }));
    assert!(fake.asked().is_empty());
    assert_eq!(connect("https://bridge.test/claim/demo").await, json!({ "error": "access_refused" }));
    assert_eq!(fake.asked().len(), 1);
}
