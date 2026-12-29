mod bank;
#[path = "../common/mod.rs"]
mod common;

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use bank::Bank;
use common::{Client, named};
use futures_util::FutureExt;
use jiff::{ToSpan, ZonedDateTime};
use serde_json::{Value, json};
use tracing_subscriber::layer::SubscriberExt;

const PIN: &str = "geheim?+4711";

fn typed() -> Value {
    json!({ "name": "Hausbank", "fields": { "bank": "12030000", "address": "https://fints.example.com/pintan", "login": "kunde", "pin": PIN } })
}

async fn client(bank: &Bank) -> Client {
    let c = Client::at(&bank.url);
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    c.ok("PUT", "/fints", json!({ "product": "TESTPRODUKT" })).await;
    c
}

async fn next(c: &Client, step: &Value, answer: Option<&str>) -> (StatusCode, Value) {
    let path = format!("/fints/{}", step["id"].as_str().unwrap());
    let (status, answer) = c.send("POST", &path, json!({ "nr": step["nr"], "answer": answer })).await;
    (status, if status.is_success() { answer["result"].clone() } else { answer })
}

/// Follows the steps until the bank asks for something or is done.
async fn asked(c: &Client, mut step: Value) -> Value {
    while step["step"] == "working" {
        let (status, following) = next(c, &step, None).await;
        assert_eq!(status, StatusCode::OK, "{following}");
        step = following;
    }
    step
}

async fn start(c: &Client, body: Value) -> Value {
    let step = c.ok("POST", "/fints", body).await["result"].clone();
    asked(c, step).await
}

async fn say(c: &Client, step: &Value, answer: &str) -> Value {
    let (status, step) = next(c, step, Some(answer)).await;
    assert_eq!(status, StatusCode::OK, "{step}");
    asked(c, step).await
}

/// Starts and returns the code it fails with.
async fn failing(c: &Client, body: Value) -> String {
    let (mut status, mut answer) = c.send("POST", "/fints", body).await;
    let mut step = answer["result"].clone();
    while status.is_success() {
        assert!(matches!(step["step"].as_str(), Some("working" | "confirm")), "{step}");
        (status, answer) = next(c, &step, None).await;
        step = answer.clone();
    }
    answer["error"].as_str().unwrap().to_owned()
}

async fn connected(bank: &Bank) -> Client {
    let c = client(bank).await;
    let done = start(&c, typed()).await;
    assert_eq!((&done["step"], &done["name"]), (&json!("done"), &json!("Hausbank")));
    c
}

async fn fetch(c: &Client) -> (StatusCode, Value) {
    let (status, answer) = c.send("POST", "/banks/Hausbank/fetch", json!({})).await;
    (status, answer["error"].clone())
}

async fn trouble(c: &Client) -> Value {
    named(&c.state().await["banks"], "Hausbank")["trouble"].clone()
}

/// Lets the server do what it does by itself, on a day when the bank is due.
async fn background(c: &Client) {
    c.app.db().execute("UPDATE bank SET due_at = NULL", []).unwrap();
    let work = tokio::spawn(cashcalibur::clockwork::run(c.app.clone()));
    tokio::time::sleep(Duration::from_millis(500)).await;
    work.abort();
}

#[tokio::test]
async fn an_approval_in_the_banking_app_brings_accounts_and_bookings() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.guarded = vec!["HKIDN"];
        desk.waits = 1;
        desk.challenge = "Bitte <b>freigeben</b><br>Anmeldung".into();
    }
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!(step["step"], "confirm");
    assert_eq!((&step["text"], &step["button"]), (&json!("Bitte freigeben\nAnmeldung"), &json!(false)));
    let (_, step) = next(&c, &step, None).await;
    assert_eq!(asked(&c, step).await["name"], "Hausbank");

    let giro = c.account("Girokonto").await;
    assert_eq!((&giro["bank"], &giro["balance"], &giro["kind"]), (&json!("Hausbank"), &json!(348766), &json!("giro")));
    assert_eq!(c.booking("Kiosk am Eck").await["amount"], -1234);
    assert_eq!(c.booking("Beispiel GmbH").await["amount"], 250000);
    let seen = bank.desk().seen.clone();
    assert!(
        seen.iter().all(|s| s.pin == PIN && s.orders.iter().all(|o| ["HKIDN", "HKVVB", "HKSYN", "HKTAN", "HKSAL", "HKKAZ", "HKEND"].contains(&o.as_str())))
    );
    assert_eq!(seen[0].product, "TESTPRODUKT");
}

#[tokio::test]
async fn a_bank_that_must_not_be_asked_by_itself_gets_a_button() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.methods = vec![bank::APP_BY_HAND];
        desk.guarded = vec!["HKIDN"];
        desk.waits = 1;
    }
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!((&step["step"], &step["button"]), (&json!("confirm"), &json!(true)));
    let messages = bank.desk().seen.len();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(bank.desk().seen.len(), messages);
    let too_early = say(&c, &step, "").await;
    assert_eq!(too_early["step"], "confirm");
    assert_eq!(say(&c, &too_early, "").await["step"], "done");
}

#[tokio::test]
async fn a_wrong_tan_can_be_typed_again() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.methods = vec![bank::READER];
        desk.guarded = vec!["HKKAZ"];
    }
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!((&step["step"], &step["wrong"], &step["text"]), (&json!("tan"), &json!(false), &json!("Bitte bestätigen")));
    let step = say(&c, &step, "999999").await;
    assert_eq!((&step["step"], &step["wrong"]), (&json!("tan"), &json!(true)));
    assert_eq!(say(&c, &step, " 123456 ").await["step"], "done");
    assert_eq!(c.booking("Kiosk am Eck").await["amount"], -1234);
}

#[tokio::test]
async fn the_picture_for_the_reader_is_handed_on() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.methods = vec![bank::READER];
        desk.guarded = vec!["HKIDN"];
        desk.picture = [&[0, 9][..], b"image/png", &[0, 4], b"\x89PNG"].concat();
    }
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!((&step["picture"], &step["flicker"]), (&json!("data:image/png;base64,iVBORw=="), &Value::Null));

    bank.desk().picture = b"11048813833205".to_vec();
    let step = start(&c, typed()).await;
    assert_eq!((&step["picture"], &step["flicker"]), (&Value::Null, &json!("11048813833205")));
}

#[tokio::test]
async fn who_has_several_methods_picks_one() {
    let bank = Bank::start().await;
    bank.desk().methods = vec![bank::READER, bank::APP];
    bank.desk().guarded = vec!["HKIDN"];
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!(step["step"], "method");
    assert_eq!(step["methods"], json!([{ "id": "910", "name": "chipTAN manuell" }, { "id": "940", "name": "Banking-App" }]));
    let step = say(&c, &step, "911").await;
    assert_eq!(step["step"], "method");
    let step = say(&c, &step, "910").await;
    assert_eq!(step["step"], "tan");
    assert_eq!(say(&c, &step, "123456").await["step"], "done");
    assert_eq!(bank.desk().seen.last().unwrap().method, "910");

    // The next time the choice is known, unless the user wants another.
    assert_eq!(start(&c, json!({ "again": "Hausbank" })).await["step"], "tan");
    assert_eq!(start(&c, json!({ "again": "Hausbank", "choose": true })).await["step"], "method");
}

#[tokio::test]
async fn who_has_several_devices_picks_one_that_is_active() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.methods = vec![bank::NAMED_READER];
        desk.guarded = vec!["HKIDN"];
        desk.devices = vec![(1, "Handy"), (2, "Altes Handy"), (1, "Leser")];
    }
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!((&step["step"], &step["devices"]), (&json!("device"), &json!(["Handy", "Leser"])));
    let step = say(&c, &step, "Leser").await;
    assert_eq!(step["step"], "tan");
    assert_eq!(say(&c, &step, "123456").await["step"], "done");
    assert!(bank.desk().seen.iter().any(|s| s.device == "Leser"));

    bank.desk().devices = vec![(1, "Neues Handy")];
    assert_eq!(start(&c, json!({ "again": "Hausbank" })).await["step"], "tan");
    assert!(bank.desk().seen.iter().any(|s| s.device == "Neues Handy"));
}

#[tokio::test]
async fn a_device_is_typed_where_the_bank_has_no_list() {
    let bank = Bank::start().await;
    bank.desk().methods = vec![bank::NAMED_READER];
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    assert_eq!((&step["step"], &step["devices"]), (&json!("device"), &json!([])));
    assert_eq!(say(&c, &step, "Mein Leser").await["step"], "done");
    assert!(bank.desk().seen.iter().any(|s| s.device == "Mein Leser"));
}

#[tokio::test]
async fn bookings_on_several_pages_all_arrive() {
    let bank = Bank::start().await;
    bank.desk().pages = vec![bank::DECEMBER, bank::LATER];
    let c = connected(&bank).await;
    assert_eq!(c.bookings().await.len(), 3);
    assert_eq!(c.booking("Lichtspielhaus").await["amount"], -2000);
    assert_eq!(fetch(&c).await.0, StatusCode::OK);
    assert_eq!(c.bookings().await.len(), 3);
}

#[tokio::test]
async fn bookings_in_xml_arrive_too() {
    let bank = Bank::start().await;
    bank.desk().camt = true;
    let c = connected(&bank).await;
    assert_eq!(c.booking("Kiosk am Eck").await["amount"], -1234);
    assert_eq!(bank.count("HKKAZ"), 0);
}

#[tokio::test]
async fn a_depot_brings_its_shares() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.accounts = vec![bank::GIRO, bank::DEPOT];
        desk.holdings = Some(bank::depot(&[
            ":35B:ISIN LU0635178014\r\n/DE/ETF127\r\nBEISPIEL MSCI EM\r\n:90B::MRKT//ACTU/EUR40,\r\n:93B::AGGR//UNIT/10,\r\n:19A::HOLD//EUR400,\r\n:70E::HOLD//1STK\r\n230,+EUR",
            ":35B:ISIN LU0635178014\r\n/DE/ETF127\r\nBEISPIEL MSCI EM\r\n:90B::MRKT//ACTU/EUR40,\r\n:93B::AGGR//UNIT/30,\r\n:19A::HOLD//EUR1200,\r\n:70E::HOLD//1STK\r\n234,+EUR",
            ":35B:ISIN DE0001102580\r\nBUND 2032\r\n:90A::MRKT//PRCT/98,5\r\n:93B::AGGR//FAMT/2000,\r\n:19A::HOLD//EUR1970,",
        ]));
    }
    let c = connected(&bank).await;
    let depot = c.account("Depot").await;
    assert_eq!(depot["kind"], "depot");
    let state = c.state().await;
    let fund = named(&state["positions"], "BEISPIEL MSCI EM");
    assert_eq!((&fund["isin"], &fund["pieces"], &fund["price"], &fund["paid"]), (&json!("LU0635178014"), &json!(40.0), &json!(40.0), &json!(33.0)));
    let bond = named(&state["positions"], "BUND 2032");
    assert_eq!((&bond["pieces"], &bond["price"], &bond["paid"]), (&json!(2000.0), &json!(0.985), &Value::Null));

    bank.desk().holdings = Some("\r\nunleserlich\r\n-".into());
    assert_eq!(fetch(&c).await.0, StatusCode::OK);
    assert_eq!(c.state().await["positions"].as_array().unwrap().len(), 2);
    bank.desk().holdings = None;
    assert_eq!(fetch(&c).await.0, StatusCode::OK);
    assert_eq!(c.state().await["positions"], json!([]));
}

#[tokio::test]
async fn a_depot_brings_shares_in_every_currency() {
    let fund = ":35B:ISIN LU0635178014\r\nBEISPIEL MSCI EM\r\n:93B::AGGR//UNIT/10,\r\n:19A::HOLD//EUR400,";
    let share =
        ":35B:ISIN US0000000001\r\nACME CORP\r\n:90B::MRKT//ACTU/USD200,\r\n:93B::AGGR//UNIT/50,\r\n:19A::HOLD//USD10000,\r\n:70E::HOLD//1STK\r\n2150,+USD";
    for list in [[fund, share], [share, fund]] {
        let bank = Bank::start().await;
        {
            let mut desk = bank.desk();
            desk.accounts = vec![bank::DEPOT];
            desk.holdings = Some(bank::depot(&list));
        }
        let c = client(&bank).await;
        let rates = json!({ "asked": "2026-12-22", "per_euro": { "USD": 1.25 } });
        c.app.db().execute("INSERT INTO setting VALUES ('rates', ?)", [rates.to_string()]).unwrap();
        assert_eq!(start(&c, typed()).await["step"], "done");
        let state = c.state().await;
        let position = |name: &str| {
            let p = named(&state["positions"], name);
            json!([p["pieces"], p["price"], p["paid"]])
        };
        assert_eq!((position("BEISPIEL MSCI EM"), position("ACME CORP")), (json!([10.0, 40.0, null]), json!([50.0, 160.0, 120.0])));
        assert_eq!((&state["currency"], &state["banks"][0]["trouble"]), (&json!("EUR"), &Value::Null));
    }
}

#[tokio::test]
async fn a_depot_that_sold_all_but_its_foreign_shares_still_comes() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.accounts = vec![bank::DEPOT];
        desk.holdings = Some(bank::depot(&[
            ":35B:ISIN LU0635178014\r\nBEISPIEL MSCI EM\r\n:93B::AGGR//UNIT/0,\r\n:19A::HOLD//EUR0,",
            ":35B:ISIN US0000000001\r\nACME CORP\r\n:93B::AGGR//UNIT/50,\r\n:19A::HOLD//USD10000,",
        ]));
    }
    let c = client(&bank).await;
    let rates = json!({ "asked": "2026-12-22", "per_euro": { "USD": 1.25 } });
    c.app.db().execute("INSERT INTO setting VALUES ('rates', ?)", [rates.to_string()]).unwrap();
    assert_eq!(start(&c, typed()).await["step"], "done");
    let positions = &c.state().await["positions"];
    assert_eq!((positions.as_array().unwrap().len(), &positions[0]["price"]), (1, &json!(160.0)));
}

#[tokio::test]
async fn an_order_the_bank_turns_down_leaves_the_rest_alone() {
    let bank = Bank::start().await;
    bank.desk().accounts = vec![bank::DEPOT, bank::GIRO];
    bank.desk().refused = [("HKWPD", "9010"), ("HKKAZ", "9210")].into();
    let c = connected(&bank).await;
    let state = c.state().await;
    assert_eq!(state["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(c.account("Girokonto").await["balance"], 348766);
    assert_eq!(bank.count("HKKAZ"), 2, "once from the beginning and once for the days every bank has");

    bank.desk().refused.insert("HKSAL", "9010");
    assert_eq!(fetch(&c).await.1, "bank_refused");
}

#[tokio::test]
async fn bookings_the_bank_keeps_back_for_a_while_are_asked_for_again() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    let before = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 days')";
    c.app.db().execute_batch(&format!("UPDATE bank SET synced_at = {before}; UPDATE account SET synced_at = {before}")).unwrap();
    let synced = named(&c.state().await["banks"], "Hausbank")["synced"].clone();
    bank.desk().refused.insert("HKKAZ", "9210");
    fetch(&c).await;
    assert_eq!(trouble(&c).await, "bank_refused");
    assert_eq!(named(&c.state().await["banks"], "Hausbank")["synced"], synced);

    bank.desk().refused.clear();
    bank.desk().pages = vec![bank::DECEMBER, bank::LATER];
    fetch(&c).await;
    let from = (ZonedDateTime::now() - 44.days()).strftime("%Y%m%d").to_string();
    assert_eq!(bank.desk().seen.iter().rfind(|s| !s.from.is_empty()).unwrap().from, from);
    assert_eq!((trouble(&c).await, c.booking("Lichtspielhaus").await["amount"].clone()), (Value::Null, json!(-2000)));
}

#[tokio::test]
async fn an_account_whose_bookings_a_bank_never_tells_is_no_trouble() {
    let bank = Bank::start().await;
    bank.desk().refused.insert("HKKAZ", "9210");
    let c = connected(&bank).await;
    background(&c).await;
    assert_eq!(trouble(&c).await, Value::Null);
    assert!(named(&c.state().await["banks"], "Hausbank")["synced"].is_string());
}

#[tokio::test]
async fn the_bank_says_what_its_accounts_are() {
    let bank = Bank::start().await;
    bank.desk().accounts = vec![bank::FIXED, bank::CARD];
    let c = connected(&bank).await;
    for (name, kind, sort) in [("Anlage", "sparen", "festgeld"), ("Gold", "giro", "kreditkarte")] {
        let account = c.account(name).await;
        assert_eq!((&account["kind"], &account["sort"]), (&json!(kind), &json!(sort)));
    }
}

#[tokio::test]
async fn an_account_that_shows_up_while_nobody_can_confirm_brings_the_rest_with_the_next_sign_in() {
    let bank = Bank::start().await;
    bank.desk().days = 400;
    let c = connected(&bank).await;
    bank.desk().accounts = vec![bank::GIRO, bank::SAVINGS];
    let ago = |days: i64| (ZonedDateTime::now() - days.days()).strftime("%Y%m%d").to_string();
    let last = || bank.desk().seen.iter().rfind(|s| !s.from.is_empty()).unwrap().from.clone();
    background(&c).await;
    assert_eq!((trouble(&c).await, last()), (Value::Null, "20260924".into()), "what no bank wants a confirmation for");
    assert_eq!(c.account("Sparbuch").await["bank"], "Hausbank");

    let step = start(&c, json!({ "again": "Hausbank", "fields": {} })).await;
    assert_eq!(step["step"], "done", "{step}");
    assert!(last() < ago(300), "{}", last());
    background(&c).await;
    assert_eq!(last(), ago(14));
}

#[tokio::test]
async fn a_bank_that_refuses_without_a_reason_is_asked_again_a_few_times() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().refused.insert("HKIDN", "9800");
    background(&c).await;
    assert_eq!(trouble(&c).await, "service_unclear");
    let soon = "SELECT julianday(due_at) - julianday('now') < 0.9 FROM bank";
    assert!(!c.app.db().query_row(soon, [], |r| r.get::<_, bool>(0)).unwrap(), "a day later");
    bank.desk().refused.clear();
    background(&c).await;
    assert_eq!(trouble(&c).await, Value::Null);

    bank.desk().refused.insert("HKIDN", "9010");
    let given_up = async || named(&c.state().await["banks"], "Hausbank")["givenUp"].clone();
    background(&c).await;
    assert_eq!(given_up().await, false);
    background(&c).await;
    assert_eq!(given_up().await, true);
    let messages = bank.desk().seen.len();
    background(&c).await;
    assert_eq!(bank.desk().seen.len(), messages, "a wrong PIN can hide behind it");
}

#[tokio::test]
async fn a_second_login_at_the_same_bank_is_a_connection_of_its_own() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().accounts = vec![bank::GIRO, bank::SAVINGS];
    let mut other = typed();
    other["fields"]["login"] = json!("partner");
    for _ in 0..2 {
        assert_eq!(start(&c, other.clone()).await["name"], "Hausbank 2");
    }
    let check = |state: Value| {
        assert_eq!((state["banks"].as_array().unwrap().len(), state["accounts"].as_array().unwrap().len()), (2, 2));
        let of = |name: &str| named(&state["accounts"], name)["bank"].clone();
        assert_eq!((of("Girokonto"), of("Sparbuch")), (json!("Hausbank"), json!("Hausbank 2")));
        assert_eq!(
            state["bookings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["name"] == "Beispiel GmbH" && b["account"] == named(&state["accounts"], "Girokonto")["id"])
                .count(),
            1
        );
    };
    check(c.state().await);
    bank.desk().accounts = vec![bank::GIRO];
    assert_eq!(start(&c, typed()).await["name"], "Hausbank");
    background(&c).await;
    assert_eq!(c.state().await["banks"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_wrong_pin_is_sent_once() {
    let bank = Bank::start().await;
    let c = client(&bank).await;
    let mut wrong = typed();
    wrong["fields"]["pin"] = json!("falsch");
    assert_eq!(failing(&c, wrong).await, "pin_wrong");
    assert_eq!(bank.desk().seen.len(), 1);
    assert_eq!(c.state().await["banks"], json!([]));
}

#[tokio::test]
async fn a_stored_pin_the_bank_turned_down_is_not_used_again() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    let before = bank.desk().seen.len();
    background(&c).await;
    let after = bank.desk().seen.len();
    assert!(after > before, "a bank without trouble is fetched in the background");

    bank.desk().pin = "neu".into();
    background(&c).await;
    assert_eq!(bank.desk().seen.len(), after + 1);
    assert_eq!(trouble(&c).await, "pin_wrong");
    background(&c).await;
    assert_eq!(fetch(&c).await, (StatusCode::BAD_GATEWAY, json!("pin_wrong")));
    assert_eq!(failing(&c, json!({ "again": "Hausbank" })).await, "pin_wrong");
    assert_eq!(bank.desk().seen.len(), after + 1);

    let step = start(&c, json!({ "again": "Hausbank", "fields": { "pin": "neu" } })).await;
    assert_eq!(step["step"], "done");
    assert_eq!(trouble(&c).await, Value::Null);
    assert_eq!(fetch(&c).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_wrong_pin_is_noticed_even_if_the_client_hangs_up() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().pin = "neu".into();
    assert!(fetch(&c).now_or_never().is_none());
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(trouble(&c).await, "pin_wrong");
}

#[tokio::test]
async fn a_new_pin_that_is_not_confirmed_does_not_free_the_old_one() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().pin = "neu".into();
    bank.desk().guarded = vec!["HKIDN"];
    bank.desk().waits = 1000;
    assert_eq!(fetch(&c).await.1, "pin_wrong");
    let step = start(&c, json!({ "again": "Hausbank", "fields": { "pin": "neu" } })).await;
    c.ok("DELETE", &format!("/fints/{}", step["id"].as_str().unwrap()), Value::Null).await;
    let messages = bank.desk().seen.len();
    assert_eq!(fetch(&c).await.1, "pin_wrong");
    assert_eq!(bank.desk().seen.len(), messages);
}

#[tokio::test]
async fn a_locked_login_is_left_alone() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().refused.insert("HKIDN", "9931");
    assert_eq!(fetch(&c).await.1, "access_locked");
    let messages = bank.desk().seen.len();
    background(&c).await;
    assert_eq!(fetch(&c).await.1, "access_locked");
    assert_eq!(failing(&c, json!({ "again": "Hausbank" })).await, "access_locked");
    assert_eq!(bank.desk().seen.len(), messages);
}

#[tokio::test]
async fn a_fetch_that_needs_the_user_waits_for_them() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    bank.desk().guarded = vec!["HKIDN"];
    bank.desk().pages = vec![bank::DECEMBER, bank::LATER];
    assert_eq!(fetch(&c).await, (StatusCode::BAD_GATEWAY, json!("confirm_needed")));
    assert_eq!(trouble(&c).await, "confirm_needed");
    let messages = bank.desk().seen.len();
    background(&c).await;
    assert_eq!(fetch(&c).await.1, "confirm_needed");
    assert_eq!(bank.desk().seen.len(), messages, "every try would ring the user's phone");

    let step = start(&c, json!({ "again": "Hausbank" })).await;
    assert_eq!(step["step"], "confirm");
    let (_, step) = next(&c, &step, None).await;
    assert_eq!(asked(&c, step).await["step"], "done");
    assert_eq!(trouble(&c).await, Value::Null);
    assert_eq!(c.booking("Lichtspielhaus").await["amount"], -2000);
    assert_eq!(c.state().await["accounts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn nothing_goes_out_without_a_registered_product() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    c.ok("PUT", "/fints", json!({ "product": "" })).await;
    assert_eq!(c.ok("GET", "/fints", Value::Null).await, json!({ "product": false, "banks": [] }));
    let messages = bank.desk().seen.len();
    assert_eq!(failing(&c, typed()).await, "product_missing");
    assert_eq!(fetch(&c).await.1, "product_missing");
    assert_eq!(bank.desk().seen.len(), messages);
    c.ok("PUT", "/fints", json!({ "product": "ANDERES" })).await;
    assert_eq!(trouble(&c).await, Value::Null);
    assert_eq!(fetch(&c).await.0, StatusCode::OK);
    assert_eq!(c.send("PUT", "/fints", json!({ "product": "x".repeat(26) })).await.1, json!({ "error": "product_wrong" }));

    bank.desk().refused.insert("HKIDN", "9078");
    assert_eq!(fetch(&c).await.1, "product_refused");
}

#[tokio::test]
async fn what_is_typed_is_checked_before_anything_goes_out() {
    let bank = Bank::start().await;
    let c = client(&bank).await;
    for (field, value, code) in [
        ("bank", "Sparkasse", "bank_unknown"),
        ("bank", "", "field_missing"),
        ("address", "", "address_missing"),
        ("address", "http://fints.example.com/", "address_wrong"),
        ("address", "https://192.168.1.1/", "address_wrong"),
        ("address", "https://localhost/", "address_wrong"),
        ("login", " ", "field_missing"),
        ("pin", "", "field_missing"),
    ] {
        let mut body = typed();
        body["fields"][field] = json!(value);
        assert_eq!(failing(&c, body).await, code, "{field} {value}");
    }
    assert_eq!(failing(&c, json!({ "again": "Hausbank" })).await, "not_found");
    assert!(bank.desk().seen.is_empty());
}

#[tokio::test]
async fn banks_are_found_while_typing() {
    let bank = Bank::start().await;
    let c = client(&bank).await;
    let found = c.ok("GET", "/fints?find=trade%20rep", Value::Null).await;
    assert_eq!(found["product"], true);
    assert_eq!(found["banks"], json!([{ "code": "10012345", "bic": "TRBKDEBBXXX", "name": "Trade Republic Bank", "city": "Berlin", "address": false }]));
}

#[tokio::test]
async fn an_answer_counts_for_one_question_only() {
    let bank = Bank::start().await;
    bank.desk().methods = vec![bank::READER];
    bank.desk().guarded = vec!["HKIDN", "HKSAL"];
    let c = client(&bank).await;
    let first = start(&c, typed()).await;
    let second = say(&c, &first, "123456").await;
    assert_eq!((&second["step"], &second["wrong"]), (&json!("tan"), &json!(false)));
    let (_, still) = next(&c, &first, Some("999999")).await;
    assert_eq!(still, second);
    assert_eq!(say(&c, &second, "123456").await["step"], "done");
}

#[tokio::test]
async fn a_stopped_or_replaced_dialog_is_gone() {
    let bank = Bank::start().await;
    bank.desk().methods = vec![bank::READER];
    bank.desk().guarded = vec!["HKIDN"];
    let c = client(&bank).await;
    let first = start(&c, typed()).await;
    let second = start(&c, typed()).await;
    assert_eq!(next(&c, &first, Some("123456")).await, (StatusCode::NOT_FOUND, json!({ "error": "not_found" })));
    c.ok("DELETE", &format!("/fints/{}", second["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!(next(&c, &second, Some("123456")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(c.state().await["banks"], json!([]));
}

#[tokio::test]
async fn everybody_signs_in_at_their_own_bank_with_the_number_of_the_owner() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Girokonto"]).await;
    assert_eq!(mara.send("PUT", "/fints", json!({ "product": "X" })).await, (StatusCode::FORBIDDEN, json!({ "error": "owner_only" })));
    assert_eq!(mara.ok("GET", "/fints", Value::Null).await["product"], true);
    assert_eq!(mara.send("POST", "/fints", json!({ "again": "Hausbank" })).await, (StatusCode::NOT_FOUND, json!({ "error": "not_found" })));

    assert_eq!(start(&mara, typed()).await["name"], "Hausbank");
    let state = mara.state().await;
    let holders: Vec<&Value> = state["accounts"].as_array().unwrap().iter().filter(|a| a["name"] == "Girokonto").map(|a| &a["holder"]).collect();
    assert_eq!(holders, [&json!("1"), &mara.id().await]);
    assert_eq!(owner.state().await["accounts"].as_array().unwrap().iter().filter(|a| a["name"] == "Girokonto").count(), 1);
}

#[tokio::test]
async fn nobody_reaches_or_ends_the_sign_in_of_somebody_else() {
    let bank = Bank::start().await;
    {
        let mut desk = bank.desk();
        desk.methods = vec![bank::APP_BY_HAND];
        desk.guarded = vec!["HKIDN"];
        desk.waits = 1;
    }
    let c = client(&bank).await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    let step = start(&mara, typed()).await;
    assert_eq!(step["step"], "confirm");
    assert_eq!(next(&owner, &step, Some("ok")).await, (StatusCode::NOT_FOUND, json!({ "error": "not_found" })));
    let path = format!("/fints/{}", step["id"].as_str().unwrap());
    assert_eq!(owner.send("DELETE", &path, Value::Null).await.0, StatusCode::NOT_FOUND);
    let own = start(&owner, typed()).await;
    assert_eq!(own["step"], "confirm", "nobody waits for the sign-in of somebody else");
    let step = say(&mara, &step, "ok").await;
    assert_eq!(say(&mara, &step, "ok").await["name"], "Hausbank");
    assert_eq!(owner.state().await["accounts"], json!([]));
}

#[tokio::test]
async fn a_bank_that_is_down_is_asked_again_later() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    let away = Client::at("http://127.0.0.1:9");
    away.ok("PUT", "/fints", json!({ "product": "TESTPRODUKT" })).await;
    assert_eq!(failing(&away, typed()).await, "service_down");

    c.app.db().execute("UPDATE bank SET trouble = 'service_down'", []).unwrap();
    background(&c).await;
    assert_eq!(trouble(&c).await, Value::Null);
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn pin_and_tan_stay_out_of_the_log_and_the_answers() {
    let log = Log::default();
    let into = log.clone();
    let layer = tracing_subscriber::fmt::layer().with_ansi(false).without_time().with_writer(move || into.clone());
    tracing::subscriber::set_global_default(tracing_subscriber::registry().with(layer)).unwrap();

    let bank = Bank::start().await;
    bank.desk().methods = vec![bank::READER];
    bank.desk().guarded = vec!["HKIDN"];
    let c = client(&bank).await;
    let step = start(&c, typed()).await;
    let step = say(&c, &step, "999999").await;
    assert_eq!(say(&c, &step, "123456").await["step"], "done");
    bank.desk().pin = "neu".into();
    assert_eq!(fetch(&c).await.1, "pin_wrong");

    let state = c.state().await.to_string();
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("fints_client") && log.contains("9942"), "nothing was logged");
    let access: Vec<u8> = c.app.db().query_row("SELECT access FROM bank", [], |r| r.get(0)).unwrap();
    for secret in ["geheim", "4711'", "999999", "123456"] {
        assert!(!log.contains(secret), "{secret} in the log");
        assert!(!state.contains(secret), "{secret} in the state");
        assert!(!access.windows(secret.len()).any(|w| w == secret.as_bytes()), "{secret} in the database");
    }
}

#[tokio::test]
async fn a_bank_from_a_backup_without_access_is_connected_anew() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    c.app.db().execute("UPDATE bank SET access = NULL", []).unwrap();
    assert_eq!(failing(&c, json!({ "again": "Hausbank" })).await, "access_missing");
}

#[tokio::test]
async fn a_stored_pin_does_not_go_to_a_new_address() {
    let bank = Bank::start().await;
    let c = connected(&bank).await;
    let elsewhere = "https://elsewhere.example/pintan";
    assert_eq!(failing(&c, json!({ "again": "Hausbank", "fields": { "address": elsewhere } })).await, "field_missing");
    assert_eq!(start(&c, json!({ "again": "Hausbank", "fields": { "address": "https://fints.example.com/pintan" } })).await["step"], "done");
    assert_eq!(start(&c, json!({ "again": "Hausbank", "fields": { "address": elsewhere, "pin": PIN } })).await["step"], "done");
}
