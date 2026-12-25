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
    take(&client, "tabelle", json!({}), "Tag;Name;Betrag;Konto\n05.12.2026;Kino;-10,00;Giro\n".as_bytes()).await;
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
    take(&partner, "tabelle", json!({ "accounts": [{ "name": "", "to": giro }] }), file.as_bytes()).await;
    assert_eq!(client.booking("Kino").await["account"], giro);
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
