mod common;

use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{ECDH_P256, PrivateKey, UnparsedPublicKey, agree};
use aws_lc_rs::hkdf::{HKDF_SHA256, KeyType, Prk, Salt};
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use cashcalibur::clockwork;
use common::{Asked, Client, Console, Fake};
use jiff::civil::{DateTime, datetime};
use serde_json::{Value, json};

const NOON: DateTime = datetime(2026, 12, 22, 12, 0, 0, 0);
const SECRET: [u8; 16] = [7; 16];

/// A browser that subscribed under an address of its own.
struct Browser {
    key: PrivateKey,
    path: String,
}

struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand<const N: usize>(from: &Prk, info: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    from.expand(&[info], Length(N)).unwrap().fill(&mut out).unwrap();
    out
}

impl Browser {
    async fn on(client: &Client, name: &str) -> Browser {
        let browser = Browser { key: PrivateKey::generate(&ECDH_P256).unwrap(), path: format!("/send/{name}") };
        client.ok("PUT", "/push", browser.subscription()).await;
        browser
    }

    fn endpoint(&self) -> String {
        format!("https://push.example.org{}", self.path)
    }

    fn subscription(&self) -> Value {
        let public = BASE64.encode(self.key.compute_public_key().unwrap().as_ref());
        json!({ "endpoint": self.endpoint(), "expirationTime": null, "keys": { "p256dh": public, "auth": BASE64.encode(SECRET) } })
    }

    fn asked(&self, fake: &Fake) -> Vec<Asked> {
        fake.asked().into_iter().filter(|a| a.what == format!("POST {}", self.path)).collect()
    }

    /// The messages that arrived, oldest first.
    fn got(&self, fake: &Fake) -> Vec<Value> {
        self.asked(fake).iter().map(|a| self.open(&a.bytes)).collect()
    }

    fn open(&self, body: &[u8]) -> Value {
        let (salt, rest) = body.split_at(16);
        let (server, sealed) = rest[5..].split_at(65);
        let info = [b"WebPush: info\0", self.key.compute_public_key().unwrap().as_ref(), server].concat();
        let theirs = UnparsedPublicKey::new(&ECDH_P256, server);
        let shared: [u8; 32] = agree(&self.key, theirs, (), |s| Ok(expand(&Salt::new(HKDF_SHA256, &SECRET).extract(s), &info))).unwrap();
        let keys = Salt::new(HKDF_SHA256, salt).extract(&shared);
        let key: [u8; 16] = expand(&keys, b"Content-Encoding: aes128gcm\0");
        let nonce: [u8; 12] = expand(&keys, b"Content-Encoding: nonce\0");
        let mut text = sealed.to_vec();
        let plain = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key).unwrap()).open_in_place(Nonce::from(&nonce), Aad::empty(), &mut text).unwrap();
        serde_json::from_slice(plain.strip_suffix(&[2]).unwrap()).unwrap()
    }
}

async fn tell(client: &Client) {
    clockwork::tell(&client.app, NOON).await.unwrap();
}

fn codes(list: &[Value]) -> Vec<&str> {
    list.iter().map(|m| m["code"].as_str().unwrap()).collect()
}

/// Switches everything off but one kind of message.
async fn silence(client: &Client, but: &str) {
    let mut notify = json!({ "low": false, "limit": false, "price": false, "access": false, "review": false, "pot": false });
    notify[but] = json!(true);
    client.act(json!({ "do": "prefs", "patch": { "notify": notify } })).await;
}

#[tokio::test]
async fn a_reached_limit_is_told_once() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "limit").await;
    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-399,99", "30.11.2026;Bio-Eck Supermarkt;-900,00", "28.12.2026;Bio-Eck Supermarkt;-70,00"]).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake), Vec::<Value>::new());

    client.import("Giro", &["02.12.2026;Bio-Eck Supermarkt;-10,00"]).await;
    clockwork::tell(&client.app, datetime(2026, 12, 22, 3, 0, 0, 0)).await.unwrap();
    assert!(phone.asked(&fake).is_empty(), "nobody is woken up");
    tell(&client).await;
    tell(&client).await;
    let got = phone.got(&fake);
    assert_eq!(codes(&got), ["limit"]);
    assert_eq!(got[0]["values"], json!({ "category": "Lebensmittel", "limit": 40000, "spent": 40999, "currency": "EUR" }));

    let sent = &phone.asked(&fake)[0];
    assert_eq!([&sent.headers["content-encoding"], &sent.headers["ttl"]], ["aes128gcm", "86400"]);
    let key = client.ok("GET", "/push", Value::Null).await["key"].as_str().unwrap().to_owned();
    assert!(sent.authorization.starts_with("vapid t=") && sent.authorization.ends_with(&format!(", k={key}")));
}

#[tokio::test]
async fn a_higher_price_and_scarce_money() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "price").await;
    client.import("Giro", &["15.10.2026;Netzwerk Nord;-34,95", "15.11.2026;Netzwerk Nord;-34,95", "15.12.2026;Netzwerk Nord;-39,95"]).await;
    let contract = json!({ "name": "Netzwerk Nord", "amount": 3995, "day": 15, "category": "Wohnen", "from": "2026-10" });
    client.act(json!({ "do": "putContract", "contract": contract })).await;
    tell(&client).await;
    let got = phone.got(&fake);
    assert_eq!(
        got.iter().map(|m| (&m["code"], &m["values"])).collect::<Vec<_>>(),
        [(&json!("price"), &json!({ "contract": "Netzwerk Nord", "amount": 3995, "before": 3495, "currency": "EUR" }))]
    );

    silence(&client, "low").await;
    tell(&client).await;
    assert_eq!(phone.asked(&fake).len(), 1);
    let rent = json!({ "name": "Miete", "amount": 105000, "day": 28, "category": "Wohnen", "from": "2026-12" });
    client.act(json!({ "do": "putContract", "contract": rent })).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake)[1]["values"], json!({ "left": 100000 - 105000, "until": "2026-12-31", "currency": "EUR" }));
}

#[tokio::test]
async fn scarce_money_is_told_once_while_the_salary_is_late() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "low").await;
    client.import("Giro", &["20.09.2026;Muster GmbH;2.000,00", "20.10.2026;Muster GmbH;2.000,00", "20.11.2026;Muster GmbH;2.000,00"]).await;
    client.act(json!({ "do": "balance", "account": client.account("Giro").await["id"], "balance": -5000 })).await;
    for day in 21..=24 {
        clockwork::tell(&client.app, datetime(2026, 12, day, 12, 0, 0, 0)).await.unwrap();
    }
    let got = phone.got(&fake);
    assert_eq!(got.iter().map(|m| &m["values"]).collect::<Vec<_>>(), [&json!({ "left": -5000, "until": "2026-12-22", "currency": "EUR" })]);
    clockwork::tell(&client.app, datetime(2027, 1, 2, 12, 0, 0, 0)).await.unwrap();
    assert_eq!(phone.got(&fake)[1]["values"]["until"], "2027-01-20", "the next payday is another one");
}

#[tokio::test]
async fn scarce_money_is_that_of_the_account_the_salary_arrives_on() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake);
    client.act(json!({ "do": "start", "categories": common::categories() })).await;
    for (name, balance) in [("Alt", 500000), ("Gehaltskonto", 7000), ("Haushalt", 1000)] {
        client.act(json!({ "do": "addAccount", "name": name, "balance": balance, "kind": "giro" })).await;
    }
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "low").await;
    client.import("Gehaltskonto", &["28.09.2026;Muster GmbH;2.000,00", "28.10.2026;Muster GmbH;2.000,00", "28.11.2026;Muster GmbH;2.000,00"]).await;
    let contract = |name: &str| json!({ "do": "putContract", "contract": { "name": name, "amount": 89000, "day": 24, "from": "2026-11" } });
    client.import("Haushalt", &["24.11.2026;Kita;-890,00"]).await;
    client.act(contract("Kita")).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake), Vec::<Value>::new(), "the other account pays that itself");
    client.act(contract("Miete")).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake)[0]["values"], json!({ "left": 7000 - 89000, "until": "2026-12-28", "currency": "EUR" }));
}

#[tokio::test]
async fn a_price_that_only_seems_higher_is_no_news() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "price").await;
    let lines: Vec<String> =
        ["10", "11", "12"].iter().flat_map(|m| [format!("15.{m}.2026;Mobilfunk;-10,00"), format!("15.{m}.2026;Mobilfunk;-12,00")]).collect();
    client.import("Giro", &lines.iter().map(String::as_str).collect::<Vec<_>>()).await;
    client.import("Giro", &["08.11.2026;Miete;-890,00"]).await;
    for (name, amount) in [("Mobilfunk", 1200), ("Miete", 89000)] {
        client.act(json!({ "do": "putContract", "contract": { "name": name, "amount": amount, "day": 15, "from": "2026-10" } })).await;
    }
    let rent = client.booking("Miete").await["id"].clone();
    client.act(json!({ "do": "split", "id": rent, "parts": [{ "category": "Freizeit", "amount": 9000 }] })).await;
    client.import("Giro", &["08.12.2026;Miete;-890,00"]).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake), Vec::<Value>::new());
    client.import("Giro", &["08.01.2027;Miete;-910,00"]).await;
    clockwork::tell(&client.app, datetime(2027, 1, 8, 12, 0, 0, 0)).await.unwrap();
    assert_eq!(phone.got(&fake)[0]["values"], json!({ "contract": "Miete", "amount": 91000, "before": 89000, "currency": "EUR" }));
}

#[tokio::test]
async fn a_debit_after_a_divided_one_is_no_higher_price() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "price").await;
    client.import("Giro", &["15.11.2026;Netzwerk Nord;-39,95"]).await;
    let contract = json!({ "name": "Netzwerk Nord", "amount": 3995, "day": 15, "category": "Wohnen", "from": "2026-11" });
    client.act(json!({ "do": "putContract", "contract": contract })).await;
    client.act(json!({ "do": "split", "id": client.booking("Netzwerk Nord").await["id"], "parts": [{ "category": "Freizeit", "amount": 1000 }] })).await;
    client.import("Giro", &["15.12.2026;Netzwerk Nord;-39,95"]).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake), Vec::<Value>::new());
}

#[tokio::test]
async fn a_yearly_contract_that_is_due_is_not_put_aside_as_well() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    let yearly = json!({ "name": "Versicherung", "amount": 99000, "day": 28, "category": "Wohnen", "from": "2026-12", "every": 12, "reserve": true });
    client.act(json!({ "do": "putContract", "contract": yearly })).await;
    tell(&client).await;
    assert_eq!(phone.got(&fake), Vec::<Value>::new());
}

#[tokio::test]
async fn reminders_come_before_the_last_day_to_cancel() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    let contract = |name: &str, more: Value| {
        let mut c = json!({ "name": name, "amount": 1000, "day": 5, "category": "Wohnen", "from": "2026-01", "remind": true });
        c.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({ "do": "putContract", "contract": c })
    };
    client.act(contract("Heute", json!({ "notice": "Zum Jahresende", "remindIn": "14" }))).await;
    client.act(contract("Später", json!({ "notice": "3 Monate zum Jahresende", "remindIn": "2m" }))).await;
    client.act(contract("Jederzeit", json!({ "notice": "jederzeit", "remindIn": "1m", "remindFrom": "2026-11-22" }))).await;
    client.act(contract("Bald", json!({ "notice": "jederzeit", "remindIn": "1m", "remindFrom": "2026-11-23" }))).await;
    client.act(contract("Umgestellt", json!({ "notice": "Jederzeit", "remindIn": "2m", "remindFrom": "2026-10-22" }))).await;
    client.act(contract("Umgestellt und fällig", json!({ "notice": "Jederzeit", "remindIn": "2m", "remindFrom": "2026-09-22" }))).await;
    client.act(contract("Knapp", json!({ "notice": "1 Monat zum 20. Januar", "remindIn": "14" }))).await;
    client.act(contract("Fester Tag", json!({ "notice": "Zum 5. Januar", "remindIn": "14" }))).await;
    client.act(contract("Eigene Wochen", json!({ "notice": "Zum 12. Januar", "remindIn": "-3w" }))).await;
    client.act(contract("Eigene Tage", json!({ "notice": "Jederzeit", "remindIn": "+40d", "remindFrom": "2026-11-12" }))).await;
    client.act(contract("Eigene Tage noch nicht", json!({ "notice": "Jederzeit", "remindIn": "+41d", "remindFrom": "2026-11-12" }))).await;
    client.act(contract("Still", json!({ "notice": "Zum Jahresende", "remind": false }))).await;
    tell(&client).await;
    let got = phone.got(&fake);
    let told: Vec<_> = got.iter().filter(|m| m["code"] == "remind").map(|m| &m["values"]).collect();
    assert_eq!(
        told,
        [
            &json!({ "contract": "Heute", "by": "2026-12-31" }),
            &json!({ "contract": "Jederzeit", "by": null }),
            &json!({ "contract": "Umgestellt und fällig", "by": null }),
            &json!({ "contract": "Fester Tag", "by": "2027-01-05" }),
            &json!({ "contract": "Eigene Wochen", "by": "2027-01-12" }),
            &json!({ "contract": "Eigene Tage", "by": null })
        ]
    );
}

#[tokio::test]
async fn a_reminder_within_the_minimum_term_comes_before_its_end_and_not_again_once_it_is_too_late() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    for (name, start, asked) in [
        ("Bald vorbei", "2026-02-10", "2026-05-01"),
        ("Läuft noch lange", "2026-10-01", "2026-10-01"),
        ("Tag verpasst", "2026-01-10", "2026-05-01"),
        ("Danach gefragt", "2024-01-10", "2026-11-01"),
    ] {
        let contract = json!({ "name": name, "amount": 1000, "day": 5, "from": "2026-01", "remind": true, "remindIn": "1m", "remindFrom": asked,
                               "notice": "1 Monat, jederzeit", "start": start, "term": 12 });
        client.act(json!({ "do": "putContract", "contract": contract })).await;
    }
    tell(&client).await;
    let got = phone.got(&fake);
    let told: Vec<_> = got.iter().map(|m| &m["values"]).collect();
    assert_eq!(told, [&json!({ "contract": "Bald vorbei", "by": "2027-01-09" }), &json!({ "contract": "Danach gefragt", "by": null })]);
}

#[tokio::test]
async fn a_bank_that_will_ask_again_soon() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    let add = "INSERT INTO bank (name, way, valid_until) VALUES ('Nordbank', 'enable', '2026-12-29'), ('Hafenbank', 'enable', '2026-12-30')";
    client.app.db().execute(add, []).unwrap();
    tell(&client).await;
    tell(&client).await;
    let got = phone.got(&fake);
    assert_eq!(codes(&got), ["access"]);
    assert_eq!(got[0]["values"], json!({ "bank": "Nordbank", "until": "2026-12-29" }));
}

#[tokio::test]
async fn everybody_hears_only_of_what_they_see() {
    let fake = Fake::start().await;
    for name in ["mine", "theirs"] {
        fake.answer(&format!("POST /send/{name}"), json!({}));
    }
    let open = Client::with(&fake).begun().await;
    let loose = Browser::on(&open, "loose").await;
    let client = open.locked("ein langes Wort").await;
    let code = client.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let partner = client.accept(&code, "ein anderes Wort").await;
    let mine = Browser::on(&client, "mine").await;
    let theirs = Browser::on(&partner, "theirs").await;
    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-500,00"]).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (1, 0));
    assert!(loose.asked(&fake).is_empty(), "a password shuts out who did not know it");

    client.share("Giro", &[&partner]).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (1, 0));
    partner.act(json!({ "do": "limit", "category": "Lebensmittel", "limit": 20000 })).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (1, 1));

    // Signing out takes the device along.
    client.act(json!({ "do": "limit", "category": "Freizeit", "limit": 100 })).await;
    client.import("Giro", &["02.12.2026;Kino;-5,00"]).await;
    partner.signin("POST", "logout", json!({})).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (2, 1));
}

#[tokio::test]
async fn dead_devices_are_forgotten_and_a_failed_message_comes_again() {
    let fake = Fake::start().await;
    fake.refuse("POST /send/gone", 410);
    fake.refuse("POST /send/busy", 503);
    let client = Client::with(&fake).begun().await;
    let gone = Browser::on(&client, "gone").await;
    let busy = Browser::on(&client, "busy").await;
    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-500,00"]).await;
    tell(&client).await;
    fake.answer("POST /send/busy", json!({}));
    tell(&client).await;
    tell(&client).await;
    assert_eq!((gone.asked(&fake).len(), busy.asked(&fake).len()), (1, 2));

    client.ok("DELETE", "/push", json!({ "endpoint": busy.endpoint() })).await;
    client.act(json!({ "do": "limit", "category": "Freizeit", "limit": 100 })).await;
    client.import("Giro", &["02.12.2026;Kino;-5,00"]).await;
    tell(&client).await;
    assert_eq!(busy.asked(&fake).len(), 2);
}

#[tokio::test]
async fn the_look_back_comes_with_the_new_month_for_who_wants_it() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "review").await;
    client.import("Giro", &["01.12.2026;Kino;-5,00"]).await;
    let new_year = datetime(2027, 1, 1, 9, 0, 0, 0);
    clockwork::tell(&client.app, new_year).await.unwrap();
    assert!(phone.asked(&fake).is_empty());
    client.act(json!({ "do": "ki", "patch": { "on": true } })).await;
    clockwork::tell(&client.app, new_year).await.unwrap();
    assert_eq!(phone.got(&fake)[0]["values"], json!({ "month": "2026-12" }));
}

#[tokio::test]
async fn addresses_inside_the_network_are_turned_down() {
    let client = Client::new().await;
    let browser = Browser { key: PrivateKey::generate(&ECDH_P256).unwrap(), path: "/x".into() };
    for endpoint in ["http://push.example.org/x", "https://192.168.1.1/x", "https://localhost/x", "https://nas.local/x"] {
        let mut subscription = browser.subscription();
        subscription["endpoint"] = json!(endpoint);
        let (status, answer) = client.send("PUT", "/push", subscription).await;
        assert_eq!((status, &answer["error"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("subscription_unclear")), "{endpoint}");
    }
}

#[tokio::test]
async fn a_key_that_no_browser_can_have_is_turned_down() {
    let client = Client::new().await;
    let mut subscription = Browser { key: PrivateKey::generate(&ECDH_P256).unwrap(), path: "/x".into() }.subscription();
    subscription["keys"]["p256dh"] = json!(BASE64.encode([&[4][..], &[1; 64]].concat()));
    let (status, answer) = client.send("PUT", "/push", subscription).await;
    assert_eq!((status, &answer["error"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("subscription_unclear")));
}

#[tokio::test]
async fn a_broken_device_holds_up_no_other() {
    let fake = Fake::start().await;
    for name in ["mine", "theirs"] {
        fake.answer(&format!("POST /send/{name}"), json!({}));
    }
    let client = Client::with(&fake).begun().await.locked("ein langes Wort").await;
    let kim = client.invites("Kim", &["Giro"]).await;
    let broken = "INSERT INTO push (endpoint, person_id, browser, secret) VALUES ('https://push.example.org/send/broken', 1, x'04', x'07')";
    client.app.db().execute(broken, []).unwrap();
    let mine = Browser::on(&client, "mine").await;
    let theirs = Browser::on(&kim, "theirs").await;
    for who in [&client, &kim] {
        who.act(json!({ "do": "limit", "category": "Lebensmittel", "limit": 20000 })).await;
    }
    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-500,00"]).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (1, 1));
}

#[tokio::test]
async fn a_person_has_a_limited_number_of_devices_and_the_newest_stay() {
    let client = Client::new().await;
    let first = Browser::on(&client, "0").await;
    for n in 1..=20 {
        Browser::on(&client, &n.to_string()).await;
    }
    assert_eq!(devices(&client), 20);
    let there: bool = client.app.db().query_row("SELECT EXISTS (SELECT 1 FROM push WHERE endpoint = ?)", [first.endpoint()], |r| r.get(0)).unwrap();
    assert!(!there);
}

#[tokio::test(start_paused = true)]
async fn a_push_service_that_never_answers_holds_up_a_round_only_for_a_while() {
    let fake = Fake::start().await;
    let client = Client::with(&fake).begun().await;
    for n in 0..5 {
        Browser::on(&client, &n.to_string()).await;
    }
    for n in 0..12 {
        let contract = json!({ "name": format!("Vertrag {n}"), "amount": 1000, "day": 5, "from": "2026-01", "remind": true, "remindIn": "14", "notice": "Zum Jahresende" });
        client.act(json!({ "do": "putContract", "contract": contract })).await;
    }
    let _silent = fake.hold().await;
    let start = tokio::time::Instant::now();
    tell(&client).await;
    assert!(start.elapsed() < std::time::Duration::from_secs(90), "{:?}", start.elapsed());
}

#[tokio::test]
async fn a_reminder_nobody_can_pick_comes_after_three_months_and_holds_up_no_other() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    for (name, more) in [
        ("Verein", json!({ "remindIn": "999999999m" })),
        ("Strom", json!({ "notice": "2147483647 Monate zum Jahresende" })),
        ("Gas", json!({ "notice": "-2147483648 Monate zum Jahresende" })),
    ] {
        let mut contract = json!({ "name": name, "amount": 1000, "day": 5, "from": "2026-01", "remind": true, "remindFrom": "2026-01-01" });
        contract.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        client.act(json!({ "do": "putContract", "contract": contract })).await;
    }
    tell(&client).await;
    let got = phone.got(&fake);
    assert_eq!(got.iter().map(|m| &m["values"]["contract"]).collect::<Vec<_>>(), ["Verein", "Strom", "Gas"]);
}

#[tokio::test]
async fn nobody_subscribes_after_the_session_has_ended() {
    let client = Client::new().await.locked("ein langes Wort").await;
    let browser = Browser { key: PrivateKey::generate(&ECDH_P256).unwrap(), path: "/send/mine".into() };
    let body = browser.subscription().to_string().into_bytes();
    assert_eq!(client.ending("PUT", "/push", "application/json", body).await, 401);
    assert_eq!(devices(&client), 0);
}

fn devices(client: &Client) -> i64 {
    client.app.db().query_row("SELECT count(*) FROM push", [], |r| r.get(0)).unwrap()
}

#[tokio::test]
async fn a_new_password_forgets_devices_without_a_session() {
    let console = Console::open();
    let owner = Client::new().await.locked("ein langes Wort").await;
    let code = owner.act(json!({ "do": "invite", "name": "Kim", "sees": [] })).await["code"].clone();
    let kim = owner.accept(&code, "ein anderes Wort").await;
    Browser::on(&owner, "mine").await;
    Browser::on(&kim, "hers").await;
    owner.app.db().execute("UPDATE push SET session = NULL", []).unwrap();
    owner.change_password("ein langes Wort", "ein neues Wort").await;
    assert_eq!(devices(&owner), 1);
    owner.guest().signin("POST", "reset-code", json!({})).await;
    owner.guest().signin("POST", "reset", json!({ "code": console.codes()[0], "password": "noch ein Wort" })).await;
    assert_eq!(devices(&owner), 0);
}

#[tokio::test]
async fn a_new_password_leaves_messages_only_to_devices_that_sign_up_again() {
    let fake = Fake::start().await;
    for name in ["mine", "theirs"] {
        fake.answer(&format!("POST /send/{name}"), json!({}));
    }
    let client = Client::with(&fake).begun().await.locked("ein langes Wort").await;
    Browser::on(&client, "mine").await;
    let theirs = Browser::on(&client.copy(), "theirs").await;
    client.signin("POST", "me/confirm", json!({ "password": "ein langes Wort" })).await;
    assert_eq!(devices(&client), 2, "they only go with a revocation");
    client.change_password("ein langes Wort", "ein neues Wort").await;
    assert_eq!(devices(&client), 0);
    let mine = Browser::on(&client, "mine").await;
    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-500,00"]).await;
    tell(&client).await;
    assert_eq!((mine.asked(&fake).len(), theirs.asked(&fake).len()), (1, 0));
}

#[tokio::test]
async fn whoever_wants_to_hears_of_an_expense_that_is_theirs_too() {
    let fake = Fake::start().await;
    fake.answer("POST /send/mara", json!({}));
    fake.answer("POST /send/alex", json!({}));
    let c = Client::with(&fake).begun().await;
    let owner = c.locked("correct horse").await;
    owner.act(json!({ "do": "putPerson", "id": "1", "name": "Alex" })).await;
    let mara = owner.invites("Mara", &[]).await;
    let (hers, his) = (Browser::on(&mara, "mara").await, Browser::on(&owner, "alex").await);
    let pay = async |name: &str| {
        owner.import("Giro", &[&format!("21.12.2026;{name};-60,00")]).await;
        owner.act(json!({ "do": "putCommon", "id": owner.booking(name).await["id"], "with": [{ "person": "1" }, { "person": "2" }] })).await;
    };
    pay("Bio-Eck Supermarkt").await;
    tell(&owner).await;
    assert!(!codes(&hers.got(&fake)).contains(&"pot"), "it is off until somebody wants it");

    silence(&mara, "pot").await;
    silence(&owner, "pot").await;
    tell(&owner).await;
    tell(&owner).await;
    let got: Vec<Value> = hers.got(&fake).into_iter().filter(|m| m["code"] == "pot").collect();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["values"], json!({ "by": "Alex", "name": "Bio-Eck Supermarkt", "mine": 3000, "amount": 6000, "currency": "EUR" }));
    assert!(!codes(&his.got(&fake)).contains(&"pot"), "the payer knows");
}

#[tokio::test]
async fn a_guarantee_that_ends_is_told_once_a_month_before_and_only_to_whoever_sees_the_purchase() {
    let fake = Fake::start().await;
    for name in ["lina", "mara"] {
        fake.answer(&format!("POST /send/{name}"), json!({}));
    }
    let client = Client::with(&fake).begun().await;
    client.act(json!({ "do": "addAccount", "name": "Haushalt", "balance": 200_000 })).await;
    let table = ["01.12.2026;Kaffeemaschine;-349,00", "02.12.2026;Föhn;-39,00", "03.12.2026;Toaster;-29,00", "04.12.2026;Mixer;-59,00"];
    client.import("Haushalt", &table).await;
    for (name, until) in [("Kaffeemaschine", "2027-01-22"), ("Föhn", "2027-01-23"), ("Toaster", "2026-12-22"), ("Mixer", "2026-12-21")] {
        let id = client.booking(name).await["id"].clone();
        client.app.db().execute("UPDATE booking SET receipt = 'a.jpg' WHERE id = ?", [id.as_str().unwrap()]).unwrap();
        client.act(json!({ "do": "patchBooking", "id": id, "guarantee": until })).await;
    }
    let owner = client.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    let (his, hers) = (Browser::on(&owner, "lina").await, Browser::on(&mara, "mara").await);
    silence(&owner, "price").await;
    tell(&client).await;
    tell(&client).await;
    let got = his.got(&fake);
    assert_eq!(codes(&got), ["guarantee", "guarantee"]);
    assert_eq!(got[0]["values"], json!({ "name": "Toaster", "until": "2026-12-22" }));
    assert_eq!(got[1]["values"], json!({ "name": "Kaffeemaschine", "until": "2027-01-22" }));
    assert_eq!(hers.got(&fake), Vec::<Value>::new());
}

#[tokio::test]
async fn news_goes_only_to_whoever_sees_what_it_is_about() {
    let fake = Fake::start().await;
    for name in ["lina", "mara"] {
        fake.answer(&format!("POST /send/{name}"), json!({}));
    }
    let client = Client::with(&fake).begun().await;
    let owner = client.locked("correct horse").await;
    let mara = owner.invites("Mara", &[]).await;
    mara.act(json!({ "do": "addAccount", "name": "Haushalt", "balance": 200_000 })).await;
    let (hers, his) = (Browser::on(&mara, "mara").await, Browser::on(&owner, "lina").await);
    let table =
        ["15.10.2026;Netzwerk Nord;-34,95", "15.11.2026;Netzwerk Nord;-34,95", "01.12.2026;Bio-Eck Supermarkt;-950,00", "15.12.2026;Netzwerk Nord;-39,95"];
    mara.import("Haushalt", &table).await;
    mara.act(json!({ "do": "putContract", "contract": { "name": "Netzwerk Nord", "amount": 3995, "day": 15, "category": "Wohnen", "from": "2026-10" } })).await;
    mara.act(json!({ "do": "limit", "category": "Lebensmittel", "limit": 50_000 })).await;
    let holder = mara.id().await;
    let sql = "INSERT INTO bank (holder, name, way, valid_until) VALUES (?, 'Nordbank', 'enable', '2026-12-29')";
    client.app.db().execute(sql, [holder.as_str().unwrap()]).unwrap();
    tell(&client).await;
    let got = hers.got(&fake);
    let mut told = codes(&got);
    told.sort_unstable();
    assert_eq!(told, ["access", "limit", "price"]);
    assert_eq!(his.got(&fake), Vec::<Value>::new());
}

#[tokio::test]
async fn an_app_that_asks_for_itself_hears_everything_also_what_a_browser_was_told() {
    let fake = Fake::start().await;
    fake.answer("POST /send/phone", json!({}));
    let client = Client::with(&fake).begun().await;
    let phone = Browser::on(&client, "phone").await;
    silence(&client, "limit").await;
    assert_eq!(client.ok("GET", "/news", Value::Null).await, json!([]));

    client.import("Giro", &["01.12.2026;Bio-Eck Supermarkt;-409,99"]).await;
    tell(&client).await;
    assert_eq!(codes(&phone.got(&fake)), ["limit"]);
    let list = client.ok("GET", "/news", Value::Null).await;
    assert_eq!(codes(list.as_array().unwrap()), ["limit"]);
    assert_eq!(list[0]["tag"], phone.got(&fake)[0]["tag"]);
    assert_eq!(list[0]["values"], json!({ "category": "Lebensmittel", "limit": 40000, "spent": 40999, "currency": "EUR" }));

    silence(&client, "price").await;
    assert_eq!(client.ok("GET", "/news", Value::Null).await, json!([]));
}
