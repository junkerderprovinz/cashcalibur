mod common;

use std::time::Duration;

use coinrealm::log;
use common::{Client, Console, FORM, form};
use serde_json::{Value, json};

const OWNERS: &str = "correct horse battery";
const MARAS: &str = "mara mag meer und wald";

/// Part of the line that brings a reset code.
const CODE_LINE: &str = "is valid for 10 minutes";

fn no(status: u16, code: &str) -> (u16, String) {
    (status, code.to_owned())
}

/// An owner and an invited partner, both signed in.
async fn couple() -> (Client, Client) {
    let owner = Client::new().await.locked(OWNERS).await;
    let code = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let mara = owner.accept(&code, MARAS).await;
    (owner, mara)
}

/// Lets everybody's sign-in be this many minutes ago.
fn age(c: &Client, column: &str, minutes: i64) {
    let sql = format!("UPDATE session SET {column} = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)");
    c.app.db().execute(&sql, [format!("-{minutes} minutes")]).unwrap();
}

async fn log_in(c: &Client, password: &str) -> (u16, Value) {
    let (status, answer) = c.guest().send("POST", "/signin/v1/login", json!({ "password": password })).await;
    (status.as_u16(), answer)
}

#[tokio::test]
async fn the_page_learns_what_it_can_offer() {
    let c = Client::new().await;
    let offer =
        |open: bool, signed_in: bool| json!({ "open": open, "owner": true, "minPassword": 12, "signedIn": signed_in, "passkeys": false, "services": [] });
    assert_eq!(c.signin("GET", "options", Value::Null).await, offer(true, false));
    let owner = c.locked(OWNERS).await;
    assert_eq!(c.signin("GET", "options", Value::Null).await, offer(false, false));
    assert_eq!(owner.signin("GET", "options", Value::Null).await, offer(false, true));
}

#[tokio::test]
async fn ways_in_that_are_not_offered_are_empty_lists() {
    let owner = Client::new().await.locked(OWNERS).await;
    assert_eq!(owner.signin("GET", "me/tokens", Value::Null).await, json!({ "tokens": [] }));
    assert_eq!(owner.signin("GET", "methods/oidc", Value::Null).await, json!({ "services": [] }));
}

#[tokio::test]
async fn any_password_is_taken_and_a_short_one_with_a_hint() {
    let c = Client::new().await;
    assert_eq!(c.barred("PUT", "me/password", json!({ "next": "" })).await, no(400, "passwordMissing"));
    assert_eq!(c.barred("PUT", "me/password", json!({ "next": "ä".repeat(1025) })).await, no(400, "passwordLong"));
    let first = c.signin("PUT", "me/password", json!({ "next": "kurz" })).await;
    assert_eq!(first, json!({ "visitor": { "account": "1", "role": "admin", "via": "password" }, "short": true }));
    let long = "ä".repeat(1024);
    assert_eq!(c.signin("PUT", "me/password", json!({ "current": "kurz", "next": long })).await, json!({}));
    c.sign_in(&long).await.state().await;

    let code = c.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let guest = c.guest();
    assert_eq!(guest.send("POST", "/invitation", json!({ "code": code, "password": "" })).await.1, json!({ "error": "password_missing" }));
    assert_eq!(guest.send("POST", "/invitation", json!({ "code": code, "password": "a".repeat(1025) })).await.1, json!({ "error": "password_too_long" }));
    assert_eq!(guest.ok("POST", "/invitation", json!({ "code": code, "password": "meer" })).await, json!({ "short": true }));
    guest.state().await;
}

#[tokio::test]
async fn the_password_alone_tells_who_signs_in() {
    let (owner, _) = couple().await;
    let visitor = |answer: (u16, Value)| answer.1["visitor"].clone();
    assert_eq!(visitor(log_in(&owner, OWNERS).await), json!({ "account": "1", "role": "admin", "via": "password" }));
    assert_eq!(visitor(log_in(&owner, MARAS).await), json!({ "account": "2", "name": "Mara", "role": "partner", "via": "password" }));
    assert_eq!(log_in(&owner, "neither of them").await, (401, json!({ "error": "wrongPassword" })));
}

#[tokio::test]
async fn everybody_learns_who_they_are() {
    let c = Client::new().await;
    let open = json!({
        "role": "admin", "via": "open", "owner": false, "password": false, "twoFactor": false, "recoveryLeft": 0, "fresh": true, "askPassword": false
    });
    assert_eq!(c.signin("GET", "me", Value::Null).await, open);
    let (owner, mara) = couple().await;
    let me = owner.signin("GET", "me", Value::Null).await;
    assert_eq!(
        (&me["account"], &me["owner"], &me["password"], &me["fresh"], &me["askPassword"]),
        (&json!("1"), &json!(true), &json!(true), &json!(true), &json!(true))
    );
    let me = mara.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["account"], &me["name"], &me["owner"], &me["password"]), (&json!("2"), &json!("Mara"), &json!(false), &json!(true)));
    assert_eq!(owner.guest().barred("GET", "me", Value::Null).await, no(401, "signInFirst"));
}

#[tokio::test]
async fn nobody_picks_the_password_of_the_other() {
    let owner = Client::new().await.locked(OWNERS).await;
    let code = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let taken = owner.guest().send("POST", "/invitation", json!({ "code": code, "password": OWNERS })).await;
    assert_eq!(taken.1, json!({ "error": "password_taken" }));
    let mara = owner.accept(&code, MARAS).await;
    assert_eq!(mara.barred("PUT", "me/password", json!({ "current": MARAS, "next": OWNERS })).await, no(409, "passwordTaken"));
    assert_eq!(owner.barred("PUT", "me/password", json!({ "current": OWNERS, "next": MARAS })).await, no(409, "passwordTaken"));
}

#[tokio::test]
async fn trying_out_new_passwords_does_not_find_the_password_of_the_other() {
    let (_, mara) = couple().await;
    let mut current = MARAS.to_owned();
    for n in 0..5 {
        let next = format!("a guess {n}");
        mara.change_password(&current, &next).await;
        current = next;
    }
    assert_eq!(mara.barred("PUT", "me/password", json!({ "current": current, "next": OWNERS })).await, no(429, "throttled"));
}

#[tokio::test]
async fn the_owner_keeps_the_password_while_there_is_a_partner() {
    let (owner, mara) = couple().await;
    assert_eq!(owner.barred("DELETE", "me/password", json!({ "current": OWNERS })).await, no(409, "passwordNeeded"));
    assert_eq!(mara.barred("DELETE", "me/password", json!({ "current": MARAS })).await, no(403, "notOwner"));
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    owner.remove_password(OWNERS).await;
    assert!(owner.guest().is_in().await);
}

#[tokio::test]
async fn a_change_of_password_needs_the_current_one() {
    let owner = Client::new().await.locked(OWNERS).await;
    assert_eq!(owner.barred("PUT", "me/password", json!({ "next": "another one" })).await, no(401, "wrongPassword"));
    assert_eq!(owner.guest().barred("PUT", "me/password", json!({ "current": OWNERS, "next": "another one" })).await, no(401, "signInFirst"));
    owner.sign_in(OWNERS).await;
}

#[tokio::test]
async fn a_new_password_also_shuts_out_a_stolen_cookie() {
    let owner = Client::new().await.locked(OWNERS).await;
    let thief = owner.copy();
    assert!(thief.is_in().await);
    owner.change_password(OWNERS, "another long password").await;
    assert!(!thief.is_in().await);
    assert!(owner.is_in().await);
    assert_eq!(log_in(&owner, OWNERS).await.0, 401);
}

#[tokio::test]
async fn of_two_first_passwords_at_once_only_one_counts() {
    let c = Client::new().await;
    let (one, two) = (c.guest(), c.guest());
    let set = async |who: &Client, next: &str| who.send("PUT", "/signin/v1/me/password", json!({ "next": next })).await.0.is_success();
    let (first, second) = tokio::join!(set(&one, "the first of two"), set(&two, "the second of two"));
    assert!(first ^ second);
    assert_eq!((one.is_in().await, two.is_in().await), (first, second));
}

#[tokio::test]
async fn a_cookie_from_before_the_sign_in_is_worth_nothing_after_it() {
    let owner = Client::new().await.locked(OWNERS).await;
    let victim = owner.guest();
    victim.plant("coinrealm", "planted-by-somebody-else");
    victim.signin("POST", "login", json!({ "password": OWNERS })).await;
    let attacker = owner.guest();
    attacker.plant("coinrealm", "planted-by-somebody-else");
    assert!(!attacker.is_in().await);

    // Signing in again leaves no second session behind.
    let before = owner.copy();
    owner.signin("POST", "login", json!({ "password": OWNERS })).await;
    assert!(!before.is_in().await);
    assert!(owner.is_in().await);
}

#[tokio::test]
async fn only_the_cookie_signs_in_and_the_database_does_not_hold_it() {
    let owner = Client::new().await.locked(OWNERS).await;
    let token = owner.cookie("coinrealm").unwrap();
    let (status, ..) = owner.guest().asking("GET", "/state", &[("authorization", &format!("Bearer {token}"))], vec![]).await;
    assert_eq!(status, 401);
    let stored: Vec<u8> = owner.app.db().query_row("SELECT token_hash FROM session", [], |r| r.get(0)).unwrap();
    assert!(stored != token.as_bytes() && hex::encode(stored) != token);
}

#[tokio::test]
async fn cookies_stay_with_the_server_and_out_of_reach_of_scripts() {
    let owner = Client::new().await.locked(OWNERS).await;
    for (proto, secure) in [("http", false), ("https", true)] {
        let headers = [("content-type", "application/json"), ("x-forwarded-proto", proto)];
        let (_, head, _) = owner.guest().asking("POST", "/signin/v1/login", &headers, json!({ "password": OWNERS }).to_string().into_bytes()).await;
        let mut count = 0;
        for cookie in head.get_all("set-cookie") {
            let cookie = cookie.to_str().unwrap();
            assert!(cookie.contains("; HttpOnly") && cookie.contains("; SameSite=Strict"), "{cookie}");
            assert_eq!((cookie.contains("; Secure"), cookie.starts_with("__")), (secure, secure), "{cookie}");
            count += 1;
        }
        assert!(count > 0);
        assert_eq!(head["cache-control"], "no-store");
    }
}

#[tokio::test]
async fn sessions_are_listed_and_ended_by_their_person_alone() {
    let (owner, mara) = couple().await;
    let headers = [("content-type", "application/json"), ("user-agent", "Mozilla/5.0 (Android 16) Firefox/140.0")];
    let phone = owner.guest().from("192.168.1.20");
    phone.asking("POST", "/signin/v1/login", &headers, json!({ "password": OWNERS }).to_string().into_bytes()).await;

    let sessions = async |c: &Client| c.signin("GET", "me/sessions", Value::Null).await["sessions"].as_array().unwrap().clone();
    let all = sessions(&owner).await;
    assert_eq!(all.len(), 2);
    let (mine, other): (Vec<_>, Vec<_>) = all.iter().partition(|s| s["current"] == true);
    assert_eq!(mine.len(), 1);
    assert_eq!((&other[0]["from"], &other[0]["via"]), (&json!("192.168.1.20"), &json!("password")));
    assert!(other[0]["agent"].as_str().unwrap().contains("Firefox"));
    assert!(other[0]["created"].as_str().unwrap().ends_with('Z') && other[0]["seen"].as_str().unwrap().ends_with('Z'));

    let hers = sessions(&mara).await;
    assert_eq!(hers.len(), 1);
    let path = |s: &Value| format!("me/sessions/{}", s["id"].as_str().unwrap());
    assert_eq!(mara.barred("DELETE", &path(other[0]), Value::Null).await, no(404, "notFound"));
    assert_eq!(owner.barred("DELETE", &path(&hers[0]), Value::Null).await, no(404, "notFound"));
    assert_eq!(owner.barred("DELETE", "me/sessions/nonsense", Value::Null).await, no(404, "notFound"));
    owner.signin("DELETE", &path(other[0]), Value::Null).await;
    assert!(!phone.is_in().await);
    assert!(mara.is_in().await && owner.is_in().await);

    owner.signin("DELETE", &path(mine[0]), Value::Null).await;
    assert!(!owner.is_in().await);
}

#[tokio::test]
async fn all_other_sessions_end_at_once() {
    let (owner, mara) = couple().await;
    let (phone, thief) = (owner.sign_in(OWNERS).await, owner.copy());
    assert_eq!(owner.signin("DELETE", "me/sessions", Value::Null).await, json!({ "ended": 1 }));
    assert!(!phone.is_in().await && !thief.is_in().await);
    assert!(owner.is_in().await && mara.is_in().await);
}

#[tokio::test]
async fn an_open_page_hears_nothing_more_once_its_session_has_ended() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    let phone = owner.sign_in(OWNERS).await;
    let (mut here, mut there) = (owner.news().await, phone.news().await);
    phone.signin("POST", "logout", json!({})).await;
    assert_eq!(there.next().await, None);
    owner.act(json!({ "do": "prefs", "patch": { "seen": 1 } })).await;
    assert!(here.next().await.unwrap().starts_with("data: "));

    let mut there = owner.sign_in(OWNERS).await.news().await;
    let sessions = owner.signin("GET", "me/sessions", Value::Null).await["sessions"].clone();
    let other = sessions.as_array().unwrap().iter().find(|s| s["current"] == false).unwrap()["id"].as_str().unwrap().to_owned();
    owner.signin("DELETE", &format!("me/sessions/{other}"), Value::Null).await;
    assert_eq!(there.next().await, None);

    let mut there = owner.sign_in(OWNERS).await.news().await;
    owner.signin("DELETE", "me/sessions", Value::Null).await;
    assert_eq!(there.next().await, None);

    let mut there = owner.sign_in(OWNERS).await.news().await;
    owner.change_password(OWNERS, "another long password").await;
    assert_eq!(there.next().await, None);

    let mut here = owner.news().await;
    owner.guest().signin("POST", "reset-code", json!({})).await;
    owner.guest().signin("POST", "reset", json!({ "code": console.codes()[0], "password": OWNERS })).await;
    assert_eq!(here.next().await, None);
}

#[tokio::test]
async fn news_end_only_after_a_password_is_dealt_with() {
    let owner = Client::new().await.locked(OWNERS).await;
    let mut news = owner.news().await;
    let turn = owner.app.sign_in_turn.clone().lock_owned().await;
    owner.signin("DELETE", "me/sessions", Value::Null).await;
    assert!(tokio::time::timeout(Duration::from_millis(200), news.next()).await.is_err(), "the page would ask before it has its new cookie");
    drop(turn);
    assert_eq!(news.next().await, None);
}

#[tokio::test]
async fn a_page_from_before_the_password_hears_nothing_more_after_it() {
    let c = Client::new().await;
    let mut news = c.news().await;
    c.locked(OWNERS).await;
    assert_eq!(news.next().await, None);
}

#[tokio::test]
async fn a_partner_who_was_taken_out_hears_nothing_more() {
    let (owner, mara) = couple().await;
    let mut news = mara.news().await;
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    assert_eq!(news.next().await, None);
}

#[tokio::test]
async fn a_session_ends_when_nobody_uses_it_and_after_a_year() {
    let owner = Client::new().await.locked(OWNERS).await;
    age(&owner, "seen", 89 * 24 * 60);
    assert!(owner.is_in().await);
    // Using it has started the time over.
    age(&owner, "created", 364 * 24 * 60);
    assert!(owner.is_in().await);
    age(&owner, "seen", 91 * 24 * 60);
    assert!(!owner.is_in().await);

    let owner = owner.sign_in(OWNERS).await;
    age(&owner, "created", 366 * 24 * 60);
    assert!(!owner.is_in().await);
}

#[tokio::test]
async fn a_sensitive_change_wants_a_sign_in_from_moments_ago() {
    let owner = Client::new().await.locked(OWNERS).await;
    age(&owner, "signed_at", 11);
    let (status, answer) = owner.send("POST", "/signin/v1/me/totp", json!({})).await;
    assert_eq!((status.as_u16(), answer), (403, json!({ "error": "signInAgain", "askPassword": true })));
    // Being sure of nobody else does not make a sign-in fresh.
    owner.signin("DELETE", "me/sessions", Value::Null).await;
    assert_eq!(owner.signin("GET", "me", Value::Null).await["fresh"], false);

    assert_eq!(owner.barred("POST", "me/confirm", json!({ "password": "nope" })).await, no(401, "wrongPassword"));
    owner.signin("POST", "me/confirm", json!({ "password": OWNERS })).await;
    owner.signin("POST", "me/totp", json!({})).await;

    assert_eq!(owner.signin("PATCH", "settings", json!({ "askPassword": false })).await, json!({ "askPassword": false }));
    age(&owner, "signed_at", 11);
    let (_, answer) = owner.send("POST", "/signin/v1/me/totp", json!({})).await;
    assert_eq!(answer, json!({ "error": "signInAgain", "askPassword": false }));
    assert_eq!(owner.barred("POST", "me/confirm", json!({ "password": OWNERS })).await, no(409, "confirmOff"));
}

#[tokio::test]
async fn sharing_wants_a_sign_in_from_moments_ago() {
    let (owner, _) = couple().await;
    let alone = Client::new().await.locked(OWNERS).await;
    age(&owner, "signed_at", 11);
    age(&alone, "signed_at", 11);
    let again = (403, json!({ "error": "signInAgain", "askPassword": true }));
    let tell = async |c: &Client, command: &Value| {
        let (status, answer) = c.send("POST", "/do", json!({ "since": 0, "command": command })).await;
        (status.as_u16(), answer)
    };
    let share = json!({ "do": "share", "account": "1", "with": ["2"] });
    let shared = json!({ "do": "addAccount", "name": "Haushalt", "shared": ["2"] });
    let nested = json!({ "do": "all", "commands": [{ "do": "prefs", "patch": { "seen": 1 } }, { "do": "all", "commands": [share] }] });
    for command in [&share, &shared, &json!({ "do": "inviteAgain", "person": "2" }), &nested] {
        assert_eq!(tell(&owner, command).await, again, "{command}");
    }
    assert_eq!(tell(&alone, &json!({ "do": "invite", "name": "Kim", "sees": [] })).await, again);
    owner.act(json!({ "do": "prefs", "patch": { "seen": 1 } })).await;

    owner.signin("POST", "me/confirm", json!({ "password": OWNERS })).await;
    owner.act(nested).await;
}

#[tokio::test]
async fn a_new_password_of_the_owner_takes_invitations_back() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    let gone = async |code: &Value| {
        let (status, answer) = owner.guest().send("POST", "/invitation", json!({ "code": code, "password": MARAS })).await;
        (status.as_u16(), answer["error"] == "invitation_gone")
    };
    let code = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    owner.change_password(OWNERS, "another long password").await;
    assert_eq!(gone(&code).await, (422, true));

    let code = owner.act(json!({ "do": "inviteAgain", "person": "2" })).await;
    owner.guest().signin("POST", "reset-code", json!({})).await;
    owner.guest().signin("POST", "reset", json!({ "code": console.codes()[0], "password": "brand new words" })).await;
    assert_eq!(gone(&code).await, (422, true));
}

#[tokio::test]
async fn the_password_stands_in_for_a_sign_in_only_where_the_owner_wants_it() {
    let owner = Client::new().await.locked(OWNERS).await;
    owner.signin("PATCH", "settings", json!({ "askPassword": false })).await;
    age(&owner, "signed_at", 11);
    let (status, answer) = owner.send("PATCH", "/signin/v1/settings", json!({ "askPassword": true })).await;
    assert_eq!((status.as_u16(), answer), (403, json!({ "error": "signInAgain", "askPassword": false })));
    assert_eq!(owner.signin("GET", "settings", Value::Null).await, json!({ "askPassword": false }));
    owner.change_password(OWNERS, "another long password").await;
    assert_eq!(owner.signin("GET", "me", Value::Null).await["fresh"], false);

    let device = owner.sign_in("another long password").await;
    assert_eq!(device.signin("PATCH", "settings", json!({ "askPassword": true })).await, json!({ "askPassword": true }));
}

#[tokio::test]
async fn taking_the_password_away_wants_a_new_sign_in_where_the_password_does_not_stand_in_for_one() {
    let owner = Client::new().await.locked(OWNERS).await;
    owner.signin("PATCH", "settings", json!({ "askPassword": false })).await;
    age(&owner, "signed_at", 11);
    assert_eq!(owner.barred("DELETE", "me/password", json!({ "current": OWNERS })).await, no(403, "signInAgain"));
    assert!(!owner.guest().is_in().await);
    owner.sign_in(OWNERS).await.remove_password(OWNERS).await;

    let owner = Client::new().await.locked(OWNERS).await;
    age(&owner, "signed_at", 11);
    owner.remove_password(OWNERS).await;
    assert!(owner.guest().is_in().await);
}

#[tokio::test]
async fn confirming_needs_ones_own_password() {
    let (_, mara) = couple().await;
    assert_eq!(mara.barred("POST", "me/confirm", json!({ "password": OWNERS })).await, no(401, "wrongPassword"));
}

#[tokio::test]
async fn the_settings_belong_to_the_owner() {
    let (owner, mara) = couple().await;
    assert_eq!(owner.signin("GET", "settings", Value::Null).await, json!({ "askPassword": true }));
    assert_eq!(mara.barred("GET", "settings", Value::Null).await, no(403, "forbidden"));
    assert_eq!(mara.barred("PATCH", "settings", json!({ "askPassword": false })).await, no(403, "forbidden"));
}

/// Every route that is for somebody with a session.
const MEMBERS: [(&str, &str); 14] = [
    ("DELETE", "me/password"),
    ("POST", "me/confirm"),
    ("GET", "me/sessions"),
    ("DELETE", "me/sessions"),
    ("DELETE", "me/sessions/00"),
    ("POST", "me/totp"),
    ("POST", "me/totp/confirm"),
    ("DELETE", "me/totp"),
    ("POST", "me/totp/codes"),
    ("GET", "me/passkeys"),
    ("POST", "me/passkeys/options"),
    ("POST", "me/passkeys"),
    ("PATCH", "me/passkeys/1"),
    ("DELETE", "me/passkeys/1"),
];
const PUBLIC: [(&str, &str); 6] =
    [("POST", "login"), ("POST", "login/totp"), ("POST", "login/passkey/options"), ("POST", "login/passkey"), ("POST", "reset-code"), ("POST", "reset")];

/// A body that every route can read.
fn filled() -> Value {
    json!({ "password": "x", "next": "x", "current": "x", "code": "x", "name": "x", "credential": {} })
}

#[tokio::test]
async fn members_routes_are_shut_without_a_session() {
    let c = Client::new().await;
    for (method, path) in MEMBERS {
        assert_eq!(c.barred(method, path, filled()).await, no(409, "setPasswordFirst"), "{method} {path}");
    }
    for (method, path) in PUBLIC {
        assert_eq!(c.barred(method, path, filled()).await, no(409, "setPasswordFirst"), "{method} {path}");
    }
    let owner = c.locked(OWNERS).await;
    for (method, path) in MEMBERS.into_iter().chain([("GET", "me"), ("PUT", "me/password"), ("GET", "settings"), ("PATCH", "settings")]) {
        assert_eq!(owner.guest().barred(method, path, filled()).await, no(401, "signInFirst"), "{method} {path}");
    }
}

#[tokio::test]
async fn a_strangers_host_reaches_nothing_of_an_open_app() {
    let c = Client::new().await;
    let more = [("GET", "options"), ("GET", "me"), ("PUT", "me/password"), ("GET", "settings"), ("PATCH", "settings")];
    for (method, path) in MEMBERS.into_iter().chain(PUBLIC).chain(more) {
        let headers = [("content-type", "application/json"), ("host", "evil.example")];
        let (status, _, body) = c.asking(method, &format!("/signin/v1/{path}"), &headers, filled().to_string().into_bytes()).await;
        assert_eq!((status.as_u16(), String::from_utf8(body).unwrap().as_str()), (422, r#"{"error":"host_unknown"}"#), "{method} {path}");
    }
    assert!(c.is_in().await);
}

#[tokio::test]
async fn what_makes_no_sense_gets_a_code() {
    let c = Client::new().await;
    let ask = async |kind: &str, body: &[u8]| {
        let (status, _, answer) = c.full("PUT", "/signin/v1/me/password", kind, body.to_vec()).await;
        (status.as_u16(), serde_json::from_slice::<Value>(&answer).unwrap()["error"].as_str().unwrap().to_owned())
    };
    assert_eq!(ask("text/plain", b"{\"next\":\"a\"}").await, no(415, "notJSON"));
    assert_eq!(ask("application/json", b"{\"next\":").await, no(400, "badRequest"));
    assert_eq!(ask("application/json", &vec![b' '; 100_000]).await, no(413, "tooLarge"));
    assert_eq!(c.barred("POST", "me/tokens", json!({})).await.0, 405);
    assert_eq!(c.barred("GET", "accounts", Value::Null).await, no(404, "notFound"));
    assert!(c.is_in().await);
}

#[tokio::test]
async fn strangers_wait_but_cannot_keep_a_known_browser_out() {
    let owner = Client::new().await.locked(OWNERS).await;
    let known = owner.sign_in(OWNERS).await;
    known.signin("POST", "logout", json!({})).await;
    let stranger = owner.guest().from("203.0.113.9");
    for _ in 0..5 {
        assert_eq!(log_in(&stranger, "guess").await.0, 401);
    }
    let (status, head, _) = stranger.full("POST", "/signin/v1/login", "application/json", json!({ "password": OWNERS }).to_string().into_bytes()).await;
    assert_eq!(status, 429);
    assert!(head["retry-after"].to_str().unwrap().parse::<u64>().unwrap() >= 1);

    known.signin("POST", "login", json!({ "password": OWNERS })).await;
    assert!(known.is_in().await);
}

#[tokio::test]
async fn guesses_sent_at_once_are_counted_one_by_one() {
    let owner = Client::new().await.locked(OWNERS).await;
    let all = (0..12).map(|n| {
        let stranger = owner.guest().from(&format!("203.0.113.{n}"));
        async move { log_in(&stranger, "guess").await.0 }
    });
    let answers = futures_util::future::join_all(all).await;
    assert_eq!(answers.iter().filter(|s| **s == 401).count(), 5, "{answers:?}");
}

#[tokio::test]
async fn a_forwarded_address_only_counts_from_a_named_proxy() {
    let from = async |server: &Client, peer: &str| {
        let client = server.guest().from(peer);
        let headers = [("content-type", "application/json"), ("x-forwarded-for", "198.51.100.7, 203.0.113.9")];
        client.asking("POST", "/signin/v1/login", &headers, json!({ "password": OWNERS }).to_string().into_bytes()).await;
        client.signin("GET", "me/sessions", Value::Null).await["sessions"].as_array().unwrap().iter().find(|s| s["current"] == true).unwrap()["from"].clone()
    };
    let server = Client::behind("192.168.1.4, 10.0.0.0/8").locked(OWNERS).await;
    assert_eq!(from(&server, "192.168.1.4").await, "203.0.113.9");
    assert_eq!(from(&server, "10.1.2.3").await, "203.0.113.9");
    assert_eq!(from(&server, "192.168.1.5").await, "192.168.1.5");
    let server = Client::new().await.locked(OWNERS).await;
    assert_eq!(from(&server, "192.168.1.4").await, "192.168.1.4");
}

#[tokio::test]
async fn a_forgotten_password_is_replaced_with_the_code_from_the_console() {
    let console = Console::open();
    let (owner, mara) = couple().await;
    let guest = owner.guest();
    assert_eq!(guest.signin("POST", "reset-code", json!({})).await, json!({}));
    assert!(console.text().contains(CODE_LINE));
    let code = console.codes()[0].clone();
    assert_eq!(guest.barred("POST", "reset", json!({ "code": "0000-0000-0000", "password": "brand new words" })).await, no(401, "resetRefused"));
    assert_eq!(guest.barred("POST", "reset", json!({ "code": code, "password": MARAS })).await, no(409, "passwordTaken"));

    let typed = code.to_lowercase().replace('-', " ");
    let answer = guest.signin("POST", "reset", json!({ "code": typed, "password": "brand new words" })).await;
    assert_eq!(answer["removed"], json!({ "tokens": 0, "passkeys": 0, "twoFactor": false, "services": 0 }));
    assert_eq!(answer["visitor"]["account"], "1");
    assert!(guest.is_in().await);
    assert!(!owner.is_in().await && !mara.is_in().await);
    assert_eq!(log_in(&owner, OWNERS).await.0, 401);
    assert_eq!(log_in(&owner, MARAS).await.0, 200);

    assert_eq!(owner.guest().barred("POST", "reset", json!({ "code": code, "password": "once more" })).await, no(401, "resetRefused"));
}

#[tokio::test]
async fn asking_for_codes_over_and_over_prints_one() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    for _ in 0..3 {
        owner.guest().signin("POST", "reset-code", json!({})).await;
    }
    assert_eq!(console.codes().len(), 1);
}

#[tokio::test]
async fn guessing_reset_codes_is_slowed_down_for_the_one_who_guesses() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    let stranger = owner.guest().from("203.0.113.9");
    stranger.signin("POST", "reset-code", json!({})).await;
    let guess = json!({ "code": "0000-0000-0000", "password": "brand new words" });
    for _ in 0..5 {
        assert_eq!(stranger.barred("POST", "reset", guess.clone()).await, no(401, "resetRefused"));
    }
    assert_eq!(stranger.barred("POST", "reset", guess).await, no(429, "throttled"));
    let right = json!({ "code": console.codes()[0], "password": "brand new words" });
    owner.guest().from("192.168.1.5").signin("POST", "reset", right).await;
}

#[tokio::test]
async fn guesses_behind_an_unnamed_proxy_are_counted_together() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    let guest = owner.guest().from("192.168.1.4");
    guest.signin("POST", "reset-code", json!({})).await;
    let reset = async |code: &str| {
        let headers = [("content-type", "application/json"), ("x-forwarded-for", "203.0.113.9")];
        let body = json!({ "code": code, "password": "brand new words" }).to_string().into_bytes();
        guest.asking("POST", "/signin/v1/reset", &headers, body).await.0.as_u16()
    };
    for _ in 0..5 {
        assert_eq!(reset("0000-0000-0000").await, 401);
    }
    assert_eq!(reset("0000-0000-0000").await, 429);
    // The owner sits behind the same proxy.
    assert_eq!(reset(&console.codes()[0]).await, 200);
}

#[tokio::test]
async fn the_reset_code_stays_out_of_the_report() {
    log::start();
    let owner = Client::new().await.locked(OWNERS).await;
    owner.guest().signin("POST", "reset-code", json!({})).await;
    tracing::warn!("a line for the report");
    let report = owner.ok("GET", "/report", Value::Null).await;
    let report = report.as_str().unwrap();
    assert!(report.contains("a line for the report") && !report.contains(CODE_LINE), "{report}");
}

/// One route of each kind that takes a body.
fn with_a_body() -> Vec<(&'static str, &'static str, &'static str, Vec<u8>)> {
    const JSON: &str = "application/json";
    let table = b"Datum;Name;Betrag\n01.12.2026;Zu spaet;-1,00\n".to_vec();
    let text = |body: Value| body.to_string().into_bytes();
    let device = json!({ "endpoint": "https://push.example/late", "keys": { "p256dh": "", "auth": "" } });
    vec![
        ("POST", "/do", JSON, text(json!({ "since": 0, "command": { "do": "addBooking", "account": "1", "name": "Zu spät", "amount": -100 } }))),
        ("POST", "/import/look", "text/csv", table.clone()),
        ("POST", "/import?account=1", "text/csv", table.clone()),
        ("POST", "/move-in/look?from=tabelle", FORM, form(&[], &table)),
        ("POST", "/move-in?from=tabelle", FORM, form(&[], &table)),
        ("PUT", "/bookings/1/receipt", JSON, b"\xff\xd8\xff\xe0 a photo".to_vec()),
        ("DELETE", "/push", JSON, text(device)),
        ("PUT", "/fints", JSON, text(json!({ "product": "ABC" }))),
        ("POST", "/fints", JSON, text(json!({}))),
        ("POST", "/banks/Bank/fetch", JSON, text(json!({}))),
        ("POST", "/ki/models", JSON, text(json!({ "service": "openai" }))),
        ("POST", "/ki/check", JSON, text(json!({ "service": "openai" }))),
        ("PATCH", "/signin/v1/settings", JSON, text(json!({ "askPassword": true }))),
        ("PUT", "/signin/v1/me/password", JSON, text(json!({ "current": OWNERS, "next": "another long password" }))),
    ]
}

#[tokio::test]
async fn a_request_whose_body_comes_after_its_session_has_ended_does_nothing() {
    let owner = Client::new().await.locked(OWNERS).await;
    for (method, path, kind, body) in with_a_body() {
        let late = owner.sign_in(OWNERS).await;
        assert_eq!(late.ending(method, path, kind, body).await, 401, "{method} {path}");
    }
    let owner = owner.sign_in(OWNERS).await;
    assert_eq!(owner.bookings().await.len(), 0);
}

#[tokio::test]
async fn a_request_whose_body_comes_after_the_first_password_does_nothing() {
    let open = Client::new().await;
    for (method, path, kind, body) in with_a_body() {
        let set = "UPDATE person SET password = 'x' WHERE owner";
        assert_eq!(open.meanwhile(set, method, path, kind, body).await, 401, "{method} {path}");
        open.app.db().execute("UPDATE person SET password = NULL", []).unwrap();
    }
    assert_eq!(open.bookings().await.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_body_that_stops_coming_is_given_up() {
    let c = Client::new().await;
    let start = tokio::time::Instant::now();
    assert!(c.stalling("POST", "/do").await.is_client_error());
    assert_eq!(start.elapsed().as_secs(), 60);
}

#[tokio::test]
async fn giving_the_password_again_helps_no_copy_of_the_cookie() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (thief, tablet) = (owner.copy(), owner.sign_in(OWNERS).await);
    age(&owner, "signed_at", 11);
    owner.signin("POST", "me/confirm", json!({ "password": OWNERS })).await;
    assert_eq!(owner.signin("GET", "me", Value::Null).await["fresh"], true);
    assert_eq!(tablet.signin("GET", "me", Value::Null).await["fresh"], false);
    assert!(!thief.is_in().await);
}

#[tokio::test]
async fn a_browser_is_known_only_until_the_password_changes() {
    let owner = Client::new().await.locked(OWNERS).await;
    let intruder = owner.sign_in(OWNERS).await;
    owner.change_password(OWNERS, "another long password").await;
    owner.signin("POST", "logout", json!({})).await;
    for _ in 0..5 {
        assert_eq!(intruder.barred("POST", "login", json!({ "password": "guess" })).await, no(401, "wrongPassword"));
    }
    assert_eq!(owner.guest().barred("POST", "login", json!({ "password": "guess" })).await, no(429, "throttled"));
    owner.signin("POST", "login", json!({ "password": "another long password" })).await;
}

#[tokio::test]
async fn whoever_was_taken_out_guesses_like_a_stranger() {
    let (owner, mara) = couple().await;
    owner.act(json!({ "do": "dropPerson", "person": "2" })).await;
    for _ in 0..5 {
        assert_eq!(log_in(&owner, "guess").await.0, 401);
    }
    assert_eq!(mara.barred("POST", "login", json!({ "password": "guess" })).await, no(429, "throttled"));
}

#[tokio::test]
async fn somebody_who_guesses_elsewhere_only_delays_the_right_password() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (guesser, new) = (owner.guest().from("203.0.113.7"), owner.guest().from("203.0.113.8"));
    for _ in 0..5 {
        assert_eq!(guesser.barred("POST", "login", json!({ "password": "guess" })).await, no(401, "wrongPassword"));
    }
    assert_eq!(guesser.barred("POST", "login", json!({ "password": OWNERS })).await, no(429, "throttled"));
    new.sign_in(OWNERS).await;
}

#[tokio::test]
async fn only_a_few_wait_for_the_end_of_a_pause() {
    let owner = Client::new().await.locked(OWNERS).await;
    let log_in = async |address: String, password: &str| {
        let device = owner.guest().from(&address);
        device.send("POST", "/signin/v1/login", json!({ "password": password })).await.0.as_u16()
    };
    for _ in 0..5 {
        assert_eq!(log_in("203.0.113.7".into(), "guess").await, 401);
    }
    let got = futures_util::future::join_all((10..20).map(|n| log_in(format!("203.0.113.{n}"), "guess"))).await;
    assert_eq!((got.iter().filter(|s| **s == 401).count(), got.iter().filter(|s| **s == 429).count()), (1, 9));
    let got = futures_util::future::join_all((20..30).map(|n| log_in(format!("203.0.113.{n}"), OWNERS))).await;
    assert_eq!((got.iter().filter(|s| **s == 200).count(), got.iter().filter(|s| **s == 429).count()), (5, 5));
}

#[tokio::test]
async fn many_sign_ins_from_one_place_leave_the_others_a_turn() {
    let (owner, _) = couple().await;
    let log_in = async |address: &str, password: &str| {
        let device = owner.guest().from(address);
        device.send("POST", "/signin/v1/login", json!({ "password": password })).await.0.as_u16()
    };
    let (many, other) = tokio::join!(futures_util::future::join_all((0..12).map(|_| log_in("203.0.113.7", MARAS))), log_in("203.0.113.8", OWNERS));
    assert_eq!((many.iter().filter(|s| **s == 200).count(), many.iter().filter(|s| **s == 429).count(), other), (5, 7, 200));
    assert_eq!(log_in("203.0.113.7", MARAS).await, 200);
}

#[tokio::test(start_paused = true)]
async fn the_time_of_a_wrong_password_tells_nothing_about_the_people() {
    let owner = Client::new().await.locked(OWNERS).await;
    let start = tokio::time::Instant::now();
    assert_eq!(log_in(&owner, "guess").await.0, 401);
    assert!(start.elapsed() >= Duration::from_millis(500));
}

#[tokio::test]
async fn somebody_with_the_password_does_not_hold_up_the_way_back_in() {
    let console = Console::open();
    let (owner, _) = couple().await;
    let mut now = OWNERS.to_owned();
    for n in 0..5 {
        let next = format!("the intruder's password {n}");
        owner.change_password(&now, &next).await;
        now = next;
    }
    assert_eq!(owner.barred("PUT", "me/password", json!({ "current": now, "next": "once more" })).await, no(429, "throttled"));
    owner.guest().signin("POST", "reset-code", json!({})).await;
    owner.guest().signin("POST", "reset", json!({ "code": console.codes()[0], "password": "brand new words" })).await;
    assert!(!owner.is_in().await);
}
