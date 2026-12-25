//! Enable Banking, from the key file to an expired consent.

mod common;

use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der, PublicKeyX509Der};
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use axum::http::{Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use common::{Client, Fake, named};
use serde_json::{Value, json};
use tower::ServiceExt;

const HOME: &str = "https://money.home.test";

fn pem(kind: &str, der: &[u8]) -> String {
    let lines: Vec<String> = STANDARD.encode(der).as_bytes().chunks(64).map(|l| String::from_utf8(l.to_vec()).unwrap()).collect();
    format!("-----BEGIN {kind}-----\n{}\n-----END {kind}-----\n", lines.join("\n"))
}

fn banks() -> Value {
    json!({ "aspsps": [
        { "name": "Sparhafen", "country": "DE", "logo": "https://x", "psu_types": ["personal", "business"], "maximum_consent_validity": 15552000, "beta": false },
        { "name": "Banco Sol", "country": "ES", "logo": "https://x", "psu_types": ["business"], "maximum_consent_validity": 7776000, "beta": false },
    ] })
}

fn session(id: &str, uid: &str) -> Value {
    json!({ "session_id": id, "psu_type": "personal", "aspsp": { "name": "Sparhafen", "country": "DE" }, "access": { "valid_until": "2027-06-20T10:00:00+00:00" }, "accounts": [
        { "uid": uid, "identification_hash": "h1", "account_id": { "iban": "DE02120300000000202051" }, "name": "Mara Muster", "product": "Girokonto", "cash_account_type": "CACC", "currency": "EUR" },
        { "uid": null, "identification_hash": "h2", "account_id": { "iban": "DE89370400440532013000" }, "name": "Mara Muster", "product": "Closed", "cash_account_type": "SVGS", "currency": "EUR" },
    ] })
}

fn booking(reference: Value, status: &str, side: &str, amount: &str, day: Value, name: &str) -> Value {
    let party = if side == "DBIT" { "creditor" } else { "debtor" };
    json!({ "entry_reference": reference, "transaction_id": "changes", "transaction_amount": { "currency": "EUR", "amount": amount }, "credit_debit_indicator": side, "status": status, "booking_date": day, "value_date": "2026-12-05", party: { "name": name }, "remittance_information": ["Invoice", "12"] })
}

fn deliver(fake: &Fake, uid: &str) {
    fake.answer(
        &format!("GET /accounts/{uid}/balances"),
        json!({ "balances": [
        { "name": "available", "balance_amount": { "currency": "EUR", "amount": "480.00" }, "balance_type": "ITAV" },
        { "name": "booked", "balance_amount": { "currency": "EUR", "amount": "500.00" }, "balance_type": "CLBD", "reference_date": "2026-12-22" },
    ] }),
    );
    fake.answer(
        &format!("GET /accounts/{uid}/transactions"),
        json!({ "continuation_key": "next", "transactions": [
        booking(json!("1"), "BOOK", "DBIT", "20.50", json!("2026-12-03"), "Kiosk"),
        booking(json!(null), "PDNG", "DBIT", "20.00", json!(null), "Taxi"),
    ] }),
    );
    fake.answer(
        &format!("GET /accounts/{uid}/transactions?continuation_key=next"),
        json!({ "continuation_key": null, "transactions": [
        booking(json!("1"), "BOOK", "CRDT", "100", json!(null), "Employer"),
    ] }),
    );
}

struct Set {
    c: Client,
    fake: Fake,
    key: KeyPair,
}

impl Set {
    async fn new() -> Set {
        let fake = Fake::start().await;
        fake.answer("GET /application", json!({ "name": "Money", "kid": "app-1", "environment": "PRODUCTION", "active": true, "redirect_urls": [format!("{HOME}/api/enable/return")], "countries": ["DE"], "services": ["AIS"] }));
        fake.answer("GET /aspsps", banks());
        fake.answer("POST /auth", json!({ "url": "https://tilisy.enablebanking.com/welcome?sessionid=1", "authorization_id": "a1", "psu_id_hash": "x" }));
        fake.answer("POST /sessions", session("s1", "u1"));
        deliver(&fake, "u1");
        let c = Client::with(&fake);
        c.act(json!({ "do": "start", "categories": common::categories() })).await;
        let set = Set { c, fake, key: KeyPair::generate(KeySize::Rsa2048).unwrap() };
        set.c.ok("PUT", "/enable", json!({ "app": "app-1", "key": set.pem(), "address": HOME })).await;
        set
    }

    fn pem(&self) -> String {
        let der: Pkcs8V1Der = self.key.as_der().unwrap();
        pem("PRIVATE KEY", der.as_ref())
    }

    /// Starts at a bank and returns the state that came back with the address.
    async fn start(&self, body: Value) -> String {
        let answer = self.c.ok("POST", "/enable/start", body).await;
        assert_eq!(answer, json!({ "url": "https://tilisy.enablebanking.com/welcome?sessionid=1" }));
        let sent: Value = serde_json::from_str(&self.fake.last("POST /auth").body).unwrap();
        sent["state"].as_str().unwrap().to_owned()
    }

    /// Comes back from the bank like a browser, without the cookie.
    async fn back(&self, query: &str) -> String {
        let request = Request::get(format!("/api/enable/return?{query}")).header("sec-fetch-site", "cross-site").body(axum::body::Body::empty()).unwrap();
        let response = self.c.app.clone().router().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        response.headers()["location"].to_str().unwrap().to_owned()
    }

    /// Waits until the fetch after a return has been written down.
    async fn settled(&self) -> Value {
        for _ in 0..200 {
            let state = self.c.state().await;
            if state["banks"][0]["loading"] == json!(false) {
                return state;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("still loading: {}", self.c.state().await["banks"]);
    }

    async fn connected() -> Set {
        let set = Set::new().await;
        let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
        assert_eq!(set.back(&format!("state={state}&code=c1")).await, "/?bank=Sparhafen");
        set.settled().await;
        set
    }
}

#[tokio::test]
async fn the_key_is_checked_once_and_never_comes_back() {
    let set = Set::new().await;
    let bearer = set.fake.last("GET /application").authorization;
    let token = bearer.strip_prefix("Bearer ").unwrap();
    let (signed, signature) = token.rsplit_once('.').unwrap();
    let public: PublicKeyX509Der = set.key.public_key().as_der().unwrap();
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public.as_ref()).verify(signed.as_bytes(), &URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
    let part = |n: usize| -> Value { serde_json::from_slice(&URL_SAFE_NO_PAD.decode(signed.split('.').nth(n).unwrap()).unwrap()).unwrap() };
    assert_eq!(part(0), json!({ "typ": "JWT", "alg": "RS256", "kid": "app-1" }));
    let body = part(1);
    assert_eq!((&body["iss"], &body["aud"]), (&json!("enablebanking.com"), &json!("api.enablebanking.com")));
    assert!(body["exp"].as_i64().unwrap() - body["iat"].as_i64().unwrap() <= 86_400);
    assert_eq!(set.c.ok("GET", "/enable", Value::Null).await, json!({ "ready": true }));

    set.c.ok("DELETE", "/enable", Value::Null).await;
    assert_eq!(set.c.ok("GET", "/enable", Value::Null).await, json!({ "ready": false }));
    let (_, answer) = set.c.send("GET", "/enable/banks", Value::Null).await;
    assert_eq!(answer, json!({ "error": "enable_missing" }));
}

#[tokio::test]
async fn an_older_key_file_works_and_a_wrong_one_is_turned_down() {
    let set = Set::new().await;
    let der: Pkcs8V1Der = set.key.as_der().unwrap();
    // The key itself follows 26 bytes that say what kind it is.
    let old = pem("RSA PRIVATE KEY", &der.as_ref()[26..]);
    let answer = set.c.ok("PUT", "/enable", json!({ "app": "app-1", "key": old, "address": "https://elsewhere.test/" })).await;
    assert_eq!(answer, json!({ "active": true, "redirect": "https://elsewhere.test/api/enable/return", "allowed": false }));

    let refused = |body: Value| async { set.c.send("PUT", "/enable", body).await.1["error"].clone() };
    assert_eq!(refused(json!({ "app": "app-1", "key": pem("CERTIFICATE", b"x"), "address": HOME })).await, "key_wrong");
    assert_eq!(refused(json!({ "app": "app-1", "key": set.pem(), "address": "javascript:alert(1)" })).await, "address_wrong");
    assert_eq!(refused(json!({ "app": "", "key": set.pem(), "address": HOME })).await, "field_missing");
    set.fake.refuse_with("GET /application", 401, r#"{"code":401,"message":"no","error":"UNAUTHORIZED_ACCESS"}"#);
    assert_eq!(refused(json!({ "app": "app-2", "key": set.pem(), "address": HOME })).await, "key_wrong");
}

#[tokio::test]
async fn a_bank_is_found_allowed_and_delivers() {
    let set = Set::new().await;
    let list = set.c.ok("GET", "/enable/banks", Value::Null).await;
    assert_eq!(
        list,
        json!([
            { "name": "Sparhafen", "country": "DE", "personal": true, "business": true, "connected": null },
            { "name": "Banco Sol", "country": "ES", "personal": false, "business": true, "connected": null },
        ])
    );
    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": format!("{HOME}/") })).await;
    let sent: Value = serde_json::from_str(&set.fake.last("POST /auth").body).unwrap();
    assert_eq!(
        (&sent["redirect_url"], &sent["psu_type"], &sent["aspsp"]),
        (&json!(format!("{HOME}/api/enable/return")), &json!("personal"), &json!({ "name": "Sparhafen", "country": "DE" }))
    );
    assert!(state.len() >= 32);

    assert_eq!(set.back(&format!("state={state}&code=c1")).await, "/?bank=Sparhafen");
    assert_eq!(serde_json::from_str::<Value>(&set.fake.last("POST /sessions").body).unwrap(), json!({ "code": "c1" }));
    let all = set.settled().await;
    let giro = named(&all["accounts"], "Girokonto");
    assert_eq!((&giro["balance"], &giro["kind"], all["accounts"].as_array().unwrap().len()), (&json!(50000), &json!("giro"), 1));
    let bookings: Vec<_> =
        all["bookings"].as_array().unwrap().iter().map(|b| (b["name"].as_str().unwrap(), b["amount"].as_i64().unwrap(), b["day"].as_str().unwrap())).collect();
    assert_eq!(bookings, [("Employer", 10000, "2026-12-05"), ("Kiosk", -2050, "2026-12-03")]);
    let bank = &all["banks"][0];
    assert_eq!((&bank["name"], &bank["via"], &bank["until"], &bank["trouble"]), (&json!("Sparhafen"), &json!("enable"), &json!("2027-06-20"), &Value::Null));
    assert!(set.fake.last("GET /accounts/u1/transactions").query.contains("strategy=longest"), "all pages are asked for alike");
    assert_eq!(set.c.ok("GET", "/enable/banks", Value::Null).await[0]["connected"], "Sparhafen");
}

#[tokio::test]
async fn a_return_counts_once_and_only_with_the_state_it_was_sent_with() {
    let set = Set::new().await;
    assert_eq!(set.back("state=made-up&code=c1").await, "/?trouble=authorization_failed");
    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    assert_eq!(set.back(&format!("state={state}&error=access_denied&error_description=no")).await, "/?trouble=authorization_declined");
    assert_eq!(set.back(&format!("state={state}&code=c1")).await, "/?trouble=authorization_failed");
    assert!(set.fake.asked().iter().all(|a| a.what != "POST /sessions"));

    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    set.fake.answer("POST /sessions", json!({ "session_id": "s1", "psu_type": "personal", "aspsp": { "name": "Sparhafen", "country": "DE" }, "access": { "valid_until": "2027-06-20T10:00:00Z" }, "accounts": [] }));
    assert_eq!(
        set.back(&format!("state={state}&code=c1")).await,
        "/?trouble=no_accounts",
        "an application for one's own accounts knows only those linked to it"
    );
    assert_eq!(set.c.state().await["banks"], json!([]));
}

#[tokio::test]
async fn an_expired_consent_is_renewed_without_doubling_anything() {
    let set = Set::connected().await;
    set.fake.refuse_with("GET /accounts/u1/balances", 401, r#"{"code":401,"message":"no","error":"EXPIRED_SESSION"}"#);
    let (_, answer) = set.c.send("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
    assert_eq!(answer, json!({ "error": "access_expired" }));

    set.fake.answer("POST /sessions", session("s2", "u2"));
    deliver(&set.fake, "u2");
    let state = set.start(json!({ "renew": "Sparhafen", "address": HOME })).await;
    assert_eq!(set.back(&format!("state={state}&code=c2")).await, "/?bank=Sparhafen");
    let all = set.settled().await;
    assert_eq!((all["banks"].as_array().unwrap().len(), all["accounts"].as_array().unwrap().len(), all["bookings"].as_array().unwrap().len()), (1, 1, 2));
    assert_eq!(all["banks"][0]["trouble"], Value::Null);
    assert!(set.fake.last("GET /accounts/u2/transactions").query.contains("date_from=20"));

    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    set.back(&format!("state={state}&code=c3")).await;
    assert_eq!(set.settled().await["banks"].as_array().unwrap().len(), 1, "the same accounts are the same bank");
}

#[tokio::test]
async fn a_bank_that_had_enough_is_left_alone_for_a_while() {
    let set = Set::connected().await;
    set.fake.refuse_with("GET /accounts/u1/balances", 429, r#"{"code":429,"message":"no","error":"ASPSP_RATE_LIMIT_EXCEEDED"}"#);
    let (_, answer) = set.c.send("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
    assert_eq!(answer, json!({ "error": "fetches_used" }));
    assert_eq!(set.c.bookings().await.len(), 2);

    let due = || set.c.app.db().query_row("SELECT due_at FROM bank", [], |r| r.get::<_, String>(0)).unwrap();
    set.c.app.db().execute("UPDATE bank SET due_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+2 hours')", []).unwrap();
    let before = due();
    set.c.send("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
    assert_eq!(due(), before, "another try does not push the next turn back");
}

#[tokio::test]
async fn an_account_in_several_currencies_is_one() {
    let set = Set::new().await;
    set.fake.answer_text(
        "GET /stats/eurofxref/eurofxref-daily.xml",
        "<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='1.25'/></Cube></Cube></Envelope>",
    );
    let mut several = session("s1", "u1");
    several["accounts"][0]["currency"] = json!("XXX");
    set.fake.answer("POST /sessions", several);
    let money = |currency: &str, amount: &str| json!({ "name": "booked", "balance_amount": { "currency": currency, "amount": amount }, "balance_type": "CLBD", "reference_date": "2026-12-22" });
    set.fake.answer("GET /accounts/u1/balances", json!({ "balances": [money("EUR", "100"), money("USD", "50")] }));
    let mut dollars = booking(json!("7"), "BOOK", "DBIT", "12.50", json!("2026-12-03"), "Diner");
    dollars["transaction_amount"]["currency"] = json!("USD");
    set.fake.answer("GET /accounts/u1/transactions", json!({ "continuation_key": null, "transactions": [dollars] }));
    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    set.back(&format!("state={state}&code=c1")).await;
    let all = set.settled().await;
    assert_eq!((&named(&all["accounts"], "Girokonto")["balance"], &named(&all["bookings"], "Diner")["amount"]), (&json!(14000), &json!(-1000)));
}

#[tokio::test]
async fn only_the_owner_sets_up_and_starts() {
    let set = Set::connected().await;
    let code = set.c.locked("correct horse").await.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await;
    let mara = set.c.accept(&code, "mara mag meer").await;
    for (method, path, body) in [
        ("GET", "/enable", Value::Null),
        ("PUT", "/enable", json!({ "app": "a", "key": "b", "address": HOME })),
        ("DELETE", "/enable", Value::Null),
        ("GET", "/enable/banks", Value::Null),
        ("POST", "/enable/start", json!({ "renew": "Sparhafen", "address": HOME })),
    ] {
        assert_eq!(mara.send(method, path, body).await, (StatusCode::FORBIDDEN, json!({ "error": "owner_only" })), "{method} {path}");
    }
}

#[tokio::test]
async fn a_bank_from_a_backup_without_access_cannot_be_renewed() {
    let set = Set::connected().await;
    set.c.app.db().execute("UPDATE bank SET access = NULL", []).unwrap();
    let (_, answer) = set.c.send("POST", "/enable/start", json!({ "renew": "Sparhafen", "address": HOME })).await;
    assert_eq!(answer, json!({ "error": "access_missing" }));
}
