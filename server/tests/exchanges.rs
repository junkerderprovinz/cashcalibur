mod common;

use aws_lc_rs::encoding::{AsDer, EcPrivateKeyRfc5915Der};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair, UnparsedPublicKey};
use aws_lc_rs::{digest, hmac};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use common::{Asked, Client, Fake, named};
use serde_json::{Value, json};

async fn server(fake: &Fake) -> Client {
    fake.answer(
        "GET /api/v3/coins/markets",
        json!([
            { "id": "bitcoin", "symbol": "btc", "name": "Bitcoin", "current_price": 50000.0, "price_change_percentage_24h": 25.0 },
            { "id": "ethereum", "symbol": "eth", "name": "Ethereum", "current_price": 2000.0, "price_change_percentage_24h": null },
        ]),
    );
    Client::with(fake)
}

fn connect(way: &str, secret: &str) -> Value {
    let fields = json!({ "key": "my-key", "secret": secret, "passphrase": "my-phrase", "name": "Börsenkonto" });
    json!({ "since": 0, "way": way, "name": "Exchange", "fields": fields })
}

/// Connects an exchange and returns the coins it brought.
async fn coins(fake: &Fake, way: &str, secret: &str) -> Value {
    let c = server(fake).await;
    c.ok("POST", "/banks", connect(way, secret)).await;
    c.account("Börsenkonto").await["coins"].clone()
}

fn head(asked: &Asked, name: &str) -> String {
    asked.headers.get(name).unwrap_or_else(|| panic!("no {name}")).to_str().unwrap().to_owned()
}

fn mac(algorithm: hmac::Algorithm, secret: &[u8], text: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(algorithm, secret), text).as_ref().to_vec()
}

fn hex256(text: &str) -> String {
    hex::encode(mac(hmac::HMAC_SHA256, b"my-secret", text.as_bytes()))
}

fn base256(text: &str) -> String {
    STANDARD.encode(mac(hmac::HMAC_SHA256, b"my-secret", text.as_bytes()))
}

#[tokio::test]
async fn binance_adds_up_spot_funding_and_earn() {
    let fake = Fake::start().await;
    let spot = json!([
        { "asset": "BTC", "free": "0.1", "locked": "0.2" }, { "asset": "LDETH", "free": "2", "locked": "0" }, { "asset": "LDO", "free": "7", "locked": "0" },
    ]);
    fake.answer("GET /api/v3/account", json!({ "balances": spot }));
    fake.answer("POST /sapi/v1/asset/get-funding-asset", json!([{ "asset": "EUR", "free": "12.5", "locked": "0", "freeze": "0", "withdrawing": "0" }]));
    fake.answer("GET /sapi/v1/simple-earn/flexible/position", json!({ "rows": [{ "asset": "ETH", "totalAmount": "2" }], "total": 1 }));
    fake.answer("GET /sapi/v1/simple-earn/locked/position", json!({ "rows": [{ "asset": "ETH", "amount": "1" }], "total": 1 }));
    assert_eq!(coins(&fake, "binance", "my-secret").await, json!([["BTC", 0.30000000000000004], ["ETH", 3.0], ["EUR", 12.5], ["LDO", 7.0]]));
    let asked = fake.last("GET /api/v3/account");
    let (query, signature) = asked.query.rsplit_once("&signature=").unwrap();
    assert_eq!((head(&asked, "x-mbx-apikey").as_str(), signature), ("my-key", hex256(query).as_str()));
}

#[tokio::test]
async fn a_key_without_the_right_for_earn_still_brings_the_rest() {
    let fake = Fake::start().await;
    fake.answer("GET /api/v3/account", json!({ "balances": [{ "asset": "BTC", "free": "0.1", "locked": "0" }] }));
    for part in ["POST /sapi/v1/asset/get-funding-asset", "GET /sapi/v1/simple-earn/flexible/position", "GET /sapi/v1/simple-earn/locked/position"] {
        fake.refuse(part, 400);
    }
    assert_eq!(coins(&fake, "binance", "my-secret").await, json!([["BTC", 0.1]]));
}

#[tokio::test]
async fn a_part_that_is_down_does_not_look_like_an_empty_one() {
    let fake = Fake::start().await;
    fake.answer("GET /api/v3/account", json!({ "balances": [{ "asset": "BTC", "free": "0.1", "locked": "0" }] }));
    fake.refuse("POST /sapi/v1/asset/get-funding-asset", 500);
    let c = server(&fake).await;
    assert_eq!(c.send("POST", "/banks", connect("binance", "my-secret")).await.1, json!({ "error": "service_down" }));
}

#[tokio::test]
async fn bitcoin_de() {
    let fake = Fake::start().await;
    let balances = json!({ "btc": { "total_amount": "0.5", "available_amount": "0.4" }, "bch": { "total_amount": "0" } });
    fake.answer("GET /v4/account", json!({ "data": { "balances": balances }, "errors": [], "credits": 9 }));
    assert_eq!(coins(&fake, "btcde", "my-secret").await, json!([["BTC", 0.5]]));
    let asked = fake.last("GET /v4/account");
    let text = format!("GET#https://api.bitcoin.de/v4/account#my-key#{}#d41d8cd98f00b204e9800998ecf8427e", head(&asked, "x-api-nonce"));
    assert_eq!(head(&asked, "x-api-signature"), hex256(&text));
}

#[tokio::test]
async fn bitfinex_names_get_their_ordinary_signs() {
    let fake = Fake::start().await;
    let wallets = json!([["exchange", "BTC", 0.5, 0, 0.5], ["funding", "UST", 100, 0, 100], ["exchange", "BTCF0", 0.25, 0, 0], ["margin", "ETH", -1, 0, 0]]);
    fake.answer("POST /v2/auth/r/wallets", wallets);
    assert_eq!(coins(&fake, "bitfinex", "my-secret").await, json!([["BTC", 0.75], ["USDT", 100.0]]));
    let asked = fake.last("POST /v2/auth/r/wallets");
    let text = format!("/api/v2/auth/r/wallets{}{}", head(&asked, "bfx-nonce"), asked.body);
    assert_eq!(head(&asked, "bfx-signature"), hex::encode(mac(hmac::HMAC_SHA384, b"my-secret", text.as_bytes())));
}

#[tokio::test]
async fn bitget_with_either_kind_of_account() {
    let fake = Fake::start().await;
    fake.answer("GET /api/v3/account/assets", json!({ "code": "00000", "data": { "assets": [{ "coin": "BTC", "balance": "0.5" }] } }));
    fake.answer("GET /api/v3/account/funding-assets", json!({ "code": "00000", "data": [{ "coin": "USDT", "balance": "10" }] }));
    assert_eq!(coins(&fake, "bitget", "my-secret").await, json!([["BTC", 0.5], ["USDT", 10.0]]));
    let asked = fake.last("GET /api/v3/account/assets");
    assert_eq!(head(&asked, "access-sign"), base256(&format!("{}GET/api/v3/account/assets", head(&asked, "access-timestamp"))));
    assert_eq!(head(&asked, "access-passphrase"), "my-phrase");

    fake.refuse("GET /api/v3/account/assets", 400);
    fake.answer("GET /api/v2/spot/account/assets", json!({ "code": "00000", "data": [{ "coin": "BTC", "available": "1", "frozen": "0.5", "locked": "0" }] }));
    fake.answer("GET /api/v2/account/funding-assets", json!({ "code": "00000", "data": [{ "coin": "USDT", "available": "10", "frozen": "" }] }));
    fake.answer("GET /api/v2/earn/account/assets", json!({ "code": "00000", "data": [{ "coin": "USDT", "amount": "5" }] }));
    assert_eq!(coins(&fake, "bitget", "my-secret").await, json!([["BTC", 1.5], ["USDT", 15.0]]));
}

#[tokio::test]
async fn bitpanda_brings_coins_shares_and_the_end_of_its_key() {
    let fake = Fake::start().await;
    fake.answer(
        "GET /v1/portfolio",
        json!({ "data": [
            { "asset_id": "a1", "balance": { "value": "0.5" }, "currency_balance": { "value": "25000" }, "average_buy_price": { "value": "30000" } },
            { "asset_id": "a2", "balance": { "value": "4" }, "currency_balance": { "value": "500" }, "average_buy_price": { "value": "100" } },
            { "currency_id": "c1", "balance": { "value": "20" }, "currency_balance": { "value": "20" } },
        ] }),
    );
    let assets = json!([
        { "id": "a1", "name": "Bitcoin", "symbol": "BTC", "isin": null, "type": "cryptocoin" },
        { "id": "a2", "name": "Acme", "symbol": "ACME", "isin": "US0000000001", "type": "stock" },
    ]);
    fake.answer("GET /v1/assets", json!({ "data": assets, "has_next_page": false }));
    fake.answer("GET /v1/currencies", json!({ "data": [{ "id": "c1", "symbol": "EUR", "name": "Euro" }] }));
    fake.answer("GET /v1/api-keys/current", json!({ "data": { "expires_at": "2027-06-30T10:00:00Z" } }));
    let c = server(&fake).await;
    let body = json!({ "since": 0, "way": "bitpanda", "name": "Bitpanda", "fields": { "key": "my-key", "name": "Börsenkonto" } });
    c.ok("POST", "/banks", body).await;
    let state = c.state().await;
    assert_eq!(named(&state["accounts"], "Börsenkonto")["coins"], json!([["BTC", 0.5], ["EUR", 20.0]]));
    let share = named(&state["positions"], "Acme");
    assert_eq!((&share["isin"], &share["pieces"], &share["price"], &share["paid"]), (&json!("US0000000001"), &json!(4.0), &json!(125.0), &json!(100.0)));
    assert_eq!(state["banks"][0]["until"], "2027-06-30");
    assert_eq!(head(&fake.last("GET /v1/portfolio"), "x-api-key"), "my-key");
}

#[tokio::test]
async fn bitstamp() {
    let fake = Fake::start().await;
    fake.answer("POST /api/v2/account_balances/", json!([{ "currency": "btc", "total": "0.5", "available": "0.5", "reserved": "0" }]));
    assert_eq!(coins(&fake, "bitstamp", "my-secret").await, json!([["BTC", 0.5]]));
    let asked = fake.last("POST /api/v2/account_balances/");
    let (nonce, at) = (head(&asked, "x-auth-nonce"), head(&asked, "x-auth-timestamp"));
    assert_eq!(nonce.len(), 36);
    assert_eq!(head(&asked, "x-auth-signature"), hex256(&format!("BITSTAMP my-keyPOSTwww.bitstamp.net/api/v2/account_balances/{nonce}{at}v2")));
}

#[tokio::test]
async fn bitvavo() {
    let fake = Fake::start().await;
    fake.answer("GET /v2/balance", json!([{ "symbol": "EUR", "available": "5", "inOrder": "1" }, { "symbol": "ETH", "available": "1", "inOrder": "0" }]));
    fake.answer("GET /v2/stakingBalance", json!([{ "symbol": "ETH", "amount": "2" }]));
    assert_eq!(coins(&fake, "bitvavo", "my-secret").await, json!([["ETH", 3.0], ["EUR", 6.0]]));
    let asked = fake.last("GET /v2/balance");
    assert_eq!(head(&asked, "bitvavo-access-signature"), hex256(&format!("{}GET/v2/balance", head(&asked, "bitvavo-access-timestamp"))));
}

#[tokio::test]
async fn bybit() {
    let fake = Fake::start().await;
    let ok = |result: Value| json!({ "retCode": 0, "retMsg": "OK", "result": result });
    fake.answer("GET /v5/account/wallet-balance", ok(json!({ "list": [{ "coin": [{ "coin": "BTC", "walletBalance": "0.5" }] }] })));
    fake.answer("GET /v5/asset/transfer/query-account-coins-balance", ok(json!({ "balance": [{ "coin": "BTC", "walletBalance": "0.25" }] })));
    fake.answer("GET /v5/earn/position", ok(json!({ "list": [{ "coin": "ETH", "amount": "1" }] })));
    // Both kinds of earn are asked for, and the fake gives the same answer to each.
    assert_eq!(coins(&fake, "bybit", "my-secret").await, json!([["BTC", 0.75], ["ETH", 2.0]]));
    let asked = fake.last("GET /v5/account/wallet-balance");
    let text = format!("{}my-key{}{}", head(&asked, "x-bapi-timestamp"), head(&asked, "x-bapi-recv-window"), asked.query);
    assert_eq!(head(&asked, "x-bapi-sign"), hex256(&text));

    fake.answer("GET /v5/account/wallet-balance", json!({ "retCode": 10003, "retMsg": "API key is invalid." }));
    let c = server(&fake).await;
    assert_eq!(c.send("POST", "/banks", connect("bybit", "my-secret")).await.1, json!({ "error": "access_refused" }));
    fake.answer("GET /v5/account/wallet-balance", json!({ "retCode": 10006, "retMsg": "Too many visits!" }));
    assert_eq!(c.send("POST", "/banks", connect("bybit", "my-secret")).await.1, json!({ "error": "service_busy" }));
}

#[tokio::test]
async fn coinbase_is_asked_with_a_signed_token() {
    let fake = Fake::start().await;
    fake.answer(
        "GET /v2/accounts",
        json!({ "data": [
            { "type": "wallet", "currency": { "code": "BTC" }, "balance": { "amount": "0.5", "currency": "BTC" } },
            { "type": "fiat", "currency": { "code": "EUR" }, "balance": { "amount": "7.50", "currency": "EUR" } },
        ], "pagination": { "next_uri": null } }),
    );
    let pair = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
    let der: EcPrivateKeyRfc5915Der = pair.private_key().as_der().unwrap();
    // Copied out of the downloaded file, a key has its line breaks as two characters.
    let (what, body) = ("EC PRIVATE KEY", STANDARD.encode(der.as_ref()));
    let pem = format!("-----BEGIN {what}-----\\n{body}\\n-----END {what}-----\\n");
    assert_eq!(coins(&fake, "coinbase", &pem).await, json!([["BTC", 0.5], ["EUR", 7.5]]));
    let token = fake.last("GET /v2/accounts").authorization;
    let parts: Vec<&str> = token.strip_prefix("Bearer ").unwrap().split('.').collect();
    let part = |i: usize| -> Value { serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[i]).unwrap()).unwrap() };
    assert_eq!((&part(0)["kid"], &part(0)["alg"]), (&json!("my-key"), &json!("ES256")));
    assert_eq!((&part(1)["sub"], &part(1)["uri"]), (&json!("my-key"), &json!("GET api.coinbase.com/v2/accounts")));
    let public = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, pair.public_key().as_ref());
    public.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &URL_SAFE_NO_PAD.decode(parts[2]).unwrap()).unwrap();
}

#[tokio::test]
async fn a_secret_that_cannot_sign_is_said_before_anybody_is_asked() {
    let fake = Fake::start().await;
    let c = server(&fake).await;
    for way in ["coinbase", "kraken"] {
        assert_eq!(c.send("POST", "/banks", connect(way, "not a key")).await.1, json!({ "error": "secret_wrong" }), "{way}");
    }
    assert!(fake.asked().is_empty());
}

#[tokio::test]
async fn crypto_com() {
    let fake = Fake::start().await;
    let balances = json!([{ "instrument_name": "BTC", "quantity": "0.5" }]);
    fake.answer("POST /exchange/v1/private/user-balance", json!({ "code": 0, "result": { "data": [{ "position_balances": balances }] } }));
    let staked = json!([{ "underlying_inst_name": "ETH", "staked_quantity": "2" }]);
    fake.answer("POST /exchange/v1/private/staking/get-staking-position", json!({ "code": 0, "result": { "data": staked } }));
    assert_eq!(coins(&fake, "crypto_com", "my-secret").await, json!([["BTC", 0.5], ["ETH", 2.0]]));
    let body: Value = serde_json::from_str(&fake.last("POST /exchange/v1/private/user-balance").body).unwrap();
    assert_eq!(body["sig"], hex256(&format!("private/user-balance{}my-key{}", body["id"], body["nonce"])));
}

#[tokio::test]
async fn gate() {
    let fake = Fake::start().await;
    fake.answer("GET /api/v4/spot/accounts", json!([{ "currency": "BTC", "available": "0.5", "locked": "0.5" }]));
    fake.refuse("GET /api/v4/unified/accounts", 400);
    fake.answer("GET /api/v4/earn/uni/lends", json!([{ "currency": "USDT", "amount": "20" }]));
    assert_eq!(coins(&fake, "gate", "my-secret").await, json!([["BTC", 1.0], ["USDT", 20.0]]));
    let asked = fake.last("GET /api/v4/spot/accounts");
    let nothing = hex::encode(digest::digest(&digest::SHA512, b""));
    let text = format!("GET\n/api/v4/spot/accounts\n\n{nothing}\n{}", head(&asked, "timestamp"));
    assert_eq!(head(&asked, "sign"), hex::encode(mac(hmac::HMAC_SHA512, b"my-secret", text.as_bytes())));

    fake.answer("GET /api/v4/unified/accounts", json!({ "balances": { "BTC": { "available": "1", "freeze": "0", "equity": "1" } } }));
    assert_eq!(coins(&fake, "gate", "my-secret").await, json!([["BTC", 1.0], ["USDT", 20.0]]), "a unified account shows the same coins again");
}

#[tokio::test]
async fn gemini() {
    let fake = Fake::start().await;
    fake.answer("POST /v1/balances", json!([{ "currency": "BTC", "amount": "0.5" }]));
    fake.answer("POST /v1/balances/staking", json!([{ "currency": "ETH", "balance": 2 }]));
    assert_eq!(coins(&fake, "gemini", "my-secret").await, json!([["BTC", 0.5], ["ETH", 2.0]]));
    let asked = fake.last("POST /v1/balances");
    let payload = head(&asked, "x-gemini-payload");
    let said: Value = serde_json::from_slice(&STANDARD.decode(&payload).unwrap()).unwrap();
    assert_eq!(said["request"], "/v1/balances");
    assert_eq!(head(&asked, "x-gemini-signature"), hex::encode(mac(hmac::HMAC_SHA384, b"my-secret", payload.as_bytes())));
}

#[tokio::test]
async fn htx() {
    let fake = Fake::start().await;
    fake.answer("GET /v1/account/accounts", json!({ "status": "ok", "data": [{ "id": 77, "type": "spot", "state": "working" }] }));
    let list = json!([{ "currency": "btc", "type": "trade", "balance": "0.5" }, { "currency": "btc", "type": "frozen", "balance": "0.25" }, { "currency": "btc", "type": "loan", "balance": "-1" }]);
    fake.answer("GET /v1/account/accounts/77/balance", json!({ "status": "ok", "data": { "list": list } }));
    assert_eq!(coins(&fake, "htx", "my-secret").await, json!([["BTC", 0.75]]));
    let asked = fake.last("GET /v1/account/accounts");
    let (query, signature) = asked.query.rsplit_once("&Signature=").unwrap();
    let expected = base256(&format!("GET\napi.huobi.pro\n/v1/account/accounts\n{query}"));
    assert_eq!(signature, expected.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D"));
}

#[tokio::test]
async fn kraken_counts_what_is_staked() {
    let fake = Fake::start().await;
    let result = json!({ "BTC": "0.5", "BTC.B": "0.1", "ETH2.S": "2", "DOT28.S": "3", "DOT.F": "1", "EUR": "4.25", "SOL": "0" });
    fake.answer("POST /0/private/Balance", json!({ "error": [], "result": result }));
    assert_eq!(coins(&fake, "kraken", "bXktc2VjcmV0").await, json!([["BTC", 0.6], ["DOT", 4.0], ["ETH", 2.0], ["EUR", 4.25]]));
    let asked = fake.last("POST /0/private/Balance");
    let nonce = asked.body.strip_prefix("nonce=").unwrap().strip_suffix("&assetVersion=1").unwrap();
    let mut text = b"/0/private/Balance".to_vec();
    text.extend(digest::digest(&digest::SHA256, format!("{nonce}{}", asked.body).as_bytes()).as_ref());
    assert_eq!(head(&asked, "api-sign"), STANDARD.encode(mac(hmac::HMAC_SHA512, b"my-secret", &text)));

    let c = server(&fake).await;
    fake.answer("POST /0/private/Balance", json!({ "error": ["EAPI:Invalid key"] }));
    assert_eq!(c.send("POST", "/banks", connect("kraken", "bXktc2VjcmV0")).await.1, json!({ "error": "access_refused" }));
    fake.answer("POST /0/private/Balance", json!({ "error": ["EAPI:Rate limit exceeded"] }));
    assert_eq!(c.send("POST", "/banks", connect("kraken", "bXktc2VjcmV0")).await.1, json!({ "error": "service_busy" }));
}

#[tokio::test]
async fn kucoin() {
    let fake = Fake::start().await;
    let list = json!([{ "currency": "BTC", "type": "main", "balance": "0.5" }, { "currency": "BTC", "type": "trade", "balance": "0.25" }]);
    fake.answer("GET /api/v1/accounts", json!({ "code": "200000", "data": list }));
    fake.answer("GET /api/v1/earn/hold-assets", json!({ "code": "200000", "data": { "items": [{ "currency": "ETH", "holdAmount": "1" }] } }));
    assert_eq!(coins(&fake, "kucoin", "my-secret").await, json!([["BTC", 0.75], ["ETH", 1.0]]));
    let asked = fake.last("GET /api/v1/earn/hold-assets");
    assert_eq!(head(&asked, "kc-api-sign"), base256(&format!("{}GET/api/v1/earn/hold-assets?{}", head(&asked, "kc-api-timestamp"), asked.query)));
    assert_eq!(head(&asked, "kc-api-passphrase"), base256("my-phrase"));
}

#[tokio::test]
async fn okx_adds_up_trading_funding_and_earn() {
    let fake = Fake::start().await;
    let ok = |data: Value| json!({ "code": "0", "data": data });
    fake.answer("GET /api/v5/account/balance", ok(json!([{ "details": [{ "ccy": "BTC", "cashBal": "0.5" }] }])));
    fake.answer("GET /api/v5/asset/balances", ok(json!([{ "ccy": "BTC", "bal": "0.25" }])));
    fake.answer("GET /api/v5/finance/savings/balance", ok(json!([{ "ccy": "USDT", "amt": "10" }])));
    fake.answer("GET /api/v5/finance/staking-defi/orders-active", ok(json!([{ "investData": [{ "ccy": "ETH", "amt": "1" }] }])));
    assert_eq!(coins(&fake, "okx", "my-secret").await, json!([["BTC", 0.75], ["ETH", 1.0], ["USDT", 10.0]]));
    let asked = fake.last("GET /api/v5/account/balance");
    let at = head(&asked, "ok-access-timestamp");
    assert!(at.len() == 24 && at.ends_with('Z'), "{at}");
    assert_eq!(head(&asked, "ok-access-sign"), base256(&format!("{at}GET/api/v5/account/balance")));
}

#[tokio::test]
async fn poloniex() {
    let fake = Fake::start().await;
    fake.answer("GET /accounts/balances", json!([{ "balances": [{ "currency": "BTC", "available": "0.5", "hold": "0.5" }] }]));
    assert_eq!(coins(&fake, "poloniex", "my-secret").await, json!([["BTC", 1.0]]));
    let asked = fake.last("GET /accounts/balances");
    assert_eq!(head(&asked, "signature"), base256(&format!("GET\n/accounts/balances\nsignTimestamp={}", head(&asked, "signtimestamp"))));
}

#[tokio::test]
async fn crumbs_worth_less_than_a_cent_are_left_out() {
    let fake = Fake::start().await;
    fake.answer(
        "GET /accounts/balances",
        json!([{ "balances": [{ "currency": "BTC", "available": "0.0000001", "hold": "0" }, { "currency": "ETH", "available": "1", "hold": "0" }] }]),
    );
    assert_eq!(coins(&fake, "poloniex", "my-secret").await, json!([["ETH", 1.0]]));
}

#[tokio::test]
async fn a_new_key_for_the_same_exchange_replaces_the_old_one() {
    let fake = Fake::start().await;
    fake.answer("GET /accounts/balances", json!([{ "balances": [{ "currency": "BTC", "available": "1", "hold": "0" }] }]));
    let c = server(&fake).await;
    c.ok("POST", "/banks", connect("poloniex", "old")).await;
    let answer = c.ok("POST", "/banks", connect("poloniex", "my-secret")).await;
    let state = c.state().await;
    assert_eq!(answer["result"], "Exchange");
    assert_eq!((state["banks"].as_array().unwrap().len(), state["accounts"].as_array().unwrap().len()), (1, 1));
    assert!(!state.to_string().contains("my-"), "keys stay on the server");
}

#[tokio::test]
async fn prices_are_only_asked_for_coins_that_are_there() {
    let fake = Fake::start().await;
    let list =
        |free: &str| json!([{ "balances": [{ "currency": "BTC", "available": free, "hold": "0" }, { "currency": "ETH", "available": "0", "hold": "0" }] }]);
    fake.answer("GET /accounts/balances", list("0"));
    let c = server(&fake).await;
    c.ok("POST", "/banks", connect("poloniex", "my-secret")).await;
    assert!(fake.asked().iter().all(|a| a.what != "GET /api/v3/coins/markets"));
    fake.answer("GET /accounts/balances", list("1"));
    c.ok("POST", "/banks/Exchange/fetch", json!({ "since": 0 })).await;
    let asked = fake.last("GET /api/v3/coins/markets").query.to_lowercase();
    assert!(asked.contains("btc") && !asked.contains("eth"), "{asked}");
}
