mod common;

use common::{Client, Console, totp};
use serde_json::{Value, json};

const OWNERS: &str = "correct horse battery";
const MARAS: &str = "mara mag meer";

fn no(status: u16, code: &str) -> (u16, String) {
    (status, code.to_owned())
}

/// Turns the second factor on and returns its secret and the recovery codes.
/// The code of this very moment is spent afterwards.
async fn guarded(c: &Client) -> (String, Vec<String>) {
    let secret = c.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    let answer = c.signin("POST", "me/totp/confirm", json!({ "code": totp(&secret, 0) })).await;
    (secret, answer["codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())
}

/// A new device on which the password was right and the code is still missing.
async fn halfway(c: &Client, password: &str) -> Client {
    let device = c.guest();
    assert_eq!(device.signin("POST", "login", json!({ "password": password })).await, json!({ "step": "code" }));
    assert!(!device.is_in().await);
    device
}

fn code(text: &str) -> Value {
    json!({ "code": text })
}

#[tokio::test]
async fn setting_it_up_takes_the_first_code_and_ends_the_other_sessions() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (phone, thief) = (owner.sign_in(OWNERS).await, owner.copy());
    assert_eq!(owner.barred("POST", "me/totp/confirm", code("123456")).await, no(409, "setupExpired"));
    let setup = owner.signin("POST", "me/totp", json!({})).await;
    let secret = setup["secret"].as_str().unwrap();
    assert_eq!(secret.len(), 32);
    let uri = setup["uri"].as_str().unwrap();
    assert!(uri.starts_with("otpauth://totp/CashCalibur") && uri.contains(&format!("secret={secret}")), "{uri}");
    assert_eq!(owner.barred("POST", "me/totp/confirm", code(&totp(secret, 7))).await, no(401, "wrongCode"));
    assert_eq!(owner.signin("GET", "me", Value::Null).await["twoFactor"], false);

    let codes = owner.signin("POST", "me/totp/confirm", code(&totp(secret, 0))).await["codes"].as_array().unwrap().clone();
    assert_eq!(codes.len(), 5);
    let me = owner.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["twoFactor"], &me["recoveryLeft"]), (&json!(true), &json!(5)));
    assert!(!phone.is_in().await && !thief.is_in().await);
}

#[tokio::test]
async fn the_password_alone_gets_nobody_in_any_more() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    let device = halfway(&owner, OWNERS).await;
    assert_eq!(device.barred("POST", "login/totp", code(&totp(&secret, 9))).await, no(401, "wrongCode"));
    let answer = device.signin("POST", "login/totp", code(&totp(&secret, 1))).await;
    assert_eq!(answer["visitor"]["account"], "1");
    assert!(device.is_in().await);
}

#[tokio::test]
async fn a_code_counts_once() {
    let owner = Client::new().await.locked(OWNERS).await;
    let secret = owner.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    let first = totp(&secret, 0);
    owner.signin("POST", "me/totp/confirm", code(&first)).await;
    let device = halfway(&owner, OWNERS).await;
    assert_eq!(device.barred("POST", "login/totp", code(&first)).await, no(401, "wrongCode"));

    let (one, two) = (halfway(&owner, OWNERS).await, halfway(&owner, OWNERS).await);
    let next = totp(&secret, 1);
    let enter = async |c: &Client| c.send("POST", "/signin/v1/login/totp", code(&next)).await.0.is_success();
    let (first, second) = tokio::join!(enter(&one), enter(&two));
    assert!(first ^ second);
}

#[tokio::test]
async fn a_recovery_code_stands_in_once() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (_, codes) = guarded(&owner).await;
    let typed = format!(" {} ", codes[3].to_lowercase().replace('-', " "));
    let device = halfway(&owner, OWNERS).await;
    device.signin("POST", "login/totp", code(&typed)).await;
    assert_eq!(device.signin("GET", "me", Value::Null).await["recoveryLeft"], 4);
    assert_eq!(halfway(&owner, OWNERS).await.barred("POST", "login/totp", code(&codes[3])).await, no(401, "wrongCode"));

    let new = owner.signin("POST", "me/totp/codes", json!({})).await["codes"].as_array().unwrap().clone();
    assert_eq!(halfway(&owner, OWNERS).await.barred("POST", "login/totp", code(&codes[4])).await, no(401, "wrongCode"));
    halfway(&owner, OWNERS).await.signin("POST", "login/totp", code(new[0].as_str().unwrap())).await;
}

#[tokio::test]
async fn a_code_without_the_password_is_worth_nothing() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    assert_eq!(owner.guest().barred("POST", "login/totp", code(&totp(&secret, 1))).await, no(401, "stepExpired"));

    let device = halfway(&owner, OWNERS).await;
    owner.change_password(OWNERS, "another long password").await;
    assert_eq!(device.barred("POST", "login/totp", code(&totp(&secret, 1))).await, no(401, "stepExpired"));
}

#[tokio::test]
async fn five_wrong_codes_and_the_right_one_has_to_wait() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, codes) = guarded(&owner).await;
    for n in 0..5 {
        let device = halfway(&owner, OWNERS).await;
        assert_eq!(device.barred("POST", "login/totp", code(&totp(&secret, 20 + n))).await, no(401, "wrongCode"));
    }
    assert_eq!(halfway(&owner, OWNERS).await.barred("POST", "login/totp", code(&totp(&secret, 1))).await, no(429, "throttled"));
    // Nobody can guess one of these, so they still get their owner in.
    halfway(&owner, OWNERS).await.signin("POST", "login/totp", code(&codes[0])).await;
}

#[tokio::test]
async fn somebody_with_only_the_password_does_not_use_up_the_codes_of_a_known_browser() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    let thief = halfway(&owner, OWNERS).await;
    for n in 0..5 {
        assert_eq!(thief.barred("POST", "login/totp", code(&totp(&secret, 20 + n))).await, no(401, "wrongCode"));
    }
    assert_eq!(thief.barred("POST", "login/totp", code(&totp(&secret, 1))).await, no(429, "throttled"));
    owner.signin("POST", "logout", json!({})).await;
    owner.signin("POST", "login", json!({ "password": OWNERS })).await;
    owner.signin("POST", "login/totp", code(&totp(&secret, 1))).await;

    for n in 0..5 {
        assert_eq!(owner.barred("DELETE", "me/totp", code(&totp(&secret, 20 + n))).await, no(401, "wrongCode"));
    }
    assert_eq!(owner.barred("DELETE", "me/totp", code(&totp(&secret, 1))).await, no(429, "throttled"));
}

#[tokio::test]
async fn it_goes_off_with_a_code_and_not_without() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    let thief = owner.copy();
    assert_eq!(owner.barred("DELETE", "me/totp", code("")).await, no(401, "wrongCode"));
    owner.signin("DELETE", "me/totp", code(&totp(&secret, 1))).await;
    assert!(owner.is_in().await && !thief.is_in().await);
    let me = owner.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["twoFactor"], &me["recoveryLeft"]), (&json!(false), &json!(5)));
    owner.sign_in(OWNERS).await;
    assert_eq!(owner.barred("POST", "me/totp/codes", json!({})).await, no(409, "twoFactorOff"));
}

#[tokio::test]
async fn everybody_has_a_second_factor_of_their_own() {
    let owner = Client::new().await.locked(OWNERS).await;
    let invite = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let mara = owner.accept(&invite, MARAS).await;
    let (secret, codes) = guarded(&owner).await;
    assert_eq!(mara.signin("GET", "me", Value::Null).await["twoFactor"], false);
    let (hers, _) = guarded(&mara).await;
    let device = halfway(&owner, MARAS).await;
    assert_eq!(device.barred("POST", "login/totp", code(&totp(&secret, 1))).await, no(401, "wrongCode"));
    assert_eq!(device.barred("POST", "login/totp", code(&codes[0])).await, no(401, "wrongCode"));
    let answer = device.signin("POST", "login/totp", code(&totp(&hers, 1))).await;
    assert_eq!(answer["visitor"]["account"], "2");

    // Whoever gets a new invitation may have lost the phone with it.
    let again = owner.act(json!({ "do": "inviteAgain", "person": "2" })).await;
    let mara = owner.accept(&again, "mara mag wald").await;
    assert_eq!(mara.signin("GET", "me", Value::Null).await["twoFactor"], false);
    owner.sign_in("mara mag wald").await;
}

/// Invites Mara, who turns the second factor on, and returns her recovery codes.
async fn mara(owner: &Client) -> (Client, Vec<String>) {
    let invite = owner.act(json!({ "do": "invite", "name": "Mara", "sees": [] })).await["code"].clone();
    let mara = owner.accept(&invite, MARAS).await;
    let (_, codes) = guarded(&mara).await;
    (mara, codes)
}

async fn left(c: &Client) -> Value {
    c.signin("GET", "me", Value::Null).await["recoveryLeft"].clone()
}

async fn codes_of_the_key(c: &Client) -> Vec<String> {
    serde_json::from_value(c.ok("POST", "/encryption/codes", Value::Null).await["codes"].clone()).unwrap()
}

#[tokio::test]
async fn the_codes_of_the_key_stand_in_for_the_phone() {
    let owner = Client::new().await.locked(OWNERS).await;
    let codes = codes_of_the_key(&owner).await;
    let (_, shown) = guarded(&owner).await;
    assert!(shown.is_empty());

    halfway(&owner, OWNERS).await.signin("POST", "login/totp", code(&codes[0])).await;
    assert_eq!(halfway(&owner, OWNERS).await.barred("POST", "login/totp", code(&codes[0])).await, no(401, "wrongCode"));
    assert_eq!((left(&owner).await, owner.app.keybox.state().codes), (json!(4), 4));
    owner.signin("DELETE", "me/totp", code(&codes[1])).await;
    assert_eq!((left(&owner).await, owner.app.keybox.state().codes), (json!(3), 3));
}

#[tokio::test]
async fn the_codes_of_the_second_factor_open_the_data() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (_, codes) = guarded(&owner).await;
    assert!(owner.app.keybox.use_code(&codes[0]).unwrap());
}

#[tokio::test]
async fn invited_people_have_codes_that_do_not_open_the_data() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (hers, codes) = mara(&owner).await;
    assert_eq!((codes.len(), left(&hers).await, owner.app.keybox.state().codes), (10, json!(10), 0));
    for code in &codes {
        let (one, two) = code.split_once('-').unwrap();
        assert!([one, two].iter().all(|half| half.len() == 5 && half.chars().all(|c| c.is_ascii_alphanumeric() && !"ILOU".contains(c))), "{code}");
    }
    let owners = codes_of_the_key(&owner).await;
    assert_eq!(halfway(&owner, MARAS).await.barred("POST", "login/totp", code(&owners[0])).await, no(401, "wrongCode"));
    assert_eq!(owner.app.keybox.state().codes, 5);
    halfway(&owner, MARAS).await.signin("POST", "login/totp", code(&codes[0])).await;
    assert_eq!(owner.guest().barred("POST", "reset", json!({ "code": codes[1], "password": "brand new words" })).await, no(401, "resetRefused"));
}

#[tokio::test]
async fn codes_from_before_there_was_one_set_count_until_there_are_new_ones() {
    let owner = Client::new().await.locked(OWNERS).await;
    guarded(&owner).await;
    let (_, old) = mara(&owner).await;
    owner.app.db().execute("UPDATE recovery_code SET person_id = 1", []).unwrap();
    assert_eq!(left(&owner).await, 15);
    halfway(&owner, OWNERS).await.signin("POST", "login/totp", code(&old[0])).await;

    codes_of_the_key(&owner).await;
    assert_eq!(left(&owner).await, 5);
    assert_eq!(halfway(&owner, OWNERS).await.barred("POST", "login/totp", code(&old[1])).await, no(401, "wrongCode"));
}

#[tokio::test]
async fn a_recovery_code_replaces_a_forgotten_password_once() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (_, codes) = guarded(&owner).await;
    let guest = owner.guest();
    let reset = |code: &str, password: &str| json!({ "code": code, "password": password });
    let answer = guest.signin("POST", "reset", reset(&codes[0].to_uppercase(), "brand new words")).await;
    assert_eq!((&answer["removed"]["twoFactor"], &answer["visitor"]["account"]), (&json!(true), &json!("1")));
    assert!(guest.is_in().await && !owner.is_in().await);
    assert_eq!(left(&guest).await, 4);
    assert_eq!(owner.guest().barred("POST", "reset", reset(&codes[0], "once more")).await, no(401, "resetRefused"));
}

#[tokio::test]
async fn a_password_that_somebody_else_has_costs_no_recovery_code() {
    let owner = Client::new().await.locked(OWNERS).await;
    mara(&owner).await;
    let codes = codes_of_the_key(&owner).await;
    assert_eq!(owner.guest().barred("POST", "reset", json!({ "code": codes[0], "password": MARAS })).await, no(409, "passwordTaken"));
    assert_eq!(owner.app.keybox.state().codes, 5);
}

#[tokio::test]
async fn guessing_recovery_codes_at_the_reset_is_slowed_down() {
    let owner = Client::new().await.locked(OWNERS).await;
    let right = codes_of_the_key(&owner).await.remove(0);
    let stranger = owner.guest().from("203.0.113.9");
    let guess = |code: &str| json!({ "code": code, "password": "brand new words" });
    for _ in 0..5 {
        assert_eq!(stranger.barred("POST", "reset", guess("aaaaa-aaaaa-aaaaa-aaaaa")).await, no(401, "resetRefused"));
    }
    assert_eq!(stranger.barred("POST", "reset", guess("aaaaa-aaaaa-aaaaa-aaaaa")).await, no(429, "throttled"));
    owner.guest().from("192.168.1.5").signin("POST", "reset", guess(&right)).await;
}

#[tokio::test]
async fn a_reset_from_the_console_ends_the_recovery_codes() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    let codes = codes_of_the_key(&owner).await;
    let guest = owner.guest();
    guest.signin("POST", "reset-code", json!({})).await;
    guest.signin("POST", "reset", json!({ "code": console.codes()[0], "password": "brand new words" })).await;
    assert_eq!(left(&guest).await, 0);
    assert_eq!(owner.guest().barred("POST", "reset", json!({ "code": codes[0], "password": "once more" })).await, no(401, "resetRefused"));
}

#[tokio::test]
async fn a_reset_and_a_removed_password_take_it_along() {
    let console = Console::open();
    let owner = Client::new().await.locked(OWNERS).await;
    guarded(&owner).await;
    let guest = owner.guest();
    guest.signin("POST", "reset-code", json!({})).await;
    let answer = guest.signin("POST", "reset", json!({ "code": console.codes()[0], "password": "brand new words" })).await;
    assert_eq!(answer["removed"]["twoFactor"], true);
    let owner = guest.sign_in("brand new words").await;

    guarded(&owner).await;
    owner.remove_password("brand new words").await;
    let owner = owner.locked(OWNERS).await;
    assert_eq!(owner.signin("GET", "me", Value::Null).await["twoFactor"], false);
}

#[tokio::test]
async fn neither_the_secret_nor_the_codes_can_be_read_from_the_database() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, codes) = guarded(&owner).await;
    let raw = data_encoding::BASE32_NOPAD.decode(secret.as_bytes()).unwrap();
    let bare = codes[0].replace('-', "");
    let hash = sha2::Digest::finalize(sha2::Digest::chain_update(<sha2::Sha256 as sha2::Digest>::new(), &bare));
    let everything = owner.app.db().serialize("main").unwrap().to_vec();
    for hidden in [secret.as_bytes(), &raw, bare.as_bytes(), codes[0].as_bytes(), &hash] {
        assert!(!everything.windows(hidden.len()).any(|w| w == hidden));
    }
}

#[tokio::test]
async fn another_secret_takes_its_place_only_after_it_went_off() {
    let owner = Client::new().await.locked(OWNERS).await;
    let early = owner.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    let other = owner.sign_in(OWNERS).await;
    let (secret, _) = guarded(&other).await;
    let owner = halfway(&owner, OWNERS).await;
    owner.signin("POST", "login/totp", code(&totp(&secret, 1))).await;
    assert_eq!(owner.barred("POST", "me/totp", json!({})).await, no(409, "twoFactorOn"));
    assert_ne!(early, secret);
}

/// Makes every sign-in older than what a sensitive change accepts.
fn age(c: &Client) {
    c.app.db().execute("UPDATE session SET signed_at = '2026-01-01T00:00:00Z'", []).unwrap();
}

fn both(password: &str, code: &str) -> Value {
    json!({ "password": password, "code": code })
}

#[tokio::test]
async fn an_old_sign_in_wants_a_code_beside_the_password() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    age(&owner);
    let (status, answer) = owner.send("POST", "/signin/v1/me/totp/codes", json!({})).await;
    assert_eq!((status.as_u16(), answer), (403, json!({ "error": "signInAgain", "askPassword": true, "askCode": true })));

    assert_eq!(owner.barred("POST", "me/confirm", json!({ "password": OWNERS })).await, no(401, "wrongCode"));
    assert_eq!(owner.barred("POST", "me/confirm", both(OWNERS, &totp(&secret, 9))).await, no(401, "wrongCode"));
    assert_eq!(owner.signin("GET", "me", Value::Null).await["fresh"], false);

    let next = totp(&secret, 1);
    assert_eq!(owner.barred("POST", "me/confirm", both("nope", &next)).await, no(401, "wrongPassword"));
    owner.signin("POST", "me/confirm", both(OWNERS, &next)).await;
    owner.signin("POST", "me/totp/codes", json!({})).await;
    age(&owner);
    assert_eq!(owner.barred("POST", "me/confirm", both(OWNERS, &next)).await, no(401, "wrongCode"));
}

#[tokio::test]
async fn an_old_sign_in_wants_a_code_before_the_password_goes() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    age(&owner);
    let (status, answer) = owner.send("DELETE", "/signin/v1/me/password", json!({ "current": OWNERS })).await;
    assert_eq!((status.as_u16(), answer), (403, json!({ "error": "signInAgain", "askPassword": true, "askCode": true })));
    assert!(!owner.guest().is_in().await);

    owner.signin("POST", "me/confirm", both(OWNERS, &totp(&secret, 1))).await;
    owner.remove_password(OWNERS).await;
    assert!(owner.guest().is_in().await);
}

#[tokio::test]
async fn a_recovery_code_confirms_an_old_sign_in_once() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (_, codes) = guarded(&owner).await;
    age(&owner);
    owner.signin("POST", "me/confirm", both(OWNERS, &codes[0])).await;
    let me = owner.signin("GET", "me", Value::Null).await;
    assert_eq!((&me["fresh"], &me["recoveryLeft"]), (&json!(true), &json!(4)));
    age(&owner);
    assert_eq!(owner.barred("POST", "me/confirm", both(OWNERS, &codes[0])).await, no(401, "wrongCode"));
}

#[tokio::test]
async fn wrong_codes_beside_the_password_count_like_those_at_the_sign_in() {
    let owner = Client::new().await.locked(OWNERS).await;
    let (secret, _) = guarded(&owner).await;
    age(&owner);
    for _ in 0..5 {
        assert_eq!(owner.barred("POST", "me/confirm", both(OWNERS, &totp(&secret, 9))).await, no(401, "wrongCode"));
    }
    assert_eq!(owner.barred("POST", "me/confirm", both(OWNERS, &totp(&secret, 1))).await, no(429, "throttled"));
    assert_eq!(owner.barred("DELETE", "me/totp", code(&totp(&secret, 1))).await, no(429, "throttled"));
}

#[tokio::test]
async fn a_new_password_does_not_stand_in_for_the_code() {
    let owner = Client::new().await.locked(OWNERS).await;
    guarded(&owner).await;
    age(&owner);
    owner.change_password(OWNERS, "another long password").await;
    assert_eq!(owner.signin("GET", "me", Value::Null).await["fresh"], false);
}

#[tokio::test]
async fn a_setup_begun_before_another_one_was_finished_does_not_replace_it() {
    let owner = Client::new().await.locked(OWNERS).await;
    let early = owner.signin("POST", "me/totp", json!({})).await["secret"].as_str().unwrap().to_owned();
    let begun = owner.cookie("cashcalibur-setup").unwrap();
    guarded(&owner).await;
    owner.plant("cashcalibur-setup", &begun);
    assert_eq!(owner.barred("POST", "me/totp/confirm", code(&totp(&early, 1))).await, no(409, "twoFactorOn"));
}
