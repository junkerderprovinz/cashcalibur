mod common;

use axum::http::StatusCode;
use common::{Client, named};
use serde_json::{Value, json};

/// The owner lives with Mara and Kim. Everybody has an account that only they
/// see, and the owner has paid for two things.
async fn flat() -> [Client; 3] {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-100,00", "03.12.2026;Juwelier Gold;-300,00"]).await;
    let owner = c.locked("correct horse").await;
    owner.act(json!({ "do": "putPerson", "id": "1", "name": "Alex" })).await;
    let (mara, kim) = (owner.invites("Mara", &[]).await, owner.invites("Kim", &[]).await);
    mara.act(json!({ "do": "addAccount", "name": "Maras Konto", "balance": 50000 })).await;
    kim.act(json!({ "do": "addAccount", "name": "Kims Konto", "balance": 50000 })).await;
    [owner, mara, kim]
}

async fn with(people: &[&Client]) -> Value {
    let mut with = vec![];
    for person in people {
        with.push(json!({ "person": person.id().await }));
    }
    json!(with)
}

async fn common(payer: &Client, name: &str, people: &[&Client]) {
    payer.act(json!({ "do": "putCommon", "id": payer.booking(name).await["id"], "with": with(people).await })).await;
}

async fn pot(who: &Client) -> Value {
    who.state().await["pot"].clone()
}

/// Who gives whom how much, as `2>1 3333`.
async fn debts(who: &Client) -> Vec<String> {
    let line = |t: &Value| format!("{}>{} {}", t["from"].as_str().unwrap(), t["to"].as_str().unwrap(), t["amount"]);
    pot(who).await["transfers"].as_array().unwrap().iter().map(line).collect()
}

async fn mine(who: &Client, name: &str) -> Value {
    named(&pot(who).await["expenses"], name)["mine"].clone()
}

async fn settle(who: &Client, from: &str, to: &str, amount: i64, booking: Value) -> Value {
    who.act(json!({ "do": "settle", "from": from, "to": to, "amount": amount, "booking": booking })).await
}

/// What the assistant would hear was spent in this category this month.
async fn limit_spent(who: &Client, category: &str) -> i64 {
    let db = who.app.db();
    let sql = "SELECT -sum(s.counts) FROM spending s JOIN category c ON c.id = s.top_id WHERE c.name = ? AND s.day LIKE '2026-12-%'";
    db.query_row(sql, [category], |r| r.get(0)).unwrap()
}

#[tokio::test]
async fn nothing_speaks_of_a_common_pot_before_somebody_has_joined() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-100,00"]).await;
    assert_eq!(pot(&c).await, Value::Null);
    let owner = c.locked("correct horse").await;
    let link = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await;
    assert!(!owner.state().await.as_object().unwrap().contains_key("pot"));
    let both = json!([{ "person": "1" }, { "person": link["id"] }]);
    let id = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    assert_eq!(owner.refused(json!({ "do": "putCommon", "id": id, "with": both })).await, "not_found");

    let mara = owner.accept(&link["code"], "mara mag meer").await;
    let empty = json!({ "expenses": [], "transfers": [], "settlements": [] });
    assert_eq!([pot(&owner).await, pot(&mara).await], [empty.clone(), empty]);
}

#[tokio::test]
async fn an_expense_for_all_is_split_to_the_cent() {
    let [owner, mara, kim] = flat().await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara, &kim]).await;
    let mut shares = vec![];
    for who in [&owner, &mara, &kim] {
        shares.push(mine(who, "Bio-Eck Supermarkt").await.as_i64().unwrap());
    }
    assert_eq!(shares.iter().sum::<i64>(), 10000);
    assert!(shares.iter().all(|s| [3333, 3334].contains(s)), "{shares:?}");
    let list = debts(&kim).await;
    assert_eq!(list, [format!("2>1 {}", shares[1]), format!("3>1 {}", shares[2])]);
    assert_eq!(debts(&owner).await, list);

    let booking = owner.booking("Bio-Eck Supermarkt").await;
    assert_eq!((&booking["amount"], &booking["others"]), (&json!(-10000), &json!(10000 - shares[0])));
    assert_eq!(limit_spent(&owner, "Lebensmittel").await, shares[0]);
}

#[tokio::test]
async fn shares_can_differ_and_somebody_can_be_left_out() {
    let [owner, mara, kim] = flat().await;
    let id = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    let own = |list: &[(&str, i64)]| json!(list.iter().map(|(person, amount)| json!({ "person": person, "amount": amount })).collect::<Vec<_>>());
    let put = |with: Value| json!({ "do": "putCommon", "id": id, "with": with });
    assert_eq!(owner.refused(put(own(&[("1", 5000), ("2", 4000)]))).await, "portions_off");
    assert_eq!(owner.refused(put(own(&[("1", 12000), ("2", -2000)]))).await, "portions_off");
    assert_eq!(owner.refused(put(json!([{ "person": "1", "amount": 10000 }, { "person": "2" }]))).await, "portions_off");
    assert_eq!(owner.refused(put(own(&[("1", 10000)]))).await, "nobody_else");
    assert_eq!(owner.refused(put(own(&[("1", 5000), ("2", 2500), ("2", 2500)]))).await, "not_found");
    assert_eq!(owner.refused(put(own(&[("1", 5000), ("9", 5000)]))).await, "not_found");

    owner.act(put(own(&[("1", 2500), ("2", 7500), ("3", 0)]))).await;
    assert_eq!((mine(&owner, "Bio-Eck Supermarkt").await, mine(&mara, "Bio-Eck Supermarkt").await), (json!(2500), json!(7500)));
    assert_eq!(pot(&kim).await["expenses"], json!([]));
    assert_eq!(pot(&owner).await["expenses"][0]["with"], own(&[("1", 2500), ("2", 7500)]));

    common(&owner, "Juwelier Gold", &[&mara]).await;
    assert_eq!((mine(&owner, "Juwelier Gold").await, mine(&mara, "Juwelier Gold").await), (json!(0), json!(30000)));
    assert_eq!(debts(&mara).await, ["2>1 37500"]);

    owner.act(json!({ "do": "deleteCommon", "id": id })).await;
    assert_eq!(debts(&mara).await, ["2>1 30000"]);
    assert_eq!(owner.booking("Bio-Eck Supermarkt").await["others"], Value::Null);
}

#[tokio::test]
async fn only_money_spent_from_an_account_of_ones_own_can_be_common() {
    let [owner, mara, _] = flat().await;
    owner.import("Giro", &["04.12.2026;Lohnbüro;2000,00"]).await;
    let all = with(&[&owner, &mara]).await;
    let put = |id: Value| json!({ "do": "putCommon", "id": id, "with": all });
    let id = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    assert_eq!(owner.refused(put(owner.booking("Lohnbüro").await["id"].clone())).await, "no_spending");
    assert_eq!(mara.refused(put(id.clone())).await, "not_found");
    owner.share("Giro", &[&mara]).await;
    assert_eq!(mara.refused(put(id.clone())).await, "holder_only");
    assert_eq!(mara.refused(json!({ "do": "deleteCommon", "id": id })).await, "holder_only");
}

#[tokio::test]
async fn a_changed_or_deleted_booking_changes_what_is_owed() {
    let [owner, mara, kim] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    let id = owner.act(json!({ "do": "addBooking", "account": giro, "name": "Pizza", "amount": -3000, "category": "Lebensmittel", "day": "2026-12-20" })).await;
    owner
        .act(json!({ "do": "putCommon", "id": id, "with": [{ "person": "1", "amount": 1000 }, { "person": "2", "amount": 1000 }, { "person": "3", "amount": 1000 }] }))
        .await;
    let edit = |amount: i64| json!({ "do": "editBooking", "id": id, "account": giro, "name": "Pizza", "amount": amount, "day": "2026-12-20" });
    let rev = mara.state().await["rev"].clone();
    owner.act(edit(6000)).await;
    assert_eq!(debts(&kim).await, ["2>1 2000", "3>1 2000"]);
    let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], &news["pot"]["expenses"][0]["amount"], &news["bookings"]), (&json!(false), &json!(6000), &json!([])));
    owner.act(json!({ "do": "deleteBooking", "id": id })).await;
    assert_eq!((debts(&mara).await, &pot(&mara).await["expenses"]), (vec![], &json!([])));
}

#[tokio::test]
async fn a_divided_or_refunded_booking_counts_with_what_is_left_of_it() {
    let [owner, mara, _] = flat().await;
    let id = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    owner.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Freizeit", "amount": 4000 }] })).await;
    assert_eq!(debts(&mara).await, ["2>1 3000"]);

    owner.import("Giro", &["10.12.2026;Bio-Eck Supermarkt;20,00"]).await;
    let back = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    let rev = owner.state().await["rev"].clone();
    owner.act(json!({ "do": "linkRefund", "id": back, "to": id })).await;
    assert_eq!(debts(&mara).await, ["2>1 2000"]);
    let news = owner.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    let changed = news["bookings"].as_array().unwrap().iter().find(|b| b["id"] == id).expect("the purchase counts differently");
    assert_eq!(changed["others"], 2000);
    assert_eq!(limit_spent(&owner, "Lebensmittel").await, 2000);

    owner.act(json!({ "do": "unlinkRefund", "id": back })).await;
    owner.act(json!({ "do": "join", "id": id })).await;
    assert_eq!(debts(&mara).await, ["2>1 5000"]);
}

#[tokio::test]
async fn debts_among_several_need_few_transfers() {
    let [owner, mara, kim] = flat().await;
    common(&owner, "Juwelier Gold", &[&mara]).await;
    mara.import("Maras Konto", &["05.12.2026;Bio-Eck Supermarkt;-300,00"]).await;
    common(&mara, "Bio-Eck Supermarkt", &[&kim]).await;
    assert_eq!(debts(&owner).await, ["3>1 30000"]);
}

#[tokio::test]
async fn whoever_pays_or_gets_the_money_settles_and_takes_it_back() {
    let [owner, mara, kim] = flat().await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    let command = |amount: i64| json!({ "do": "settle", "from": "2", "to": "1", "amount": amount });
    assert_eq!(kim.refused(command(5000)).await, "not_found");
    assert_eq!(mara.refused(command(6000)).await, "settle_too_much");
    assert_eq!(mara.refused(command(0)).await, "amount_missing");

    let id = settle(&mara, "2", "1", 2000, Value::Null).await;
    assert_eq!(debts(&owner).await, ["2>1 3000"]);
    settle(&owner, "2", "1", 3000, Value::Null).await;
    assert_eq!(debts(&owner).await, Vec::<String>::new());
    assert_eq!(owner.refused(command(3000)).await, "settled_already");
    let done = pot(&owner).await["settlements"].clone();
    assert_eq!(done[1], json!({ "id": id, "from": "2", "to": "1", "amount": 2000, "day": "2026-12-22" }));
    assert_eq!(pot(&kim).await["settlements"], json!([]));

    assert_eq!(kim.refused(json!({ "do": "unsettle", "id": id })).await, "not_found");
    owner.act(json!({ "do": "unsettle", "id": id })).await;
    assert_eq!(debts(&mara).await, ["2>1 2000"]);
}

#[tokio::test]
async fn money_a_flatmate_gives_back_is_no_income() {
    let [owner, mara, _] = flat().await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    owner.import("Giro", &["15.12.2026;Mara Muster;50,00", "16.12.2026;Lohnbüro;50,00"]).await;
    mara.import("Maras Konto", &["14.12.2026;Alex;-50,00"]).await;
    let came = owner.booking("Mara Muster").await;
    owner.act(json!({ "do": "sort", "id": came["id"], "place": { "category": "Einkommen" }, "always": false })).await;
    let command = |booking: &Value| json!({ "do": "settle", "from": "2", "to": "1", "amount": 5000, "booking": booking });
    assert_eq!(mara.refused(command(&came["id"])).await, "not_found");
    assert_eq!(mara.refused(command(&mara.booking("Alex").await["id"])).await, "not_found");
    assert_eq!(owner.refused(command(&owner.booking("Juwelier Gold").await["id"])).await, "payment_unfit");

    let id = owner.act(command(&came["id"])).await;
    let aside = owner.booking("Mara Muster").await;
    assert_eq!((&aside["aside"], &aside["category"]), (&json!(true), &json!("Umbuchung")));
    let (theirs, own) = (pot(&mara).await["settlements"][0].clone(), pot(&owner).await["settlements"][0].clone());
    assert_eq!((&own["booking"], &own["day"]), (&came["id"], &json!("2026-12-15")));
    assert_eq!(theirs["booking"], Value::Null);
    assert_eq!(mara.booking("Alex").await["aside"], Value::Null, "what one pays counts as spent");

    mara.act(json!({ "do": "unsettle", "id": id })).await;
    let again = owner.booking("Mara Muster").await;
    assert_eq!((&again["aside"], &again["category"]), (&Value::Null, &json!("Einkommen")));

    let id = settle(&mara, "2", "1", 5000, Value::Null).await;
    assert_eq!(mara.refused(json!({ "do": "settledWith", "id": id, "booking": came["id"] })).await, "not_found");
    owner.act(json!({ "do": "settledWith", "id": id, "booking": came["id"] })).await;
    assert_eq!(owner.refused(json!({ "do": "settledWith", "id": id, "booking": owner.booking("Lohnbüro").await["id"] })).await, "settled_already");
    assert_eq!(owner.booking("Mara Muster").await["aside"], true);
}

#[tokio::test]
async fn the_others_learn_nothing_but_the_expense_itself() {
    let [owner, mara, kim] = flat().await;
    owner.import("Giro", &["04.12.2026;Weinhandlung;-45,00"]).await;
    let id = owner.booking("Weinhandlung").await["id"].clone();
    owner.act(json!({ "do": "patchBooking", "id": id, "note": "Geheimnotiz", "art": "e-wein" })).await;
    owner.act(json!({ "do": "sort", "id": id, "place": { "category": "Freizeit" }, "always": false })).await;
    common(&owner, "Weinhandlung", &[&owner, &mara]).await;
    let secret = kim_pays(&kim).await;

    for (who, name, payer, art) in [(&mara, "Weinhandlung", "1", "freizeit"), (&owner, "Tierarzt Dr. Hase", "3", "wohnen")] {
        let since = who.state().await["rev"].as_i64().unwrap() - 1;
        for path in ["/state".to_owned(), format!("/state?since={since}")] {
            let state = who.ok("GET", &path, Value::Null).await;
            let expense = named(&state["pot"]["expenses"], name);
            let mut fields: Vec<_> = expense.as_object().unwrap().keys().cloned().collect();
            fields.sort();
            assert_eq!(fields, ["amount", "art", "day", "id", "mine", "name", "payer"], "{path}");
            assert_eq!((&expense["payer"], &expense["art"]), (&json!(payer), &json!(art)));
            assert!(state["bookings"].as_array().unwrap().iter().all(|b| b["name"] != name));
            let mut rest = state.clone();
            rest["pot"]["expenses"] = Value::Null;
            assert!(!rest.to_string().contains(name));
        }
    }
    for (who, hidden) in [(&mara, ["Geheimnotiz", "Giro\""]), (&owner, ["Tierheimnotiz", "Kims Konto"]), (&kim, ["Weinhandlung", "Maras Konto"])] {
        let text = who.state().await.to_string();
        assert!(hidden.iter().all(|h| !text.contains(h)), "{hidden:?} {text}");
    }
    for (who, name) in [(&mara, "Weinhandlung"), (&owner, "Tierarzt")] {
        let (_, table) = who.raw("GET", "/export.csv", vec![]).await;
        assert!(!String::from_utf8(table).unwrap().contains(name));
    }
    for (who, booking) in [(&mara, &id), (&owner, &secret)] {
        for command in [json!({ "do": "patchBooking", "note": "?" }), json!({ "do": "deleteBooking" }), json!({ "do": "deleteCommon" })] {
            let mut command = command;
            command["id"] = booking.clone();
            assert_eq!(who.refused(command.clone()).await, "not_found", "{command}");
        }
        let receipt = format!("/bookings/{}/receipt", booking.as_str().unwrap());
        assert_eq!(who.send("GET", &receipt, Value::Null).await.0, StatusCode::NOT_FOUND);
    }
}

/// Kim pays the vet for the owner too and returns the number of the booking.
async fn kim_pays(kim: &Client) -> Value {
    kim.import("Kims Konto", &["06.12.2026;Tierarzt Dr. Hase;-80,00", "07.12.2026;Beichte;-1,00"]).await;
    let id = kim.booking("Tierarzt Dr. Hase").await["id"].clone();
    kim.act(json!({ "do": "patchBooking", "id": id, "note": "Tierheimnotiz" })).await;
    kim.act(json!({ "do": "sort", "id": id, "place": { "category": "Wohnen", "sub": "Miete" }, "always": false })).await;
    kim.act(json!({ "do": "putCommon", "id": id, "with": [{ "person": "1" }, { "person": "3" }] })).await;
    id
}

#[tokio::test]
async fn open_sums_end_with_whoever_is_taken_out_and_the_others_stay_even() {
    let [owner, mara, kim] = flat().await;
    common(&owner, "Juwelier Gold", &[&mara]).await;
    mara.import("Maras Konto", &["05.12.2026;Bio-Eck Supermarkt;-300,00"]).await;
    common(&mara, "Bio-Eck Supermarkt", &[&kim]).await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara, &kim]).await;
    let before = debts(&mara).await;
    assert_eq!(before.len(), 2, "{before:?}");
    let others = owner.booking("Bio-Eck Supermarkt").await["others"].clone();

    owner.act(json!({ "do": "dropPerson", "person": "3" })).await;
    assert_eq!(debts(&mara).await, [before.iter().find(|t| t.starts_with("2>1")).unwrap().clone()]);
    assert_eq!(owner.booking("Bio-Eck Supermarkt").await["others"], others, "the past costs what it did");

    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    let state = owner.state().await;
    assert_eq!((state["pot"].clone(), &named(&state["bookings"], "Juwelier Gold")["others"]), (Value::Null, &json!(30000)));
}

#[tokio::test]
async fn an_account_that_is_deleted_leaves_the_balances_as_they_are() {
    let [owner, mara, _] = flat().await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    settle(&mara, "2", "1", 3000, Value::Null).await;
    owner.act(json!({ "do": "deleteAccount", "id": owner.account("Giro").await["id"] })).await;
    assert_eq!((debts(&mara).await, &pot(&mara).await["expenses"]), (vec!["2>1 2000".to_owned()], &json!([])));
}

#[tokio::test]
async fn a_common_expense_stays_when_the_bank_brings_its_booking() {
    let [owner, mara, _] = flat().await;
    let giro = owner.account("Giro").await["id"].clone();
    let id = owner
        .act(json!({ "do": "addBooking", "account": giro, "name": "Pizzeria Luna", "amount": -3000, "category": "Lebensmittel", "day": "2026-12-20" }))
        .await;
    common(&owner, "Pizzeria Luna", &[&owner, &mara]).await;
    owner.import("Giro", &["21.12.2026;LUNA GASTRO GMBH;-30,00"]).await;
    let taken = owner.booking("Luna Gastro Gmbh").await;
    assert_eq!((&taken["id"], &taken["others"]), (&id, &json!(1500)));
    assert_eq!(mine(&mara, "Luna Gastro Gmbh").await, 1500);
}

/// The owner pays the rent, which is a contract, and has it shared from here on.
async fn shared_rent(owner: &Client, people: &[&Client]) {
    owner.import("Giro", &["01.10.2026;Hausverwaltung;-900,00", "01.11.2026;Hausverwaltung;-900,00", "01.12.2026;Hausverwaltung;-900,00"]).await;
    rent_as_contract(owner).await;
    owner.act(json!({ "do": "putCommonContract", "name": "Miete", "with": with(people).await })).await;
}

async fn rent_as_contract(owner: &Client) {
    owner.act(json!({ "do": "takeCandidate", "name": "Hausverwaltung" })).await;
    let mut contract = rent(owner).await;
    contract["name"] = json!("Miete");
    owner.act(json!({ "do": "putContract", "was": "Hausverwaltung", "contract": contract })).await;
}

async fn rent(who: &Client) -> Value {
    who.state().await["contracts"][0].clone()
}

/// Day and own part of every shared expense, the latest first.
async fn parts(who: &Client) -> Vec<(String, i64)> {
    let list = pot(who).await["expenses"].as_array().unwrap().clone();
    list.iter().map(|e| (e["day"].as_str().unwrap().to_owned(), e["mine"].as_i64().unwrap())).collect()
}

#[tokio::test]
async fn a_shared_contract_shares_every_debit_from_then_on() {
    let [owner, mara, kim] = flat().await;
    shared_rent(&owner, &[&owner, &mara, &kim]).await;
    assert_eq!(parts(&mara).await, []);
    let part = |person: &str| json!({ "person": person, "amount": 30000 });
    assert_eq!(rent(&owner).await["with"], json!([part("1"), part("2"), part("3")]));

    owner.import("Giro", &["02.01.2027;Hausverwaltung;-900,00", "03.01.2027;Bio-Eck Supermarkt;-20,00", "01.09.2026;Hausverwaltung;-900,00"]).await;
    assert_eq!(parts(&mara).await, [("2027-01-02".to_owned(), 30000)]);
    assert_eq!(debts(&kim).await, ["2>1 30000", "3>1 30000"]);
    assert_eq!(owner.booking("Hausverwaltung").await["others"], 60000);
}

#[tokio::test]
async fn a_new_price_is_shared_in_the_same_proportion() {
    let [owner, mara, _] = flat().await;
    shared_rent(&owner, &[&owner, &mara]).await;
    let put =
        |mine: i64| json!({ "do": "putCommonContract", "name": "Miete", "with": [{ "person": "1", "amount": mine }, { "person": "2", "amount": 30000 }] });
    assert_eq!(owner.refused(put(50000)).await, "portions_off");
    owner.act(put(60000)).await;
    owner.import("Giro", &["01.01.2027;Hausverwaltung;-960,00"]).await;
    assert_eq!(parts(&mara).await, [("2027-01-01".to_owned(), 32000)]);
    assert_eq!(rent(&owner).await["with"], json!([{ "person": "1", "amount": 64000 }, { "person": "2", "amount": 32000 }]));
}

#[tokio::test]
async fn a_single_month_can_differ_from_its_contract() {
    let [owner, mara, _] = flat().await;
    shared_rent(&owner, &[&owner, &mara]).await;
    owner.import("Giro", &["01.01.2027;Hausverwaltung;-900,00"]).await;
    let id = owner.booking("Hausverwaltung").await["id"].clone();
    owner.act(json!({ "do": "deleteCommon", "id": id })).await;
    owner.act(json!({ "do": "patchBooking", "id": id, "note": "Mara war weg" })).await;
    assert_eq!(parts(&mara).await, []);

    owner.import("Giro", &["01.02.2027;Hausverwaltung;-900,00"]).await;
    assert_eq!(parts(&mara).await, [("2027-02-01".to_owned(), 45000)]);
}

#[tokio::test]
async fn a_contract_that_is_no_longer_shared_leaves_the_past_alone() {
    let [owner, mara, _] = flat().await;
    shared_rent(&owner, &[&owner, &mara]).await;
    owner.import("Giro", &["01.01.2027;Hausverwaltung;-900,00"]).await;
    owner.act(json!({ "do": "deleteCommonContract", "name": "Miete" })).await;
    owner.import("Giro", &["01.02.2027;Hausverwaltung;-900,00"]).await;
    assert_eq!((parts(&mara).await, rent(&owner).await["with"].clone()), (vec![("2027-01-01".to_owned(), 45000)], Value::Null));
}

#[tokio::test]
async fn only_whoever_pays_a_contract_shares_it() {
    let [owner, mara, kim] = flat().await;
    let all = with(&[&owner, &mara]).await;
    shared_rent(&owner, &[&owner, &mara]).await;
    let put = |with: &Value| json!({ "do": "putCommonContract", "name": "Miete", "with": with });
    assert_eq!(kim.refused(put(&all)).await, "not_found");
    assert_eq!(owner.refused(put(&with(&[&owner]).await)).await, "nobody_else");
    owner.share("Giro", &[&mara]).await;
    assert_eq!(mara.refused(put(&all)).await, "holder_only");
    assert_eq!(mara.refused(json!({ "do": "deleteCommonContract", "name": "Miete" })).await, "holder_only");
    assert_eq!(rent(&mara).await["with"], Value::Null);
}

#[tokio::test]
async fn the_rest_shares_a_contract_once_somebody_has_moved_out() {
    let [owner, mara, _] = flat().await;
    let kim = owner.invites("Lou", &[]).await;
    shared_rent(&owner, &[&owner, &mara, &kim]).await;
    owner.act(json!({ "do": "dropPerson", "person": kim.id().await })).await;
    owner.import("Giro", &["01.01.2027;Hausverwaltung;-900,00"]).await;
    assert_eq!(parts(&mara).await, [("2027-01-01".to_owned(), 45000)]);

    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    assert_eq!(rent(&owner).await["with"], Value::Null);
    owner.import("Giro", &["01.02.2027;Hausverwaltung;-900,00"]).await;
    assert_eq!(owner.booking("Hausverwaltung").await["others"], Value::Null);
}

#[tokio::test]
async fn a_debit_entered_by_hand_is_shared_once_when_the_bank_brings_it() {
    let [owner, mara, _] = flat().await;
    shared_rent(&owner, &[&owner, &mara]).await;
    let giro = owner.account("Giro").await["id"].clone();
    owner.act(json!({ "do": "addBooking", "account": giro, "name": "Miete Januar", "amount": -90000, "contract": "Miete", "day": "2027-01-01" })).await;
    assert_eq!(parts(&mara).await, [("2027-01-01".to_owned(), 45000)]);
    owner.import("Giro", &["02.01.2027;Hausverwaltung;-900,00"]).await;
    assert_eq!(parts(&mara).await, [("2027-01-02".to_owned(), 45000)]);
}

#[tokio::test]
async fn a_contract_can_be_shared_before_its_first_debit() {
    let [owner, mara, _] = flat().await;
    owner.act(json!({ "do": "putContract", "contract": { "name": "Strom", "amount": 8400, "day": 23, "from": "2026-12" } })).await;
    owner.act(json!({ "do": "putCommonContract", "name": "Strom", "with": with(&[&owner, &mara]).await })).await;
    owner.import("Giro", &["23.11.2026;Strom;-84,00", "23.12.2026;Strom;-84,00"]).await;
    assert_eq!(parts(&mara).await, [("2026-12-23".to_owned(), 4200)]);
}

#[tokio::test]
async fn money_back_that_the_payer_does_not_see_lowers_no_debt() {
    let [owner, mara, _] = flat().await;
    owner.share("Giro", &[&mara]).await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    let purchase = owner.booking("Bio-Eck Supermarkt").await["id"].clone();
    let hidden = mara.account("Maras Konto").await["id"].clone();
    let back = mara.act(json!({ "do": "addBooking", "account": hidden, "name": "Zurück", "amount": 10000 })).await;
    mara.act(json!({ "do": "linkRefund", "id": back, "to": purchase })).await;
    assert_eq!(debts(&owner).await, ["2>1 5000"]);

    mara.share("Maras Konto", &[&owner]).await;
    assert_eq!(debts(&owner).await, Vec::<String>::new());
    mara.share("Maras Konto", &[]).await;
    assert_eq!(debts(&owner).await, ["2>1 5000"]);
}

#[tokio::test]
async fn a_settlement_that_is_taken_back_leaves_a_later_choice_alone() {
    let [owner, mara, _] = flat().await;
    common(&owner, "Bio-Eck Supermarkt", &[&owner, &mara]).await;
    owner.import("Giro", &["15.12.2026;Mara Muster;50,00"]).await;
    let came = owner.booking("Mara Muster").await["id"].clone();
    let id = settle(&owner, "2", "1", 5000, came.clone()).await;
    owner.act(json!({ "do": "sort", "id": came, "place": { "category": "Freizeit" }, "always": false })).await;
    mara.act(json!({ "do": "unsettle", "id": id })).await;
    let again = owner.booking("Mara Muster").await;
    assert_eq!((&again["aside"], &again["category"]), (&Value::Null, &json!("Freizeit")));
}
