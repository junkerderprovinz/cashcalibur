mod common;

use common::{Client, Fake, named};
use jiff::civil::date;
use serde_json::{Value, json};

const HALF_A_YEAR: &[&str] = &[
    "30.09.2026;Muster GmbH;2.940,00",
    "30.10.2026;Muster GmbH;2.940,00",
    "30.11.2026;Muster GmbH;2.940,00",
    "01.10.2026;Hausverwaltung Lindenhof;-890,00",
    "02.11.2026;Hausverwaltung Lindenhof;-890,00",
    "01.12.2026;Hausverwaltung Lindenhof;-890,00",
    "28.09.2026;Internet Nord;-34,95",
    "28.10.2026;Internet Nord;-39,95",
    "28.11.2026;Internet Nord;-39,95",
];

#[tokio::test]
async fn regular_payments_are_offered_as_contracts() {
    let c = Client::new().await;
    c.import("Giro", HALF_A_YEAR).await;
    let found = c.state().await["candidates"].clone();
    let internet = named(&found, "Internet Nord");
    assert_eq!((&internet["amount"], &internet["day"], &internet["every"], &internet["from"]), (&json!(3995), &json!(28), &json!(1), &json!("2026-09")));

    c.act(json!({ "do": "takeCandidate", "name": "Internet Nord" })).await;
    c.act(json!({ "do": "declineCandidate", "name": "Hausverwaltung Lindenhof" })).await;
    let state = c.state().await;
    assert_eq!(state["candidates"], json!([]));
    let contract = named(&state["contracts"], "Internet Nord");
    assert_eq!(contract["before"], json!({ "amount": 3495, "until": "2026-09" }));
    assert_eq!(c.booking("Internet Nord").await["contract"], "Internet Nord");

    c.act(json!({ "do": "deleteContract", "name": "Internet Nord" })).await;
    let state = c.state().await;
    assert_eq!((&state["contracts"], &state["candidates"]), (&json!([]), &json!([])));
}

#[tokio::test]
async fn the_costliest_contract_is_offered_first() {
    let c = Client::new().await;
    let rows: Vec<String> = ["10", "11", "12"]
        .iter()
        .flat_map(|month| {
            [("Abo Musik", "-10,99"), ("Hausverwaltung Lindenhof", "-890,00"), ("Internet Nord", "-39,95")]
                .map(|(name, amount)| format!("01.{month}.2026;{name};{amount}"))
        })
        .collect();
    c.import("Giro", &rows.iter().map(String::as_str).collect::<Vec<_>>()).await;
    let state = c.state().await;
    let names: Vec<_> = state["candidates"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Hausverwaltung Lindenhof", "Internet Nord", "Abo Musik"]);
}

#[tokio::test]
async fn what_is_still_to_come_reaches_to_the_salary() {
    let c = Client::new().await;
    c.import("Giro", HALF_A_YEAR).await;
    c.act(json!({ "do": "takeCandidate", "name": "Internet Nord" })).await;
    let upcoming = c.state().await["upcoming"].clone();
    let days: Vec<(&str, i64)> = upcoming.as_array().unwrap().iter().map(|u| (u["day"].as_str().unwrap(), u["amount"].as_i64().unwrap())).collect();
    assert_eq!(days, [("2026-12-28", -3995), ("2026-12-30", 294000)]);
    assert_eq!((&upcoming[0]["contract"], &upcoming[1]["category"]), (&json!("Internet Nord"), &json!("Einkommen")));
}

#[tokio::test]
async fn a_contract_entered_by_hand_can_be_changed_and_ended() {
    let c = Client::new().await;
    let new = json!({ "name": "Verein", "amount": 1500, "day": 4, "from": "2026-12", "every": 3, "category": "Freizeit" });
    c.act(json!({ "do": "putContract", "contract": new })).await;
    let mut contract = named(&c.state().await["contracts"], "Verein");
    contract["until"] = json!("2027-03");
    contract["papers"] = json!({ "customer": "4711" });
    contract["reserve"] = json!(true);
    c.act(json!({ "do": "putContract", "was": "Verein", "contract": contract })).await;
    let after = named(&c.state().await["contracts"], "Verein");
    assert_eq!(
        (&after["until"], &after["papers"]["customer"], &after["reserve"], &after["every"]),
        (&json!("2027-03"), &json!("4711"), &json!(true), &json!(3))
    );
    assert_eq!(c.refused(json!({ "do": "putContract", "contract": { "name": "verein", "amount": 1, "day": 1, "from": "2026-12" } })).await, "name_taken");
}

#[tokio::test]
async fn a_debit_can_come_every_three_years() {
    let c = Client::new().await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Domain", "amount": 4500, "day": 4, "from": "2024-02", "every": 36 } })).await;
    let contract = named(&c.state().await["contracts"], "Domain");
    assert_eq!((&contract["every"], &contract["next"]), (&json!(36), &json!("2027-02-04")));
}

#[tokio::test]
async fn a_contract_keeps_its_beginning_and_its_minimum_term() {
    let c = Client::new().await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Handy", "amount": 1500, "day": 4, "from": "2026-12" } })).await;
    let mut contract = named(&c.state().await["contracts"], "Handy");
    assert_eq!((&contract["start"], &contract["term"]), (&Value::Null, &Value::Null));
    (contract["start"], contract["term"]) = (json!("2025-06-12"), json!(24));
    c.act(json!({ "do": "putContract", "was": "Handy", "contract": contract })).await;
    let mut contract = named(&c.state().await["contracts"], "Handy");
    assert_eq!((&contract["from"], &contract["start"], &contract["term"]), (&json!("2026-12"), &json!("2025-06-12"), &json!(24)));
    contract["term"] = Value::Null;
    c.act(json!({ "do": "putContract", "was": "Handy", "contract": contract })).await;
    let contract = named(&c.state().await["contracts"], "Handy");
    assert_eq!((&contract["start"], &contract["term"]), (&json!("2025-06-12"), &Value::Null));
}

#[tokio::test]
async fn dividing_a_debit_changes_no_price() {
    let c = Client::new().await;
    let rent = |day: &str, amount: &str| format!("{day}.2026;Hausverwaltung;-{amount}");
    c.import("Giro", &[&rent("01.10", "890,00"), &rent("02.11", "890,00")]).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Hausverwaltung", "amount": 89000, "day": 1, "from": "2026-10" } })).await;
    let id = c.booking("Hausverwaltung").await["id"].clone();
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 9000 }] })).await;
    let price = async || {
        let contract = named(&c.state().await["contracts"], "Hausverwaltung");
        (contract["amount"].clone(), contract["before"].clone())
    };
    assert_eq!(price().await, (json!(89000), Value::Null));
    c.import("Giro", &[&rent("01.12", "890,00")]).await;
    assert_eq!(price().await, (json!(89000), Value::Null));
    assert_eq!(c.bookings().await.iter().filter(|b| b["contract"] == "Hausverwaltung").count(), 3, "the part goes its own way");
    c.import("Giro", &[&rent("22.12", "910,00")]).await;
    assert_eq!(price().await, (json!(91000), json!({ "amount": 89000, "until": "2026-12" })));
}

#[tokio::test]
async fn two_debits_of_one_provider_side_by_side_are_no_new_price() {
    let c = Client::new().await;
    c.import("Giro", &["09.10.2026;Mobilfunk;-10,00", "09.11.2026;Mobilfunk;-10,00"]).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Mobilfunk", "amount": 1000, "day": 9, "from": "2026-10" } })).await;
    let before = async || named(&c.state().await["contracts"], "Mobilfunk")["before"].clone();
    c.import("Giro", &["09.12.2026;Mobilfunk;-10,00", "09.12.2026;Mobilfunk;-12,00"]).await;
    assert_eq!(before().await, Value::Null, "a second one began beside it");
    c.import("Giro", &["09.11.2026;Mobilfunk;-12,00", "09.10.2026;Mobilfunk;-12,00"]).await;
    assert_eq!(before().await, Value::Null);
}

#[tokio::test]
async fn a_contract_paid_by_hand_knows_its_payment() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let add = async |name: &str, amount: i64, day: &str| {
        c.act(json!({ "do": "addBooking", "account": giro, "name": name, "amount": amount, "category": "Freizeit", "day": day })).await
    };
    let lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 23, "from": "2026-11", "category": "Freizeit" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    add("Klavierlehrer", -8000, "2026-11-23").await;
    assert_eq!(c.state().await["upcoming"][0]["day"], "2026-12-23");
    add("Klavierlehrer", -20000, "2026-12-20").await;
    assert_eq!(c.booking("Klavierlehrer").await["contract"], Value::Null, "too far off its price");
    let other = add("Klavier", -8000, "2026-12-22").await;
    assert_eq!(c.state().await["upcoming"].as_array().unwrap().len(), 1);
    c.act(json!({ "do": "editBooking", "id": other, "account": giro, "name": "Klavierlehrer", "amount": 8000, "day": "2026-12-22" })).await;
    assert_eq!(c.booking("Klavierlehrer").await["contract"], "Klavierlehrer");
    assert_eq!(c.state().await["upcoming"], json!([]));
}

#[tokio::test]
async fn a_payment_that_is_put_right_puts_the_price_right() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 23, "from": "2026-11", "category": "Freizeit" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    let pay = async |amount: i64, day: &str| c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": amount, "day": day })).await;
    let price = async || named(&c.state().await["contracts"], "Klavierlehrer")["amount"].clone();
    pay(-8000, "2026-11-23").await;
    let wrong = pay(-8500, "2026-12-22").await;
    assert_eq!(price().await, 8500);
    let edit = |amount: i64| json!({ "do": "editBooking", "id": wrong, "account": giro, "name": "Klavierlehrer", "amount": amount, "day": "2026-12-22" });
    c.act(edit(8200)).await;
    assert_eq!(price().await, 8200);
    c.act(json!({ "do": "deleteBooking", "id": wrong })).await;
    assert_eq!(price().await, 8000);
}

#[tokio::test]
async fn a_payment_that_becomes_another_one_leaves_its_contract() {
    for (name, amount) in [("Reifen Meier", 8000), ("Klavierlehrer", 80000)] {
        let c = Client::new().await;
        let giro = c.account("Giro").await["id"].clone();
        let lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 28, "from": "2026-12", "category": "Freizeit" });
        c.act(json!({ "do": "putContract", "contract": lesson })).await;
        let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": -8000, "day": "2026-12-22" })).await;
        c.act(json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": amount, "day": "2026-12-22" })).await;
        let state = c.state().await;
        assert_eq!((&state["bookings"][0]["contract"], &state["upcoming"][0]["amount"]), (&Value::Null, &json!(-8000)), "{name}");

        c.import("Giro", &["22.12.2026;Reifen Meier KG;-80,00", "21.12.2026;Klavierlehrer;-80,00"]).await;
        let state = c.state().await;
        let paid: Vec<_> = state["bookings"].as_array().unwrap().iter().filter(|b| b["contract"] == "Klavierlehrer").collect();
        assert_eq!((paid.len(), &paid[0]["day"], &state["contracts"][0]["amount"]), (1, &json!("2026-12-21"), &json!(8000)), "{name}");
    }
}

#[tokio::test]
async fn a_payment_that_only_changes_its_day_or_account_stays_with_its_contract() {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 50000 })).await;
    let (giro, cash) = (c.account("Giro").await["id"].clone(), c.account("Bargeld").await["id"].clone());
    let lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 22, "from": "2026-12" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": -8000, "day": "2026-12-22" })).await;
    c.act(json!({ "do": "editBooking", "id": id, "account": cash, "name": "Klavierlehrer", "amount": 8000, "day": "2026-12-20" })).await;
    assert_eq!(c.booking("Klavierlehrer").await["contract"], "Klavierlehrer");
}

#[tokio::test]
async fn the_price_that_was_typed_comes_back_when_a_wrong_payment_goes() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let price = async || named(&c.state().await["contracts"], "Klavierlehrer")["amount"].clone();
    let pay_wrong = async || {
        let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": -9000, "day": "2026-12-22" })).await;
        assert_eq!(price().await, 9000);
        c.act(json!({ "do": "deleteBooking", "id": id })).await;
    };
    let mut lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 10, "from": "2026-11" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    pay_wrong().await;
    assert_eq!(price().await, 8000);

    c.import("Giro", &["10.11.2026;Klavierlehrer;-80,00", "10.12.2026;Klavierlehrer;-80,00"]).await;
    lesson["amount"] = json!(9000);
    c.act(json!({ "do": "putContract", "was": "Klavierlehrer", "contract": lesson })).await;
    pay_wrong().await;
    assert_eq!(price().await, 9000);
}

#[tokio::test]
async fn a_price_typed_after_a_payment_of_the_day_outlasts_a_wrong_one() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let pay = async |cents: i64| c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": -cents, "day": "2026-12-22" })).await;
    let mut lesson = json!({ "name": "Klavierlehrer", "amount": 8000, "day": 22, "from": "2026-12" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    pay(8000).await;
    lesson["amount"] = json!(9000);
    c.act(json!({ "do": "putContract", "was": "Klavierlehrer", "contract": lesson })).await;
    let wrong = pay(9000).await;
    c.act(json!({ "do": "deleteBooking", "id": wrong })).await;
    assert_eq!(c.state().await["contracts"][0]["amount"], 9000);
}

#[tokio::test]
async fn a_contract_made_with_its_first_payment_goes_along_when_that_is_put_right() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let lesson = json!({ "name": "Klavierlerer", "amount": 80000, "day": 20, "from": "2026-12" });
    c.act(json!({ "do": "putContract", "contract": lesson })).await;
    let first = json!({ "do": "addBooking", "account": giro, "name": "Klavierlerer", "amount": -80000, "day": "2026-12-20", "contract": "Klavierlerer" });
    let id = c.act(first).await;
    let edit = async |name: &str| c.act(json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": 8000, "day": "2026-12-20" })).await;
    let price = async || c.state().await["contracts"][0]["amount"].clone();
    for name in ["Klavierlerer", "Klavierlehrer"] {
        edit(name).await;
        assert_eq!((&c.booking(name).await["contract"], price().await), (&json!("Klavierlerer"), json!(8000)));
    }
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
    let wrong = c.act(json!({ "do": "addBooking", "account": giro, "name": "Klavierlehrer", "amount": -9000, "day": "2026-12-21" })).await;
    assert_eq!(price().await, 9000);
    c.act(json!({ "do": "deleteBooking", "id": wrong })).await;
    assert_eq!(price().await, 8000);
}

#[tokio::test]
async fn the_rate_of_a_loan_comes_back_when_a_wrong_payment_goes() {
    let c = Client::new().await;
    c.act(put_loan(car_loan())).await;
    let giro = c.account("Giro").await["id"].clone();
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Autokredit", "amount": -19643, "day": "2026-12-15" })).await;
    assert_eq!(c.state().await["contracts"][0]["amount"], 19643);
    c.act(json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!(c.state().await["contracts"][0]["amount"], 16943);
}

#[tokio::test]
async fn the_last_debit_of_a_cancelled_contract_can_be_booked_in_the_next_month() {
    let fake = Fake::start().await;
    let c = Client::on(&fake, || date(2026, 11, 3)).begun().await;
    c.import("Giro", &["31.08.2026;Turnverein;-30,00", "30.09.2026;Turnverein;-30,00"]).await;
    let club = json!({ "name": "Turnverein", "amount": 3000, "day": 31, "from": "2026-08", "until": "2026-10" });
    c.act(json!({ "do": "putContract", "contract": club })).await;
    assert_eq!(c.state().await["upcoming"][0]["due"], "2026-10-31");
    c.import("Giro", &["02.11.2026;Turnverein;-30,00"]).await;
    let state = c.state().await;
    assert_eq!((&state["bookings"][0]["contract"], &state["upcoming"], &state["contracts"][0]["next"]), (&json!("Turnverein"), &json!([]), &Value::Null));
}

#[tokio::test]
async fn a_debit_after_the_end_of_a_contract_is_none_of_its_own() {
    let c = Client::new().await;
    c.import("Giro", &["01.10.2026;Turnverein;-30,00"]).await;
    let club = json!({ "name": "Turnverein", "amount": 3000, "day": 1, "from": "2026-10", "until": "2026-10" });
    c.act(json!({ "do": "putContract", "contract": club })).await;
    c.import("Giro", &["01.11.2026;Turnverein;-30,00"]).await;
    let list = c.bookings().await;
    assert_eq!((&list[0]["contract"], &list[1]["contract"]), (&Value::Null, &json!("Turnverein")));
}

#[tokio::test]
async fn a_new_contract_has_the_price_that_was_typed() {
    let c = Client::new().await;
    c.import("Giro", &["20.11.2026;Streaming Eins;-9,99"]).await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "all", "commands": [
        { "do": "putContract", "was": null, "contract": { "name": "Streaming Eins", "amount": 1299, "day": 20, "from": "2026-12", "every": 1 } },
        { "do": "addBooking", "account": giro, "name": "Streaming Eins", "amount": -1299, "day": "2026-12-20", "contract": "Streaming Eins" }
    ] }))
    .await;
    let contract = named(&c.state().await["contracts"], "Streaming Eins");
    assert_eq!((&contract["amount"], &contract["before"]), (&json!(1299), &json!({ "amount": 999, "until": "2026-11" })));
}

#[tokio::test]
async fn a_loan_brings_its_contract_along() {
    let c = Client::new().await;
    let loan = json!({ "name": "Autokredit", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [] });
    let id = c.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 16943, "end": "2029-02" } })).await;
    assert_eq!(named(&c.state().await["contracts"], "Autokredit")["until"], "2029-02");

    let paid = json!({ "id": id, "name": "Auto", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [{ "day": "2026-12-22", "amount": 100000, "mode": "less" }] });
    c.act(json!({ "do": "putLoan", "loan": paid, "now": { "pay": 12000, "end": "2029-02" } })).await;
    let state = c.state().await;
    assert_eq!((&named(&state["contracts"], "Auto")["amount"], &state["loans"][0]["extras"][0]["amount"]), (&json!(12000), &json!(100000)));
    assert_eq!(state["contracts"].as_array().unwrap().len(), 1);

    c.act(json!({ "do": "deleteLoan", "id": id })).await;
    let state = c.state().await;
    assert_eq!((&state["loans"], &state["contracts"]), (&json!([]), &json!([])));
}

#[tokio::test]
async fn a_goal_grows_with_the_recurring_booking_that_feeds_it() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    let goal = json!({ "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 8000, "account": giro, "feeds": [{ "key": format!("Sparplan|{giro}"), "amount": 8000 }] });
    let id = c.act(json!({ "do": "putGoal", "goal": goal })).await;
    c.act(json!({ "do": "payIn", "id": id, "amount": 5000 })).await;
    c.import("Giro", &["03.12.2026;Sparplan;-100,00"]).await;
    assert_eq!(c.state().await["goals"][0]["saved"], 13000);
    c.act(json!({ "do": "deleteGoal", "id": id })).await;
    assert_eq!(c.state().await["goals"], json!([]));
}

#[tokio::test]
async fn a_collection_gathers_what_its_words_fit() {
    let c = Client::new().await;
    c.import("Giro", &["02.11.2026;Reisebüro Peru;-120,00", "10.12.2026;Hotel Lima;-80,00", "11.12.2026;Kiosk;-3,00"]).await;
    let project = json!({ "name": "Peru", "art": "i-peru", "from": "2026-12-01", "to": "2026-12-31", "budget": 100000, "words": ["peru", "lima"] });
    assert_eq!(c.act(json!({ "do": "putProject", "project": project })).await["added"], 1);
    let mut kept = c.state().await["projects"][0].clone();
    let id = kept["id"].clone();
    kept["early"] = json!(true);
    assert_eq!(c.act(json!({ "do": "putProject", "project": kept })).await["added"], 1);

    let hotel = c.booking("Hotel Lima").await["id"].clone();
    c.act(json!({ "do": "patchBooking", "id": hotel, "project": "" })).await;
    c.import("Giro", &["12.12.2026;Museum Lima;-9,00"]).await;
    assert_eq!(c.booking("Museum Lima").await["project"], id);
    let mut kept = c.state().await["projects"][0].clone();
    kept["name"] = json!("Peru 2026");
    assert_eq!(c.act(json!({ "do": "putProject", "project": kept })).await["added"], 0, "what was taken out stays out");

    c.act(json!({ "do": "deleteProject", "id": id })).await;
    assert_eq!(c.booking("Museum Lima").await["project"], Value::Null);
}

#[tokio::test]
async fn wealth_is_known_for_the_months_before() {
    let c = Client::new().await;
    c.import("Giro", &["15.10.2026;Kiosk;-100,00", "15.11.2026;Kiosk;-50,00"]).await;
    let worth = c.state().await["worth"].clone();
    assert_eq!(worth, json!([{ "month": "2026-10", "value": 105000 }, { "month": "2026-11", "value": 100000 }]));
}

#[tokio::test]
async fn in_december_the_wealth_before_january_is_still_known() {
    let c = Client::new().await;
    c.import("Giro", &["15.10.2025;Kiosk;-100,00", "10.01.2026;Bonus;2.000,00", "12.01.2026;Kiosk;-200,00"]).await;
    let worth = c.state().await["worth"].clone();
    assert_eq!((&worth[0], &worth[1]), (&json!({ "month": "2025-12", "value": 100000 - 180000 }), &json!({ "month": "2026-01", "value": 100000 })));
    assert_eq!(worth.as_array().unwrap().len(), 12);
}

#[tokio::test]
async fn an_archived_account_leaves_the_months_before_as_well() {
    let c = Client::new().await;
    c.import("Giro", &["15.11.2026;Kiosk;-50,00"]).await;
    let old = c.act(json!({ "do": "addAccount", "name": "Alt", "balance": 7000 })).await;
    c.import("Alt", &["16.11.2026;Kiosk;-10,00"]).await;
    c.act(json!({ "do": "patchAccount", "id": old, "archived": true })).await;
    assert_eq!(c.state().await["worth"], json!([{ "month": "2026-11", "value": 100000 }]));
}

#[tokio::test]
async fn what_an_account_began_with_can_be_put_right() {
    let c = Client::new().await;
    c.import("Giro", &["15.11.2026;Kiosk;-50,00"]).await;
    let id = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "patchAccount", "id": id, "opening": 120000 })).await;
    assert_eq!(c.account("Giro").await["balance"], 115000);
}

#[tokio::test]
async fn a_salary_stays_expected_whatever_counts_as_spending() {
    let c = Client::new().await;
    c.import("Giro", HALF_A_YEAR).await;
    let before = c.state().await["upcoming"].clone();
    assert!(before.to_string().contains("Muster GmbH"), "{before}");
    let salary = c.booking("Muster GmbH").await["id"].clone();
    let sort = |category: &str| json!({ "do": "sort", "id": salary, "place": { "category": category }, "always": false });
    c.act(sort("Freizeit")).await;
    c.act(json!({ "do": "patchBooking", "id": salary, "aside": true })).await;
    c.act(sort("Einkommen")).await;
    assert_eq!(c.state().await["upcoming"], before);
}

#[tokio::test]
async fn a_goal_takes_no_amounts_below_zero() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let goal = |target: i64, monthly: i64| json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "fahrrad", "target": target, "monthly": monthly, "account": giro } });
    assert_eq!(c.refused(goal(100000, -5000)).await, "amount_negative");
    assert_eq!(c.refused(goal(-100000, 5000)).await, "amount_negative");
    assert_eq!(c.state().await["goals"], json!([]));
    c.act(goal(100000, 0)).await;
}

#[tokio::test]
async fn a_divided_debit_leaves_the_price_of_its_contract_alone() {
    let c = Client::new().await;
    c.import("Giro", &["28.10.2026;Internet Nord;-39,95", "28.11.2026;Internet Nord;-39,95"]).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Internet Nord", "amount": 3995, "day": 28, "from": "2026-10" } })).await;
    let contract = async || {
        let k = named(&c.state().await["contracts"], "Internet Nord");
        (k["amount"].clone(), k["before"].clone())
    };
    c.act(json!({ "do": "split", "id": c.booking("Internet Nord").await["id"], "parts": [{ "category": "Freizeit", "amount": 1000 }] })).await;
    assert_eq!(contract().await, (json!(3995), Value::Null));
    c.import("Giro", &["01.12.2026;Kiosk;-1,00"]).await;
    assert_eq!(contract().await, (json!(3995), Value::Null));
    assert_eq!(c.bookings().await.iter().filter(|b| b["contract"] == "Internet Nord").count(), 2);
}

#[tokio::test]
async fn archiving_an_account_after_moving_its_money_changes_no_month() {
    let c = Client::stranger();
    for name in ["Giro", "Neu"] {
        c.act(json!({ "do": "addAccount", "name": name })).await;
    }
    c.import("Giro", &["15.10.2026;Muster GmbH;950,00", "10.12.2026;Umzug;-950,00"]).await;
    c.import("Neu", &["10.12.2026;Umzug;950,00"]).await;
    let before = c.state().await["worth"].clone();
    assert_eq!(before, json!([{ "month": "2026-10", "value": 95000 }, { "month": "2026-11", "value": 95000 }]));
    c.act(json!({ "do": "patchAccount", "id": c.account("Giro").await["id"], "archived": true })).await;
    assert_eq!(c.state().await["worth"], before);
}

#[tokio::test]
async fn contracts_go_with_their_account_when_asked_to() {
    for along in [false, true] {
        let c = Client::new().await;
        c.act(json!({ "do": "addAccount", "name": "Neu" })).await;
        for (name, amount) in [("Strom Nord", 6000), ("Handy", 1500), ("Verein", 500)] {
            c.act(json!({ "do": "putContract", "contract": { "name": name, "amount": amount, "day": 28, "from": "2026-11" } })).await;
        }
        let loan = json!({ "name": "Autokredit", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [] });
        c.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 16943, "end": "2029-02" } })).await;
        c.import("Giro", &["02.11.2026;Strom Nord;-60,00", "03.11.2026;Handy;-15,00", "04.11.2026;Autokredit;-169,43"]).await;
        c.import("Neu", &["02.12.2026;Strom Nord;-60,00"]).await;
        assert_eq!(c.booking("Autokredit").await["contract"], "Autokredit");
        c.act(json!({ "do": "putContract", "contract": { "name": "Zeitung", "amount": 900, "day": 5, "from": "2026-10", "until": "2026-11" } })).await;
        c.import("Giro", &["05.11.2026;Zeitung;-9,00"]).await;
        c.act(json!({ "do": "deleteAccount", "id": c.account("Giro").await["id"], "contracts": along })).await;
        let state = c.state().await;
        let mut left: Vec<_> = state["contracts"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
        left.sort_unstable();
        assert_eq!(left.contains(&"Handy"), !along);
        left.retain(|name| *name != "Handy");
        assert_eq!(left, ["Autokredit", "Strom Nord", "Verein", "Zeitung"], "what has ended counts nowhere");
        assert_eq!(state["upcoming"].to_string().contains("Handy"), !along);
    }
}

#[tokio::test]
async fn an_end_that_is_named_without_a_notice_period_stops_the_debits() {
    let c = Client::new().await;
    let until = async |month: Value| {
        c.act(json!({ "do": "putContract", "was": "Verein", "contract": { "name": "Verein", "amount": 500, "day": 28, "from": "2026-10", "until": month } }))
            .await;
        let state = c.state().await;
        (state["contracts"][0]["next"].clone(), state["upcoming"].as_array().unwrap().len())
    };
    c.act(json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 500, "day": 28, "from": "2026-10" } })).await;
    c.import("Giro", &["28.11.2026;Verein;-5,00"]).await;
    assert_eq!(until(json!("2026-12")).await, (json!("2026-12-28"), 1));
    assert_eq!(until(json!("2026-11")).await, (Value::Null, 0));
    assert_eq!(until(Value::Null).await, (json!("2026-12-28"), 1));
}

#[tokio::test]
async fn a_contract_counts_again_without_its_archived_account() {
    let c = Client::new().await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 500, "day": 4, "from": "2026-10" } })).await;
    c.import("Giro", &["04.10.2026;Verein;-5,00"]).await;
    let giro = c.account("Giro").await["id"].clone();
    c.act(json!({ "do": "patchAccount", "id": giro, "archived": true })).await;
    assert_eq!(c.state().await["contracts"][0]["next"], Value::Null);
    c.act(json!({ "do": "deleteAccount", "id": giro })).await;
    assert_eq!(c.state().await["contracts"][0]["next"], "2027-01-04");
}

fn car_loan() -> Value {
    json!({ "name": "Autokredit", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [] })
}

fn put_loan(loan: Value) -> Value {
    json!({ "do": "putLoan", "loan": loan, "now": { "pay": 16943, "end": "2029-02" } })
}

const RATES: &[&str] = &["15.10.2026;Nordkredit Bank;-169,43", "16.11.2026;Nordkredit Bank;-169,43", "15.12.2026;Nordkredit Bank;-169,43"];

/// One contract, on the day of the debits and tied to them.
async fn assert_one_rate(c: &Client) {
    let state = c.state().await;
    let list = state["contracts"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!((&list[0]["name"], &list[0]["day"], &list[0]["account"]), (&json!("Autokredit"), &json!(15), &c.account("Giro").await["id"]));
    assert_eq!((&state["candidates"], &c.booking("Nordkredit Bank").await["contract"]), (&json!([]), &json!("Autokredit")));
}

#[tokio::test]
async fn a_loan_finds_its_debits_under_the_name_of_the_bank() {
    let offered = Client::new().await;
    offered.import("Giro", RATES).await;
    offered.act(put_loan(car_loan())).await;
    assert_one_rate(&offered).await;

    let taken = Client::new().await;
    taken.import("Giro", RATES).await;
    taken.act(json!({ "do": "takeCandidate", "name": "Nordkredit Bank" })).await;
    taken.act(put_loan(car_loan())).await;
    assert_one_rate(&taken).await;

    let declined = Client::new().await;
    declined.import("Giro", RATES).await;
    declined.act(json!({ "do": "declineCandidate", "name": "Nordkredit Bank" })).await;
    declined.act(put_loan(car_loan())).await;
    assert_one_rate(&declined).await;

    let later = Client::new().await;
    later.act(put_loan(car_loan())).await;
    later.import("Giro", RATES).await;
    assert_one_rate(&later).await;
}

#[tokio::test]
async fn a_loan_takes_the_day_of_debits_that_carry_its_name() {
    let c = Client::new().await;
    c.act(put_loan(car_loan())).await;
    c.import("Giro", &["15.12.2026;Autokredit;-169,43"]).await;
    assert_eq!(named(&c.state().await["contracts"], "Autokredit")["day"], 15);
}

#[tokio::test]
async fn a_loan_leaves_debits_alone_that_may_be_for_something_else() {
    let two = Client::new().await;
    let other: Vec<String> = RATES.iter().map(|line| line.replace("Nordkredit Bank", "Werkstatt am Ring")).collect();
    two.import("Giro", RATES).await;
    two.import("Giro", &other.iter().map(String::as_str).collect::<Vec<_>>()).await;
    two.act(put_loan(car_loan())).await;
    assert_eq!(two.state().await["candidates"].as_array().unwrap().len(), 2);

    let new = Client::new().await;
    new.import("Giro", RATES).await;
    let mut loan = car_loan();
    loan["from"] = json!("2027-02");
    new.act(put_loan(loan)).await;
    assert_eq!(new.state().await["candidates"][0]["name"], "Nordkredit Bank");
}

/// Three months of a payee.
async fn debited(c: &Client, account: &str, day: i8, payee: &str, amount: &str) {
    let lines: Vec<String> = (10..=12).map(|month| format!("{day}.{month}.2026;{payee};-{amount}")).collect();
    c.import(account, &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// The names of the debits a loan can be tied to.
async fn offered(c: &Client, loan: usize) -> Vec<String> {
    let state = c.state().await;
    state["loans"][loan]["debits"].as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap().to_owned()).collect()
}

fn pick(loan: &Value, name: &str, amount: i64) -> Value {
    json!({ "do": "putLoan", "loan": loan, "now": { "pay": loan["pay"], "end": "2029-02" }, "debit": { "name": name, "amount": amount } })
}

#[tokio::test]
async fn a_debit_that_is_picked_pays_the_loan() {
    let c = Client::new().await;
    debited(&c, "Giro", 15, "Nordkredit Bank", "169,43").await;
    debited(&c, "Giro", 18, "Werkstatt am Ring", "169,43").await;
    c.act(put_loan(car_loan())).await;
    let loan = c.state().await["loans"][0].clone();
    assert_eq!(offered(&c, 0).await.len(), 2);
    assert_eq!((&loan["debits"][0]["amount"], &loan["debits"][0]["day"]), (&json!(16943), &json!("2026-12-15")));

    c.act(pick(&loan, "Werkstatt am Ring", 16943)).await;
    let state = c.state().await;
    assert_eq!(state["loans"][0]["debits"], Value::Null);
    assert_eq!((&state["candidates"][0]["name"], state["candidates"].as_array().unwrap().len()), (&json!("Nordkredit Bank"), 1));
    let contract = named(&state["contracts"], "Autokredit");
    assert_eq!((&contract["day"], &contract["account"], &contract["next"]), (&json!(18), &c.account("Giro").await["id"], &json!("2027-01-18")));
    assert_eq!(c.booking("Werkstatt am Ring").await["contract"], "Autokredit");
    assert_eq!(c.refused(pick(&loan, "Nordkredit Bank", 16943)).await, "not_found", "it has a debit");
}

#[tokio::test]
async fn a_debit_with_another_amount_stops_being_a_contract_of_its_own() {
    let c = Client::new().await;
    debited(&c, "Giro", 15, "Nordkredit Bank", "172,10").await;
    c.act(json!({ "do": "takeCandidate", "name": "Nordkredit Bank" })).await;
    c.act(put_loan(car_loan())).await;
    let state = c.state().await;
    assert_eq!((offered(&c, 0).await, state["contracts"].as_array().unwrap().len()), (vec!["Nordkredit Bank".into()], 2));
    c.act(pick(&state["loans"][0], "Nordkredit Bank", 17210)).await;
    assert_one_rate(&c).await;
    assert_eq!(c.state().await["contracts"][0]["amount"], 17210);

    let mut loan = c.state().await["loans"][0].clone();
    for (pay, taken) in [(16943, 17210), (15000, 15000)] {
        let now = json!({ "pay": pay, "end": "2029-02" });
        loan["art"] = json!("wohnen");
        c.act(json!({ "do": "putLoan", "loan": loan, "now": now })).await;
        assert_eq!(c.state().await["contracts"][0]["amount"], taken);
    }
}

#[tokio::test]
async fn only_what_can_be_the_rate_is_offered_to_a_loan() {
    let c = Client::new().await;
    c.act(put_loan(car_loan())).await;
    assert_eq!(offered(&c, 0).await, [""; 0]);
    debited(&c, "Giro", 1, "Hausverwaltung Lindenhof", "890,00").await;
    c.import("Giro", &["20.06.2026;Kfz Nord;-170,00", "20.09.2026;Kfz Nord;-170,00", "20.12.2026;Kfz Nord;-170,00"]).await;
    c.import("Giro", &["03.06.2026;Verein;-170,00", "03.07.2026;Verein;-170,00", "03.08.2026;Verein;-170,00"]).await;
    debited(&c, "Giro", 15, "Nordkredit Bank", "160,00").await;
    debited(&c, "Giro", 16, "Nordkredit Bank", "290,00").await;
    debited(&c, "Giro", 17, "Sparverein", "168,00").await;
    assert_eq!(offered(&c, 0).await, ["Sparverein", "Nordkredit Bank"], "the nearest first");
    assert_eq!(c.refused(pick(&c.state().await["loans"][0], "Hausverwaltung Lindenhof", 89000)).await, "not_found");

    c.act(pick(&c.state().await["loans"][0], "Nordkredit Bank", 16000)).await;
    let house = json!({ "name": "Hauskredit", "art": "wohnen", "sum": 9000000, "rate": 2.9, "pay": 29500, "from": "2024-03", "extras": [] });
    c.act(json!({ "do": "putLoan", "loan": house, "now": { "pay": 29500, "end": "2059-02" } })).await;
    assert_eq!(offered(&c, 1).await, ["Nordkredit Bank"]);
    c.act(pick(&c.state().await["loans"][1], "Nordkredit Bank", 29000)).await;
    let paid = |name: &str, list: &[Value]| list.iter().filter(|b| b["contract"] == name).map(|b| b["amount"].as_i64().unwrap()).collect::<Vec<_>>();
    let all = c.bookings().await;
    assert_eq!((paid("Autokredit", &all), paid("Hauskredit", &all)), (vec![-16000; 3], vec![-29000; 3]));
}

#[tokio::test]
async fn a_transfer_to_an_own_account_is_never_offered_to_a_loan() {
    let c = Client::new().await;
    let lines = format!("Auftragskonto;Buchungstag;Name;IBAN;Betrag\n{SAVINGS};02.09.2026;Kiosk;;-1,00\n");
    c.file("name=Rate", lines.as_bytes()).await;
    let lines = (10..=12).map(|month| format!("15.{month}.2026;Rate Nord;{SAVINGS};-169,00\n")).collect::<String>();
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    c.file(&format!("account={giro}"), format!("Buchungstag;Name;IBAN;Betrag\n{lines}").as_bytes()).await;
    let ids: Vec<Value> = c.bookings().await.iter().filter(|b| b["name"] == "Rate Nord").map(|b| b["id"].clone()).collect();
    assert_eq!((ids.len(), c.booking("Rate Nord").await["route"].is_array()), (3, true));
    c.act(json!({ "do": "sortMany", "ids": ids, "place": { "category": "Freizeit" } })).await;
    for id in ids {
        c.act(json!({ "do": "patchBooking", "id": id, "aside": false })).await;
    }
    c.act(put_loan(car_loan())).await;
    assert_eq!(offered(&c, 0).await, [""; 0]);
}

#[tokio::test]
async fn a_loan_that_starts_later_is_offered_nothing_from_before() {
    let c = Client::new().await;
    debited(&c, "Giro", 15, "Nordkredit Bank", "160,00").await;
    let mut loan = car_loan();
    loan["from"] = json!("2027-02");
    c.act(put_loan(loan)).await;
    assert_eq!(offered(&c, 0).await, [""; 0]);
}

/// A goal on this account that gets 80 euros of every booking with the key.
async fn fed_goal(c: &Client, account: &Value, key: String) -> Value {
    let goal = json!({ "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 8000, "account": account, "feeds": [{ "key": key, "amount": 8000 }] });
    c.act(json!({ "do": "putGoal", "goal": goal })).await
}

async fn saved(c: &Client) -> i64 {
    c.state().await["goals"][0]["saved"].as_i64().unwrap()
}

async fn feed_key(c: &Client) -> String {
    c.state().await["goals"][0]["feeds"][0]["key"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_goal_gets_its_share_of_every_month_a_statement_brings() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.09.2026;Sparplan;-100,00"]).await;
    fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    let quarter = ["03.10.2026;Sparplan;-100,00", "03.11.2026;Sparplan;-100,00", "03.12.2026;Sparplan;-100,00"];
    c.import("Giro", &quarter).await;
    assert_eq!(saved(&c).await, 24000);
    c.import("Giro", &quarter).await;
    c.import("Giro", &["03.07.2026;Sparplan;-100,00", "03.08.2026;Sparplan;-100,00"]).await;
    assert_eq!(saved(&c).await, 24000);
}

#[tokio::test]
async fn a_booking_entered_by_hand_feeds_a_goal_once() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    let by_hand = |day: &str| json!({ "do": "addBooking", "account": giro, "name": "Sparplan", "amount": -10000, "day": day });
    c.act(by_hand("2026-10-03")).await;
    assert_eq!(saved(&c).await, 0);
    let wrong = c.act(by_hand("2026-12-01")).await;
    assert_eq!(saved(&c).await, 8000);
    c.act(json!({ "do": "deleteBooking", "id": wrong })).await;
    assert_eq!(saved(&c).await, 0);
    c.act(by_hand("2026-12-02")).await;
    c.import("Giro", &["03.12.2026;Sparplan;-100,00"]).await;
    assert_eq!((saved(&c).await, c.bookings().await.len()), (8000, 3));
}

#[tokio::test]
async fn a_goal_follows_what_becomes_of_a_booking_entered_by_hand() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Sparplna", "amount": -10000, "day": "2026-12-02" })).await;
    let edit = |name: &str, amount: i64, day: &str| json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": amount, "day": day });
    c.act(edit("Sparplan", 10000, "2026-12-02")).await;
    assert_eq!(saved(&c).await, 8000);
    c.act(edit("Sparplan", 12000, "2026-12-01")).await;
    assert_eq!(saved(&c).await, 8000);
    c.act(edit("Sparen", 10000, "2026-12-02")).await;
    assert_eq!(saved(&c).await, 0);
    c.import("Giro", &["03.12.2026;Sparplan;-100,00"]).await;
    assert_eq!((saved(&c).await, c.bookings().await.len()), (8000, 2));
}

#[tokio::test]
async fn a_booking_counts_once_even_if_its_goal_lets_go_of_it() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    let id = fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Sparplan", "amount": -10000, "day": "2026-12-02" })).await;
    let goal = json!({ "id": id, "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 0, "account": giro });
    c.act(json!({ "do": "putGoal", "goal": goal })).await;
    c.import("Giro", &["03.12.2026;Sparplan;-100,00"]).await;
    assert_eq!(saved(&c).await, 8000);
}

#[tokio::test]
async fn deleting_any_part_of_a_divided_booking_takes_its_share_back() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Sparplan", "amount": -10000, "day": "2026-12-02" })).await;
    c.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 2000 }] })).await;
    let part = c.bookings().await.into_iter().find(|b| b["amount"] == -2000).unwrap();
    c.act(json!({ "do": "deleteBooking", "id": part["id"] })).await;
    assert_eq!((saved(&c).await, c.bookings().await.len()), (0, 1));
}

const SAVINGS: &str = "DE75512108001245126199";

/// Reads lines of `day;name;amount;iban` into the account of that name.
async fn import_with_iban(c: &Client, account: &str, lines: &[&str]) {
    let id = c.account(account).await["id"].as_str().unwrap().to_owned();
    c.file(&format!("account={id}"), format!("Datum;Name;Betrag;IBAN\n{}\n", lines.join("\n")).as_bytes()).await;
}

#[tokio::test]
async fn a_goal_keeps_growing_when_the_bank_renames_its_booking() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    import_with_iban(&c, "Giro", &[&format!("03.11.2026;Sparrate;-100,00;{SAVINGS}")]).await;
    fed_goal(&c, &giro, format!("Sparrate|{}", giro.as_str().unwrap())).await;
    import_with_iban(&c, "Giro", &["02.12.2026;Buchladen;-100,00;DE89370400440532013000", &format!("03.12.2026;Mara Muster;-100,00;{SAVINGS}")]).await;
    assert_eq!((saved(&c).await, feed_key(&c).await), (8000, format!("Mara Muster|{}", giro.as_str().unwrap())));
}

#[tokio::test]
async fn a_goal_follows_a_booking_of_another_app_that_the_bank_calls_differently() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparrate;-100,00"]).await;
    c.app.db().execute("UPDATE booking SET source = 'Haushaltsbuch'", []).unwrap();
    fed_goal(&c, &giro, format!("Sparrate|{}", giro.as_str().unwrap())).await;
    c.import("Giro", &["03.11.2026;Mara Muster;-100,00", "03.12.2026;Mara Muster;-100,00"]).await;
    assert_eq!((saved(&c).await, c.bookings().await.len()), (8000, 2));
}

#[tokio::test]
async fn a_goal_counts_a_month_that_another_app_brought_first() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    fed_goal(&c, &giro, format!("Sparplan|{}", giro.as_str().unwrap())).await;
    c.import("Giro", &["03.12.2026;Sparen;-100,00"]).await;
    c.app.db().execute("UPDATE booking SET source = 'Haushaltsbuch' WHERE name = 'Sparen'", []).unwrap();
    c.import("Giro", &["03.12.2026;Sparplan;-100,00"]).await;
    assert_eq!((saved(&c).await, c.bookings().await.len()), (8000, 2));
}

#[tokio::test]
async fn a_goal_stays_with_its_booking_when_the_bank_matches_another_payee_to_it() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.11.2026;Sparplan;-100,00"]).await;
    let key = format!("Sparplan|{}", giro.as_str().unwrap());
    fed_goal(&c, &giro, key.clone()).await;
    c.act(json!({ "do": "addBooking", "account": giro, "name": "Sparplan", "amount": -10000, "day": "2026-12-03" })).await;
    c.import("Giro", &["04.12.2026;Buchladen;-100,00"]).await;
    assert_eq!(feed_key(&c).await, key);
}

#[tokio::test]
async fn a_goal_keeps_growing_once_the_target_account_is_known() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    c.import("Giro", &["03.10.2026;Sparrate;-100,00"]).await;
    import_with_iban(&c, "Giro", &[&format!("03.11.2026;Sparrate;-100,00;{SAVINGS}")]).await;
    fed_goal(&c, &giro, format!("Sparrate|{}", giro.as_str().unwrap())).await;
    let target = c.act(json!({ "do": "addAccount", "name": "Tagesgeld", "balance": 0 })).await;
    c.app.db().execute("UPDATE account SET iban = ? WHERE name = 'Tagesgeld'", [SAVINGS]).unwrap();
    import_with_iban(&c, "Giro", &[&format!("03.12.2026;Sparrate;-100,00;{SAVINGS}")]).await;
    let way = format!("Sparrate|{}>{}", giro.as_str().unwrap(), target.as_str().unwrap());
    assert_eq!((saved(&c).await, feed_key(&c).await), (8000, way));
}

#[tokio::test]
async fn a_goal_follows_a_standing_order_to_a_new_account_once_the_old_one_is_given_up() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let target = c.act(json!({ "do": "addAccount", "name": "Tagesgeld", "balance": 0 })).await;
    c.app.db().execute("UPDATE account SET iban = ? WHERE name = 'Tagesgeld'", [SAVINGS]).unwrap();
    let new = c.act(json!({ "do": "addAccount", "name": "Neue Bank", "balance": 0 })).await.as_str().unwrap().to_owned();
    let line = |day: &str| format!("{day};Ich;-100,00;{SAVINGS}");
    import_with_iban(&c, "Giro", &[&line("03.10.2026")]).await;
    let way = |from: &str| format!("Ich|{from}>{}", target.as_str().unwrap());
    fed_goal(&c, &target, way(&giro)).await;

    import_with_iban(&c, "Neue Bank", &[&line("03.11.2026")]).await;
    assert_eq!((saved(&c).await, feed_key(&c).await), (0, way(&giro)));
    c.act(json!({ "do": "patchAccount", "id": giro, "archived": true })).await;
    import_with_iban(&c, "Neue Bank", &[&format!("20.11.2026;Ich;-500,00;{SAVINGS}")]).await;
    assert_eq!((saved(&c).await, feed_key(&c).await), (0, way(&giro)));
    import_with_iban(&c, "Neue Bank", &[&line("03.12.2026")]).await;
    assert_eq!((saved(&c).await, feed_key(&c).await), (8000, way(&new)));
}

#[tokio::test]
async fn a_goal_still_names_the_booking_of_a_deleted_account() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let old = c.act(json!({ "do": "addAccount", "name": "Alt", "balance": 0 })).await;
    let key = format!("Ich|{}>{}", old.as_str().unwrap(), giro.as_str().unwrap());
    fed_goal(&c, &giro, key.clone()).await;
    c.act(json!({ "do": "deleteAccount", "id": old })).await;
    assert_eq!(feed_key(&c).await, key);
}
