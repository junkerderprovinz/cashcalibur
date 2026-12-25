mod common;

use axum::http::StatusCode;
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
    let mara = c.accept(&link, "mara mag meer").await;
    assert_eq!(c.send("POST", "/invitation", json!({ "code": link, "password": "zweites mal" })).await.1, json!({ "error": "invitation_gone" }));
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
    assert_eq!(mara.refused(json!({ "do": "deleteAccount", "id": owner.account("Giro").await["id"] })).await, "owner_only");
    let (_, table) = mara.raw("GET", "/export.csv", vec![]).await;
    assert!(!String::from_utf8(table).unwrap().contains("uwelier"));
}

#[tokio::test]
async fn an_account_added_to_the_shared_ones_brings_its_past_along() {
    let (owner, mara) = couple().await;
    let rev = mara.state().await["rev"].clone();
    let ids = [owner.account("Giro").await["id"].clone(), owner.account("Geheim").await["id"].clone()];
    owner.act(json!({ "do": "sees", "sees": ids })).await;
    let news = mara.ok("GET", &format!("/state?since={rev}"), Value::Null).await;
    assert_eq!((&news["full"], news["bookings"].as_array().unwrap().len()), (&json!(true), 2));
}

#[tokio::test]
async fn a_person_taken_out_has_no_access_any_more() {
    let (owner, mara) = couple().await;
    assert_eq!(owner.state().await["partner"]["name"], "Mara");
    owner.act(json!({ "do": "dropPartner" })).await;
    assert_eq!(mara.send("GET", "/state", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(owner.guest().barred("POST", "login", json!({ "password": "mara mag meer" })).await, (401, "wrongPassword".into()));
}

#[tokio::test]
async fn whoever_is_invited_next_is_somebody_else() {
    let (owner, mara) = couple().await;
    let before = mara.state().await["person"]["id"].clone();
    owner.act(json!({ "do": "dropPartner" })).await;
    let code = owner.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await;
    assert_ne!(owner.accept(&code, "kim mag berge").await.state().await["person"]["id"], before);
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
async fn without_a_password_the_app_only_answers_to_names_of_the_home_network() {
    let c = Client::new().await;
    let ask = async |c: &Client, host: &str| {
        let (status, _, body) = c.asking("GET", "/state", &[("host", host)], vec![]).await;
        (status, serde_json::from_slice::<Value>(&body).unwrap()["error"].clone())
    };
    for host in ["192.168.1.5:4480", "[fd00::1]:4480", "localhost:4480", "tower:4480", "Tower.local", "nas.fritz.box"] {
        assert_eq!(ask(&c, host).await.0, StatusCode::OK, "{host}");
    }
    let elsewhere = (StatusCode::UNPROCESSABLE_ENTITY, json!("host_unknown"));
    for host in ["evil.example", "192.168.1.5.evil.example:4480", "local.evil.example"] {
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
    let code = owner.act(json!({ "do": "inviteAgain" })).await;
    mara.state().await;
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

    let mut same = named(&mara.state().await["contracts"], "Musikschule");
    same["remind"] = json!(true);
    mara.act(json!({ "do": "putContract", "was": "Musikschule", "contract": same })).await;
    assert_eq!(price(&owner).await.0, 6000, "saving what one was shown changes no price");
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
    owner.import("Giro", &["18.12.2026;Fitnessstudio;-30,00"]).await;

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
    for who in [&owner, &mara] {
        let debits = who.state().await["loans"][0]["debits"].clone();
        assert_eq!((debits.as_array().unwrap().len(), &debits[0]["name"]), (1, &json!("Nordkredit Bank")));
    }
    let loan = owner.state().await["loans"][0].clone();
    let hidden = json!({ "do": "putLoan", "loan": loan, "now": now, "debit": { "name": "Goldkredit", "amount": 17210 } });
    assert_eq!(owner.refused(hidden).await, "not_found");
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
    let named_alike = async |who: &Client| {
        let state = who.state().await;
        let name = state["loans"][0]["name"].clone();
        (named(&state["contracts"], name.as_str().unwrap())["until"].clone(), name)
    };
    assert_eq!(named_alike(&mara).await, (json!("2027-10"), json!("Autokredit")));
    assert_eq!(named_alike(&owner).await, (json!("2027-10"), json!("Autokredit 2")));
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
    owner.act(json!({ "do": "sees", "sees": [giro, cash] })).await;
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
async fn a_hidden_rule_stays_the_owners() {
    let (owner, mara) = couple().await;
    owner.act(json!({ "do": "putRule", "words": ["Zahnarzt"], "place": { "category": "Wohnen", "sub": "Miete" }, "old": false })).await;
    let before = owner.state().await["rules"].clone();
    let rule = |word: &str| json!({ "do": "putRule", "words": [word], "place": { "category": "Lebensmittel" }, "old": true });
    assert_eq!(mara.refused(rule("juwelier")).await, "rule_taken");
    assert_eq!(mara.refused(json!({ "do": "deleteCategory", "name": "Wohnen", "to": null })).await, "owner_only");
    assert_eq!(owner.state().await["rules"], before);

    owner.act(json!({ "do": "putRule", "words": ["Kino am Ring"], "place": { "category": "Freizeit" }, "old": false })).await;
    mara.act(rule("Kino am Ring")).await;
    assert_eq!(named(&owner.state().await["rules"], "Kino am Ring")["category"], "Lebensmittel");
}
