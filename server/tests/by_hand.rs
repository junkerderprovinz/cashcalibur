//! What somebody entered by hand or brought from another app, met by the
//! statements of the bank.

mod common;

use axum::http::StatusCode;
use common::{Client, named};
use serde_json::{Value, json};

const IBAN: &str = "DE02120300000000202051";

/// Lines of `day;name;amount;balance` as a file of the bank.
fn statement(lines: &[&str]) -> String {
    let lines: String = lines.iter().map(|l| format!("{IBAN};{l}\n")).collect();
    format!("Auftragskonto;Buchungstag;Name;Betrag;Saldo\n{lines}")
}

async fn read(c: &Client, account: &str, lines: &[&str]) -> Value {
    let id = c.account(account).await["id"].as_str().unwrap().to_owned();
    c.file(&format!("account={id}"), statement(lines).as_bytes()).await
}

async fn add(c: &Client, name: &str, amount: i64, day: &str, category: &str, note: &str) -> Value {
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "category": category, "day": day, "note": note })).await
}

async fn balance(c: &Client) -> i64 {
    c.account("Giro").await["balance"].as_i64().unwrap()
}

async fn worth(c: &Client, month: &str) -> i64 {
    let state = c.state().await;
    state["worth"].as_array().unwrap().iter().find(|w| w["month"] == month).unwrap()["value"].as_i64().unwrap()
}

/// Every booking as `day name amount category note`.
async fn lines(c: &Client) -> Vec<String> {
    let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    c.bookings()
        .await
        .iter()
        .map(|b| format!("{} {} {} {} {}", text(&b["day"]), text(&b["name"]), b["amount"], text(&b["category"]), text(&b["note"])))
        .collect()
}

const OUTBANK: &str = "#;Account;Date;Value Date;Amount;Currency;Name;Number;Bank;Reason;Category;Subcategory;Tags;Note\n\
    1;DE02120300000000202051;12/10/26;12/10/26;-20,00;EUR;Kiosk;;;;Freizeit;;;Eis\n\
    2;DE02120300000000202051;12/12/26;12/12/26;-50,00;EUR;Edeka;;;;Lebensmittel;;;\n\
    3;DE02120300000000202051;12/15/26;12/15/26;-9,99;EUR;Musik;;;;Freizeit;;;\n";

async fn move_in(c: &Client, from: &str, file: &str) -> Value {
    let (status, answer) = c.upload(&format!("/move-in?from={from}"), &[], file.as_bytes()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["result"].clone()
}

#[tokio::test]
async fn an_account_nobody_has_named_a_kind_for_gets_the_likeliest() {
    let c = Client::new().await;
    let likely = [
        ("Haushalt", None, "bar"),
        ("Mein Sparbuch", None, "sparen"),
        ("Sparkasse", None, "bar"),
        ("Sparda-Bank", Some("Hafenbank"), "giro"),
        ("Sparkasse Tagesgeld", None, "sparen"),
        ("Karte", Some("Hafenbank"), "giro"),
    ];
    for (name, bank, kind) in likely {
        c.act(json!({ "do": "addAccount", "name": name, "bank": bank })).await;
        assert_eq!(c.account(name).await["kind"], kind);
    }
    let id = c.account("Haushalt").await["id"].clone();
    c.act(json!({ "do": "patchAccount", "id": id, "kind": "giro" })).await;
    assert_eq!(c.account("Haushalt").await["kind"], "giro");
}

#[tokio::test]
async fn what_an_account_is_said_to_be_decides_its_kind() {
    let c = Client::new().await;
    let looks = async |name: &str| {
        let a = c.account(name).await;
        (a["kind"].as_str().unwrap().to_owned(), a["sort"].as_str().map(str::to_owned))
    };
    let of = |kind: &str, sort: &str| (kind.to_owned(), Some(sort.to_owned()));
    let card = c.act(json!({ "do": "addAccount", "name": "Gold", "sort": "kreditkarte", "balance": -31300 })).await;
    assert_eq!((looks("Gold").await, &c.account("Gold").await["balance"]), (of("giro", "kreditkarte"), &json!(-31300)));
    c.act(json!({ "do": "patchAccount", "id": card, "sort": "kaution" })).await;
    assert_eq!(looks("Gold").await, of("sparen", "kaution"));
    c.act(json!({ "do": "patchAccount", "id": card, "name": "Tagesgeld" })).await;
    assert_eq!(looks("Tagesgeld").await, of("sparen", "kaution"), "what was said counts, whatever the name");
    c.act(json!({ "do": "patchAccount", "id": card, "kind": "giro" })).await;
    assert_eq!(looks("Tagesgeld").await, ("giro".to_owned(), None), "a name says nothing against the kind");
    c.act(json!({ "do": "patchAccount", "id": card, "kind": null })).await;
    assert_eq!(looks("Tagesgeld").await, of("sparen", "tagesgeld"));
    assert_eq!(c.refused(json!({ "do": "patchAccount", "id": card, "sort": "zauber" })).await, "sort_unknown");
    assert_eq!(c.refused(json!({ "do": "addAccount", "name": "Neu", "sort": "zauber" })).await, "sort_unknown");
}

#[tokio::test]
async fn the_bank_takes_over_what_came_from_another_app() {
    let c = Client::new().await;
    move_in(&c, "outbank", OUTBANK).await;
    let bank = [
        "10.12.2026;KIOSK AM TOR;-20,00;1070,00",
        "12.12.2026;EDEKA MARKT 4711 SAGT DANKE;-50,00;1020,00",
        "15.12.2026;MUSIK INTERNATIONAL SARL;-9,99;1010,01",
    ];
    let done = c.file("", statement(&bank).as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(0), &json!(3)));
    let all = [
        "2026-12-15 Musik International Sarl -999 Freizeit -",
        "2026-12-12 Edeka Markt 4711 -5000 Lebensmittel -",
        "2026-12-10 Kiosk AM TOR -2000 Freizeit Eis",
    ];
    assert_eq!(lines(&c).await, all);
    assert_eq!(c.account(IBAN).await["balance"], 101001);

    let more = [&bank[..], &["15.12.2026;Kino;-12,00;998,01"]].concat();
    assert_eq!(c.file("", statement(&more).as_bytes()).await["added"], 1);
    assert_eq!(move_in(&c, "outbank", OUTBANK).await["added"], 0);
    assert_eq!(c.bookings().await.len(), 4);
}

#[tokio::test]
async fn equal_payments_of_one_day_stay_two() {
    let c = Client::new().await;
    move_in(&c, "outbank", OUTBANK).await;
    let bank = ["12.12.2026;Kiosk am Tor;-50,00;0,00", "12.12.2026;Edeka;-50,00;0,00"];
    let done = c.file("", statement(&bank).as_bytes()).await;
    assert_eq!((&done["added"], &done["known"]), (&json!(1), &json!(1)));
    assert_eq!((&c.booking("Edeka").await["category"], &c.booking("Kiosk am Tor").await["category"]), (&json!("Lebensmittel"), &Value::Null));
}

#[tokio::test]
async fn a_statement_finds_the_payee_somebody_wrote_down() {
    let bank = ["13.12.2026;Bäckerei Korn;-10,00;", "15.12.2026;Kino;-10,00;"];
    for order in [[0, 1], [1, 0]] {
        let c = Client::new().await;
        add(&c, "Bäckerei Korn", -1000, "2026-12-11", "Lebensmittel", "Brötchen").await;
        add(&c, "Kino", -1000, "2026-12-13", "Freizeit", "mit Kim").await;
        read(&c, "Giro", &order.map(|i| bank[i])).await;
        assert_eq!(lines(&c).await, ["2026-12-15 Kino -1000 Freizeit mit Kim", "2026-12-13 Bäckerei Korn -1000 Lebensmittel Brötchen"]);
    }
}

#[tokio::test]
async fn a_contract_keeps_its_payee_beside_another_of_the_same_price() {
    let bank = ["10.11.2026;Video-Abo;-10,99;", "08.11.2026;Musik-Abo;-10,99;"];
    for order in [[0, 1], [1, 0]] {
        let c = Client::new().await;
        let contract = json!({ "name": "Musik-Abo", "amount": 1099, "day": 8, "category": "Freizeit", "from": "2026-11" });
        c.act(json!({ "do": "putContract", "contract": contract })).await;
        let giro = c.account("Giro").await["id"].clone();
        c.act(json!({ "do": "addBooking", "account": giro, "name": "Musik-Abo", "amount": -1099, "contract": "Musik-Abo", "day": "2026-11-08" })).await;
        read(&c, "Giro", &order.map(|i| bank[i])).await;
        read(&c, "Giro", &["10.12.2026;Video-Abo;-10,99;", "08.12.2026;Musik-Abo;-10,99;"]).await;
        let all = c.bookings().await;
        assert_eq!(all.len(), 4);
        for b in all {
            assert_eq!(b["contract"], if b["name"] == "Musik-Abo" { json!("Musik-Abo") } else { Value::Null }, "{b}");
        }
    }
}

#[tokio::test]
async fn a_contract_the_bank_already_knows_keeps_its_payee() {
    let c = Client::new().await;
    let contract = json!({ "name": "Musik-Abo", "amount": 1099, "day": 8, "category": "Freizeit", "from": "2026-10" });
    c.act(json!({ "do": "putContract", "contract": contract })).await;
    read(&c, "Giro", &["08.10.2026;Musik-Abo;-10,99;"]).await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Musik-Abo", "amount": -1099, "contract": "Musik-Abo", "day": "2026-11-08" })).await;
    read(&c, "Giro", &["10.11.2026;Video-Abo;-10,99;"]).await;
    read(&c, "Giro", &["08.12.2026;Musik-Abo;-10,99;"]).await;
    assert_eq!(c.booking("Musik-Abo").await["contract"], "Musik-Abo");
}

#[tokio::test]
async fn a_category_given_by_hand_outlasts_the_one_of_the_contract() {
    let c = Client::new().await;
    let contract = json!({ "name": "Stadtwerke", "amount": 8000, "day": 10, "category": "Wohnen", "from": "2026-10" });
    c.act(json!({ "do": "putContract", "contract": contract })).await;
    add(&c, "Hallenbad", -8000, "2026-12-09", "Freizeit", "Jahreskarte").await;
    read(&c, "Giro", &["10.12.2026;Stadtwerke;-80,00;", "10.11.2026;Stadtwerke;-80,00;"]).await;
    assert_eq!(lines(&c).await, ["2026-12-10 Stadtwerke -8000 Freizeit Jahreskarte", "2026-11-10 Stadtwerke -8000 Wohnen -"]);
    assert_eq!(c.booking("Stadtwerke").await["contract"], "Stadtwerke");
}

#[tokio::test]
async fn a_divided_booking_keeps_all_its_categories_when_the_bank_has_it() {
    let c = Client::new().await;
    let contract = json!({ "name": "Stadtwerke", "amount": 8000, "day": 10, "category": "Wohnen", "from": "2026-10" });
    c.act(json!({ "do": "putContract", "contract": contract })).await;
    let id = add(&c, "Hallenbad", -8000, "2026-12-09", "Freizeit", "").await;
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Lebensmittel", "amount": 1000 }] })).await;
    read(&c, "Giro", &["10.12.2026;Stadtwerke;-80,00;"]).await;
    let mut places: Vec<_> = c.bookings().await.iter().map(|b| b["category"].as_str().unwrap().to_owned()).collect();
    places.sort();
    assert_eq!(places, ["Freizeit", "Lebensmittel"]);
}

#[tokio::test]
async fn a_correction_goes_when_the_statement_brings_what_was_missing() {
    for closing in ["18.12.2026", "22.12.2026"] {
        let c = Client::new().await;
        read(&c, "Giro", &["01.09.2026;Kiosk;-1,00;"]).await;
        let giro = c.account("Giro").await["id"].clone();
        c.act(json!({ "do": "balance", "account": giro, "balance": 70000 })).await;
        assert_eq!(worth(&c, "2026-09").await, 100000);
        let newest = format!("{closing};Kiosk;-1,00;700,00");
        read(&c, "Giro", &["10.11.2026;Werkstatt;-299,00;701,00", &newest]).await;
        assert_eq!((balance(&c).await, worth(&c, "2026-09").await, worth(&c, "2026-11").await), (70000, 100000, 70100), "{closing}");
        assert!(c.bookings().await.iter().all(|b| b["fix"].is_null()), "{closing}");
    }
}

#[tokio::test]
async fn a_corrected_balance_outlasts_statements_from_before_it() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "balance", "account": giro, "balance": 70000 })).await;
    for line in ["10.10.2026;Werkstatt;-300,00;", "10.11.2026;Kiosk;-5,00;", "20.12.2026;Kiosk;-7,00;900,00"] {
        read(&c, "Giro", &[line]).await;
        assert_eq!(balance(&c).await, 70000, "{line}");
    }
    assert!(c.bookings().await.iter().all(|b| b["fix"].is_null()));
}

#[tokio::test]
async fn a_correction_stays_as_far_as_nothing_explains_it() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "balance", "account": giro, "balance": 70000 })).await;
    read(&c, "Giro", &["10.11.2026;Lohn;50,00;"]).await;
    let fix = |all: Vec<Value>| all.into_iter().find(|b| b["fix"] == true).unwrap()["amount"].clone();
    assert_eq!((balance(&c).await, fix(c.bookings().await)), (70000, json!(-30000)));
    read(&c, "Giro", &["11.11.2026;Werkstatt;-120,00;"]).await;
    assert_eq!((balance(&c).await, fix(c.bookings().await)), (70000, json!(-18000)));
}

#[tokio::test]
async fn each_correction_is_explained_by_what_the_ones_before_it_left() {
    let c = Client::new().await;
    read(&c, "Giro", &["10.10.2026;Fehlbetrag;-100,00;", "10.11.2026;Fehlbetrag;-50,00;"]).await;
    for b in c.bookings().await.iter().filter(|b| b["name"] == "Fehlbetrag") {
        c.act(json!({ "do": "patchBooking", "id": b["id"], "fix": true })).await;
    }
    read(&c, "Giro", &["01.11.2026;Werkstatt;-70,00;", "09.10.2026;Kiosk;-60,00;"]).await;
    let left: Vec<Value> = c.bookings().await.into_iter().filter(|b| b["fix"] == true).map(|b| json!([b["day"], b["amount"]])).collect();
    assert_eq!(left, [json!(["2026-10-10", -4000])]);
}

#[tokio::test]
async fn the_balance_of_the_bank_outlasts_its_double_written_by_hand() {
    let c = Client::new().await;
    add(&c, "Hotel", -20000, "2026-12-10", "Freizeit", "").await;
    read(&c, "Giro", &["18.12.2026;Hotel;-200,00;800,00", "20.12.2026;Kiosk;0,01;800,00"]).await;
    let mine = c.bookings().await.into_iter().find(|b| b["own"] == true).unwrap()["id"].clone();
    let giro = c.account("Giro").await["id"].clone();
    let edit = |amount: i64, day: &str| json!({ "do": "editBooking", "id": mine, "account": giro, "name": "Hotel", "amount": amount, "day": day });
    assert_eq!(balance(&c).await, 80000);
    c.act(edit(15000, "2026-12-09")).await;
    assert_eq!(balance(&c).await, 80000);
    c.act(edit(15000, "2026-12-21")).await;
    assert_eq!(balance(&c).await, 65000);
    c.act(edit(15000, "2026-12-09")).await;
    assert_eq!(balance(&c).await, 80000);

    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 5000 })).await;
    let cash = c.account("Bargeld").await["id"].clone();
    c.act(json!({ "do": "editBooking", "id": mine, "account": cash, "name": "Hotel", "amount": 100, "day": "2026-12-09" })).await;
    assert_eq!((balance(&c).await, &c.account("Bargeld").await["balance"]), (80000, &json!(4900)));
    c.act(edit(15000, "2026-12-09")).await;
    assert_eq!((balance(&c).await, &c.account("Bargeld").await["balance"]), (80000, &json!(5000)));
    c.act(json!({ "do": "deleteBooking", "id": mine })).await;
    assert_eq!(balance(&c).await, 80000);
}

#[tokio::test]
async fn what_the_statement_could_not_know_still_changes_the_balance() {
    let c = Client::new().await;
    read(&c, "Giro", &["20.12.2026;Kiosk;-1,00;800,00"]).await;
    let later = add(&c, "Eis", -300, "2026-12-21", "Freizeit", "").await;
    let same = add(&c, "Eis", -200, "2026-12-20", "Freizeit", "").await;
    assert_eq!(balance(&c).await, 79500);
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "editBooking", "id": same, "account": giro, "name": "Eis", "amount": 400, "day": "2026-12-20" })).await;
    assert_eq!(balance(&c).await, 79300);
    c.act(json!({ "do": "deleteBooking", "id": later })).await;
    c.act(json!({ "do": "deleteBooking", "id": same })).await;
    assert_eq!(balance(&c).await, 80000);
}

#[tokio::test]
async fn a_divided_double_leaves_the_balance_of_the_bank() {
    let c = Client::new().await;
    let id = add(&c, "Hotel", -20000, "2026-12-10", "Freizeit", "").await;
    read(&c, "Giro", &["18.12.2026;Hotel;-200,00;800,00"]).await;
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Lebensmittel", "amount": 1000 }] })).await;
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!((balance(&c).await, c.bookings().await.len()), (80000, 1));
}

#[tokio::test]
async fn a_booking_written_down_days_before_is_found_across_the_end_of_a_month() {
    let c = Client::new().await;
    add(&c, "Kino", -1000, "2026-11-28", "Freizeit", "").await;
    add(&c, "Markt", -2000, "2026-11-27", "Lebensmittel", "").await;
    let done = read(&c, "Giro", &["02.12.2026;Kino am Ring;-10,00;", "02.12.2026;Wochenmarkt;-20,00;"]).await;
    assert_eq!(done["added"], 2);
    assert_eq!(named(&json!(c.bookings().await), "Kino am Ring")["category"], "Freizeit");
    assert_eq!(c.bookings().await.len(), 3, "five days are too far apart");
}

async fn set_balance(c: &Client, account: &str, balance: i64) {
    c.act(json!({ "do": "balance", "account": c.account(account).await["id"], "balance": balance })).await;
}

#[tokio::test]
async fn a_corrected_balance_outlasts_a_double_from_before_it() {
    let c = Client::new().await;
    read(&c, "Giro", &["01.10.2026;Kiosk;-1,00;"]).await;
    add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    let double = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 98000).await;
    assert_eq!(worth(&c, "2026-11").await, 100000);
    c.act(json!({ "do": "deleteBooking", "id": double })).await;
    assert_eq!((balance(&c).await, worth(&c, "2026-11").await), (98000, 100000));
    assert_eq!(c.bookings().await.len(), 2, "nothing is left to correct");
}

#[tokio::test]
async fn a_correction_takes_what_changes_about_bookings_from_before_it() {
    let c = Client::new().await;
    read(&c, "Giro", &["01.10.2026;Kiosk;-1,00;"]).await;
    let id = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 70000).await;
    let giro = c.account("Giro").await["id"].clone();
    let edit = |amount: i64, day: &str| json!({ "do": "editBooking", "id": id, "account": giro, "name": "Kino", "amount": amount, "day": day });
    let fix = async || c.bookings().await.into_iter().find(|b| b["fix"] == true).unwrap()["amount"].clone();
    c.act(edit(3000, "2026-12-10")).await;
    assert_eq!((balance(&c).await, fix().await), (70000, json!(-27000)));
    c.act(edit(3000, "2026-12-12")).await;
    assert_eq!((balance(&c).await, fix().await), (70000, json!(-27000)));
    add(&c, "Eis", -300, "2026-12-22", "Freizeit", "").await;
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!((balance(&c).await, fix().await, worth(&c, "2026-11").await), (69700, json!(-30000), 100000));
}

#[tokio::test]
async fn a_statement_from_before_a_correction_keeps_its_balance_without_the_double() {
    let c = Client::new().await;
    let double = add(&c, "Hotel", -20000, "2026-12-05", "Freizeit", "").await;
    read(&c, "Giro", &["01.10.2026;Kiosk;-1,00;", "10.12.2026;Kiosk;-1,00;800,00"]).await;
    set_balance(&c, "Giro", 70000).await;
    c.act(json!({ "do": "deleteBooking", "id": double })).await;
    assert_eq!((balance(&c).await, worth(&c, "2026-11").await), (70000, 80100));
}

#[tokio::test]
async fn a_booking_moved_to_a_corrected_account_counts_if_it_came_after_the_correction() {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 6000 })).await;
    let cash = c.account("Bargeld").await["id"].clone();
    let to_cash = async |id: Value| c.act(json!({ "do": "editBooking", "id": id, "account": cash, "name": "Eis", "amount": 300, "day": "2026-12-22" })).await;
    let known = add(&c, "Eis", -300, "2026-12-22", "Freizeit", "").await;
    set_balance(&c, "Bargeld", 5000).await;
    let new = add(&c, "Eis", -300, "2026-12-22", "Freizeit", "").await;
    to_cash(new).await;
    assert_eq!((balance(&c).await, &c.account("Bargeld").await["balance"]), (99700, &json!(4700)));
    to_cash(known).await;
    assert_eq!((balance(&c).await, &c.account("Bargeld").await["balance"]), (100000, &json!(4700)));
}

#[tokio::test]
async fn an_entry_after_a_deleted_one_is_new_to_a_corrected_balance() {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 5000 })).await;
    let cash = c.account("Bargeld").await["id"].clone();
    let wrong = add(&c, "Eis", -300, "2026-12-22", "Freizeit", "").await;
    set_balance(&c, "Bargeld", 5000).await;
    c.act(json!({ "do": "deleteBooking", "id": wrong })).await;
    let new = add(&c, "Eis", -300, "2026-12-22", "Freizeit", "").await;
    c.act(json!({ "do": "editBooking", "id": new, "account": cash, "name": "Eis", "amount": 300, "day": "2026-12-22" })).await;
    assert_eq!(c.account("Bargeld").await["balance"], 4700);
}

#[tokio::test]
async fn a_refund_follows_its_purchase_into_the_category_a_statement_brings() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let enter =
        async |name: &str, amount: i64| c.act(json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "day": "2026-12-10" })).await;
    let (paid, back) = (enter("Einkauf", -8000).await, enter("Zurück", 3000).await);
    c.act(json!({ "do": "linkRefund", "id": back, "to": paid })).await;
    read(&c, "Giro", &["10.12.2026;REWE Markt;-80,00;"]).await;
    assert_eq!((&c.booking("REWE Markt").await["category"], &c.booking("Zurück").await["category"]), (&json!("Lebensmittel"), &json!("Lebensmittel")));
}

#[tokio::test]
async fn a_changed_payment_stays_with_a_contract_the_bank_calls_differently() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "putContract", "contract": { "name": "Klavierlehrer", "amount": 8000, "day": 10, "from": "2026-11" } })).await;
    let first = add(&c, "Klavierlehrer", -8000, "2026-11-10", "Freizeit", "").await;
    add(&c, "Klavierlehrer", -8000, "2026-12-10", "Freizeit", "").await;
    read(&c, "Giro", &["11.12.2026;Musikschule Nord;-80,00;"]).await;
    c.act(json!({ "do": "editBooking", "id": first, "account": giro, "name": "Klavierlehrer", "amount": 7500, "day": "2026-11-10" })).await;
    assert_eq!(c.booking("Klavierlehrer").await["contract"], "Klavierlehrer");
    assert_eq!(c.state().await["contracts"][0]["amount"], 8000);
}

async fn corrections(c: &Client) -> Vec<Value> {
    let all = c.bookings().await;
    all.into_iter().filter(|b| b["fix"] == true).collect()
}

async fn delete(c: &Client, id: &Value) {
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
}

#[tokio::test]
async fn without_its_correction_an_account_has_the_balance_from_before() {
    let c = Client::new().await;
    read(&c, "Giro", &["01.10.2026;Kiosk;-1,00;"]).await;
    let kino = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    let goal = json!({ "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 0, "account": c.account("Giro").await["id"], "feeds": [] });
    c.act(json!({ "do": "putGoal", "goal": goal })).await;
    let before = c.state().await;
    set_balance(&c, "Giro", 70000).await;
    delete(&c, &corrections(&c).await[0]["id"]).await;
    let after = c.state().await;
    for part in ["accounts", "worth", "goals"] {
        assert_eq!(after[part], before[part], "{part}");
    }
    delete(&c, &kino).await;
    assert_eq!(balance(&c).await, 100000, "no balance holds the payment any more");
}

#[tokio::test]
async fn a_later_correction_outlasts_the_one_before_it() {
    let c = Client::new().await;
    read(&c, "Giro", &["01.10.2026;Kiosk;-1,00;"]).await;
    set_balance(&c, "Giro", 70000).await;
    let first = corrections(&c).await[0]["id"].clone();
    set_balance(&c, "Giro", 80000).await;
    delete(&c, &first).await;
    let left = corrections(&c).await;
    assert_eq!((balance(&c).await, left.len(), &left[0]["amount"]), (80000, 1, &json!(-20000)));
    assert_eq!(worth(&c, "2026-11").await, 100000);
}

#[tokio::test]
async fn the_correction_before_holds_its_payments_again() {
    let c = Client::new().await;
    let known = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 70000).await;
    let missed = add(&c, "Eis", -300, "2026-12-11", "Freizeit", "").await;
    set_balance(&c, "Giro", 60000).await;
    let last = corrections(&c).await.into_iter().find(|b| b["amount"] == -9700).unwrap();
    delete(&c, &last["id"]).await;
    assert_eq!(balance(&c).await, 69700);
    delete(&c, &missed).await;
    assert_eq!(balance(&c).await, 70000);
    delete(&c, &known).await;
    assert_eq!(balance(&c).await, 70000);
}

#[tokio::test]
async fn a_statement_keeps_its_balance_without_a_correction_around_it() {
    let c = Client::new().await;
    let known = add(&c, "Hotel", -20000, "2026-12-05", "Freizeit", "").await;
    read(&c, "Giro", &["10.12.2026;Kiosk;-1,00;800,00"]).await;
    set_balance(&c, "Giro", 70000).await;
    delete(&c, &corrections(&c).await[0]["id"]).await;
    assert_eq!(balance(&c).await, 80000);
    delete(&c, &known).await;
    assert_eq!(balance(&c).await, 80000);

    set_balance(&c, "Giro", 70000).await;
    let wrong = corrections(&c).await[0]["id"].clone();
    read(&c, "Giro", &["22.12.2026;Kiosk;-2,00;750,00"]).await;
    delete(&c, &wrong).await;
    assert_eq!(balance(&c).await, 75000);
}

#[tokio::test]
async fn a_statement_from_before_a_correction_counts_again_without_it() {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Neu" })).await;
    read(&c, "Neu", &["10.12.2026;Kiosk;-1,00;800,00"]).await;
    set_balance(&c, "Neu", 70000).await;
    delete(&c, &corrections(&c).await[0]["id"]).await;
    read(&c, "Neu", &["10.12.2026;Laden;-5,00;"]).await;
    assert_eq!(c.account("Neu").await["balance"], 80000);
}

#[tokio::test]
async fn a_balance_that_was_right_holds_again_without_the_correction_after_it() {
    let c = Client::new().await;
    let known = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 98000).await;
    set_balance(&c, "Giro", 60000).await;
    delete(&c, &corrections(&c).await[0]["id"]).await;
    delete(&c, &known).await;
    assert_eq!(balance(&c).await, 98000);
}

#[tokio::test]
async fn two_deleted_corrections_hold_no_payment_any_more() {
    let c = Client::new().await;
    let known = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 70000).await;
    let first = corrections(&c).await[0]["id"].clone();
    set_balance(&c, "Giro", 80000).await;
    delete(&c, &first).await;
    delete(&c, &corrections(&c).await[0]["id"]).await;
    assert_eq!(balance(&c).await, 98000);
    delete(&c, &known).await;
    assert_eq!(balance(&c).await, 100000);
}

#[tokio::test]
async fn a_correction_that_counts_as_spending_goes_like_any_other() {
    let c = Client::new().await;
    let known = add(&c, "Kino", -2000, "2026-12-10", "Freizeit", "").await;
    set_balance(&c, "Giro", 70000).await;
    let id = corrections(&c).await[0]["id"].clone();
    c.act(json!({ "do": "patchBooking", "id": id, "aside": false, "fix": false })).await;
    delete(&c, &id).await;
    assert_eq!(balance(&c).await, 98000);
    delete(&c, &known).await;
    assert_eq!(balance(&c).await, 100000);
}

#[tokio::test]
async fn a_correction_cannot_be_edited() {
    let c = Client::new().await;
    set_balance(&c, "Giro", 70000).await;
    let fix = &corrections(&c).await[0];
    let edit = json!({ "do": "editBooking", "id": fix["id"], "account": fix["account"], "name": "Kino", "amount": 500, "day": "2026-12-20" });
    assert_eq!(c.refused(edit).await, "correction_fixed");
}
