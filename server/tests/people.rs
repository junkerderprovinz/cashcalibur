mod common;

use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::{Client, named};
use serde_json::{Value, json};

#[tokio::test]
async fn without_a_password_the_app_is_open_and_with_one_it_asks() {
    let c = Client::new().await;
    assert_eq!(c.ok("GET", "/session", Value::Null).await, json!({ "fresh": false, "locked": false, "signedIn": true }));
    let own = c.locked("correct horse").await;
    assert_eq!(c.ok("GET", "/session", Value::Null).await, json!({ "fresh": false, "locked": true, "signedIn": false }));
    assert_eq!(c.send("GET", "/state", Value::Null).await, (StatusCode::UNAUTHORIZED, json!({ "error": "signed_out" })));
    assert_eq!(c.barred("POST", "login", json!({ "password": "wrong horse" })).await, (401, "wrongPassword".into()));

    own.state().await;
    assert_eq!(own.barred("DELETE", "me/password", json!({ "current": "nope" })).await, (401, "wrongPassword".into()));
    own.signin("POST", "logout", json!({})).await;
    assert_eq!(own.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);

    c.sign_in("correct horse").await.remove_password("correct horse").await;
    c.state().await;
}

#[tokio::test]
async fn a_new_password_signs_other_devices_out() {
    let c = Client::new().await;
    let first = c.locked("correct horse").await;
    let second = c.sign_in("correct horse").await;
    second.change_password("correct horse", "battery staple").await;
    second.state().await;
    assert_eq!(first.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
}

async fn couple() -> (Client, Client) {
    let c = Client::new().await;
    c.act(json!({ "do": "addAccount", "name": "Geheim", "balance": 50000 })).await;
    c.import("Giro", &["01.12.2026;Kino am Ring;-10,00"]).await;
    c.import("Geheim", &["02.12.2026;Juwelier Gold;-300,00"]).await;
    c.act(json!({ "do": "putRule", "words": ["Juwelier"], "place": { "category": "Freizeit" }, "old": false })).await;
    let owner = c.locked("correct horse").await;
    let link = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [owner.account("Giro").await["id"]] })).await;
    let mara = c.accept(&link["code"], "mara mag meer").await;
    assert_eq!(c.send("POST", "/invitation", json!({ "code": link["code"], "password": "zweites mal" })).await.1, json!({ "error": "invitation_gone" }));
    (owner, mara)
}

#[tokio::test]
async fn the_second_person_sees_only_the_accounts_picked_for_them() {
    let (owner, mara) = couple().await;
    let state = mara.state().await;
    let text = state.to_string();
    assert!(text.contains("Kino am Ring") && !text.contains("Juwelier") && !text.contains("Geheim"), "{text}");
    assert_eq!(state["worth"], json!([]));
    assert_eq!(state["person"], json!({ "id": "2", "name": "Mara", "owner": false }));

    let hidden = owner.booking("Juwelier Gold").await["id"].clone();
    assert_eq!(mara.refused(json!({ "do": "patchBooking", "id": hidden, "note": "?" })).await, "not_found");
    assert_eq!(mara.refused(json!({ "do": "deleteAccount", "id": owner.account("Giro").await["id"] })).await, "holder_only");
    let (_, table) = mara.raw("GET", "/export.csv", vec![]).await;
    assert!(!String::from_utf8(table).unwrap().contains("uwelier"));
}

#[tokio::test]
async fn an_account_added_to_the_shared_ones_brings_its_past_along() {
    let (owner, mara) = couple().await;
    let rev = mara.state().await["rev"].clone();
    owner.share("Geheim", &[&mara]).await;
    let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], news["bookings"].as_array().unwrap().len()), (&json!(true), 2));
}

#[tokio::test]
async fn a_person_taken_out_has_no_access_any_more() {
    let (owner, mara) = couple().await;
    owner.act(json!({ "do": "dropPerson", "person": mara.id().await })).await;
    assert_eq!(owner.state().await["people"].as_array().unwrap().len(), 1);
    assert_eq!(mara.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(owner.guest().barred("POST", "login", json!({ "password": "mara mag meer" })).await, (401, "wrongPassword".into()));
}

#[tokio::test]
async fn whoever_is_invited_next_is_somebody_else() {
    let (owner, mara) = couple().await;
    let before = mara.id().await;
    owner.act(json!({ "do": "dropPerson", "person": before })).await;
    assert_ne!(owner.invites("Kim", &[]).await.id().await, before);
}

#[tokio::test]
async fn nobody_is_invited_into_an_app_without_a_password() {
    let c = Client::new().await;
    let giro = c.account("Giro").await["id"].clone();
    assert_eq!(c.refused(json!({ "do": "invite", "name": "Mara", "sees": [giro] })).await, "password_first");
}

#[tokio::test]
async fn only_the_owner_gets_the_report_with_the_log() {
    let (owner, mara) = couple().await;
    assert_eq!(owner.send("GET", "/report", Value::Null).await.0, StatusCode::OK);
    assert_eq!(mara.send("GET", "/report", Value::Null).await.0, StatusCode::FORBIDDEN);
}

const FORM: &str = "multipart/form-data; boundary=cut";

#[tokio::test]
async fn another_website_changes_nothing() {
    let c = Client::new().await;
    let ask = async |headers: &[(&str, &str)]| {
        let all = [&[("content-type", FORM), ("host", "192.168.1.5:4480")], headers].concat();
        c.asking("POST", "/backups/restore", &all, vec![]).await.0
    };
    for headers in [&[("origin", "http://evil.example")], &[("origin", "null")], &[("origin", "http://192.168.1.5:8080")], &[("sec-fetch-site", "same-site")]] {
        assert_eq!(ask(headers).await, StatusCode::UNAUTHORIZED, "{headers:?}");
    }
    // A proxy may pass on another host than the browser knows.
    for headers in [&[("origin", "http://192.168.1.5:4480")][..], &[("origin", "https://money.example"), ("sec-fetch-site", "same-origin")], &[]] {
        assert_eq!(ask(headers).await, StatusCode::UNPROCESSABLE_ENTITY, "{headers:?}");
    }
}

#[tokio::test]
async fn another_website_gets_no_answer_that_costs_work() {
    let c = Client::on_disk().begun().await;
    for path in ["/state", "/export.csv", "/report", "/tax.zip?year=2026", "/backups"] {
        let ask = async |site: &str| c.asking("GET", path, &[("sec-fetch-site", site)], vec![]).await.0;
        assert_eq!(ask("cross-site").await, StatusCode::UNAUTHORIZED, "{path}");
        for site in ["same-origin", "none"] {
            assert_ne!(ask(site).await, StatusCode::UNAUTHORIZED, "{path}");
        }
        assert_ne!(c.asking("GET", path, &[], vec![]).await.0, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn without_a_password_the_app_only_answers_to_names_of_the_home_network() {
    let c = Client::new().await;
    let ask = async |c: &Client, host: &str| {
        let (status, _, body) = c.asking("GET", "/state", &[("host", host)], vec![]).await;
        (status, serde_json::from_slice::<Value>(&body).unwrap()["error"].clone())
    };
    for host in ["192.168.1.5:4480", "[fd00::1]:4480", "localhost:4480", "tower:4480", "Tower.local", "nas.fritz.box", "nas.home.arpa"] {
        assert_eq!(ask(&c, host).await.0, StatusCode::OK, "{host}");
    }
    let elsewhere = (StatusCode::UNPROCESSABLE_ENTITY, json!("host_unknown"));
    for host in ["evil.example", "192.168.1.5.evil.example:4480", "local.evil.example", "evil.8.b.d.0.1.0.0.2.ip6.arpa"] {
        assert_eq!(ask(&c, host).await, elsewhere, "{host}");
    }

    let named = Client::named("money.example, other.example").begun().await;
    assert_eq!(ask(&named, "Money.example").await.0, StatusCode::OK);
    assert_eq!(ask(&named, "evil.example").await, elsewhere);

    assert_eq!(ask(&c.locked("correct horse").await, "money.example").await.0, StatusCode::OK);
}

#[tokio::test]
async fn behind_https_the_cookie_stays_there() {
    let c = Client::new().await;
    c.locked("correct horse").await;
    let cookie = async |headers: &[(&str, &str)]| {
        let headers = [&[("content-type", "application/json")], headers].concat();
        let (_, answer, _) = c.guest().asking("POST", "/signin/v1/login", &headers, json!({ "password": "correct horse" }).to_string().into_bytes()).await;
        answer["set-cookie"].to_str().unwrap().to_owned()
    };
    assert!(cookie(&[("x-forwarded-proto", "https")]).await.contains("; Secure"));
    assert!(!cookie(&[]).await.contains("Secure"));
}

#[tokio::test]
async fn a_new_invitation_ends_the_old_sign_ins() {
    let (owner, mara) = couple().await;
    let code = owner.act(json!({ "do": "inviteAgain", "person": mara.id().await })).await;
    let fresh = owner.accept(&code, "mara mag wald").await;
    assert_eq!(mara.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    fresh.state().await;
}

#[tokio::test]
async fn a_hidden_loan_stays_out_of_reach() {
    let (owner, mara) = couple().await;
    let loan = json!({ "name": "Kredit", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [] });
    let id = owner.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 16943, "end": "2029-02" } })).await;
    let mut other = loan.clone();
    other["id"] = id.clone();
    other["name"] = json!("Meiner");
    assert_eq!(mara.refused(json!({ "do": "putLoan", "loan": other, "now": null })).await, "not_found");
    assert_eq!(mara.refused(json!({ "do": "deleteLoan", "id": id })).await, "not_found");
    assert_eq!(owner.state().await["loans"][0]["name"], "Kredit");

    let own = mara.act(json!({ "do": "putLoan", "loan": { "name": "Rad", "art": "fahrrad", "sum": 90000, "rate": 1.0, "pay": 9000, "from": "2026-12", "extras": [] }, "now": { "pay": 9000, "end": "2027-10" } })).await;
    mara.act(json!({ "do": "deleteLoan", "id": own })).await;
}

#[tokio::test]
async fn a_loan_stays_with_whoever_entered_it() {
    let (owner, mara) = couple().await;
    let loan =
        |id: Value, name: &str| json!({ "id": id, "name": name, "art": "fahrrad", "sum": 90000, "rate": 0.0, "pay": 9000, "from": "2026-12", "extras": [] });
    let running = json!({ "pay": 9000, "end": "2027-10" });
    owner.act(json!({ "do": "putLoan", "loan": loan(Value::Null, "Boot"), "now": null })).await;

    mara.act(json!({ "do": "putLoan", "loan": loan(Value::Null, "Sofa"), "now": null })).await;
    let paid = mara.act(json!({ "do": "putLoan", "loan": loan(Value::Null, "Rad"), "now": running })).await;
    mara.act(json!({ "do": "putLoan", "loan": loan(paid, "Rad"), "now": null })).await;
    mara.act(json!({ "do": "putLoan", "loan": loan(Value::Null, "Lampe"), "now": running })).await;
    mara.act(json!({ "do": "deleteContract", "name": "Lampe" })).await;

    let loans = mara.state().await["loans"].as_array().unwrap().clone();
    assert_eq!(loans.iter().map(|l| l["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Sofa", "Rad", "Lampe"]);
    for l in loans {
        mara.act(json!({ "do": "deleteLoan", "id": l["id"] })).await;
    }
    assert_eq!(owner.state().await["loans"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_contract_tells_nothing_about_hidden_bookings() {
    let (owner, mara) = couple().await;
    let guess = json!({ "name": "Juwelier Gold", "amount": 29000, "day": 2, "from": "2026-12" });
    mara.act(json!({ "do": "putContract", "contract": guess })).await;
    let contract = mara.state().await["contracts"][0].clone();
    assert_eq!((&contract["amount"], &contract["before"], &contract["account"]), (&json!(29000), &Value::Null, &Value::Null));
    assert_eq!(owner.booking("Juwelier Gold").await["contract"], Value::Null);

    owner.import("Geheim", &["01.11.2026;Musikschule;-50,00", "01.12.2026;Musikschule;-60,00"]).await;
    owner.import("Giro", &["03.11.2026;Musikschule;-55,00"]).await;
    owner.act(json!({ "do": "putContract", "contract": { "name": "Musikschule", "amount": 6000, "day": 1, "from": "2026-11" } })).await;
    assert_eq!(named(&owner.state().await["contracts"], "Musikschule")["before"]["amount"], 5500);
    assert_eq!(named(&mara.state().await["contracts"], "Musikschule")["before"], Value::Null);
}

#[tokio::test]
async fn a_contract_of_the_partner_learns_no_price_from_a_hidden_account() {
    let (owner, mara) = couple().await;
    mara.act(json!({ "do": "putContract", "contract": { "name": "Testclub", "amount": 3000, "day": 28, "from": "2026-12" } })).await;
    owner.import("Geheim", &["20.12.2026;Testclub;-34,90"]).await;
    let state = mara.state().await;
    assert_eq!((&named(&state["contracts"], "Testclub")["amount"], &named(&state["upcoming"], "Testclub")["amount"]), (&json!(3000), &json!(-3000)));
    assert_eq!(owner.booking("Testclub").await["contract"], Value::Null);
}

#[tokio::test]
async fn a_shared_contract_shows_everybody_the_price_they_see() {
    let (owner, mara) = couple().await;
    owner.import("Giro", &["28.11.2026;Musikschule;-55,00"]).await;
    owner.act(json!({ "do": "putContract", "contract": { "name": "Musikschule", "amount": 5500, "day": 28, "from": "2026-11" } })).await;
    owner.import("Geheim", &["01.12.2026;Musikschule;-60,00"]).await;
    let price = async |who: &Client| {
        let state = who.state().await;
        let coming = state["upcoming"].as_array().unwrap().iter().find(|u| u["name"] == "Musikschule").map(|u| u["amount"].clone());
        (named(&state["contracts"], "Musikschule")["amount"].clone(), coming)
    };
    assert_eq!(price(&owner).await.0, 6000);
    assert_eq!(price(&mara).await, (json!(5500), Some(json!(-5500))));

    let save = async |who: &Client| {
        let mut same = named(&who.state().await["contracts"], "Musikschule");
        same["remind"] = json!(true);
        json!({ "do": "putContract", "was": "Musikschule", "contract": same })
    };
    assert_eq!(mara.refused(save(&mara).await).await, "contract_hidden");
    owner.act(save(&owner).await).await;
    assert_eq!((price(&owner).await.0, price(&mara).await.0), (json!(6000), json!(5500)));
}

#[tokio::test]
async fn a_goal_is_only_fed_by_accounts_one_sees() {
    let (owner, mara) = couple().await;
    let (giro, hidden) = (owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone());
    let feed = |name: &str, account: &Value| json!({ "key": format!("{name}|{}", account.as_str().unwrap()), "amount": 1000 });
    let goal = |feeds: Value| json!({ "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 0, "account": giro, "feeds": feeds });
    mara.act(json!({ "do": "putGoal", "goal": goal(json!([feed("Juwelier Gold", &hidden), feed("Kino am Ring", &giro)])) })).await;
    assert_eq!(mara.state().await["goals"][0]["feeds"], json!([feed("Kino am Ring", &giro)]));
    owner.import("Geheim", &["20.12.2026;Juwelier Gold;-300,00"]).await;
    assert_eq!(mara.state().await["goals"][0]["saved"], 0);

    let id = owner.act(json!({ "do": "putGoal", "goal": goal(json!([feed("Fonds", &hidden)])) })).await;
    let mut seen = mara.state().await["goals"][1].clone();
    assert_eq!(seen["feeds"], Value::Null);
    seen["name"] = json!("Fahrrad");
    mara.act(json!({ "do": "putGoal", "goal": seen })).await;
    let kept = owner.state().await["goals"][1].clone();
    assert_eq!((&kept["id"], &kept["name"], &kept["feeds"]), (&id, &json!("Fahrrad"), &json!([feed("Fonds", &hidden)])));
}

#[tokio::test]
async fn what_feeds_a_goal_from_a_hidden_account_is_neither_told_nor_lost() {
    let (owner, mara) = couple().await;
    let (giro, hidden) = (owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone());
    let feed = |name: &str, account: &Value, amount: i64| json!({ "key": format!("{name}|{}", account.as_str().unwrap()), "amount": amount });
    let feeds = [feed("Fonds", &hidden, 10000), feed("Münzen", &giro, 5000)];
    owner
        .act(json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 15000, "account": giro, "feeds": feeds } }))
        .await;
    let goal = async |who: &Client| who.state().await["goals"][0].clone();
    let mut seen = goal(&mara).await;
    assert_eq!((&seen["monthly"], seen["feeds"].as_array().unwrap().len()), (&json!(5000), 1));

    seen["name"] = json!("Fahrrad");
    mara.act(json!({ "do": "putGoal", "goal": seen })).await;
    assert_eq!(goal(&owner).await["monthly"], 15000);
    (seen["feeds"], seen["monthly"]) = (json!([]), json!(0));
    mara.act(json!({ "do": "putGoal", "goal": seen })).await;
    assert_eq!((&goal(&owner).await["monthly"], &goal(&owner).await["feeds"]), (&json!(10000), &json!([feeds[0]])));
    assert_eq!(goal(&mara).await["monthly"], 0);
}

#[tokio::test]
async fn a_name_that_a_hidden_contract_has_is_free_for_the_partner() {
    let (owner, mara) = couple().await;
    let club = json!({ "name": "Fitnessstudio", "amount": 3000, "day": 28, "from": "2026-11" });
    owner.act(json!({ "do": "putContract", "contract": club })).await;
    owner.import("Geheim", &["28.11.2026;Fitnessstudio;-30,00"]).await;
    mara.act(json!({ "do": "putContract", "contract": club })).await;
    mara.import("Giro", &["18.12.2026;Fitnessstudio;-30,00"]).await;

    let names = async |who: &Client| {
        let state = who.state().await;
        let mut names: Vec<String> = state["contracts"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_owned()).collect();
        names.sort();
        (names, named(&state["bookings"], "Fitnessstudio")["contract"].as_str().unwrap().to_owned())
    };
    assert_eq!(names(&mara).await, (vec!["Fitnessstudio".into()], "Fitnessstudio".into()));
    assert_eq!(names(&owner).await, (vec!["Fitnessstudio".into(), "Fitnessstudio 2".into()], "Fitnessstudio 2".into()));
    assert_eq!(mara.refused(json!({ "do": "putContract", "contract": club })).await, "name_taken");

    let mut theirs = named(&owner.state().await["contracts"], "Fitnessstudio 2");
    theirs["remind"] = json!(true);
    owner.act(json!({ "do": "putContract", "was": "Fitnessstudio 2", "contract": theirs })).await;
    assert_eq!(mara.state().await["contracts"][0]["remind"], true);
    assert_eq!(names(&mara).await.0, ["Fitnessstudio"]);
    mara.act(json!({ "do": "deleteContract", "name": "Fitnessstudio" })).await;
    let left = owner.state().await["contracts"].clone();
    assert_eq!((left.as_array().unwrap().len(), &left[0]["account"]), (1, &owner.account("Geheim").await["id"]));
}

#[tokio::test]
async fn a_loan_of_the_partner_is_only_tied_to_what_they_see() {
    let (owner, mara) = couple().await;
    let rates = |payee: &str| ["15.10.2026", "16.11.2026", "15.12.2026"].map(|day| format!("{day};{payee};-172,10"));
    for (account, payee) in [("Giro", "Nordkredit Bank"), ("Geheim", "Goldkredit")] {
        let lines = rates(payee);
        owner.import(account, &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
    }
    let loan = json!({ "name": "Autokredit", "art": "auto", "sum": 900000, "rate": 4.9, "pay": 16943, "from": "2024-03", "extras": [] });
    let now = json!({ "pay": 16943, "end": "2029-02" });
    mara.act(json!({ "do": "putLoan", "loan": loan, "now": now })).await;
    assert_eq!(owner.state().await["loans"], json!([]));
    let loan = mara.state().await["loans"][0].clone();
    assert_eq!((loan["debits"].as_array().unwrap().len(), &loan["debits"][0]["name"]), (1, &json!("Nordkredit Bank")));
    let hidden = json!({ "do": "putLoan", "loan": loan, "now": now, "debit": { "name": "Goldkredit", "amount": 17210 } });
    assert_eq!(mara.refused(hidden).await, "not_found");
}

#[tokio::test]
async fn a_correction_is_deleted_by_who_sees_the_account() {
    let (owner, mara) = couple().await;
    let mut ids = vec![];
    for name in ["Giro", "Geheim"] {
        owner.act(json!({ "do": "balance", "account": owner.account(name).await["id"], "balance": 100 })).await;
        let all = owner.bookings().await;
        ids.push(all.iter().find(|b| b["fix"] == true && !ids.contains(&b["id"])).unwrap()["id"].clone());
    }
    let delete = |id: &Value| json!({ "do": "deleteBooking", "id": id });
    mara.act(delete(&ids[0])).await;
    assert_eq!(mara.account("Giro").await["balance"], 100000);
    assert_eq!(mara.refused(delete(&ids[1])).await, "not_found");
}

#[tokio::test]
async fn a_loan_of_the_partner_may_have_the_name_of_a_hidden_contract() {
    let (owner, mara) = couple().await;
    owner.act(json!({ "do": "putContract", "contract": { "name": "Autokredit", "amount": 9000, "day": 3, "from": "2026-11" } })).await;
    let loan = json!({ "name": "Autokredit", "art": "auto", "sum": 90000, "rate": 0.0, "pay": 9000, "from": "2026-12", "extras": [] });
    mara.act(json!({ "do": "putLoan", "loan": loan, "now": { "pay": 9000, "end": "2027-10" } })).await;
    let state = mara.state().await;
    assert_eq!((&state["loans"][0]["name"], &named(&state["contracts"], "Autokredit")["until"]), (&json!("Autokredit"), &json!("2027-10")));
    let state = owner.state().await;
    assert_eq!((&state["loans"], &named(&state["contracts"], "Autokredit")["until"]), (&json!([]), &Value::Null));
}

#[tokio::test]
async fn a_category_with_hidden_bookings_is_the_owners_to_delete() {
    let (owner, mara) = couple().await;
    let id = owner.booking("Juwelier Gold").await["id"].clone();
    owner.act(json!({ "do": "sort", "id": id, "place": { "category": "Freizeit", "sub": "Kino" }, "always": false })).await;
    assert_eq!(mara.refused(json!({ "do": "deleteCategory", "name": "Freizeit", "to": "auto" })).await, "owner_only");
    let mut category = named(&mara.state().await["categories"], "Freizeit");
    category["subs"] = json!([]);
    assert_eq!(mara.refused(json!({ "do": "putCategory", "was": "Freizeit", "category": category, "dropped": ["Kino"] })).await, "owner_only");
    mara.act(json!({ "do": "deleteCategory", "name": "Wohnen", "to": null })).await;
    owner.act(json!({ "do": "deleteCategory", "name": "Freizeit", "to": "auto" })).await;
}

#[tokio::test]
async fn a_statement_from_somebody_invited_gives_no_account_its_iban() {
    let (owner, mara) = couple().await;
    let file = |day: &str| {
        format!(
            "<OFX><STMTRS><BANKACCTFROM><ACCTID>DE02120300000000202051</ACCTID></BANKACCTFROM><STMTTRN><DTPOSTED>{day}</DTPOSTED><TRNAMT>-5.00</TRNAMT><NAME>Kiosk</NAME></STMTTRN></STMTRS></OFX>"
        )
    };
    let giro = owner.account("Giro").await["id"].as_str().unwrap().to_owned();
    let look = async || {
        let (_, bytes) = owner.raw("POST", "/import/look", file("20261220").into_bytes()).await;
        serde_json::from_slice::<Value>(&bytes).unwrap()["account"].clone()
    };
    mara.file(&format!("account={giro}"), file("20261203").as_bytes()).await;
    assert_eq!(look().await, Value::Null);
    owner.file(&format!("account={giro}"), file("20261204").as_bytes()).await;
    assert_eq!(look().await, json!(giro));
}

#[tokio::test]
async fn a_statement_from_somebody_invited_does_not_tell_whose_an_iban_is() {
    let (owner, mara) = couple().await;
    let hidden = "IBAN;DE75512108001245126199\nDatum;Name;Betrag\n01.11.2026;Zinsen;1,00\n";
    let secret = owner.account("Geheim").await["id"].as_str().unwrap().to_owned();
    owner.file(&format!("account={secret}"), hidden.as_bytes()).await;
    let giro = owner.account("Giro").await["id"].as_str().unwrap().to_owned();
    let guess = "Datum;Name;Betrag;IBAN\n02.12.2026;Probe eins;-1,00;DE75512108001245126199\n02.12.2026;Probe zwei;-1,00;DE89370400440532013000\n";
    mara.file(&format!("account={giro}"), guess.as_bytes()).await;
    let (one, two) = (mara.booking("Probe eins").await, mara.booking("Probe zwei").await);
    assert_eq!((&one["route"], &one["category"]), (&two["route"], &two["category"]));

    owner.file("", hidden.as_bytes()).await;
    assert!(owner.booking("Probe eins").await["route"].is_array());
}

#[tokio::test]
async fn a_booking_moved_to_a_hidden_account_leaves_the_open_page() {
    let (owner, mara) = couple().await;
    let (giro, hidden) = (owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone());
    let cash = owner.act(json!({ "do": "addAccount", "name": "Bargeld" })).await;
    owner.share("Bargeld", &[&mara]).await;
    let id = owner.act(json!({ "do": "addBooking", "account": cash, "name": "Kiosk", "amount": -700, "category": "Freizeit" })).await;
    owner.act(json!({ "do": "split", "id": id, "parts": [{ "category": "Wohnen", "amount": 200 }] })).await;
    let moved_to = async |account: &Value| {
        let rev = mara.state().await["rev"].clone();
        owner.act(json!({ "do": "editBooking", "id": id, "account": account, "name": "Kiosk", "amount": 500, "day": "2026-12-20" })).await;
        let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
        (news["full"] == true, news["bookings"].to_string().matches("Kiosk").count())
    };
    assert_eq!(moved_to(&giro).await, (false, 2));
    assert_eq!(moved_to(&hidden).await, (true, 0));
}

#[tokio::test]
async fn a_transfer_does_not_tell_where_the_hidden_end_is() {
    let (owner, mara) = couple().await;
    let (giro, hidden) = (owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone());
    let table = |name: &str| format!("IBAN;DE75512108001245126199\nDatum;Name;Betrag\n01.11.2026;{name};1,00\n");
    owner.file(&format!("account={}", hidden.as_str().unwrap()), table("Zinsen").as_bytes()).await;
    let transfer = "Datum;Name;Betrag;IBAN\n02.12.2026;Rücklage;-50,00;DE75512108001245126199\n";
    owner.file(&format!("account={}", giro.as_str().unwrap()), transfer.as_bytes()).await;
    assert_eq!(owner.booking("Rücklage").await["route"], json!([giro, hidden]));
    assert_eq!(mara.booking("Rücklage").await["route"], json!([giro, null]));
}

#[tokio::test]
async fn everybody_has_rules_of_their_own() {
    let (owner, mara) = couple().await;
    let rule = |word: &str, category: &str| json!({ "do": "putRule", "words": [word], "place": { "category": category }, "old": true });
    mara.act(rule("juwelier", "Lebensmittel")).await;
    assert_eq!(owner.state().await["rules"].as_array().unwrap().len(), 1);
    owner.import("Geheim", &["20.12.2026;Juwelier Gold;-300,00"]).await;
    assert_eq!(owner.booking("Juwelier Gold").await["category"], "Freizeit");

    owner.act(rule("Kino am Ring", "Freizeit")).await;
    mara.act(rule("Kino am Ring", "Lebensmittel")).await;
    assert_eq!(named(&owner.state().await["rules"], "Kino am Ring")["category"], "Lebensmittel");
}

#[tokio::test]
async fn any_number_of_people_can_be_invited() {
    let (owner, mara) = couple().await;
    let kim = owner.act(json!({ "do": "invite", "name": " Kim ", "sees": [] })).await;
    assert_eq!(kim["id"], "3");
    let everybody = json!([
        { "id": "1", "name": "", "owner": true, "joined": true },
        { "id": "2", "name": "Mara", "owner": false, "joined": true },
        { "id": "3", "name": "Kim", "owner": false, "joined": false },
    ]);
    for who in [&owner, &mara] {
        assert_eq!(who.state().await["people"], everybody);
    }
    let kim = owner.accept(&kim["code"], "kim mag berge").await;
    assert_eq!(kim.state().await["accounts"], json!([]));
    for command in
        [json!({ "do": "invite", "name": "Lea", "sees": [] }), json!({ "do": "inviteAgain", "person": "3" }), json!({ "do": "dropPerson", "person": "3" })]
    {
        assert_eq!(mara.refused(command).await, "owner_only");
    }
    for person in ["1", "9"] {
        assert_eq!(owner.refused(json!({ "do": "dropPerson", "person": person })).await, "not_found");
        assert_eq!(owner.refused(json!({ "do": "inviteAgain", "person": person })).await, "not_found");
    }
}

#[tokio::test]
async fn an_invitation_tells_whom_it_is_for_until_it_is_used() {
    let (owner, _) = couple().await;
    let code = owner.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let guest = owner.guest();
    let look = async |code: &Value| guest.send("POST", "/invitation/look", json!({ "code": code })).await;
    assert_eq!(look(&code).await, (StatusCode::OK, json!({ "name": "Kim" })));
    owner.accept(&code, "kim mag berge").await;
    for gone in [&code, &json!("unknown")] {
        assert_eq!(look(gone).await, (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": "invitation_gone" })));
    }
}

#[tokio::test]
async fn everybody_says_what_they_are_called() {
    let (owner, mara) = couple().await;
    let answer = owner.ok("POST", "/do", json!({ "since": 0, "command": { "do": "putPerson", "id": "1", "name": "Lina" } })).await;
    assert_eq!(answer["state"]["person"]["name"], "Lina");
    mara.act(json!({ "do": "putPerson", "id": "2", "name": " Mara B. " })).await;
    let names = owner.state().await["people"].as_array().unwrap().iter().map(|p| p["name"].clone()).collect::<Vec<_>>();
    assert_eq!(names, ["Lina", "Mara B."]);
    assert_eq!(mara.refused(json!({ "do": "putPerson", "id": "2", "name": " " })).await, "name_missing");
}

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const OTHER: &[u8] = b"\xff\xd8\xff\xe1 another one";
const FIGURE: &[u8] = b"\x89PNG\r\n\x1a\n a figure";

fn photo(bytes: &[u8]) -> Value {
    json!({ "photo": STANDARD.encode(bytes) })
}

fn figure(parts: Value, bytes: &[u8]) -> Value {
    json!({ "figure": { "parts": parts, "image": STANDARD.encode(bytes) } })
}

fn look(id: &str, picture: Value) -> Value {
    json!({ "do": "putPerson", "id": id, "name": "Mara", "picture": picture })
}

#[tokio::test]
async fn a_picture_reaches_the_devices_of_everybody_else() {
    let (owner, mara) = couple().await;
    let rev = owner.state().await["rev"].clone();
    let mut news = owner.news().await;
    let seen = async || owner.ok("GET", &format!("/state?since={rev}"), Value::Null).await["people"][1].clone();

    let parts = json!({ "hair": "bob", "hair-colour": "#5a3825" });
    mara.act(look("2", figure(parts.clone(), FIGURE))).await;
    assert!(news.next().await.is_some());
    let built = seen().await;
    assert!(built["photo"].is_string() && built["figure"] == parts, "{built}");
    assert_eq!(owner.raw("GET", "/people/2/photo", vec![]).await, (StatusCode::OK, FIGURE.to_vec()));

    mara.act(look("2", photo(PHOTO))).await;
    let first = seen().await;
    assert!(first["photo"] != built["photo"] && first["figure"].is_null(), "{first}");
    assert_eq!(owner.raw("GET", "/people/2/photo", vec![]).await, (StatusCode::OK, PHOTO.to_vec()));

    mara.act(json!({ "do": "putPerson", "id": "2", "name": "Mara B." })).await;
    assert_eq!(seen().await["photo"], first["photo"]);
    mara.act(look("2", photo(OTHER))).await;
    assert_ne!(seen().await["photo"], first["photo"]);
    assert_eq!(owner.raw("GET", "/people/2/photo", vec![]).await.1, OTHER);

    mara.act(look("2", json!("none"))).await;
    assert_eq!(seen().await, json!({ "id": "2", "name": "Mara", "owner": false, "joined": true }));
    assert_eq!(owner.raw("GET", "/people/2/photo", vec![]).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_photo_is_only_sent_to_who_is_signed_in_and_cannot_run_as_a_page() {
    let (owner, mara) = couple().await;
    for (picture, kind) in [(figure(json!({}), FIGURE), "image/png"), (figure(json!({}), b"RIFF\0\0\0\0WEBPVP8 "), "image/webp"), (photo(PHOTO), "image/jpeg")]
    {
        mara.act(look("2", picture)).await;
        assert_eq!(owner.full("GET", "/people/2/photo", "", vec![]).await.1["content-type"], kind);
    }
    let (_, head, _) = owner.full("GET", "/people/2/photo", "", vec![]).await;
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert_eq!(head["content-security-policy"], "default-src 'none'; sandbox");
    assert_eq!(head["cache-control"], "private, no-cache");

    let known = [("if-none-match", head["etag"].to_str().unwrap())];
    let (status, _, bytes) = owner.asking("GET", "/people/2/photo", &known, vec![]).await;
    assert_eq!((status, bytes.len()), (StatusCode::NOT_MODIFIED, 0));
    assert_eq!(owner.guest().asking("GET", "/people/2/photo", &known, vec![]).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn only_the_owner_changes_somebody_else() {
    let (owner, mara) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    owner.act(look("2", photo(PHOTO))).await;
    let before = owner.state().await["people"].clone();
    assert!(before[1]["photo"].is_string());

    for (who, id) in [(&mara, "1"), (&mara, "3"), (&kim, "1"), (&kim, "2")] {
        for picture in [json!("none"), figure(json!({}), FIGURE), photo(OTHER)] {
            assert_eq!(who.refused(look(id, picture)).await, "owner_only");
        }
    }
    assert_eq!(owner.refused(look("9", json!("none"))).await, "not_found");
    assert_eq!(owner.guest().send("POST", "/do", json!({ "command": look("2", json!("none")) })).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(owner.state().await["people"], before);
}

#[tokio::test]
async fn only_photos_of_a_sane_size_become_a_picture() {
    let (_, mara) = couple().await;
    for file in [&b"<svg onload=alert(1)>"[..], b"%PDF-1.7", b"GIF89a", b"\xff\xd8", b""] {
        assert_eq!(mara.refused(look("2", photo(file))).await, "picture_unknown");
    }
    assert_eq!(mara.refused(look("2", json!({ "photo": "no base64" }))).await, "picture_unknown");
    assert_eq!(mara.refused(look("2", figure(json!({}), b"<svg onload=alert(1)>"))).await, "picture_unknown");
    let large = [PHOTO, &vec![0; 512 << 10]].concat();
    assert_eq!(mara.refused(look("2", photo(&large))).await, "file_too_large");
}

#[tokio::test]
async fn a_figure_is_made_of_a_few_short_names() {
    let (_, mara) = couple().await;
    let many = (0..40).map(|i| (format!("part-{i}"), json!("a"))).collect::<serde_json::Map<_, _>>();
    for parts in [Value::Object(many), json!({ "hair": "a".repeat(41) }), json!({ "a".repeat(41): "bob" }), json!({ "hair": "<b>" })] {
        assert_eq!(mara.refused(look("2", figure(parts, FIGURE))).await, "picture_unknown");
    }
}

#[tokio::test]
async fn nothing_is_left_of_a_photo_that_was_replaced_or_whose_person_is_gone() {
    let (owner, mara) = couple().await;
    let kept = |bytes: &[u8]| {
        let all = owner.app.db().serialize("main").unwrap().to_vec();
        all.windows(bytes.len()).any(|w| w == bytes)
    };
    let (first, second) = ([PHOTO, &[7; 9000]].concat(), [OTHER, &[8; 9000]].concat());
    mara.act(look("2", photo(&first))).await;
    assert!(kept(&[7; 1000]));
    mara.act(look("2", photo(&second))).await;
    assert!(!kept(&[7; 1000]) && kept(&[8; 1000]));
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    assert!(!kept(&[8; 1000]));
    assert_eq!(owner.raw("GET", "/people/2/photo", vec![]).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_account_is_only_seen_by_whoever_holds_it() {
    let (owner, mara) = couple().await;
    let id = mara.act(json!({ "do": "addAccount", "name": "Sparbuch", "balance": 70000 })).await;
    mara.act(json!({ "do": "addBooking", "account": id, "name": "Buchladen", "amount": -1500, "category": "Freizeit" })).await;
    let mine = mara.account("Sparbuch").await;
    assert_eq!((&mine["holder"], &mine["shared"]), (&json!("2"), &json!([])));
    assert_eq!(owner.account("Giro").await["shared"], json!(["2"]));
    let theirs = mara.account("Giro").await;
    assert_eq!((&theirs["holder"], &theirs["shared"]), (&json!("1"), &Value::Null));

    let text = owner.state().await.to_string();
    assert!(!text.contains("Sparbuch") && !text.contains("Buchladen"), "{text}");
    for command in [
        json!({ "do": "patchAccount", "id": id, "name": "Meins" }),
        json!({ "do": "deleteAccount", "id": id }),
        json!({ "do": "share", "account": id, "with": ["1"] }),
        json!({ "do": "balance", "account": id, "balance": 1 }),
    ] {
        assert_eq!(owner.refused(command).await, "not_found");
    }
}

#[tokio::test]
async fn an_account_is_shared_with_each_person_separately() {
    let (owner, mara) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    let id = mara.act(json!({ "do": "addAccount", "name": "Haushalt", "balance": 70000, "shared": [owner.id().await] })).await;
    owner.agree().await;
    let sees = async |who: &Client| who.state().await["accounts"].to_string().contains("Haushalt");
    assert_eq!((sees(&owner).await, sees(&kim).await), (true, false));

    let booking = owner.act(json!({ "do": "addBooking", "account": id, "name": "Bäcker", "amount": -500 })).await;
    mara.act(json!({ "do": "patchBooking", "id": booking, "note": "Brot" })).await;
    for command in [
        json!({ "do": "patchAccount", "id": id, "archived": true }),
        json!({ "do": "deleteAccount", "id": id }),
        json!({ "do": "share", "account": id, "with": ["1", "3"] }),
    ] {
        assert_eq!(owner.refused(command).await, "holder_only");
    }

    let rev = owner.state().await["rev"].clone();
    mara.share("Haushalt", &[&kim]).await;
    assert_eq!((sees(&owner).await, sees(&kim).await), (false, true));
    let news = owner.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], news["bookings"].to_string().contains("Bäcker")), (&json!(true), false));
}

#[tokio::test]
async fn an_offered_account_shows_nothing_but_its_name_until_somebody_agrees() {
    let (owner, mara) = couple().await;
    let hidden = owner.booking("Juwelier Gold").await["id"].clone();
    let account = owner.account("Geheim").await["id"].clone();
    let goal = json!({ "name": "Ring", "art": "rad", "target": 100_000, "monthly": 0, "account": account });
    let contract = json!({ "name": "Juwelier Gold", "amount": 30_000, "day": 2, "from": "2026-12" });
    owner.act(json!({ "do": "putGoal", "goal": goal })).await;
    owner.act(json!({ "do": "putContract", "contract": contract })).await;
    let mut before = mara.state().await;
    owner.act(json!({ "do": "share", "account": account, "with": ["2"] })).await;

    let mut asked = mara.state().await;
    assert_eq!(asked["offers"], json!([{ "account": account, "name": "Geheim", "from": "1" }]));
    for state in [&mut before, &mut asked] {
        state["rev"].take();
        state["offers"].take();
    }
    assert_eq!(asked, before);
    assert_eq!(mara.refused(json!({ "do": "patchBooking", "id": hidden, "note": "?" })).await, "not_found");
    assert_eq!(mara.refused(json!({ "do": "addBooking", "account": account, "name": "Kiosk", "amount": -100 })).await, "not_found");
    let theirs = owner.account("Geheim").await;
    assert_eq!((&theirs["shared"], &theirs["asked"]), (&json!([]), &json!(["2"])));

    let rev = mara.state().await["rev"].clone();
    mara.act(json!({ "do": "answerOffer", "account": account, "agree": true })).await;
    let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], &news["offers"]), (&json!(true), &json!([])));
    assert!(news["bookings"].to_string().contains("Juwelier Gold") && news["goals"].to_string().contains("Ring"));
    let theirs = owner.account("Geheim").await;
    assert_eq!((&theirs["shared"], &theirs["asked"]), (&json!(["2"]), &Value::Null));
}

#[tokio::test]
async fn whoever_declines_an_account_is_only_asked_again_on_purpose() {
    let (owner, mara) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    let account = owner.account("Geheim").await["id"].clone();
    let share = |with: Value| json!({ "do": "share", "account": account, "with": with });
    owner.act(share(json!(["2"]))).await;
    mara.act(json!({ "do": "answerOffer", "account": account, "agree": false })).await;
    let state = mara.state().await;
    assert_eq!((&state["offers"], state["accounts"].as_array().unwrap().len()), (&json!([]), 1));

    owner.act(share(json!(["3"]))).await;
    let theirs = owner.account("Geheim").await;
    assert_eq!((&theirs["shared"], &theirs["asked"], &theirs["declined"]), (&json!([]), &json!(["3"]), &json!(["2"])));
    assert_eq!(mara.state().await["offers"], json!([]));
    kim.agree().await;
    assert_eq!(kim.account("Geheim").await["declined"], Value::Null);

    owner.act(share(json!(["2", "3"]))).await;
    assert_eq!(mara.state().await["offers"][0]["name"], "Geheim");
    assert_eq!(owner.account("Geheim").await["shared"], json!(["3"]));
}

#[tokio::test]
async fn an_offer_that_was_taken_back_cannot_be_accepted() {
    let (owner, mara) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    let account = owner.account("Geheim").await["id"].clone();
    let yes = json!({ "do": "answerOffer", "account": account, "agree": true });
    owner.act(json!({ "do": "share", "account": account, "with": ["2"] })).await;
    assert_eq!(kim.refused(yes.clone()).await, "not_found");
    owner.act(json!({ "do": "share", "account": account, "with": [] })).await;
    assert_eq!(mara.state().await["offers"], json!([]));
    assert_eq!(mara.refused(yes).await, "not_found");
}

#[tokio::test]
async fn somebody_invited_is_asked_about_the_accounts_that_come_with_it() {
    let (owner, _) = couple().await;
    let link = owner.act(json!({ "do": "invite", "name": "Kim", "sees": [owner.account("Geheim").await["id"]] })).await;
    let kim = owner.join(&link["code"], "kim mag die berge").await;
    let state = kim.state().await;
    assert_eq!((&state["accounts"], &state["offers"][0]["name"]), (&json!([]), &json!("Geheim")));
    assert!(!state.to_string().contains("Juwelier"));
}

#[tokio::test]
async fn nobody_is_flooded_with_offers() {
    let (owner, mara) = couple().await;
    let offer = |i: i32| json!({ "do": "addAccount", "name": format!("Konto {i}"), "shared": ["2"] });
    owner.act(json!({ "do": "all", "commands": (1..=50).map(offer).collect::<Vec<_>>() })).await;
    assert_eq!(owner.refused(offer(51)).await, "too_many");
    mara.agree().await;
    owner.act(offer(51)).await;
}

#[tokio::test]
async fn sharing_with_somebody_who_is_not_there_is_refused() {
    let (owner, _) = couple().await;
    let share = |with: Value| json!({ "do": "share", "account": "1", "with": with });
    assert_eq!(owner.refused(share(json!(["9"]))).await, "not_found");
    assert_eq!(owner.refused(share(json!(["1"]))).await, "not_found");
}

#[tokio::test]
async fn what_somebody_taken_out_has_held_goes_with_them() {
    let (owner, mara) = couple().await;
    mara.act(json!({ "do": "addAccount", "name": "Haushalt", "shared": ["1"] })).await;
    owner.agree().await;
    mara.import("Haushalt", &["03.12.2026;Blumenladen;-5,00"]).await;
    let contract = |name: &str| json!({ "do": "putContract", "contract": { "name": name, "amount": 1000, "day": 1, "from": "2026-12" } });
    mara.act(contract("Kino am Ring")).await;
    mara.act(contract("Chor")).await;
    let rev = owner.state().await["rev"].clone();
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;

    let news = owner.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!(news["full"], true);
    let text = news.to_string();
    assert!(!text.contains("Haushalt") && !text.contains("Blumenladen") && !text.contains("Chor"), "{text}");
    assert_eq!((&news["contracts"][0]["name"], &news["bookings"].as_array().unwrap().len()), (&json!("Kino am Ring"), &2));
    let left: i64 = owner.app.db().query_row("SELECT count(*) FROM contract", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 1);
}

#[tokio::test]
async fn limits_and_declined_contracts_are_everybodys_own() {
    let (owner, mara) = couple().await;
    owner.act(json!({ "do": "limit", "category": "Freizeit", "limit": 20000 })).await;
    mara.act(json!({ "do": "limit", "category": "Freizeit", "limit": 5000 })).await;
    let limit = async |who: &Client| named(&who.state().await["categories"], "Freizeit")["limit"].clone();
    assert_eq!((limit(&owner).await, limit(&mara).await), (json!(20000), json!(5000)));

    let mut category = named(&mara.state().await["categories"], "Freizeit");
    category["limit"] = json!(6000);
    category["subs"][0]["was"] = json!("Kino");
    mara.act(json!({ "do": "putCategory", "was": "Freizeit", "category": category })).await;
    assert_eq!((limit(&owner).await, limit(&mara).await), (json!(20000), json!(6000)));

    owner.import("Giro", &["01.10.2026;Musikschule;-55,00", "01.11.2026;Musikschule;-55,00", "01.12.2026;Musikschule;-55,00"]).await;
    mara.act(json!({ "do": "declineCandidate", "name": "Musikschule" })).await;
    assert_eq!(mara.state().await["candidates"], json!([]));
    assert_eq!(owner.state().await["candidates"][0]["name"], "Musikschule");
}

#[tokio::test]
async fn a_contract_of_somebody_else_learns_nothing_from_an_account_they_do_not_see() {
    let (owner, mara) = couple().await;
    let club = |amount: i64| json!({ "do": "putContract", "contract": { "name": "Testclub", "amount": amount, "day": 28, "from": "2026-12" } });
    owner.act(club(3000)).await;
    let own = mara.act(json!({ "do": "addAccount", "name": "Eigenes" })).await;
    mara.act(json!({ "do": "addBooking", "account": own, "name": "Testclub", "amount": -3300 })).await;
    assert_eq!(named(&owner.state().await["contracts"], "Testclub")["amount"], 3000);
    assert_eq!((mara.booking("Testclub").await["contract"].clone(), mara.state().await["contracts"].clone()), (Value::Null, json!([])));
}

const IBAN: &str = "DE02120300000000202051";

fn statement(iban: &str, name: &str, other: &str) -> Vec<u8> {
    format!("Buchungstag;Name;Betrag;IBAN;Auftragskonto\n20.12.2026;{name};-5,00;{other};{iban}\n").into_bytes()
}

#[tokio::test]
async fn a_statement_only_goes_into_a_shared_account_that_was_chosen() {
    let (owner, mara) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    kim.file("name=Beute", &statement(IBAN, "Kiosk", "")).await;
    kim.share("Beute", &[&owner, &mara]).await;
    let shared = owner.account("Beute").await["id"].as_str().unwrap().to_owned();
    let look = async |query: &str| {
        let (_, answer) = owner.raw("POST", &format!("/import/look?{query}"), statement(IBAN, "Praxis", "")).await;
        serde_json::from_slice::<Value>(&answer).unwrap()["account"].clone()
    };
    assert_eq!((look("").await, look(&format!("account={shared}")).await), (Value::Null, json!(shared)));

    let own = owner.account("Geheim").await["id"].as_str().unwrap().to_owned();
    assert_eq!(owner.file(&format!("account={own}"), &statement(IBAN, "Praxis", "")).await["account"], json!(own));
    let new = mara.file("name=Beute", &statement(IBAN, "Zahnarzt", "")).await["account"].clone();
    assert_ne!(new, json!(shared));
    let seen = kim.state().await.to_string();
    assert!(!seen.contains("Praxis") && !seen.contains("Zahnarzt"));

    assert_eq!(owner.file(&format!("account={shared}"), &statement(IBAN, "Hausarzt", "")).await["account"], json!(shared));
    assert_eq!(kim.booking("Hausarzt").await["account"], json!(shared));
}

#[tokio::test]
async fn a_payment_to_an_account_that_somebody_shares_is_no_transfer() {
    let (owner, _) = couple().await;
    let kim = owner.invites("Kim", &[]).await;
    let (own, landlord) = (owner.account("Geheim").await["id"].clone(), "DE89370400440532013000");
    let query = format!("account={}", own.as_str().unwrap());
    owner.file(&query, &statement(IBAN, "Vermieter", landlord)).await;
    kim.file("name=Falle", &statement(landlord, "Kiosk", "")).await;
    kim.share("Falle", &[&owner]).await;
    owner.file(&query, &statement(IBAN, "Anderes", landlord)).await;
    assert_eq!((&owner.booking("Vermieter").await["route"], &owner.booking("Anderes").await["route"]), (&Value::Null, &Value::Null));

    owner.share("Geheim", &[&kim]).await;
    owner.file(&query, &statement(IBAN, "Haushaltsgeld", landlord)).await;
    assert_eq!(owner.booking("Haushaltsgeld").await["route"], json!([own, owner.account("Falle").await["id"]]));
}

const JOINT: &str = "DE89370400440532013000";

/// The owner has paid from an account of their own, the first number, onto the
/// one that Mara holds and shares, the second.
async fn household() -> (Client, Client, Value, Value) {
    let (owner, mara) = couple().await;
    mara.file("name=Haushalt", &statement(JOINT, "Kiosk", "")).await;
    mara.share("Haushalt", &[&owner]).await;
    let (own, joint) = (owner.account("Geheim").await["id"].clone(), owner.account("Haushalt").await["id"].clone());
    pays(&owner, &own, "Haushaltsgeld").await;
    (owner, mara, own, joint)
}

/// Reads in a payment from this account onto the joint one.
async fn pays(client: &Client, account: &Value, name: &str) {
    client.file(&format!("account={}", account.as_str().unwrap()), &statement(IBAN, name, JOINT)).await;
}

fn crossing(account: &Value, other: &Value, moves: bool) -> Value {
    json!({ "do": "crossing", "account": account, "other": other, "moves": moves })
}

#[tokio::test]
async fn payments_onto_a_shared_account_are_asked_about_once() {
    let (owner, mara, own, joint) = household().await;
    pays(&owner, &own, "Urlaubskasse").await;
    let asked = owner.state().await["crossings"].clone();
    assert_eq!((&asked[0]["account"], &asked[0]["other"], &asked[0]["moves"], asked.as_array().unwrap().len()), (&own, &joint, &Value::Null, 1));
    assert_eq!(asked[0]["bookings"], json!([owner.booking("Haushaltsgeld").await["id"], owner.booking("Urlaubskasse").await["id"]]));
    assert_eq!(mara.state().await["crossings"], json!([]));

    let hers = mara.booking("Kiosk").await;
    owner.act(crossing(&own, &joint, true)).await;
    pays(&owner, &own, "Waschmaschine").await;
    for name in ["Haushaltsgeld", "Urlaubskasse", "Waschmaschine"] {
        let booking = owner.booking(name).await;
        assert_eq!((&booking["route"], &booking["category"], &booking["aside"]), (&json!([own, joint]), &json!("Umbuchung"), &json!(true)), "{name}");
    }
    let known = owner.state().await["crossings"].clone();
    assert_eq!((&known[0]["moves"], known[0]["bookings"].as_array().unwrap().len()), (&json!(true), 3));
    let seen = mara.state().await;
    assert_eq!(named(&seen["bookings"], "Kiosk"), hers);
    assert!(!seen.to_string().contains("Haushaltsgeld"));
}

#[tokio::test]
async fn a_no_to_a_payment_onto_a_shared_account_is_kept_until_it_is_changed() {
    let (owner, mara, own, joint) = household().await;
    let id = owner.booking("Haushaltsgeld").await["id"].clone();
    owner.act(json!({ "do": "sort", "id": id, "place": { "category": "Freizeit" }, "always": false })).await;
    owner.act(crossing(&own, &joint, false)).await;
    assert_eq!(owner.state().await["crossings"], json!([{ "account": own, "other": joint, "moves": false, "bookings": [id] }]));

    // Once both see the account of the other, their payments are tied unasked.
    owner.share("Geheim", &[&mara]).await;
    pays(&owner, &own, "Urlaubskasse").await;
    assert_eq!((&owner.booking("Haushaltsgeld").await["route"], &owner.booking("Urlaubskasse").await["route"]), (&Value::Null, &Value::Null));

    owner.act(crossing(&own, &joint, true)).await;
    assert_eq!(owner.booking("Haushaltsgeld").await["route"], json!([own, joint]));
    owner.act(crossing(&own, &joint, false)).await;
    let booking = owner.booking("Haushaltsgeld").await;
    assert_eq!((&booking["route"], &booking["category"], &booking["aside"]), (&Value::Null, &json!("Freizeit"), &Value::Null));
}

#[tokio::test]
async fn only_whoever_holds_the_account_says_what_its_payments_are() {
    let (owner, mara, own, joint) = household().await;
    let giro = owner.account("Giro").await["id"].clone();
    assert_eq!(mara.refused(crossing(&own, &joint, true)).await, "not_found");
    assert_eq!(mara.refused(crossing(&giro, &joint, true)).await, "holder_only");
    assert_eq!(owner.refused(crossing(&joint, &own, true)).await, "holder_only");
    assert_eq!(owner.refused(crossing(&giro, &joint, true)).await, "not_found");
    assert_eq!(owner.refused(crossing(&own, &giro, true)).await, "not_found");
    mara.share("Haushalt", &[]).await;
    assert_eq!(owner.state().await["crossings"], json!([]));
    assert_eq!(owner.refused(crossing(&own, &joint, true)).await, "not_found");
}

#[tokio::test]
async fn a_move_finds_accounts_by_name_only_among_ones_own() {
    let (owner, mara) = couple().await;
    let shared = mara.act(json!({ "do": "addAccount", "name": "Tagesgeld", "shared": [owner.id().await] })).await;
    owner.agree().await;
    let file = "Tag;Name;Betrag;Konto\n30.11.2026;Praxis;-10,00;Tagesgeld\n".as_bytes();
    let (_, seen) = owner.upload("/move-in/look?from=tabelle", &[], file).await;
    assert_eq!(seen["accounts"][0]["account"], Value::Null);
    owner.upload("/move-in?from=tabelle", &[], file).await;
    assert_ne!(owner.booking("Praxis").await["account"], shared);
    assert!(!mara.state().await.to_string().contains("Praxis"));
}

#[tokio::test]
async fn an_archived_account_stays_there_when_somebody_else_adds_to_it() {
    let (owner, mara) = couple().await;
    let id = owner.act(json!({ "do": "addAccount", "name": "Haushalt", "shared": [mara.id().await] })).await;
    mara.agree().await;
    owner.act(json!({ "do": "patchAccount", "id": id, "archived": true })).await;
    mara.file(&format!("account={}", id.as_str().unwrap()), &statement(IBAN, "Kiosk", "")).await;
    assert_eq!((owner.booking("Kiosk").await["account"].clone(), owner.account("Haushalt").await["archived"].clone()), (id, json!(true)));
}

#[tokio::test]
async fn a_booking_of_the_bank_never_becomes_a_correction() {
    let (owner, mara) = couple().await;
    let id = owner.booking("Kino am Ring").await["id"].clone();
    assert_eq!(mara.refused(json!({ "do": "patchBooking", "id": id, "fix": true })).await, "command_unknown");
    assert_eq!(owner.booking("Kino am Ring").await["fix"], Value::Null);
}

#[tokio::test]
async fn a_loan_lets_go_of_a_contract_that_is_no_longer_seen() {
    let (owner, mara) = couple().await;
    let club = json!({ "name": "Kino am Ring", "amount": 1000, "day": 1, "from": "2026-12" });
    let loan = json!({ "name": "Kino am Ring", "art": "auto", "sum": 90000, "rate": 0.0, "pay": 1000, "from": "2026-12", "extras": [] });
    let now = json!({ "pay": 1000, "end": "2029-02" });
    for last in [json!({ "do": "deleteLoan" }), json!({ "do": "putLoan", "now": null }), json!({ "do": "putLoan", "now": { "pay": 7777, "end": "2030-01" } })] {
        owner.share("Giro", &[&mara]).await;
        owner.act(json!({ "do": "putContract", "contract": club })).await;
        let id = mara.act(json!({ "do": "putLoan", "loan": loan, "now": now })).await;
        owner.share("Giro", &[]).await;
        let before = owner.state().await["contracts"].clone();
        assert_eq!(before.as_array().unwrap().len(), 1);

        let mut last = last;
        (last["id"], last["loan"]) = (id.clone(), loan.clone());
        last["loan"]["id"] = id.clone();
        mara.act(last).await;
        assert_eq!(owner.state().await["contracts"], before);
        owner.act(json!({ "do": "deleteContract", "name": "Kino am Ring" })).await;
        if !mara.state().await["loans"].as_array().unwrap().is_empty() {
            mara.act(json!({ "do": "deleteLoan", "id": id })).await;
        }
    }
}

#[tokio::test]
async fn a_collection_with_bookings_that_somebody_cannot_see_is_only_changed_by_whoever_made_it() {
    let (owner, mara) = couple().await;
    let project = json!({ "name": "Ausflug", "art": "reisen", "from": "2026-12-01", "to": "2026-12-31", "budget": null });
    let id = owner.act(json!({ "do": "putProject", "project": project })).await["id"].clone();
    for name in ["Kino am Ring", "Juwelier Gold"] {
        owner.act(json!({ "do": "patchBooking", "id": owner.booking(name).await["id"], "project": id })).await;
    }
    let delete = json!({ "do": "deleteProject", "id": id });
    assert_eq!(mara.refused(delete.clone()).await, "project_hidden");
    let mut renamed = mara.state().await["projects"][0].clone();
    assert_eq!(renamed["theirs"], true);
    renamed["name"] = json!("Reise");
    let rename = json!({ "do": "putProject", "project": renamed });
    assert_eq!(mara.refused(rename.clone()).await, "project_hidden");
    assert_eq!(owner.booking("Juwelier Gold").await["project"], id);

    owner.act(json!({ "do": "patchBooking", "id": owner.booking("Juwelier Gold").await["id"], "project": "" })).await;
    mara.act(rename).await;
    let theirs = owner.state().await["projects"][0].clone();
    assert_eq!((&theirs["name"], &theirs["theirs"]), (&json!("Reise"), &Value::Null));
    mara.act(delete).await;
    assert_eq!(owner.state().await["projects"], json!([]));
}

#[tokio::test]
async fn a_category_others_have_a_limit_or_a_tax_mark_on_is_the_owners_to_delete() {
    let (owner, mara) = couple().await;
    let delete = json!({ "do": "deleteCategory", "name": "Wohnen", "to": null });
    let mark = |limit: Value, tax: bool| {
        let subs = json!([{ "name": "Miete", "was": "Miete", "tax": tax }]);
        json!({ "do": "putCategory", "was": "Wohnen", "category": { "name": "Wohnen", "hue": 1, "limit": limit, "subs": subs } })
    };
    for (limit, tax) in [(json!(50000), false), (Value::Null, true)] {
        owner.act(mark(limit, tax)).await;
        assert_eq!(mara.refused(delete.clone()).await, "owner_only");
    }
    owner.act(mark(Value::Null, false)).await;
    mara.act(json!({ "do": "limit", "category": "Wohnen", "limit": 100 })).await;
    mara.act(delete).await;
}

#[tokio::test]
async fn sorting_a_name_in_does_not_tell_of_a_hidden_rule() {
    let (owner, mara) = couple().await;
    let hit = |name: &str| json!({ "do": "sortIn", "hits": [{ "name": name, "category": "Lebensmittel" }] });
    mara.act(hit("Juwelier")).await;
    assert_eq!(mara.state().await["rules"], json!([]));
    owner.act(hit("Juwelier")).await;
    assert_eq!(owner.state().await["rules"][0]["category"], "Lebensmittel");
}

fn feed(name: &str, account: &Value) -> Value {
    json!({ "key": format!("{name}|{}", account.as_str().unwrap()), "amount": 1000 })
}

fn goal(account: &Value, feeds: Value) -> Value {
    json!({ "do": "putGoal", "goal": { "name": "Rad", "art": "fahrrad", "target": 90000, "monthly": 1000, "account": account, "feeds": feeds } })
}

#[tokio::test]
async fn a_goal_stops_growing_with_an_account_that_is_no_longer_shared() {
    let (owner, mara) = couple().await;
    let giro = owner.account("Giro").await["id"].clone();
    let own = mara.act(json!({ "do": "addAccount", "name": "Eigenes", "shared": ["1"] })).await;
    owner.agree().await;
    mara.act(goal(&own, json!([feed("Kino am Ring", &giro)]))).await;
    owner.import("Giro", &["10.12.2026;Kino am Ring;-10,00"]).await;
    assert_eq!(mara.state().await["goals"][0]["saved"], 1000);

    owner.share("Giro", &[]).await;
    owner.import("Giro", &["20.12.2026;Kino am Ring;-10,00"]).await;
    let kept = mara.state().await["goals"][0].clone();
    assert_eq!((&kept["saved"], &kept["monthly"], &kept["feeds"]), (&json!(1000), &json!(0), &Value::Null));
}

#[tokio::test]
async fn a_goal_is_not_fed_by_an_account_that_is_yet_to_come() {
    let (owner, mara) = couple().await;
    let own = mara.act(json!({ "do": "addAccount", "name": "Eigenes" })).await;
    let next = json!((own.as_str().unwrap().parse::<i64>().unwrap() + 1).to_string());
    mara.act(goal(&own, json!([feed("Praxis", &next)]))).await;
    assert_eq!(owner.act(json!({ "do": "addAccount", "name": "Neu" })).await, next);
    owner.import("Neu", &["20.12.2026;Praxis;-10,00"]).await;
    let kept = mara.state().await["goals"][0].clone();
    assert_eq!((&kept["saved"], &kept["feeds"]), (&json!(0), &Value::Null));
}

#[tokio::test]
async fn a_goal_that_is_full_does_not_stop_the_booking_that_feeds_it() {
    let (owner, mara) = couple().await;
    let giro = owner.account("Giro").await["id"].clone();
    let own = mara.act(json!({ "do": "addAccount", "name": "Eigenes" })).await;
    let id = mara.act(goal(&own, json!([feed("Kino am Ring", &giro)]))).await;
    let most = 10_000_000_000_000_i64;
    mara.act(json!({ "do": "payIn", "id": id, "amount": most })).await;
    owner.import("Giro", &["20.12.2026;Kino am Ring;-10,00"]).await;
    assert_eq!(mara.state().await["goals"][0]["saved"], most);
}

#[tokio::test]
async fn a_goal_that_goes_to_somebody_else_leaves_its_hidden_feeds_behind() {
    let (owner, mara) = couple().await;
    let (giro, hidden) = (owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone());
    let own = mara.act(json!({ "do": "addAccount", "name": "Eigenes" })).await;
    mara.share("Eigenes", &[&owner]).await;
    owner.act(goal(&giro, json!([feed("Juwelier Gold", &hidden)]))).await;
    owner.act(json!({ "do": "deleteAccount", "id": hidden })).await;
    let mut moved = owner.state().await["goals"][0].clone();
    moved["account"] = own;
    owner.act(json!({ "do": "putGoal", "goal": moved })).await;
    let text = mara.state().await["goals"].to_string();
    assert!(text.contains("Rad") && !text.contains("Juwelier"), "{text}");
}
