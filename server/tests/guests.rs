//! What somebody who is let in finds out and changes by guessing, by linking
//! and by what is left once an account is shared no more.

mod common;

use axum::http::StatusCode;
use common::{Client, named};
use serde_json::{Value, json};

/// The owner shares their giro account with Mara and keeps another one to
/// themselves. Kim sees neither.
async fn flat() -> [Client; 3] {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Geheim", "balance": 500_000 })).await;
    let owner = c.locked("correct horse").await;
    let (mara, kim) = (owner.invites("Mara", &["Giro"]).await, owner.invites("Kim", &[]).await);
    [owner, mara, kim]
}

/// An account of their own.
async fn purse(who: &Client) -> Value {
    who.act(json!({ "do": "addAccount", "name": "Eigenes", "balance": 0 })).await
}

async fn book(who: &Client, account: &str, name: &str, amount: i64) -> Value {
    who.act(json!({ "do": "addBooking", "account": who.account(account).await["id"], "name": name, "amount": amount })).await
}

fn contract(name: &str, amount: i64) -> Value {
    json!({ "do": "putContract", "contract": { "name": name, "amount": amount, "day": 5, "from": "2026-11", "notice": "3 Monate" } })
}

fn project(name: &str, words: &[&str]) -> Value {
    json!({ "do": "putProject", "project": { "name": name, "art": "reisen", "from": "2026-12-01", "to": "2026-12-31", "budget": 90_000, "words": words } })
}

fn rule(words: &[&str], category: &str) -> Value {
    json!({ "do": "putRule", "words": words, "place": { "category": category }, "old": false })
}

fn edit(id: &Value, account: &Value, name: &str, amount: i64) -> Value {
    json!({ "do": "editBooking", "id": id, "account": account, "name": name, "amount": amount, "day": "2026-12-22" })
}

/// A contract, a collection and a rule that nobody else has a hint of.
async fn keeps_to_themselves(owner: &Client) {
    owner.act(contract("Fitness Nord", 3990)).await;
    owner.act(project("Reise", &["Lissabon"])).await;
    owner.act(rule(&["Suchtberatung"], "Freizeit")).await;
}

async fn assert_sees_none_of_it(who: &Client, after: &str) {
    for of in ["contracts", "projects", "rules"] {
        assert_eq!(list(who, of).await, Vec::<Value>::new(), "{of} after {after}");
    }
}

/// Runs a command and takes it back later.
async fn did(who: &Client, command: Value) -> Value {
    let id = who.ok("POST", "/do", json!({ "since": 0, "command": command })).await["undo"].clone();
    json!({ "do": "undo", "id": id })
}

async fn all_share(payer: &Client, booking: &Value) {
    payer.act(json!({ "do": "putCommon", "id": booking, "with": [{ "person": "1" }, { "person": "2" }] })).await;
}

async fn list(who: &Client, of: &str) -> Vec<Value> {
    who.state().await[of].as_array().unwrap().clone()
}

async fn names(who: &Client, of: &str) -> Vec<String> {
    let mut names: Vec<String> = list(who, of).await.iter().map(|x| x["name"].as_str().unwrap().to_owned()).collect();
    names.sort();
    names
}

async fn debts(who: &Client) -> Value {
    who.state().await["pot"]["transfers"].clone()
}

#[tokio::test]
async fn a_guessed_payee_opens_no_contract() {
    let [owner, mara, _] = flat().await;
    owner.act(contract("Fitness Nord", 3990)).await;
    owner.import("Geheim", &["05.12.2026;Fitness Nord;-39,90"]).await;
    book(&mara, "Giro", "Fitness Nord", -3000).await;
    assert_eq!(list(&mara, "contracts").await, Vec::<Value>::new());
    assert_eq!((names(&owner, "contracts").await, list(&owner, "contracts").await[0]["amount"].clone()), (vec!["Fitness Nord".into()], json!(3990)));
    assert_eq!(mara.refused(json!({ "do": "deleteContract", "name": "Fitness Nord" })).await, "not_found");

    // A debit of the owner on the account they share shows it.
    owner.import("Giro", &["06.12.2026;Fitness Nord;-39,90"]).await;
    assert_eq!(names(&mara, "contracts").await, ["Fitness Nord"]);
}

#[tokio::test]
async fn a_guessed_word_opens_no_collection() {
    let [owner, mara, _] = flat().await;
    owner.act(project("Klinik", &["Kurhaus"])).await;
    let id = book(&mara, "Giro", "Hotel Umzug Kurhaus Hochzeit", -100).await;
    assert_eq!(list(&mara, "projects").await, Vec::<Value>::new());
    assert_eq!(named(&owner.state().await["bookings"], "Hotel Umzug Kurhaus Hochzeit").get("project"), None);

    owner.act(json!({ "do": "patchBooking", "id": id, "project": list(&owner, "projects").await[0]["id"] })).await;
    assert_eq!(names(&mara, "projects").await, ["Klinik"]);
}

#[tokio::test]
async fn an_older_booking_opens_nothing_under_a_new_name() {
    let [owner, mara, _] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    let id = book(&mara, "Giro", "Kiosk", -3990).await;
    keeps_to_themselves(&owner).await;
    for guess in ["Suchtberatung Lissabon", "Fitness Nord"] {
        mara.act(edit(&id, &giro, guess, 3990)).await;
        assert_sees_none_of_it(&mara, guess).await;
    }
    mara.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 1000 }] })).await;
    book(&mara, "Giro", "Markt", -100).await;
    assert_sees_none_of_it(&mara, "dividing it").await;
    mara.act(json!({ "do": "join", "id": id })).await;
    let back = book(&mara, "Giro", "Fitness Nord", 3990).await;
    mara.act(json!({ "do": "linkRefund", "id": back, "to": id })).await;
    book(&mara, "Giro", "Markt", -100).await;
    assert_sees_none_of_it(&mara, "a refund").await;
}

#[tokio::test]
async fn an_older_booking_opens_nothing_under_the_name_a_statement_gives_it() {
    let [owner, mara, _] = flat().await;
    book(&mara, "Giro", "Kiosk", -3990).await;
    book(&mara, "Giro", "Markt", -100).await;
    keeps_to_themselves(&owner).await;
    let read = mara.import("Giro", &["22.12.2026;Fitness Nord;-39,90", "22.12.2026;Suchtberatung Lissabon;-1,00"]).await;
    assert_eq!((read["added"].clone(), list(&mara, "bookings").await.len()), (json!(2), 2));
    assert_sees_none_of_it(&mara, "the statement").await;
}

#[tokio::test]
async fn an_older_name_that_comes_back_opens_nothing_that_was_made_in_between() {
    let [owner, mara, _] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    let (gym, clinic) = (book(&mara, "Giro", "Fitness Nord", -3990).await, book(&mara, "Giro", "Suchtberatung Lissabon", -100).await);
    let first = did(&mara, edit(&gym, &giro, "Kiosk", 3990)).await;
    let second = did(&mara, json!({ "do": "deleteBooking", "id": clinic })).await;
    keeps_to_themselves(&owner).await;
    for undo in [second, first] {
        mara.act(undo).await;
    }
    book(&mara, "Giro", "Markt", -100).await;
    assert_eq!(names(&mara, "bookings").await, ["Fitness Nord", "Markt", "Suchtberatung Lissabon"]);
    assert_sees_none_of_it(&mara, "taking it back").await;
}

#[tokio::test]
async fn an_older_booking_opens_nothing_on_another_account() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    let giro = owner.account("Giro").await["id"].clone();
    let (gym, clinic) = (book(&mara, "Eigenes", "Fitness Nord", -3990).await, book(&mara, "Eigenes", "Suchtberatung Lissabon", -100).await);
    // As from before it was written down who enters a booking.
    owner.app.db().execute("UPDATE booking SET named_by = NULL", []).unwrap();
    keeps_to_themselves(&owner).await;
    mara.act(edit(&gym, &giro, "Fitness Nord", 3990)).await;
    mara.act(edit(&clinic, &giro, "Suchtberatung Lissabon", 100)).await;
    assert_sees_none_of_it(&mara, "moving it").await;
}

#[tokio::test]
async fn a_contract_takes_no_payee_from_somebody_who_neither_made_nor_pays_it() {
    for by_statement in [false, true] {
        let [owner, mara, _] = flat().await;
        let giro = owner.account("Giro").await["id"].clone();
        owner.import("Geheim", &["05.12.2026;Klinik;-80,00"]).await;
        owner.act(contract("Strom", 8000)).await;
        let id = owner.act(json!({ "do": "addBooking", "account": giro, "name": "Strom", "amount": -8000, "contract": "Strom" })).await;
        if by_statement {
            mara.import("Giro", &["22.12.2026;Klinik;-80,00"]).await;
        } else {
            mara.act(edit(&id, &giro, "Klinik", 8000)).await;
        }
        book(&owner, "Geheim", "Kiosk", -100).await;
        let hidden = list(&owner, "bookings").await.into_iter().find(|b| b["name"] == "Klinik" && b["account"] != giro).unwrap();
        assert_eq!(hidden.get("contract"), None, "by a statement: {by_statement}");
    }
}

#[tokio::test]
async fn a_contract_follows_the_name_its_debits_have_at_the_bank_of_somebody_else() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    mara.share("Eigenes", &[&owner]).await;
    owner.act(contract("Strom", 8000)).await;
    owner.act(json!({ "do": "addBooking", "account": own, "name": "Strom", "amount": -8000, "contract": "Strom" })).await;
    mara.import("Eigenes", &["22.12.2026;Stadtwerke;-80,00"]).await;
    mara.import("Eigenes", &["22.01.2027;Stadtwerke;-80,00"]).await;
    let tied: Vec<Value> = list(&owner, "bookings").await.iter().map(|b| b["contract"].clone()).collect();
    assert_eq!(tied, ["Strom", "Strom"]);
}

#[tokio::test]
async fn a_loan_leads_no_contract_of_somebody_else_to_a_guessed_payee() {
    let [owner, mara, _] = flat().await;
    owner.import("Giro", &["01.12.2026;Strom;-80,00"]).await;
    owner.act(contract("Strom", 8000)).await;
    owner.import("Geheim", &["05.12.2026;Klinik;-80,00"]).await;
    mara.import("Giro", &["15.10.2026;Klinik;-80,00", "15.11.2026;Klinik;-80,00", "15.12.2026;Klinik;-80,00"]).await;
    let mut loan = json!({ "name": "Strom", "art": "kredit", "sum": 900_000, "rate": 4.9, "pay": 8000, "from": "2026-10", "extras": [] });
    loan["id"] = mara.act(json!({ "do": "putLoan", "loan": loan })).await;
    let picked = json!({ "name": "Klinik", "amount": 8000 });
    mara.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 8000, "end": "2031-02" }, "debit": picked })).await;
    book(&owner, "Geheim", "Kiosk", -100).await;
    let tied: Vec<Value> = list(&owner, "bookings").await.into_iter().filter(|b| b["name"] == "Klinik" && b["contract"] == "Strom").collect();
    assert_eq!(tied, Vec::<Value>::new());
}

#[tokio::test]
async fn a_guessed_category_or_note_opens_no_collection() {
    let [owner, mara, _] = flat().await;
    owner.act(project("Klinik", &["Kurhaus", "Lissabon"])).await;
    mara.act(json!({ "do": "putCategory", "category": { "name": "Kurhaus", "hue": 1, "words": "Buchladen", "subs": [] } })).await;
    let id = book(&owner, "Giro", "Kiosk", -500).await;
    mara.act(json!({ "do": "patchBooking", "id": id, "note": "Lissabon" })).await;
    owner.import("Giro", &["21.12.2026;Buchladen am Markt;-20,00", "22.12.2026;Kiosk;-5,00"]).await;
    assert_eq!(owner.booking("Buchladen am Markt").await["category"], "Kurhaus");
    assert_eq!(list(&mara, "projects").await, Vec::<Value>::new());

    // Nobody else sees this one, and on the other the owner has begun.
    owner.import("Geheim", &["20.12.2026;Buchladen West;-20,00"]).await;
    let klinik = list(&owner, "projects").await[0]["id"].clone();
    assert_eq!(owner.booking("Buchladen West").await["project"], klinik);
    owner.act(json!({ "do": "patchBooking", "id": id, "project": klinik })).await;
    owner.import("Giro", &["19.12.2026;Buchladen Ost;-20,00"]).await;
    assert_eq!(owner.booking("Buchladen Ost").await["project"], klinik);
}

#[tokio::test]
async fn a_contract_follows_to_an_account_of_somebody_else_once_its_maker_has_booked_it_there() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    mara.share("Eigenes", &[&owner]).await;
    owner.import("Geheim", &["05.10.2026;Strom;-80,00"]).await;
    owner.act(contract("Strom", 8000)).await;
    mara.import("Eigenes", &["05.11.2026;Strom;-80,00"]).await;
    let tied = async || list(&owner, "bookings").await.iter().filter(|b| b["account"] == own && b["contract"] == "Strom").count();
    assert_eq!(tied().await, 0);

    let id = book(&owner, "Eigenes", "Strom", -8000).await;
    assert_eq!(tied().await, 2);
    owner.act(json!({ "do": "deleteBooking", "id": id })).await;
    mara.import("Eigenes", &["05.12.2026;Strom;-80,00", "05.12.2026;Gartenverein;-80,00"]).await;
    assert_eq!(tied().await, 2);
}

#[tokio::test]
async fn a_contract_suggests_a_debit_of_somebody_else_to_its_maker_alone() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    owner.import("Geheim", &["05.10.2026;Strom;-80,00"]).await;
    owner.act(contract("Strom", 8000)).await;
    mara.import("Eigenes", &["05.11.2026;Strom;-81,00", "05.12.2026;Strom;-82,00"]).await;
    let debit = mara.booking("Strom").await["id"].clone();
    let tie = json!({ "do": "tieDebit", "name": "Strom", "booking": debit });
    let suggested = async || list(&owner, "contracts").await[0]["fitting"].clone();
    assert_eq!((suggested().await, owner.refused(tie.clone()).await), (Value::Null, "not_found".into()));

    mara.share("Eigenes", &[&owner]).await;
    assert_eq!(suggested().await, json!([debit]));
    assert!(list(&mara, "bookings").await.iter().all(|b| b["contract"].is_null()));
    assert_eq!((names(&mara, "contracts").await.len(), mara.refused(tie.clone()).await), (0, "not_found".into()));

    let undo = did(&owner, tie.clone()).await;
    let tied = async || list(&owner, "bookings").await.iter().filter(|b| b["contract"] == "Strom").count();
    let theirs = list(&owner, "contracts").await[0].clone();
    assert_eq!((tied().await, &theirs["amount"], &theirs["fitting"]), (3, &json!(8200), &Value::Null));
    owner.act(undo).await;
    assert_eq!((tied().await, suggested().await), (1, json!([debit])));

    owner.act(tie).await;
    assert_eq!(list(&mara, "contracts").await[0]["fitting"], Value::Null);
    mara.import("Eigenes", &["05.09.2026;Strom;-80,00"]).await;
    assert_eq!(tied().await, 4);
}

#[tokio::test]
async fn a_contract_only_suggests_what_comes_where_a_debit_is_missing() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    mara.share("Eigenes", &[&owner]).await;
    owner.import("Geheim", &["05.10.2026;Strom;-80,00", "05.11.2026;Strom;-80,00"]).await;
    owner.act(contract("Strom", 8000)).await;
    let suggested = async || list(&owner, "contracts").await[0]["fitting"].clone();
    for row in ["05.12.2026;Strom;-200,00", "20.12.2026;Strom;-80,00", "06.11.2026;Strom;-80,00", "05.12.2026;Stromboli;-80,00", "05.12.2026;Strom;80,00"] {
        mara.import("Eigenes", &[row]).await;
        assert_eq!(suggested().await, Value::Null, "{row}");
    }
    mara.import("Eigenes", &["04.12.2026;Stadtwerke Strom;-78,00"]).await;
    assert_eq!(suggested().await, json!([mara.booking("Stadtwerke Strom").await["id"]]));
}

#[tokio::test]
async fn nobody_owes_for_a_debit_that_the_payer_has_not_entered() {
    let [owner, mara, kim] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    owner.import("Giro", &["05.12.2026;Strom;-80,00"]).await;
    owner.act(contract("Strom", 8000)).await;
    owner.act(json!({ "do": "putCommonContract", "name": "Strom", "with": [{ "person": "1" }, { "person": "3" }] })).await;
    mara.act(json!({ "do": "addBooking", "account": giro, "name": "Kiosk", "amount": -8000, "day": "2026-12-15", "contract": "Strom" })).await;
    mara.act(json!({ "do": "addBooking", "account": giro, "name": "Strom", "amount": -8000, "day": "2026-12-20" })).await;
    assert_eq!(debts(&kim).await, json!([]));

    owner.import("Giro", &["21.12.2026;Strom;-80,00"]).await;
    assert_eq!(debts(&kim).await, json!([{ "from": "3", "to": "1", "amount": 4000 }]));
}

#[tokio::test]
async fn what_somebody_entered_who_is_gone_opens_nothing_to_the_others() {
    let [owner, mara, kim] = flat().await;
    owner.share("Giro", &[&mara, &kim]).await;
    keeps_to_themselves(&owner).await;
    book(&mara, "Giro", "Fitness Nord", -3990).await;
    book(&mara, "Giro", "Suchtberatung", -100).await;
    owner.act(json!({ "do": "dropPerson", "person": mara.id().await })).await;
    book(&kim, "Giro", "Kiosk", -100).await;
    assert_sees_none_of_it(&kim, "somebody has left").await;
}

#[tokio::test]
async fn everybody_has_their_own_number_of_goals_on_a_shared_account() {
    let [owner, mara, _] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    let goal = |i: usize| json!({ "do": "putGoal", "goal": { "name": format!("Rad {i}"), "art": "rad", "target": 1, "monthly": 0, "account": giro } });
    mara.act(json!({ "do": "all", "commands": (0..200).map(goal).collect::<Vec<_>>() })).await;
    assert_eq!(mara.refused(goal(200)).await, "too_many");
    owner.act(goal(200)).await;
    owner.act(json!({ "do": "dropPerson", "person": mara.id().await })).await;
    owner.act(goal(201)).await;
}

#[tokio::test]
async fn a_rule_shows_only_the_words_that_fit_a_payee_its_maker_has_seen_too() {
    let [owner, mara, _] = flat().await;
    owner.import("Giro", &["01.12.2026;Kino am Ring;-10,00"]).await;
    owner.act(rule(&["Kino", "Suchtberatung"], "Freizeit")).await;
    book(&mara, "Giro", "Anwalt Suchtberatung Casino", -1).await;
    let seen = list(&mara, "rules").await;
    assert_eq!((seen.len(), &seen[0]["name"], &seen[0]["also"]), (1, &json!("Kino"), &Value::Null));

    let mut moved = rule(&["Kino"], "Wohnen");
    moved["was"] = json!("Kino");
    mara.act(moved).await;
    let kept = list(&owner, "rules").await;
    assert!(kept.iter().any(|r| r["name"] == "Suchtberatung" && r["category"] == "Freizeit"), "{kept:?}");
    mara.act(json!({ "do": "deleteRule", "name": "Kino" })).await;
    assert_eq!(names(&owner, "rules").await, ["Suchtberatung"]);
}

#[tokio::test]
async fn an_account_somebody_shares_with_its_reader_uncovers_nothing_of_theirs() {
    let [owner, _, kim] = flat().await;
    owner.act(contract("Suchtberatung", 4999)).await;
    owner.act(project("Reise", &["Lissabon"])).await;
    owner.act(rule(&["Scheidungsanwalt", "Goldrand"], "Freizeit")).await;
    let bait = purse(&kim).await;
    kim.share("Eigenes", &[&owner]).await;
    book(&kim, "Eigenes", "Scheidungsanwalt Lissabon Paris", -1).await;
    for amount in [3000, 4999, 6000] {
        book(&kim, "Eigenes", "Suchtberatung", -amount).await;
    }
    for of in ["contracts", "projects", "rules"] {
        assert_eq!(list(&kim, of).await, Vec::<Value>::new(), "{of}");
    }
    kim.act(json!({ "do": "deleteAccount", "id": bait, "contracts": true })).await;
    assert_eq!((names(&owner, "contracts").await, names(&owner, "projects").await), (vec!["Suchtberatung".to_owned()], vec!["Reise".to_owned()]));
}

#[tokio::test]
async fn a_shared_account_that_is_deleted_takes_no_contract_of_somebody_else_along() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    mara.share("Eigenes", &[&owner]).await;
    let paid = book(&owner, "Eigenes", "Strom", -5000).await;
    owner.act(contract("Strom", 5000)).await;
    assert_eq!(named(&owner.state().await["bookings"], "Strom")["id"], paid);
    mara.act(json!({ "do": "deleteAccount", "id": own, "contracts": true })).await;
    assert_eq!(names(&owner, "contracts").await, ["Strom"]);
}

#[tokio::test]
async fn names_of_own_contracts_do_not_tell_of_hidden_ones() {
    let [owner, mara, _] = flat().await;
    owner.act(contract("Netflix", 1299)).await;
    for name in ["Netflix", "Netflix 2", "Spotify", "Spotify 2"] {
        mara.act(contract(name, 100)).await;
    }
    assert_eq!(names(&mara, "contracts").await, ["Netflix", "Netflix 2", "Spotify", "Spotify 2"]);
    assert_eq!(names(&owner, "contracts").await, ["Netflix"]);
}

#[tokio::test]
async fn deleting_an_own_category_tells_nothing_of_hidden_bookings() {
    let [owner, mara, _] = flat().await;
    for word in ["Scheidungsanwalt", "Juwelier"] {
        mara.act(json!({ "do": "putCategory", "category": { "name": format!("Fach {word}"), "hue": 1, "words": word, "subs": [] } })).await;
    }
    book(&owner, "Geheim", "Scheidungsanwalt Dr. Huber", -50_000).await;
    for word in ["Scheidungsanwalt", "Juwelier"] {
        mara.act(json!({ "do": "deleteCategory", "name": format!("Fach {word}"), "to": null })).await;
    }
    assert_eq!(owner.booking("Scheidungsanwalt Dr. Huber").await["category"], Value::Null);
}

#[tokio::test]
async fn a_rule_of_somebody_else_does_not_sort_what_they_cannot_see() {
    let [owner, mara, _] = flat().await;
    owner.act(rule(&["Juwelier Gold"], "Freizeit")).await;
    let own = list(&owner, "rules").await[0].clone();
    book(&mara, "Giro", "Juwelier Gold Einkauf", -1).await;
    mara.act(rule(&["Juwelier Gold"], "Wohnen")).await;
    assert!(list(&owner, "rules").await.contains(&own));
    owner.import("Geheim", &["22.12.2026;Juwelier Gold;-900,00"]).await;
    assert_eq!(owner.booking("Juwelier Gold").await["category"], "Freizeit");
}

#[tokio::test]
async fn a_contract_and_a_collection_stay_with_the_account_when_sharing_ends() {
    let [owner, mara, _] = flat().await;
    let id = book(&owner, "Giro", "Strom", -5000).await;
    mara.act(contract("Strom", 5000)).await;
    let house = mara.act(project("Haus", &[])).await["id"].clone();
    mara.act(json!({ "do": "patchBooking", "id": id, "project": house })).await;
    assert_eq!(owner.booking("Strom").await["contract"], "Strom");

    owner.share("Giro", &[]).await;
    assert_eq!((list(&mara, "contracts").await, list(&mara, "projects").await), (vec![], vec![]));
    assert_eq!((owner.booking("Strom").await["contract"].clone(), names(&owner, "projects").await), (json!("Strom"), vec!["Haus".into()]));
}

#[tokio::test]
async fn a_contract_with_debits_of_its_makers_own_only_lets_go_of_the_others() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    book(&owner, "Giro", "Strom", -5000).await;
    book(&mara, "Eigenes", "Strom", -6000).await;
    mara.act(contract("Strom", 5500)).await;
    let id = owner.booking("Strom").await["id"].clone();
    mara.app.db().execute("UPDATE booking SET contract_id = (SELECT id FROM contract)", []).unwrap();

    owner.share("Giro", &[]).await;
    assert_eq!((list(&owner, "contracts").await, owner.booking("Strom").await.get("contract")), (vec![], None));
    owner
        .act(json!({ "do": "editBooking", "id": id, "account": owner.account("Giro").await["id"], "name": "Strom", "amount": 5700, "day": "2026-12-22" }))
        .await;
    assert_eq!(list(&mara, "contracts").await[0]["amount"], 5500);
}

#[tokio::test]
async fn a_refund_and_its_purchase_part_when_nobody_sees_both() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    let pay = owner
        .act(json!({ "do": "addBooking", "account": owner.account("Giro").await["id"], "name": "Gehalt", "amount": 300_000, "category": "Einkommen" }))
        .await;
    let bought = book(&owner, "Giro", "Fahrrad", -5000).await;
    let buy = book(&mara, "Eigenes", "Kauf", -300_000).await;
    let back = book(&mara, "Eigenes", "Zurück", 100).await;
    mara.act(json!({ "do": "linkRefund", "id": pay, "to": buy })).await;
    mara.act(json!({ "do": "linkRefund", "id": back, "to": bought })).await;

    owner.share("Giro", &[]).await;
    let salary = owner.booking("Gehalt").await;
    assert_eq!((&salary["category"], salary.get("refund")), (&json!("Einkommen"), None));
    mara.act(json!({ "do": "patchBooking", "id": buy, "aside": true })).await;
    assert_eq!(owner.booking("Gehalt").await, salary);

    let edit = |who: &Client, id: &Value, account: Value, name: &str, amount: i64| {
        let command = json!({ "do": "editBooking", "id": id, "account": account, "name": name, "amount": amount, "day": "2026-12-22" });
        let request = json!({ "since": 0, "command": command }).to_string().into_bytes();
        let who = who.copy();
        async move { who.raw("POST", "/do", request).await.0 }
    };
    let (giro, own) = (owner.account("Giro").await["id"].clone(), mara.account("Eigenes").await["id"].clone());
    assert_eq!(edit(&mara, &back, own, "Zurück", 900_000).await, StatusCode::OK);
    assert_eq!(edit(&owner, &bought, giro, "Fahrrad", 1).await, StatusCode::OK);
}

#[tokio::test]
async fn a_booking_that_is_moved_out_of_sight_leaves_the_contract_of_somebody_else() {
    let [owner, mara, _] = flat().await;
    purse(&mara).await;
    let id = book(&owner, "Giro", "Strom", -5000).await;
    book(&mara, "Eigenes", "Strom", -5000).await;
    mara.act(contract("Strom", 5000)).await;
    mara.app.db().execute("UPDATE booking SET contract_id = (SELECT id FROM contract)", []).unwrap();
    owner
        .act(json!({ "do": "editBooking", "id": id, "account": owner.account("Geheim").await["id"], "name": "Strom", "amount": 5000, "day": "2026-12-22" }))
        .await;
    assert_eq!((list(&owner, "contracts").await, names(&mara, "contracts").await), (vec![], vec!["Strom".into()]));
}

#[tokio::test]
async fn a_goal_does_not_grow_with_what_somebody_enters_who_does_not_see_it() {
    let [owner, mara, _] = flat().await;
    let giro = owner.account("Giro").await["id"].as_str().unwrap().to_owned();
    let goal = json!({ "name": "Rad", "art": "rad", "target": 900_000, "monthly": 5000, "account": owner.account("Geheim").await["id"], "feeds": [{ "key": format!("Sparrate|{giro}"), "amount": 5000 }] });
    owner.act(json!({ "do": "putGoal", "goal": goal })).await;
    for day in ["2026-12-01", "2026-12-02"] {
        mara.act(json!({ "do": "addBooking", "account": giro, "name": "Sparrate", "amount": -1, "day": day })).await;
    }
    assert_eq!(list(&owner, "goals").await[0]["saved"], 0);
    owner.import("Giro", &["22.12.2026;Sparrate;-50,00"]).await;
    assert_eq!(list(&owner, "goals").await[0]["saved"], 5000);
}

#[tokio::test]
async fn an_ordinary_goal_is_only_moved_by_whoever_holds_its_account() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    let goal = json!({ "name": "Rad", "art": "rad", "target": 900_000, "monthly": 0, "account": owner.account("Giro").await["id"] });
    owner.act(json!({ "do": "putGoal", "goal": goal })).await;
    let mut seen = list(&mara, "goals").await[0].clone();
    seen["account"] = own;
    assert_eq!(mara.refused(json!({ "do": "putGoal", "goal": seen })).await, "holder_only");
    assert_eq!(names(&owner, "goals").await, ["Rad"]);
}

#[tokio::test]
async fn a_common_expense_is_only_changed_by_whoever_paid_it() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    let trip = book(&owner, "Giro", "Urlaub", -100_000).await;
    let back = book(&mara, "Eigenes", "Erstattung", 5000).await;
    all_share(&owner, &trip).await;
    let owed = debts(&owner).await;
    let giro = owner.account("Giro").await["id"].clone();
    let edit =
        |account: &Value, amount: i64| json!({ "do": "editBooking", "id": trip, "account": account, "name": "Urlaub", "amount": amount, "day": "2026-12-22" });
    for command in [
        edit(&own, 100_000),
        edit(&giro, 100),
        json!({ "do": "split", "id": trip, "parts": [{ "category": "Freizeit", "amount": 99_999 }] }),
        json!({ "do": "linkRefund", "id": back, "to": trip }),
        json!({ "do": "deleteBooking", "id": trip }),
    ] {
        assert_eq!(mara.refused(command.clone()).await, "holder_only", "{command}");
    }
    assert_eq!(debts(&owner).await, owed);

    owner.act(json!({ "do": "split", "id": trip, "parts": [{ "category": "Freizeit", "amount": 40_000 }] })).await;
    let owed = debts(&owner).await;
    assert_eq!(mara.refused(json!({ "do": "join", "id": trip })).await, "holder_only");
    assert_eq!(debts(&owner).await, owed);
    owner.act(json!({ "do": "join", "id": trip })).await;
    owner.act(edit(&owner.account("Geheim").await["id"], 50_000)).await;
    assert_eq!(debts(&owner).await[0]["amount"], 25_000);
}

#[tokio::test]
async fn a_common_expense_never_moves_to_somebody_elses_account() {
    let [owner, mara, _] = flat().await;
    let own = purse(&mara).await;
    mara.share("Eigenes", &[&owner]).await;
    let trip = book(&owner, "Giro", "Urlaub", -100_000).await;
    all_share(&owner, &trip).await;
    let there = json!({ "do": "editBooking", "id": trip, "account": own, "name": "Urlaub", "amount": 100_000, "day": "2026-12-22" });
    assert_eq!(owner.refused(there).await, "holder_only");
}

#[tokio::test]
async fn only_whoever_pays_ends_how_a_contract_is_split() {
    let [owner, mara, _] = flat().await;
    book(&owner, "Giro", "Strom", -8000).await;
    owner.act(contract("Strom", 8000)).await;
    owner.act(json!({ "do": "putCommonContract", "name": "Strom", "with": [{ "person": "1" }, { "person": "2" }] })).await;
    let seen = list(&mara, "contracts").await[0].clone();
    let put = |change: Value| {
        let mut new = seen.clone();
        new.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        json!({ "do": "putContract", "was": "Strom", "contract": new })
    };
    for command in [
        put(json!({ "amount": 1 })),
        put(json!({ "until": "2026-12" })),
        put(json!({ "category": "Umbuchung" })),
        json!({ "do": "deleteContract", "name": "Strom" }),
    ] {
        assert_eq!(mara.refused(command.clone()).await, "holder_only", "{command}");
    }
    let id = owner.booking("Strom").await["id"].clone();
    assert_eq!(mara.refused(json!({ "do": "sort", "id": id, "place": { "category": "Umbuchung" }, "always": true })).await, "holder_only");
    mara.act(put(json!({ "remind": true }))).await;
    assert_eq!(list(&owner, "contracts").await[0]["remind"], true);
}

#[tokio::test]
async fn a_contract_with_debits_that_somebody_cannot_see_is_only_changed_by_whoever_made_it() {
    let [owner, mara, kim] = flat().await;
    owner.act(contract("Strom", 8000)).await;
    owner.import("Giro", &["05.11.2026;Strom;-80,00"]).await;
    owner.import("Geheim", &["05.12.2026;Strom;-80,00"]).await;
    let mut renamed = list(&mara, "contracts").await[0].clone();
    assert_eq!(renamed["theirs"], true);
    renamed["name"] = json!("Licht");
    let rename = json!({ "do": "putContract", "was": "Strom", "contract": renamed });
    let delete = json!({ "do": "deleteContract", "name": "Strom" });
    for command in [&rename, &delete] {
        assert_eq!(mara.refused(command.clone()).await, "contract_hidden");
    }
    let id = mara.booking("Strom").await["id"].clone();
    mara.act(json!({ "do": "sort", "id": id, "place": { "category": "Freizeit" }, "always": true })).await;
    assert_eq!((&mara.booking("Strom").await["category"], &list(&owner, "contracts").await[0]["category"]), (&json!("Freizeit"), &Value::Null));

    owner.share("Geheim", &[&mara, &kim]).await;
    assert_eq!(mara.refused(rename.clone()).await, "contract_hidden", "Kim sees only a part of it");
    owner.share("Giro", &[&mara, &kim]).await;
    assert_eq!((&list(&mara, "contracts").await[0]["theirs"], &list(&owner, "contracts").await[0]["theirs"]), (&Value::Null, &Value::Null));
    mara.act(rename).await;
    owner.share("Geheim", &[]).await;
    owner.act(json!({ "do": "deleteContract", "name": "Licht" })).await;
}

#[tokio::test]
async fn a_loan_goes_with_the_contract_that_only_its_maker_changes() {
    let [owner, mara, _] = flat().await;
    let loan = json!({ "name": "Nordkredit", "art": "kredit", "sum": 900_000, "rate": 4.9, "pay": 17_210, "from": "2026-10", "extras": [] });
    let put = |loan: &Value| json!({ "do": "putLoan", "loan": loan, "now": { "pay": 17_210, "end": "2031-02" } });
    owner.act(put(&loan)).await;
    owner.import("Giro", &["15.11.2026;Nordkredit;-172,10"]).await;
    assert_eq!(list(&mara, "loans").await[0]["theirs"], Value::Null);
    owner.import("Geheim", &["15.12.2026;Nordkredit;-172,10"]).await;
    let theirs = list(&mara, "loans").await[0].clone();
    assert_eq!(theirs["theirs"], true);
    assert_eq!(mara.refused(put(&theirs)).await, "contract_hidden");
    assert_eq!(mara.refused(json!({ "do": "deleteLoan", "id": theirs["id"] })).await, "contract_hidden");
    owner.act(put(&list(&owner, "loans").await[0])).await;
}

#[tokio::test]
async fn a_loan_of_somebody_else_neither_takes_nor_shows_a_hidden_contract() {
    let [owner, mara, _] = flat().await;
    owner.import("Geheim", &["15.10.2026;Nordkredit;-172,10", "16.11.2026;Nordkredit;-172,10", "15.12.2026;Nordkredit;-172,10"]).await;
    let loan = json!({ "name": "Nordkredit", "art": "kredit", "sum": 900_000, "rate": 4.9, "pay": 17_210, "from": "2026-10", "extras": [] });
    owner.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 17_210, "end": "2031-02" } })).await;
    book(&mara, "Giro", "Nordkredit", -17_210).await;
    assert_eq!((list(&mara, "loans").await, list(&mara, "contracts").await), (vec![], vec![]));
    assert_eq!(names(&owner, "loans").await, ["Nordkredit"]);
}

#[tokio::test]
async fn whatever_shows_something_to_somebody_else_asks_for_a_fresh_sign_in() {
    let [owner, _, kim] = flat().await;
    let id = book(&owner, "Geheim", "Klinik", -90_000).await;
    owner.act(contract("Kurs", 100)).await;
    owner.app.db().execute("UPDATE session SET signed_at = '2020-01-01T00:00:00Z'", []).unwrap();
    let with = json!([{ "person": "1" }, { "person": "3" }]);
    for command in [
        json!({ "do": "putCommon", "id": id, "with": with }),
        json!({ "do": "putCommonContract", "name": "Kurs", "with": with }),
        json!({ "do": "ki", "patch": { "address": "http://192.168.1.9:11434" } }),
        json!({ "do": "ki", "patch": { "service": "own" } }),
        json!({ "do": "ki", "patch": { "key": "sk-1" } }),
    ] {
        assert_eq!(owner.refused(command.clone()).await, "signInAgain", "{command}");
    }
    let [giro, own] = [owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone()];
    let join = |id: &Value, with: &Value| json!({ "do": "all", "commands": [{ "do": "joinAccount", "id": id, "with": with }] });
    assert_eq!(owner.refused(join(&own, &giro)).await, "signInAgain");
    assert_eq!(owner.refused(join(&giro, &own)).await, "not_found");
    owner.app.db().execute("INSERT INTO offer (person_id, account_id) VALUES (3, ?)", [own.as_str()]).unwrap();
    assert_eq!(owner.refused(join(&giro, &own)).await, "signInAgain");
    owner.act(json!({ "do": "ki", "patch": { "on": false, "service": null, "key": "" } })).await;
    assert_eq!(list(&kim, "bookings").await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_request_that_arrives_after_the_sign_out_changes_nothing() {
    let owner = Client::on_disk().begun().await.locked("correct horse").await;
    let id = book(&owner, "Giro", "Kiosk", -500).await;
    let thief = owner.copy();
    let command = json!({ "since": 0, "command": { "do": "deleteBooking", "id": id } }).to_string().into_bytes();
    assert_eq!(thief.ending("POST", "/do", "application/json", command).await, StatusCode::UNAUTHORIZED);
    let again = owner.sign_in("correct horse").await;
    let photo = b"\xff\xd8\xff\xe0 a photo".to_vec();
    assert_eq!(again.copy().ending("PUT", &format!("/bookings/{}/receipt", id.as_str().unwrap()), "image/jpeg", photo).await, StatusCode::UNAUTHORIZED);
    let back = owner.sign_in("correct horse").await;
    assert_eq!(back.booking("Kiosk").await.get("receipt"), None);
}
