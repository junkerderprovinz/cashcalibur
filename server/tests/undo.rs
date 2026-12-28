//! Whoever tapped the wrong thing takes it back, and everything is as it was.

mod common;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use common::Client;
use rusqlite::types::Value as Cell;
use serde_json::{Value, json};

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";

/// Every row of every table, without what only says how new a row is.
fn all(client: &Client) -> BTreeMap<String, Vec<Vec<Cell>>> {
    let db = client.app.db();
    let names = |sql: &str| db.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect::<Vec<String>>();
    let mut tables = BTreeMap::new();
    for table in names("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT IN ('clock', 'gone', 'press', 'session', 'sqlite_sequence')") {
        let columns = names(&format!("SELECT '\"' || name || '\"' FROM pragma_table_info('{table}') WHERE name NOT IN ('rev', 'named_at')")).join(", ");
        let mut read = db.prepare(&format!("SELECT {columns} FROM {table} ORDER BY {columns}")).unwrap();
        let count = read.column_count();
        let rows = read.query_map([], |r| (0..count).map(|i| r.get(i)).collect()).unwrap().map(Result::unwrap).collect();
        tables.insert(table, rows);
    }
    tables
}

/// Runs a command and returns what takes it back.
async fn did(client: &Client, command: Value) -> Value {
    let undo = client.ok("POST", "/do", json!({ "since": 0, "command": command })).await["undo"].clone();
    assert!(undo.is_string(), "{command}");
    undo
}

fn undo(id: &Value) -> Value {
    json!({ "do": "undo", "id": id })
}

/// Checks that a command changes something and that taking it back leaves
/// nothing of it.
async fn there_and_back(client: &Client, command: Value) {
    let (before, page) = (all(client), client.state().await);
    let id = did(client, command.clone()).await;
    assert_ne!(all(client), before, "{command}");
    let rev = client.state().await["rev"].clone();
    client.act(undo(&id)).await;
    for (table, rows) in all(client) {
        assert_eq!(rows, before[&table], "{table} after {command}");
    }
    let mut now = client.state().await;
    now["rev"] = page["rev"].clone();
    assert_eq!(now, page, "{command}");
    // A page that saw the change hears that it is gone.
    let news = client.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!(news["gone"].as_array().unwrap().iter().filter(|id| page["bookings"].as_array().unwrap().iter().any(|b| b["id"] == **id)).count(), 0);
}

async fn put_receipt(client: &Client, id: &Value) {
    let (status, _) = client.raw("PUT", &format!("/bookings/{}/receipt", id.as_str().unwrap()), PHOTO.to_vec()).await;
    assert_eq!(status, StatusCode::OK);
}

async fn receipt(client: &Client, id: &Value) -> (StatusCode, Vec<u8>) {
    client.raw("GET", &format!("/bookings/{}/receipt", id.as_str().unwrap()), vec![]).await
}

/// A purchase entered by hand to which everything is tied that can be: a
/// receipt, a note, money that came back, a goal it feeds, a collection, a
/// contract and the people it was for.
async fn tied() -> (Client, Client, Value) {
    let owner = Client::on_disk().begun().await.locked("correct horse").await;
    let giro = owner.account("Giro").await["id"].clone();
    let mara = owner.invites("Mara", &["Giro"]).await;
    let feed = json!({ "key": format!("Fahrradladen|{}", giro.as_str().unwrap()), "amount": 700 });
    owner.act(json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "rad", "target": 90000, "monthly": 700, "account": giro, "feeds": [feed] } })).await;
    let contract = json!({ "name": "Ratenkauf", "amount": 45000, "day": 5, "category": "Freizeit", "from": "2026-12" });
    owner.act(json!({ "do": "putContract", "contract": contract })).await;
    let shop = json!({ "do": "addBooking", "account": giro, "name": "Fahrradladen", "amount": -45000, "category": "Freizeit", "contract": "Ratenkauf", "day": "2026-12-05" });
    let id = owner.act(shop).await;
    let back = json!({ "do": "addBooking", "account": giro, "name": "Fahrradladen", "amount": 5000, "category": "Einkommen" });
    let back = owner.act(back).await;
    let project = json!({ "name": "Radtour", "art": "reisen", "from": "2026-12-01", "to": "2026-12-31", "budget": null });
    let project = owner.act(json!({ "do": "putProject", "project": project })).await["id"].clone();
    let with = json!([{ "person": "1" }, { "person": mara.id().await }]);
    for command in [
        json!({ "do": "patchBooking", "id": id, "note": "Mit Schloss", "project": project }),
        json!({ "do": "linkRefund", "id": back, "to": id }),
        json!({ "do": "putCommon", "id": id, "with": with }),
    ] {
        owner.act(command).await;
    }
    put_receipt(&owner, &id).await;
    assert_eq!(owner.state().await["goals"][0]["saved"], 700);
    (owner, mara, id)
}

#[tokio::test]
async fn a_deleted_booking_comes_back_with_everything_tied_to_it() {
    let (owner, _, id) = tied().await;
    there_and_back(&owner, json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!(receipt(&owner, &id).await, (StatusCode::OK, PHOTO.to_vec()));
}

#[tokio::test]
async fn an_edited_divided_or_unlinked_booking_is_as_before() {
    let (owner, _, id) = tied().await;
    let account = owner.account("Giro").await["id"].clone();
    let back = owner.bookings().await.iter().find(|b| b["amount"] == 5000).unwrap()["id"].clone();
    let part = json!([{ "category": "Lebensmittel", "sub": "Bäcker", "amount": 1000 }]);
    for command in [
        json!({ "do": "editBooking", "id": id, "account": account, "name": "Radhaus", "amount": 50000, "day": "2026-12-06" }),
        json!({ "do": "patchBooking", "id": id, "note": "Ohne Schloss", "aside": true, "project": "" }),
        json!({ "do": "unlinkRefund", "id": back }),
        json!({ "do": "split", "id": id, "parts": part }),
    ] {
        there_and_back(&owner, command).await;
    }
    owner.act(json!({ "do": "split", "id": id, "parts": part })).await;
    there_and_back(&owner, json!({ "do": "join", "id": id })).await;
    there_and_back(&owner, json!({ "do": "deleteBooking", "id": id })).await;
}

#[tokio::test]
async fn bookings_go_back_to_the_category_each_of_them_had() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Buchladen;-10,00", "02.12.2026;Buchladen;-20,00", "03.12.2026;Kiosk;-3,00", "04.12.2026;Filmpalast;-9,00"]).await;
    c.act(json!({ "do": "sort", "id": c.booking("Filmpalast").await["id"], "place": { "category": "Freizeit" }, "always": false })).await;
    let ids: Vec<Value> = c.bookings().await.iter().map(|b| b["id"].clone()).collect();
    let place = json!({ "category": "Lebensmittel", "sub": "Bäcker" });
    for command in [
        json!({ "do": "sort", "id": c.booking("Buchladen").await["id"], "place": place, "always": true }),
        json!({ "do": "sort", "id": c.booking("Kiosk").await["id"], "place": place, "always": false }),
        json!({ "do": "sortMany", "ids": ids, "place": place }),
        json!({ "do": "all", "commands": [{ "do": "sortMany", "ids": ids, "place": place }, { "do": "patchBooking", "id": ids[0], "note": "oh" }] }),
    ] {
        there_and_back(&c, command).await;
    }
}

#[tokio::test]
async fn what_else_was_deleted_by_a_slip_comes_back_too() {
    let (owner, _, id) = tied().await;
    let state = owner.state().await;
    owner.act(json!({ "do": "putRule", "words": ["Kiosk", "Büdchen"], "place": { "category": "Freizeit" }, "old": false, "was": null })).await;
    let loan = json!({ "name": "Kredit", "art": "kredit", "sum": 500_000, "rate": 3.1, "pay": 20_000, "from": "2026-01", "extras": [] });
    let loan = owner.act(json!({ "do": "putLoan", "loan": loan, "now": null, "debit": null })).await;
    let given = json!({ "do": "settle", "from": "2", "to": "1", "amount": 100, "booking": null });
    owner.act(given).await;
    let settled = owner.state().await["pot"]["settlements"][0]["id"].clone();
    let expense = state["pot"]["expenses"][0]["id"].clone();
    for command in [
        json!({ "do": "deleteContract", "name": "Ratenkauf" }),
        json!({ "do": "deleteGoal", "id": state["goals"][0]["id"] }),
        json!({ "do": "payIn", "id": state["goals"][0]["id"], "amount": 5000 }),
        json!({ "do": "deleteProject", "id": state["projects"][0]["id"] }),
        json!({ "do": "deleteLoan", "id": loan["id"].as_str().map_or(loan.clone(), |id| json!(id)) }),
        json!({ "do": "deleteRule", "name": "Kiosk" }),
        json!({ "do": "deleteCategory", "name": "Freizeit", "to": { "category": "Lebensmittel" } }),
        json!({ "do": "deleteCommon", "id": expense }),
        json!({ "do": "unsettle", "id": settled }),
    ] {
        there_and_back(&owner, command).await;
    }
    assert_eq!(receipt(&owner, &id).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_removed_receipt_comes_back() {
    let (owner, _, id) = tied().await;
    let gone = owner.ok("DELETE", &format!("/bookings/{}/receipt", id.as_str().unwrap()), Value::Null).await;
    assert_eq!(receipt(&owner, &id).await.0, StatusCode::NOT_FOUND);
    owner.act(undo(&gone["undo"])).await;
    assert_eq!(receipt(&owner, &id).await, (StatusCode::OK, PHOTO.to_vec()));
}

#[tokio::test]
async fn nothing_is_taken_back_over_a_later_change() {
    let (owner, mara, id) = tied().await;
    let giro = owner.account("Giro").await["id"].clone();
    let edit = |name: &str, amount: i64| json!({ "do": "editBooking", "id": id, "account": giro, "name": name, "amount": amount, "day": "2026-12-05" });
    let first = did(&owner, edit("Radhaus", 45000)).await;
    mara.act(edit("Radladen Nord", 45000)).await;
    let now = all(&owner);
    assert_eq!(owner.refused(undo(&first)).await, "undo_changed");
    assert_eq!(all(&owner), now);

    // What the change left alone may have gone on since.
    let second = did(&owner, edit("Radhaus", 45000)).await;
    mara.act(json!({ "do": "patchBooking", "id": id, "note": "Mit Helm" })).await;
    owner.act(undo(&second)).await;
    let b = owner.booking("Radladen Nord").await;
    assert_eq!(b["note"], "Mit Helm");
}

#[tokio::test]
async fn nothing_that_was_tied_to_a_part_since_is_lost() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Markt;-50,00", "02.12.2026;Markt;5,00"]).await;
    let list = c.bookings().await;
    let (back, whole) = (&list[0]["id"], &list[1]["id"]);
    let split = did(&c, json!({ "do": "split", "id": whole, "parts": [{ "category": "Freizeit", "amount": 1000 }] })).await;
    let part = c.bookings().await.iter().find(|b| b["amount"] == -1000).unwrap()["id"].clone();
    c.act(json!({ "do": "linkRefund", "id": back, "to": part })).await;
    assert_eq!(c.refused(undo(&split)).await, "undo_changed");
    assert_eq!(c.bookings().await.len(), 3);
}

#[tokio::test]
async fn a_booking_does_not_come_back_onto_an_account_that_is_gone() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Eis", "amount": -300 })).await;
    let gone = did(&c, json!({ "do": "deleteBooking", "id": id })).await;
    c.act(json!({ "do": "deleteAccount", "id": giro })).await;
    assert_eq!(c.refused(undo(&gone)).await, "undo_changed");
}

#[tokio::test]
async fn a_change_is_taken_back_once_and_only_for_a_while() {
    let (owner, _, id) = tied().await;
    let note = |text: &str| json!({ "do": "patchBooking", "id": id, "note": text });
    let first = did(&owner, note("eins")).await;
    owner.act(undo(&first)).await;
    assert_eq!(owner.refused(undo(&first)).await, "undo_over");
    let second = did(&owner, note("zwei")).await;
    owner.later();
    assert_eq!(owner.refused(undo(&second)).await, "undo_over");
    assert_eq!(owner.refused(undo(&json!("irgendwas"))).await, "undo_over");
}

#[tokio::test]
async fn nobody_takes_back_what_somebody_else_did() {
    let (owner, mara, id) = tied().await;
    let note = did(&owner, json!({ "do": "patchBooking", "id": id, "note": "geheim" })).await;
    assert_eq!(mara.refused(undo(&note)).await, "undo_over");
    assert!(owner.bookings().await.iter().any(|b| b["note"] == "geheim"));
}

#[tokio::test]
async fn whoever_lost_sight_of_an_account_brings_nothing_back_on_it() {
    let (owner, mara, id) = tied().await;
    owner.act(json!({ "do": "deleteCommon", "id": id })).await;
    let gone = did(&mara, json!({ "do": "deleteBooking", "id": id })).await;
    owner.share("Giro", &[]).await;
    assert_eq!(mara.refused(undo(&gone)).await, "undo_changed");
    assert_eq!(owner.bookings().await.len(), 1);
}

#[tokio::test]
async fn a_change_is_not_taken_back_on_what_has_gone_out_of_sight_since() {
    let owner = Client::new().await.locked("correct horse").await;
    let hidden = owner.act(json!({ "do": "addAccount", "name": "Geheim" })).await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    let giro = owner.account("Giro").await["id"].clone();
    let id = owner.act(json!({ "do": "addBooking", "account": giro, "name": "Eis", "amount": -300 })).await;
    let goal = json!({ "name": "Rad", "art": "rad", "target": 9000, "monthly": 0, "account": giro });
    let saving = owner.act(json!({ "do": "putGoal", "goal": goal })).await;
    let note = did(&mara, json!({ "do": "patchBooking", "id": id, "note": "Vanille" })).await;
    let paid = did(&mara, json!({ "do": "payIn", "id": saving, "amount": 100 })).await;

    owner.act(json!({ "do": "editBooking", "id": id, "account": hidden, "name": "Eis", "amount": 300, "day": "2026-12-22" })).await;
    let mut goal = owner.state().await["goals"][0].clone();
    goal["account"] = hidden;
    owner.act(json!({ "do": "putGoal", "goal": goal })).await;
    let now = all(&owner);
    for change in [note, paid] {
        assert_eq!(mara.refused(undo(&change)).await, "undo_changed");
    }
    assert_eq!(all(&owner), now);
}

#[tokio::test]
async fn a_collection_that_was_deleted_never_comes_back_as_one_of_somebody_else() {
    let (owner, mara, id) = tied().await;
    let trip = |words: Value| json!({ "do": "putProject", "project": { "name": "Tour", "art": "reisen", "from": "2026-12-01", "to": "2026-12-31", "budget": null, "words": words } });
    let own = mara.act(trip(json!([]))).await["id"].clone();
    let club = json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 500, "day": 5, "from": "2026-12" } });
    mara.act(club.clone()).await;
    mara.act(json!({ "do": "patchBooking", "id": id, "project": own })).await;
    let moved = did(&mara, json!({ "do": "patchBooking", "id": id, "project": null })).await;
    mara.act(json!({ "do": "deleteProject", "id": own })).await;
    let secret = owner.act(trip(json!(["Kurhaus"]))).await["id"].clone();
    assert_ne!(secret, own);
    mara.act(undo(&moved)).await;
    let seen = mara.state().await["projects"].clone();
    assert!(seen.as_array().unwrap().iter().all(|p| p["id"] != secret), "{seen}");
}

#[tokio::test]
async fn only_the_last_changes_of_a_person_are_kept() {
    let (owner, mara, id) = tied().await;
    let other = did(&mara, json!({ "do": "patchBooking", "id": id, "note": "Mara" })).await;
    let mut kept = vec![];
    for i in 0..21 {
        kept.push(did(&owner, json!({ "do": "patchBooking", "id": id, "note": i.to_string() })).await);
    }
    assert_eq!(owner.refused(undo(&kept[0])).await, "undo_over");
    owner.act(undo(&kept[20])).await;
    owner.act(undo(&kept[19])).await;
    assert_eq!(mara.refused(undo(&other)).await, "undo_changed");
}

#[tokio::test]
async fn a_change_that_is_too_large_to_be_kept_offers_no_way_back() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Kiosk;-5,00"]).await;
    let id = c.booking("Kiosk").await["id"].clone();
    let note = |text: &str| json!({ "since": 0, "command": { "do": "patchBooking", "id": id, "note": text } });
    c.app.db().execute("UPDATE booking SET purpose = replace(hex(zeroblob(17000000)), '0', 'a')", []).unwrap();
    assert_eq!(c.ok("POST", "/do", note("lang")).await.get("undo"), None);
    c.app.db().execute("UPDATE booking SET purpose = ''", []).unwrap();
    assert!(c.ok("POST", "/do", note("kurz")).await["undo"].is_string());
}

#[tokio::test]
async fn a_receipt_is_cleared_away_once_its_booking_cannot_come_back() {
    let (owner, _, id) = tied().await;
    let files = || std::fs::read_dir(owner.folder.as_ref().unwrap().path().join("receipts")).unwrap().count();
    let gone = did(&owner, json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!(files(), 1);
    owner.later();
    owner.act(json!({ "do": "deleteBooking", "id": owner.booking("Fahrradladen").await["id"] })).await;
    assert_eq!(files(), 0);
    assert_eq!(owner.refused(undo(&gone)).await, "undo_over");
}

#[tokio::test]
async fn the_answer_of_a_second_try_still_says_how_to_take_it_back() {
    let (owner, _, id) = tied().await;
    let body = json!({ "since": 0, "command": { "do": "deleteBooking", "id": id } }).to_string();
    let mut answers = vec![];
    for _ in 0..2 {
        let (status, _, bytes) =
            owner.asking("POST", "/do", &[("content-type", "application/json"), ("idempotency-key", "one-press")], body.clone().into()).await;
        assert_eq!(status, StatusCode::OK);
        answers.push(serde_json::from_slice::<Value>(&bytes).unwrap()["undo"].clone());
    }
    assert!(answers[0].is_string());
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn a_restored_backup_leaves_nothing_to_take_back() {
    let c = Client::on_disk().begun().await;
    let giro = c.account("Giro").await["id"].clone();
    let id = c.act(json!({ "do": "addBooking", "account": giro, "name": "Eis", "amount": -300 })).await;
    let note = |text: &str| json!({ "do": "patchBooking", "id": id, "note": text });
    let first = did(&c, note("eins")).await;
    let (_, file) = c.raw("POST", "/backup", vec![]).await;
    assert_eq!(c.upload("/backups/restore", &[], &file).await.0, StatusCode::OK);
    assert_eq!(c.refused(undo(&first)).await, "undo_over");
    there_and_back(&c, note("zwei")).await;
}

/// Whether the answer to a command offers to take it back.
async fn offers(client: &Client, command: Value) -> bool {
    client.ok("POST", "/do", json!({ "since": 0, "command": command })).await["undo"].is_string()
}

async fn goal(client: &Client) -> Value {
    client.state().await["goals"][0].clone()
}

/// A goal on an account of the owner that Mara sees too, fed by a monthly
/// booking there.
async fn fed() -> (Client, Client, Value) {
    let owner = Client::new().await.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    mara.act(json!({ "do": "addAccount", "name": "Sparbuch", "balance": 100_000 })).await;
    let giro = owner.account("Giro").await["id"].clone();
    let feed = json!({ "key": format!("Rate|{}", giro.as_str().unwrap()), "amount": 700 });
    owner.act(json!({ "do": "putGoal", "goal": { "name": "Sofa", "art": "sofa", "target": 90000, "monthly": 700, "account": giro, "feeds": [feed] } })).await;
    let id = owner.act(json!({ "do": "addBooking", "account": giro, "name": "Rate", "amount": -700 })).await;
    assert_eq!(goal(&owner).await["saved"], 700);
    (owner, mara, id)
}

async fn share_goal(owner: &Client, with: &Client) {
    owner.act(json!({ "do": "shareGoal", "id": goal(owner).await["id"], "with": [with.id().await] })).await;
}

/// Puts something into the goal from an account of one's own and returns what
/// takes just that back.
async fn pay(client: &Client, account: &str, amount: i64) -> Value {
    let mut part = goal(client).await;
    part["account"] = client.account(account).await["id"].clone();
    client.act(json!({ "do": "putGoal", "goal": part })).await;
    did(client, json!({ "do": "payIn", "id": part["id"], "amount": amount })).await
}

#[tokio::test]
async fn what_others_have_saved_since_for_a_common_goal_stays() {
    let (owner, mara, id) = fed().await;
    share_goal(&owner, &mara).await;
    let gone = did(&owner, json!({ "do": "deleteBooking", "id": id })).await;
    pay(&mara, "Sparbuch", 5000).await;
    owner.act(undo(&gone)).await;
    assert_eq!((goal(&owner).await["saved"].clone(), goal(&mara).await["saved"].clone()), (json!(700), json!(5000)));

    // Writing down one's own month puts nothing new into the other part.
    let mut own = goal(&owner).await;
    own["monthly"] = json!(900);
    there_and_back(&owner, json!({ "do": "putGoal", "goal": own })).await;
}

#[tokio::test]
async fn nothing_is_offered_that_would_reach_into_the_part_of_somebody_else() {
    let (owner, mara, id) = fed().await;
    share_goal(&owner, &mara).await;
    let mut other = goal(&owner).await;
    other["name"] = json!("Sessel");
    assert!(!offers(&owner, json!({ "do": "putGoal", "goal": other })).await);
    assert!(!offers(&mara, json!({ "do": "deleteBooking", "id": id })).await);
    assert_eq!(goal(&owner).await["saved"], 0);
    assert!(!offers(&owner, json!({ "do": "deleteGoal", "id": goal(&owner).await["id"] })).await);
}

#[tokio::test]
async fn a_goal_shared_since_is_not_changed_for_the_others() {
    let (owner, mara, id) = fed().await;
    let mut other = goal(&owner).await;
    other["name"] = json!("Sessel");
    let renamed = did(&owner, json!({ "do": "putGoal", "goal": other })).await;
    let gone = did(&mara, json!({ "do": "deleteBooking", "id": id })).await;
    share_goal(&owner, &mara).await;
    let now = all(&owner);
    assert_eq!(owner.refused(undo(&renamed)).await, "undo_changed");
    assert_eq!(mara.refused(undo(&gone)).await, "undo_changed");
    assert_eq!(all(&owner), now);
}

#[tokio::test]
async fn a_part_that_has_become_a_goal_of_its_own_stays_one() {
    let (owner, mara, _) = fed().await;
    share_goal(&owner, &mara).await;
    pay(&mara, "Sparbuch", 5000).await;
    let more = pay(&mara, "Sparbuch", 100).await;
    owner.act(json!({ "do": "deleteGoal", "id": goal(&owner).await["id"] })).await;
    mara.act(undo(&more)).await;
    let kept = goal(&mara).await;
    assert_eq!((&kept["saved"], &kept["joint"]), (&json!(5000), &Value::Null));
    assert_eq!(owner.state().await["goals"], json!([]));

    // An empty part goes with the goal it was a part of.
    let (owner, mara, _) = fed().await;
    share_goal(&owner, &mara).await;
    let part = goal(&mara).await["id"].clone();
    mara.act(json!({ "do": "payIn", "id": part, "amount": 100 })).await;
    let less = did(&mara, json!({ "do": "payIn", "id": part, "amount": -100 })).await;
    owner.act(json!({ "do": "deleteGoal", "id": goal(&owner).await["id"] })).await;
    assert_eq!(mara.refused(undo(&less)).await, "undo_changed");
}

#[tokio::test]
async fn a_word_never_comes_back_to_the_rule_of_somebody_else() {
    let owner = Client::new().await.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    let rule = |words: &[&str], was: Option<&str>| json!({ "do": "putRule", "words": words, "place": { "category": "Freizeit" }, "old": false, "was": was });
    mara.act(rule(&["Kegelbahn"], None)).await;
    mara.act(rule(&["Kletterhalle", "Boulderhalle"], None)).await;
    let id = did(&mara, rule(&["Kletterhalle"], Some("Kegelbahn"))).await;
    mara.act(json!({ "do": "deleteRule", "name": "Boulderhalle" })).await;
    owner.act(rule(&["Geheimversteck"], None)).await;
    assert_eq!(mara.refused(undo(&id)).await, "undo_changed");
    assert!(!mara.state().await["rules"].to_string().contains("Geheimversteck"));
}

#[tokio::test]
async fn what_was_said_about_payments_onto_a_shared_account_is_taken_back() {
    let owner = Client::new().await.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    let line = |name: &str, other: &str, own: &str| format!("Buchungstag;Name;Betrag;IBAN;Auftragskonto\n20.12.2026;{name};-5,00;{other};{own}\n").into_bytes();
    mara.file("name=Haushalt", &line("Kiosk", "", "DE89370400440532013000")).await;
    mara.share("Haushalt", &[&owner]).await;
    let (giro, joint) = (owner.account("Giro").await["id"].clone(), owner.account("Haushalt").await["id"].clone());
    owner.file(&format!("account={}", giro.as_str().unwrap()), &line("Haushaltsgeld", "DE89370400440532013000", "DE02120300000000202051")).await;
    let says = |moves: bool| json!({ "do": "crossing", "account": giro, "other": joint, "moves": moves });
    there_and_back(&owner, says(false)).await;
    there_and_back(&owner, says(true)).await;
    owner.act(says(true)).await;
    there_and_back(&owner, says(false)).await;
}
