mod common;

use common::{Client, named};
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
    c.act(json!({ "do": "patchBooking", "id": salary, "aside": true })).await;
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
        c.act(json!({ "do": "deleteAccount", "id": c.account("Giro").await["id"], "contracts": along })).await;
        let state = c.state().await;
        let mut left: Vec<_> = state["contracts"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
        left.sort_unstable();
        assert_eq!(left.contains(&"Handy"), !along);
        left.retain(|name| *name != "Handy");
        assert_eq!(left, ["Autokredit", "Strom Nord", "Verein"]);
        assert_eq!(state["upcoming"].to_string().contains("Handy"), !along);
    }
}
