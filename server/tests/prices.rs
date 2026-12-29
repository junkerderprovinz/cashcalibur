mod common;

use std::io::Write;
use std::sync::atomic::{AtomicI32, Ordering};

use cashcalibur::clockwork;
use common::{Client, Fake, named};
use flate2::Compression;
use flate2::write::GzEncoder;
use jiff::ToSpan;
use jiff::civil::date;
use serde_json::{Value, json};

const TRADES: &str = "GET /delayed-data/*";
const COINS: &str = "GET /api/v3/coins/markets";

fn coin(symbol: &str, name: &str, price: f64) -> Value {
    json!({ "id": name, "symbol": symbol, "name": name, "current_price": price })
}

fn trades(lines: &str) -> Vec<u8> {
    let mut pack = GzEncoder::new(vec![], Compression::fast());
    pack.write_all(lines.as_bytes()).unwrap();
    pack.finish().unwrap()
}

/// Bitpanda with one bitcoin and four shares of Acme at 125 euros.
fn wallet(fake: &Fake) {
    portfolio(fake, "1", "4", "500");
    let assets = json!([
        { "id": "a1", "name": "Bitcoin", "symbol": "BTC", "isin": null, "type": "cryptocoin" },
        { "id": "a2", "name": "Acme", "symbol": "ACME", "isin": "US0000000001", "type": "stock" },
    ]);
    fake.answer("GET /v1/assets", json!({ "data": assets }));
    fake.answer("GET /v1/currencies", json!({ "data": [] }));
    fake.answer("GET /v1/api-keys/current", json!({ "data": {} }));
    fake.answer(COINS, json!([coin("btc", "Bitcoin", 50000.0), coin("btc", "Bitcoin Copy", 1.0)]));
}

fn portfolio(fake: &Fake, coins: &str, shares: &str, worth: &str) {
    let shares = json!({ "asset_id": "a2", "balance": { "value": shares }, "currency_balance": { "value": worth }, "average_buy_price": { "value": "100" } });
    fake.answer("GET /v1/portfolio", json!({ "data": [{ "asset_id": "a1", "balance": { "value": coins }, "currency_balance": { "value": "0" } }, shares] }));
}

async fn connect(c: &Client) {
    c.ok("POST", "/banks", json!({ "since": 0, "way": "bitpanda", "name": "Bitpanda", "fields": { "key": "my-key" } })).await;
}

fn times(fake: &Fake, start: &str) -> usize {
    fake.asked().iter().filter(|a| a.what.starts_with(start.trim_end_matches('*'))).count()
}

#[tokio::test]
async fn a_new_coin_has_its_price_at_once() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    let bitcoin = &c.state().await["coins"]["BTC"];
    assert_eq!((&bitcoin["name"], &bitcoin["price"]), (&json!("Bitcoin"), &json!(50000.0)));
    let query = fake.last(COINS).query;
    assert!(query.contains("vs_currency=eur") && query.contains("symbols=btc"), "{query}");
}

#[tokio::test]
async fn the_prices_of_all_coins_come_with_one_request_every_half_hour() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    c.app.db().execute("INSERT INTO coin VALUES (1, 'ETH', 2)", []).unwrap();
    fake.answer(COINS, json!([coin("btc", "Bitcoin", 60000.0), coin("eth", "Ethereum", 2000.0)]));
    clockwork::follow_prices(&c.app).await;
    assert_eq!(times(&fake, COINS), 1);

    c.app.db().execute("UPDATE coin_price SET at = '2026-01-01T00:00:00Z'", []).unwrap();
    clockwork::follow_prices(&c.app).await;
    assert_eq!(times(&fake, COINS), 2);
    assert!(fake.last(COINS).query.contains("btc%2Ceth"));
    let state = c.state().await;
    assert_eq!((&state["coins"]["BTC"]["price"], &state["coins"]["ETH"]["price"]), (&json!(60000.0), &json!(2000.0)));
}

#[tokio::test]
async fn money_on_an_exchange_counts_while_the_prices_of_coins_are_away() {
    let fake = Fake::start().await;
    fake.answer(
        "GET /accounts/balances",
        json!([{ "balances": [{ "currency": "EUR", "available": "250", "hold": "0" }, { "currency": "BTC", "available": "1", "hold": "0" }] }]),
    );
    fake.answers(COINS, &[(500, Value::Null)]);
    let c = Client::with(&fake);
    c.ok("POST", "/banks", json!({ "since": 0, "way": "poloniex", "name": "Poloniex", "fields": { "key": "my-key", "secret": "my-secret" } })).await;
    let coins = &c.state().await["coins"];
    assert_eq!((&coins["EUR"]["price"], &coins["BTC"]), (&json!(1.0), &Value::Null));
}

#[tokio::test]
async fn shares_follow_the_last_trade() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    let lines = "US0000000001,12:01:00.000000,EUR,130.5,10\nUS0000000001,12:14:00.000000,EUR,131.5,3\nUS0000000001,12:03:00.000000,EUR,129,3\nDE0007164600,12:14:30.000000,EUR,99,1\n";
    fake.answer_bytes(TRADES, &trades(lines));
    clockwork::follow_prices(&c.app).await;
    assert_eq!(named(&c.state().await["positions"], "Acme")["price"], 131.5);
    let asked = times(&fake, TRADES);
    assert_eq!(asked, 1, "one file is enough when everything is in it");
    clockwork::follow_prices(&c.app).await;
    assert_eq!(times(&fake, TRADES), asked);
}

#[tokio::test]
async fn a_fetch_leaves_the_price_of_a_later_trade_alone() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    fake.answer_bytes(TRADES, &trades("US0000000001,12:01:00.000000,EUR,140,10\n"));
    clockwork::follow_prices(&c.app).await;
    let price = async |c: &Client| {
        c.ok("POST", "/banks/Bitpanda/fetch", json!({ "since": 0 })).await;
        named(&c.state().await["positions"], "Acme")["price"].clone()
    };
    assert_eq!(price(&c).await, 140.0);
    c.app.db().execute("UPDATE holding SET traded_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-2 days')", []).unwrap();
    assert_eq!(price(&c).await, 125.0);

    c.app.db().execute("UPDATE holding SET traded_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", []).unwrap();
    portfolio(&fake, "1", "40", "500");
    assert_eq!(price(&c).await, 12.5, "one share became ten");
}

#[tokio::test]
async fn a_depot_of_an_ended_login_is_not_taken_for_that_of_another() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    let before = c.state().await["accounts"].as_array().unwrap().len();
    c.app.db().execute("UPDATE account SET bank_id = NULL, bank_name = 'Bitpanda 2' WHERE bank_ref = 'shares'", []).unwrap();
    c.ok("POST", "/banks/Bitpanda/fetch", json!({ "since": 0 })).await;
    let accounts = c.state().await["accounts"].as_array().unwrap().clone();
    assert_eq!((accounts.len(), accounts.iter().filter(|a| a["bank"] == "Bitpanda 2").count()), (before + 1, 1));
}

#[tokio::test]
async fn a_price_that_cannot_be_the_same_piece_is_left_out() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    fake.answer_bytes(TRADES, &trades("US0000000001,12:01:00.000000,EUR,13.05,10\n"));
    clockwork::follow_prices(&c.app).await;
    assert_eq!(named(&c.state().await["positions"], "Acme")["price"], 125.0);
}

#[tokio::test]
async fn a_seldom_traded_share_is_looked_for_in_older_files_but_not_for_ever() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    connect(&c).await;
    clockwork::follow_prices(&c.app).await;
    assert_eq!(times(&fake, TRADES), 12);
    assert_eq!(named(&c.state().await["positions"], "Acme")["price"], 125.0);
}

static DAYS: AtomicI32 = AtomicI32::new(0);

#[tokio::test]
async fn a_month_keeps_its_worth_when_prices_move_and_when_all_is_sold() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::on(&fake, || date(2026, 10, 15) + DAYS.load(Ordering::Relaxed).days());
    c.act(json!({ "do": "addAccount", "name": "Giro", "balance": 100000 })).await;
    c.import("Giro", &["01.10.2026;REWE;-10,00"]).await;
    connect(&c).await;

    DAYS.store(31, Ordering::Relaxed);
    c.app.db().execute("UPDATE coin_price SET at = '2026-01-01T00:00:00Z'", []).unwrap();
    fake.answer(COINS, json!([coin("btc", "Bitcoin", 70000.0)]));
    clockwork::follow_prices(&c.app).await;

    DAYS.store(62, Ordering::Relaxed);
    portfolio(&fake, "0", "0", "0");
    c.ok("POST", "/banks/Bitpanda/fetch", json!({ "since": 0 })).await;
    DAYS.store(92, Ordering::Relaxed);
    let worth = c.state().await["worth"].clone();
    let giro = 100_000;
    assert_eq!(
        worth,
        json!([
            { "month": "2026-10", "value": giro + 5_050_000 },
            { "month": "2026-11", "value": giro + 7_050_000 },
            { "month": "2026-12", "value": giro },
        ])
    );
}

#[tokio::test]
async fn a_payout_finds_its_share() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake);
    c.act(json!({ "do": "addAccount", "name": "Giro", "balance": 0 })).await;
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let line = |day: &str, name: &str, purpose: &str, amount: &str| format!("{day};{name};{purpose};{amount}\n");
    let head = "Datum;Name;Verwendungszweck;Betrag\n";
    let first = line("15.09.2026", "Bank", "Dividende ISIN US0000000001", "8,00") + &line("16.09.2026", "Bank", "Verkauf US0000000001", "500,00");
    c.file(&format!("account={giro}"), format!("{head}{first}").as_bytes()).await;
    connect(&c).await;
    let later = line("15.12.2026", "Bank", "Ausschüttung ACME", "8,00") + &line("16.12.2026", "Bank", "Dividende Andere AG", "3,00");
    c.file(&format!("account={giro}"), format!("{head}{later}").as_bytes()).await;
    let state = c.state().await;
    let share = named(&state["positions"], "Acme");
    assert_eq!(share["pays"], json!({ "months": [9, 12], "each": 2.0 }));
    let tied = state["bookings"].as_array().unwrap().iter().filter(|b| b["position"] == share["id"]).count();
    assert_eq!(tied, 2);
}

#[tokio::test]
async fn trading_shares_is_neither_spending_nor_income() {
    let fake = Fake::start().await;
    wallet(&fake);
    let c = Client::with(&fake).begun().await;
    c.act(json!({ "do": "putRule", "words": ["Sparclub"], "place": { "category": "Freizeit" }, "old": false })).await;
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let read = async |lines: &[&str]| {
        let text = format!("Datum;Name;Verwendungszweck;Betrag\n{}\n", lines.join("\n"));
        c.file(&format!("account={giro}"), text.as_bytes()).await;
    };
    read(&[
        "10.11.2026;Kauf im November;Wertpapierkauf ISIN US0000000001;-300,00",
        "11.11.2026;Verkauf im November;Wertpapierverkauf ISIN US0000000001;500,00",
        "12.11.2026;Aus der Hand;ISIN US0000000001;-10,00",
    ])
    .await;
    let by_hand = c.booking("Aus der Hand").await["id"].clone();
    c.act(json!({ "do": "sort", "id": by_hand, "place": { "category": "Wohnen" }, "always": false })).await;
    connect(&c).await;
    portfolio(&fake, "1", "0", "0");
    c.ok("POST", "/banks/Bitpanda/fetch", json!({ "since": 0 })).await;
    read(&[
        "10.12.2026;Kauf im Dezember;Wertpapierkauf ISIN US0000000001;-300,00",
        "11.12.2026;Verkauf im Dezember;Wertpapierverkauf ISIN US0000000001;500,00",
        "12.12.2026;Ertrag;Dividende ISIN US0000000001;8,00",
        "13.12.2026;Zinsen;ISIN US0000000001;3,00",
        "14.12.2026;Sparclub;ISIN US0000000001;-20,00",
        "15.12.2026;Sparplan;Acme High Dividend ISIN US0000000001;-50,00",
        "16.12.2026;Verkauf eines Fonds;Wertpapierverkauf Acme High Dividend ISIN US0000000001;60,00",
    ])
    .await;
    for (name, category) in [
        ("Kauf im November", "Ersparnisse"),
        ("Verkauf im November", "Ersparnisse"),
        ("Aus der Hand", "Wohnen"),
        ("Kauf im Dezember", "Ersparnisse"),
        ("Verkauf im Dezember", "Ersparnisse"),
        ("Ertrag", "Einkommen"),
        ("Zinsen", "Einkommen"),
        ("Sparclub", "Freizeit"),
        ("Sparplan", "Ersparnisse"),
        ("Verkauf eines Fonds", "Ersparnisse"),
    ] {
        assert_eq!(c.booking(name).await["category"], category, "{name}");
    }
}
