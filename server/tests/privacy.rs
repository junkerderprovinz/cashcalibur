//! Three people with one server. Whatever somebody has not shared leaves it
//! towards nobody else, and cannot be changed by them either.

mod common;

use axum::http::StatusCode;
use common::{Client, News};
use serde_json::{Value, json};

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";

/// Everything here has the name of its person in it, and the bookings a sum of
/// their own.
async fn fill(who: &Client, name: &str, cents: i64) {
    let account = who.act(json!({ "do": "addAccount", "name": format!("Schatulle {name}"), "balance": 900_000 })).await;
    let id = account.as_str().unwrap();
    let sum = format!("{},{:02}", cents / 100, cents % 100);
    let lines = ["05.10.2026", "05.11.2026", "05.12.2026"].map(|day| format!("{day};Juwelier {name};-{sum}"));
    who.import(&format!("Schatulle {name}"), &lines.each_ref().map(String::as_str)).await;
    let booking = who.booking(&format!("Juwelier {name}")).await["id"].clone();
    who.act(json!({ "do": "patchBooking", "id": booking, "note": format!("Notiz {name}") })).await;
    who.raw("PUT", &format!("/bookings/{}/receipt", booking.as_str().unwrap()), PHOTO.to_vec()).await;
    let contract = json!({ "name": format!("Juwelier {name}"), "amount": cents, "day": 5, "category": "Freizeit", "from": "2026-10" });
    let goal = json!({ "name": format!("Ziel {name}"), "art": "rad", "target": 100_000, "monthly": 1000, "account": id });
    let loan = json!({ "name": format!("Kredit {name}"), "art": "kredit", "sum": 500_000, "rate": 3.0, "pay": 20_000, "from": "2026-01", "extras": [] });
    let project = json!({ "name": format!("Reise {name}"), "art": "reisen", "from": "2026-10-01", "to": "2026-10-31", "budget": null });
    for command in [
        json!({ "do": "putContract", "contract": contract }),
        json!({ "do": "putGoal", "goal": goal }),
        json!({ "do": "putLoan", "loan": loan, "now": null, "debit": null }),
        json!({ "do": "putProject", "project": project }),
        json!({ "do": "putRule", "words": [format!("Goldrand {name}")], "place": { "category": "Freizeit" }, "old": false }),
        json!({ "do": "prefs", "patch": { "me": { "name": format!("Adresse {name}"), "street": "", "town": "" } } }),
    ] {
        who.act(command).await;
    }
}

async fn three() -> [Client; 3] {
    let c = Client::on_disk().begun().await;
    fill(&c, "Lina", 12_347).await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    let kim = owner.invites("Kim", &[]).await;
    fill(&mara, "Mara", 23_459).await;
    fill(&kim, "Kim", 34_561).await;
    [owner, mara, kim]
}

const NAMES: [&str; 3] = ["Lina", "Mara", "Kim"];
const SUMS: [&str; 3] = ["12347", "23459", "34561"];

/// Everything this person can fetch, as text.
async fn all_of(who: &Client) -> String {
    let mut all = String::new();
    for path in ["/state", "/state?since=0", "/state?since=1", "/state?since=12", "/export.csv", "/version", "/enable", "/fints", "/push"] {
        all += &String::from_utf8_lossy(&who.raw("GET", path, vec![]).await.1);
    }
    let table = b"Datum;Name;Betrag\n05.12.2026;Juwelier Lina;-123,47\n05.12.2026;Juwelier Mara;-234,59\n05.12.2026;Juwelier Kim;-345,61\n";
    let looked = who.raw("POST", "/import/look", table.to_vec()).await.1;
    // The file is their own, so only what the server adds to it counts.
    all + &serde_json::from_slice::<Value>(&looked).unwrap()["account"].to_string()
}

#[tokio::test]
async fn nobody_gets_to_see_what_somebody_else_has_not_shared() {
    let people = three().await;
    for (me, who) in people.iter().enumerate() {
        let all = all_of(who).await;
        assert!(all.contains(&format!("Schatulle {}", NAMES[me])) && all.contains(SUMS[me]), "{all}");
        for other in (0..3).filter(|o| *o != me) {
            for word in ["Schatulle", "Juwelier", "Notiz", "Ziel", "Kredit", "Reise", "Goldrand", "Adresse"] {
                assert!(!all.contains(&format!("{word} {}", NAMES[other])), "{} sees {word} {}", NAMES[me], NAMES[other]);
            }
            assert!(!all.contains(SUMS[other]), "{} sees a sum of {}", NAMES[me], NAMES[other]);
            assert!(!all.contains(&format!("{},{}", &SUMS[other][..3], &SUMS[other][3..])), "{} exports a sum of {}", NAMES[me], NAMES[other]);
        }
    }
}

#[tokio::test]
async fn what_is_hidden_is_refused_like_what_does_not_exist() {
    let [owner, mara, kim] = three().await;
    for (who, other, name) in [(&owner, &mara, "Mara"), (&mara, &owner, "Lina"), (&kim, &mara, "Mara")] {
        let theirs = other.state().await;
        let id = |list: &str| theirs[list].as_array().unwrap().iter().find(|x| x["name"].as_str().unwrap().contains(name)).unwrap()["id"].clone();
        let (account, booking) = (id("accounts"), id("bookings"));
        let own = json!(who.act(json!({ "do": "addAccount", "name": "Bargeld", "balance": 5000 })).await);
        let bought = who.act(json!({ "do": "addBooking", "account": own, "name": "Kiosk", "amount": -500 })).await;
        let put = |kind: &str, list: &str| {
            let mut thing = theirs[list].as_array().unwrap().iter().find(|x| x["name"].as_str().unwrap().contains(name)).unwrap().clone();
            thing["name"] = json!("Meins");
            json!({ "do": kind, kind[3..].to_lowercase(): thing, "now": null, "debit": null })
        };
        for (command, missing) in [
            (json!({ "do": "patchAccount", "id": account, "name": "Meins" }), "id"),
            (json!({ "do": "deleteAccount", "id": account }), "id"),
            (json!({ "do": "joinAccount", "id": account, "with": own }), "id"),
            (json!({ "do": "joinAccount", "id": own, "with": account }), "with"),
            (json!({ "do": "balance", "account": account, "balance": 1 }), "account"),
            (json!({ "do": "share", "account": account, "with": [] }), "account"),
            (json!({ "do": "addBooking", "account": account, "name": "Kiosk", "amount": -500 }), "account"),
            (json!({ "do": "editBooking", "id": bought, "account": account, "name": "Kiosk", "amount": 500, "day": "2026-12-01" }), "account"),
            (json!({ "do": "patchBooking", "id": booking, "note": "Hallo" }), "id"),
            (json!({ "do": "patchBooking", "id": booking, "guarantee": "2028-12-01" }), "id"),
            (json!({ "do": "patchBooking", "id": booking, "tax": true }), "id"),
            (json!({ "do": "editBooking", "id": booking, "account": own, "name": "Kiosk", "amount": 500, "day": "2026-12-01" }), "id"),
            (json!({ "do": "deleteBooking", "id": booking }), "id"),
            (json!({ "do": "sort", "id": booking, "place": { "category": "Freizeit" }, "always": false }), "id"),
            (json!({ "do": "split", "id": booking, "parts": [{ "category": "Freizeit", "amount": 100 }] }), "id"),
            (json!({ "do": "join", "id": booking }), "id"),
            (json!({ "do": "linkRefund", "id": booking, "to": bought }), "id"),
            (json!({ "do": "linkRefund", "id": bought, "to": booking }), "to"),
            (json!({ "do": "unlinkRefund", "id": booking }), "id"),
            (json!({ "do": "payIn", "id": id("goals"), "amount": 100 }), "id"),
            (json!({ "do": "deleteGoal", "id": id("goals") }), "id"),
            (json!({ "do": "deleteLoan", "id": id("loans") }), "id"),
            (json!({ "do": "deleteProject", "id": id("projects") }), "id"),
        ] {
            let mut nowhere = command.clone();
            nowhere[missing] = json!("999999");
            assert_eq!(who.refused(command.clone()).await, who.refused(nowhere).await, "{command}");
        }
        for command in [put("putGoal", "goals"), put("putLoan", "loans"), put("putProject", "projects")] {
            assert_eq!(who.refused(command.clone()).await, "not_found", "{command}");
        }
        for (kind, thing) in [("deleteContract", format!("Juwelier {name}")), ("deleteRule", format!("Goldrand {name}"))] {
            assert_eq!(who.refused(json!({ "do": kind, "name": thing })).await, who.refused(json!({ "do": kind, "name": "Nirgends" })).await, "{kind}");
        }

        let (account, booking) = (account.as_str().unwrap(), booking.as_str().unwrap());
        let statement = b"Datum;Name;Betrag\n06.12.2026;Kiosk;-1,00\n".to_vec();
        assert_eq!(who.raw("POST", &format!("/import?account={account}"), statement).await.0, StatusCode::NOT_FOUND);
        let choices = json!({ "places": [], "accounts": [{ "name": "", "to": account }] }).to_string();
        let moved = who.upload("/move-in?from=tabelle", &[("choices", &choices)], b"Datum;Name;Betrag\n06.12.2026;Kiosk;-1,00\n").await;
        assert_eq!(moved.0, StatusCode::NOT_FOUND, "{}", moved.1);
        for (method, body) in [("GET", vec![]), ("PUT", PHOTO.to_vec()), ("DELETE", vec![])] {
            assert_eq!(who.raw(method, &format!("/bookings/{booking}/receipt"), body).await.0, StatusCode::NOT_FOUND, "{method}");
        }
        assert_eq!(other.state().await["accounts"], theirs["accounts"]);
        assert_eq!(other.state().await["bookings"], theirs["bookings"]);
    }
}

#[tokio::test]
async fn a_device_that_is_open_forgets_an_account_that_is_shared_no_more() {
    let [owner, mara, kim] = three().await;
    mara.share("Schatulle Mara", &[&owner, &kim]).await;
    let seen = owner.state().await;
    assert!(seen.to_string().contains("Juwelier Mara"));
    let mut news: News = owner.news().await;
    mara.share("Schatulle Mara", &[&kim]).await;
    assert!(news.next().await.is_some());
    let after = owner.ok("GET", &format!("/state?since={}", seen["rev"]), Value::Null).await;
    assert_eq!(after["full"], true);
    assert!(!after.to_string().contains("Juwelier Mara"), "{after}");
    assert!(all_of(&kim).await.contains("Juwelier Mara"));
}
