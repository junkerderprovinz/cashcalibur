mod common;

use common::{Client, named};
use serde_json::{Value, json};

const DECEMBER: &[&str] = &[
    "05.12.2026;Supermarkt Süd;-71,35",
    "18.12.2026;Supermarkt Süd;-83,47",
    "19.12.2026;Filmpalast;-20,00",
    "20.12.2026;Peters;-46,00",
    "21.12.2026;Supermarkt Süd;24,95",
];

fn place(b: &Value) -> (Option<&str>, Option<&str>) {
    (b["category"].as_str(), b["sub"].as_str())
}

#[tokio::test]
async fn an_overlapping_statement_adds_only_what_is_new() {
    let c = Client::new().await;
    let first = c.import("Giro", &["01.12.2026;Kiosk;-2,00", "01.12.2026;Kiosk;-2,00", "02.12.2026;Kiosk;-2,00"]).await;
    assert_eq!((first["added"].as_i64(), first["known"].as_i64()), (Some(3), Some(0)));
    let second = c.import("Giro", &["01.12.2026;Kiosk;-2,00", "01.12.2026;Kiosk;-2,00", "03.12.2026;Kiosk;-2,00"]).await;
    assert_eq!((second["added"].as_i64(), second["known"].as_i64()), (Some(1), Some(2)));
}

#[tokio::test]
async fn a_divided_booking_is_still_known_when_its_statement_comes_again() {
    let c = Client::new().await;
    c.import("Giro", DECEMBER).await;
    let id = c.booking("Filmpalast").await["id"].clone();
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Lebensmittel", "amount": 500 }] })).await;
    let again = c.import("Giro", DECEMBER).await;
    assert_eq!((again["added"].as_i64(), again["known"].as_i64()), (Some(0), Some(5)));
}

#[tokio::test]
async fn a_booking_entered_by_hand_is_not_counted_twice() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Kino", "amount": -2300, "category": "Freizeit" })).await;
    assert_eq!(c.account("Giro").await["balance"], 97700);
    let id = c.booking("Kino").await["id"].clone();
    c.act(json!({ "do": "patchBooking", "id": id, "note": "mit Mara" })).await;
    c.import("Giro", &["21.12.2026;Kino am Ring;-23,00"]).await;
    let all = c.bookings().await;
    assert_eq!(all.len(), 1);
    assert_eq!((&all[0]["name"], &all[0]["note"], &all[0]["category"]), (&json!("Kino am Ring"), &json!("mit Mara"), &json!("Freizeit")));
    assert_eq!(c.account("Giro").await["balance"], 97700);
}

#[tokio::test]
async fn a_booking_from_the_bank_cannot_be_removed_but_an_own_one_can() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["20.12.2026;Peters;-46,00"]).await;
    assert_eq!(c.refused(json!({ "do": "deleteBooking", "id": c.booking("Peters").await["id"] })).await, "booking_from_bank");
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Eis", "amount": -300, "category": "Freizeit" })).await;
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!(c.bookings().await.len(), 1);
}

#[tokio::test]
async fn an_own_booking_takes_another_amount_name_day_and_account() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 5000 })).await;
    let cash = c.account("Bargeld").await["id"].clone();
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Eis", "amount": -300, "category": "Freizeit" })).await;
    c.act(json!({ "do": "patchBooking", "id": id, "note": "am See" })).await;
    c.act(json!({ "do": "editBooking", "id": id, "account": cash, "name": " Eisdiele ", "amount": 450, "day": "2026-12-20" })).await;
    let b = c.booking("Eisdiele").await;
    assert_eq!((&b["id"], &b["amount"], &b["day"], &b["account"]), (&id, &json!(-450), &json!("2026-12-20"), &cash));
    assert_eq!((&b["category"], &b["note"]), (&json!("Freizeit"), &json!("am See")));
    assert_eq!((&c.account("Giro").await["balance"], &c.account("Bargeld").await["balance"]), (&json!(100000), &json!(4550)));

    let edit = |more: Value| {
        let mut e = json!({ "do": "editBooking", "id": id, "account": cash, "name": "Eisdiele", "amount": 450, "day": "2026-12-20" });
        e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        e
    };
    assert_eq!(c.refused(edit(json!({ "name": " " }))).await, "name_missing");
    assert_eq!(c.refused(edit(json!({ "amount": 0 }))).await, "amount_missing");
    c.import("Giro", &["20.12.2026;Peters;-46,00"]).await;
    let bank = c.booking("Peters").await["id"].clone();
    assert_eq!(c.refused(edit(json!({ "id": bank }))).await, "booking_from_bank");
}

#[tokio::test]
async fn a_changed_booking_is_found_by_its_statement_and_its_contract() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let add = |name: &str| json!({ "do": "addBooking", "account": giro, "name": name, "amount": -2300, "category": "Freizeit" });
    let edit = |id: Value, name: &str| json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": 2400, "day": "2026-12-10" });
    let cinema = c.act(add("Kino")).await;
    c.act(edit(cinema, "Film")).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Turnverein", "amount": 2400, "day": 10, "category": "Freizeit", "from": "2026-12" } })).await;
    c.import("Giro", &["11.12.2026;Kino am Ring;-24,00"]).await;
    assert_eq!(c.bookings().await.len(), 1);

    let club = c.act(add("Verein")).await;
    c.act(edit(club, "Turnverein")).await;
    c.import("Giro", &["01.12.2026;Kiosk;-1,00"]).await;
    assert_eq!(c.booking("Turnverein").await["contract"], "Turnverein");
}

#[tokio::test]
async fn a_divided_own_booking_moves_as_a_whole_and_keeps_its_amount() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Markt", "amount": -2000, "category": "Lebensmittel" })).await;
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 500 }] })).await;
    let edit = |amount: i64| json!({ "do": "editBooking", "id": id, "account": giro, "name": "Wochenmarkt", "amount": amount, "day": "2026-12-19" });
    assert_eq!(c.refused(edit(1000)).await, "booking_divided");
    c.act(edit(1500)).await;
    let all = c.bookings().await;
    assert!(all.iter().all(|b| b["name"] == "Wochenmarkt" && b["day"] == "2026-12-19"));
    assert_eq!(all.iter().map(|b| b["amount"].as_i64().unwrap()).sum::<i64>(), -2000);
}

#[tokio::test]
async fn a_changed_amount_still_fits_the_money_that_came_back() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let add = |name: &str, amount: i64| json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "category": "Freizeit" });
    let paid = c.act(add("Schuhe", -8000)).await;
    let back = c.act(add("Rückgabe", 3000)).await;
    c.act(json!({ "do": "linkRefund", "id": back, "to": paid })).await;
    let edit =
        |id: &Value, name: &str, amount: i64| json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": amount, "day": "2026-12-20" });
    assert_eq!(c.refused(edit(&paid, "Schuhe", 2900)).await, "split_refunded");
    assert_eq!(c.refused(edit(&back, "Rückgabe", 8100)).await, "refund_too_much");
    c.act(edit(&back, "Rückgabe", 8000)).await;
    c.act(edit(&paid, "Schuhe", 9000)).await;
    assert_eq!((&c.booking("Schuhe").await["amount"], &c.booking("Rückgabe").await["amount"]), (&json!(-9000), &json!(8000)));
}

#[tokio::test]
async fn of_two_words_as_long_the_first_by_the_alphabet_wins() {
    let c = Client::new().await;
    for (word, category) in [("Praxis", "Wohnen"), ("Müller", "Freizeit")] {
        c.act(json!({ "do": "putRule", "words": [word], "place": { "category": category }, "old": false })).await;
    }
    c.import("Giro", &["01.12.2026;Praxis Müller;-20,00"]).await;
    assert_eq!(c.booking("Praxis Müller").await["category"], "Freizeit");
    let again = json!({ "do": "putRule", "words": ["Praxis"], "place": { "category": "Wohnen" }, "old": true, "was": "Praxis" });
    assert_eq!(c.act(again).await, 0);
}

#[tokio::test]
async fn sorting_all_of_a_name_leaves_a_rule_behind() {
    let c = Client::new().await;
    c.import("Giro", &["20.11.2026;Peters;-12,00", "20.12.2026;Peters;-46,00"]).await;
    let id = c.booking("Peters").await["id"].clone();
    c.act(json!({ "do": "sort", "id": id, "place": { "category": "Freizeit", "sub": "Kino" }, "always": true })).await;
    c.import("Giro", &["22.12.2026;Peters;-5,00"]).await;
    let all = c.bookings().await;
    assert_eq!(all.iter().map(place).collect::<Vec<_>>(), vec![(Some("Freizeit"), Some("Kino")); 3]);
    let rules = c.state().await["rules"].clone();
    assert_eq!(rules, json!([{ "id": "1", "name": "Peters", "category": "Freizeit", "sub": "Kino", "by": "du" }]));
}

#[tokio::test]
async fn the_longest_word_of_the_rules_wins_and_a_word_has_one_place() {
    let c = Client::new().await;
    c.act(json!({ "do": "putRule", "words": ["Peters"], "place": { "category": "Freizeit" }, "old": false })).await;
    c.act(json!({ "do": "putRule", "words": ["Werkstatt Peters", "Garage"], "place": { "category": "Wohnen" }, "old": false })).await;
    c.import("Giro", &["20.12.2026;Peters;-46,00", "21.12.2026;Werkstatt Peters;-46,00"]).await;
    assert_eq!(c.booking("Peters").await["category"], "Freizeit");
    assert_eq!(c.booking("Werkstatt Peters").await["category"], "Wohnen");

    let changed = c.act(json!({ "do": "putRule", "words": ["Peters", "Garage"], "place": { "category": "Lebensmittel" }, "old": true })).await;
    assert_eq!((&changed, &c.booking("Werkstatt Peters").await["category"]), (&json!(1), &json!("Wohnen")));
    let rules = c.state().await["rules"].clone();
    assert_eq!(rules.as_array().unwrap().len(), 2);
    assert_eq!(named(&rules, "Werkstatt Peters")["also"], Value::Null);
    c.act(json!({ "do": "deleteRule", "name": "Peters" })).await;
    assert_eq!(c.state().await["rules"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn well_known_words_find_a_category_without_a_rule() {
    let c = Client::new().await;
    c.import(
        "Giro",
        &["01.12.2026;REWE Markt;-20,00", "02.12.2026;Hausverwaltung Lindenhof;-890,00", "03.12.2026;Peters;-1,00", "04.12.2026;Muster GmbH;10,00"],
    )
    .await;
    assert_eq!(place(&c.booking("REWE Markt").await), (Some("Lebensmittel"), Some("Supermarkt")));
    assert_eq!(place(&c.booking("Hausverwaltung Lindenhof").await), (Some("Wohnen"), Some("Miete")));
    assert_eq!(place(&c.booking("Peters").await), (None, None));
    assert_eq!(place(&c.booking("Muster GmbH").await), (Some("Einkommen"), None));
}

#[tokio::test]
async fn dividing_and_joining_keeps_the_sum() {
    let c = Client::new().await;
    c.import("Giro", DECEMBER).await;
    let id = c.booking("Filmpalast").await["id"].clone();
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Lebensmittel", "sub": "Bäcker", "amount": 550 }] })).await;
    let parts: Vec<Value> = c.bookings().await.into_iter().filter(|b| b["name"] == "Filmpalast").collect();
    assert_eq!(parts.iter().map(|p| p["amount"].as_i64().unwrap()).sum::<i64>(), -2000);
    assert!(parts.iter().all(|p| p["split"] == json!({ "id": id, "sum": -2000 })));
    assert_eq!(c.refused(json!({ "do": "split", "id": id, "parts": [{ "category": "Wohnen", "amount": 9900 }] })).await, "split_too_much");
    c.act(json!({ "do": "join", "id": id })).await;
    let whole = c.booking("Filmpalast").await;
    assert_eq!((&whole["amount"], &whole["split"]), (&json!(-2000), &Value::Null));
    assert_eq!(c.bookings().await.len(), 5);
}

#[tokio::test]
async fn a_refund_counts_where_the_purchase_did_and_can_be_taken_back() {
    let c = Client::new().await;
    c.import("Giro", DECEMBER).await;
    let list = c.bookings().await;
    let back = list.iter().find(|b| b["amount"] == 2495).unwrap()["id"].clone();
    let bought = list.iter().find(|b| b["amount"] == -8347).unwrap()["id"].clone();
    c.act(json!({ "do": "linkRefund", "id": back, "to": bought })).await;
    let linked = c.bookings().await.into_iter().find(|b| b["id"] == back).unwrap();
    assert_eq!((&linked["refundOf"], &linked["category"]), (&bought, &json!("Lebensmittel")));
    c.act(json!({ "do": "unlinkRefund", "id": back })).await;
    let free = c.bookings().await.into_iter().find(|b| b["id"] == back).unwrap();
    assert_eq!((&free["refundOf"], &free["category"]), (&json!(""), &json!("Einkommen")));
}

#[tokio::test]
async fn a_division_leaves_enough_for_the_money_that_came_back() {
    let c = Client::new().await;
    c.import("Giro", DECEMBER).await;
    let list = c.bookings().await;
    let back = list.iter().find(|b| b["amount"] == 2495).unwrap()["id"].clone();
    let bought = list.iter().find(|b| b["amount"] == -8347).unwrap()["id"].clone();
    c.act(json!({ "do": "linkRefund", "id": back, "to": bought })).await;
    let split = |amount: i64| json!({ "do": "split", "id": bought, "parts": [{ "category": "Wohnen", "amount": amount }] });
    assert_eq!(c.refused(split(8347 - 2494)).await, "split_refunded");
    c.act(split(8347 - 2495)).await;
}

#[tokio::test]
async fn correcting_the_balance_leaves_a_booking_that_is_no_spending() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "balance", "account": giro, "balance": 95050 })).await;
    assert_eq!(c.account("Giro").await["balance"], 95050);
    let all = c.bookings().await;
    assert_eq!((&all[0]["amount"], &all[0]["fix"], &all[0]["aside"]), (&json!(-4950), &json!(true), &json!(true)));
}

#[tokio::test]
async fn what_is_no_spending_by_its_category_cannot_be_set_to_be() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Markt;-20,00"]).await;
    let id = c.booking("Markt").await["id"].clone();
    let salary = json!({ "category": "Einkommen", "sub": "Gehalt" });
    let top = |name: &str| json!({ "category": name });
    for (place, refused) in [(salary, true), (top("Ersparnisse"), true), (top("Umbuchung"), true), (top("Freizeit"), false)] {
        c.act(json!({ "do": "sort", "id": id, "place": place, "always": false })).await;
        for aside in [true, false] {
            let patch = json!({ "do": "patchBooking", "id": id, "aside": aside });
            if refused {
                assert_eq!(c.refused(patch).await, "no_spending", "{place}");
            } else {
                c.act(patch).await;
            }
        }
    }
}

#[tokio::test]
async fn a_corrected_balance_is_that_of_today() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["28.12.2026;Werkstatt;-500,00"]).await;
    c.act(json!({ "do": "balance", "account": giro, "balance": 95050 })).await;
    assert_eq!(c.account("Giro").await["balance"], 45050);
}

/// Saves 300 euros from the account Konto on the account Sparbuch and returns
/// the two.
async fn transfer(c: &Client) -> (Value, Value) {
    let camt = |iban: &str, other: &str, side: &str, party: &str| {
        format!(
            "<Document><BkToCstmrStmt><Stmt><Acct><Id><IBAN>{iban}</IBAN></Id></Acct><Ntry><Amt Ccy=\"EUR\">300.00</Amt><CdtDbtInd>{side}</CdtDbtInd>\
             <Sts>BOOK</Sts><BookgDt><Dt>2026-12-03</Dt></BookgDt><NtryDtls><TxDtls><RltdPties><{party}><Nm>Alex</Nm></{party}>\
             <{party}Acct><Id><IBAN>{other}</IBAN></Id></{party}Acct></RltdPties></TxDtls></NtryDtls></Ntry></Stmt></BkToCstmrStmt></Document>"
        )
    };
    let (giro, savings) = ("DE02120300000000202051", "DE89370400440532013000");
    c.file("name=Konto", camt(giro, savings, "DBIT", "Cdtr").as_bytes()).await;
    c.file("name=Sparbuch", camt(savings, giro, "CRDT", "Dbtr").as_bytes()).await;
    (c.account("Konto").await["id"].clone(), c.account("Sparbuch").await["id"].clone())
}

#[tokio::test]
async fn transfers_between_own_accounts_know_their_way() {
    let c = Client::new().await;
    let (from, to) = transfer(&c).await;
    let all = c.bookings().await;
    assert_eq!(all.len(), 2);
    for b in all {
        assert_eq!((&b["route"], &b["category"], &b["aside"]), (&json!([from, to]), &json!("Umbuchung"), &json!(true)));
    }
}

#[tokio::test]
async fn the_export_disarms_formulas() {
    let c = Client::new().await;
    c.import("Giro", &["03.12.2026;=HYPERLINK(1);-7,40"]).await;
    let (_, table) = c.raw("GET", "/export.csv", vec![]).await;
    let table = String::from_utf8(table).unwrap();
    assert!(table.starts_with('\u{feff}') && table.contains(";'=hyperlink(1);-7,40;"), "{table}");
}

#[tokio::test]
async fn the_export_is_in_the_language_of_the_request() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Dach", "amount": -123_450, "day": "2026-12-03", "category": "Wohnen", "sub": "Miete" })).await;
    for (wanted, table) in [
        ("de-AT,en;q=0.5", "Tag;Name;Betrag;Kategorie;Unterkategorie;Konto;Notiz\n2026-12-03;Dach;-1234,50;Wohnen;Miete;Giro;\n"),
        ("en-GB,de;q=0.5", "Date,Name,Amount,Category,Subcategory,Account,Note\n2026-12-03,Dach,-1234.50,Housing,Rent,Giro,\n"),
        ("fr", "Date,Name,Amount,Category,Subcategory,Account,Note\n2026-12-03,Dach,-1234.50,Housing,Rent,Giro,\n"),
    ] {
        let (_, _, bytes) = c.asking("GET", "/export.csv", &[("accept-language", wanted)], vec![]).await;
        assert_eq!(String::from_utf8(bytes).unwrap(), format!("\u{feff}{table}"), "{wanted}");
    }
}

#[tokio::test]
async fn the_export_holds_every_booking_once_and_the_newest_first() {
    let c = Client::new().await;
    let lines: Vec<String> = (0..5002).map(|i| format!("{:02}.11.2026;Laden {i};-1,00", 1 + i % 28)).collect();
    c.import("Giro", &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
    let (_, table) = c.raw("GET", "/export.csv", vec![]).await;
    let table = String::from_utf8(table).unwrap();
    let days: Vec<&str> = table.lines().skip(1).map(|line| &line[..10]).collect();
    let names: std::collections::BTreeSet<&str> = table.lines().skip(1).map(|line| line.split(';').nth(1).unwrap()).collect();
    assert_eq!((days.len(), names.len()), (5002, 5002));
    assert!(days.is_sorted_by(|a, b| a >= b));
}

#[tokio::test]
async fn an_amount_nobody_has_is_turned_down() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let huge = 10_000_000_000_001_i64;
    let kept = json!({ "name": "Verein", "amount": huge, "day": 4, "from": "2026-12" });
    for command in [
        json!({ "do": "addBooking", "account": giro, "name": "Kiosk", "amount": -huge }),
        json!({ "do": "balance", "account": giro, "balance": 2 * huge }),
        json!({ "do": "addAccount", "name": "Neu", "balance": huge }),
        json!({ "do": "patchAccount", "id": giro, "opening": -huge }),
        json!({ "do": "putContract", "contract": kept }),
    ] {
        assert_eq!(c.refused(command).await, "amount_too_large");
    }
    let (_, answer) =
        c.raw("POST", &format!("/import?account={}", giro.as_str().unwrap()), b"Datum;Name;Betrag\n01.12.2026;Kiosk;-100.000.000.000,01\n".to_vec()).await;
    assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap(), json!({ "error": "amount_too_large" }));
    c.act(json!({ "do": "balance", "account": giro, "balance": 9_000_000_000_000_i64 })).await;
    assert_eq!(c.account("Giro").await["balance"], 9_000_000_000_000_i64);
}

#[tokio::test]
async fn a_transfer_from_before_never_points_at_a_later_account() {
    let c = Client::new().await;
    let (from, to) = transfer(&c).await;
    c.act(json!({ "do": "deleteAccount", "id": to })).await;
    let later = c.act(json!({ "do": "addAccount", "name": "Urlaub" })).await;
    assert_ne!(later, to);
    assert_eq!(c.booking("Alex").await["route"], json!([from, to]));
}

#[tokio::test]
async fn a_nameless_booking_is_sorted_alone_and_leaves_no_rule() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "balance", "account": giro, "balance": 90000 })).await;
    c.act(json!({ "do": "balance", "account": giro, "balance": 80000 })).await;
    let ids: Vec<Value> = c.bookings().await.iter().map(|b| b["id"].clone()).collect();
    for id in &ids {
        c.act(json!({ "do": "patchBooking", "id": id, "aside": false, "fix": false })).await;
    }
    c.act(json!({ "do": "sort", "id": ids[0], "place": { "category": "Wohnen" }, "always": true })).await;
    let all = c.bookings().await;
    assert_eq!((&all[0]["category"], &all[1]["category"]), (&json!("Wohnen"), &Value::Null));
    assert_eq!(c.state().await["rules"], json!([]));
    c.import("Giro", &["22.12.2026;Peters;-5,00"]).await;
    assert_eq!(c.booking("Peters").await["category"], Value::Null);
}

#[tokio::test]
async fn a_short_word_of_a_rule_stands_alone_in_a_name() {
    let c = Client::new().await;
    for (word, category) in [("OBI", "Wohnen"), ("Bäckerei", "Lebensmittel")] {
        c.act(json!({ "do": "putRule", "words": [word], "place": { "category": category }, "old": false })).await;
    }
    c.import("Giro", &["01.12.2026;mobilcom-debitel;-20,00", "02.12.2026;Tobias Brandt;-5,00"]).await;
    c.import("Giro", &["03.12.2026;OBI Markt 12;-9,00", "04.12.2026;Danke,Obi;-9,00", "05.12.2026;Stadtbäckerei Korn;-3,00"]).await;
    for (name, category) in [
        ("mobilcom-debitel", Value::Null),
        ("Tobias Brandt", Value::Null),
        ("OBI Markt 12", json!("Wohnen")),
        ("Danke,Obi", json!("Wohnen")),
        ("Stadtbäckerei Korn", json!("Lebensmittel")),
    ] {
        assert_eq!(c.booking(name).await["category"], category, "{name}");
    }
}

#[tokio::test]
async fn sorting_all_of_a_name_leaves_transfers_where_they_are() {
    let c = Client::new().await;
    transfer(&c).await;
    c.import("Giro", &["20.12.2026;Alex;-20,00"]).await;
    let kinds = async || c.bookings().await.iter().map(|b| b["category"].as_str().unwrap_or_default().to_owned()).collect::<Vec<_>>();
    c.act(json!({ "do": "sort", "id": c.booking("Alex").await["id"], "place": { "category": "Freizeit" }, "always": true })).await;
    assert_eq!(kinds().await, ["Freizeit", "Umbuchung", "Umbuchung"]);
    c.act(json!({ "do": "sortIn", "hits": [{ "name": "Alex", "category": "Wohnen" }] })).await;
    assert_eq!(kinds().await, ["Wohnen", "Umbuchung", "Umbuchung"]);
}

/// Shoes for 80 euros, of which 30 came back, linked with each other.
async fn returned(c: &Client) -> (Value, Value) {
    let giro = c.account("Giro").await["id"].clone();
    let add = |name: &str, amount: i64, category: &str| json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "category": category });
    let paid = c.act(add("Schuhe", -8000, "Freizeit")).await;
    let back = c.act(add("Rücksendung", 3000, "Einkommen")).await;
    c.act(json!({ "do": "linkRefund", "id": back, "to": paid })).await;
    (paid, back)
}

#[tokio::test]
async fn a_linked_refund_is_only_sorted_with_its_purchase() {
    let c = Client::new().await;
    let (paid, back) = returned(&c).await;
    let to = json!({ "category": "Wohnen" });
    for always in [false, true] {
        assert_eq!(c.refused(json!({ "do": "sort", "id": back, "place": to, "always": always })).await, "refund_follows");
    }
    assert_eq!(c.refused(json!({ "do": "sortMany", "ids": [back], "place": to })).await, "refund_follows");
    assert_eq!(c.refused(json!({ "do": "patchBooking", "id": back, "aside": true })).await, "refund_follows");
    let state = c.state().await;
    assert_eq!((&named(&state["bookings"], "Rücksendung")["category"], &state["rules"]), (&json!("Freizeit"), &json!([])));

    c.import("Giro", &["20.12.2026;Kiosk;-2,00"]).await;
    assert_eq!(c.act(json!({ "do": "sortMany", "ids": [back, c.booking("Kiosk").await["id"]], "place": to })).await, 1);
    assert_eq!(c.act(json!({ "do": "sortMany", "ids": [back, paid], "place": to })).await, 2);
    c.act(json!({ "do": "unlinkRefund", "id": back })).await;
    c.act(json!({ "do": "sort", "id": back, "place": { "category": "Freizeit" }, "always": false })).await;
    assert_eq!(c.booking("Rücksendung").await["category"], "Freizeit");
}

#[tokio::test]
async fn a_refund_of_the_same_name_goes_along_when_all_are_sorted() {
    let c = Client::new().await;
    c.import("Giro", DECEMBER).await;
    let list = c.bookings().await;
    let id = |amount: i64| list.iter().find(|b| b["amount"] == amount).unwrap()["id"].clone();
    c.act(json!({ "do": "linkRefund", "id": id(2495), "to": id(-8347) })).await;
    c.act(json!({ "do": "sort", "id": id(2495), "place": { "category": "Freizeit" }, "always": true })).await;
    assert!(c.bookings().await.iter().filter(|b| b["name"] == "Supermarkt Süd").all(|b| b["category"] == "Freizeit"));
}

#[tokio::test]
async fn a_refund_counts_only_while_its_purchase_does() {
    let c = Client::new().await;
    let (paid, back) = returned(&c).await;
    let spent = || -> i64 { c.app.db().query_row("SELECT -coalesce(sum(amount), 0) FROM spending", [], |r| r.get(0)).unwrap() };
    c.act(json!({ "do": "patchBooking", "id": paid, "aside": true })).await;
    assert_eq!(spent(), 0);
    c.act(json!({ "do": "patchBooking", "id": paid, "aside": false })).await;
    assert_eq!(spent(), 5000);
    c.act(json!({ "do": "patchBooking", "id": paid, "aside": true })).await;
    c.act(json!({ "do": "unlinkRefund", "id": back })).await;
    assert_eq!(c.booking("Rücksendung").await["aside"], Value::Null);
}

#[tokio::test]
async fn a_refund_is_on_its_own_again_once_its_purchase_is_gone() {
    let c = Client::new().await;
    let refund = async || {
        let b = c.booking("Rücksendung").await;
        (b["category"].clone(), b["refundOf"].clone())
    };
    let (paid, back) = returned(&c).await;
    c.act(json!({ "do": "deleteBooking", "id": paid })).await;
    assert_eq!(refund().await, (json!("Einkommen"), Value::Null));

    let cash = c.act(json!({ "do": "addAccount", "name": "Bargeld" })).await;
    let paid = c.act(json!({ "do": "addBooking", "account": cash, "name": "Schuhe", "amount": -8000, "category": "Freizeit" })).await;
    c.act(json!({ "do": "linkRefund", "id": back, "to": paid })).await;
    assert_eq!(refund().await, (json!("Freizeit"), paid));
    c.act(json!({ "do": "deleteAccount", "id": cash })).await;
    assert_eq!(refund().await, (json!("Einkommen"), Value::Null));
}

#[tokio::test]
async fn parts_stay_out_of_the_spending_and_in_the_collection_of_the_whole() {
    let c = Client::new().await;
    c.import("Giro", &["19.12.2026;Filmpalast;-20,00"]).await;
    let trip = json!({ "name": "Reise", "art": "reisen", "from": "2026-12-01", "to": "2026-12-31", "budget": null });
    let trip = c.act(json!({ "do": "putProject", "project": trip })).await["id"].clone();
    let id = c.booking("Filmpalast").await["id"].clone();
    c.act(json!({ "do": "patchBooking", "id": id, "aside": true, "project": trip })).await;
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Lebensmittel", "amount": 500 }] })).await;
    let parts = c.bookings().await;
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|b| b["aside"] == true && b["project"] == trip), "{parts:?}");
}
