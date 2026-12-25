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
