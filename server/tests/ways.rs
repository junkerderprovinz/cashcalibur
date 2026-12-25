mod common;

use common::{Client, Fake, named};
use serde_json::{Value, json};

fn day(d: i64) -> i64 {
    // The first of December 2026, noon.
    1_796_126_400 + (d - 1) * 86_400
}

fn bridge(list: Value) -> Value {
    json!({
        "errlist": [],
        "connections": [{ "conn_id": "c1", "name": "First Harbor Bank", "org_id": "o1", "sfin_url": "x" }],
        "accounts": [
            { "id": "a1", "conn_id": "c1", "name": "Checking", "currency": "EUR", "balance": "500.00", "balance-date": day(20), "transactions": list },
            { "id": "a2", "conn_id": "c1", "name": "Savings", "currency": "EUR", "balance": "9000.00", "balance-date": day(20), "transactions": [] },
        ],
    })
}

async fn connected() -> (Client, Fake) {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    fake.answer(
        "GET /simplefin/accounts",
        bridge(json!([
            { "id": "t1", "posted": day(2), "amount": "-42.50", "description": "REWE Markt" },
            { "id": "t2", "posted": 0, "amount": "-9.00", "description": "Kiosk", "pending": true },
        ])),
    );
    let c = Client::with(&fake);
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    connect(&c).await;
    (c, fake)
}

async fn connect(c: &Client) {
    // https://bridge.test/claim/demo
    let (status, answer) = connect_with(c, "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v").await;
    assert_eq!(status, 200, "{answer}");
}

async fn connect_with(c: &Client, token: &str) -> (u16, Value) {
    let (status, answer) = c.send("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": token } })).await;
    (status.as_u16(), if status.is_success() { answer["result"].clone() } else { answer["error"].clone() })
}

fn asked(fake: &Fake) -> Vec<String> {
    fake.asked().into_iter().filter(|a| a.what == "GET /simplefin/accounts").map(|a| a.query).collect()
}

/// The first and the last day a question covers, in days before now.
fn window(query: &str) -> (i64, i64) {
    let now = jiff::Timestamp::now().as_second();
    let ago = |name: &str| query.split('&').find_map(|q| q.strip_prefix(name)).map_or(0, |s| (now - s.parse::<i64>().unwrap()) / 86_400);
    (ago("start-date="), ago("end-date="))
}

#[tokio::test]
async fn a_second_login_finds_its_old_name_and_accounts_again() {
    let (c, fake) = connected().await;
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [plain("b1", "Other", json!([{ "id": "x", "posted": day(4), "amount": "-10.00", "description": "Diner" }]))] }));
    assert_eq!(connect_with(&c, OTHER).await.1, "SimpleFIN 2");
    for bank in ["SimpleFIN", "SimpleFIN 2"] {
        c.act(json!({ "do": "dropBank", "name": bank })).await;
    }
    assert_eq!(connect_with(&c, OTHER).await.1, "SimpleFIN 2");
    let state = c.state().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), state["bookings"].as_array().unwrap().len()), (3, 2));
    assert_eq!((&named(&state["accounts"], "Other")["connected"], &named(&state["accounts"], "Checking")["connected"]), (&json!(true), &json!(false)));
}

#[tokio::test]
async fn a_used_setup_token_is_good_until_the_connection_stands() {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    fake.refuse("GET /simplefin/accounts", 503);
    let c = Client::with(&fake).begun().await;
    let token = "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v";
    assert_eq!(connect_with(&c, token).await, (502, json!("service_down")));
    fake.refuse("POST /claim/demo", 403);
    fake.answer("GET /simplefin/accounts", bridge(json!([])));
    assert_eq!(connect_with(&c, token).await, (200, json!("SimpleFIN")));
    assert_eq!(fake.asked().iter().filter(|a| a.what == "POST /claim/demo").count(), 1);
    assert_eq!(connect_with(&c, token).await, (502, json!("access_refused")), "nothing of it is kept any longer than needed");
}

#[tokio::test]
async fn a_bank_that_wants_a_new_login_is_named_while_the_others_come() {
    let (c, fake) = connected().await;
    let synced = c.state().await["banks"][0]["synced"].clone();
    let mut broken = bridge(json!([{ "id": "t3", "posted": day(4), "amount": "-3.00", "description": "Bakery" }]));
    broken["errlist"] = json!([{ "code": "con.auth", "msg": "please log in", "conn_id": "c2" }, { "code": "gen.api", "msg": "hello" }]);
    broken["accounts"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "a3", "conn_id": "c2", "name": "Card", "currency": "EUR", "balance": "1.00", "balance-date": day(1) }));
    fake.answer("GET /simplefin/accounts", broken);
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let state = c.state().await;
    assert_eq!((&state["banks"][0]["trouble"], &state["banks"][0]["synced"]), (&json!("access_expired"), &synced));
    assert_eq!(c.booking("Bakery").await["amount"], -300);

    fake.answer("GET /simplefin/accounts", bridge(json!([])));
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!(c.state().await["banks"][0]["trouble"], Value::Null);
}

#[tokio::test]
async fn the_past_is_asked_for_in_pieces_the_service_takes() {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    let one = |id: &str, name: &str| bridge(json!([{ "id": id, "posted": day(2), "amount": "-1.00", "description": name }]));
    fake.answers("GET /simplefin/accounts", &[(200, one("t1", "New")), (200, one("t2", "Older")), (200, bridge(json!([])))]);
    let c = Client::with(&fake).begun().await;
    connect_with(&c, "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v").await;
    let windows: Vec<_> = asked(&fake).iter().map(|q| window(q)).collect();
    assert_eq!(windows.len(), 3, "until nothing is left");
    for (i, (start, end)) in windows.iter().enumerate() {
        assert!(start - end <= 90 && *end == if i == 0 { 0 } else { windows[i - 1].0 }, "{windows:?}");
    }
    assert_eq!(c.bookings().await.len(), 2);

    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!((asked(&fake).len(), window(&asked(&fake)[3]).0), (4, 14));

    c.app.db().execute("UPDATE account SET synced_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-150 days')", []).unwrap();
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let windows: Vec<_> = asked(&fake)[4..].iter().map(|q| window(q)).collect();
    assert_eq!((windows.len(), windows[1].0), (2, 164), "a long gap is closed as well");
}

#[tokio::test]
async fn an_account_that_shows_up_later_brings_its_past() {
    let (c, fake) = connected().await;
    let before = asked(&fake).len();
    let mut more = bridge(json!([]));
    more["accounts"].as_array_mut().unwrap().push(plain("a3", "Card", json!([{ "id": "old", "posted": day(1), "amount": "-5.00", "description": "Cinema" }])));
    fake.answer("GET /simplefin/accounts", more);
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let windows: Vec<_> = asked(&fake)[before..].iter().map(|q| window(q)).collect();
    assert_eq!((windows[0].0, windows[1].1), (14, 14), "{windows:?}");
    assert!(windows[1].0 > 100);
    assert_eq!(c.booking("Cinema").await["amount"], -500);
}

#[tokio::test]
async fn the_past_of_a_foreign_account_does_not_follow_the_rate() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    let dollars = |rate: &str| format!("<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='{rate}'/></Cube></Cube></Envelope>");
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.25"));
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    let mut account = plain("u1", "Dollars", json!([{ "id": "x", "posted": day(4), "amount": "100000.00", "description": "House" }]));
    (account["currency"], account["balance"]) = (json!("USD"), json!("100000.00"));
    fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [account] }));
    connect_with(&c, OTHER).await;
    c.import("Giro", &["01.10.2026;REWE;-10,00"]).await;

    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.00"));
    c.app.db().execute("UPDATE setting SET value = replace(value, '2026-12-22', '2026-12-21') WHERE key = 'rates'", []).unwrap();
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let state = c.state().await;
    let account = named(&state["accounts"], "Dollars");
    assert_eq!((&account["balance"], &account["rates"]), (&json!(10_000_000), &json!({ "USD": 1.0 })));
    let house = named(&state["bookings"], "House");
    assert_eq!((&house["amount"], &house["raw"], &house["currency"]), (&json!(8_000_000), &json!(10_000_000), &json!("USD")));
    let november = state["worth"].as_array().unwrap().iter().find(|w| w["month"] == "2026-11").unwrap();
    assert_eq!(november["value"], c.account("Giro").await["balance"], "nothing was there before the money came");

    c.act(json!({ "do": "split", "id": house["id"], "parts": [{ "category": "Freizeit", "amount": 2_000_000 }] })).await;
    let state = c.state().await;
    let mut parts: Vec<_> = state["bookings"].as_array().unwrap().iter().filter(|b| b["name"] == "House").map(|b| b["raw"].as_i64().unwrap()).collect();
    parts.sort();
    assert_eq!(parts, [2_500_000, 7_500_000]);
    assert_eq!(state["worth"].as_array().unwrap().iter().find(|w| w["month"] == "2026-11").unwrap()["value"], november["value"]);
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!(c.bookings().await.len(), 3, "the parts together are what the bank has");
}

#[tokio::test]
async fn an_account_kept_by_hand_goes_on_as_that_of_the_bank() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "name": "Kiosk", "amount": -2000, "day": "2026-12-03", "account": giro, "category": "Freizeit" })).await;
    let kiosk = c.booking("Kiosk").await["id"].clone();
    c.act(json!({ "do": "patchBooking", "id": kiosk, "note": "Eis" })).await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    fake.answer(
        "GET /simplefin/accounts",
        bridge(json!([
            { "id": "t1", "posted": day(4), "amount": "-20.00", "description": "KIOSK 12" },
            { "id": "t2", "posted": day(5), "amount": "-50.00", "description": "Markthalle" },
        ])),
    );
    connect_with(&c, "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v").await;
    let checking = c.account("Checking").await["id"].clone();
    c.act(json!({ "do": "joinAccount", "id": checking, "with": giro })).await;

    let check = |state: Value| {
        let account = named(&state["accounts"], "Giro");
        assert_eq!((&account["id"], &account["balance"], &account["connected"]), (&giro, &json!(50000), &json!(true)));
        assert_eq!(state["accounts"].as_array().unwrap().len(), 2);
        let bookings = state["bookings"].as_array().unwrap();
        assert_eq!(bookings.len(), 2, "{bookings:?}");
        let kiosk = bookings.iter().find(|b| b["amount"] == -2000).unwrap();
        assert_eq!((&kiosk["note"], &kiosk["category"], &kiosk["own"]), (&json!("Eis"), &json!("Freizeit"), &Value::Null));
    };
    check(c.state().await);
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    check(c.state().await);
    assert_eq!(c.refused(json!({ "do": "joinAccount", "id": giro, "with": giro })).await, "not_found");
}

#[tokio::test]
async fn an_account_kept_by_hand_goes_on_as_one_of_the_bank_only() {
    let (c, _) = connected().await;
    let giro = c.act(json!({ "do": "addAccount", "name": "Giro" })).await;
    let join = async |name: &str| json!({ "do": "joinAccount", "id": c.account(name).await["id"], "with": giro });
    let both = json!({ "do": "all", "commands": [join("Checking").await, join("Savings").await] });
    assert_eq!(c.refused(both).await, "not_found");
    assert_eq!(c.state().await["accounts"].as_array().unwrap().len(), 3, "all or nothing");
}

#[tokio::test]
async fn a_goal_is_fed_on_when_its_account_goes_on_as_that_of_the_bank() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Sparplan", "amount": -5000, "day": "2026-12-04" })).await;
    let feeds = json!([{ "key": format!("Sparplan|{}", giro.as_str().unwrap()), "amount": 5000 }]);
    c.act(json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 5000, "account": giro, "feeds": feeds } })).await;
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    let rate = |id: &str, on: i64| json!({ "id": id, "posted": day(on), "amount": "-50.00", "description": "Mara Muster" });
    fake.answer("GET /simplefin/accounts", bridge(json!([rate("t1", 4)])));
    connect_with(&c, "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v").await;
    c.act(json!({ "do": "joinAccount", "id": c.account("Checking").await["id"], "with": giro })).await;
    assert_eq!(c.state().await["goals"][0]["feeds"][0]["key"], format!("Mara Muster|{}", giro.as_str().unwrap()));
    fake.answer("GET /simplefin/accounts", bridge(json!([rate("t1", 4), rate("t2", 18)])));
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!(c.state().await["goals"][0]["saved"], 5000);
}

#[tokio::test]
async fn an_account_filled_from_a_file_goes_on_as_that_of_the_bank_without_doubles() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    c.import("Giro", &["04.12.2026;Kiosk am Eck;-20,00", "05.12.2026;Markthalle;-50,00", "05.12.2026;Markthalle;-50,00"]).await;
    let giro = c.account("Giro").await["id"].clone();
    fake.answer("POST /claim/demo", json!("https://user:pass@bridge.test/simplefin"));
    let payment = |id: &str, on: i64, amount: &str| json!({ "id": id, "posted": day(on), "amount": amount, "description": "CARD PAYMENT" });
    let list = json!([payment("t1", 4, "-20.00"), payment("t2", 5, "-50.00"), payment("t3", 5, "-50.00"), payment("t4", 5, "-50.00")]);
    fake.answer("GET /simplefin/accounts", bridge(list));
    connect_with(&c, "aHR0cHM6Ly9icmlkZ2UudGVzdC9jbGFpbS9kZW1v").await;
    c.act(json!({ "do": "joinAccount", "id": c.account("Checking").await["id"], "with": giro })).await;
    for _ in 0..2 {
        assert_eq!(c.bookings().await.iter().map(|b| b["amount"].as_i64().unwrap()).sum::<i64>(), -17000);
        assert_eq!((c.bookings().await.len(), c.account("Giro").await["balance"].clone()), (4, json!(50000)));
        c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    }
}

#[tokio::test]
async fn a_connected_bank_brings_its_accounts_and_bookings() {
    let (c, fake) = connected().await;
    let state = c.state().await;
    assert_eq!(
        (named(&state["accounts"], "Checking")["balance"].as_i64(), named(&state["accounts"], "Savings")["balance"].as_i64()),
        (Some(50000), Some(900000))
    );
    assert_eq!(state["bookings"].as_array().unwrap().len(), 1, "what is only announced does not count yet");
    assert_eq!(c.booking("REWE Markt").await["category"], "Lebensmittel");
    let bank = &state["banks"][0];
    assert_eq!((&bank["name"], &bank["via"], &bank["trouble"]), (&json!("SimpleFIN"), &json!("simplefin"), &Value::Null));
    assert_eq!(fake.last("GET /simplefin/accounts").authorization, "Basic dXNlcjpwYXNz");
    assert!(!state.to_string().contains("pass@"), "the way in stays on the server");
}

#[tokio::test]
async fn fetching_again_adds_what_is_new_and_leaves_out_a_deleted_account() {
    let (c, fake) = connected().await;
    c.act(json!({ "do": "deleteAccount", "id": c.account("Savings").await["id"] })).await;
    c.act(json!({ "do": "patchAccount", "id": c.account("Checking").await["id"], "name": "Haushalt" })).await;
    fake.answer(
        "GET /simplefin/accounts",
        bridge(json!([
            { "id": "t1", "posted": day(2), "amount": "-42.50", "description": "REWE Markt" },
            { "id": "t2", "posted": day(3), "amount": "-9.00", "description": "Kiosk" },
        ])),
    );
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    let state = c.state().await;
    let names: Vec<&str> = state["accounts"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!((names, state["bookings"].as_array().unwrap().len()), (vec!["Haushalt"], 2));
}

#[tokio::test]
async fn a_refused_way_in_is_said_and_nothing_is_lost() {
    let (c, fake) = connected().await;
    fake.refuse("GET /simplefin/accounts", 403);
    let (_, answer) = c.send("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!(answer, json!({ "error": "access_refused" }));
    let state = c.state().await;
    assert_eq!((&state["banks"][0]["trouble"], state["bookings"].as_array().unwrap().len()), (&json!("access_refused"), 1));

    c.act(json!({ "do": "dropBank", "name": "SimpleFIN" })).await;
    let state = c.state().await;
    assert_eq!((&state["banks"], state["bookings"].as_array().unwrap().len()), (&json!([]), 1));
}

#[tokio::test]
async fn a_foreign_account_is_shown_in_the_main_currency_and_counted_once() {
    let (c, fake) = connected().await;
    let dollars = |rate: &str| format!("<gesmes:Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='{rate}'/></Cube></Cube></gesmes:Envelope>");
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.25"));
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [
        { "id": "u1", "name": "Dollars", "currency": "USD", "balance": "125.00", "balance-date": day(20), "transactions": [{ "id": "x", "posted": day(4), "amount": "-10.00", "description": "Diner" }] },
    ] }));
    // https://other.test/claim/other
    c.ok("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": "aHR0cHM6Ly9vdGhlci50ZXN0L2NsYWltL290aGVy" } }))
        .await;
    assert_eq!((&c.account("Dollars").await["balance"], &c.booking("Diner").await["amount"]), (&json!(10000), &json!(-800)));
    assert_eq!(c.account("Dollars").await["bank"], "SimpleFIN 2");

    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &dollars("1.00"));
    c.ok("POST", "/banks/SimpleFIN%202/fetch", json!({ "since": 0 })).await;
    assert_eq!(c.bookings().await.iter().filter(|b| b["name"] == "Diner").count(), 1);
}

#[tokio::test]
async fn another_rate_is_no_new_price_of_a_contract() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    let rate = |rate: &str| {
        let rates = format!("<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='{rate}'/></Cube></Cube></Envelope>");
        fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &rates);
    };
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    let deliver = |list: &[(&str, i64, &str)]| {
        let list: Vec<Value> =
            list.iter().map(|(id, at, amount)| json!({ "id": id, "posted": day(*at), "amount": amount, "description": "Streaming" })).collect();
        let mut foreign = plain("u1", "Dollars", json!(list));
        foreign["currency"] = json!("USD");
        fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [foreign] }));
    };
    let fetch = async || {
        c.app.db().execute("UPDATE setting SET value = replace(value, '2026-12-22', '2026-12-21') WHERE key = 'rates'", []).unwrap();
        c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
        let contract = named(&c.state().await["contracts"], "Streaming");
        (contract["amount"].clone(), contract["before"].clone())
    };
    rate("1.25");
    deliver(&[("a", -40, "-9.99")]);
    connect_with(&c, OTHER).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Streaming", "amount": 799, "day": 20, "from": "2026-10" } })).await;
    rate("1.10");
    deliver(&[("a", -40, "-9.99"), ("b", -10, "-9.99")]);
    assert_eq!(fetch().await, (json!(908), Value::Null));
    deliver(&[("a", -40, "-9.99"), ("b", -10, "-9.99"), ("c", 20, "-11.99")]);
    assert_eq!(fetch().await, (json!(1090), json!({ "amount": 908, "until": "2026-11" })));
}

#[tokio::test]
async fn the_last_rates_do_while_new_ones_are_out_of_reach() {
    let fake = Fake::start().await;
    let c = Client::with(&fake).begun().await;
    let dollars = "<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='1.25'/></Cube></Cube></Envelope>";
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", dollars);
    fake.answer("POST /claim/other", json!("https://user:pass@other.test/other"));
    let deliver = |dollars: &str, list: Value| {
        let mut foreign = plain("u1", "Dollars", json!([]));
        (foreign["currency"], foreign["balance"]) = (json!("USD"), json!(dollars));
        fake.answer("GET /other/accounts", json!({ "errlist": [], "connections": [], "accounts": [plain("e1", "Euros", list), foreign] }));
    };
    deliver("125.00", json!([]));
    connect_with(&c, OTHER).await;
    c.app.db().execute("UPDATE setting SET value = replace(value, '2026-12-22', '2026-12-21') WHERE key = 'rates'", []).unwrap();
    fake.refuse("GET /stats/eurofxref/eurofxref-daily.xml", 503);
    deliver("250.00", json!([{ "id": "x", "posted": day(4), "amount": "-10.00", "description": "Diner" }]));
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    assert_eq!((&c.account("Dollars").await["balance"], &c.booking("Diner").await["amount"]), (&json!(20000), &json!(-1000)));
    assert_eq!(c.state().await["banks"][0]["trouble"], Value::Null);
}

const OTHER: &str = "aHR0cHM6Ly9vdGhlci50ZXN0L2NsYWltL290aGVy";

fn plain(id: &str, name: &str, list: Value) -> Value {
    json!({ "id": id, "conn_id": "c1", "name": name, "currency": "EUR", "balance": "10.00", "balance-date": day(20), "transactions": list })
}

#[tokio::test]
async fn an_archived_account_comes_back_with_a_new_connection_only() {
    let (c, _fake) = connected().await;
    let archive = async |name: &str| {
        c.act(json!({ "do": "patchAccount", "id": c.account(name).await["id"], "archived": true })).await;
    };
    archive("Savings").await;
    c.ok("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await;
    connect(&c).await;
    assert_eq!(c.account("Savings").await["archived"], true, "its bank was never gone");

    c.act(json!({ "do": "dropBank", "name": "SimpleFIN" })).await;
    connect(&c).await;
    assert_eq!(c.account("Savings").await["archived"], false);
}

#[tokio::test]
async fn only_the_owner_connects() {
    let (c, _) = connected().await;
    let owner = c.locked("correct horse").await;
    let code = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await;
    let mara = c.accept(&code, "mara mag meer").await;
    assert_eq!(mara.send("POST", "/banks/SimpleFIN/fetch", json!({ "since": 0 })).await.1, json!({ "error": "owner_only" }));
    assert_eq!(mara.state().await["banks"], json!([]));
}

#[tokio::test]
async fn a_setup_token_does_not_lead_into_the_home_network() {
    let fake = Fake::start().await;
    fake.answer("POST /claim/demo", json!("https://user:pass@router.lan/simplefin"));
    let c = Client::with(&fake).begun().await;
    let connect = async |claim: &str| {
        use base64::Engine;
        let token = base64::engine::general_purpose::STANDARD.encode(claim);
        c.send("POST", "/banks", json!({ "since": 0, "way": "simplefin", "name": "SimpleFIN", "fields": { "token": token } })).await.1
    };
    assert_eq!(connect("https://192.168.1.1/claim/demo").await, json!({ "error": "token_wrong" }));
    assert!(fake.asked().is_empty());
    assert_eq!(connect("https://bridge.test/claim/demo").await, json!({ "error": "access_refused" }));
    assert_eq!(fake.asked().len(), 1);
}
