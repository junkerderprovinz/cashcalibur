//! Statements people download from their bank.

mod common;

use axum::http::StatusCode;
use common::{Client, Fake, named};
use serde_json::{Value, json};

fn ofx(accounts: &[(&str, &str)]) -> String {
    let list = accounts.iter().map(|(number, bookings)| {
        format!("<STMTTRNRS><TRNUID>1<STMTRS><CURDEF>EUR<BANKACCTFROM><BANKID>1<ACCTID>{number}<ACCTTYPE>CHECKING</BANKACCTFROM><BANKTRANLIST><DTSTART>20261201<DTEND>20261222{bookings}</BANKTRANLIST><LEDGERBAL><BALAMT>100.00<DTASOF>20261222</LEDGERBAL></STMTRS></STMTTRNRS>")
    });
    format!("OFXHEADER:100\n\n<OFX><BANKMSGSRSV1>{}</BANKMSGSRSV1></OFX>", list.collect::<String>())
}

const KIOSK: &str = "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261203<TRNAMT>-5.00<FITID>1<NAME>Kiosk</STMTTRN>";
const BAKER: &str = "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261204<TRNAMT>-3.00<FITID>1<NAME>Baker</STMTTRN>";

async fn look(c: &Client, query: &str, file: &[u8]) -> Value {
    let (_, answer) = c.raw("POST", &format!("/import/look?{query}"), file.to_vec()).await;
    serde_json::from_slice(&answer).unwrap()
}

/// Every booking as `day name amount`, the newest first.
async fn lines(c: &Client) -> Vec<String> {
    c.bookings().await.iter().map(|b| format!("{} {} {}", b["day"].as_str().unwrap(), b["name"].as_str().unwrap(), b["amount"])).collect()
}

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
async fn an_ing_file_has_lines_about_itself_above_the_table() {
    let c = Client::stranger();
    c.file("name=ING", include_bytes!("statements/ing.csv")).await;
    assert_eq!(lines(&c).await, ["2026-12-05 Kino am Ring -2300", "2026-12-01 Hausverwaltung -89000"]);
    assert_eq!(balances(&c).await, [("ING".to_owned(), 123456)]);
    assert_eq!(look(&c, "", include_bytes!("statements/ing.csv")).await["account"], c.account("ING").await["id"]);
}

#[tokio::test]
async fn a_comdirect_file_keeps_giro_and_card_apart() {
    let c = Client::stranger();
    let file = include_bytes!("statements/comdirect.csv");
    c.file("name=comdirect", file).await;
    assert_eq!(lines(&c).await, ["2026-12-03 Parkhaus 4 Muenchen 0815 -1200", "2026-12-01 Hausverwaltung -89000", "2026-11-30 Stadtwerke -8400"]);
    assert_eq!(balances(&c).await, [("comdirect".to_owned(), -97400), ("comdirect Visa-Karte (Kreditkarte)".to_owned(), -1200)]);

    let card = c.account("comdirect Visa-Karte (Kreditkarte)").await["id"].clone();
    c.act(json!({ "do": "patchAccount", "id": card, "name": "Visa" })).await;
    let giro = c.account("comdirect").await["id"].as_str().unwrap().to_owned();
    let again = c.file(&format!("account={giro}"), file).await;
    assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(3)));
    assert_eq!(balances(&c).await.len(), 2, "a new name does not hide where the card went");
}

#[tokio::test]
async fn a_transfer_inside_a_comdirect_text_is_recognised() {
    let c = Client::stranger();
    c.file("name=Sparen", b"IBAN;DE89370400440532013000\nDatum;Name;Betrag\n01.12.2026;Eingang;890,00\n").await;
    c.file("name=comdirect", include_bytes!("statements/comdirect.csv")).await;
    let (from, to) = (c.account("comdirect").await["id"].clone(), c.account("Sparen").await["id"].clone());
    let moved = c.booking("Hausverwaltung").await;
    assert_eq!((&moved["route"], &moved["purpose"]), (&json!([from, to]), &json!("Miete Ref. ABC123/1")));
}

#[tokio::test]
async fn a_sparkasse_file_over_all_accounts_fills_each_of_them() {
    let c = Client::stranger();
    c.file("name=Sparkasse", include_bytes!("statements/sparkasse.csv")).await;
    assert_eq!(balances(&c).await, [("Sparkasse".to_owned(), -91300), ("Sparkasse 6199".to_owned(), 10000)]);
    assert_eq!(lines(&c).await.len(), 3, "what is only announced does not count yet");
}

#[tokio::test]
async fn a_deutsche_bank_file_has_two_columns_for_money() {
    let c = Client::stranger();
    c.file("name=Deutsche%20Bank", include_bytes!("statements/deutsche-bank.csv")).await;
    assert_eq!(lines(&c).await, ["2026-12-03 Stadtwerke -8400", "2026-12-01 Muster GmbH 294000"]);
}

#[tokio::test]
async fn a_commerzbank_file_repeats_the_own_account_in_every_line() {
    let c = Client::stranger();
    let file = include_bytes!("statements/commerzbank.csv");
    c.file("name=Commerzbank", file).await;
    assert_eq!(lines(&c).await, ["2026-12-22 Stadtwerke Abschlag Dezember -8400", "2026-12-21 Kino am Ring Karten -2300"]);
    assert_eq!(look(&c, "", file).await["account"], c.account("Commerzbank").await["id"]);
}

#[tokio::test]
async fn an_announced_card_payment_waits_whoever_named_the_columns() {
    let file = include_bytes!("statements/dkb-card.csv");
    let unknown = String::from_utf8(file.to_vec()).unwrap().replace("Belegdatum", "Tag");
    for (columns, file) in [("", file.to_vec()), ("&columns=0,5,3,", unknown.into_bytes())] {
        let c = Client::stranger();
        c.file(&format!("name=Karte{columns}"), &file).await;
        assert_eq!(lines(&c).await, ["2026-12-20 Markthalle -1000"]);
    }
}

#[tokio::test]
async fn a_table_without_a_readable_line_leaves_no_account_behind() {
    let c = Client::stranger();
    for file in ["Datum;Name;Betrag\nirgendwann;Kiosk;-5,00\n", "Datum;Name;Betrag\n", ":20:START\n:25:123\n:61:unlesbar\n"] {
        for path in ["/import/look", "/import?name=Neu"] {
            let (_, answer) = c.raw("POST", path, file.into()).await;
            assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "file_empty" }), "{file}");
        }
    }
    assert_eq!(c.state().await["accounts"], json!([]));
}

#[tokio::test]
async fn a_look_says_how_many_lines_cannot_be_read() {
    let c = Client::stranger();
    let seen = look(&c, "", b"Datum;Name;Betrag\n01.12.2026;Kiosk;-5,00\n99.12.2026;Kino;-10,00\n02.12.2026;Bar;5 von 8 Euro\n;Summe;-15,00\n").await;
    assert_eq!((&seen["count"], &seen["skipped"]), (&json!(1), &json!(2)));
}

#[tokio::test]
async fn statements_that_only_have_bank_code_and_number_stay_apart() {
    let c = Client::stranger();
    let file = include_bytes!("statements/swift.sta");
    c.file("name=Hafenbank", file).await;
    assert_eq!(balances(&c).await, [("Hafenbank".to_owned(), 96134), ("Hafenbank 4321".to_owned(), 900000)]);
    assert_eq!(lines(&c).await, ["2026-12-22 Hafenbank 500", "2026-12-22 Dr. Maier Praxis -3866"]);
    assert_eq!(c.file("", file).await["known"], 2);
}

#[tokio::test]
async fn a_collective_order_is_booked_in_its_parts() {
    let c = Client::stranger();
    c.file("name=Sparen", b"IBAN;DE75512108001245126199\nDatum;Name;Betrag\n01.11.2026;Zinsen;1,00\n").await;
    let file = include_str!("statements/collective.xml");
    c.file("name=Giro", file.as_bytes()).await;
    let bookings = c.bookings().await;
    let [power, rent, moved] = ["Stadtwerke", "Hausverwaltung", "Mein Sparen"].map(|name| named(&json!(bookings), name));
    assert_eq!((&power["amount"], &rent["amount"], &moved["amount"]), (&json!(-10000), &json!(-89000), &json!(-10000)));
    assert!(moved["route"].is_array() && rent["route"].is_null() && power["route"].is_null());
    assert_eq!(c.file("", file.as_bytes()).await["known"], 3);

    let c = Client::stranger();
    c.file("name=Giro", file.replace(">890.00<", ">889.00<").as_bytes()).await;
    assert_eq!(lines(&c).await, ["2026-12-02 Sammelüberweisung -109000"], "parts that do not add up are left alone");
}

const FRANCS: &str = "<Cube><Cube currency='CHF' rate='0.8'/></Cube>";

#[tokio::test]
async fn a_foreign_statement_is_converted() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", FRANCS);
    let files: [&[u8]; 4] = [
        include_bytes!("statements/swiss.xml"),
        b"<OFX><STMTRS><CURDEF>CHF<BANKACCTFROM><ACCTID>4711</BANKACCTFROM><STMTTRN><DTPOSTED>20261202<TRNAMT>-100.00<NAME>Bergbahn</STMTTRN><LEDGERBAL><BALAMT>900.00<DTASOF>20261222</LEDGERBAL></STMTRS></OFX>",
        b":20:S\n:25:CH9300762011623852957\n:60F:C261201CHF1000,00\n:61:261202D100,00NMSC\n:86:Bergbahn\n:62F:C261222CHF900,00\n-\n",
        b"Datum;Name;Betrag;Saldo;W\xc3\xa4hrung\n02.12.2026;Bergbahn;-100,00;900,00;CHF\n",
    ];
    for file in files {
        let c = Client::with(&fake).begun().await;
        c.file("name=Schweiz", file).await;
        assert_eq!((&c.booking("Bergbahn").await["amount"], &c.account("Schweiz").await["balance"]), (&json!(-12500), &json!(112500)));
        let id = c.account("Schweiz").await["id"].as_str().unwrap().to_owned();
        assert_eq!(c.file(&format!("account={id}"), file).await["known"], 1);
    }
}

#[tokio::test]
async fn a_file_that_names_no_currency_has_that_of_its_account() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", FRANCS);
    let c = Client::with(&fake).begun().await;
    c.file("name=Schweiz", include_bytes!("statements/swiss.xml")).await;
    let id = c.account("Schweiz").await["id"].as_str().unwrap().to_owned();
    let again = c.file(&format!("account={id}"), b"Datum;Name;Betrag\n02.12.2026;Bergbahn;-100,00\n03.12.2026;Kiosk;-8,00\n").await;
    assert_eq!((&again["added"], &again["known"]), (&json!(1), &json!(1)));
    assert_eq!(c.booking("Kiosk").await["amount"], -1000);
}

#[tokio::test]
async fn a_currency_without_a_rate_is_turned_down() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", FRANCS);
    let c = Client::with(&fake).begun().await;
    let (_, answer) = c.raw("POST", "/import?name=Fern", b"Datum;Name;Betrag (XAU)\n02.12.2026;Basar;-1,00\n".to_vec()).await;
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "currency_unknown" }));
    assert_eq!(balances(&c).await.len(), 1);
}

#[tokio::test]
async fn the_first_statement_settles_the_currency() {
    let c = Client::stranger();
    c.file("name=Schweiz", include_bytes!("statements/swiss.xml")).await;
    assert_eq!((&c.state().await["currency"], balances(&c).await), (&json!("CHF"), vec![("Schweiz".to_owned(), 90000)]));
}

#[tokio::test]
async fn a_file_beyond_the_limit_is_called_too_large() {
    let c = Client::stranger();
    for path in ["/import/look", "/import?name=Neu"] {
        let (status, answer) = c.raw("POST", path, vec![b'a'; (20 << 20) + 1]).await;
        assert_eq!((status, serde_json::from_slice(&answer).unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "file_too_large" })));
    }
}

#[tokio::test]
async fn a_statement_brings_its_account_back_from_the_archive() {
    let c = Client::stranger();
    let file = include_bytes!("statements/ing.csv");
    c.file("name=Giro", file).await;
    c.act(json!({ "do": "patchAccount", "id": c.account("Giro").await["id"], "archived": true })).await;
    c.file("", file).await;
    assert_eq!(c.account("Giro").await["archived"], false);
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

const FRANC_LINE: &[u8] = b"Datum;Name;Betrag (CHF)\n02.12.2026;Bergbahn;-100,00\n";

async fn delete_all(c: &Client) {
    for account in c.state().await["accounts"].as_array().unwrap() {
        c.act(json!({ "do": "deleteAccount", "id": account["id"] })).await;
    }
}

#[tokio::test]
async fn amounts_that_outlive_the_accounts_keep_their_currency() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", FRANCS);
    let c = Client::with(&fake);
    c.act(json!({ "do": "addAccount", "name": "Giro", "balance": 0 })).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 1500, "day": 4, "from": "2026-12" } })).await;
    delete_all(&c).await;
    c.file("name=Schweiz", FRANC_LINE).await;
    assert_eq!((&c.state().await["currency"], &c.booking("Bergbahn").await["amount"]), (&json!("EUR"), &json!(-12500)));
}

#[tokio::test]
async fn whoever_deletes_everything_begins_in_euros_again() {
    let c = Client::stranger();
    c.file("name=Schweiz", FRANC_LINE).await;
    assert_eq!(c.state().await["currency"], "CHF");
    delete_all(&c).await;
    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 5000 })).await;
    assert_eq!(c.state().await["currency"], "EUR");
}

#[tokio::test]
async fn a_currency_that_is_none_is_turned_down_in_the_first_file_too() {
    let c = Client::stranger();
    let file = ofx(&[("4711", KIOSK)]).replace("<CURDEF>EUR", "<CURDEF>Quatsch");
    let (_, answer) = c.raw("POST", "/import?name=Giro", file.into_bytes()).await;
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "currency_unknown" }));
    c.file("name=Schweiz", include_bytes!("statements/swiss.xml")).await;
    assert_eq!(c.state().await["currency"], "CHF");
}

#[tokio::test]
async fn statements_whose_days_overlap_count_a_booking_once() {
    let c = Client::stranger();
    let (kiosk, baker) = (KIOSK.replace("<FITID>1", ""), BAKER.replace("<FITID>1", ""));
    let both = format!("{kiosk}{baker}");
    c.file("name=Giro", ofx(&[("4711", &kiosk), ("4711", &baker), ("4711", &both)]).as_bytes()).await;
    assert_eq!(lines(&c).await, ["2026-12-04 Baker -300", "2026-12-03 Kiosk -500"]);
}

#[tokio::test]
async fn many_bookings_of_one_day_and_amount_meet_by_their_payee() {
    let c = Client::stranger();
    let table = |name: &str, lines: usize| format!("Buchungstag;Name;Betrag\n{}", format!("20.12.2026;{name};-5,00\n").repeat(lines));
    c.file("name=Giro", table("Kiosk", 3000).as_bytes()).await;
    let query = format!("account={}", c.account("Giro").await["id"].as_str().unwrap());
    let done = c.file(&query, table("Baker", 3000).as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(3000), &json!(0)));
    let done = c.file(&query, format!("{}{}", table("Kiosk", 3001), table("Baker", 3000)).as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(1), &json!(6000)));
}

#[tokio::test]
async fn a_new_account_has_no_longer_name_than_any_other() {
    let c = Client::stranger();
    let file = ofx(&[("12344711", KIOSK), ("12340815", BAKER)]);
    let (_, answer) = c.raw("POST", &format!("/import?name={}", "a".repeat(201)), file.clone().into_bytes()).await;
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "text_too_long" }));
    assert_eq!(c.state().await["accounts"], json!([]));

    c.file(&format!("name={}", "a".repeat(200)), file.as_bytes()).await;
    let names: Vec<_> = balances(&c).await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["a".repeat(200), format!("{} 0815", "a".repeat(195))]);
}

#[tokio::test]
async fn a_day_nobody_can_mean_is_left_out_and_counted() {
    let c = Client::stranger();
    let file = b"Datum;Name;Betrag;Saldo\n0001-01-01;Unbekannt;-1,00;1,00\n01.12.2026;Kiosk;-5,00;95,00\n3000-01-01;Bar;-2,00;93,00\n";
    let seen = look(&c, "", file).await;
    assert_eq!((&seen["count"], &seen["from"], &seen["to"], &seen["skipped"]), (&json!(1), &json!("2026-12-01"), &json!("2026-12-01"), &json!(2)));
    c.file("name=Giro", file).await;
    assert_eq!(lines(&c).await, ["2026-12-01 Kiosk -500"]);

    let undated = ofx(&[("4711", &KIOSK.replace("20261203", "00010101"))]);
    assert_eq!(look(&c, "", undated.as_bytes()).await, json!({ "error": "file_empty" }));
    let mixed = ofx(&[("4711", &KIOSK.replace("20261203", "00010101")), ("0815", BAKER)]).replace("DTASOF>20261222", "DTASOF>00010101");
    c.file("name=Harbor", mixed.as_bytes()).await;
    assert_eq!(balances(&c).await, [("Giro".to_owned(), -500), ("Harbor".to_owned(), -300)]);
}
