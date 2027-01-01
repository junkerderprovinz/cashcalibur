mod common;

use std::io::{Cursor, Write};

use axum::http::StatusCode;
use common::{Client, Fake, named};
use rusqlite::Connection;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use serde_json::{Value, json};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

async fn look(client: &Client, from: &str, choices: Value, file: &[u8]) -> Value {
    let (status, answer) = client.upload(&format!("/move-in/look?from={from}"), &[("choices", &choices.to_string())], file).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

async fn take(client: &Client, from: &str, choices: Value, file: &[u8]) -> Value {
    let (status, answer) = client.upload(&format!("/move-in?from={from}"), &[("choices", &choices.to_string())], file).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["result"].clone()
}

async fn refused(client: &Client, from: &str, file: &[u8]) -> Value {
    let (status, answer) = client.upload(&format!("/move-in?from={from}"), &[], file).await;
    assert!(status.is_client_error(), "{status} {answer}");
    answer["error"].clone()
}

/// Every booking as `day name amount category/sub`.
async fn lines(client: &Client) -> Vec<String> {
    let line = |b: &Value| {
        let place = [&b["category"], &b["sub"]].into_iter().filter_map(Value::as_str).collect::<Vec<_>>().join("/");
        format!("{} {} {} {place}", b["day"].as_str().unwrap(), b["name"].as_str().unwrap(), b["amount"]).trim_end().to_owned()
    };
    client.bookings().await.iter().map(line).collect()
}

/// The bookings in an order that does not hang on that of the file.
async fn sorted(client: &Client) -> Vec<String> {
    let mut lines = lines(client).await;
    lines.sort();
    lines
}

/// What the accounts hold, apart from the one that was here before.
async fn balances(client: &Client) -> Vec<String> {
    let state = client.state().await;
    let accounts = state["accounts"].as_array().unwrap().iter().filter(|a| a["name"] != "Giro");
    accounts.map(|a| format!("{} {}", a["name"].as_str().unwrap(), a["balance"])).collect()
}

/// A server where a euro is worth 1.25 dollars.
async fn with_dollars() -> (Fake, Client) {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    let client = Client::with(&fake).begun().await;
    (fake, client)
}

#[tokio::test]
async fn an_english_export_finds_the_way_back_into_the_same_places() {
    let client = Client::new().await;
    let giro = client.account("Giro").await["id"].clone();
    let rent = json!({ "do": "addBooking", "account": giro, "name": "Dach", "amount": -123_450, "day": "2026-12-03", "category": "Wohnen", "sub": "Miete" });
    client.act(rent).await;
    let (_, _, file) = client.asking("GET", "/export.csv", &[("accept-language", "en")], vec![]).await;

    let other = Client::new().await;
    let seen = look(&other, "tabelle", json!({}), &file).await;
    assert_eq!(seen["categories"], json!([{ "group": "Housing", "name": "Rent", "count": 1, "place": { "category": "Wohnen", "sub": "Miete" } }]));
    take(&other, "tabelle", json!({}), &file).await;
    assert_eq!(lines(&other).await, ["2026-12-03 Dach -123450 Wohnen/Miete"]);
}

const WALLET: &str = "account;category;currency;amount;ref_currency_amount;type;payment_type;note;date;transfer;payee;labels\n\
    Haushalt;Groceries;EUR;42.5;42.5;Expense;Cash;;2026-11-03 10:15:00;false;Markthalle;\n\
    Haushalt;Bar, cafe;EUR;3.2;3.2;Expense;Cash;Kuchen;2026-11-04 10:15:00;false;;\n\
    Haushalt;Wage, invoices;EUR;2100;2100;Income;Cash;;2026-11-30 10:15:00;false;Muster GmbH;\n\
    Haushalt;Transfer, withdraw;EUR;100;100;Expense;Cash;;2026-12-01 10:15:00;true;;\n\
    Sparschwein;Transfer, withdraw;EUR;100;100;Income;Cash;;2026-12-02 10:15:00;true;;\n";

#[tokio::test]
async fn a_look_shows_what_would_happen_and_keeps_nothing() {
    let client = Client::new().await;
    let before = client.state().await;
    let seen = look(&client, "wallet", json!({}), WALLET.as_bytes()).await;
    assert_eq!((&seen["count"], &seen["known"], &seen["from"], &seen["to"]), (&json!(5), &json!(0), &json!("2026-11-03"), &json!("2026-12-02")));
    assert_eq!(seen["accounts"], json!([{ "name": "Haushalt", "account": null, "count": 4 }, { "name": "Sparschwein", "account": null, "count": 1 }]));
    let categories = &seen["categories"];
    assert_eq!(categories.as_array().unwrap().len(), 3, "moves need no category: {categories}");
    assert_eq!(named(categories, "Wage, invoices")["place"], json!({ "category": "Einkommen" }));
    assert_eq!(named(categories, "Bar, cafe")["place"], Value::Null);
    assert_eq!(client.state().await, before);
}

#[tokio::test]
async fn the_choices_decide_where_things_go_and_twice_doubles_nothing() {
    let client = Client::new().await;
    let choices = json!({
        "places": [
            { "name": "Groceries", "place": { "category": "Lebensmittel", "sub": "Supermarkt" } },
            { "name": "Bar, cafe", "place": { "category": "Freizeit" } },
        ],
        "accounts": [{ "name": "Haushalt", "as": "Bargeld" }],
    });
    let done = take(&client, "wallet", choices.clone(), WALLET.as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(5), &json!(0)));
    let all = vec![
        "2026-12-02 Transfer, withdraw 10000 Umbuchung",
        "2026-12-01 Transfer, withdraw -10000 Umbuchung",
        "2026-11-30 Muster GmbH 210000 Einkommen",
        "2026-11-04 Kuchen -320 Freizeit",
        "2026-11-03 Markthalle -4250 Lebensmittel/Supermarkt",
    ];
    assert_eq!(lines(&client).await, all);
    let (cash, pig) = (client.account("Bargeld").await, client.account("Sparschwein").await);
    assert_eq!((&cash["balance"], &pig["balance"]), (&json!(195430), &json!(10000)));
    let bookings = client.bookings().await;
    for moved in &bookings[..2] {
        assert_eq!((&moved["route"], &moved["aside"]), (&json!([cash["id"], pig["id"]]), &json!(true)));
    }

    client.act(json!({ "do": "patchAccount", "id": pig["id"], "name": "Rücklage" })).await;
    let more = format!("{WALLET}Haushalt;Groceries;EUR;5;5;Expense;Cash;;2026-12-05 10:15:00;false;Markthalle;\n");
    assert_eq!(look(&client, "wallet", choices.clone(), more.as_bytes()).await["known"], 5);
    let done = take(&client, "wallet", choices, more.as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(1), &json!(5)));
    assert_eq!(client.account("Bargeld").await["balance"], 194930);
    assert_eq!(client.state().await["accounts"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn the_past_of_an_account_leaves_its_balance_alone() {
    let client = Client::new().await;
    client.import("Giro", &["01.12.2026;REWE Markt GmbH;-20,00"]).await;
    let before = client.account("Giro").await["balance"].clone();
    let file = "Tag;Name;Betrag;Konto\n30.11.2026;Kino;-10,00;Giro\n01.12.2026;Rewe;-20,00;Giro\n";
    let done = take(&client, "tabelle", json!({}), file.as_bytes()).await;
    // The bank's name for the shop differs, day and amount do not.
    assert_eq!((&done["added"], &done["known"]), (&json!(1), &json!(1)));
    assert_eq!(client.account("Giro").await["balance"], before);
    take(&client, "tabelle", json!({}), "Tag;Name;Betrag;Konto\n23.12.2026;Kino;-10,00;Giro\n".as_bytes()).await;
    assert_eq!(client.account("Giro").await["balance"], before.as_i64().unwrap() - 1000);
}

#[tokio::test]
async fn a_booking_entered_by_hand_is_not_taken_twice() {
    let client = Client::new().await;
    let giro = client.account("Giro").await["id"].clone();
    client
        .act(json!({ "do": "addBooking", "account": giro, "name": "Kino", "amount": -1000, "category": "Freizeit", "note": "mit Kim", "day": "2026-12-01" }))
        .await;
    let before = client.account("Giro").await["balance"].clone();
    let file = "Tag;Name;Betrag;Konto;Notiz\n01.12.2026;Kino am Ring;-10,00;Giro;Karten\n";
    take(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!(lines(&client).await, ["2026-12-01 Kino am Ring -1000 Freizeit"]);
    assert_eq!((&client.booking("Kino am Ring").await["note"], &client.account("Giro").await["balance"]), (&json!("mit Kim"), &before));
}

#[tokio::test]
async fn finanzguru_writes_excel() {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let head = [
        "Buchungstag",
        "Referenzkonto",
        "Name Referenzkonto",
        "Betrag",
        "Kontostand",
        "Waehrung",
        "Beguenstigter/Auftraggeber",
        "IBAN Beguenstigter/Auftraggeber",
        "Verwendungszweck",
        "Analyse-Hauptkategorie",
        "Analyse-Unterkategorie",
        "Analyse-Umbuchung",
        "Buchungs-ID",
        "Split-Typ",
    ];
    for (i, name) in head.iter().enumerate() {
        sheet.write_string(0, i as u16, *name).unwrap();
    }
    let giro = ("DE02120300000000202051", "Girokonto");
    let save = ("DE89370400440532013000", "Tagesgeld");
    let rows = [
        (20, giro, -30.5, 969.5, "Markthalle", "", "Lebenshaltung", "Lebensmittel", "nein", "a4", ""),
        (18, giro, -100.0, 1000.0, "Alex Beispiel", save.0, "Sparen", "Tagesgeld", "ja", "a3", ""),
        (18, save, 100.0, 600.0, "Alex Beispiel", giro.0, "Sparen", "Tagesgeld", "ja", "b1", ""),
        (17, giro, -25.0, 1100.0, "Versand", "", "Shopping", "", "nein", "a2", "Original"),
        (17, giro, -20.0, 1100.0, "Versand", "", "Shopping", "Kleidung", "nein", "a2-1", "Teilbuchung"),
        (17, giro, -5.0, 1100.0, "Versand", "", "Lebenshaltung", "Lebensmittel", "nein", "a2-2", "Restbetrag"),
    ];
    let date = Format::new().set_num_format("dd.mm.yyyy");
    for (i, (day, (iban, name), amount, balance, payee, other, main, sub, moved, id, split)) in rows.into_iter().enumerate() {
        let r = i as u32 + 1;
        sheet.write_with_format(r, 0, ExcelDateTime::from_ymd(2026, 12, day).unwrap(), &date).unwrap();
        sheet.write_number(r, 3, amount).unwrap();
        sheet.write_number(r, 4, balance).unwrap();
        for (c, text) in [(1, iban), (2, name), (5, "EUR"), (6, payee), (7, other), (8, ""), (9, main), (10, sub), (11, moved), (12, id), (13, split)] {
            sheet.write_string(r, c, text).unwrap();
        }
    }
    let file = book.save_to_buffer().unwrap();

    let client = Client::new().await;
    let seen = look(&client, "finanzguru", json!({}), &file).await;
    assert_eq!(seen["categories"][0], json!({ "group": "Lebenshaltung", "name": "Lebensmittel", "count": 2, "place": { "category": "Lebensmittel" } }));
    assert_eq!(take(&client, "finanzguru", json!({}), &file).await["added"], 5);
    assert_eq!(
        lines(&client).await,
        [
            "2026-12-20 Markthalle -3050 Lebensmittel",
            "2026-12-18 Alex Beispiel 10000 Umbuchung",
            "2026-12-18 Alex Beispiel -10000 Umbuchung",
            "2026-12-17 Versand -500 Lebensmittel",
            "2026-12-17 Versand -2000",
        ]
    );
    let (giro, save) = (client.account("Girokonto").await, client.account("Tagesgeld").await);
    assert_eq!((&giro["balance"], &save["balance"]), (&json!(96950), &json!(60000)));
    assert_eq!(client.bookings().await[1]["route"], json!([giro["id"], save["id"]]));
    assert_eq!(take(&client, "finanzguru", json!({}), &file).await["added"], 0);
    assert_eq!(client.account("Girokonto").await["balance"], 96950);
}

#[tokio::test]
async fn ynab_has_two_columns_for_money_and_names_transfers() {
    let file = "\u{feff}\"Account\",\"Flag\",\"Date\",\"Payee\",\"Category Group/Category\",\"Category Group\",\"Category\",\"Memo\",\"Outflow\",\"Inflow\",\"Cleared\"\n\
        \"Checking\",\"\",\"11/01/2026\",\"Starting Balance\",\"Inflow: Ready to Assign\",\"Inflow\",\"Ready to Assign\",\"\",€0.00,€500.00,\"Cleared\"\n\
        \"Checking\",\"\",\"11/02/2026\",\"Markthalle\",\"Bills: Supermarkt\",\"Bills\",\"Supermarkt\",\"Wocheneinkauf\",€1,000.25,€0.00,\"Cleared\"\n"
        .replace("€1,000.25", "\"€1,000.25\"")
        + "\"Checking\",\"\",\"11/13/2026\",\"Transfer : Savings\",\"\",\"\",\"\",\"\",€50.00,€0.00,\"Cleared\"\n\
           \"Savings\",\"\",\"11/13/2026\",\"Transfer : Checking\",\"\",\"\",\"\",\"\",€0.00,€50.00,\"Cleared\"\n";
    let client = Client::new().await;
    take(&client, "ynab", json!({}), file.as_bytes()).await;
    assert_eq!(
        lines(&client).await,
        ["2026-11-13 Checking 5000 Umbuchung", "2026-11-13 Savings -5000 Umbuchung", "2026-11-02 Markthalle -100025 Lebensmittel/Supermarkt"]
    );
    assert_eq!(client.booking("Markthalle").await["note"], "Wocheneinkauf");
    let (checking, savings) = (client.account("Checking").await, client.account("Savings").await);
    assert_eq!((&checking["balance"], &savings["balance"]), (&json!(-55025), &json!(5000)));
    assert_eq!(client.booking("Checking").await["route"], json!([checking["id"], savings["id"]]));
}

#[tokio::test]
async fn moneymoney_does_not_say_whose_account_it_is() {
    let file = "Datum;Wertstellung;Kategorie;Name;Verwendungszweck;Konto;Bank;Betrag;Währung;Notiz\n\
        02.12.26;02.12.26;Leben\\Bäcker;Bäckerei Korn;Brot;DE89370400440532013000;COBADEFFXXX;-1.004,20;EUR;lecker\n";
    let client = Client::new().await;
    let seen = look(&client, "moneymoney", json!({}), file.as_bytes()).await;
    assert_eq!(seen["accounts"], json!([{ "name": "", "account": null, "count": 1 }]));
    assert_eq!(seen["categories"][0], json!({ "group": "Leben", "name": "Bäcker", "count": 1, "place": { "category": "Lebensmittel", "sub": "Bäcker" } }));
    let giro = client.account("Giro").await["id"].clone();
    take(&client, "moneymoney", json!({ "accounts": [{ "name": "", "to": giro }] }), file.as_bytes()).await;
    assert_eq!(lines(&client).await, ["2026-12-02 Bäckerei Korn -100420 Lebensmittel/Bäcker"]);
    assert_eq!(client.booking("Bäckerei Korn").await["account"], giro);
    assert_eq!(client.account("Giro").await["balance"], 100000);

    let other = Client::new().await;
    take(&other, "moneymoney", json!({}), file.as_bytes()).await;
    other.account("MoneyMoney").await;
}

#[tokio::test]
async fn outbank_monarch_and_securo() {
    for (from, file, expected) in [
        (
            "outbank",
            "#;Account;Date;Value Date;Amount;Currency;Name;Number;Bank;Reason;Category;Subcategory;Tags;Note\n\
             1;DE02120300000000202051;11/28/26;11/28/26;-44,98;EUR;Kino am Ring;;;Karten;Freizeit;Kino;;\n",
            "2026-11-28 Kino am Ring -4498 Freizeit/Kino",
        ),
        (
            "monarch",
            "\"Date\",\"Merchant\",\"Category\",\"Account\",\"Original Statement\",\"Notes\",\"Amount\",\"Tags\"\n\
             2026-11-28,Kino am Ring,Kino,Checking,KINO 123,,-44.98,\n",
            "2026-11-28 Kino am Ring -4498 Freizeit/Kino",
        ),
        (
            "securo",
            "\u{feff}date,description,amount,type,currency,category,account,payee,payee_name,notes,status\n\
             2026-11-28,'=Karten,44.98,debit,EUR,Kino,Giro 2,,Kino am Ring,,posted\n",
            "2026-11-28 Kino am Ring -4498 Freizeit/Kino",
        ),
    ] {
        let client = Client::new().await;
        assert_eq!(take(&client, from, json!({}), file.as_bytes()).await["added"], 1, "{from}");
        assert_eq!(lines(&client).await, [expected], "{from}");
        assert_eq!(take(&client, from, json!({}), file.as_bytes()).await["known"], 1, "{from}");
    }
}

#[tokio::test]
async fn firefly_has_both_sides_of_a_transfer_in_one_line() {
    let file = "user_id,journal_id,type,currency_code,amount,description,date,source_name,source_iban,source_type,destination_name,destination_iban,destination_type,category,notes\n\
        1,1,Opening balance,EUR,500.000000000000,Start,2026-10-01T00:00:00+02:00,Initial,,Initial balance account,Checking,,Asset account,,\n\
        1,2,Withdrawal,EUR,-12.340000000000,Brot,2026-11-02T00:00:00+01:00,Checking,,Asset account,Bäckerei Korn,,Expense account,Bäcker,frisch\n\
        1,3,Transfer,EUR,50.000000000000,Sparen,2026-11-03T00:00:00+01:00,Checking,,Asset account,Savings,,Asset account,,\n\
        1,4,Deposit,EUR,2000.000000000000,Lohn,2026-11-30T00:00:00+01:00,Muster GmbH,,Revenue account,Checking,,Asset account,Gehalt,\n";
    let client = Client::new().await;
    take(&client, "firefly", json!({}), file.as_bytes()).await;
    assert_eq!(
        lines(&client).await,
        [
            "2026-11-30 Muster GmbH 200000 Einkommen/Gehalt",
            "2026-11-03 Checking 5000 Umbuchung",
            "2026-11-03 Savings -5000 Umbuchung",
            "2026-11-02 Bäckerei Korn -1234 Lebensmittel/Bäcker",
        ]
    );
    assert_eq!(client.account("Checking").await["balance"], 243766);
    assert_eq!(take(&client, "firefly", json!({}), file.as_bytes()).await["known"], 4);
}

#[tokio::test]
async fn a_table_without_known_columns_asks_for_them() {
    let client = Client::new().await;
    let file = "03.12.2026;Bio-Eck;5,20;x\n04.12.2026;Bio-Eck;-6,20;y\n";
    let seen = look(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!(seen["unclear"], json!({ "columns": ["03.12.2026", "Bio-Eck", "5,20", "x"], "sample": [["04.12.2026", "Bio-Eck", "-6,20", "y"]] }));
    assert_eq!(refused(&client, "tabelle", file.as_bytes()).await, "columns_unknown");
    let choices = json!({ "columns": { "day": 0, "name": 1, "amount": 2, "category": 3 } });
    let seen = look(&client, "tabelle", choices.clone(), file.as_bytes()).await;
    assert_eq!((&seen["count"], seen["categories"].as_array().unwrap().len()), (&json!(2), 2));
    assert_eq!(take(&client, "tabelle", choices, file.as_bytes()).await["added"], 2);
}

#[tokio::test]
async fn what_is_no_such_file_is_turned_down() {
    let client = Client::new().await;
    assert_eq!(refused(&client, "ynab", WALLET.as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "wallet", b"PK\x03\x04nothing").await, "file_unknown");
    assert_eq!(refused(&client, "wallet", WALLET.lines().next().unwrap().as_bytes()).await, "file_empty");
    assert_eq!(refused(&client, "elsewhere", WALLET.as_bytes()).await, "app_unknown");
    let mixed = WALLET.replacen(";EUR;3.2", ";USD;3.2", 1);
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    assert_eq!(refused(&Client::with(&fake).begun().await, "wallet", mixed.as_bytes()).await, "currency_mixed");
}

#[tokio::test]
async fn foreign_money_is_converted() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    let client = Client::with(&fake).begun().await;
    let file = "Date;Name;Amount;Account;Currency\n2026-12-03;Diner;-12.50;Travel;USD\n";
    take(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!(client.booking("Diner").await["amount"], -1000);
    assert_eq!(client.account("Travel").await["balance"], -1000);
    assert_eq!(take(&client, "tabelle", json!({}), file.as_bytes()).await["known"], 1);
}

#[tokio::test]
async fn somebody_invited_moves_into_what_they_see() {
    let client = Client::new().await.locked("ein langes Wort").await;
    let giro = client.account("Giro").await["id"].clone();
    client.act(json!({ "do": "addAccount", "name": "Haushalt" })).await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [giro] })).await["code"].clone();
    let partner = client.accept(&code, "ein anderes Wort").await;
    let file = "Tag;Name;Betrag\n30.11.2026;Kino;-10,00\n";
    assert_eq!(look(&partner, "tabelle", json!({}), file.as_bytes()).await["accounts"][0]["account"], Value::Null);
    take(&partner, "tabelle", json!({ "accounts": [{ "name": "", "to": giro }] }), file.as_bytes()).await;
    assert_eq!(client.booking("Kino").await["account"], giro);

    take(&partner, "wallet", json!({}), WALLET.as_bytes()).await;
    let theirs = partner.state().await["accounts"].as_array().unwrap().iter().filter(|a| a["holder"] == "2").count();
    assert!(theirs > 0);
    assert_eq!(client.state().await["accounts"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_table_of_absurd_size_is_turned_down() {
    let client = Client::new().await;
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write(0, 0, "Datum").unwrap();
    sheet.write(1_048_575, 16_383, "Ende").unwrap();
    assert_eq!(refused(&client, "tabelle", &book.save_to_buffer().unwrap()).await, "file_too_large");
}

/// A table as LibreOffice packs it.
fn ods(rows: &str) -> Vec<u8> {
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="Tabelle1"><table:table-column table:number-columns-repeated="4"/>{rows}</table:table><table:table table:name="Tabelle2"><table:table-row><table:table-cell office:value-type="string"><text:p>Nichts</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#
    );
    zipped(&[("mimetype", b"application/vnd.oasis.opendocument.spreadsheet"), ("content.xml", content.as_bytes())])
}

fn ods_row(cells: &[&str]) -> String {
    let cells = cells.iter().map(|c| format!(r#"<table:table-cell office:value-type="string"><text:p>{c}</text:p></table:table-cell>"#));
    format!("<table:table-row>{}</table:table-row>", cells.collect::<String>())
}

#[tokio::test]
async fn a_table_from_libreoffice_brings_its_first_sheet() {
    let file = ods(&[
        &ods_row(&["Haushalt"]),
        r#"<table:table-row table:number-rows-repeated="2"><table:table-cell table:number-columns-repeated="5"/></table:table-row>"#,
        &ods_row(&["Datum", "Name", "Kategorie", "Notiz", "Betrag"]),
        r#"<table:table-row><table:table-cell office:value-type="date" office:date-value="2026-12-01"><office:annotation><text:p>Am Abend</text:p></office:annotation><text:p>01.12.26</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Kaffee &amp;<text:s text:c="2"/><text:span>Kuchen</text:span></text:p></table:table-cell><table:table-cell table:number-columns-repeated="2"/><table:table-cell office:value-type="currency" office:currency="EUR" office:value="-4.5"><text:p>-4,50 €</text:p></table:table-cell><table:table-cell table:number-columns-repeated="16379"/></table:table-row>"#,
        r#"<table:table-row table:number-rows-repeated="2"><table:table-cell office:value-type="date" office:date-value="2026-12-02T08:30:00"><text:p>02.12.26</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Bus</text:p></table:table-cell><table:table-cell/><table:covered-table-cell/><table:table-cell office:value-type="float" office:value="-3"><text:p>-3</text:p></table:table-cell></table:table-row>"#,
        r#"<table:table-row table:number-rows-repeated="1048569"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>"#,
    ]
    .concat());
    let client = Client::new().await;
    take(&client, "tabelle", json!({}), &file).await;
    assert_eq!(lines(&client).await, ["2026-12-02 Bus -300", "2026-12-02 Bus -300", "2026-12-01 Kaffee & Kuchen -450"]);
}

#[tokio::test]
async fn a_table_from_libreoffice_that_repeats_itself_without_end_is_turned_down() {
    let client = Client::new().await;
    let cell = |times: &str, text: &str| format!(r#"<table:table-cell {times} office:value-type="string"><text:p>{text}</text:p></table:table-cell>"#);
    let far = r#"table:number-columns-repeated="4000000000""#;
    let long = "a".repeat(1 << 20);
    for rows in [
        format!("<table:table-row>{}</table:table-row>", cell(far, "Datum")),
        format!("<table:table-row><table:table-cell {far}/>{}</table:table-row>", cell("", "Datum")),
        format!(r#"<table:table-row table:number-rows-repeated="4000000000">{}</table:table-row>"#, cell("", "Datum")),
        format!(r#"<table:table-row table:number-rows-repeated="4000000000"><table:table-cell/></table:table-row>{}"#, ods_row(&["Datum"])),
        format!("<table:table-row>{}</table:table-row>", cell(r#"table:number-columns-repeated="1000""#, &long)),
        format!(r#"<table:table-row table:number-rows-repeated="1000">{}</table:table-row>"#, cell("", &long)),
    ] {
        assert_eq!(refused(&client, "tabelle", &ods(&rows)).await, "file_too_large");
    }
}

#[tokio::test]
async fn a_text_from_libreoffice_is_no_table() {
    let file = zipped(&[("content.xml", b"<office:document-content><office:body><office:text/></office:body></office:document-content>")]);
    assert_eq!(refused(&Client::new().await, "tabelle", &file).await, "file_unknown");
}

#[tokio::test]
async fn hundreds_of_accounts_at_once_are_turned_down() {
    let (head, _) = WALLET.split_once('\n').unwrap();
    let rows: String = (0..201).map(|n| format!("Konto {n};Groceries;EUR;1;1;Expense;Cash;;2026-11-03 10:15:00;false;Kiosk;\n")).collect();
    assert_eq!(refused(&Client::new().await, "wallet", format!("{head}\n{rows}").as_bytes()).await, "accounts_too_many");
}

#[tokio::test]
async fn moving_into_an_archived_account_brings_it_back() {
    let client = Client::new().await;
    let id = client.account("Giro").await["id"].clone();
    client.act(json!({ "do": "patchAccount", "id": id, "archived": true })).await;
    let file = "Tag;Name;Betrag;Konto\n30.11.2026;Kino;-10,00;Giro\n";
    look(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!(client.account("Giro").await["archived"], true);
    take(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!(client.account("Giro").await["archived"], false);
}

#[tokio::test]
async fn a_dash_in_place_of_the_cents_is_no_sign() {
    let client = Client::new().await;
    take(&client, "tabelle", json!({}), "Tag;Name;Betrag;Konto\n02.12.2026;Lohn;2.000,- €;Giro\n".as_bytes()).await;
    assert_eq!(client.booking("Lohn").await["amount"], 200000);
}

#[tokio::test]
async fn a_move_that_arrives_twice_says_the_same_twice() {
    let client = Client::new().await;
    let mut said = vec![];
    for _ in 0..2 {
        let headers = [("content-type", common::FORM), ("idempotency-key", "a")];
        let (_, _, answer) = client.asking("POST", "/move-in?from=wallet", &headers, common::form(&[], WALLET.as_bytes())).await;
        said.push(serde_json::from_slice::<Value>(&answer).unwrap()["result"].clone());
    }
    assert_eq!((&said[0], &said[0]["added"]), (&said[1], &json!(5)));
    assert_eq!(client.bookings().await.len(), 5);
}

async fn table(client: &Client, text: &str) -> Value {
    take(client, "tabelle", json!({}), text.as_bytes()).await
}

#[tokio::test]
async fn a_balance_kept_by_hand_stays_when_the_file_has_another_day() {
    for day in ["28.11.2026", "01.12.2026", "03.12.2026"] {
        let client = Client::new().await;
        let giro = client.account("Giro").await["id"].clone();
        client.act(json!({ "do": "addBooking", "account": giro, "name": "Kino", "amount": -1000, "category": "Freizeit", "day": "2026-12-01" })).await;
        table(&client, &format!("Tag;Name;Betrag;Konto\n{day};Kino;-10,00;Giro\n20.11.2026;Markt;-5,00;Giro\n")).await;
        assert_eq!((&client.account("Giro").await["balance"], client.bookings().await.len()), (&json!(99000), 2), "{day}");
    }
}

#[tokio::test]
async fn a_category_given_by_hand_stays_when_the_file_has_another() {
    let client = Client::new().await;
    let giro = client.account("Giro").await["id"].clone();
    let add =
        |name: &str, amount: i64| json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "category": "Freizeit", "day": "2026-12-01" });
    client.act(add("Kino", -1000)).await;
    client.act(add("Tierpark", -2000)).await;
    let mut unsorted = add("Peters", -3000);
    unsorted.as_object_mut().unwrap().remove("category");
    client.act(unsorted).await;
    table(
        &client,
        "Tag;Name;Betrag;Konto;Kategorie\n01.12.2026;Kino;-10,00;Giro;Xyz\n01.12.2026;Tierpark;-20,00;Giro;Miete\n01.12.2026;Peters;-30,00;Giro;Miete\n",
    )
    .await;
    let place = async |name: &str| client.booking(name).await["category"].clone();
    assert_eq!((place("Kino").await, place("Tierpark").await, place("Peters").await), (json!("Freizeit"), json!("Freizeit"), json!("Wohnen")));
}

#[tokio::test]
async fn an_account_with_nothing_but_a_starting_balance_comes_along() {
    let head = "Account,Date,Payee,Category Group,Category,Memo,Outflow,Inflow\n";
    let savings = "Savings,11/01/2026,Starting Balance,Inflow,Ready to Assign,,0.00,\"7,000.00\"\n";
    let checking = "Checking,11/01/2026,Starting Balance,Inflow,Ready to Assign,,0.00,\"1,000.00\"\nChecking,11/02/2026,Kiosk,,,,5.00,0.00\n";
    let client = Client::new().await;
    let file = format!("{head}{savings}{checking}");
    let seen = look(&client, "ynab", json!({}), file.as_bytes()).await;
    assert_eq!(seen["accounts"], json!([{ "name": "Checking", "account": null, "count": 1 }, { "name": "Savings", "account": null, "count": 0 }]));
    let done = take(&client, "ynab", json!({}), file.as_bytes()).await;
    assert_eq!((&done["added"], done["accounts"].as_array().unwrap().len()), (&json!(1), 2));
    assert_eq!((&client.account("Savings").await["balance"], &client.account("Checking").await["balance"]), (&json!(700000), &json!(99500)));
    take(&client, "ynab", json!({}), file.as_bytes()).await;
    assert_eq!(client.account("Savings").await["balance"], 700000);

    let client = Client::new().await;
    let seen = look(&client, "ynab", json!({}), format!("{head}{savings}").as_bytes()).await;
    assert_eq!((&seen["count"], &seen["from"]), (&json!(0), &Value::Null));
    take(&client, "ynab", json!({}), format!("{head}{savings}").as_bytes()).await;
    assert_eq!(client.account("Savings").await["balance"], 700000);
}

#[tokio::test]
async fn an_opening_balance_in_firefly_brings_its_currency() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    let client = Client::with(&fake).begun().await;
    let file = "journal_id,type,currency_code,amount,description,date,source_name,source_type,destination_name,destination_type\n\
        1,Opening balance,USD,500.00,Start,2026-10-01,Initial,Initial balance account,Travel,Asset account\n";
    take(&client, "firefly", json!({}), file.as_bytes()).await;
    assert_eq!(client.account("Travel").await["balance"], 40000);
}

#[tokio::test]
async fn a_currency_is_known_by_its_sign_or_turned_down() {
    let file = |currency: &str| format!("Konto;Datum;Name;Betrag;Währung\nKasse;01.12.2026;Kiosk;-5,00;{currency}\n");
    for written in ["€", "eur", "Euro", "EUR"] {
        let client = Client::stranger();
        table(&client, &file(written)).await;
        assert_eq!(client.state().await["currency"], "EUR", "{written}");
    }
    let client = Client::stranger();
    table(&client, &file("$")).await;
    assert_eq!(client.state().await["currency"], "USD");
    let client = Client::stranger();
    assert_eq!(refused(&client, "tabelle", file("Taler").as_bytes()).await, "currency_unknown");
    assert_eq!(client.state().await["accounts"], json!([]));
}

#[tokio::test]
async fn days_are_read_one_by_one() {
    let days = async |lines: &[&str]| {
        let client = Client::new().await;
        let lines: String = lines.iter().map(|day| format!("{day};Kiosk;-5,00\n")).collect();
        table(&client, &format!("Datum;Name;Betrag\n{lines}")).await;
        let mut days: Vec<_> = client.bookings().await.iter().map(|b| b["day"].as_str().unwrap().to_owned()).collect();
        days.sort();
        days
    };
    assert_eq!(days(&["03.11.26", "05.12.2026", "2026-12-04"]).await, ["2026-11-03", "2026-12-04", "2026-12-05"]);
    assert_eq!(days(&["03/11/2026", "04/12/2026", "31/11/2026"]).await, ["2026-11-03", "2026-12-04"]);
    assert_eq!(days(&["11/03/2026", "11/14/26"]).await, ["2026-11-03", "2026-11-14"]);
}

#[tokio::test]
async fn a_table_without_a_single_readable_day_is_turned_down() {
    let file = "Datum;Name;Betrag\nHeiligabend;Kiosk;-5,00\n";
    assert_eq!(refused(&Client::new().await, "tabelle", file.as_bytes()).await, "days_unclear");
}

#[tokio::test]
async fn an_impossible_day_does_not_turn_the_american_order_around() {
    let row = |day: &str| format!("Checking,{day},Kiosk,,,,5.00,0.00\n");
    let file = format!("Account,Date,Payee,Category Group,Category,Memo,Outflow,Inflow\n{}{}{}", row("03/11/2026"), row("04/12/2026"), row("31/11/2026"));
    let client = Client::new().await;
    take(&client, "ynab", json!({}), file.as_bytes()).await;
    assert_eq!(lines(&client).await, ["2026-04-12 Kiosk -500", "2026-03-11 Kiosk -500"]);
}

#[tokio::test]
async fn excel_may_mix_real_days_with_typed_ones() {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let date = Format::new().set_num_format("dd.mm.yyyy");
    for (i, name) in ["Datum", "Name", "Betrag"].into_iter().enumerate() {
        sheet.write_string(0, i as u16, name).unwrap();
    }
    for (row, day) in [(1, 1), (2, 2)] {
        sheet.write_with_format(row, 0, ExcelDateTime::from_ymd(2026, 12, day).unwrap(), &date).unwrap();
    }
    sheet.write_string(3, 0, "03.12.2026").unwrap();
    sheet.write_string(4, 0, "irgendwann").unwrap();
    for row in 1..5 {
        sheet.write_string(row, 1, "Kiosk").unwrap();
        sheet.write_number(row, 2, -12.5).unwrap();
    }
    sheet.write_string(3, 2, "-1.200 €").unwrap();
    let file = book.save_to_buffer().unwrap();
    let client = Client::new().await;
    let seen = look(&client, "tabelle", json!({}), &file).await;
    assert_eq!((&seen["count"], &seen["undated"]), (&json!(3), &json!(1)));
    take(&client, "tabelle", json!({}), &file).await;
    assert_eq!(client.bookings().await[0]["amount"], -120000);
}

const MONEYMONEY: &str = "Datum;Wertstellung;Kategorie;Name;Verwendungszweck;Konto;Bank;Betrag;Währung;Notiz\n";

#[tokio::test]
async fn a_file_without_an_account_finds_the_one_that_has_its_bookings() {
    let client = Client::new().await;
    client.import("Giro", &["01.12.2026;KIOSK AM TOR 4711;-2,00", "02.12.2026;EDEKA SAGT DANKE;-50,00", "04.12.2026;Kino;-12,00"]).await;
    let row = |day: &str, name: &str, amount: &str| format!("{day}.12.26;{day}.12.26;;{name};;;;{amount};EUR;\n");
    let file = format!("{MONEYMONEY}{}{}{}", row("01", "Kiosk", "-2,00"), row("02", "Edeka", "-50,00"), row("03", "Markt", "-7,00"));
    let seen = look(&client, "moneymoney", json!({}), file.as_bytes()).await;
    assert_eq!((&seen["accounts"][0]["account"], &seen["known"]), (&client.account("Giro").await["id"], &json!(2)));
    assert_eq!(take(&client, "moneymoney", json!({}), file.as_bytes()).await["added"], 1);
    assert_eq!((client.bookings().await.len(), &client.account("Giro").await["balance"]), (4, &json!(100000)));
}

#[tokio::test]
async fn two_files_without_an_account_stay_apart_unless_they_overlap() {
    let client = Client::new().await;
    let first = format!("{MONEYMONEY}03.12.26;03.12.26;;Kiosk;;;;-5,00;EUR;\n");
    let second = format!("{MONEYMONEY}03.12.26;03.12.26;;Spende;;;;-5,00;EUR;\n04.12.26;04.12.26;;Zins;;;;1,00;EUR;\n");
    take(&client, "moneymoney", json!({}), first.as_bytes()).await;
    let done = take(&client, "moneymoney", json!({}), second.as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(2), &json!(0)));
    assert_eq!(done["accounts"], json!([client.account("MoneyMoney 2").await["id"]]));
    let more = format!("{second}05.12.26;05.12.26;;Zins;;;;1,00;EUR;\n");
    let done = take(&client, "moneymoney", json!({}), more.as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(1), &json!(2)));
}

#[tokio::test]
async fn a_file_without_an_account_goes_where_the_user_says() {
    let client = Client::new().await;
    client.import("Giro", &["03.12.2026;KIOSK AM TOR 4711;-5,00"]).await;
    let giro = client.account("Giro").await["id"].clone();
    let one = format!("{MONEYMONEY}03.12.26;03.12.26;;Kiosk;;;;-5,00;EUR;\n");
    let here = json!({ "accounts": [{ "name": "", "to": giro }] });
    let new = json!({ "accounts": [{ "name": "" }] });
    assert_eq!(look(&client, "moneymoney", here.clone(), one.as_bytes()).await["known"], 1);
    let seen = look(&client, "moneymoney", new.clone(), one.as_bytes()).await;
    assert_eq!((&seen["accounts"][0]["account"], &seen["known"]), (&Value::Null, &json!(0)));

    take(&client, "moneymoney", here, one.as_bytes()).await;
    assert_eq!(client.bookings().await.len(), 1);
    take(&client, "moneymoney", new, format!("{MONEYMONEY}05.12.26;05.12.26;;Zins;;;;1,00;EUR;\n").as_bytes()).await;
    assert_ne!(client.booking("Zins").await["account"], giro);
}

#[tokio::test]
async fn coins_take_no_bookings_from_a_file() {
    let client = Client::new().await;
    let coins = client.act(json!({ "do": "addAccount", "name": "Wallet", "kind": "krypto" })).await;
    let file = "Tag;Name;Betrag\n30.11.2026;Kino;-10,00\n";
    let choices = json!({ "accounts": [{ "name": "", "to": coins }] }).to_string();
    for path in ["/move-in/look?from=tabelle", "/move-in?from=tabelle"] {
        let (_, answer) = client.upload(path, &[("choices", &choices)], file.as_bytes()).await;
        assert_eq!(answer, json!({ "error": "account_unfit" }));
    }
}

#[tokio::test]
async fn a_small_file_that_unpacks_without_end_is_turned_down() {
    let mut book = Workbook::new();
    book.add_worksheet().write(0, 0, "Datum").unwrap();
    let mut file = book.save_to_buffer().unwrap();
    // The size of the first entry as the directory at the end names it.
    let entry = file.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    file[entry + 24..entry + 28].copy_from_slice(&0xf000_0000_u32.to_le_bytes());
    assert_eq!(refused(&Client::new().await, "tabelle", &file).await, "file_too_large");
}

/// Moves of a month from Checking to Savings, as YNAB writes them.
fn ynab_moves(months: &[(u32, u32)]) -> String {
    let mut file =
        "\"Account\",\"Flag\",\"Date\",\"Payee\",\"Category Group/Category\",\"Category Group\",\"Category\",\"Memo\",\"Outflow\",\"Inflow\",\"Cleared\"\n"
            .to_owned();
    for (month, euros) in months {
        file += &format!("\"Checking\",\"\",\"{month}/13/2026\",\"Transfer : Savings\",\"\",\"\",\"\",\"\",€{euros}.00,€0.00,\"Cleared\"\n");
        file += &format!("\"Savings\",\"\",\"{month}/13/2026\",\"Transfer : Checking\",\"\",\"\",\"\",\"\",€0.00,€{euros}.00,\"Cleared\"\n");
    }
    file
}

#[tokio::test]
async fn a_goal_goes_on_with_the_moves_of_the_next_export() {
    for euros in [50, 75] {
        let c = Client::new().await;
        take(&c, "ynab", json!({}), ynab_moves(&[(9, 50), (10, 50)]).as_bytes()).await;
        let (from, to) = (c.account("Checking").await["id"].clone(), c.account("Savings").await["id"].clone());
        let feeds = json!([{ "key": format!("Savings|{}>{}", from.as_str().unwrap(), to.as_str().unwrap()), "amount": 5000 }]);
        c.act(json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 5000, "account": to, "feeds": feeds } })).await;
        let more = ynab_moves(&[(9, 50), (10, 50), (11, euros), (12, euros)]);
        for _ in 0..2 {
            take(&c, "ynab", json!({}), more.as_bytes()).await;
            let goal = c.state().await["goals"][0].clone();
            assert_eq!((&goal["saved"], &goal["feeds"]), (&json!(10000), &feeds), "{euros}");
        }
    }
}

#[tokio::test]
async fn a_refund_follows_its_purchase_into_the_category_of_the_file() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let enter =
        async |name: &str, amount: i64| c.act(json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "day": "2026-11-03" })).await;
    let (paid, back) = (enter("Einkauf", -4250).await, enter("Zurück", 1000).await);
    c.act(json!({ "do": "linkRefund", "id": back, "to": paid })).await;
    let choices = json!({ "accounts": [{ "name": "Haushalt", "to": giro }], "places": [{ "name": "Groceries", "place": { "category": "Wohnen" } }] });
    take(&c, "wallet", choices, WALLET.as_bytes()).await;
    assert_eq!((&c.booking("Markthalle").await["category"], &c.booking("Zurück").await["category"]), (&json!("Wohnen"), &json!("Wohnen")));
}

const FINANZBLICK: &str = "\u{feff}Buchungsdatum;Wertstellungsdatum;Empfaenger;Verwendungszweck;Buchungstext;Betrag;IBAN;BIC;Kategorie;Konto;Umbuchung;Notiz;Schlagworte;SteuerKategorie;ParentKategorie;AbweichenderEmpfaenger;Splitbuchung;Auswertungsdatum\r\n";

#[tokio::test]
async fn finanzblick_marks_moves_and_names_accounts_by_their_iban() {
    let (giro, save) = ("DE02120300000000202051", "DE89370400440532013000");
    let file = format!(
        "{FINANZBLICK}\
         20.12.2026;20.12.2026;Bäckerei Korn;Brot;Kartenzahlung;-1.004,20;;;Bäcker;{giro};false;für Kim;;;Lebensmittel;;false;20.12.2026\r\n\
         18.12.2026;18.12.2026;Alex Beispiel;Sparen;;-100,00;{save};;Umbuchung;{giro};true;;;;Umbuchung;;false;18.12.2026\r\n\
         18.12.2026;18.12.2026;Alex Beispiel;Sparen;;100,00;{giro};;Umbuchung;{save};true;;;;Umbuchung;;false;18.12.2026\r\n\
         17.12.2026;17.12.2026;;Zinsen;;0,50;;;;{giro};false;;;;;;false;17.12.2026\r\n"
    );
    let client = Client::new().await;
    let seen = look(&client, "finanzblick", json!({}), file.as_bytes()).await;
    assert_eq!(seen["accounts"], json!([{ "name": giro, "account": null, "count": 3 }, { "name": save, "account": null, "count": 1 }]));
    assert_eq!(
        seen["categories"],
        json!([{ "group": "Lebensmittel", "name": "Bäcker", "count": 1, "place": { "category": "Lebensmittel", "sub": "Bäcker" } }])
    );
    assert_eq!(take(&client, "finanzblick", json!({}), file.as_bytes()).await["added"], 4);
    let expected = [
        "2026-12-20 Bäckerei Korn -100420 Lebensmittel/Bäcker",
        "2026-12-18 Alex Beispiel 10000 Umbuchung",
        "2026-12-18 Alex Beispiel -10000 Umbuchung",
        "2026-12-17 Zinsen 50 Einkommen",
    ];
    assert_eq!(lines(&client).await, expected);
    assert_eq!(client.booking("Bäckerei Korn").await["note"], "für Kim");
    let (giro, save) = (client.account(giro).await, client.account(save).await);
    assert_eq!(client.bookings().await[1]["route"], json!([giro["id"], save["id"]]));
    assert_eq!(take(&client, "finanzblick", json!({}), file.as_bytes()).await["known"], 4);
}

#[tokio::test]
async fn a_divided_booking_in_finanzblick_counts_once_whether_or_not_the_whole_comes_along() {
    let row =
        |amount: &str, category: &str, split: bool| format!("17.12.2026;17.12.2026;Drogerie;;;{amount};;;{category};Giro;false;;;;;;{split};17.12.2026\r\n");
    let parts = [row("-20,00", "Kleidung", true), row("-5,00", "Bäcker", true)].concat();
    let other = row("-3,00", "Bäcker", false);
    for whole in [String::new(), row("-25,00", "Drogerie", true), row("-25,00", "Drogerie", false)] {
        let client = Client::new().await;
        take(&client, "finanzblick", json!({}), format!("{FINANZBLICK}{other}{whole}{parts}").as_bytes()).await;
        let mut amounts: Vec<_> = client.bookings().await.iter().map(|b| b["amount"].as_i64().unwrap()).collect();
        amounts.sort();
        assert_eq!(amounts, [-2000, -500, -300], "{whole}");
    }
}

#[tokio::test]
async fn an_older_finanzblick_file_does_not_name_the_account() {
    let file = "\"Buchungsdatum\";\"Wertstellungsdatum\";\"Empfaenger\";\"Verwendungszweck\";\"Buchungstext\";\"Betrag\";\"IBAN\";\"BIC\";\"Kategorie\";\"Notiz\";\"Schlagworte\";\"SteuerKategorie\";\"ParentKategorie\";\"Splitbuchung\";\"AbweichenderEmpfaenger\"\n\
        \"05.11.2026\";\"05.11.2026\";\"Stadtwerke\";\"Abschlag\";\"Lastschrift\";\"-96,00\";\"\";\"\";\"Strom\";\"\";\"\";\"\";\"Wohnen\";\"false\";\"\"\n";
    let client = Client::new().await;
    take(&client, "finanzblick", json!({}), file.as_bytes()).await;
    assert_eq!(client.account("finanzblick").await["balance"], -9600);
}

/// A sheet as Money Manager writes it, with the day as a real date and the rest as text.
fn excel(head: &[&str], rows: &[(i8, &[&str])]) -> Vec<u8> {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet().set_name("Money Manager").unwrap();
    let date = Format::new().set_num_format("MM/dd/yyyy HH:mm:ss");
    for (i, name) in head.iter().enumerate() {
        sheet.write_string(0, i as u16, *name).unwrap();
    }
    for (r, (day, cells)) in rows.iter().enumerate() {
        let r = r as u32 + 1;
        let at = ExcelDateTime::from_ymd(2026, 12, *day as u8).unwrap().and_hms(23, 58, 0).unwrap();
        sheet.write_with_format(r, 0, at, &date).unwrap();
        for (c, cell) in cells.iter().enumerate() {
            // The amount in the main currency and the one of the account are numbers.
            match cell.parse::<f64>() {
                Ok(number) if matches!(head[c + 1], "EUR" | "Account" | "Accounts") => sheet.write_number(r, c as u16 + 1, number).unwrap(),
                _ => sheet.write_string(r, c as u16 + 1, *cell).unwrap(),
            };
        }
    }
    book.save_to_buffer().unwrap()
}

const MONEY_MANAGER: [&str; 12] =
    ["Date", "Account", "Category", "Subcategory", "Note", "EUR", "Income/Expense", "Tag", "Description", "Amount", "Currency", "Account"];

#[tokio::test]
async fn money_manager_on_android_writes_one_line_for_a_transfer() {
    let file = excel(
        &MONEY_MANAGER,
        &[
            (20, &["Karte", "Essen", "Bäcker", "Bäckerei Korn", "3.2", "Expense", "", "mit Kim", "3.2", "EUR", "3.2"]),
            (18, &["Karte", "Bargeld", "", "", "50", "Transfer-Out", "", "", "50.0", "EUR", "50"]),
            (17, &["Karte", "Gehalt", "", "", "12000000.5", "Income", "", "", "1.20000005E7", "EUR", "12000000.5"]),
            (16, &["Bargeld", "Modified Bal.", "", "difference", "7", "Expense", "", "", "7.0", "EUR", "7"]),
        ],
    );
    let client = Client::new().await;
    let seen = look(&client, "moneymanager", json!({}), &file).await;
    assert_eq!(seen["accounts"], json!([{ "name": "Karte", "account": null, "count": 3 }, { "name": "Bargeld", "account": null, "count": 2 }]));
    assert_eq!(seen["categories"].as_array().unwrap().len(), 2, "{seen}");
    take(&client, "moneymanager", json!({}), &file).await;
    let mut seen = lines(&client).await;
    seen.sort();
    assert_eq!(
        seen,
        [
            "2026-12-16 difference -700 Umbuchung",
            "2026-12-17 Gehalt 1200000050 Einkommen/Gehalt",
            "2026-12-18 Bargeld -5000 Umbuchung",
            "2026-12-18 Karte 5000 Umbuchung",
            "2026-12-20 Bäckerei Korn -320 Lebensmittel/Bäcker",
        ]
    );
    assert_eq!(client.booking("Bäckerei Korn").await["note"], "mit Kim");
    let (card, cash) = (client.account("Karte").await, client.account("Bargeld").await);
    assert_eq!((&cash["balance"], &client.booking("Karte").await["route"]), (&json!(4300), &json!([card["id"], cash["id"]])));
    assert_eq!(take(&client, "moneymanager", json!({}), &file).await["known"], 5);
}

#[tokio::test]
async fn money_manager_on_an_iphone_writes_both_sides_of_a_transfer() {
    let head = MONEY_MANAGER.map(|name| match name {
        "Date" => "Period",
        "Account" => "Accounts",
        name => name,
    });
    let file = excel(
        &head,
        &[
            (20, &["Giro 2", "Food", "", "Kiosk", "3.2", "Exp.", "", "", "3.2", "EUR", "3.2"]),
            (18, &["Tagesgeld", "Giro 2", "", "", "50", "Transfer-In", "", "", "50", "EUR", "50"]),
            (18, &["Giro 2", "Tagesgeld", "", "", "50", "Transfer-Out", "", "", "50", "EUR", "50"]),
            (17, &["Tagesgeld", "Modified Bal.", "", "", "7", "Income Balance", "", "", "7", "EUR", "7"]),
        ],
    );
    let table = "Period;Accounts;Category;Subcategory;Note;EUR;Income/Expense;Tag;Description;Amount;Currency;Accounts\r\n\
        20.12.2026, 23:46:49;Giro 2;Food;;Kiosk;3,2;Exp.;;;3,2;EUR;3,20000000000001\r\n\
        18.12.2026, 10:16:36;Tagesgeld;Giro 2;;;50;Transfer-In;;;50;EUR;50\r\n\
        18.12.2026, 10:16:36;Giro 2;Tagesgeld;;;50;Transfer-Out;;;50;EUR;50\r\n\
        17.12.2026, 10:16:36;Tagesgeld;Modified Bal.;;;7;Income Balance;;;7;EUR;7";
    for file in [file.as_slice(), table.as_bytes()] {
        let client = Client::new().await;
        assert_eq!(take(&client, "moneymanager", json!({}), file).await["added"], 4);
        let (giro, save) = (client.account("Giro 2").await, client.account("Tagesgeld").await);
        assert_eq!((&giro["balance"], &save["balance"]), (&json!(-5320), &json!(5700)));
        assert_eq!(client.booking("Tagesgeld").await["route"], json!([giro["id"], save["id"]]));
    }
}

#[tokio::test]
async fn money_manager_may_write_in_german() {
    let file = excel(
        &MONEY_MANAGER,
        &[
            (20, &["Karte", "Essen", "", "Kiosk", "3.2", "Ausgabe", "", "", "3.2", "EUR", "3.2"]),
            (18, &["Karte", "Bargeld", "", "", "50", "Ausgehender Transfer", "", "", "50", "EUR", "50"]),
            (17, &["Karte", "Gehalt", "", "", "100", "Einkommen", "", "", "100", "EUR", "100"]),
        ],
    );
    let client = Client::new().await;
    take(&client, "moneymanager", json!({}), &file).await;
    assert_eq!((&client.account("Karte").await["balance"], &client.account("Bargeld").await["balance"]), (&json!(4680), &json!(5000)));
}

#[tokio::test]
async fn an_account_in_money_manager_may_hold_foreign_money_or_a_mix_of_it() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    let client = Client::with(&fake).begun().await;
    let file = excel(
        &MONEY_MANAGER,
        &[
            (20, &["Travel", "Food", "", "Diner", "9", "Expense", "", "", "12.5", "USD", "12.5"]),
            (19, &["Karte", "Food", "", "Deli", "8", "Expense", "", "", "10", "USD", "8"]),
            (18, &["Karte", "Food", "", "Kiosk", "3", "Expense", "", "", "3", "EUR", "3"]),
        ],
    );
    take(&client, "moneymanager", json!({}), &file).await;
    assert_eq!((&client.account("Travel").await["balance"], &client.account("Karte").await["balance"]), (&json!(-1000), &json!(-1100)));
}

fn monefy(rows: &[&str]) -> String {
    format!("\u{feff}date,account,category,amount,currency,converted amount,currency,description\r\n{}\r\n", rows.join("\r\n"))
}

#[tokio::test]
async fn monefy_puts_transfers_and_opening_balances_in_the_category() {
    let file = monefy(&[
        "12/1/2026,Cash,Initial balance 'Cash',500,EUR,500,EUR,",
        "12/14/2026,Cash,Bäcker,-1\u{a0}250.5,EUR,-1\u{a0}250.5,EUR,\"Torte, groß\"",
        "12/14/2026,Cash,From grandma,20,EUR,20,EUR,",
        "12/15/2026,Cash,To 'Payment card',-200,EUR,-200,EUR,",
        "12/15/2026,Payment card,From 'Cash',200,EUR,200,EUR,",
    ]);
    let client = Client::new().await;
    take(&client, "monefy", json!({}), file.as_bytes()).await;
    let mut seen = lines(&client).await;
    seen.sort();
    assert_eq!(
        seen,
        [
            "2026-12-14 From grandma 2000 Einkommen",
            "2026-12-14 Torte, groß -125050 Lebensmittel/Bäcker",
            "2026-12-15 Cash 20000 Umbuchung",
            "2026-12-15 Payment card -20000 Umbuchung",
        ]
    );
    let (cash, card) = (client.account("Cash").await, client.account("Payment card").await);
    assert_eq!((&cash["balance"], &card["balance"]), (&json!(-93050), &json!(20000)));
    assert_eq!(client.booking("Cash").await["route"], json!([cash["id"], card["id"]]));
}

#[tokio::test]
async fn the_whole_monefy_file_settles_whether_the_day_or_the_month_comes_first() {
    let days = async |days: &[&str]| {
        let rows: Vec<String> = days.iter().map(|day| format!("{day},Cash,Bills,-5,EUR,-5,EUR,")).collect();
        let client = Client::new().await;
        take(&client, "monefy", json!({}), monefy(&rows.iter().map(String::as_str).collect::<Vec<_>>()).as_bytes()).await;
        let mut days: Vec<_> = client.bookings().await.iter().map(|b| b["day"].as_str().unwrap().to_owned()).collect();
        days.sort();
        days
    };
    assert_eq!(days(&["03/11/2026", "14/11/2026"]).await, ["2026-11-03", "2026-11-14"]);
    assert_eq!(days(&["11/3/2026", "11/14/2026"]).await, ["2026-11-03", "2026-11-14"]);
    assert_eq!(days(&["03/11/2026", "04/11/2026"]).await, ["2026-11-03", "2026-11-04"]);
    assert_eq!(days(&["03.11.2026", "04.11.2026"]).await, ["2026-11-03", "2026-11-04"]);
}

/// The tables of Actual Budget that a move reads, as its migrations leave them.
const ACTUAL: &str = "
    CREATE TABLE accounts (id TEXT PRIMARY KEY, name TEXT, offbudget INTEGER DEFAULT 0, closed INTEGER DEFAULT 0, tombstone INTEGER DEFAULT 0);
    CREATE TABLE payees (id TEXT PRIMARY KEY, name TEXT, category TEXT, tombstone INTEGER DEFAULT 0, transfer_acct TEXT);
    CREATE TABLE payee_mapping (id TEXT PRIMARY KEY, targetId TEXT);
    CREATE TABLE categories (id TEXT PRIMARY KEY, name TEXT, is_income INTEGER DEFAULT 0, cat_group TEXT, sort_order REAL, tombstone INTEGER DEFAULT 0);
    CREATE TABLE category_groups (id TEXT PRIMARY KEY, name TEXT UNIQUE, is_income INTEGER DEFAULT 0, sort_order REAL, tombstone INTEGER DEFAULT 0);
    CREATE TABLE category_mapping (id TEXT PRIMARY KEY, transferId TEXT);
    CREATE TABLE preferences (id TEXT PRIMARY KEY, value TEXT);
    CREATE TABLE transactions (id TEXT PRIMARY KEY, isParent INTEGER DEFAULT 0, isChild INTEGER DEFAULT 0, acct TEXT, category TEXT, amount INTEGER,
        description TEXT, notes TEXT, date INTEGER, financial_id TEXT, imported_description TEXT, starting_balance_flag INTEGER DEFAULT 0,
        transferred_id TEXT, sort_order REAL, tombstone INTEGER DEFAULT 0, parent_id TEXT);
    INSERT INTO accounts (id, name, offbudget, closed, tombstone) VALUES ('a1', 'Girokonto', 0, 0, 0), ('a2', 'Tagesgeld', 1, 0, 0), ('a3', 'Alte Karte', 0, 1, 0), ('a4', 'Weg', 0, 0, 1);
    INSERT INTO payees VALUES ('p1', 'Markthalle', NULL, 0, NULL), ('p2', 'Markthalle alt', NULL, 1, NULL), ('p3', '', NULL, 0, 'a2'), ('p4', '', NULL, 0, 'a1'), ('p5', 'Starting Balance', NULL, 0, NULL), ('p6', '', NULL, 0, 'a3');
    INSERT INTO payee_mapping VALUES ('p1', 'p1'), ('p2', 'p1'), ('p3', 'p3'), ('p4', 'p4'), ('p5', 'p5'), ('p6', 'p6');
    INSERT INTO category_groups (id, name) VALUES ('g1', 'Alltag');
    INSERT INTO categories (id, name, cat_group, tombstone) VALUES ('c1', 'Supermarkt', 'g1', 0), ('c2', 'Essen', 'g1', 1), ('c3', 'Kleidung', 'g1', 0), ('c4', 'Vergessen', 'g1', 1);
    INSERT INTO category_mapping VALUES ('c1', 'c1'), ('c2', 'c1'), ('c3', 'c3'), ('c4', 'c4');";

const ACTUAL_BOOKINGS: &str = "
    INSERT INTO transactions (id, acct, description, category, amount, date, notes, starting_balance_flag, tombstone, isParent, isChild, parent_id) VALUES
        ('t1', 'a1', 'p5', NULL, 50000, 20261101, NULL, 1, 0, 0, 0, NULL),
        ('t2', 'a1', 'p2', 'c2', -4250, 20261102, 'Wocheneinkauf', 0, 0, 0, 0, NULL),
        ('t3', 'a1', 'p3', NULL, -10000, 20261103, NULL, 0, 0, 0, 0, NULL),
        ('t4', 'a2', 'p4', NULL, 10000, 20261103, NULL, 0, 0, 0, 0, NULL),
        ('t5', 'a1', 'p1', NULL, -3000, 20261104, NULL, 0, 0, 1, 0, NULL),
        ('t5/1', 'a1', 'p1', 'c1', -1000, 20261104, 'Brot', 0, 0, 0, 1, 't5'),
        ('t5/2', 'a1', NULL, 'c3', -1500, 20261104, NULL, 0, 0, 0, 1, 't5'),
        ('t5/3', 'a1', 'p1', 'c3', -9900, 20261104, NULL, 0, 1, 0, 1, 't5'),
        ('t6', 'a1', 'p1', 'c1', -7700, 20261105, NULL, 0, 1, 0, 0, NULL),
        ('t7', 'a4', 'p1', 'c1', -8800, 20261105, NULL, 0, 0, 0, 0, NULL),
        ('t8', 'a1', NULL, 'c4', 700, 20261106, 'Pfand', 0, 0, 0, 0, NULL),
        ('t9', 'a3', 'p4', NULL, -500, 20261107, NULL, 0, 0, 0, 0, NULL),
        ('t10', 'a1', 'p6', NULL, 500, 20261107, NULL, 0, 0, 0, 0, NULL),
        ('t11', 'a3', 'p5', NULL, 500, 20261101, NULL, 1, 0, 0, 0, NULL);";

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    for (name, bytes) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn database(sql: &[&str]) -> Vec<u8> {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(&sql.concat()).unwrap();
    db.serialize("main").unwrap().to_vec()
}

fn actual(sql: &[&str]) -> Vec<u8> {
    zipped(&[("db.sqlite", &database(sql)), ("metadata.json", b"{}")])
}

#[tokio::test]
async fn actual_budget_brings_its_database() {
    let file = actual(&[ACTUAL, ACTUAL_BOOKINGS]);
    let client = Client::new().await;
    let seen = look(&client, "actual", json!({}), &file).await;
    assert_eq!((&seen["count"], &seen["accounts"].as_array().unwrap().len()), (&json!(9), &3), "{seen}");
    assert_eq!(
        named(&seen["categories"], "Supermarkt"),
        json!({ "group": "Alltag", "name": "Supermarkt", "count": 2, "place": { "category": "Lebensmittel", "sub": "Supermarkt" } })
    );
    take(&client, "actual", json!({}), &file).await;
    let mut seen = lines(&client).await;
    seen.sort();
    assert_eq!(
        seen,
        [
            "2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt",
            "2026-11-03 Girokonto 10000 Umbuchung",
            "2026-11-03 Tagesgeld -10000 Umbuchung",
            "2026-11-04 Markthalle -1000 Lebensmittel/Supermarkt",
            "2026-11-04 Markthalle -1500",
            "2026-11-04 Markthalle -500 Lebensmittel/Supermarkt",
            "2026-11-06 Pfand 700 Einkommen",
            "2026-11-07 Alte Karte 500 Umbuchung",
            "2026-11-07 Girokonto -500 Umbuchung",
        ]
    );
    assert_eq!(client.booking("Markthalle").await["note"], Value::Null);
    let (giro, save, old) = (client.account("Girokonto").await, client.account("Tagesgeld").await, client.account("Alte Karte").await);
    assert_eq!((&giro["balance"], &save["balance"], &old["balance"]), (&json!(33950), &json!(10000), &json!(0)));
    assert_eq!((&giro["archived"], &old["archived"]), (&json!(false), &json!(true)));
    assert_eq!(client.booking("Tagesgeld").await["route"], json!([giro["id"], save["id"]]));

    assert_eq!(take(&client, "actual", json!({}), &file).await["known"], 9);
    assert_eq!(client.account("Alte Karte").await["archived"], true);
}

#[tokio::test]
async fn two_accounts_of_the_same_name_in_actual_stay_apart() {
    let twice = "INSERT INTO accounts (id, name, closed) VALUES ('b1', 'Karte', 0), ('b2', 'Karte', 1);
        INSERT INTO transactions (id, acct, amount, date) VALUES ('u1', 'b1', -100, 20261201), ('u2', 'b2', -200, 20261202);";
    let client = Client::new().await;
    take(&client, "actual", json!({}), &actual(&[ACTUAL, twice])).await;
    assert_eq!((&client.account("Karte").await["balance"], &client.account("Karte 2").await["balance"]), (&json!(-100), &json!(-200)));
}

#[tokio::test]
async fn actual_says_in_its_settings_which_currency_it_counts_in() {
    let fake = Fake::start().await;
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", "<Cube><Cube currency='USD' rate='1.25'/></Cube>");
    let client = Client::with(&fake).begun().await;
    let dollars = "INSERT INTO preferences VALUES ('defaultCurrencyCode', 'USD');";
    take(&client, "actual", json!({}), &actual(&[ACTUAL, ACTUAL_BOOKINGS, dollars])).await;
    assert_eq!(client.booking("Pfand").await["amount"], 560);
}

#[tokio::test]
async fn a_database_that_is_not_what_it_should_be_is_turned_down() {
    let client = Client::new().await;
    let whole = database(&[ACTUAL, ACTUAL_BOOKINGS]);
    let mut torn = whole.clone();
    let middle = torn.len() / 2;
    torn[middle - 6000..middle + 6000].fill(0xa5);
    let as_view = ACTUAL_BOOKINGS.replace("INSERT INTO transactions", "INSERT INTO other")
        + "CREATE VIEW transactions AS WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i AS id, 0 AS isParent, 0 AS isChild, 'a1' AS acct FROM n;";
    let as_view = database(&[&ACTUAL.replace("CREATE TABLE transactions", "CREATE TABLE other"), &as_view]);
    let computed = database(&[
        &ACTUAL.replace("notes TEXT,", "notes TEXT AS (hex(zeroblob(1000000))) VIRTUAL,"),
        "INSERT INTO transactions (id, acct, amount, date) VALUES ('u1', 'a1', -100, 20261201);",
    ]);
    let files = [
        zipped(&[("db.sqlite", &whole[..whole.len() / 2])]),
        zipped(&[("db.sqlite", &torn)]),
        zipped(&[("db.sqlite", b"nothing")]),
        zipped(&[("db.sqlite", b"")]),
        zipped(&[("other.txt", &whole)]),
        zipped(&[("db.sqlite", &as_view)]),
        zipped(&[("db.sqlite", &computed)]),
        zipped(&[("db.sqlite", &database(&["CREATE TABLE notes (id TEXT);"]))]),
        whole,
        WALLET.as_bytes().to_vec(),
    ];
    for (i, file) in files.iter().enumerate() {
        assert_eq!(refused(&client, "actual", file).await, "file_unknown", "{i}");
    }
    assert_eq!(refused(&client, "actual", &actual(&[ACTUAL])).await, "file_empty");
    let absurd = "INSERT INTO transactions (id, acct, amount, date) VALUES ('u1', 'a1', -9223372036854775807 - 1, 20261201);";
    assert_eq!(refused(&client, "actual", &actual(&[ACTUAL, absurd])).await, "amount_too_large");
    assert_eq!(client.bookings().await.len(), 0);
}

#[tokio::test]
async fn the_constraints_of_a_foreign_database_are_not_run() {
    let slow = ACTUAL.replace("notes TEXT,", "notes TEXT CHECK (length(hex(zeroblob(400000000))) > 0),");
    let bookings: String = (0..400).map(|i| format!("INSERT INTO transactions (id, acct, amount, date) VALUES ('u{i}', 'a1', -100, 20261201);")).collect();
    let started = std::time::Instant::now();
    let file = actual(&[&slow, "PRAGMA ignore_check_constraints = ON;", &bookings]);
    assert_eq!(look(&Client::new().await, "actual", json!({}), &file).await["count"], 400);
    assert!(started.elapsed().as_secs() < 20);
}

#[tokio::test]
async fn a_database_that_unpacks_without_end_is_turned_down() {
    let file = zipped(&[("db.sqlite", &vec![0; 201 << 20])]);
    assert!(file.len() < 1 << 20);
    assert_eq!(refused(&Client::new().await, "actual", &file).await, "file_too_large");
}

/// What Lexware FinanzManager writes: the month first in spite of the dots, lists before the bookings and classes behind the categories.
const LEXWARE: &str = "!Option:MDY\r\n!Type:Class\r\nNHaus 1\r\nDAusgaben\r\n^\r\n\
    !Type:Cat\r\nNWohnen:Nebenkosten:Strom\r\nDStrom\r\nE\r\nSWohnen\r\n^\r\nNStrom/Gas\r\nE\r\n^\r\nNLebenshaltung:Supermarkt\r\nE\r\n^\r\n\
    !Option:AutoSwitch\r\n!Account\r\nNGirokonto\r\nTBank\r\n^\r\nNTagesgeld\r\nTOth T\r\n^\r\nNDepot\r\nTInvst\r\n^\r\n!Clear:AutoSwitch\r\n\
    !Option:AutoSwitch\r\n!Account\r\nNGirokonto\r\nDHaushalt\r\nTBank\r\n^\r\n!Type:Bank \r\n\
    D11.1.26\r\nU1,500.00\r\nT1,500.00\r\nCX\r\nPEröffnungssaldo\r\nL[Girokonto]\r\n^\r\n\
    D11.2.26\r\nU-85.40\r\nT-85.40\r\nPStadtwerke\r\nMAbschlag November\r\nLWohnen:Nebenkosten:Strom/Haus 1\r\n^\r\n\
    D11.3.26\r\nT-20.00\r\nPWärmewerk\r\nLStrom/Gas\r\n^\r\n\
    D11.4.26\r\nT-60.00\r\nPMarkthalle\r\nMEinkauf\r\nLLebenshaltung:Supermarkt\r\nSLebenshaltung:Supermarkt\r\nEObst\r\n$-40.00\r\nSKleidung/Haus 1\r\n$-15.00\r\nSKleidung\r\n$0.00\r\n^\r\n\
    D11.5.26\r\nT-300.00\r\nPSparen\r\nL[Tagesgeld]\r\n^\r\n\
    !Account\r\nNTagesgeld\r\nTOth T\r\n^\r\n!Type:Oth T\r\n\
    D11.5.26\r\nT300.00\r\nPSparen\r\nL[Girokonto]\r\n^\r\n\
    !Account\r\nNDepot\r\nTInvst\r\n^\r\n!Type:Invst\r\nD11.6.26\r\nV11.6.26\r\nNKauf\r\nFEUR\r\nYFonds\r\nT521.99\r\nL|[Girokonto]\r\n^\r\nD11.7.26\r\nNDiv\r\nT1.00\r\n^\r\n\
    !Type:Memorized\r\nKD\r\nT200.00\r\nPSpende\r\n^\r\n";

#[tokio::test]
async fn lexware_finanzmanager_brings_all_accounts_in_one_file() {
    let file = encoding_rs::WINDOWS_1252.encode(LEXWARE).0;
    let client = Client::new().await;
    let seen = look(&client, "lexware", json!({}), &file).await;
    assert_eq!((&seen["count"], &seen["trades"], &seen["undated"]), (&json!(7), &json!(2), &json!(0)));
    assert_eq!(seen["accounts"], json!([{ "name": "Girokonto", "account": null, "count": 6 }, { "name": "Tagesgeld", "account": null, "count": 1 }]));
    let categories: Vec<_> =
        seen["categories"].as_array().unwrap().iter().map(|c| format!("{}|{}", c["group"].as_str().unwrap(), c["name"].as_str().unwrap())).collect();
    assert_eq!(categories, ["Wohnen:Nebenkosten|Strom", "|Strom/Gas", "Lebenshaltung|Supermarkt", "|Kleidung"]);
    take(&client, "lexware", json!({}), &file).await;
    let mut seen = lines(&client).await;
    seen.sort();
    assert_eq!(
        seen.iter().filter(|l| l.contains("Markthalle")).collect::<Vec<_>>(),
        ["2026-11-04 Markthalle -1500", "2026-11-04 Markthalle -4000 Lebensmittel/Supermarkt", "2026-11-04 Markthalle -500 Lebensmittel/Supermarkt"]
    );
    assert!(seen.iter().any(|l| l.starts_with("2026-11-02 Stadtwerke -8540")), "{seen:?}");
    let (giro, save) = (client.account("Girokonto").await, client.account("Tagesgeld").await);
    assert_eq!((&giro["balance"], &save["balance"]), (&json!(103460), &json!(30000)));
    assert_eq!(client.booking("Sparen").await["route"], json!([giro["id"], save["id"]]));
    assert_eq!(client.booking("Stadtwerke").await["purpose"], "Abschlag November");
    assert_eq!(take(&client, "lexware", json!({}), &file).await["known"], 7);
}

#[tokio::test]
async fn quicken_writes_the_american_way_and_may_leave_the_account_to_the_opening_balance() {
    let file = "!Type:Bank\nD11/ 1'26\nT1,000.00\nPOpening Balance\nL[Checking]\n^\nD11/14'26\nU-1,234.56\nT-1,234.56\nPMarket\nMWeekly\nLFood:Supermarkt\n^\nD11/15'26\nT-50.00\nPLinda\nL[Savings]\n^\n";
    let client = Client::new().await;
    take(&client, "quicken", json!({}), file.as_bytes()).await;
    assert_eq!(lines(&client).await, ["2026-11-15 Linda -5000 Umbuchung", "2026-11-14 Market -123456 Lebensmittel/Supermarkt"]);
    assert_eq!(client.account("Checking").await["balance"], -28456);
}

#[tokio::test]
async fn a_qif_with_german_days_and_marks_is_read_the_german_way() {
    let file = "!Account\nNGiro 2\nTBank\n^\n!Type:Bank\nD03.11.2026\nT-1.234,56\nPKiosk\n^\nD14.11.2026\nT-5\nPKiosk\n^\nDirgendwann\nT-7,00\nPKiosk\n^\n";
    let client = Client::new().await;
    assert_eq!(look(&client, "quicken", json!({}), file.as_bytes()).await["undated"], 1);
    take(&client, "quicken", json!({}), file.as_bytes()).await;
    assert_eq!(lines(&client).await, ["2026-11-14 Kiosk -500", "2026-11-03 Kiosk -123456"]);
}

#[tokio::test]
async fn the_file_of_another_app_is_turned_down_under_each_tile() {
    let client = Client::new().await;
    let shares = "!Type:Invst\nD11.6.26\nNKauf\nT5.00\n^\n";
    let all = [
        "finanzblick",
        "moneymanager",
        "monefy",
        "actual",
        "lexware",
        "quicken",
        "banking4",
        "gnucash",
        "onemoney",
        "moneytracker",
        "sure",
        "cashew",
        "ezbookkeeping",
    ];
    for from in all {
        for file in [WALLET.as_bytes(), b"PK\x03\x04nothing", b"", b"SQLite format 3\0"] {
            assert_eq!(refused(&client, from, file).await, "file_unknown", "{from}");
        }
    }
    assert_eq!(refused(&client, "monefy", FINANZBLICK.as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "finanzblick", FINANZBLICK.as_bytes()).await, "file_empty");
    assert_eq!(refused(&client, "lexware", shares.as_bytes()).await, "file_empty");
}

const EZBOOKKEEPING: &str = "Time,Timezone,Type,Category,Sub Category,Account,Account Currency,Amount,Account2,Account2 Currency,Account2 Amount,Geographic Location,Tags,Description\n";

fn ezbookkeeping(rows: &[&str]) -> String {
    EZBOOKKEEPING.to_owned() + &rows.join("\n") + "\n"
}

#[tokio::test]
async fn ezbookkeeping_writes_without_quotes_and_a_transfer_in_one_line() {
    let file = ezbookkeeping(&[
        "2026-11-01 08:00:00,+01:00,Balance Modification,,,Girokonto,EUR,1500.00,,,,,,",
        "2026-11-02 23:50:00,-08:00,Expense,Essen,Supermarkt,Girokonto,EUR,42.50,,,,,,\"Markthalle\" am Ring",
        "2026-11-03 09:00:00,+01:00,Expense,Essen,Essen,Girokonto,EUR,-0.10,,,,,Pfand,",
        "2026-11-04 09:00:00,+01:00,Income,Beruf,Gehalt,Girokonto,EUR,1.23,,,,,,",
        "2026-11-05 09:00:00,+01:00,Transfer,Umbuchung,Sparen,Girokonto,EUR,100.00,Tagesgeld,EUR,100.00,,,Rücklage",
    ]);
    for file in [file.clone(), file.replace(',', "\t")] {
        let client = Client::new().await;
        take(&client, "ezbookkeeping", json!({}), file.as_bytes()).await;
        assert_eq!(
            sorted(&client).await,
            [
                "2026-11-02 \"Markthalle\" am Ring -4250 Lebensmittel/Supermarkt",
                "2026-11-03 Essen 10 Einkommen",
                "2026-11-04 Gehalt 123 Einkommen/Gehalt",
                "2026-11-05 Girokonto 10000 Umbuchung",
                "2026-11-05 Tagesgeld -10000 Umbuchung",
            ]
        );
        assert_eq!(balances(&client).await, ["Girokonto 135883", "Tagesgeld 10000"]);
        assert_eq!(client.booking("Tagesgeld").await["purpose"], "Rücklage");
        assert_eq!(take(&client, "ezbookkeeping", json!({}), file.as_bytes()).await["known"], 5);
        assert_eq!(balances(&client).await, ["Girokonto 135883", "Tagesgeld 10000"]);
    }
}

#[tokio::test]
async fn accounts_of_one_name_are_told_apart_by_their_currency() {
    let (_fake, client) = with_dollars().await;
    let file = ezbookkeeping(&[
        "2026-11-01 08:00:00,+01:00,Balance Modification,,,Reise,USD,100.00,,,,,,",
        "2026-11-02 08:00:00,+01:00,Expense,Essen,,Reise,EUR,3.00,,,,,,Kiosk",
        "2026-11-05 09:00:00,+01:00,Transfer,,,Reise,EUR,80.00,Reise,USD,100.00,,,",
    ]);
    take(&client, "ezbookkeeping", json!({}), file.as_bytes()).await;
    let mut held = balances(&client).await;
    held.sort();
    assert_eq!(held, ["Reise EUR -8300", "Reise USD 16000"]);
    assert_eq!(client.booking("Reise EUR").await["amount"], 8000);
}

#[tokio::test]
async fn ezbookkeeping_with_an_unknown_kind_of_booking_is_turned_down() {
    let client = Client::new().await;
    let file = ezbookkeeping(&["2026-11-02 08:00:00,+01:00,Loan,Essen,,Karte,EUR,3.00,,,,,,Kiosk"]);
    assert_eq!(refused(&client, "ezbookkeeping", file.as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "ezbookkeeping", EZBOOKKEEPING.as_bytes()).await, "file_empty");
}

const ONE_MONEY: &str = r#""DATE","TYPE","FROM ACCOUNT","TO ACCOUNT / TO CATEGORY","AMOUNT","CURRENCY","AMOUNT 2","CURRENCY 2","TAGS","NOTES""#;

#[tokio::test]
async fn one_money_keeps_the_balances_in_a_second_table() {
    let file = format!(
        "{ONE_MONEY}\n{}",
        r#""05.12.2026","Expense","Karte","Essen (Supermarkt)","42.5","EUR","42.5","EUR","","Wocheneinkauf, ""groß""
am Markt"
"04.12.2026","Transfer","Karte","Dose","100","EUR","100","EUR","",""
"03.12.2026","Income","Karte","Gehalt","2100.004999","EUR","2100","EUR","",""
"02.12.2026","Expense","Karte","Kleidung (Schuhe (Kinder))","1.234","EUR","1.234","EUR","",""
,
,
"NAME","BALANCE","CURRENCY"
"Karte","2500.50","EUR"
"Dose","100","EUR"
"Reserve","70","EUR"
"Schulden","-12.30","EUR"
,
"#
    );
    let client = Client::new().await;
    let seen = look(&client, "onemoney", json!({}), file.as_bytes()).await;
    assert_eq!(named(&seen["categories"], "Schuhe (Kinder)")["group"], "Kleidung");
    take(&client, "onemoney", json!({}), file.as_bytes()).await;
    assert_eq!(
        sorted(&client).await,
        [
            "2026-12-02 Schuhe (Kinder) -123",
            "2026-12-03 Gehalt 210000 Einkommen/Gehalt",
            "2026-12-04 Dose -10000 Umbuchung",
            "2026-12-04 Karte 10000 Umbuchung",
            "2026-12-05 Wocheneinkauf, \"groß\" am Markt -4250 Lebensmittel/Supermarkt",
        ]
    );
    let held = ["Dose 10000", "Karte 250050", "Reserve 7000", "Schulden -1230"];
    let mut seen = balances(&client).await;
    seen.sort();
    assert_eq!(seen, held);
    assert_eq!(take(&client, "onemoney", json!({}), file.as_bytes()).await["known"], 5);
}

#[tokio::test]
async fn one_money_writes_its_words_in_the_language_of_the_phone() {
    let (_fake, client) = with_dollars().await;
    let file = r#""ДАТА","ТИП","СО СЧЁТА","НА СЧЁТ / В КАТЕГОРИЮ","СУММА","ВАЛЮТА","СУММА 2","ВАЛЮТА 2","МЕТКИ","ЗАМЕТКИ"
"14.12.2026","Перевод","Tasche","Karte","5","USD","4","EUR","",""
"13.12.2026","Доход","Tasche","Kleidung","5","USD","4","EUR","",""
"12.12.2026","Расход","Karte","Freizeit (Kino)","10,50","EUR","12.3456789012345678901","USD","",""
,
"ИМЯ","БАЛАНС","ВАЛЮТА"
"Karte","-20,50","EUR"
"Tasche","0","USD"
"#;
    take(&client, "onemoney", json!({}), file.as_bytes()).await;
    assert_eq!(
        sorted(&client).await,
        ["2026-12-12 Kino -1050 Freizeit/Kino", "2026-12-13 Kleidung 400 Einkommen", "2026-12-14 Karte -400 Umbuchung", "2026-12-14 Tasche 400 Umbuchung"]
    );
    assert_eq!(balances(&client).await, ["Tasche 0", "Karte -2050"]);
}

#[tokio::test]
async fn one_money_with_words_nobody_knows_is_turned_down() {
    let client = Client::new().await;
    let row = |kind: &str| format!("{ONE_MONEY}\n\"05.12.2026\",\"{kind}\",\"Karte\",\"Essen\",\"3\",\"EUR\",\"3\",\"EUR\",\"\",\"\"\n");
    assert_eq!(refused(&client, "onemoney", row("Kulu").as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "onemoney", ONE_MONEY.as_bytes()).await, "file_unknown");
    assert_eq!(take(&client, "onemoney", json!({}), row("Ausgabe").as_bytes()).await["added"], 1);
    assert_eq!(balances(&client).await, ["Karte -300"]);
}

/// The three sheets of Money Tracker. A cell that is a number is written as one.
fn money_tracker(sheets: [&[&[&str]]; 3]) -> Vec<u8> {
    const BOOKED: [&str; 11] = [
        "Datum und Uhrzeit",
        "Kategorie",
        "Konto",
        "Betrag in Standardwährung",
        "Standardwährung",
        "Betrag in Kontowährung",
        "Kontowährung",
        "Betrag der Transaktion",
        "Währung der Transaktion",
        "Tags",
        "Kommentar",
    ];
    const MOVED: [&str; 8] =
        ["Datum und Uhrzeit", "Ausgehend", "Eingehend", "Betrag ausgehend", "Währung ausgehend", "Betrag eingehend", "Währung eingehend", "Kommentar"];
    let mut book = Workbook::new();
    for ((name, head), rows) in [("Ausgaben", &BOOKED[..]), ("Einnahmen", &BOOKED), ("Überweisungen", &MOVED)].into_iter().zip(sheets) {
        let sheet = book.add_worksheet().set_name(name).unwrap();
        sheet.write_string(0, 0, format!("Liste: {name}")).unwrap();
        sheet.write_row(1, 0, head.iter().copied()).unwrap();
        for (r, cells) in rows.iter().enumerate() {
            for (c, cell) in cells.iter().enumerate().filter(|(_, cell)| !cell.is_empty()) {
                match cell.parse::<f64>() {
                    Ok(number) => sheet.write_number(r as u32 + 2, c as u16, number).unwrap(),
                    Err(_) => sheet.write_string(r as u32 + 2, c as u16, *cell).unwrap(),
                };
            }
        }
    }
    book.save_to_buffer().unwrap()
}

#[tokio::test]
async fn money_tracker_has_a_sheet_each_for_expenses_income_and_transfers() {
    let file = money_tracker([
        &[
            &["46360", "Lebensmittel", "Karte | Alltag", "42.5", "EUR", "42.5", "EUR", "", "", "", "Wocheneinkauf"],
            &["46361.75", "Freizeit", "Reise | Alltag", "8", "EUR", "10", "USD", "1200", "JPY", "", ""],
        ],
        &[&["46362", "Gehalt", "Karte | Alltag", "2100", "EUR", "", "", "", "", "", ""]],
        &[
            &["46363", "Karte | Alltag", "Sparschwein | Rücklage", "100", "EUR", "", "", "monatlich"],
            &["46364", "Karte | Alltag", "Reise | Alltag", "40", "EUR", "50", "USD", ""],
        ],
    ]);
    let (_fake, client) = with_dollars().await;
    take(&client, "moneytracker", json!({}), &file).await;
    assert_eq!(
        sorted(&client).await,
        [
            "2026-12-04 Wocheneinkauf -4250 Lebensmittel",
            "2026-12-05 Freizeit -800 Freizeit",
            "2026-12-06 Gehalt 210000 Einkommen/Gehalt",
            "2026-12-07 Karte 10000 Umbuchung",
            "2026-12-07 Sparschwein -10000 Umbuchung",
            "2026-12-08 Karte 4000 Umbuchung",
            "2026-12-08 Reise -4000 Umbuchung",
        ]
    );
    assert_eq!(balances(&client).await, ["Karte 191750", "Reise 3200", "Sparschwein 10000"]);
    assert_eq!(client.booking("Sparschwein").await["purpose"], "monatlich");
    assert_eq!(take(&client, "moneytracker", json!({}), &file).await["known"], 7);
}

#[tokio::test]
async fn accounts_of_one_name_in_two_groups_of_money_tracker_stay_apart() {
    let row = |account: &'static str| ["46360", "Kleidung", account, "5", "EUR", "5", "EUR", "", "", "", ""];
    let (one, two, other) = (row("Karte | Alltag"), row("Karte | Haus"), row("Dose"));
    let client = Client::new().await;
    take(&client, "moneytracker", json!({}), &money_tracker([&[&one, &two, &other], &[], &[]])).await;
    assert_eq!(balances(&client).await, ["Karte | Alltag -500", "Karte | Haus -500", "Dose -500"]);
}

#[tokio::test]
async fn a_workbook_that_is_not_from_money_tracker_is_turned_down() {
    let client = Client::new().await;
    let other = excel(&MONEY_MANAGER, &[(20, &["Karte", "Essen", "", "Kiosk", "3.2", "Expense", "", "", "3.2", "EUR", "3.2"])]);
    assert_eq!(refused(&client, "moneytracker", &other).await, "file_unknown");
    assert_eq!(refused(&client, "moneytracker", &money_tracker([&[], &[], &[]])).await, "file_empty");
    let lost = ["irgendwann", "Kleidung", "Karte", "5", "EUR", "5", "EUR", "", "", "", ""];
    assert_eq!(refused(&client, "moneytracker", &money_tracker([&[&lost], &[], &[]])).await, "days_unclear");
}

/// A line of the archive of Sure as `kind {data}`.
fn sure(lines: &[(&str, Value)]) -> Vec<u8> {
    let text: String = lines.iter().map(|(kind, data)| format!("{}\n", json!({ "type": kind, "data": data }))).collect();
    zipped(&[("version.txt", b"1"), ("transactions.csv", b"date,name\n"), ("all.ndjson", text.as_bytes())])
}

fn sure_account(id: &str, name: &str, kind: &str, balance: &str, currency: &str, status: &str) -> (&'static str, Value) {
    let cash = if kind == "Investment" { "25.0" } else { balance };
    ("Account", json!({ "id": id, "name": name, "accountable_type": kind, "balance": balance, "cash_balance": cash, "currency": currency, "status": status }))
}

fn sure_booking(id: &str, account: &str, day: &str, amount: &str, name: &str, more: Value) -> (&'static str, Value) {
    let mut data =
        json!({ "id": id, "account_id": account, "date": day, "amount": amount, "currency": "EUR", "name": name, "notes": null, "kind": "standard" });
    data.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    ("Transaction", data)
}

#[tokio::test]
async fn sure_brings_its_whole_archive() {
    let file = sure(&[
        sure_account("a1", "Girokonto", "Depository", "1500.25", "EUR", "active"),
        sure_account("a2", "Kreditkarte", "CreditCard", "80.0", "EUR", "active"),
        sure_account("a3", "Altes Konto", "Depository", "0.0", "EUR", "disabled"),
        sure_account("a4", "Weg", "Depository", "9.0", "EUR", "pending_deletion"),
        sure_account("a5", "Depot", "Investment", "9000.0", "EUR", "active"),
        sure_account("a6", "Haus", "Property", "300000.0", "EUR", "active"),
        ("Category", json!({ "id": "c1", "name": "Alltag", "parent_id": null })),
        ("Category", json!({ "id": "c2", "name": "Supermarkt", "parent_id": "c1" })),
        ("Merchant", json!({ "id": "m1", "name": "Markthalle" })),
        sure_booking("t1", "a1", "2026-11-02", "42.5", "MARKTHALLE 12", json!({ "category_id": "c2", "merchant_id": "m1", "notes": "Wocheneinkauf" })),
        sure_booking("t2", "a1", "2026-11-03", "-2100.0", "Muster GmbH", json!({})),
        sure_booking(
            "t3",
            "a1",
            "2026-11-04",
            "30.0",
            "Kaufhaus",
            json!({ "excluded": true, "split_lines": [
                { "id": "t3a", "amount": "10.0", "currency": "EUR", "name": "Brot", "category_id": "c2" },
                { "id": "t3b", "amount": "20.0", "currency": "EUR", "name": "Schal", "category_id": null },
            ] }),
        ),
        sure_booking("t4", "a1", "2026-11-05", "100.0", "An Karte", json!({ "kind": "cc_payment" })),
        sure_booking("t5", "a2", "2026-11-06", "-100.0", "Zahlung", json!({ "kind": "funds_movement" })),
        ("Transfer", json!({ "id": "x1", "inflow_transaction_id": "t5", "outflow_transaction_id": "t4", "status": "confirmed" })),
        sure_booking("t6", "a4", "2026-11-05", "7.0", "Weg", json!({})),
        sure_booking("t7", "a5", "2026-11-07", "-50.0", "Einzahlung", json!({ "kind": "funds_movement" })),
        ("Trade", json!({ "id": "h1", "account_id": "a5", "date": "2026-11-08", "amount": "25.0", "currency": "EUR" })),
        ("Balance", json!({ "id": "b1", "account_id": "a1", "balance": "1.0" })),
    ]);
    let client = Client::new().await;
    assert_eq!(look(&client, "sure", json!({}), &file).await["trades"], 1);
    take(&client, "sure", json!({}), &file).await;
    assert_eq!(
        sorted(&client).await,
        [
            "2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt",
            "2026-11-03 Muster GmbH 210000 Einkommen",
            "2026-11-04 Brot -1000 Lebensmittel/Supermarkt",
            "2026-11-04 Schal -2000",
            "2026-11-05 Kreditkarte -10000 Umbuchung",
            "2026-11-06 Girokonto 10000 Umbuchung",
            "2026-11-07 Einzahlung 5000 Umbuchung",
        ]
    );
    let mut held = balances(&client).await;
    held.sort();
    assert_eq!(held, ["Altes Konto 0", "Depot 2500", "Girokonto 150025", "Kreditkarte -8000"]);
    let (giro, card) = (client.account("Girokonto").await, client.account("Kreditkarte").await);
    assert_eq!(client.booking("Kreditkarte").await["route"], json!([giro["id"], card["id"]]));
    assert_eq!(client.booking("Markthalle").await["note"], "Wocheneinkauf");
    assert_eq!(client.account("Altes Konto").await["archived"], true);
    assert_eq!(take(&client, "sure", json!({}), &file).await["known"], 7);
}

#[tokio::test]
async fn what_a_split_in_sure_leaves_open_is_kept() {
    let parts = json!({ "split_lines": [{ "id": "t1a", "amount": "10.0", "currency": "EUR", "name": "Brot" }] });
    let file = sure(&[
        sure_account("a1", "Karte", "Depository", "-30.0", "EUR", "active"),
        sure_account("a2", "Karte", "Depository", "5.0", "EUR", "active"),
        sure_booking("t1", "a1", "2026-11-04", "30.0", "Kaufhaus", parts),
    ]);
    let client = Client::new().await;
    take(&client, "sure", json!({}), &file).await;
    assert_eq!(sorted(&client).await, ["2026-11-04 Brot -1000", "2026-11-04 Kaufhaus -2000"]);
    assert_eq!(balances(&client).await, ["Karte -3000", "Karte 2 500"]);
}

#[tokio::test]
async fn foreign_money_in_an_account_of_sure_goes_by_the_rate_in_the_file() {
    let foreign = |more: Value| {
        let mut data = json!({ "currency": "USD" });
        data.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        sure(&[sure_account("a1", "Karte", "Depository", "0.0", "EUR", "active"), sure_booking("t1", "a1", "2026-11-04", "30.0", "Diner", data)])
    };
    let (_fake, client) = with_dollars().await;
    assert_eq!(refused(&client, "sure", &foreign(json!({}))).await, "currency_mixed");
    take(&client, "sure", json!({}), &foreign(json!({ "exchange_rate": 0.9 }))).await;
    assert_eq!(client.booking("Diner").await["amount"], -2700);
}

#[tokio::test]
async fn an_archive_that_is_not_from_sure_is_turned_down() {
    let client = Client::new().await;
    let account = sure_account("a1", "Karte", "Depository", "0.0", "EUR", "active");
    for file in [
        zipped(&[("all.ndjson", b"nothing")]),
        zipped(&[("all.ndjson", b"")]),
        zipped(&[("transactions.csv", b"date,name\n")]),
        zipped(&[("all.ndjson", b"{\"type\":\"Account\",\"data\":[]}")]),
        zipped(&[("all.ndjson", b"{\"type\":\"Tag\",\"data\":{}}")]),
        sure(&[account.clone(), sure_booking("t1", "a1", "2026-11-04", "viel", "Kiosk", json!({}))]),
        actual(&[ACTUAL, ACTUAL_BOOKINGS]),
    ] {
        assert_eq!(refused(&client, "sure", &file).await, "file_unknown");
    }
    let huge = sure(&[account, sure_booking("t1", "a1", "2026-11-04", "1e300", "Kiosk", json!({}))]);
    assert_eq!(refused(&client, "sure", &huge).await, "amount_too_large");
}

const CASHEW: &str = "
    CREATE TABLE wallets (wallet_pk TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, colour TEXT, date_created INTEGER NOT NULL, \"order\" INTEGER NOT NULL, currency TEXT);
    CREATE TABLE categories (category_pk TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, income INTEGER NOT NULL DEFAULT 0, main_category_pk TEXT);
    CREATE TABLE transactions (transaction_pk TEXT NOT NULL PRIMARY KEY, paired_transaction_fk TEXT, name TEXT NOT NULL, amount REAL NOT NULL, note TEXT NOT NULL,
        category_fk TEXT NOT NULL, sub_category_fk TEXT, wallet_fk TEXT NOT NULL DEFAULT '0', date_created INTEGER NOT NULL, income INTEGER NOT NULL DEFAULT 0,
        type INTEGER, paid INTEGER NOT NULL DEFAULT 0);
    INSERT INTO wallets VALUES ('0', 'Karte', NULL, 0, 0, 'eur'), ('1', 'Reise', NULL, 0, 1, 'usd'), ('2', 'Karte', NULL, 0, 2, NULL);
    INSERT INTO categories VALUES ('0', 'Balance Correction', 0, NULL), ('1', 'Essen', 0, NULL), ('1a', 'Supermarkt', 0, '1'), ('2', 'Gehalt', 1, NULL);";

const CASHEW_BOOKINGS: &str = "
    INSERT INTO transactions (transaction_pk, paired_transaction_fk, name, amount, note, category_fk, sub_category_fk, wallet_fk, date_created, paid) VALUES
        ('t1', NULL, 'Markthalle', -42.5, 'Wocheneinkauf', '1', '1a', '0', 1793620800, 1),
        ('t2', NULL, '', 2100.0, '', '2', NULL, '0', 1793707200, 1),
        ('t3', 't4', 'Transferred Balance', -100.0, '', '0', NULL, '0', 1793793600, 1),
        ('t4', NULL, 'Transferred Balance', 125.0, '', '0', NULL, '1', 1793793600, 1),
        ('t5', NULL, 'Updated Total Balance', 7.0, '', '0', NULL, '2', 1793880000, 1),
        ('t6', NULL, 'Miete', -900.0, '', '1', NULL, '0', 1793880000, 0);";

#[tokio::test]
async fn cashew_brings_its_database() {
    let file = database(&[CASHEW, CASHEW_BOOKINGS]);
    let (_fake, client) = with_dollars().await;
    let seen = look(&client, "cashew", json!({}), &file).await;
    assert_eq!(named(&seen["categories"], "Supermarkt")["group"], "Essen");
    take(&client, "cashew", json!({}), &file).await;
    assert_eq!(
        sorted(&client).await,
        [
            "2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt",
            "2026-11-03 Gehalt 210000 Einkommen/Gehalt",
            "2026-11-04 Karte 10000 Umbuchung",
            "2026-11-04 Reise -10000 Umbuchung",
            "2026-11-05 Updated Total Balance 700 Umbuchung",
        ]
    );
    assert_eq!(balances(&client).await, ["Karte 195750", "Reise 10000", "Karte 2 700"]);
    let (card, trip) = (client.account("Karte").await, client.account("Reise").await);
    assert_eq!(
        (&client.booking("Reise").await["route"], &client.booking("Karte").await["route"]),
        (&json!([card["id"], trip["id"]]), &json!([card["id"], trip["id"]]))
    );
    assert_eq!(take(&client, "cashew", json!({}), &file).await["known"], 5);
}

#[tokio::test]
async fn an_older_cashew_does_not_pair_its_transfers() {
    let older = CASHEW.replace("paired_transaction_fk TEXT, ", "");
    let bookings = "INSERT INTO transactions (transaction_pk, name, amount, note, category_fk, wallet_fk, date_created, paid) VALUES
        ('t1', 'Transferred Balance', -100.0, '', '0', '0', 1793793600, 1), ('t2', 'Transferred Balance', 100.0, '', '0', '2', 1793793600, 1);";
    let client = Client::new().await;
    take(&client, "cashew", json!({}), &database(&[&older, bookings])).await;
    let (one, two) = (client.account("Karte").await, client.account("Karte 2").await);
    assert_eq!(client.booking("Transferred Balance").await["route"], json!([one["id"], two["id"]]));
}

#[tokio::test]
async fn a_database_that_is_not_from_cashew_is_turned_down() {
    let client = Client::new().await;
    let whole = database(&[CASHEW, CASHEW_BOOKINGS]);
    let as_view = CASHEW.replace("CREATE TABLE wallets", "CREATE TABLE other").replace("INSERT INTO wallets", "INSERT INTO other")
        + "CREATE VIEW wallets AS SELECT * FROM other;";
    for file in [whole[..whole.len() / 2].to_vec(), database(&[&as_view]), database(&["CREATE TABLE notes (id TEXT);"]), zipped(&[("db.sqlite", &whole)])] {
        assert_eq!(refused(&client, "cashew", &file).await, "file_unknown");
    }
    assert_eq!(refused(&client, "cashew", &database(&[CASHEW])).await, "file_empty");
    let absurd =
        "INSERT INTO transactions (transaction_pk, name, amount, note, category_fk, date_created, paid) VALUES ('t1', '', -9e300, '', '1', 1793620800, 1);";
    assert_eq!(refused(&client, "cashew", &database(&[CASHEW, absurd])).await, "amount_too_large");
}

const SUPA: &str =
    "Id,OwnrAcctCcy,OwnrAcctIBAN,BookgDt,ValDt,Amt,AmtCcy,CdtDbtInd,RmtInf,BookgTxt,RmtdNm,RmtdAcctIBAN,BookgSts,BtchBookg,BtchId,Category,Notes\r\n";

fn supa(rows: &[&str]) -> String {
    SUPA.to_owned() + &rows.join("\r\n") + "\r\n"
}

#[tokio::test]
async fn banking4_brings_a_split_booking_once() {
    let file = supa(&[
        "1,EUR,DE02120300000000202051,2026-11-02,2026-11-02,42.50,EUR,DBIT,Karte 12,Lastschrift,Markthalle,DE89370400440532013000,BOOK,,,Leben:Supermarkt,\"Brot, Käse\"",
        "2,EUR,DE02120300000000202051,2026-11-03,2026-11-03,30.00,EUR,DBIT,Rechnung,Lastschrift,Kaufhaus,,BOOK,true,,Shopping,",
        "3,EUR,DE02120300000000202051,2026-11-03,2026-11-03,10.00,EUR,DBIT,,,Kaufhaus,,BOOK,false,2,Leben:Supermarkt,",
        "4,EUR,DE02120300000000202051,2026-11-03,2026-11-03,20.00,EUR,DBIT,,,Kaufhaus,,BOOK,false,2,Shopping:Kleidung,",
        "5,EUR,DE02120300000000202051,2026-11-04,2026-11-04,1234.00,EUR,CRDT,Lohn,Gutschrift,Muster GmbH,,,,,,",
        "6,EUR,DE02120300000000202051,,2026-12-30,9.00,EUR,DBIT,Vormerkung,,Kino,,PDNG,,,,",
        "7,EUR,DE02120300000000202051,2026-11-05,2026-11-05,1.00,EUR,DBIT,Hinweis,,Kino,,INFO,,,,",
    ]);
    let client = Client::new().await;
    let seen = look(&client, "banking4", json!({}), file.as_bytes()).await;
    assert_eq!(seen["accounts"], json!([{ "name": "DE02120300000000202051", "account": null, "count": 4 }]));
    take(&client, "banking4", json!({}), file.as_bytes()).await;
    assert_eq!(
        sorted(&client).await,
        [
            "2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt",
            "2026-11-03 Kaufhaus -1000 Lebensmittel/Supermarkt",
            "2026-11-03 Kaufhaus -2000",
            "2026-11-04 Muster GmbH 123400 Einkommen",
        ]
    );
    let booking = client.booking("Markthalle").await;
    assert_eq!((&booking["purpose"], &booking["note"]), (&json!("Karte 12"), &json!("Brot, Käse")));
    assert_eq!(take(&client, "banking4", json!({}), file.as_bytes()).await["known"], 4);
}

#[tokio::test]
async fn parts_of_a_booking_in_banking4_may_come_alone_or_leave_something_open() {
    let part =
        |id: &str, amount: &str, of: &str| format!("{id},EUR,DE02120300000000202051,2026-11-03,2026-11-03,{amount},EUR,DBIT,,,Kaufhaus,,BOOK,false,{of},,");
    let open = "w,EUR,DE02120300000000202051,2026-11-03,2026-11-03,30.00,EUR,DBIT,,,Ganzes,,BOOK,true,,,";
    let client = Client::new().await;
    take(&client, "banking4", json!({}), supa(&[open, &part("a", "10.00", "w"), &part("b", "5.00", "")]).as_bytes()).await;
    assert_eq!(client.account("DE02120300000000202051").await["balance"], -3500);
}

#[tokio::test]
async fn transfers_between_accounts_in_banking4_are_tied_by_their_ibans() {
    let row =
        |id: &str, own: &str, other: &str, way: &str| format!("{id},EUR,{own},2026-11-03,2026-11-03,50.00,EUR,{way},Sparen,,Alex Beispiel,{other},BOOK,,,,");
    let (giro, save) = ("DE02120300000000202051", "DE89370400440532013000");
    let file = supa(&[&row("1", giro, save, "DBIT"), &row("2", save, giro, "CRDT")]);
    let client = Client::new().await;
    take(&client, "banking4", json!({}), file.as_bytes()).await;
    let (giro, save) = (client.account(giro).await, client.account(save).await);
    for booking in client.bookings().await {
        assert_eq!(booking["route"], json!([giro["id"], save["id"]]));
    }
}

#[tokio::test]
async fn banking4_also_writes_tabs_and_json() {
    let tabs = "OwnrAcctNo\tBookgDt\tAmt\tAmtCcy\tCdtDbtInd\tRmtdNm\tRmtInf\n4711\t2026-11-02\t42.5\tEUR\tDBIT\t\"Markt\\thalle\tBrot\\nK\\u00e4se \\\\ \\x\n";
    let client = Client::new().await;
    take(&client, "banking4", json!({}), tabs.as_bytes()).await;
    assert_eq!(client.booking("\"Markt halle").await["purpose"], "Brot\nKäse \\ x");
    assert_eq!(balances(&client).await, ["4711 -4250"]);

    let entries = json!([
        { "BookgDt": "2026-11-02", "Amt": "42.50", "AmtCcy": "EUR", "CdtDbtInd": "DBIT", "RmtdNm": "Markthalle" },
        { "BookgDt": "2026-11-05", "Amt": 7, "AmtCcy": "EUR", "CdtDbtInd": "CRDT", "RmtdNm": "Kino", "BtchBookg": null },
    ]);
    let statement = json!({
        "Acct": { "AcctIBAN": "DE02120300000000202051", "AcctCcy": "EUR" },
        "Bals": [
            { "BalTpCd": "OPBD", "BalAmt": "1.00", "BalCdtDbtInd": "CRDT", "BalDt": "2026-11-01" },
            { "BalTpCd": "CLBD", "BalAmt": "250.00", "BalCdtDbtInd": "DBIT", "BalDt": "2026-11-05" },
        ],
        "Ntrys": entries,
    });
    for (file, held) in [(statement, "DE02120300000000202051 -25000"), (entries, "Banking4 -3550")] {
        let client = Client::new().await;
        take(&client, "banking4", json!({}), file.to_string().as_bytes()).await;
        assert_eq!(sorted(&client).await, ["2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt", "2026-11-05 Kino 700 Einkommen"]);
        assert_eq!(balances(&client).await, [held]);
    }
}

#[tokio::test]
async fn a_file_that_is_not_from_banking4_is_turned_down() {
    let client = Client::new().await;
    let row = |amount: &str, way: &str| supa(&[&format!("1,EUR,,2026-11-02,2026-11-02,{amount},EUR,{way},,,Kiosk,,BOOK,,,,")]);
    let payees = "RmtdNm,RmtdAcctIBAN\r\nMuster GmbH,DE89370400440532013000\r\n";
    for file in
        [row("viel", "DBIT"), row("5.00", "MAL"), payees.to_owned(), "[1, 2]".into(), "{}".into(), "[".repeat(100_000), json!([{ "Amt": "1" }]).to_string()]
    {
        assert_eq!(refused(&client, "banking4", file.as_bytes()).await, "file_unknown", "{}", &file[..file.len().min(300)]);
    }
    assert_eq!(refused(&client, "banking4", SUPA.as_bytes()).await, "file_empty");
    assert_eq!(refused(&client, "banking4", "{\"a\":".repeat(1_000_000).as_bytes()).await, "file_too_large");
}

/// The accounts of a book as `id name kind parent`, with what else belongs in them.
const GNUCASH_ACCOUNTS: &[(&str, &str, &str, &str)] = &[
    ("root", "Root Account", "ROOT", ""),
    ("aktiva", "Aktiva", "ASSET", "root"),
    ("giro", "Girokonto", "BANK", "aktiva"),
    ("save", "Tagesgeld", "BANK", "aktiva"),
    ("old", "Alte Karte", "CREDIT", "aktiva"),
    ("trip", "Reise", "CASH", "aktiva"),
    ("depot", "Fonds", "STOCK", "aktiva"),
    ("eigen", "Anfangsbestand", "EQUITY", "root"),
    ("ertrag", "Erträge", "INCOME", "root"),
    ("lohn", "Gehalt", "INCOME", "ertrag"),
    ("aufwand", "Aufwendungen", "EXPENSE", "root"),
    ("essen", "Essen", "EXPENSE", "aufwand"),
    ("markt", "Supermarkt", "EXPENSE", "essen"),
    ("kleid", "Kleidung", "EXPENSE", "aufwand"),
    ("tausch", "Trading", "TRADING", "root"),
];

/// Splits as `account value quantity`, in cents.
type Splits<'a> = &'a [(&'a str, i64, i64)];

const GNUCASH_BOOKINGS: &[(&str, &str, &str, Splits)] = &[
    ("t1", "2026-11-01", "Anfangsbestand", &[("giro", 50000, 50000), ("eigen", -50000, -50000)]),
    ("t2", "2026-11-02", "Markthalle", &[("markt", 4250, 4250), ("giro", -4250, -4250)]),
    ("t3", "2026-11-03", "Kaufhaus", &[("markt", 1000, 1000), ("kleid", 2000, 2000), ("giro", -3000, -3000)]),
    ("t4", "2026-11-04", "Muster GmbH", &[("giro", 200000, 200000), ("save", 10000, 10000), ("lohn", -210000, -210000)]),
    ("t5", "2026-11-05", "Wechselstube", &[("giro", -8000, -8000), ("trip", 8000, 10000), ("tausch", -8000, -10000), ("tausch", 8000, 8000)]),
    ("t6", "2026-11-06", "Fondskauf", &[("giro", -10100, -10100), ("depot", 10000, 500), ("kleid", 100, 100)]),
    ("t7", "2026-11-07", "Umgliederung", &[("markt", 500, 500), ("kleid", -500, -500)]),
    ("t8", "2026-11-08", "Kiosk", &[("old", -700, -700), ("markt", 700, 700)]),
];

fn gnucash_commodity(account: &str) -> Option<(&'static str, &'static str)> {
    match account {
        "root" => None,
        "trip" => Some(("CURRENCY", "USD")),
        "depot" => Some(("FUND", "WELT")),
        _ => Some(("CURRENCY", "EUR")),
    }
}

fn gnucash_xml(accounts: &[(&str, &str, &str, &str)], bookings: &[(&str, &str, &str, Splits)]) -> String {
    let slot = |key: &str, value: &str| format!("<slot><slot:key>{key}</slot:key><slot:value type=\"string\">{value}</slot:value></slot>");
    let account = |&(id, name, kind, parent): &(&str, &str, &str, &str)| {
        let commodity =
            gnucash_commodity(id).map(|(space, code)| format!("<act:commodity><cmdty:space>{space}</cmdty:space><cmdty:id>{code}</cmdty:id></act:commodity>"));
        let slots = match id {
            "old" => slot("hidden", "true"),
            "eigen" => slot("equity-type", "opening-balance"),
            _ => String::new(),
        };
        let parent = if parent.is_empty() { String::new() } else { format!("<act:parent type=\"guid\">{parent}</act:parent>") };
        format!(
            "<gnc:account version=\"2.0.0\"><act:name>{name}</act:name><act:id type=\"guid\">{id}</act:id><act:type>{kind}</act:type>{}<act:slots>{slots}</act:slots>{parent}</gnc:account>\n",
            commodity.unwrap_or_default()
        )
    };
    let booking = |(id, day, name, splits): &(&str, &str, &str, Splits)| {
        let splits: String = splits
            .iter()
            .enumerate()
            .map(|(i, (account, value, quantity))| {
                format!(
                    "<trn:split><split:id type=\"guid\">{id}s{i}</split:id><split:value>{value}/100</split:value><split:quantity>{}/1000</split:quantity><split:account type=\"guid\">{account}</split:account></trn:split>",
                    quantity * 10
                )
            })
            .collect();
        format!(
            "<gnc:transaction version=\"2.0.0\"><trn:id type=\"guid\">{id}</trn:id><trn:currency><cmdty:space>CURRENCY</cmdty:space><cmdty:id>EUR</cmdty:id></trn:currency>
             <trn:date-posted><ts:date>{day} 10:59:00 +0000</ts:date></trn:date-posted><trn:date-entered><ts:date>2026-12-01 09:00:00 +0000</ts:date></trn:date-entered>
             <trn:description>{name}</trn:description><trn:slots>{}</trn:slots><trn:splits>{splits}</trn:splits></gnc:transaction>\n",
            slot("notes", &format!("Beleg &amp; {id}"))
        )
    };
    let (accounts, bookings): (String, String) = (accounts.iter().map(account).collect(), bookings.iter().map(booking).collect());
    let template = "<gnc:template-transactions><gnc:account version=\"2.0.0\"><act:name>Template Root</act:name><act:id type=\"guid\">x</act:id><act:type>ROOT</act:type></gnc:account>
        <gnc:transaction version=\"2.0.0\"><trn:id type=\"guid\">y</trn:id><trn:date-posted><ts:date>2026-11-09 10:59:00 +0000</ts:date></trn:date-posted><trn:description>Vorlage</trn:description>
        <trn:splits><trn:split><split:id type=\"guid\">z</split:id><split:value>-100/100</split:value><split:quantity>-100/100</split:quantity><split:account type=\"guid\">giro</split:account></trn:split></trn:splits></gnc:transaction></gnc:template-transactions>";
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\" ?>\n<gnc-v2 xmlns:gnc=\"http://www.gnucash.org/XML/gnc\" xmlns:act=\"http://www.gnucash.org/XML/act\">\n<gnc:count-data cd:type=\"book\">1</gnc:count-data>\n
         <gnc:book version=\"2.0.0\">\n{accounts}{bookings}{template}</gnc:book>\n</gnc-v2>\n"
    )
}

fn gnucash_database(accounts: &[(&str, &str, &str, &str)], bookings: &[(&str, &str, &str, Splits)]) -> Vec<u8> {
    let mut sql = "CREATE TABLE books (guid TEXT PRIMARY KEY, root_account_guid TEXT, root_template_guid TEXT);
        CREATE TABLE commodities (guid TEXT PRIMARY KEY, namespace TEXT, mnemonic TEXT);
        CREATE TABLE accounts (guid TEXT PRIMARY KEY, name TEXT, account_type TEXT, commodity_guid TEXT, parent_guid TEXT, hidden INTEGER, placeholder INTEGER);
        CREATE TABLE transactions (guid TEXT PRIMARY KEY, currency_guid TEXT, num TEXT, post_date TEXT, enter_date TEXT, description TEXT);
        CREATE TABLE splits (guid TEXT PRIMARY KEY, tx_guid TEXT, account_guid TEXT, memo TEXT, value_num BIGINT, value_denom BIGINT, quantity_num BIGINT, quantity_denom BIGINT);
        CREATE TABLE slots (id INTEGER PRIMARY KEY, obj_guid TEXT, name TEXT, slot_type INTEGER, string_val TEXT, gdate_val TEXT);
        INSERT INTO books VALUES ('b', 'root', 'x');
        INSERT INTO accounts VALUES ('x', 'Template Root', 'ROOT', NULL, NULL, 0, 0), ('xa', 'giro', 'BANK', 'EUR', 'x', 0, 0);
        INSERT INTO commodities VALUES ('EUR', 'CURRENCY', 'EUR'), ('USD', 'CURRENCY', 'USD'), ('WELT', 'FUND', 'WELT');
        INSERT INTO transactions VALUES ('y', 'EUR', '', '2026-11-09 10:59:00', '', 'Vorlage');
        INSERT INTO splits VALUES ('z', 'y', 'xa', '', -100, 100, -100, 100);
        INSERT INTO slots (obj_guid, name, slot_type, string_val) VALUES ('eigen', 'equity-type', 4, 'opening-balance');"
        .to_owned();
    let quoted = |text: &str| if text.is_empty() { "NULL".to_owned() } else { format!("'{text}'") };
    for (id, name, kind, parent) in accounts {
        let commodity = quoted(gnucash_commodity(id).map_or("", |c| c.1));
        sql += &format!("INSERT INTO accounts VALUES ('{id}', '{name}', '{kind}', {commodity}, {}, {}, 0);", quoted(parent), i32::from(*id == "old"));
    }
    for (id, day, name, splits) in bookings {
        // The day in the slot counts, as the time may be that of another zone.
        sql += &format!("INSERT INTO transactions VALUES ('{id}', 'EUR', '', '20261231105900', '2026-12-01 09:00:00', '{name}');");
        sql += &format!("INSERT INTO slots (obj_guid, name, slot_type, gdate_val) VALUES ('{id}', 'date-posted', 10, '{}');", day.replace('-', ""));
        sql += &format!("INSERT INTO slots (obj_guid, name, slot_type, string_val) VALUES ('{id}', 'notes', 4, 'Beleg & {id}');");
        for (i, (account, value, quantity)) in splits.iter().enumerate() {
            sql += &format!("INSERT INTO splits VALUES ('{id}s{i}', '{id}', '{account}', '', {value}, 100, {}, 1000);", quantity * 10);
        }
    }
    database(&[&sql])
}

fn gzipped(bytes: &[u8]) -> Vec<u8> {
    let mut packed = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    packed.write_all(bytes).unwrap();
    packed.finish().unwrap()
}

#[tokio::test]
async fn gnucash_is_read_from_all_the_files_it_saves() {
    let xml = gnucash_xml(GNUCASH_ACCOUNTS, GNUCASH_BOOKINGS);
    for file in [xml.clone().into_bytes(), gzipped(xml.as_bytes()), gnucash_database(GNUCASH_ACCOUNTS, GNUCASH_BOOKINGS)] {
        let (_fake, client) = with_dollars().await;
        let seen = look(&client, "gnucash", json!({}), &file).await;
        assert_eq!(seen["trades"], 1);
        assert_eq!((&named(&seen["categories"], "Supermarkt")["group"], &named(&seen["categories"], "Kleidung")["group"]), (&json!("Essen"), &json!("")));
        let done = take(&client, "gnucash", json!({}), &file).await;
        assert_eq!(
            sorted(&client).await,
            [
                "2026-11-02 Markthalle -4250 Lebensmittel/Supermarkt",
                "2026-11-03 Kaufhaus -1000 Lebensmittel/Supermarkt",
                "2026-11-03 Kaufhaus -2000",
                "2026-11-04 Girokonto 10000 Umbuchung",
                "2026-11-04 Muster GmbH 210000 Einkommen/Gehalt",
                "2026-11-04 Tagesgeld -10000 Umbuchung",
                "2026-11-05 Girokonto 8000 Umbuchung",
                "2026-11-05 Reise -8000 Umbuchung",
                "2026-11-06 Fondskauf -100",
                "2026-11-06 Fondskauf -10000 Umbuchung",
                "2026-11-08 Kiosk -700 Lebensmittel/Supermarkt",
            ]
        );
        let mut held = balances(&client).await;
        held.sort();
        assert_eq!(held, ["Alte Karte -700", "Girokonto 224650", "Reise 8000", "Tagesgeld 10000"]);
        assert_eq!(client.account("Alte Karte").await["archived"], true);
        let markt = client.booking("Markthalle").await;
        assert_eq!(markt["note"], "Beleg & t2");
        let again = take(&client, "gnucash", json!({}), &file).await;
        assert_eq!((&again["added"], &again["known"]), (&json!(0), &done["added"]));
    }
}

#[tokio::test]
async fn one_opening_booking_in_gnucash_may_fill_several_accounts() {
    let bookings: &[(&str, &str, &str, Splits)] = &[
        ("t1", "2026-11-01", "Eröffnung", &[("giro", 50000, 50000), ("save", 70000, 70000), ("eigen", -120000, -120000)]),
        ("t2", "2026-11-02", "Kiosk", &[("giro", -500, -500), ("markt", 500, 500)]),
    ];
    let client = Client::new().await;
    take(&client, "gnucash", json!({}), gnucash_xml(GNUCASH_ACCOUNTS, bookings).as_bytes()).await;
    assert_eq!(sorted(&client).await, ["2026-11-02 Kiosk -500 Lebensmittel/Supermarkt"]);
    let mut held = balances(&client).await;
    held.sort();
    assert_eq!(held, ["Girokonto 49500", "Tagesgeld 70000"]);
}

#[tokio::test]
async fn accounts_of_one_name_in_gnucash_carry_the_one_above_them() {
    let mut accounts = GNUCASH_ACCOUNTS.to_vec();
    accounts.extend([("haus", "Haus", "ASSET", "aktiva"), ("giro2", "Girokonto", "BANK", "haus"), ("giro3", "Girokonto", "BANK", "haus")]);
    let paid = |id, account| (id, "2026-11-02", "Kiosk", [(account, -500_i64, -500_i64), ("markt", 500, 500)]);
    let paid = [paid("t1", "giro"), paid("t2", "giro2"), paid("t3", "giro3")];
    let bookings: Vec<(&str, &str, &str, Splits)> = paid.iter().map(|(id, day, name, splits)| (*id, *day, *name, &splits[..])).collect();
    let client = Client::new().await;
    take(&client, "gnucash", json!({}), gnucash_xml(&accounts, &bookings).as_bytes()).await;
    assert_eq!(balances(&client).await, ["Aktiva:Girokonto -500", "Haus:Girokonto -500", "Haus:Girokonto 2 -500"]);
}

#[tokio::test]
async fn a_gnucash_booking_that_does_not_add_up_keeps_what_the_account_says() {
    let bookings: &[(&str, &str, &str, Splits)] = &[
        ("t1", "2026-11-02", "Kiosk", &[("giro", -500, -500), ("markt", 300, 300)]),
        ("t2", "2026-11-03", "Kursgewinn", &[("trip", 0, 250), ("lohn", 0, -250)]),
    ];
    let (_fake, client) = with_dollars().await;
    take(&client, "gnucash", json!({}), gnucash_xml(GNUCASH_ACCOUNTS, bookings).as_bytes()).await;
    assert_eq!(sorted(&client).await, ["2026-11-02 Kiosk -200", "2026-11-02 Kiosk -300 Lebensmittel/Supermarkt", "2026-11-03 Kursgewinn 200 Einkommen"]);
    assert_eq!(balances(&client).await, ["Girokonto -500", "Reise 200"]);
}

#[tokio::test]
async fn a_file_that_is_not_from_gnucash_is_turned_down() {
    let client = Client::new().await;
    let xml = gnucash_xml(GNUCASH_ACCOUNTS, GNUCASH_BOOKINGS);
    let mut circle = GNUCASH_ACCOUNTS.to_vec();
    circle.extend([("rund", "Rund", "EXPENSE", "rund2"), ("rund2", "Rund", "EXPENSE", "rund")]);
    let deep = format!("<gnc-v2><gnc:book><gnc:transaction>{}", "<a>".repeat(100_000));
    for file in [
        xml.as_bytes()[..xml.len() / 2].to_vec(),
        gzipped(xml.as_bytes())[..400].to_vec(),
        gzipped(b"nothing"),
        b"<html><body></body></html>".to_vec(),
        b"<gnc-v2></gnc-v2>".to_vec(),
        deep.into_bytes(),
        xml.replace("-4250/100", "-4250/0").into_bytes(),
        database(&[CASHEW, CASHEW_BOOKINGS]),
    ] {
        assert_eq!(refused(&client, "gnucash", &file).await, "file_unknown", "{}", String::from_utf8_lossy(&file[..file.len().min(80)]));
    }
    let round: &[(&str, &str, &str, Splits)] = &[("t1", "2026-11-02", "Kiosk", &[("giro", -500, -500), ("rund", 500, 500)])];
    assert_eq!(refused(&client, "gnucash", gnucash_xml(&circle, round).as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "gnucash", gnucash_xml(GNUCASH_ACCOUNTS, &[]).as_bytes()).await, "file_empty");
    assert_eq!(refused(&client, "gnucash", &gzipped(&vec![b' '; 201 << 20])).await, "file_too_large");
    let absurd: &[(&str, &str, &str, Splits)] =
        &[("t1", "2026-11-02", "Kiosk", &[("giro", i64::MIN / 10, i64::MIN / 10), ("markt", i64::MAX / 10, i64::MAX / 10)])];
    assert_eq!(refused(&client, "gnucash", gnucash_xml(GNUCASH_ACCOUNTS, absurd).as_bytes()).await, "amount_too_large");
}

#[tokio::test]
async fn a_long_text_that_counts_for_every_booking_is_turned_down() {
    let long = "a".repeat(2 << 20);
    let payee = format!("!Type:Bank\nD11/14'26\nT-100.00\nP{long}\n{}^\n", "SEssen\n$-1.00\n".repeat(100));
    let account = format!("!Account\nN{long}\n^\n!Type:Bank\n{}", "D11/14'26\nT-1.00\nPKiosk\n^\n".repeat(100));

    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let cell = "a".repeat(32_000);
    for (row, name) in std::iter::once("Datum").chain(std::iter::repeat_n(cell.as_str(), 7000)).enumerate() {
        sheet.write(row as u32, 0, name).unwrap();
    }

    let parts: Vec<Value> = (0..100).map(|i| json!({ "id": format!("p{i}"), "amount": "1.0", "currency": "EUR" })).collect();
    let archive = sure(&[
        sure_account("a1", &long, "Depository", "0.0", "EUR", "active"),
        sure_booking("t1", "a1", "2026-11-04", "100.0", "Kiosk", json!({ "split_lines": parts })),
    ]);

    let entry = json!({ "BookgDt": "2026-11-02", "Amt": "1.00", "AmtCcy": "EUR", "CdtDbtInd": "DBIT", "RmtdNm": "Kiosk" });
    let statement = json!({ "Acct": { "AcctNo": long }, "Ntrys": vec![entry; 100] }).to_string();

    let client = Client::new().await;
    for (from, file) in [
        ("quicken", payee.into_bytes()),
        ("quicken", account.into_bytes()),
        ("tabelle", book.save_to_buffer().unwrap()),
        ("sure", archive),
        ("banking4", statement.into_bytes()),
    ] {
        assert!(file.len() < 5 << 20);
        assert_eq!(refused(&client, from, &file).await, "file_too_large", "{from}");
    }
}

#[tokio::test]
async fn texts_of_nothing_but_marks_are_turned_down() {
    let client = Client::new().await;
    let splits = format!("!Type:Bank\nD11/14'26\nT-1.00\n{}^\n", "S\n".repeat(200_001));
    for (from, file) in
        [("quicken", splits), ("ezbookkeeping", ",".repeat(6_100_000)), ("banking4", "\t".repeat(6_100_000)), ("tabelle", "\t".repeat(6_100_000))]
    {
        assert_eq!(refused(&client, from, file.as_bytes()).await, "file_too_large", "{from}");
    }
}

#[tokio::test]
async fn a_category_of_nothing_but_slashes_is_cut() {
    let file = format!("!Type:Cat\nNEssen\n^\n!Type:Bank\nD11/14'26\nT-1.00\nPKiosk\nL{}\n^\n", "/".repeat(300_000));
    let seen = look(&Client::new().await, "quicken", json!({}), file.as_bytes()).await;
    assert_eq!(seen["categories"][0]["name"].as_str().unwrap().len(), 500);
}

#[tokio::test]
async fn the_long_texts_of_a_budget_or_a_book_are_cut() {
    let long = "a".repeat(20_000);
    let booking = format!(
        "INSERT INTO transactions (id, acct, description, imported_description, amount, date, notes) VALUES ('u1', 'a1', 'p1', '{long}', -100, 20261201, '{long}');"
    );
    let client = Client::new().await;
    take(&client, "actual", json!({}), &actual(&[ACTUAL, &booking])).await;
    let seen = client.bookings().await[0].clone();
    assert_eq!((seen["purpose"].as_str().unwrap().len(), seen["note"].as_str().unwrap().len()), (500, 5000));

    let bookings: &[(&str, &str, &str, Splits)] = &[("t1", "2026-11-02", &long, &[("markt", 500, 500), ("giro", -500, -500)])];
    let client = Client::new().await;
    take(&client, "gnucash", json!({}), gnucash_xml(GNUCASH_ACCOUNTS, bookings).replace("Beleg", &long).as_bytes()).await;
    let seen = client.bookings().await[0].clone();
    assert_eq!((seen["name"].as_str().unwrap().len(), seen["note"].as_str().unwrap().len()), (500, 5000));
}

fn changed(file: &[u8], sql: &str) -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    db.deserialize_read_exact("main", file, file.len(), false).unwrap();
    db.execute_batch(sql).unwrap();
    db
}

#[tokio::test]
async fn a_currency_that_is_there_twice_in_gnucash_doubles_no_account() {
    let twice = "DROP TABLE commodities; CREATE TABLE commodities (guid TEXT, namespace TEXT, mnemonic TEXT);
        INSERT INTO commodities VALUES ('EUR', 'CURRENCY', 'EUR'), ('EUR', 'CURRENCY', 'EUR'), ('EUR', 'CURRENCY', 'EUR');";
    let file = changed(&gnucash_database(GNUCASH_ACCOUNTS, &GNUCASH_BOOKINGS[..3]), twice).serialize("main").unwrap().to_vec();
    let client = Client::new().await;
    take(&client, "gnucash", json!({}), &file).await;
    assert_eq!(balances(&client).await, ["Girokonto 42750"]);
}

#[tokio::test]
async fn damaged_notes_in_gnucash_are_turned_down() {
    let mut db = changed(&gnucash_database(GNUCASH_ACCOUNTS, GNUCASH_BOOKINGS), "VACUUM");
    let page = |sql| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap() as usize;
    let begin = (page("SELECT rootpage FROM sqlite_schema WHERE name = 'slots'") - 1) * page("PRAGMA page_size");
    let mut file = db.serialize("main").unwrap().to_vec();
    assert_eq!(file[begin], 13, "a page of rows");
    // The second row lies where the first one is.
    file.copy_within(begin + 8..begin + 10, begin + 10);
    assert_eq!(refused(&Client::new().await, "gnucash", &file).await, "file_unknown");
}

#[tokio::test]
async fn many_moves_of_the_same_amount_on_one_day_are_tied_in_pairs() {
    let (head, _) = WALLET.split_once('\n').unwrap();
    let side = |account: &str, kind: &str| format!("{account};Transfer, withdraw;EUR;100;100;{kind};Cash;;2026-12-01 10:15:00;true;;\n").repeat(300);
    let client = Client::new().await;
    take(&client, "wallet", json!({}), format!("{head}\n{}{}", side("Haushalt", "Expense"), side("Reserve", "Income")).as_bytes()).await;
    let route = json!([client.account("Haushalt").await["id"], client.account("Reserve").await["id"]]);
    let bookings = client.bookings().await;
    assert_eq!((bookings.len(), bookings.iter().filter(|b| b["route"] == route).count()), (600, 600));
}

#[tokio::test]
async fn more_categories_than_anybody_has_are_turned_down() {
    let client = Client::new().await;
    let lines: String = (0..=5000).map(|n| format!("01.12.2026;Kiosk;-1,00;Sorte {n}\n")).collect();
    let file = format!("Tag;Name;Betrag;Kategorie\n{lines}");
    assert_eq!(refused(&client, "tabelle", file.as_bytes()).await, "categories_too_many");

    let choice = |n: usize| json!({ "group": "", "name": n.to_string(), "place": null });
    let choices = json!({ "places": (0..=5000).map(choice).collect::<Vec<_>>() });
    let (status, answer) =
        client.upload("/move-in/look?from=tabelle", &[("choices", &choices.to_string())], "Tag;Name;Betrag\n01.12.2026;Kiosk;-1,00\n".as_bytes()).await;
    assert_eq!((status.as_u16(), &answer["error"]), (422, &json!("form_unclear")));
}

#[tokio::test]
async fn a_day_nobody_can_mean_stays_behind_like_one_nobody_can_read() {
    let client = Client::new().await;
    let file = "Datum;Name;Betrag\n0001-01-01;Unbekannt;-1,00\n01.12.2026;Kiosk;-5,00\n3000-01-01;Bar;-2,00\n";
    let seen = look(&client, "tabelle", json!({}), file.as_bytes()).await;
    assert_eq!((&seen["count"], &seen["from"], &seen["to"], &seen["undated"]), (&json!(1), &json!("2026-12-01"), &json!("2026-12-01"), &json!(2)));
    table(&client, file).await;
    assert_eq!(lines(&client).await, ["2026-12-01 Kiosk -500"]);
    assert_eq!(refused(&client, "tabelle", b"Datum;Name;Betrag\n0001-01-01;Unbekannt;-1,00\n").await, "days_unclear");
}

#[tokio::test]
async fn a_typed_name_has_an_end_and_a_long_note_is_cut() {
    let client = Client::new().await;
    let file = format!("Datum;Name;Betrag;Notiz\n01.12.2026;Kiosk;-5,00;{}\n", "ä".repeat(30_000));
    let called = |length: usize| json!({ "accounts": [{ "name": "", "to": null, "as": "a".repeat(length) }] });
    let (_, answer) = client.upload("/move-in?from=tabelle", &[("choices", &called(201).to_string())], file.as_bytes()).await;
    assert_eq!(answer, json!({ "error": "text_too_long" }));

    take(&client, "tabelle", called(200), file.as_bytes()).await;
    assert_eq!(client.account(&"a".repeat(200)).await["balance"], -500);
    assert_eq!(client.booking("Kiosk").await["note"].as_str().unwrap().chars().count(), 20_000);
}
