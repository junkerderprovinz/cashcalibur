mod common;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::{Client, Console};
use passkey_authenticator::{Authenticator, UiHint, UserCheck, UserValidationMethod};
use passkey_client::{DefaultClientData, DefaultClientDataWithCustomHash};
use passkey_types::Passkey;
use passkey_types::ctap2::{Aaguid, Ctap2Error};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const OWNERS: &str = "correct horse battery";
const HOST: &str = "money.example";

/// Somebody who always touches the sensor.
struct Finger;

#[async_trait]
impl UserValidationMethod for Finger {
    type PasskeyItem = Passkey;

    async fn check_user<'a>(&self, _: UiHint<'a, Passkey>, _: bool, _: bool) -> Result<UserCheck, Ctap2Error> {
        Ok(UserCheck { presence: true, verification: true })
    }

    fn is_presence_enabled(&self) -> bool {
        true
    }

    fn is_verification_enabled(&self) -> Option<bool> {
        Some(true)
    }
}

/// A phone that holds one passkey and answers as its browser would.
type Phone = passkey_client::Client<Option<Passkey>, Finger, passkey_crypto::AvailableBackend, public_suffix::PublicSuffixList, ()>;

fn phone() -> Phone {
    passkey_client::Client::new(Authenticator::new(Aaguid::new_empty(), None, Finger, passkey_crypto::AvailableBackend))
}

/// Sends a request the way a browser at this address does.
async fn at(address: &str, c: &Client, method: &str, path: &str, body: Value) -> (u16, Value) {
    let (scheme, host) = address.split_once("://").unwrap();
    let headers = [("content-type", "application/json"), ("host", host), ("x-forwarded-proto", scheme), ("origin", address)];
    let (status, _, answer) = c.asking(method, &format!("/signin/v1/{path}"), &headers, body.to_string().into_bytes()).await;
    (status.as_u16(), serde_json::from_slice(&answer).unwrap())
}

async fn https(c: &Client, method: &str, path: &str, body: Value) -> (u16, Value) {
    at(&format!("https://{HOST}"), c, method, path, body).await
}

/// Runs a command at the https address.
async fn act(c: &Client, command: Value) -> Value {
    let headers = [("content-type", "application/json"), ("host", HOST), ("x-forwarded-proto", "https")];
    let body = json!({ "since": 0, "command": command }).to_string().into_bytes();
    let (status, _, answer) = c.asking("POST", "/do", &headers, body).await;
    assert_eq!(status, 200);
    serde_json::from_slice::<Value>(&answer).unwrap()["result"].clone()
}

fn no(status: u16, code: &str) -> (u16, Value) {
    (status, json!({ "error": code }))
}

fn origin() -> Url {
    Url::parse(&format!("https://{HOST}")).unwrap()
}

/// An owner signed in at the https address.
async fn owner() -> Client {
    let c = Client::new().await;
    c.locked(OWNERS).await;
    let owner = c.guest();
    assert_eq!(https(&owner, "POST", "login", json!({ "password": OWNERS })).await.0, 200);
    owner
}

/// Makes a passkey on the phone and returns the browser's answer.
async fn made(phone: &mut Phone, options: Value) -> Value {
    let made = phone.register(&origin(), serde_json::from_value(options).unwrap(), DefaultClientData).await.unwrap();
    serde_json::to_value(made).unwrap()
}

async fn add(c: &Client, phone: &mut Phone, name: &str) -> String {
    let (status, options) = https(c, "POST", "me/passkeys/options", json!({})).await;
    assert_eq!(status, 200, "{options}");
    let credential = made(phone, options).await;
    let (status, answer) = https(c, "POST", "me/passkeys", json!({ "name": name, "credential": credential })).await;
    assert_eq!(status, 200, "{answer}");
    answer["id"].as_str().unwrap().to_owned()
}

/// Asks for a challenge and has the phone sign it.
async fn signed(c: &Client, phone: &mut Phone) -> Value {
    let (status, options) = https(c, "POST", "login/passkey/options", json!({})).await;
    assert_eq!(status, 200, "{options}");
    let answer = phone.authenticate(&origin(), serde_json::from_value(options).unwrap(), DefaultClientData).await.unwrap();
    serde_json::to_value(answer).unwrap()
}

#[tokio::test]
async fn a_passkey_signs_in_without_password_and_code() {
    let owner = owner().await;
    let mut phone = phone();
    assert_eq!(https(&owner, "GET", "options", Value::Null).await.1["passkeys"], false);
    let (_, options) = https(&owner, "POST", "me/passkeys/options", json!({})).await;
    let wanted = &options["publicKey"];
    assert_eq!((&wanted["rp"]["id"], &wanted["authenticatorSelection"]["userVerification"]), (&json!(HOST), &json!("required")));
    assert_eq!((&wanted["authenticatorSelection"]["residentKey"], &wanted["authenticatorSelection"]["requireResidentKey"]), (&json!("required"), &json!(true)));
    let id = add(&owner, &mut phone, "Telefon").await;
    assert_eq!(https(&owner, "GET", "options", Value::Null).await.1["passkeys"], true);

    let guest = owner.guest();
    let answer = signed(&guest, &mut phone).await;
    let (status, answer) = https(&guest, "POST", "login/passkey", answer).await;
    assert_eq!((status, &answer["visitor"]), (200, &json!({ "account": "1", "role": "admin", "via": "passkey" })));
    let (status, me) = https(&guest, "GET", "me", Value::Null).await;
    assert_eq!((status, &me["via"], &me["fresh"]), (200, &json!("passkey"), &json!(true)));

    let list = https(&owner, "GET", "me/passkeys", Value::Null).await.1["passkeys"].clone();
    assert_eq!((&list[0]["id"], &list[0]["name"], &list[0]["rpID"], &list[0]["here"]), (&json!(id), &json!("Telefon"), &json!(HOST), &json!(true)));
    assert!(list[0]["created"].is_string() && list[0]["used"].is_string() && list[0]["synced"].is_boolean(), "{list}");
}

#[tokio::test]
async fn a_signed_challenge_counts_once_and_only_where_it_was_asked_for() {
    let owner = owner().await;
    let mut phone = phone();
    add(&owner, &mut phone, "Telefon").await;
    let guest = owner.guest();
    let answer = signed(&guest, &mut phone).await;
    assert_eq!(https(&owner.guest(), "POST", "login/passkey", answer.clone()).await, no(401, "passkeyRefused"));

    let thief = guest.copy();
    assert_eq!(https(&guest, "POST", "login/passkey", answer.clone()).await.0, 200);
    assert_eq!(https(&thief, "POST", "login/passkey", answer.clone()).await, no(401, "passkeyRefused"));

    let other = owner.guest();
    https(&other, "POST", "login/passkey/options", json!({})).await;
    assert_eq!(https(&other, "POST", "login/passkey", answer).await, no(401, "passkeyRefused"));
}

#[tokio::test]
async fn a_forged_answer_is_refused() {
    let owner = owner().await;
    let mut phone = phone();
    add(&owner, &mut phone, "Telefon").await;
    let guest = owner.guest();
    let mut answer = signed(&guest, &mut phone).await;
    let signature = answer["response"]["signature"].as_str().unwrap().to_owned();
    answer["response"]["signature"] = json!(signature.replacen(&signature[10..12], if &signature[10..12] == "AA" { "BB" } else { "AA" }, 1));
    assert_eq!(https(&guest, "POST", "login/passkey", answer.clone()).await, no(401, "passkeyRefused"));
    https(&guest, "POST", "login/passkey/options", json!({})).await;
    assert_eq!(https(&guest, "POST", "login/passkey", json!({ "id": "x" })).await, no(401, "passkeyRefused"));

    let mut answer = signed(&guest, &mut phone).await;
    answer["response"]["userHandle"] = json!("c29tZWJvZHkgZWxzZQ");
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await, no(401, "passkeyUnknown"));
}

#[tokio::test]
async fn passkeys_need_a_name_of_their_own_and_https() {
    let owner = Client::new().await.locked(OWNERS).await;
    for address in ["http://money.example", "https://192.168.1.5:4480", "https://[fd00::1]:4480", "http://tower:4480"] {
        let refused = no(409, "passkeysUnavailable");
        assert_eq!(at(address, &owner.guest(), "POST", "login/passkey/options", json!({})).await, refused, "{address}");
        let here = owner.guest();
        assert_eq!(at(address, &here, "POST", "login", json!({ "password": OWNERS })).await.0, 200, "{address}");
        assert_eq!(at(address, &here, "POST", "me/passkeys/options", json!({})).await, refused, "{address}");
        assert_eq!(at(address, &here, "GET", "options", Value::Null).await.1["passkeys"], false, "{address}");
    }
    let here = owner.guest();
    at("http://localhost:4480", &here, "POST", "login", json!({ "password": OWNERS })).await;
    let (status, options) = at("http://localhost:4480", &here, "POST", "me/passkeys/options", json!({})).await;
    assert_eq!((status, &options["publicKey"]["rp"]["id"]), (200, &json!("localhost")));
}

#[tokio::test]
async fn a_proxy_may_keep_the_port_of_the_address_to_itself() {
    let owner = owner().await;
    let mut phone = phone();
    let seen = Url::parse(&format!("https://{HOST}:8443")).unwrap();
    let (_, options) = https(&owner, "POST", "me/passkeys/options", json!({})).await;
    let made = phone.register(&seen, serde_json::from_value(options).unwrap(), DefaultClientData).await.unwrap();
    let (status, answer) = https(&owner, "POST", "me/passkeys", json!({ "name": "Telefon", "credential": made })).await;
    assert_eq!(status, 200, "{answer}");

    let guest = owner.guest();
    let (_, options) = https(&guest, "POST", "login/passkey/options", json!({})).await;
    let mut signed = json!(phone.authenticate(&seen, serde_json::from_value(options).unwrap(), DefaultClientData).await.unwrap());
    let client = URL_SAFE_NO_PAD.decode(signed["response"]["clientDataJSON"].as_str().unwrap()).unwrap();
    let elsewhere = String::from_utf8(client).unwrap().replace(HOST, "other.example");
    let right = signed.clone();
    signed["response"]["clientDataJSON"] = json!(URL_SAFE_NO_PAD.encode(elsewhere));
    assert_eq!(https(&guest, "POST", "login/passkey", signed).await, no(401, "passkeyRefused"));
    assert_eq!(https(&guest, "POST", "login/passkey", right).await.0, 200);
}

#[tokio::test]
async fn a_passkey_used_in_a_frame_of_another_website_is_turned_down() {
    let owner = owner().await;
    let mut phone = phone();
    add(&owner, &mut phone, "Telefon").await;
    for (framed, status) in [(true, 401), (false, 200)] {
        let guest = owner.guest();
        let (_, options) = https(&guest, "POST", "login/passkey/options", json!({})).await;
        let said =
            json!({ "type": "webauthn.get", "challenge": options["publicKey"]["challenge"], "origin": format!("https://{HOST}"), "crossOrigin": framed });
        let said = said.to_string();
        let hash = DefaultClientDataWithCustomHash(Sha256::digest(&said).to_vec());
        let mut signed = json!(phone.authenticate(&origin(), serde_json::from_value(options).unwrap(), hash).await.unwrap());
        signed["response"]["clientDataJSON"] = json!(URL_SAFE_NO_PAD.encode(said));
        assert_eq!(https(&guest, "POST", "login/passkey", signed).await.0, status, "{framed}");
    }
}

#[tokio::test]
async fn a_long_name_for_a_new_passkey_is_cut() {
    let owner = owner().await;
    add(&owner, &mut phone(), &format!(" {}", "ä".repeat(86))).await;
    add(&owner, &mut phone(), "  ").await;
    let list = https(&owner, "GET", "me/passkeys", Value::Null).await.1["passkeys"].clone();
    assert_eq!((&list[0]["name"], &list[1]["name"]), (&json!("ä".repeat(64)), &json!("Passkey")));
}

#[tokio::test]
async fn a_new_passkey_wants_a_sign_in_from_moments_ago() {
    let owner = owner().await;
    let (_, options) = https(&owner, "POST", "me/passkeys/options", json!({})).await;
    let credential = made(&mut phone(), options).await;
    owner.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
    let again = (403, json!({ "error": "signInAgain", "askPassword": true }));
    assert_eq!(https(&owner, "POST", "me/passkeys/options", json!({})).await, again);
    assert_eq!(https(&owner, "POST", "me/passkeys", json!({ "name": "x", "credential": credential })).await, again);
}

#[tokio::test]
async fn a_passkey_goes_only_after_a_sign_in_from_moments_ago() {
    let owner = owner().await;
    let path = format!("me/passkeys/{}", add(&owner, &mut phone(), "Telefon").await);
    owner.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
    assert_eq!(https(&owner, "DELETE", &path, json!({})).await, (403, json!({ "error": "signInAgain", "askPassword": true })));
    https(&owner, "POST", "me/confirm", json!({ "password": OWNERS })).await;
    assert_eq!(https(&owner, "DELETE", &path, json!({})).await, (200, json!({})));
}

#[tokio::test]
async fn passkeys_belong_to_one_person() {
    let owner = owner().await;
    let code = act(&owner, json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    owner.accept(&code, "mara mag meer").await;
    let mara = owner.guest();
    https(&mara, "POST", "login", json!({ "password": "mara mag meer" })).await;
    let (mut mine, mut hers) = (phone(), phone());
    let id = add(&owner, &mut mine, "Telefon").await;
    add(&mara, &mut hers, "").await;

    let list = https(&mara, "GET", "me/passkeys", Value::Null).await.1["passkeys"].clone();
    assert_eq!((list.as_array().unwrap().len(), &list[0]["name"]), (1, &json!("Passkey")));
    let path = format!("me/passkeys/{id}");
    assert_eq!(https(&mara, "PATCH", &path, json!({ "name": "Meins" })).await, no(404, "notFound"));
    assert_eq!(https(&mara, "DELETE", &path, json!({})).await, no(404, "notFound"));

    // A challenge handed to one person makes no passkey for the other.
    let (_, options) = https(&owner, "POST", "me/passkeys/options", json!({})).await;
    let credential = made(&mut phone(), options).await;
    assert_eq!(https(&mara, "POST", "me/passkeys", json!({ "name": "x", "credential": credential })).await, no(401, "passkeyRefused"));

    let guest = owner.guest();
    let answer = signed(&guest, &mut hers).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await.1["visitor"]["name"], "Mara");
    act(&owner, json!({ "do": "dropPerson", "person": "2" })).await;
    let answer = signed(&guest, &mut hers).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await, no(401, "passkeyUnknown"));
}

#[tokio::test]
async fn a_passkey_gets_another_name_and_goes() {
    let owner = owner().await;
    let mut phone = phone();
    let path = format!("me/passkeys/{}", add(&owner, &mut phone, "Telefon").await);
    assert_eq!(https(&owner, "PATCH", &path, json!({ "name": " " })).await, no(400, "nameInvalid"));
    assert_eq!(https(&owner, "PATCH", &path, json!({ "name": "a".repeat(65) })).await, no(400, "nameInvalid"));
    https(&owner, "PATCH", &path, json!({ "name": " Altes Telefon " })).await;
    assert_eq!(https(&owner, "GET", "me/passkeys", Value::Null).await.1["passkeys"][0]["name"], "Altes Telefon");
    assert_eq!(https(&owner, "DELETE", &path, json!({})).await, (200, json!({})));
    assert_eq!(https(&owner, "DELETE", &path, json!({})).await, no(404, "notFound"));
    let guest = owner.guest();
    let answer = signed(&guest, &mut phone).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await, no(401, "passkeyUnknown"));
}

#[tokio::test]
async fn a_reset_takes_the_owners_passkeys_and_leaves_the_partners() {
    let console = Console::open();
    let owner = owner().await;
    let code = act(&owner, json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    owner.accept(&code, "mara mag meer").await;
    let mara = owner.guest();
    https(&mara, "POST", "login", json!({ "password": "mara mag meer" })).await;
    let (mut mine, mut hers) = (phone(), phone());
    add(&owner, &mut mine, "Telefon").await;
    add(&mara, &mut hers, "Ihres").await;

    let guest = owner.guest();
    https(&guest, "POST", "reset-code", json!({})).await;
    let answer = https(&guest, "POST", "reset", json!({ "code": console.codes()[0], "password": "brand new words" })).await.1;
    assert_eq!(answer["removed"]["passkeys"], 1);
    let answer = signed(&guest, &mut mine).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await, no(401, "passkeyUnknown"));
    let answer = signed(&guest, &mut hers).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await.0, 200);
}

#[tokio::test]
async fn a_passkey_that_goes_takes_the_sessions_it_opened_along() {
    let owner = owner().await;
    let mut phone = phone();
    let path = format!("me/passkeys/{}", add(&owner, &mut phone, "Telefon").await);
    let (lost, tablet) = (owner.guest(), owner.guest());
    let answer = signed(&lost, &mut phone).await;
    assert_eq!(https(&lost, "POST", "login/passkey", answer).await.0, 200);
    https(&tablet, "POST", "login", json!({ "password": OWNERS })).await;
    assert_eq!(https(&owner, "DELETE", &path, json!({})).await.0, 200);
    let mut still_in = vec![];
    for device in [&lost, &tablet, &owner] {
        still_in.push(https(device, "GET", "me", Value::Null).await.0 == 200);
    }
    assert_eq!(still_in, [false, true, true]);
}

#[tokio::test]
async fn a_new_password_takes_the_passkeys_of_its_person_alone() {
    let owner = owner().await;
    let code = act(&owner, json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    owner.accept(&code, "mara mag meer").await;
    let mara = owner.guest();
    https(&mara, "POST", "login", json!({ "password": "mara mag meer" })).await;
    let (mut mine, mut hers) = (phone(), phone());
    add(&owner, &mut mine, "Telefon").await;
    add(&owner, &mut phone(), "Tablet").await;
    add(&mara, &mut hers, "Ihres").await;

    assert_eq!(https(&owner, "PUT", "me/password", json!({ "current": "nope", "next": "brand new words" })).await, no(401, "wrongPassword"));
    assert_eq!(https(&owner, "GET", "me/passkeys", Value::Null).await.1["passkeys"].as_array().unwrap().len(), 2);
    assert_eq!(https(&owner, "PUT", "me/password", json!({ "current": OWNERS, "next": "brand new words" })).await.0, 200);
    assert_eq!(https(&owner, "GET", "me/passkeys", Value::Null).await, (200, json!({ "passkeys": [] })));

    let guest = owner.guest();
    let answer = signed(&guest, &mut mine).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await, no(401, "passkeyUnknown"));
    let answer = signed(&guest, &mut hers).await;
    assert_eq!(https(&guest, "POST", "login/passkey", answer).await.0, 200);
    add(&owner, &mut mine, "Telefon").await;
}

#[tokio::test]
async fn the_sign_in_stops_offering_passkeys_once_a_new_password_took_the_last_one() {
    let owner = owner().await;
    add(&owner, &mut phone(), "Telefon").await;
    https(&owner, "PUT", "me/password", json!({ "current": OWNERS, "next": "brand new words" })).await;
    assert_eq!(https(&owner.guest(), "GET", "options", Value::Null).await.1["passkeys"], false);
}
