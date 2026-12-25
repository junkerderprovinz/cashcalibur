//! The salary that is expected, what the contracts take before it and what is
//! free until then.

mod common;

use std::sync::atomic::{AtomicI8, Ordering};

use common::{Client, Fake, categories, named};
use jiff::civil::date;
use serde_json::{Value, json};

const OLLAMA: &str = "POST /api/chat";

/// A server with an assistant, which is told what the server has worked out.
async fn assisted() -> (Fake, Client) {
    let fake = Fake::start().await;
    let c = Client::with(&fake);
    c.act(json!({ "do": "start", "categories": categories() })).await;
    c.act(json!({ "do": "ki", "patch": { "on": true, "service": "ollama", "address": "ki.local:11434", "model": "small", "ask": true } })).await;
    let answer = json!({ "text": "Yes.", "rows": [] }).to_string();
    fake.answer(OLLAMA, json!({ "message": { "role": "assistant", "content": answer }, "done_reason": "stop" }));
    (fake, c)
}

async fn figures(fake: &Fake, c: &Client) -> Value {
    c.ok("POST", "/ki/ask", json!({ "question": "How much is left?", "language": "en" })).await;
    let sent: Value = serde_json::from_str(&fake.last(OLLAMA).body).unwrap();
    let text: Value = serde_json::from_str(sent["messages"][1]["content"].as_str().unwrap()).unwrap();
    text["facts"]["figures"].clone()
}

async fn add_account(c: &Client, name: &str, kind: &str, balance: i64) -> Value {
    c.act(json!({ "do": "addAccount", "name": name, "balance": balance, "kind": kind })).await
}

async fn add_contract(c: &Client, name: &str, amount: i64, day: i8, more: Value) {
    let mut contract = json!({ "name": name, "amount": amount, "day": day, "from": "2026-01", "category": "Wohnen" });
    contract.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    c.act(json!({ "do": "putContract", "contract": contract })).await;
}

/// What is still to come as `day name cents`.
async fn upcoming(c: &Client) -> Vec<String> {
    let state = c.state().await;
    state["upcoming"].as_array().unwrap().iter().map(|u| format!("{} {} {}", u["day"].as_str().unwrap(), u["name"].as_str().unwrap(), u["amount"])).collect()
}

async fn contract(c: &Client, name: &str) -> Value {
    named(&c.state().await["contracts"], name)
}

const SALARY: [&str; 4] =
    ["28.08.2026;Muster GmbH;2.940,00", "30.09.2026;Muster GmbH;2.940,00", "30.10.2026;Muster GmbH;2.940,00", "30.11.2026;Muster GmbH;2.940,00"];

#[tokio::test]
async fn a_salary_that_came_early_is_next_expected_on_its_usual_day() {
    let c = Client::new().await;
    c.import("Giro", &SALARY).await;
    assert_eq!(upcoming(&c).await, ["2026-12-30 Muster GmbH 294000"]);
    c.import("Giro", &["22.12.2026;Muster GmbH;2.940,00"]).await;
    assert_eq!(upcoming(&c).await, ["2027-01-30 Muster GmbH 294000"]);
}

#[tokio::test]
async fn an_extra_payment_of_the_employer_does_not_hide_the_salary() {
    for extra in ["10.11.2026;Muster GmbH;150,00", "10.12.2026;Muster GmbH;150,00", "10.12.2026;Muster GmbH;2.000,00", "02.12.2026;Muster GmbH;5.000,00"] {
        let c = Client::new().await;
        c.import("Giro", &SALARY).await;
        c.import("Giro", &[extra]).await;
        assert_eq!(upcoming(&c).await, ["2026-12-30 Muster GmbH 294000"], "{extra}");
    }
    let expenses = ["10.09.2026;Muster GmbH;150,00", "10.10.2026;Muster GmbH;90,00", "10.11.2026;Muster GmbH;150,00", "10.12.2026;Muster GmbH;150,00"];
    for count in 1..=expenses.len() {
        let c = Client::new().await;
        c.import("Giro", &[&SALARY[1..], &expenses[4 - count..]].concat()).await;
        assert_eq!(upcoming(&c).await, ["2026-12-30 Muster GmbH 294000"], "with travel expenses {count} times");
    }
    let c = Client::new().await;
    c.import("Giro", &SALARY[..3]).await;
    c.import("Giro", &["30.11.2026;Muster GmbH;5.880,00"]).await;
    assert_eq!(upcoming(&c).await, ["2026-12-30 Muster GmbH 294000"], "a double one says nothing about the next");
}

#[tokio::test]
async fn income_that_does_not_come_monthly_is_no_salary() {
    for days in [
        &["05.08", "27.08", "10.10", "28.10", "09.12"][..],
        &["26.10", "09.11", "23.11", "07.12", "21.12"],
        &["30.11", "07.12", "14.12", "21.12"],
        &["12.10", "26.10", "09.11", "23.11", "07.12", "21.12"],
    ] {
        let c = Client::new().await;
        let lines: Vec<String> = days.iter().map(|day| format!("{day}.2026;Muster GmbH;900,00")).collect();
        c.import("Giro", &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
        assert_eq!(upcoming(&c).await, Vec::<String>::new(), "{days:?}");
    }
}

#[tokio::test]
async fn the_free_money_is_that_of_the_account_the_salary_arrives_on() {
    let (fake, c) = assisted().await;
    add_account(&c, "Alt", "giro", 5000).await;
    add_account(&c, "Gehaltskonto", "giro", 0).await;
    c.import("Gehaltskonto", &[&SALARY[..], &["24.10.2026;Hausverwaltung;-890,00", "24.11.2026;Hausverwaltung;-890,00"]].concat()).await;
    add_contract(&c, "Hausverwaltung", 89000, 24, json!({})).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "9,090.00 €");
}

#[tokio::test]
async fn the_free_money_never_comes_from_an_account_that_does_not_pay_for_the_everyday() {
    let (fake, c) = assisted().await;
    let add = async |name: &str, sort: &str, balance: i64| c.act(json!({ "do": "addAccount", "name": name, "balance": balance, "sort": sort })).await;
    for (at, sort) in ["kreditkarte", "kinder", "kaution", "festgeld", "bausparen", "vl", "rente", "leben", "verliehen", "depot"].into_iter().enumerate() {
        add(sort, sort, 100 + at as i64).await;
    }
    assert_eq!(figures(&fake, &c).await["free until payday"], "0.00 €");
    for (sort, free) in [("tagesgeld", "10.00 €"), ("geschaeft", "20.00 €"), ("giro", "30.00 €")] {
        add(sort, sort, free.replace(['.', ' ', '€'], "").parse().unwrap()).await;
        assert_eq!(figures(&fake, &c).await["free until payday"], free);
    }
}

#[tokio::test]
async fn a_salary_on_a_credit_card_does_not_make_it_the_one_money_is_spent_from() {
    let (fake, c) = assisted().await;
    c.act(json!({ "do": "addAccount", "name": "Gold", "sort": "kreditkarte" })).await;
    add_account(&c, "Giro", "giro", 5000).await;
    c.import("Gold", &SALARY).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "50.00 €");
}

#[tokio::test]
async fn debits_of_another_account_leave_the_free_money_alone() {
    let (fake, c) = assisted().await;
    add_account(&c, "Privat", "giro", 200000).await;
    add_account(&c, "Gemeinsam", "giro", 400000).await;
    c.import("Gemeinsam", &["28.10.2026;Hausverwaltung;-890,00", "28.11.2026;Hausverwaltung;-890,00", "05.12.2025;Kfz;-1.200,00"]).await;
    add_contract(&c, "Hausverwaltung", 89000, 28, json!({})).await;
    add_contract(&c, "Kfz", 120000, 5, json!({ "every": 12, "reserve": true })).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "2,000.00 €");
    add_contract(&c, "Verein", 5000, 28, json!({})).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "1,950.00 €", "nobody knows where that one goes off");
}

#[tokio::test]
async fn the_last_day_of_the_month_counts_while_no_salary_is_known() {
    let (fake, c) = assisted().await;
    add_account(&c, "Giro", "giro", 20000).await;
    add_contract(&c, "Strom", 5000, 30, json!({})).await;
    add_contract(&c, "Miete", 80000, 31, json!({})).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "-650.00 €");
}

#[tokio::test]
async fn a_debit_from_before_payday_that_is_late_still_counts_the_day_before() {
    let (fake, c) = assisted().await;
    add_account(&c, "Giro", "giro", 0).await;
    let lines = ["23.09.2026;Muster GmbH;2.000,00", "23.10.2026;Muster GmbH;2.000,00", "20.11.2026;Kita;-300,00", "23.11.2026;Muster GmbH;2.000,00"];
    c.import("Giro", &lines).await;
    add_contract(&c, "Kita", 30000, 20, json!({})).await;
    assert_eq!(upcoming(&c).await, ["2026-12-23 Muster GmbH 200000", "2026-12-23 Kita -30000"]);
    assert_eq!(figures(&fake, &c).await["free until payday"], "5,400.00 €");
}

#[tokio::test]
async fn what_is_put_aside_grows_every_month_until_the_debit() {
    static MONTH: AtomicI8 = AtomicI8::new(2);
    let fake = Fake::start().await;
    let c = Client::on(&fake, || date(2026, MONTH.load(Ordering::Relaxed), 22)).begun().await;
    c.import("Giro", &["10.02.2025;Versicherung;-1.200,00", "10.02.2026;Versicherung;-1.200,00"]).await;
    add_contract(&c, "Versicherung", 120000, 10, json!({ "every": 12, "reserve": true })).await;
    add_contract(&c, "Miete", 80000, 1, json!({ "reserve": true })).await;
    let mut held = vec![];
    for month in 2..=12 {
        MONTH.store(month, Ordering::Relaxed);
        held.push(contract(&c, "Versicherung").await["saved"].as_i64().unwrap() / 10000);
    }
    assert_eq!(held, [1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(contract(&c, "Miete").await["saved"], Value::Null);

    let late = async |reserve: bool| {
        let mut same = contract(&c, "Versicherung").await;
        same["reserve"] = json!(reserve);
        c.act(json!({ "do": "putContract", "was": "Versicherung", "contract": same })).await;
        contract(&c, "Versicherung").await["saved"].clone()
    };
    assert_eq!(late(true).await, 100000, "saving it again changes nothing");
    assert_eq!(late(false).await, Value::Null);
    assert_eq!(late(true).await, 10000, "it begins in the month it is switched on");
}

#[tokio::test]
async fn nothing_is_put_aside_for_a_contract_that_takes_no_further_debit() {
    let (fake, c) = assisted().await;
    add_account(&c, "Giro", "giro", 100000).await;
    c.import("Giro", &["04.03.2026;Alte Versicherung;-1.200,00"]).await;
    let yearly = |until: &str| json!({ "every": 12, "reserve": true, "until": until });
    add_contract(&c, "Alte Versicherung", 120000, 4, yearly("2027-02")).await;
    assert_eq!(contract(&c, "Alte Versicherung").await["saved"], Value::Null);
    assert_eq!(figures(&fake, &c).await["free until payday"], "1,000.00 €");
    add_contract(&c, "Neue Versicherung", 120000, 4, yearly("2027-03")).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "900.00 €");
}

#[tokio::test]
async fn a_contract_says_when_it_takes_money_next() {
    let c = Client::new().await;
    c.import("Giro", &["16.11.2026;Kita;-300,00", "01.12.2026;Miete;-890,00", "22.12.2026;Miete;-890,00"]).await;
    add_contract(&c, "Kita", 30000, 16, json!({})).await;
    add_contract(&c, "Miete", 89000, 1, json!({})).await;
    add_contract(&c, "Verein", 1500, 5, json!({ "every": 3, "from": "2026-11" })).await;
    add_contract(&c, "Beendet", 1500, 5, json!({ "until": "2026-12" })).await;
    let state = c.state().await;
    let next = |name: &str| named(&state["contracts"], name)["next"].clone();
    assert_eq!(
        [next("Kita"), next("Miete"), next("Verein"), next("Beendet")],
        [json!("2026-12-16"), json!("2027-02-01"), json!("2027-02-05"), Value::Null],
        "late, paid early, not booked yet and over"
    );
    assert_eq!(upcoming(&c).await, ["2026-12-23 Kita -30000"]);
}

#[tokio::test]
async fn a_contract_ends_with_its_archived_account_once_a_debit_stays_away() {
    let c = Client::new().await;
    let old = add_account(&c, "Alt", "giro", 100000).await;
    c.import("Alt", &["09.11.2026;Handy;-14,99", "28.11.2026;Miete;-890,00"]).await;
    add_contract(&c, "Handy", 1499, 9, json!({})).await;
    add_contract(&c, "Miete", 89000, 28, json!({})).await;
    c.act(json!({ "do": "patchAccount", "id": old, "archived": true })).await;
    assert_eq!(upcoming(&c).await, ["2026-12-28 Miete -89000"]);
    assert_eq!(contract(&c, "Handy").await["next"], Value::Null);
    c.import("Giro", &["21.12.2026;Handy;-14,99"]).await;
    assert_eq!(contract(&c, "Handy").await["next"], "2027-01-09", "the new account goes on with it");
}

#[tokio::test]
async fn a_debit_of_an_archived_account_counts_for_the_one_in_use() {
    let (fake, c) = assisted().await;
    let old = add_account(&c, "Alt", "giro", 500000).await;
    add_account(&c, "Neu", "giro", 100000).await;
    c.import("Alt", &["28.11.2026;Miete;-890,00"]).await;
    add_contract(&c, "Miete", 89000, 28, json!({})).await;
    c.act(json!({ "do": "patchAccount", "id": old, "archived": true })).await;
    assert_eq!(figures(&fake, &c).await["free until payday"], "110.00 €");
}

#[tokio::test]
async fn a_debit_to_an_own_account_still_belongs_to_its_contract() {
    let c = Client::new().await;
    let iban = "DE75512108001245126199";
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let read = async |lines: &[&str]| {
        let lines: String = lines.iter().map(|l| format!("{l};{iban}\n")).collect();
        c.file(&format!("account={giro}"), format!("Datum;Name;Betrag;IBAN\n{lines}").as_bytes()).await;
    };
    read(&["20.10.2026;Bausparer;-100,00", "20.11.2026;Bausparer;-100,00"]).await;
    add_contract(&c, "Bausparer", 10000, 20, json!({ "category": "Ersparnisse" })).await;
    assert_eq!(upcoming(&c).await, ["2026-12-23 Bausparer -10000"]);
    c.file("name=Bausparvertrag", format!("IBAN;{iban}\nDatum;Name;Betrag\n01.12.2026;Zinsen;1,00\n").as_bytes()).await;
    read(&["21.12.2026;Bausparer;-100,00"]).await;
    let paid = c.booking("Bausparer").await;
    assert_eq!((&paid["day"], &paid["contract"], &paid["category"]), (&json!("2026-12-21"), &json!("Bausparer"), &json!("Umbuchung")));
    assert!(paid["route"].is_array());
    assert_eq!(upcoming(&c).await, Vec::<String>::new());
}

#[tokio::test]
async fn my_own_salary_counts_before_that_on_a_shared_account() {
    let (fake, c) = assisted().await;
    add_account(&c, "Giro", "giro", 0).await;
    c.import("Giro", &["28.09.2026;Muster GmbH;2.000,00", "28.10.2026;Muster GmbH;2.000,00", "28.11.2026;Muster GmbH;2.000,00"]).await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    mara.act(json!({ "do": "assist", "on": true })).await;
    assert_eq!(figures(&fake, &mara).await["free until payday"], "6,000.00 €");
    add_account(&mara, "Lohnkonto", "giro", 0).await;
    mara.import("Lohnkonto", &["30.09.2026;Hafen AG;100,00", "30.10.2026;Hafen AG;100,00", "30.11.2026;Hafen AG;100,00"]).await;
    let hers = figures(&fake, &mara).await;
    assert_eq!((&hers["free until payday"], &hers["days until payday"]), (&json!("300.00 €"), &json!(8)));
    assert_eq!(figures(&fake, &owner).await["free until payday"], "6,000.00 €");
}
