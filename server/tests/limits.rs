//! What a change may carry, and that nothing already stored stops the app.

mod common;

use common::{Client, named};
use serde_json::{Value, json};

fn rule(words: &[String]) -> Value {
    json!({ "do": "putRule", "words": words, "place": { "category": "Freizeit" }, "old": true })
}

fn project(words: &[String]) -> Value {
    json!({ "do": "putProject", "project": { "name": "Reise", "art": "reisen", "from": "2026-10-01", "to": "2026-10-31", "budget": null, "words": words } })
}

fn contract(from: &str, until: Value) -> Value {
    json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 1000, "day": 1, "from": from, "until": until } })
}

fn loan(from: &str, end: &str) -> Value {
    let loan = json!({ "name": "Autokredit", "art": "auto", "sum": 900_000, "rate": 4.9, "pay": 16_943, "from": from, "extras": [] });
    json!({ "do": "putLoan", "loan": loan, "now": { "pay": 16_943, "end": end } })
}

#[tokio::test]
async fn a_rule_and_a_collection_have_a_hundred_words_at_most() {
    let c = Client::new().await;
    let words: Vec<String> = (0..101).map(|i| format!("Laden {i}")).collect();
    for command in [rule(&words), project(&words)] {
        assert_eq!(c.refused(command).await, "too_many_words");
    }
    for command in [rule(&["a".repeat(201)]), project(&["a".repeat(201)])] {
        assert_eq!(c.refused(command).await, "text_too_long");
    }
    c.act(rule(&words[..100])).await;
    c.act(project(&words[..100])).await;
    assert_eq!(c.state().await["rules"][0]["also"].as_array().unwrap().len(), 99);
}

#[tokio::test]
async fn names_and_notes_have_an_end() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let long = "a ".repeat(100) + "b";
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Kiosk", "amount": -500 })).await;
    for command in [
        json!({ "do": "addAccount", "name": long }),
        json!({ "do": "patchAccount", "id": giro, "name": long }),
        json!({ "do": "addBooking", "account": giro, "name": long, "amount": -500 }),
        json!({ "do": "editBooking", "id": id, "account": giro, "name": long, "amount": 500, "day": "2026-12-01" }),
        json!({ "do": "putCategory", "category": { "name": long, "hue": 1, "subs": [] } }),
        json!({ "do": "putCategory", "category": { "name": "Neu", "hue": 1, "subs": [{ "name": long }] } }),
        json!({ "do": "putGoal", "goal": { "name": long, "art": "rad", "target": 1, "monthly": 0, "account": giro } }),
        json!({ "do": "putPerson", "id": "1", "name": long }),
        json!({ "do": "patchBooking", "id": id, "note": "a".repeat(20_001) }),
        json!({ "do": "patchBooking", "id": id, "art": "a".repeat(2_001) }),
    ] {
        assert_eq!(c.refused(command).await, "text_too_long");
    }
    c.act(json!({ "do": "patchBooking", "id": id, "note": "a".repeat(20_000) })).await;
    c.act(json!({ "do": "patchAccount", "id": giro, "name": "ß".repeat(200) })).await;
}

#[tokio::test]
async fn a_request_holds_a_few_hundred_commands_at_most() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let one = json!({ "do": "patchAccount", "id": giro, "archived": false });
    let all = |list: Vec<Value>| json!({ "do": "all", "commands": list });
    assert_eq!(c.refused(all(vec![one.clone(); 500])).await, "too_many");
    assert_eq!(c.refused(all(vec![all(vec![one.clone(); 250]), all(vec![one.clone(); 250])])).await, "too_many");
    c.act(all(vec![one; 400])).await;
}

#[tokio::test]
async fn years_of_bookings_are_sorted_at_once() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Kiosk;-5,00"]).await;
    let id = c.booking("Kiosk").await["id"].clone();
    assert_eq!(c.act(json!({ "do": "sortMany", "ids": vec![id; 5_000], "place": { "category": "Freizeit" } })).await, 5_000);
}

#[tokio::test]
async fn a_month_has_a_year_somebody_has_lived_in() {
    let c = Client::new().await;
    for month in ["-009999-01", "0001-01", "1899-12", "3000-01", "2026-13", "2026-1", "2026-01-01", "!", ""] {
        assert_eq!(c.refused(contract(month, Value::Null)).await, "month_unknown", "{month}");
        assert_eq!(c.refused(loan(month, "2029-02")).await, "month_unknown", "{month}");
    }
    for month in ["-009999-01", "!", "2026-13"] {
        assert_eq!(c.refused(contract("2026-12", json!(month))).await, "month_unknown", "{month}");
        assert_eq!(c.refused(loan("2026-12", month)).await, "month_unknown", "{month}");
    }
    c.act(contract("1950-02", json!("2050-12"))).await;
    // The client says so of a loan that is never paid off.
    c.act(loan("2026-12", "")).await;
    let kept = named(&c.state().await["contracts"], "Autokredit");
    c.act(json!({ "do": "putContract", "was": "Autokredit", "contract": kept })).await;
}

#[tokio::test]
async fn a_day_has_a_year_somebody_has_lived_in() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let add = |day: &str| json!({ "do": "addBooking", "account": giro, "name": "Kiosk", "amount": -500, "day": day });
    let id = c.act(add("1970-01-01")).await;
    for day in ["-009999-01-01", "1899-12-31", "3000-01-01"] {
        let mut trip = project(&[]);
        trip["project"]["from"] = json!(day);
        let mut club = contract("2026-12", Value::Null);
        club["contract"]["start"] = json!(day);
        let mut credit = loan("2026-12", "2029-02");
        credit["loan"]["extras"] = json!([{ "day": day, "amount": 100, "mode": "less" }]);
        let edit = json!({ "do": "editBooking", "id": id, "account": giro, "name": "Kiosk", "amount": 500, "day": day });
        for command in [add(day), edit, trip, club, credit] {
            assert_eq!(c.refused(command).await, "day_unknown", "{day}");
        }
    }
}

#[tokio::test]
async fn sums_that_run_over_leave_the_app_usable() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Kiosk;-5,00", "02.12.2026;Bäcker;-5,00", "03.12.2026;Markt;-5,00"]).await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    let with = json!([{ "person": "1" }, { "person": "2" }]);
    for name in ["Kiosk", "Bäcker", "Markt"] {
        owner.act(json!({ "do": "putCommon", "id": owner.booking(name).await["id"], "with": with })).await;
    }
    owner
        .app
        .db()
        .execute_batch(
            "PRAGMA ignore_check_constraints = ON;
             UPDATE booking SET amount = -9000000000000000000;
             UPDATE portion SET amount = 4500000000000000000;
             PRAGMA ignore_check_constraints = OFF;",
        )
        .unwrap();
    for who in [&owner, &mara] {
        assert!(who.account("Giro").await["balance"].as_i64().unwrap() < -900_000_000_000_000);
    }
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    owner.state().await;
}

#[tokio::test]
async fn a_contract_with_months_that_are_none_is_still_shown() {
    let c = Client::new().await;
    c.act(contract("2026-12", Value::Null)).await;
    c.app.db().execute("UPDATE contract SET since = '!', until = '!'", []).unwrap();
    let kept = c.state().await["contracts"][0].clone();
    assert_eq!((&kept["from"], &kept["until"], &kept["next"]), (&json!("2026-12"), &Value::Null, &json!("2027-01-01")));
    c.act(json!({ "do": "putContract", "was": "Verein", "contract": kept })).await;
}

#[tokio::test]
async fn a_booking_has_a_hundred_parts_at_most() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Markt;-50,00"]).await;
    let id = c.booking("Markt").await["id"].clone();
    let split = |parts: usize| json!({ "do": "split", "id": id, "parts": vec![json!({ "category": "Freizeit", "amount": 1 }); parts] });
    assert_eq!(c.refused(split(100)).await, "too_many");
    c.act(split(99)).await;
    assert_eq!(c.refused(split(1)).await, "too_many");
    assert_eq!(c.bookings().await.len(), 100);
}

#[tokio::test]
async fn a_statement_with_an_endless_purpose_is_taken_and_cut() {
    let c = Client::new().await;
    let id = c.account("Giro").await["id"].as_str().unwrap().to_owned();
    let text = format!("Datum;Name;Verwendungszweck;Betrag\n01.12.2026;{};{};-5,00\n", "ä".repeat(3000), "ö".repeat(9000));
    assert_eq!(c.file(&format!("account={id}"), text.as_bytes()).await["added"], 1);
    assert_eq!(c.file(&format!("account={id}"), text.as_bytes()).await["added"], 0);
    let longest: i64 = c.app.db().query_row("SELECT max(length(name)) + max(length(purpose)) FROM booking", [], |r| r.get(0)).unwrap();
    assert!(longest <= 2500, "{longest}");
}

#[tokio::test]
async fn nobody_has_more_of_a_thing_than_they_could_look_through() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let club = |i: usize| json!({ "do": "putContract", "contract": { "name": format!("Verein {i}"), "amount": 1000, "day": 1, "from": "2026-12" } });
    let credit = |i: usize| json!({ "do": "putLoan", "loan": { "name": format!("Kredit {i}"), "art": "auto", "sum": 900_000, "rate": 4.9, "pay": 16_943, "from": "2026-12", "extras": [] } });
    let all = |list: Vec<Value>| json!({ "do": "all", "commands": list });
    assert_eq!(c.refused(all((0..101).map(credit).collect())).await, "too_many");
    c.act(all((0..30).map(club).collect())).await;

    let feeds = |count: usize| (0..count).map(|i| json!({ "key": format!("Laden {i}|1"), "amount": 1 })).collect::<Vec<_>>();
    let goal = |feeds: Value| json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "rad", "target": 1, "monthly": 0, "account": giro, "feeds": feeds } });
    assert_eq!(c.refused(goal(json!([{ "key": format!("{}|1", "a".repeat(600)), "amount": 1 }]))).await, "text_too_long");
    assert_eq!(c.refused(goal(json!(feeds(101)))).await, "too_many");

    let subs = |count: usize| (0..count).map(|i| json!({ "name": format!("Fach {i}") })).collect::<Vec<_>>();
    let shelf = |name: &str, count: usize| json!({ "do": "putCategory", "category": { "name": name, "hue": 1, "subs": subs(count) } });
    c.act(shelf("Eins", 900)).await;
    assert_eq!(c.refused(shelf("Zwei", 200)).await, "too_many");

    let tour = |i: usize| json!({ "do": "putProject", "project": { "name": format!("Reise {i}"), "art": "reisen", "from": "2026-10-01", "to": "2026-10-31", "budget": null } });
    assert_eq!(c.refused(all((0..201).map(tour).collect())).await, "too_many");
    let bike = |i: usize| json!({ "do": "putGoal", "goal": { "name": format!("Rad {i}"), "art": "rad", "target": 1, "monthly": 0, "account": giro } });
    assert_eq!(c.refused(all((0..201).map(bike).collect())).await, "too_many");
}

#[tokio::test]
async fn a_payee_has_fifty_contracts_at_most() {
    let c = Client::new().await;
    let club = |i: usize| json!({ "do": "putContract", "contract": { "name": format!("Verein {i}"), "amount": 1000, "day": 1, "from": "2026-12" } });
    c.act(club(0)).await;
    c.app
        .db()
        .execute_batch(
            "UPDATE contract SET payee_key = 'verein';
             INSERT INTO contract (name, payee_key, amount, day, since, made_by)
             WITH n AS (SELECT 1 AS i UNION ALL SELECT i + 1 FROM n WHERE i < 49) SELECT 'Alt ' || i, 'verein', 1000, 1, '2026-12', 1 FROM n;",
        )
        .unwrap();
    assert_eq!(c.refused(json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 1000, "day": 1, "from": "2026-12" } })).await, "too_many");
    c.act(json!({ "do": "putContract", "contract": { "name": "Zeitung", "amount": 1000, "day": 1, "from": "2026-12" } })).await;
}

#[tokio::test]
async fn an_own_name_is_a_text_as_long_as_a_name() {
    let c = Client::new().await;
    let me = |name: Value| json!({ "do": "prefs", "patch": { "me": { "name": name, "street": "", "town": "" } } });
    assert_eq!(c.refused(me(json!("a ".repeat(120)))).await, "text_too_long");
    assert_eq!(c.refused(me(json!(7))).await, "command_unknown");
    c.act(me(json!("Lina Muster"))).await;
    c.act(json!({ "do": "prefs", "patch": { "me": null } })).await;
}

#[tokio::test]
async fn words_that_every_booking_is_compared_with_have_an_end() {
    let c = Client::new().await;
    let all = |list: Vec<Value>| json!({ "do": "all", "commands": list });
    let words = |i: usize| (0..100).map(|n| format!("Laden {}", i * 100 + n)).collect::<Vec<_>>();
    assert_eq!(c.refused(all((0..51).map(|i| rule(&words(i))).collect())).await, "too_many");
    let shelf = |i: usize| json!({ "do": "putCategory", "category": { "name": format!("Fach {i}"), "hue": 1, "words": "laden ".repeat(330), "subs": [] } });
    assert_eq!(c.refused(all((0..51).map(shelf).collect())).await, "too_many");
    c.act(all((0..20).map(shelf).collect())).await;
}
