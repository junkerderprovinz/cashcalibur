mod common;

use std::sync::atomic::{AtomicI32, Ordering};

use common::{Client, Fake, named};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use serde_json::{Value, json};

/// Symbol, name, pieces and price.
type Share = (&'static str, &'static str, f64, f64);

const WORLD: Share = ("IE00B4L5Y983", "World ETF", 10.0, 100.0);

/// A broker with these depots and nothing in cash.
fn broker(fake: &Fake, depots: &[(&str, &[Share])]) {
    fake.answer("GET /authorizations", json!([{ "id": "c1", "disabled": false, "brokerage": { "name": "Broker" } }]));
    let account = |id: &str| json!({ "kind": "investment", "id": id, "connection_id": "c1", "status": "open", "display_name": id, "net_value": { "amount": 0, "currency": "EUR" } });
    fake.answer("GET /accounts/all", json!({ "results": depots.iter().map(|d| account(d.0)).collect::<Vec<_>>() }));
    for (id, shares) in depots {
        let position = |s: &Share| json!({ "instrument": { "kind": "stock", "symbol": s.0, "description": s.1 }, "units": s.2.to_string(), "price": s.3.to_string(), "currency": "EUR" });
        fake.answer(&format!("GET /accounts/{id}/balances/v2"), json!({ "cash": [] }));
        fake.answer(&format!("GET /accounts/{id}/positions/all"), json!({ "results": shares.iter().map(position).collect::<Vec<_>>() }));
        fake.answer(&format!("GET /accounts/{id}/transactions"), json!({ "data": [], "pagination": { "total": 0 } }));
    }
}

async fn connect(c: &Client) {
    c.ok("POST", "/banks", json!({ "since": 0, "way": "snaptrade", "name": "Broker", "fields": { "client": "a", "key": "b" } })).await;
}

async fn fetch(c: &Client) {
    c.ok("POST", "/banks/Broker/fetch", json!({ "since": 0 })).await;
}

/// A giro account and the depots of a broker.
async fn invested(depots: &[(&str, &[Share])]) -> (Fake, Client) {
    let fake = Fake::start().await;
    broker(&fake, depots);
    let c = Client::with(&fake).begun().await;
    connect(&c).await;
    (fake, c)
}

/// Reads lines of `day;name;purpose;amount` into an account.
async fn book(c: &Client, account: &str, lines: &[&str]) {
    let id = c.account(account).await["id"].as_str().unwrap().to_owned();
    c.file(&format!("account={id}"), format!("Datum;Name;Verwendungszweck;Betrag\n{}\n", lines.join("\n")).as_bytes()).await;
}

/// The names of the shares that the bookings with this in their purpose belong to.
async fn shares_of(c: &Client, purpose: &str) -> Vec<Value> {
    let state = c.state().await;
    let share = |id: &Value| state["positions"].as_array().unwrap().iter().find(|p| p["id"] == *id).map_or(Value::Null, |p| p["name"].clone());
    let list = state["bookings"].as_array().unwrap().iter().filter(|b| b["purpose"].as_str().is_some_and(|p| p.contains(purpose)));
    list.map(|b| share(&b["position"])).collect()
}

async fn pays(c: &Client, share: &str) -> Value {
    named(&c.state().await["positions"], share)["pays"].clone()
}

#[tokio::test]
async fn a_payout_goes_to_the_share_its_text_names_most_clearly() {
    let (visa, apple) = (("V", "Visa Inc.", 3.0, 300.0), ("AAPL", "Apple Inc.", 5.0, 200.0));
    for shares in [[visa, apple], [apple, visa]] {
        let (_fake, c) = invested(&[("Depot", &shares)]).await;
        let lines = ["04.12.2026;Broker;AAPL(US0378331005) CASH DIVIDEND USD 0.25 PER SHARE;1,25", "05.12.2026;Broker;V(US92826C8394) CASH DIVIDEND;2,00"];
        book(&c, "Giro", &lines).await;
        assert_eq!(shares_of(&c, "AAPL").await, ["Apple Inc."]);
        assert_eq!(shares_of(&c, "V(US").await, ["Visa Inc."]);
    }

    let (_fake, c) = invested(&[("Depot", &[("DE0005140008", "Deutsche Bank AG", 40.0, 25.0), ("DE0005557508", "Deutsche Telekom AG", 4.0, 30.0)])]).await;
    let lines = [
        "04.12.2026;Deutsche Bank AG;Dividende ISIN DE0005557508 DT.TELEKOM AG;3,20",
        "05.12.2026;Deutsche Bank AG;Dividende ISIN DE0007164600 SAP SE;7,00",
        "06.12.2026;Broker;Dividende DEUTSCHE BANK AG REF202612061;18,00",
    ];
    book(&c, "Giro", &lines).await;
    assert_eq!(shares_of(&c, "TELEKOM").await, ["Deutsche Telekom AG"]);
    assert_eq!(shares_of(&c, "SAP").await, [Value::Null], "the depot does not hold it");
    assert_eq!(shares_of(&c, "DEUTSCHE BANK").await, ["Deutsche Bank AG"]);
}

#[tokio::test]
async fn moving_money_or_selling_a_fund_is_no_payout() {
    let (_fake, c) = invested(&[("Depot", &[("DE0005140008", "Deutsche Bank AG", 40.0, 25.0), ("NL0011683594", "High Dividend ETF", 9.0, 40.0)])]).await;
    let lines = [
        "04.12.2026;Mara Muster;Uebertrag Deutsche Bank AG Tagesgeld;500,00",
        "05.12.2026;Mara Muster;Übertrag Deutsche Bank AG Tagesgeld;500,00",
        "06.12.2026;Broker;Wertpapierverkauf High Dividend ETF NL0011683594;400,00",
        "07.12.2026;Broker;Sparplan High Dividend ETF NL0011683594;-50,00",
        "08.12.2026;Broker;Wertpapierabrechnung High Dividend ETF NL0011683594;80,00",
    ];
    book(&c, "Giro", &lines).await;
    for purpose in ["bertrag", "verkauf", "Sparplan", "abrechnung"] {
        assert!(shares_of(&c, purpose).await.iter().all(Value::is_null), "{purpose}");
    }
}

#[tokio::test]
async fn a_payout_booked_on_a_depot_belongs_to_the_share_in_that_depot() {
    let (_fake, c) = invested(&[("Eins", &[WORLD]), ("Zwei", &[WORLD])]).await;
    for (day, depot) in ["04.12.2026", "05.12.2026"].into_iter().zip(["Eins", "Zwei"]) {
        book(&c, depot, &[&format!("{day};Broker;Ausschüttung IE00B4L5Y983;10,00")]).await;
    }
    let state = c.state().await;
    let shares = state["positions"].as_array().unwrap();
    assert_eq!(shares.len(), 2);
    for share in shares {
        assert_eq!(share["pays"], json!({ "months": [12], "each": 1.0 }));
    }
}

#[tokio::test]
async fn a_payout_on_an_account_of_its_own_goes_to_the_larger_of_two_depots() {
    for (one, two) in [(10.0, 90.0), (90.0, 10.0)] {
        let (_fake, c) = invested(&[("Eins", &[("IE00B4L5Y983", "Kleiner", one, 100.0)]), ("Zwei", &[("IE00B4L5Y983", "Anderer", two, 100.0)])]).await;
        book(&c, "Giro", &["04.12.2026;Broker;Ausschüttung IE00B4L5Y983;10,00"]).await;
        assert_eq!(shares_of(&c, "Aussch").await, [if one > two { "Kleiner" } else { "Anderer" }]);
    }
}

#[tokio::test]
async fn a_sold_share_keeps_its_payouts() {
    let other: Share = ("DE0005557508", "Deutsche Telekom AG", 4.0, 30.0);
    let (fake, c) = invested(&[("Depot", &[WORLD, other])]).await;
    book(&c, "Giro", &["13.03.2026;Broker;Ausschüttung IE00B4L5Y983;50,00"]).await;
    broker(&fake, &[("Depot", &[])]);
    fetch(&c).await;
    assert_eq!(shares_of(&c, "Aussch").await, ["World ETF"]);
    let state = c.state().await;
    assert_eq!(named(&state["positions"], "World ETF")["pieces"], 0.0);
    assert_eq!(state["positions"].as_array().unwrap().len(), 1, "nothing tells of the other one");

    broker(&fake, &[("Depot", &[WORLD])]);
    fetch(&c).await;
    assert_eq!(named(&c.state().await["positions"], "World ETF")["pieces"], 10.0);
}

#[tokio::test]
async fn a_reversed_payout_is_taken_off_and_is_no_spending() {
    let (_fake, c) = invested(&[("Depot", &[WORLD])]).await;
    let lines = [
        "02.12.2026;Broker;Ausschüttung ISIN IE00B4L5Y983;5,00",
        "03.12.2026;Broker;Storno Ausschüttung ISIN IE00B4L5Y983;-5,00",
        "04.12.2026;Broker;Ausschüttung ISIN IE00B4L5Y983;4,00",
        "05.11.2026;Broker;Storno Ausschüttung ISIN IE00B4L5Y983;-1,00",
        "05.11.2026;Broker;Ausschüttung ISIN IE00B4L5Y983;1,00",
    ];
    book(&c, "Giro", &lines).await;
    assert_eq!(pays(&c, "World ETF").await, json!({ "months": [12], "each": 0.4 }));
    let bookings = c.bookings().await;
    assert!(bookings.iter().all(|b| b["position"].is_string() && b["category"] == "Einkommen"), "{bookings:?}");
}

#[tokio::test]
async fn a_payout_counts_for_the_pieces_it_was_paid_on() {
    let (fake, c) = invested(&[("Depot", &[("IE00B4L5Y983", "World ETF", 100.0, 10.0)])]).await;
    book(&c, "Giro", &["13.03.2026;Broker;Ausschüttung IE00B4L5Y983;50,00"]).await;
    let share = pays(&c, "World ETF").await;
    assert_eq!(share, json!({ "months": [3], "each": 0.5 }));
    broker(&fake, &[("Depot", &[("IE00B4L5Y983", "World ETF", 50.0, 10.0)])]);
    fetch(&c).await;
    assert_eq!(pays(&c, "World ETF").await, share);

    broker(&fake, &[("Depot", &[("IE00B4L5Y983", "World ETF", 500.0, 1.0)])]);
    fetch(&c).await;
    assert_eq!(pays(&c, "World ETF").await["each"], 0.05, "one piece became ten");
}

#[tokio::test]
async fn two_payouts_a_year_apart_are_two_dates_of_one_month() {
    let fake = Fake::start().await;
    broker(&fake, &[("Depot", &[WORLD])]);
    let c = Client::on(&fake, || date(2026, 12, 25)).begun().await;
    connect(&c).await;
    let lines: Vec<String> = ["29.12.2025", "27.03.2026", "26.06.2026", "25.09.2026", "21.12.2026", "22.12.2026"]
        .into_iter()
        .map(|day| format!("{day};Broker;Ausschüttung IE00B4L5Y983;{}", if day.contains(".12.2026") { "5,00" } else { "10,00" }))
        .collect();
    book(&c, "Giro", &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
    assert_eq!(pays(&c, "World ETF").await, json!({ "months": [3, 6, 9, 12], "each": 1.0 }));
}

#[tokio::test]
async fn a_payout_still_due_this_month_is_known_from_last_year() {
    let fake = Fake::start().await;
    broker(&fake, &[("Depot", &[WORLD])]);
    let c = Client::on(&fake, || date(2026, 12, 25)).begun().await;
    connect(&c).await;
    book(&c, "Giro", &["30.11.2025;Broker;Ausschüttung IE00B4L5Y983;20,00", "20.12.2025;Broker;Ausschüttung IE00B4L5Y983;10,00"]).await;
    assert_eq!(pays(&c, "World ETF").await, json!({ "months": [12], "each": 1.0 }));
}

#[tokio::test]
async fn somebody_invited_learns_of_payouts_only_from_accounts_they_see() {
    let (_fake, c) = invested(&[("Depot", &[WORLD])]).await;
    book(&c, "Giro", &["04.12.2026;Broker;Ausschüttung IE00B4L5Y983;42,50"]).await;
    let ids = [c.account("Depot").await["id"].clone(), c.account("Giro").await["id"].clone()];
    let owner = c.locked("correct horse").await;
    let link = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [ids[0]] })).await;
    let mara = c.accept(&link, "mara mag meer").await;
    let paid = json!({ "months": [12], "each": 4.25 });
    assert_eq!(pays(&mara, "World ETF").await, json!({ "months": [], "each": 0.0 }));
    assert_eq!(pays(&owner, "World ETF").await, paid);
    owner.act(json!({ "do": "sees", "sees": ids })).await;
    assert_eq!(pays(&mara, "World ETF").await, paid);
}

async fn worth(c: &Client) -> Vec<i64> {
    c.state().await["worth"].as_array().unwrap().iter().map(|w| w["value"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn buying_shares_before_the_depot_is_connected_leaves_the_wealth_level() {
    let fake = Fake::start().await;
    broker(&fake, &[("Depot", &[WORLD])]);
    let c = Client::with(&fake).begun().await;
    let lines =
        ["14.08.2026;Muster GmbH;Lohn;2000,00", "10.11.2026;Broker;Wertpapierkauf IE00B4L5Y983;-900,00", "11.11.2026;Broker;Sparplan World ETF;-100,00"];
    book(&c, "Giro", &lines).await;
    connect(&c).await;
    assert_eq!(worth(&c).await, [200_000; 4]);
}

#[tokio::test]
async fn selling_shares_in_the_month_their_depot_came_leaves_the_months_before() {
    static DAYS: AtomicI32 = AtomicI32::new(0);
    fn today() -> Date {
        date(2026, 12, 10) + DAYS.load(Ordering::Relaxed).days()
    }
    let fake = Fake::start().await;
    broker(&fake, &[("Depot", &[WORLD])]);
    let c = Client::on(&fake, today).begun().await;
    book(&c, "Giro", &["14.10.2026;Muster GmbH;Lohn;2000,00"]).await;
    connect(&c).await;
    DAYS.store(10, Ordering::Relaxed);
    broker(&fake, &[("Depot", &[])]);
    fetch(&c).await;
    book(&c, "Giro", &["19.12.2026;Broker;Gutschrift;1000,00"]).await;
    assert_eq!(worth(&c).await, [200_000; 2]);
    DAYS.store(30, Ordering::Relaxed);
    assert_eq!(worth(&c).await, [200_000; 3]);
}

#[tokio::test]
async fn wealth_without_a_single_booking_has_a_past_as_well() {
    static MONTHS: AtomicI32 = AtomicI32::new(0);
    fn today() -> Date {
        date(2026, 9, 10) + MONTHS.load(Ordering::Relaxed).months()
    }
    let fake = Fake::start().await;
    broker(&fake, &[("Depot", &[WORLD])]);
    let c = Client::on(&fake, today);
    connect(&c).await;
    for (month, price) in [(1, 110.0), (2, 120.0)] {
        MONTHS.store(month, Ordering::Relaxed);
        broker(&fake, &[("Depot", &[(WORLD.0, WORLD.1, WORLD.2, price)])]);
        fetch(&c).await;
    }
    MONTHS.store(3, Ordering::Relaxed);
    assert_eq!(c.state().await["worth"][0]["month"], "2026-09");
    assert_eq!(worth(&c).await, [100_000, 110_000, 120_000]);
}
