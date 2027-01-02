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
        let set = Set::empty().await;
        set.c.act(json!({ "do": "start", "categories": common::categories() })).await;
        set
    }

    /// Without any categories yet.
    async fn empty() -> Set {
        let fake = Fake::start().await;
        fake.answer("GET /application", json!({ "name": "Money", "kid": "app-1", "environment": "PRODUCTION", "active": true, "redirect_urls": [format!("{HOME}/api/enable/return")], "countries": ["DE"], "services": ["AIS"] }));
        fake.answer("GET /aspsps", banks());
        fake.answer("POST /auth", json!({ "url": "https://tilisy.enablebanking.com/welcome?sessionid=1", "authorization_id": "a1", "psu_id_hash": "x" }));
        fake.answer("POST /sessions", session("s1", "u1"));
        deliver(&fake, "u1");
        let c = Client::with(&fake);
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

    /// Comes back from the bank and confirms it in the app.
    async fn confirmed(&self, query: &str) -> Value {
        self.confirm(&self.arrived(query).await).await
    }

    /// Comes back from the bank and returns the code that the browser gets.
    async fn arrived(&self, query: &str) -> String {
        let back = self.back(query).await;
        back.strip_prefix("/?arrived=").unwrap_or_else(|| panic!("{back}")).to_owned()
    }

    async fn confirm(&self, code: &str) -> Value {
        self.c.send("POST", "/enable/confirm", json!({ "code": code })).await.1
    }

    /// Waits until the fetch after a return has been written down.
    async fn settled(&self) -> Value {
        for _ in 0..200 {
            let state = self.c.state().await;
            if state["banks"].as_array().unwrap().iter().all(|b| b["loading"] == false) {
                return state;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("still loading: {}", self.c.state().await["banks"]);
    }

    /// Allows accounts, each with its id, its hash, its number and its name.
    async fn allow(&self, body: Value, accounts: &[[&str; 4]]) -> Value {
        let list = accounts.iter().map(|[uid, hash, iban, name]| {
            json!({ "uid": uid, "identification_hash": hash, "account_id": { "iban": iban }, "product": name, "cash_account_type": "CACC", "currency": "EUR" })
        });
        let mut new = session("s", "");
        new["accounts"] = list.collect();
        self.fake.answer("POST /sessions", new);
        let state = self.start(body).await;
        self.confirmed(&format!("state={state}&code=c")).await
    }

    fn times(&self, what: &str) -> usize {
        self.fake.asked().iter().filter(|a| a.what == what).count()
    }

    async fn connected() -> Set {
        let set = Set::new().await;
        let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
        assert_eq!(set.confirmed(&format!("state={state}&code=c1")).await, json!({ "bank": "Sparhafen", "known": "0" }));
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

    assert_eq!(set.confirmed(&format!("state={state}&code=c1")).await, json!({ "bank": "Sparhafen", "known": "0" }));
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
        set.confirmed(&format!("state={state}&code=c1")).await,
        json!({ "error": "no_accounts" }),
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
    assert_eq!(set.confirmed(&format!("state={state}&code=c2")).await, json!({ "bank": "Sparhafen", "known": null }));
    let all = set.settled().await;
    assert_eq!((all["banks"].as_array().unwrap().len(), all["accounts"].as_array().unwrap().len(), all["bookings"].as_array().unwrap().len()), (1, 1, 2));
    assert_eq!(all["banks"][0]["trouble"], Value::Null);
    assert!(set.fake.last("GET /accounts/u2/transactions").query.contains("date_from=20"));

    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    set.confirmed(&format!("state={state}&code=c3")).await;
    assert_eq!(set.settled().await["banks"].as_array().unwrap().len(), 1, "the same accounts are the same bank");
}

const JOINT: [&str; 4] = ["joint", "hj", "DE89370400440532013000", "Gemeinsam"];
const FIRST: [&str; 4] = ["first", "ha", "DE02120300000000202051", "Alex"];
const SECOND: [&str; 4] = ["second", "hb", "DE75512108001245126199", "Mara"];

fn sparhafen() -> Value {
    json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })
}

#[tokio::test]
async fn a_second_login_that_shares_an_account_is_a_connection_of_its_own() {
    let set = Set::new().await;
    for [uid, ..] in [JOINT, FIRST, SECOND] {
        deliver(&set.fake, uid);
    }
    assert_eq!(set.allow(sparhafen(), &[JOINT, FIRST]).await, json!({ "bank": "Sparhafen", "known": "0" }));
    set.settled().await;
    assert_eq!(set.allow(sparhafen(), &[JOINT, SECOND]).await, json!({ "bank": "Sparhafen 2", "known": "2" }));
    let state = set.settled().await;
    let banks: Vec<_> = ["Gemeinsam", "Alex", "Mara"].map(|name| named(&state["accounts"], name)["bank"].clone()).into();
    assert_eq!(banks, ["Sparhafen", "Sparhafen", "Sparhafen 2"]);
    assert_eq!(state["bookings"].as_array().unwrap().len(), 6);

    let before = [set.times("GET /accounts/first/balances"), set.times("GET /accounts/second/balances")];
    for bank in ["Sparhafen%202", "Sparhafen", "Sparhafen%202"] {
        set.c.ok("POST", &format!("/banks/{bank}/fetch"), json!({ "since": 0 })).await;
    }
    assert_eq!([set.times("GET /accounts/first/balances"), set.times("GET /accounts/second/balances")], [before[0] + 1, before[1] + 2]);
    let state = set.c.state().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), state["bookings"].as_array().unwrap().len()), (3, 6));
    assert_eq!(named(&state["accounts"], "Gemeinsam")["bank"], "Sparhafen");

    set.c.act(json!({ "do": "dropBank", "name": "Sparhafen" })).await;
    set.c.ok("POST", "/banks/Sparhafen%202/fetch", json!({ "since": 0 })).await;
    let state = set.c.state().await;
    assert_eq!(
        (&named(&state["accounts"], "Gemeinsam")["bank"], state["bookings"].as_array().unwrap().len()),
        (&json!("Sparhafen 2"), 6),
        "the login that is left takes it on"
    );

    set.c.act(json!({ "do": "deleteAccount", "id": named(&state["accounts"], "Gemeinsam")["id"] })).await;
    set.c.ok("POST", "/banks/Sparhafen%202/fetch", json!({ "since": 0 })).await;
    assert_eq!(set.c.state().await["accounts"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_card_is_known_as_one_unless_the_user_has_said_otherwise() {
    let set = Set::new().await;
    deliver(&set.fake, "card");
    let mut new = session("s", "card");
    new["accounts"][0]["product"] = json!("Gold");
    new["accounts"][0]["cash_account_type"] = json!("CARD");
    set.fake.answer("POST /sessions", new);
    let state = set.start(sparhafen()).await;
    set.confirmed(&format!("state={state}&code=c")).await;
    let id = named(&set.settled().await["accounts"], "Gold")["id"].clone();
    let fetched = async || {
        set.c.ok("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
        set.c.account("Gold").await["sort"].clone()
    };
    assert_eq!(fetched().await, "kreditkarte");
    set.c.app.db().execute("UPDATE account SET sort = NULL, kind = NULL", []).unwrap();
    assert_eq!(fetched().await, "kreditkarte", "one from before sorts were known");
    set.c.act(json!({ "do": "patchAccount", "id": id, "sort": "guthabenkarte" })).await;
    assert_eq!(fetched().await, "guthabenkarte");
}

#[tokio::test]
async fn an_account_that_joins_later_brings_its_whole_past() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    deliver(&set.fake, "joint");
    set.allow(sparhafen(), &[FIRST]).await;
    set.settled().await;
    assert_eq!(set.allow(json!({ "renew": "Sparhafen", "address": HOME }), &[FIRST, JOINT]).await, json!({ "bank": "Sparhafen", "known": "1" }));
    let state = set.settled().await;
    let first = |uid: &str| {
        set.fake.asked().into_iter().filter(|a| a.what == format!("GET /accounts/{uid}/transactions")).map(|a| a.query).rfind(|q| !q.contains("key")).unwrap()
    };
    assert_eq!(first("joint"), "strategy=longest");
    assert!(first("first").starts_with("date_from=20"));
    assert_eq!(state["bookings"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn an_account_the_bank_refused_is_asked_for_the_same_time_again() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    set.fake.refuse("GET /accounts/joint/balances", 503);
    set.allow(sparhafen(), &[FIRST, JOINT]).await;
    let state = set.settled().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), &state["banks"][0]["trouble"]), (1, &json!("service_down")));
    deliver(&set.fake, "joint");
    set.c.ok("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
    let asked: Vec<String> = set.fake.asked().into_iter().filter(|a| a.what.ends_with("/transactions")).map(|a| a.query).collect();
    assert!(asked.contains(&"strategy=longest".to_owned()) && asked.iter().any(|q| q.starts_with("date_from=20")), "{asked:?}");
    assert_eq!(set.c.state().await["banks"][0]["trouble"], Value::Null);
}

#[tokio::test]
async fn an_account_that_a_new_consent_leaves_out_is_cut_off_and_finds_back() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    deliver(&set.fake, "joint");
    set.allow(sparhafen(), &[FIRST, JOINT]).await;
    set.settled().await;
    let renew = json!({ "renew": "Sparhafen", "address": HOME });
    set.allow(renew.clone(), &[FIRST]).await;
    let state = set.settled().await;
    let connected = |state: &Value| ["Alex", "Gemeinsam"].map(|name| named(&state["accounts"], name)["connected"].as_bool().unwrap());
    assert_eq!(connected(&state), [true, false]);
    set.allow(renew, &[FIRST, JOINT]).await;
    let state = set.settled().await;
    assert_eq!((connected(&state), state["bookings"].as_array().unwrap().len()), ([true, true], 4));
}

#[tokio::test]
async fn a_consent_that_has_brought_nothing_yet_is_replaced_by_the_next() {
    let set = Set::new().await;
    set.fake.refuse("GET /accounts/first/balances", 503);
    set.allow(sparhafen(), &[FIRST]).await;
    set.settled().await;
    deliver(&set.fake, "first");
    assert_eq!(set.allow(sparhafen(), &[FIRST]).await, json!({ "bank": "Sparhafen", "known": "0" }));
    let state = set.settled().await;
    assert_eq!((state["banks"].as_array().unwrap().len(), state["accounts"].as_array().unwrap().len()), (1, 1));
}

#[tokio::test]
async fn an_account_of_an_earlier_login_does_not_count_as_connected_by_the_name() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    deliver(&set.fake, "second");
    set.allow(sparhafen(), &[FIRST]).await;
    set.settled().await;
    set.c.act(json!({ "do": "dropBank", "name": "Sparhafen" })).await;
    set.allow(sparhafen(), &[SECOND]).await;
    let state = set.settled().await;
    let of = |name: &str| (named(&state["accounts"], name)["bank"].clone(), named(&state["accounts"], name)["connected"].clone());
    assert_eq!([of("Alex"), of("Mara")], [(json!("Sparhafen"), json!(false)), (json!("Sparhafen"), json!(true))]);
}

#[tokio::test]
async fn a_booking_without_a_name_is_the_same_in_a_file_and_at_the_bank() {
    let line = |words: &[&str]| {
        format!(
            "<Ntry><Amt Ccy=\"EUR\">7.90</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>2026-12-04</Dt></BookgDt><AddtlNtryInf>Entgelt</AddtlNtryInf><NtryDtls><TxDtls><RmtInf>{}</RmtInf></TxDtls></NtryDtls></Ntry>",
            words.iter().map(|w| format!("<Ustrd>{w}</Ustrd>")).collect::<String>()
        )
    };
    let fees: [&[&str]; 3] = [&[], &["Kontofuehrung"], &["Kontofuehrung", "Dezember 2026"]];
    for words in fees {
        for file_first in [true, false] {
            let set = Set::new().await;
            deliver(&set.fake, "first");
            let mut fee = booking(Value::Null, "BOOK", "DBIT", "7.90", json!("2026-12-04"), "");
            fee["remittance_information"] = json!(words);
            fee["bank_transaction_code"] = json!({ "description": "Entgelt" });
            set.fake.answer("GET /accounts/first/transactions", json!({ "continuation_key": null, "transactions": [fee] }));
            let file =
                format!("<Document><BkToCstmrStmt><Stmt><Acct><Id><IBAN>{}</IBAN></Id></Acct>{}</Stmt></BkToCstmrStmt></Document>", FIRST[2], line(words));
            if file_first {
                set.c.file("name=Giro", file.as_bytes()).await;
            }
            set.allow(sparhafen(), &[FIRST]).await;
            set.settled().await;
            if !file_first {
                set.c.file("name=Giro", file.as_bytes()).await;
            }
            assert_eq!(set.c.bookings().await.len(), 1, "{words:?}, file first: {file_first}");
        }
    }
}

#[tokio::test]
async fn a_statement_with_its_number_makes_an_account_kept_by_hand_that_of_the_bank() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    let shop = booking(json!("r1"), "BOOK", "DBIT", "20.00", json!("2026-12-03"), "KIOSK 12");
    set.fake.answer("GET /accounts/first/transactions", json!({ "continuation_key": null, "transactions": [shop] }));
    set.c.act(json!({ "do": "addAccount", "name": "Giro", "balance": 10000 })).await;
    let giro = set.c.account("Giro").await["id"].as_str().unwrap().to_owned();
    set.c.act(json!({ "do": "addBooking", "name": "Kiosk", "amount": -2000, "day": "2026-12-03", "account": giro, "category": "Freizeit" })).await;
    let file = format!(
        "<Document><BkToCstmrStmt><Stmt><Acct><Id><IBAN>{}</IBAN></Id></Acct><Ntry><Amt Ccy=\"EUR\">20.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>2026-12-03</Dt></BookgDt><NtryDtls><TxDtls><RltdPties><Cdtr><Nm>KIOSK 12</Nm></Cdtr></RltdPties></TxDtls></NtryDtls></Ntry></Stmt></BkToCstmrStmt></Document>",
        FIRST[2]
    );
    set.c.file(&format!("account={giro}"), file.as_bytes()).await;
    set.allow(sparhafen(), &[FIRST]).await;
    let state = set.settled().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), state["bookings"].as_array().unwrap().len()), (1, 1));
    assert_eq!((&state["accounts"][0]["connected"], &state["bookings"][0]["category"]), (&json!(true), &json!("Freizeit")));
}

#[tokio::test]
async fn two_fees_of_one_amount_on_one_day_stay_two() {
    let set = Set::new().await;
    deliver(&set.fake, "first");
    let fee = |about: &str| {
        let mut fee = booking(Value::Null, "BOOK", "DBIT", "7.90", json!("2026-12-04"), "");
        fee["remittance_information"] = json!([about]);
        fee
    };
    set.fake.answer("GET /accounts/first/transactions", json!({ "continuation_key": null, "transactions": [fee("Karte"), fee("Konto")] }));
    set.allow(sparhafen(), &[FIRST]).await;
    set.settled().await;
    set.c.ok("POST", "/banks/Sparhafen/fetch", json!({ "since": 0 })).await;
    assert_eq!(set.c.bookings().await.len(), 2);
}

#[tokio::test]
async fn the_euro_stays_the_main_currency_whatever_the_bank_lists_first() {
    let set = Set::new().await;
    set.fake.answer_text(
        "GET /stats/eurofxref/eurofxref-daily.xml",
        "<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='1.25'/></Cube></Cube></Envelope>",
    );
    deliver(&set.fake, "first");
    deliver(&set.fake, "joint");
    let money = |currency: &str, amount: &str| json!({ "balance_amount": { "currency": currency, "amount": amount }, "balance_type": "CLBD", "reference_date": "2026-12-22" });
    set.fake.answer("GET /accounts/joint/balances", json!({ "balances": [money("USD", "50")] }));
    set.fake.answer("GET /accounts/joint/transactions", json!({ "continuation_key": null, "transactions": [] }));
    let mut both = session("s1", "first");
    both["accounts"] = json!([
        { "uid": "joint", "identification_hash": "hj", "account_id": null, "product": "Dollars", "currency": "USD" },
        { "uid": "first", "identification_hash": "ha", "account_id": null, "product": "Giro", "currency": "EUR" },
    ]);
    set.fake.answer("POST /sessions", both);
    let state = set.start(sparhafen()).await;
    set.confirmed(&format!("state={state}&code=c1")).await;
    let state = set.settled().await;
    assert_eq!(state["currency"], "EUR");
    assert_eq!((&named(&state["accounts"], "Giro")["balance"], &named(&state["accounts"], "Dollars")["balance"]), (&json!(50000), &json!(4000)));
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
    set.fake.answer("GET /accounts/u1/balances", json!({ "balances": [money("USD", "50"), money("EUR", "100")] }));
    let mut dollars = booking(json!("7"), "BOOK", "DBIT", "12.50", json!("2026-12-03"), "Diner");
    dollars["transaction_amount"]["currency"] = json!("USD");
    set.fake.answer("GET /accounts/u1/transactions", json!({ "continuation_key": null, "transactions": [dollars] }));
    let state = set.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    set.confirmed(&format!("state={state}&code=c1")).await;
    let all = set.settled().await;
    assert_eq!((&named(&all["accounts"], "Girokonto")["balance"], &named(&all["bookings"], "Diner")["amount"]), (&json!(14000), &json!(-1000)));
}

#[tokio::test]
async fn only_the_owner_sets_up_the_service() {
    let set = Set::connected().await;
    let mara = set.c.locked("correct horse").await.invites("Mara", &[]).await;
    for (method, body) in [("PUT", json!({ "app": "a", "key": "b", "address": HOME })), ("DELETE", Value::Null)] {
        assert_eq!(mara.send(method, "/enable", body).await, (StatusCode::FORBIDDEN, json!({ "error": "owner_only" })), "{method}");
    }
    assert_eq!(mara.ok("GET", "/enable", Value::Null).await, json!({ "ready": true }));
}

#[tokio::test]
async fn two_people_with_one_shared_account_both_have_it_as_their_own() {
    let Set { c, fake, key } = Set::connected().await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    let list = mara.ok("GET", "/enable/banks", Value::Null).await;
    assert_eq!(named(&list, "Sparhafen")["connected"], Value::Null);
    let renew = mara.send("POST", "/enable/start", json!({ "renew": "Sparhafen", "address": HOME })).await;
    assert_eq!(renew, (StatusCode::NOT_FOUND, json!({ "error": "not_found" })));

    fake.answer("POST /sessions", session("s2", "u2"));
    deliver(&fake, "u2");
    let hers = Set { c: mara, fake, key };
    let state = hers.start(json!({ "bank": "Sparhafen", "country": "DE", "address": HOME })).await;
    assert_eq!(hers.confirmed(&format!("state={state}&code=c2")).await["bank"], "Sparhafen");
    let state = hers.settled().await;
    let hers = hers.c;
    assert_eq!((state["accounts"].as_array().unwrap().len(), state["banks"][0]["name"].as_str()), (1, Some("Sparhafen")));
    assert_eq!(state["accounts"][0]["holder"], hers.id().await);
    let his = owner.state().await;
    assert_eq!((his["accounts"].as_array().unwrap().len(), &his["accounts"][0]["holder"], &his["accounts"][0]["connected"]), (1, &json!("1"), &json!(true)));
}

#[tokio::test]
async fn a_bank_from_a_backup_without_access_cannot_be_renewed() {
    let set = Set::connected().await;
    set.c.app.db().execute("UPDATE bank SET access = NULL", []).unwrap();
    let (_, answer) = set.c.send("POST", "/enable/start", json!({ "renew": "Sparhafen", "address": HOME })).await;
    assert_eq!(answer, json!({ "error": "access_missing" }));
}

#[tokio::test]
async fn bookings_whose_pages_go_round_in_circles_are_left_out() {
    let set = Set::connected().await;
    set.fake.answer("GET /accounts/u1/transactions?continuation_key=next", json!({ "continuation_key": "next", "transactions": [] }));
    let sent = tokio::time::timeout(std::time::Duration::from_secs(20), set.c.send("POST", "/banks/Sparhafen/fetch", json!({}))).await;
    assert_eq!(sent.expect("an end").1, json!({ "error": "service_unclear" }));
}

#[tokio::test]
async fn a_consent_only_goes_to_the_bank_it_was_asked_for() {
    let set = Set::connected().await;
    let sealed = || set.c.app.db().query_row("SELECT access FROM bank", [], |r| r.get::<_, Vec<u8>>(0)).unwrap();
    let before = sealed();
    let state = set.start(json!({ "renew": "Sparhafen", "address": HOME })).await;
    set.c.app.db().execute("UPDATE bank SET way = 'fints'", []).unwrap();
    assert_eq!(set.confirmed(&format!("state={state}&code=c2")).await, json!({ "error": "not_found" }));
    set.c.app.db().execute("UPDATE bank SET way = 'enable'", []).unwrap();

    let state = set.start(json!({ "renew": "Sparhafen", "address": HOME })).await;
    let (held, asked) = (set.fake.hold().await, set.times("POST /sessions"));
    let query = format!("state={state}&code=c3");
    let meanwhile = async {
        while set.times("POST /sessions") == asked {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        set.c.app.db().execute("INSERT OR REPLACE INTO setting VALUES ('restored', '5')", []).unwrap();
        drop(held);
    };
    assert_eq!(tokio::join!(set.confirmed(&query), meanwhile).0, json!({ "error": "authorization_failed" }));
    assert_eq!(sealed(), before);
}

/// The other person at the app of this set, with the owner signed in too.
async fn beside_the_owner() -> (Client, Set) {
    let Set { c, fake, key } = Set::new().await;
    let owner = c.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    (owner, Set { c: mara, fake, key })
}

#[tokio::test]
async fn nothing_is_asked_of_the_bank_before_the_app_confirms_the_return() {
    let set = Set::new().await;
    assert_eq!(set.confirm("123456").await, json!({ "error": "authorization_failed" }));
    let state = set.start(sparhafen()).await;
    assert_eq!(set.c.state().await["consent"], Value::Null);
    let code = set.arrived(&format!("state={state}&code=c1")).await;
    assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
    assert_eq!((set.times("POST /sessions"), &set.c.state().await["consent"]), (0, &json!("Sparhafen")));

    assert_eq!(set.back(&format!("state={state}&code=c2")).await, "/?trouble=authorization_failed");
    assert_eq!(set.confirm(&code).await, json!({ "bank": "Sparhafen", "known": "0" }));
    assert_eq!(serde_json::from_str::<Value>(&set.fake.last("POST /sessions").body).unwrap(), json!({ "code": "c1" }));
    assert_eq!(set.c.state().await["consent"], Value::Null);
    assert_eq!(set.confirm(&code).await, json!({ "error": "authorization_failed" }));
}

#[tokio::test]
async fn a_link_that_somebody_else_opened_connects_nothing() {
    let (owner, hers) = beside_the_owner().await;
    let state = hers.start(sparhafen()).await;
    let code = hers.arrived(&format!("state={state}&code=c1")).await;
    assert_eq!(owner.state().await["consent"], Value::Null);
    let (_, answer) = owner.send("POST", "/enable/confirm", json!({ "code": code })).await;
    assert_eq!(answer, json!({ "error": "authorization_failed" }));
    assert_eq!((hers.times("POST /sessions"), &hers.c.state().await["banks"]), (0, &json!([])));
}

#[tokio::test]
async fn whoever_started_cannot_guess_the_code_of_the_other_browser() {
    let (_, hers) = beside_the_owner().await;
    let state = hers.start(sparhafen()).await;
    let code = hers.arrived(&format!("state={state}&code=c1")).await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..4 {
        assert_eq!(hers.confirm(wrong).await, json!({ "error": "confirmation_wrong" }));
    }
    assert_eq!(hers.confirm(wrong).await, json!({ "error": "authorization_failed" }));
    assert_eq!(hers.confirm(&code).await, json!({ "error": "authorization_failed" }));
    assert_eq!((hers.times("POST /sessions"), &hers.c.state().await["consent"]), (0, &Value::Null));
}

#[tokio::test]
async fn a_return_that_nobody_confirms_runs_out() {
    let set = Set::new().await;
    let state = set.start(sparhafen()).await;
    let code = set.arrived(&format!("state={state}&code=c1")).await;
    set.c.app.db().execute("UPDATE consent SET until = '2026-01-01T10:00:00Z'", []).unwrap();
    assert_eq!(set.c.state().await["consent"], Value::Null);
    assert_eq!(set.confirm(&code).await, json!({ "error": "authorization_failed" }));
    assert_eq!(set.times("POST /sessions"), 0);
}

#[tokio::test]
async fn a_consent_that_was_under_way_during_an_update_still_arrives() {
    let set = Set::new().await;
    let state = set.start(sparhafen()).await;
    set.c.app.db().execute("UPDATE consent SET bank = ''", []).unwrap();
    let code = set.arrived(&format!("state={state}&code=c1")).await;
    assert_eq!(set.c.state().await["consent"], "");
    assert_eq!(set.confirm(&code).await["bank"], "Sparhafen");
}

/// What a bank sends of a card payment: nobody is paid, and the shop is only in
/// the text.
fn by_card(reference: &str, amount: &str, lines: &[&str]) -> Value {
    let mut paid = booking(json!(reference), "BOOK", "DBIT", amount, json!("2026-12-04"), "");
    paid["creditor"] = Value::Null;
    paid["debtor"] = json!({ "name": "Mara Muster" });
    paid["remittance_information"] = json!(lines);
    paid
}

fn placed(state: &Value, amount: i64) -> Value {
    state["bookings"].as_array().unwrap().iter().find(|b| b["amount"] == amount).unwrap_or_else(|| panic!("{amount} in {}", state["bookings"]))["category"]
        .clone()
}

#[tokio::test]
async fn bookings_find_their_category_whichever_comes_first_the_bank_or_the_categories() {
    for bank_first in [true, false] {
        let set = if bank_first { Set::empty().await } else { Set::new().await };
        set.fake.answer(
            "GET /accounts/first/transactions",
            json!({ "continuation_key": null, "transactions": [
                booking(json!("1"), "BOOK", "DBIT", "10.00", json!("2026-12-01"), "REWE Markt GmbH"),
                booking(json!("2"), "BOOK", "DBIT", "20.00", json!("2026-12-02"), "ALDI SUED SAGT DANKE"),
                booking(json!("3"), "BOOK", "CRDT", "3000.00", json!("2026-12-03"), "Muster Werke AG"),
            ] }),
        );
        set.fake.answer("GET /accounts/first/balances", json!({ "balances": [] }));
        set.allow(sparhafen(), &[FIRST]).await;
        set.settled().await;
        if bank_first {
            set.c.act(json!({ "do": "start", "categories": common::categories() })).await;
        }
        let state = set.c.state().await;
        assert_eq!([-1000, -2000, 300_000].map(|amount| placed(&state, amount)), ["Lebensmittel", "Lebensmittel", "Einkommen"], "bank first: {bank_first}");
    }
}

#[tokio::test]
async fn a_shop_that_only_the_text_names_is_known_as_well() {
    let set = Set::new().await;
    set.fake.answer("GET /accounts/first/balances", json!({ "balances": [] }));
    set.fake.answer(
        "GET /accounts/first/transactions",
        json!({ "continuation_key": null, "transactions": [
            by_card("1", "10.00", &["POS 10,00 AT D5 03.12. 18:32", "REWE SAGT DANKE 4711"]),
            by_card("2", "20.00", &["Bezahlung Karte", "MC/000008123", "ALDI SUED 0815 MUSTERSTADT"]),
            by_card("3", "30.00", &["01ALDI SUED", "02End-to-End-Ref.:", "03nicht angegeben"]),
            by_card("4", "40.00", &["Kartenzahlung", "Lotte Muster"]),
        ] }),
    );
    set.allow(sparhafen(), &[FIRST]).await;
    let state = set.settled().await;
    assert_eq!([-1000, -2000, -3000].map(|amount| placed(&state, amount)), ["Lebensmittel", "Lebensmittel", "Lebensmittel"]);
    assert_eq!(placed(&state, -4000), Value::Null, "a shop nobody knows");
}
