mod common;

use axum::http::StatusCode;
use common::{Client, Fake, named};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use serde_json::{Value, json};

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
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [giro] })).await;
    let partner = client.accept(&code, "ein anderes Wort").await;
    assert_eq!(refused(&partner, "wallet", WALLET.as_bytes()).await, "owner_only");
    let file = "Tag;Name;Betrag\n30.11.2026;Kino;-10,00\n";
    assert_eq!(look(&partner, "tabelle", json!({}), file.as_bytes()).await["accounts"][0]["account"], Value::Null);
    assert_eq!(refused(&partner, "tabelle", file.as_bytes()).await, "owner_only");
    take(&partner, "tabelle", json!({ "accounts": [{ "name": "", "to": giro }] }), file.as_bytes()).await;
    assert_eq!(client.booking("Kino").await["account"], giro);
    client.act(json!({ "do": "sees", "sees": [] })).await;
    let (_, answer) = partner.upload("/move-in/look?from=tabelle", &[], file.as_bytes()).await;
    assert_eq!(answer["error"], "owner_only", "without an account there is nothing to choose");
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
