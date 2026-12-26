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
    for from in ["finanzblick", "moneymanager", "monefy", "actual", "lexware", "quicken"] {
        for file in [WALLET.as_bytes(), b"PK\x03\x04nothing", b"", b"SQLite format 3\0"] {
            assert_eq!(refused(&client, from, file).await, "file_unknown", "{from}");
        }
    }
    assert_eq!(refused(&client, "monefy", FINANZBLICK.as_bytes()).await, "file_unknown");
    assert_eq!(refused(&client, "finanzblick", FINANZBLICK.as_bytes()).await, "file_empty");
    assert_eq!(refused(&client, "lexware", shares.as_bytes()).await, "file_empty");
}
