//! Goals that several people save for.

mod common;

use common::{Client, Fake, named};
use serde_json::{Value, json};

const TARGET: i64 = 300_000;

/// Lina with a goal on her giro account, and Mara and Kim who see nothing of hers.
/// Everybody else has an account of their own.
async fn flat() -> [Client; 3] {
    let lina = Client::new().await.locked("correct horse").await;
    let (mara, kim) = (lina.invites("Mara", &[]).await, lina.invites("Kim", &[]).await);
    for (who, name) in [(&mara, "Sparbuch Mara"), (&kim, "Sparbuch Kim")] {
        who.act(json!({ "do": "addAccount", "name": name, "balance": 100_000 })).await;
    }
    let giro = lina.account("Giro").await["id"].clone();
    lina.act(json!({ "do": "putGoal", "goal": { "name": "Sofa", "art": "sofa", "target": TARGET, "monthly": 0, "account": giro } })).await;
    [lina, mara, kim]
}

async fn share(owner: &Client, with: &[&Client]) {
    let mut ids = vec![];
    for person in with {
        ids.push(person.id().await);
    }
    owner.act(json!({ "do": "shareGoal", "id": goal(owner).await["id"], "with": ids })).await;
}

async fn goals(who: &Client) -> Vec<Value> {
    who.state().await["goals"].as_array().unwrap().clone()
}

async fn goal(who: &Client) -> Value {
    goals(who).await[0].clone()
}

/// Puts something in from the account of this name.
async fn pay(who: &Client, account: &str, amount: i64) {
    let mut own = goal(who).await;
    own["account"] = who.account(account).await["id"].clone();
    let id = own["id"].clone();
    who.act(json!({ "do": "all", "commands": [{ "do": "putGoal", "goal": own }, { "do": "payIn", "id": id, "amount": amount }] })).await;
}

/// Who has saved how much, as everybody sees it.
async fn parts(who: &Client) -> Vec<(String, i64)> {
    let state = who.state().await;
    let name = |id: &Value| state["people"].as_array().unwrap().iter().find(|p| p["id"] == *id).unwrap()["name"].as_str().unwrap().to_owned();
    let people = state["goals"][0]["joint"]["people"].as_array().cloned().unwrap_or_default();
    people.iter().map(|p| (name(&p["person"]), p["saved"].as_i64().unwrap())).collect()
}

fn with_names(parts: &[(&str, i64)]) -> Vec<(String, i64)> {
    parts.iter().map(|(name, sum)| ((*name).to_owned(), *sum)).collect()
}

#[tokio::test]
async fn everybody_in_a_goal_pays_in_and_sees_who_has_paid_how_much() {
    let [lina, mara, kim] = flat().await;
    pay(&lina, "Giro", 20_000).await;
    share(&lina, &[&mara, &kim]).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    for who in [&lina, &mara, &kim] {
        assert_eq!(parts(who).await, with_names(&[("", 20_000), ("Mara", 5_000), ("Kim", 0)]));
        assert_eq!(goal(who).await["name"], "Sofa");
    }
    let people = goal(&kim).await["joint"]["people"].clone();
    assert_eq!((&people[1]["day"], &people[2]["day"]), (&json!("2026-12-22"), &Value::Null));
    assert_eq!([goal(&lina).await["saved"].clone(), goal(&mara).await["saved"].clone(), goal(&kim).await["saved"].clone()], [20_000, 5_000, 0]);
}

#[tokio::test]
async fn nobody_learns_where_the_money_of_the_others_comes_from() {
    let [lina, mara, kim] = flat().await;
    share(&lina, &[&mara, &kim]).await;
    mara.import("Sparbuch Mara", &["03.11.2026;Geheime Rate;-77,00"]).await;
    let account = mara.account("Sparbuch Mara").await["id"].clone();
    let mut own = goal(&mara).await;
    (own["account"], own["monthly"]) = (account.clone(), json!(7_700));
    own["feeds"] = json!([{ "key": format!("Geheime Rate|{}", account.as_str().unwrap()), "amount": 7_700 }]);
    mara.act(json!({ "do": "putGoal", "goal": own })).await;
    mara.import("Sparbuch Mara", &["03.12.2026;Geheime Rate;-77,00"]).await;
    assert_eq!(goal(&mara).await["joint"]["people"][1], json!({ "person": "2", "saved": 7_700, "day": "2026-12-03" }));
    for who in [&lina, &kim] {
        let seen = goal(who).await;
        assert_eq!(seen["joint"]["people"][1]["saved"], 7_700);
        assert_eq!((&seen["saved"], &seen["monthly"]), (&json!(0), &json!(0)));
        let text = who.state().await.to_string();
        assert!(!text.contains("Geheime Rate") && !text.contains("Sparbuch Mara") && !text.contains("feeds"), "{text}");
        assert_eq!(seen["joint"].as_object().unwrap().keys().collect::<Vec<_>>(), ["owner", "people", "end"]);
    }
}

#[tokio::test]
async fn only_whoever_shares_a_goal_changes_what_it_is() {
    let [lina, mara, kim] = flat().await;
    share(&lina, &[&mara]).await;
    let own = goal(&mara).await;
    for (field, value) in [("name", json!("Mein Sofa")), ("art", json!("rad")), ("target", json!(1))] {
        let mut other = own.clone();
        other[field] = value;
        assert_eq!(mara.refused(json!({ "do": "putGoal", "goal": other })).await, "goal_owner_only", "{field}");
    }
    assert_eq!(mara.refused(json!({ "do": "deleteGoal", "id": own["id"] })).await, "goal_owner_only");
    assert_eq!(mara.refused(json!({ "do": "shareGoal", "id": own["id"], "with": [kim.id().await] })).await, "goal_owner_only");

    let mut changed = goal(&lina).await;
    (changed["name"], changed["art"], changed["target"]) = (json!("Sessel"), json!("sessel"), json!(50_000));
    lina.act(json!({ "do": "putGoal", "goal": changed })).await;
    let seen = goal(&mara).await;
    assert_eq!((&seen["name"], &seen["art"], &seen["target"]), (&json!("Sessel"), &json!("sessel"), &json!(50_000)));
}

#[tokio::test]
async fn nobody_reaches_the_part_of_somebody_else() {
    let [lina, mara, kim] = flat().await;
    share(&lina, &[&mara]).await;
    let (hers, maras) = (goal(&lina).await["id"].clone(), goal(&mara).await["id"].clone());
    for (who, id) in [(&mara, &hers), (&lina, &maras), (&kim, &hers), (&kim, &maras)] {
        for command in ["payIn", "deleteGoal", "leaveGoal", "shareGoal"] {
            assert_eq!(who.refused(json!({ "do": command, "id": id, "amount": 100, "with": [] })).await, "not_found", "{command}");
        }
        let account = who.state().await["accounts"][0]["id"].clone();
        let goal = json!({ "id": id, "name": "Sofa", "art": "sofa", "target": TARGET, "monthly": 0, "account": account });
        assert_eq!(who.refused(json!({ "do": "putGoal", "goal": goal })).await, "not_found");
    }
    assert_eq!(kim.state().await["goals"], json!([]));
    let foreign = lina.account("Giro").await["id"].clone();
    let mut own = goal(&mara).await;
    own["account"] = foreign;
    assert_eq!(mara.refused(json!({ "do": "putGoal", "goal": own })).await, "not_found");
}

#[tokio::test]
async fn money_is_only_taken_out_of_ones_own_part() {
    let [lina, mara, _] = flat().await;
    pay(&lina, "Giro", 20_000).await;
    share(&lina, &[&mara]).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    mara.act(json!({ "do": "payIn", "id": goal(&mara).await["id"], "amount": -9_000 })).await;
    assert_eq!(parts(&lina).await, with_names(&[("", 20_000), ("Mara", 0)]));
}

#[tokio::test]
async fn whoever_is_taken_out_keeps_their_part_as_a_goal_of_their_own() {
    let [lina, mara, kim] = flat().await;
    pay(&lina, "Giro", 20_000).await;
    share(&lina, &[&mara, &kim]).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    share(&lina, &[&kim]).await;
    let kept = goal(&mara).await;
    assert_eq!((&kept["name"], &kept["target"], &kept["saved"], &kept["joint"]), (&json!("Sofa"), &json!(TARGET), &json!(5_000), &Value::Null));
    assert_eq!(parts(&lina).await, with_names(&[("", 20_000), ("Kim", 0)]));

    share(&lina, &[]).await;
    assert_eq!(goals(&kim).await, [Value::Null; 0]);
    let alone = goal(&lina).await;
    assert_eq!((&alone["saved"], &alone["joint"]), (&json!(20_000), &Value::Null));
}

#[tokio::test]
async fn whoever_leaves_a_goal_keeps_their_part_too() {
    let [lina, mara, _] = flat().await;
    share(&lina, &[&mara]).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    assert_eq!(lina.refused(json!({ "do": "leaveGoal", "id": goal(&lina).await["id"] })).await, "not_found");
    mara.act(json!({ "do": "leaveGoal", "id": goal(&mara).await["id"] })).await;
    assert_eq!((&goal(&mara).await["saved"], &goal(&mara).await["joint"]), (&json!(5_000), &Value::Null));
    assert_eq!(goal(&lina).await["joint"], Value::Null);
    mara.act(json!({ "do": "deleteGoal", "id": goal(&mara).await["id"] })).await;
    assert_eq!((goals(&mara).await.len(), goals(&lina).await.len()), (0, 1));
}

#[tokio::test]
async fn a_deleted_goal_leaves_everybody_else_what_they_have_paid_in() {
    let [lina, mara, kim] = flat().await;
    share(&lina, &[&mara, &kim]).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    lina.act(json!({ "do": "deleteGoal", "id": goal(&lina).await["id"] })).await;
    assert_eq!((goals(&lina).await.len(), goals(&kim).await.len()), (0, 0));
    assert_eq!((&goal(&mara).await["saved"], &goal(&mara).await["joint"]), (&json!(5_000), &Value::Null));
}

#[tokio::test]
async fn a_goal_goes_on_when_somebody_leaves_the_app() {
    let [lina, mara, kim] = flat().await;
    let account = mara.account("Sparbuch Mara").await["id"].clone();
    let (first, second) = (lina.id().await, kim.id().await);
    let new = json!({ "name": "Urlaub", "art": "strand", "target": TARGET, "monthly": 0, "account": account, "shared": [first, second] });
    mara.act(json!({ "do": "putGoal", "goal": new })).await;
    pay(&mara, "Sparbuch Mara", 5_000).await;
    pay(&kim, "Sparbuch Kim", 3_000).await;
    lina.act(json!({ "do": "dropPerson", "person": mara.id().await })).await;
    assert_eq!(parts(&kim).await, with_names(&[("", 0), ("Kim", 3_000)]));
    let joint = named(&lina.state().await["goals"], "Urlaub")["joint"].clone();
    assert_eq!(joint["owner"], first);

    lina.act(json!({ "do": "dropPerson", "person": second })).await;
    assert_eq!(named(&lina.state().await["goals"], "Urlaub")["joint"], Value::Null);
    let left: i64 = lina.app.db().query_row("SELECT count(*) FROM goal", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 2);
}

#[tokio::test]
async fn a_part_outlives_the_account_it_lies_on() {
    let [lina, mara, _] = flat().await;
    lina.share("Giro", &[&mara]).await;
    share(&lina, &[&mara]).await;
    pay(&mara, "Giro", 5_000).await;
    lina.share("Giro", &[]).await;
    let seen = goal(&mara).await;
    assert_eq!((&seen["saved"], &seen["account"]), (&json!(5_000), &Value::Null));

    pay(&mara, "Sparbuch Mara", 1_000).await;
    pay(&lina, "Giro", 2_000).await;
    lina.act(json!({ "do": "deleteAccount", "id": lina.account("Giro").await["id"] })).await;
    mara.act(json!({ "do": "deleteAccount", "id": mara.account("Sparbuch Mara").await["id"] })).await;
    assert_eq!(parts(&lina).await, with_names(&[("", 2_000), ("Mara", 6_000)]));
}

#[tokio::test]
async fn a_part_counts_on_a_common_account_for_everybody_who_sees_that() {
    let [lina, mara, kim] = flat().await;
    lina.share("Giro", &[&mara, &kim]).await;
    pay(&lina, "Giro", 20_000).await;
    share(&lina, &[&mara]).await;
    pay(&mara, "Giro", 5_000).await;
    assert_eq!(lina.account("Giro").await["meant"], 5_000);
    assert_eq!(mara.account("Giro").await["meant"], 20_000);
    assert_eq!((kim.account("Giro").await["meant"].clone(), goals(&kim).await.len()), (json!(25_000), 0));
    assert_eq!(mara.account("Sparbuch Mara").await["meant"], Value::Null);
}

#[tokio::test]
async fn a_goal_on_an_account_of_somebody_else_is_theirs_to_share() {
    let [lina, mara, kim] = flat().await;
    lina.share("Giro", &[&mara]).await;
    let with = json!([kim.id().await]);
    assert_eq!(mara.refused(json!({ "do": "shareGoal", "id": goal(&mara).await["id"], "with": with })).await, "holder_only");
    for with in [json!(["99"]), json!([lina.id().await])] {
        assert_eq!(lina.refused(json!({ "do": "shareGoal", "id": goal(&lina).await["id"], "with": with })).await, "not_found");
    }
}

#[tokio::test]
async fn what_bookings_have_added_so_far_goes_to_whoever_paid_it() {
    let [lina, mara, _] = flat().await;
    lina.share("Giro", &[&mara]).await;
    let (giro, own) = (mara.account("Giro").await["id"].clone(), mara.account("Sparbuch Mara").await["id"].clone());
    let iban = "DE75512108001245126199";
    lina.app.db().execute("UPDATE account SET iban = ? WHERE name = 'Giro'", [iban]).unwrap();
    let debit = async |day: &str| {
        let file = format!("Datum;Name;Betrag;IBAN\n{day};Rate;-100,00;{iban}\n");
        mara.file(&format!("account={}", own.as_str().unwrap()), file.as_bytes()).await;
    };
    mara.share("Sparbuch Mara", &[&lina]).await;
    debit("03.10.2026").await;
    // What feeds a goal goes on when the account is private again.
    mara.share("Sparbuch Mara", &[]).await;
    let key = format!("Rate|{}>{}", own.as_str().unwrap(), giro.as_str().unwrap());
    let mut seen = goal(&mara).await;
    (seen["feeds"], seen["monthly"]) = (json!([{ "key": key, "amount": 10_000 }]), json!(10_000));
    mara.act(json!({ "do": "putGoal", "goal": seen })).await;
    debit("03.11.2026").await;
    pay(&lina, "Giro", 20_000).await;
    assert_eq!(goal(&lina).await["saved"], 30_000);

    share(&lina, &[&mara]).await;
    assert_eq!(parts(&lina).await, with_names(&[("", 20_000), ("Mara", 10_000)]));
    assert_eq!((&goal(&lina).await["monthly"], &goal(&mara).await["monthly"]), (&json!(0), &json!(10_000)));
    debit("03.12.2026").await;
    assert_eq!(parts(&lina).await, with_names(&[("", 20_000), ("Mara", 20_000)]));

    let mut greedy = goal(&lina).await;
    (greedy["feeds"], greedy["monthly"]) = (json!([{ "key": key, "amount": 5_000 }]), json!(5_000));
    lina.act(json!({ "do": "putGoal", "goal": greedy })).await;
    assert_eq!(goal(&lina).await["feeds"], Value::Null);
}

#[tokio::test]
async fn the_month_a_goal_is_reached_in_counts_what_everybody_puts_in() {
    let [lina, mara, _] = flat().await;
    share(&lina, &[&mara]).await;
    assert_eq!(goal(&lina).await["joint"]["end"], Value::Null);
    for (who, monthly) in [(&lina, 20_000), (&mara, 10_000)] {
        let mut own = goal(who).await;
        own["monthly"] = json!(monthly);
        who.act(json!({ "do": "putGoal", "goal": own })).await;
    }
    for who in [&lina, &mara] {
        assert_eq!(goal(who).await["joint"]["end"], "2027-10");
    }
    // A booking that has stopped coming brings nothing any more.
    mara.import("Sparbuch Mara", &["03.09.2026;Rate;-100,00"]).await;
    let account = mara.account("Sparbuch Mara").await["id"].clone();
    let mut own = goal(&mara).await;
    own["feeds"] = json!([{ "key": format!("Rate|{}", account.as_str().unwrap()), "amount": 10_000 }]);
    own["account"] = account;
    mara.act(json!({ "do": "putGoal", "goal": own })).await;
    assert_eq!(goal(&lina).await["joint"]["end"], "2028-03");

    pay(&lina, "Giro", TARGET).await;
    assert_eq!(goal(&mara).await["joint"]["end"], Value::Null);
}

#[tokio::test]
async fn sharing_a_goal_needs_a_fresh_sign_in() {
    let [lina, mara, _] = flat().await;
    lina.app.db().execute("UPDATE session SET signed_at = '2020-01-01T00:00:00Z'", []).unwrap();
    let id = goal(&lina).await["id"].clone();
    let with = json!([mara.id().await]);
    assert_eq!(lina.refused(json!({ "do": "shareGoal", "id": id, "with": with })).await, "signInAgain");
    let account = lina.account("Giro").await["id"].clone();
    let new = json!({ "name": "Rad", "art": "rad", "target": 1, "monthly": 0, "account": account, "shared": with });
    assert_eq!(lina.refused(json!({ "do": "putGoal", "goal": new })).await, "signInAgain");
}

#[tokio::test]
async fn the_assistant_hears_nothing_of_what_the_others_have_saved() {
    let fake = Fake::start().await;
    let lina = Client::with(&fake).begun().await.locked("correct horse").await;
    let ki = json!({ "on": true, "service": "ollama", "address": "ki.local:11434", "model": "qwen3:14b", "ask": true });
    lina.act(json!({ "do": "ki", "patch": ki })).await;
    let mara = lina.invites("Mara", &[]).await;
    mara.act(json!({ "do": "addAccount", "name": "Sparbuch Mara", "balance": 100_000 })).await;
    for (who, account, name) in [(&lina, "Giro", "Sofa"), (&mara, "Sparbuch Mara", "Geheimplan")] {
        let other = if name == "Sofa" { &mara } else { &lina };
        let account = who.account(account).await["id"].clone();
        let goal = json!({ "name": name, "art": "sofa", "target": TARGET, "monthly": 0, "account": account, "shared": [other.id().await] });
        let id = who.act(json!({ "do": "putGoal", "goal": goal })).await;
        who.act(json!({ "do": "payIn", "id": id, "amount": 12_300 })).await;
    }
    let part = goals(&mara).await.into_iter().find(|g| g["name"] == "Sofa").unwrap()["id"].clone();
    mara.act(json!({ "do": "payIn", "id": part, "amount": 45_600 })).await;
    fake.answer("POST /api/chat", json!({ "message": { "role": "assistant", "content": r#"{"text":"Gern.","rows":[]}"# }, "done_reason": "stop" }));
    lina.ok("POST", "/ki/ask", json!({ "question": "Wie steht es um das Sofa?" })).await;
    let sent = fake.asked().pop().unwrap().body;
    assert!(sent.contains("Sofa") && sent.contains("123"), "{sent}");
    for hidden in ["456", "579", "2.421", "2421", "Geheimplan"] {
        assert!(!sent.contains(hidden), "{hidden} in {sent}");
    }
}
