mod common;

use common::{Client, Fake, named};
use serde_json::{Value, json};

const FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const SECOND: &str = "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g";
const CHANGE: &str = "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el";
/// The account of the test vectors in BIP 84, which owns the three above.
const ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const ETHER: &str = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
const SOLANA: &str = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM";

fn chain(satoshis: i64, used: i64) -> Value {
    json!({
        "chain_stats": { "funded_txo_sum": satoshis + 1000, "spent_txo_sum": 1000, "tx_count": used },
        "mempool_stats": { "funded_txo_sum": 0, "spent_txo_sum": 0, "tx_count": 0 },
    })
}

async fn connect(c: &Client, bank: &str, address: &str, name: &str) -> (axum::http::StatusCode, Value) {
    c.send("POST", "/banks", json!({ "since": 0, "way": "address", "name": bank, "fields": { "address": address, "name": name } })).await
}

#[tokio::test]
async fn a_bitcoin_address_brings_its_balance() {
    let fake = Fake::start().await;
    fake.answer(&format!("GET /api/address/{FIRST}"), chain(50_000_000, 2));
    let c = Client::with(&fake);
    assert!(connect(&c, "Bitcoin-Adresse", &format!(" {} ", FIRST.to_uppercase()), "Hardware-Wallet").await.0.is_success());
    let account = c.account("Hardware-Wallet").await;
    assert_eq!((&account["coins"], &account["address"], &account["kind"]), (&json!([["BTC", 0.5]]), &json!(FIRST), &json!("krypto")));
    assert_eq!(account["bank"], "Bitcoin-Adresse");
}

#[tokio::test]
async fn a_second_address_joins_the_first_and_a_deleted_one_is_not_asked_for_again() {
    let fake = Fake::start().await;
    fake.answer("GET /api/address/*", chain(10_000_000, 1));
    let c = Client::with(&fake);
    connect(&c, "Bitcoin-Adresse", FIRST, "Tresor").await;
    let (_, answer) = connect(&c, "Bitcoin-Adresse", SECOND, "Handy").await;
    assert_eq!(answer["result"], "Bitcoin-Adresse");
    let state = c.state().await;
    assert_eq!((state["banks"].as_array().unwrap().len(), state["accounts"].as_array().unwrap().len()), (1, 2));

    fake.answer("GET /api/address/*", chain(20_000_000, 2));
    c.ok("POST", "/banks/Bitcoin-Adresse/fetch", json!({ "since": 0 })).await;
    let state = c.state().await;
    for name in ["Tresor", "Handy"] {
        assert_eq!(named(&state["accounts"], name)["coins"], json!([["BTC", 0.2]]), "{name}");
    }

    c.act(json!({ "do": "deleteAccount", "id": named(&state["accounts"], "Tresor")["id"] })).await;
    let before = fake.asked().len();
    c.ok("POST", "/banks/Bitcoin-Adresse/fetch", json!({ "since": 0 })).await;
    let asked: Vec<String> = fake.asked()[before..].iter().map(|a| a.what.clone()).filter(|w| w.contains("/address/")).collect();
    assert_eq!(asked, [format!("GET /api/address/{SECOND}")]);
}

#[tokio::test]
async fn an_extended_key_finds_all_addresses_and_never_leaves_the_server() {
    let fake = Fake::start().await;
    fake.answer("GET /api/address/*", chain(0, 0));
    fake.answer(&format!("GET /api/address/{FIRST}"), chain(0, 2));
    fake.answer(&format!("GET /api/address/{SECOND}"), chain(50_000_000, 1));
    fake.answer(&format!("GET /api/address/{CHANGE}"), chain(25_000_000, 1));
    let c = Client::with(&fake);
    connect(&c, "Bitcoin-Adresse", ZPUB, "").await;
    let account = c.account("Wallet").await;
    assert_eq!((&account["coins"], &account["address"]), (&json!([["BTC", 0.75]]), &json!(ZPUB)));
    let asked = fake.asked();
    assert!(asked.iter().all(|a| !format!("{a:?}").contains("zpub")));
    // Twenty unused ones in a row end the search, among the change as well.
    assert_eq!(asked.iter().filter(|a| a.what.contains("/address/")).count(), 80);
}

#[tokio::test]
async fn litecoin() {
    let fake = Fake::start().await;
    fake.answer("GET /api/address/*", chain(300_000_000, 1));
    for address in ["ltc1qw508d6qejxtdg4y5r3zarvary0c5xw7kgmn4n9", "LdP8Qox1VAhCzLJNqrr74YovaWYyNBUWvL"] {
        let c = Client::with(&fake);
        connect(&c, "Litecoin-Adresse", address, "").await;
        assert_eq!(c.account("Wallet").await["coins"], json!([["LTC", 3.0]]));
    }
}

#[tokio::test]
async fn ether_comes_with_its_tokens() {
    let fake = Fake::start().await;
    let word = |value: u128| format!("0x{value:064x}");
    let mut answers: Vec<Value> = (2..=30).map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": word(0) })).collect();
    answers.push(json!({ "jsonrpc": "2.0", "id": 1, "result": word(25_500_000) }));
    answers.push(json!({ "jsonrpc": "2.0", "id": 0, "result": "0x14d1120d7b160000" }));
    fake.answer("POST /", json!(answers));
    let c = Client::with(&fake);
    connect(&c, "Ethereum-Adresse", &ETHER.to_lowercase(), "").await;
    let account = c.account("Wallet").await;
    assert_eq!((&account["coins"], &account["address"]), (&json!([["ETH", 1.5], ["USDT", 25.5]]), &json!(ETHER)));
    let asked: Value = serde_json::from_str(&fake.last("POST /").body).unwrap();
    assert_eq!(asked[0]["method"], "eth_getBalance");
    assert_eq!(asked[1]["params"][0]["data"], format!("0x70a08231000000000000000000000000{}", ETHER[2..].to_lowercase()));
}

#[tokio::test]
async fn the_second_ethereum_host_is_asked_when_one_call_failed_at_the_first() {
    let whole = |wei: &str| -> Value { (0..=30).map(|id| json!({ "id": id, "result": if id == 0 { wei } else { "0x0" } })).collect() };
    let mut broken = whole("0xde0b6b3a7640000");
    broken[7] = json!({ "id": 7, "error": { "code": -32005, "message": "limit exceeded" } });

    let fake = Fake::start().await;
    fake.answers("POST /", &[(200, broken.clone()), (200, whole("0x1bc16d674ec80000"))]);
    let c = Client::with(&fake);
    connect(&c, "Ethereum-Adresse", ETHER, "").await;
    assert_eq!(c.account("Wallet").await["coins"], json!([["ETH", 2.0]]));
    assert_eq!(fake.asked().iter().filter(|a| a.what == "POST /").count(), 2);

    let fake = Fake::start().await;
    fake.answer("POST /", broken);
    assert_eq!(connect(&Client::with(&fake), "Ethereum-Adresse", ETHER, "").await.1, json!({ "error": "service_unclear" }));
}

#[tokio::test]
async fn solana_comes_with_tokens_and_what_is_staked() {
    let fake = Fake::start().await;
    let token =
        |mint: &str, amount: &str| json!({ "account": { "data": { "parsed": { "info": { "mint": mint, "tokenAmount": { "uiAmountString": amount } } } } } });
    fake.answer(
        "POST /",
        json!([
            { "id": 0, "result": { "value": 1_500_000_000 } },
            { "id": 1, "result": { "value": [token("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "12.5"), token("SomethingNobodyAskedFor", "1000000")] } },
            { "id": 2, "result": [{ "account": { "lamports": 2_000_000_000 } }] },
        ]),
    );
    let c = Client::with(&fake);
    connect(&c, "Solana-Adresse", SOLANA, "").await;
    assert_eq!(c.account("Wallet").await["coins"], json!([["SOL", 3.5], ["USDC", 12.5]]));
}

#[tokio::test]
async fn an_address_with_a_typo_is_turned_down_before_anybody_is_asked() {
    let fake = Fake::start().await;
    let c = Client::with(&fake);
    for address in [
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyv",
        "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb",
        "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1Beaed",
        "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL",
        &ZPUB.replace("GutZYs", "GutZYt"),
        "xprv9s21ZrQH143K31xYSDQpPDxsXRTUcvj2iNHm5NUtrGiGG5e2DtALGdso3pGz6ssrdK4PFmM8NSpSBHNqPqm55Qn3LqFtT2emdEXVYsCzC2U",
        "legal winner thank year wave sausage worth useful legal winner thank yellow",
    ] {
        assert_eq!(connect(&c, "Wallet", address, "").await.1, json!({ "error": "address_wrong" }), "{address}");
    }
    assert!(fake.asked().is_empty());
}

#[tokio::test]
async fn an_archived_wallet_comes_back_when_its_address_is_typed_in_again() {
    let fake = Fake::start().await;
    fake.answer("GET /api/address/*", chain(10_000_000, 1));
    let c = Client::with(&fake);
    connect(&c, "Bitcoin", FIRST, "Alt").await;
    connect(&c, "Bitcoin", SECOND, "Neu").await;
    c.act(json!({ "do": "patchAccount", "id": c.account("Alt").await["id"], "archived": true })).await;
    c.ok("POST", "/banks/Bitcoin/fetch", json!({ "since": 0 })).await;
    connect(&c, "Bitcoin", SECOND, "Neu").await;
    assert_eq!(c.account("Alt").await["archived"], true);
    connect(&c, "Bitcoin", FIRST, "Alt").await;
    assert_eq!(c.account("Alt").await["archived"], false);
}
