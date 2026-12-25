//! Statements people download from their bank.

mod common;

use common::Client;
use serde_json::{Value, json};

fn ofx(accounts: &[(&str, &str)]) -> String {
    let list = accounts.iter().map(|(number, bookings)| {
        format!("<STMTTRNRS><TRNUID>1<STMTRS><CURDEF>EUR<BANKACCTFROM><BANKID>1<ACCTID>{number}<ACCTTYPE>CHECKING</BANKACCTFROM><BANKTRANLIST><DTSTART>20261201<DTEND>20261222{bookings}</BANKTRANLIST><LEDGERBAL><BALAMT>100.00<DTASOF>20261222</LEDGERBAL></STMTRS></STMTTRNRS>")
    });
    format!("OFXHEADER:100\n\n<OFX><BANKMSGSRSV1>{}</BANKMSGSRSV1></OFX>", list.collect::<String>())
}

const KIOSK: &str = "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261203<TRNAMT>-5.00<FITID>1<NAME>Kiosk</STMTTRN>";
const BAKER: &str = "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261204<TRNAMT>-3.00<FITID>1<NAME>Baker</STMTTRN>";

async fn balances(c: &Client) -> Vec<(String, i64)> {
    let list = c.state().await["accounts"].as_array().unwrap().clone();
    list.iter().map(|a| (a["name"].as_str().unwrap().to_owned(), a["balance"].as_i64().unwrap())).collect()
}

#[tokio::test]
async fn an_ofx_file_finds_its_account_again() {
    let c = Client::stranger();
    let (_, look) = c.raw("POST", "/import/look", ofx(&[("4711", KIOSK)]).into_bytes()).await;
    let look: Value = serde_json::from_slice(&look).unwrap();
    assert_eq!((&look["count"], &look["from"], &look["account"]), (&json!(1), &json!("2026-12-03"), &Value::Null));

    let first = c.file("name=Giro", ofx(&[("4711", KIOSK)]).as_bytes()).await;
    let second = c.file("", ofx(&[("4711", &format!("{KIOSK}{BAKER}"))]).as_bytes()).await;
    assert_eq!(
        (&second["account"], &second["added"], &second["known"]),
        (&first["account"], &json!(1), &json!(1)),
        "a number used twice does not hide a booking"
    );
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 10000)]);
}

#[tokio::test]
async fn accounts_in_one_file_stay_apart() {
    let c = Client::stranger();
    let file = ofx(&[("12344711", KIOSK), ("12340815", BAKER)]);
    c.file("name=Harbor", file.as_bytes()).await;
    assert_eq!(balances(&c).await, [("Harbor".to_owned(), 10000), ("Harbor 0815".to_owned(), 10000)]);
    let again = c.file("", file.as_bytes()).await;
    assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(2)));
}

#[tokio::test]
async fn a_qif_file_read_twice_counts_once() {
    let c = Client::stranger();
    let file = b"!Type:Bank\nD01/12/2026\nT100.00\nPOpening Balance\n^\nD13/12/2026\nT-5.00\nPKiosk\n^\nD13/12/2026\nT-5.00\nPKiosk\n^\n";
    c.file("name=Giro", file).await;
    let id = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let again = c.file(&format!("account={id}"), file).await;
    assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(2)));
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 9000)]);
}

#[tokio::test]
async fn a_file_nested_without_end_is_turned_down() {
    let c = Client::new().await;
    let nested = format!("{}{}", "<A>".repeat(200_000), "</A>".repeat(200_000));
    for deep in [format!("<OFX>{nested}</OFX>"), nested] {
        let (_, answer) = c.raw("POST", "/import/look", deep.into_bytes()).await;
        assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "file_unknown" }));
    }
}

#[tokio::test]
async fn a_file_with_hundreds_of_accounts_is_turned_down() {
    let c = Client::new().await;
    let numbers: Vec<String> = (0..201).map(|n| n.to_string()).collect();
    let file = ofx(&numbers.iter().map(|n| (n.as_str(), KIOSK)).collect::<Vec<_>>());
    let (_, answer) = c.raw("POST", "/import?name=Neu", file.into_bytes()).await;
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "accounts_too_many" }));
}

#[tokio::test]
async fn a_statement_that_arrives_twice_makes_one_account() {
    let c = Client::stranger();
    let table = b"Datum;Name;Betrag\n03.12.2026;Kiosk;-5,00\n04.12.2026;Baker;-3,00\n";
    let mut accounts = vec![];
    for _ in 0..2 {
        let (_, _, answer) = c.asking("POST", "/import?name=Zweitkonto", &[("idempotency-key", "a")], table.to_vec()).await;
        accounts.push(serde_json::from_slice::<Value>(&answer).unwrap());
    }
    assert_eq!(accounts[0], accounts[1]);
    assert_eq!((c.state().await["accounts"].as_array().unwrap().len(), c.bookings().await.len()), (1, 2));
}

/// Lines of `day;name;amount` with whatever columns come after them.
fn csv(more: &str, lines: &[&str]) -> Vec<u8> {
    format!("Buchungstag;Name;Betrag{more}\n{}\n", lines.join("\n")).into_bytes()
}

#[tokio::test]
async fn an_older_statement_leaves_the_balance_of_today_alone() {
    let c = Client::new().await;
    c.import("Giro", &["15.10.2026;Lohn;2.000,00", "20.11.2026;Miete;-890,00"]).await;
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 100000)]);

    let c = Client::stranger();
    c.file("name=Hafenbank", &csv(";Saldo", &["22.12.2026;Kiosk;-5,00;500,00"])).await;
    let id = c.account("Hafenbank").await["id"].as_str().unwrap().to_owned();
    c.file(&format!("account={id}"), &csv(";Saldo", &["30.10.2026;Kiosk;-5,00;810,00", "31.10.2026;Kiosk;-10,00;800,00"])).await;
    assert_eq!(balances(&c).await, [("Hafenbank".to_owned(), 50000)]);
    c.file(&format!("account={id}"), &csv("", &["01.10.2026;Kiosk;-7,00"])).await;
    assert_eq!(balances(&c).await, [("Hafenbank".to_owned(), 50000)]);
}

#[tokio::test]
async fn an_old_closing_balance_does_not_replace_what_somebody_typed() {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Neu" })).await;
    for (name, day, expected) in [("Giro", "31.10.2026", 100000), ("Giro", "20.12.2026", 80000), ("Neu", "31.10.2026", 80000)] {
        let id = c.account(name).await["id"].as_str().unwrap().to_owned();
        c.file(&format!("account={id}"), &csv(";Saldo", &[&format!("{day};Kiosk;-10,00;800,00")])).await;
        assert_eq!(c.account(name).await["balance"], expected, "{name} {day}");
    }
}

#[tokio::test]
async fn statements_of_the_past_in_their_order_leave_what_somebody_typed() {
    let months = ["31.10.2026;Kiosk;-10,00;800,00", "30.11.2026;Kiosk;-20,00;780,00", "21.12.2026;Kiosk;-30,00;750,00"];
    let without = |line: &str| csv("", &[line.rsplit_once(';').unwrap().0]);

    let c = Client::new().await;
    let giro = format!("account={}", c.account("Giro").await["id"].as_str().unwrap());
    for month in months {
        c.file(&giro, &without(month)).await;
        assert_eq!(balances(&c).await, [("Giro".to_owned(), 100000)], "{month}");
    }

    let c = Client::new().await;
    let giro = format!("account={}", c.account("Giro").await["id"].as_str().unwrap());
    c.file(&giro, &without(months[0])).await;
    for (month, expected) in [(months[1], 100000), (months[2], 75000)] {
        c.file(&giro, &csv(";Saldo", &[month])).await;
        assert_eq!(balances(&c).await, [("Giro".to_owned(), expected)], "{month}");
    }
    c.file(&giro, &csv("", &["22.12.2026;Kiosk;-5,00"])).await;
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 74500)]);
}

#[tokio::test]
async fn a_newer_statement_moves_the_balance_on() {
    let c = Client::stranger();
    c.file("name=Giro", &csv("", &["01.12.2026;Lohn;100,00", "03.12.2026;Kiosk;-5,00"])).await;
    let id = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    // The last day of the first file may have gone on after it was saved.
    c.file(&format!("account={id}"), &csv("", &["03.12.2026;Kiosk;-5,00", "03.12.2026;Kino;-10,00", "04.12.2026;Kiosk;-1,00"])).await;
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 8400)]);
    c.file(&format!("account={id}"), &csv(";Saldo", &["05.12.2026;Kiosk;-1,00;300,00"])).await;
    assert_eq!(balances(&c).await, [("Giro".to_owned(), 30000)]);
}

#[tokio::test]
async fn another_account_number_never_ends_up_in_the_chosen_account() {
    let c = Client::stranger();
    let file = |iban: &str, name: &str| csv(";Auftragskonto", &[&format!("20.12.2026;{name};-5,00;{iban}")]);
    c.file("name=Hafenbank", &file("DE02120300000000202051", "Kiosk")).await;
    let id = c.account("Hafenbank").await["id"].as_str().unwrap().to_owned();
    let done = c.file(&format!("account={id}"), &file("DE89370400440532013000", "Tagesgeldzins")).await;
    assert_eq!(done["account"], c.account("Hafenbank 3000").await["id"]);
    assert_eq!(c.booking("Tagesgeldzins").await["account"], done["account"]);

    // An OFX file has the same account under its short number.
    let done = c.file(&format!("account={id}"), ofx(&[("0000202051", BAKER)]).as_bytes()).await;
    assert_eq!(done["account"], json!(id));

    // In France two more digits follow the number.
    c.file("name=Seinebank", &file("FR1420041010050500013M02606", "Kiosk")).await;
    let id = c.account("Seinebank").await["id"].as_str().unwrap().to_owned();
    let done = c.file(&format!("account={id}"), ofx(&[("0500013M026", BAKER)]).as_bytes()).await;
    assert_eq!(done["account"], json!(id));
}

#[tokio::test]
async fn umlauts_written_out_are_the_same_shop() {
    let c = Client::new().await;
    c.import("Giro", &["20.12.2026;Baeckerei Muellerstrasse;-38,66"]).await;
    let again = c.import("Giro", &["20.12.2026;Bäckerei Müllerstraße;-38,66"]).await;
    assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(1)));
}
