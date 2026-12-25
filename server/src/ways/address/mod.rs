//! Wallets that are looked up by their public address on the chain itself.

mod keys;
mod reading;

use futures_util::{StreamExt, TryStreamExt, stream};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Delivered, Delivery, Fields, typed};
use crate::error::{Error, Result};
use crate::outside::{self, Outside};
use keys::Form;
use reading::Wallet;

const UNCLEAR: Error = Error::Upstream("service_unclear");

/// The second is asked when the first has no answer.
const BITCOIN: [&str; 2] = ["https://blockstream.info/api", "https://mempool.space/api"];
const LITECOIN: [&str; 1] = ["https://litecoinspace.org/api"];
const ETHEREUM: [&str; 2] = ["https://ethereum-rpc.publicnode.com", "https://cloudflare-eth.com"];
const SOLANA: [&str; 1] = ["https://api.mainnet-beta.solana.com"];

/// How many unused addresses in a row end the search, as wallets do it.
const GAP: u32 = 20;

/// Tokens on Ethereum with their contract and decimals. A list of our own keeps
/// out the worthless ones that strangers send around.
const TOKENS: [(&str, &str, i32); 30] = [
    ("USDT", "dac17f958d2ee523a2206206994597c13d831ec7", 6),
    ("USDC", "a0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", 6),
    ("DAI", "6b175474e89094c44da98b954eedeac495271d0f", 18),
    ("USDS", "dc035d45d973e3ec169d2276ddab16f1e407384f", 18),
    ("PYUSD", "6c3ea9036406852006290770bedfcaba0e23a0e8", 6),
    ("EURC", "1abaea1f7c830bd89acc67ec4af516284b1bc33c", 6),
    ("WETH", "c02aaa39b223fe8d0a0e5c4f27ead9083c756cc2", 18),
    ("STETH", "ae7ab96520de3a18e5e111b5eaab095312d7fe84", 18),
    ("WSTETH", "7f39c581f595b53c5cb19bd0b3f8da6c935e2ca0", 18),
    ("WEETH", "cd5fe23c85820f7b72d0926fc9b05b43e359b7ee", 18),
    ("RETH", "ae78736cd615f374d3085123a210448e74fc6393", 18),
    ("WBTC", "2260fac5e5542a773aa44fbcfedf7c193bc2c599", 8),
    ("CBBTC", "cbb7c0000ab88b473b1f5afd9ef808440eed33bf", 8),
    ("LINK", "514910771af9ca656af840dff83e8264ecf986ca", 18),
    ("UNI", "1f9840a85d5af5bf1d1762f925bdaddc4201f984", 18),
    ("AAVE", "7fc66500c84a76ad7e9c93437bfc5ac33e2ddae9", 18),
    ("SHIB", "95ad61b0a150d79219dcf64e1e6cc01f0b64c4ce", 18),
    ("PEPE", "6982508145454ce325ddbe47a25d4ec3d2311933", 18),
    ("PAXG", "45804880de22913dafe09f4980848ece6ecbaf78", 18),
    ("XAUT", "68749665ff8d2d112fa859aa293f07a622782f38", 6),
    ("ENA", "57e114b691db790c35207b2e685d4a43181e6061", 18),
    ("ONDO", "faba6f8e4a5e8ab82f62fe7c39859fa577269be3", 18),
    ("LDO", "5a98fcbea516cf06857215779fd812ca3bef1b32", 18),
    ("CRV", "d533a949740bb3306d119cc777fa900ba034cd52", 18),
    ("SKY", "56072c95faa701256059aa122697b133aded9279", 18),
    ("GRT", "c944e90c64b2c07662a292be6244bdf05cda44a7", 18),
    ("ENS", "c18360217d8f7ab5e7c516566761ea12ce7f9d72", 18),
    ("COMP", "c00e94cb662c3520282e6f5717214004a7f26888", 18),
    ("POL", "455e53cbb86018ac2b8092fdcd39d8444affc3f6", 18),
    ("QNT", "4a220e6096b25eadb88358cb44068a3248254675", 18),
];

const MINTS: [(&str, &str); 16] = [
    ("USDC", "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"),
    ("USDT", "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"),
    ("EURC", "HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr"),
    ("SOL", "So11111111111111111111111111111111111111112"),
    ("JITOSOL", "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn"),
    ("MSOL", "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So"),
    ("JUP", "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"),
    ("JTO", "jtojtomepa8beP8AuQc6eXt5FriJwfFMwQx2v2f9mCL"),
    ("BONK", "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263"),
    ("RAY", "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R"),
    ("PYTH", "HZ1JovNiVvGrGNiiYvEozEVgZ58xaU3RKwX8eACQBCt3"),
    ("HNT", "hntyVP6YFm1Hg25TN9WGLqM12b8TQmcknKrdu1oxWux"),
    ("RENDER", "rndrizKT3MK1iimdxRdWabcF7Zg7AR5T4nud4EkHBof"),
    ("WIF", "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm"),
    ("PENGU", "2zMMhcVQEXDtdE6vsFS7S7D5oUodfJHE8vd1gnBouauv"),
    ("TRUMP", "6p6xgHyF7AeE6TZkSmFsko444wqoP15icUSqi2jfGiPN"),
];

#[derive(Serialize, Deserialize)]
struct Known {
    address: String,
    /// What the account is called when it comes in for the first time.
    name: String,
}

pub fn open(fields: &Fields) -> Result<Value> {
    let (_, address) = reading::read(typed(fields, "address")?).ok_or(Error::Invalid("address_wrong"))?;
    Ok(json!([Known { address, name: typed(fields, "name").unwrap_or("Wallet").to_owned() }]))
}

/// The addresses at a bank follow from its accounts, so that one more joins
/// them and a deleted one is not looked up any longer.
pub fn known(db: &Connection, bank: &str) -> Result<Value> {
    let mut read = db.prepare("SELECT bank_ref, name FROM account WHERE bank_id = (SELECT id FROM bank WHERE name = ?)")?;
    let list = read.query_map([bank], |r| Ok(Known { address: r.get(0)?, name: r.get(1)? }))?;
    Ok(json!(list.collect::<rusqlite::Result<Vec<_>>>()?))
}

pub async fn fetch(outside: &Outside, access: &Value) -> Result<Delivery> {
    let mut accounts = vec![];
    for Known { address, name } in Vec::<Known>::deserialize(access)? {
        let (wallet, _) = reading::read(&address).ok_or(Error::Invalid("address_wrong"))?;
        let coins = match wallet {
            Wallet::Bitcoin => vec![("BTC".to_owned(), look(outside, &BITCOIN, &address).await?.0)],
            Wallet::Keys(key, forms) => vec![("BTC".to_owned(), search(outside, &key, forms).await?)],
            Wallet::Litecoin => vec![("LTC".to_owned(), look(outside, &LITECOIN, &address).await?.0)],
            Wallet::Ethereum => ethereum(outside, &address).await?,
            Wallet::Solana => solana(outside, &address).await?,
        };
        accounts.push(Delivered { reference: address.clone(), name, kind: Some("krypto"), address: Some(address), coins: Some(coins), ..Delivered::default() });
    }
    Ok(Delivery { accounts, ..Delivery::default() })
}

#[derive(Deserialize)]
struct Address {
    chain_stats: Stats,
    mempool_stats: Stats,
}

#[derive(Deserialize)]
struct Stats {
    funded_txo_sum: i64,
    spent_txo_sum: i64,
    tx_count: i64,
}

/// What an address holds and whether it was ever used.
async fn look(outside: &Outside, hosts: &[&str], address: &str) -> Result<(f64, bool)> {
    let mut answer = Err(UNCLEAR);
    for host in hosts {
        answer = outside::json::<Address>(outside.get(&format!("{host}/address/{address}"))).await;
        if answer.is_ok() {
            break;
        }
    }
    let Address { chain_stats: chain, mempool_stats: waiting } = answer?;
    let satoshis = chain.funded_txo_sum - chain.spent_txo_sum + waiting.funded_txo_sum - waiting.spent_txo_sum;
    Ok((satoshis as f64 / 1e8, chain.tx_count + waiting.tx_count > 0))
}

/// Adds up all addresses of an extended key. They are worked out here, since
/// whoever has the key can watch the whole wallet for good.
async fn search(outside: &Outside, key: &keys::Key, forms: &[Form]) -> Result<f64> {
    let mut sum = 0.0;
    for form in forms {
        for branch in [0, 1] {
            let branch = key.child(branch).ok_or(UNCLEAR)?;
            let mut used = false;
            for start in (0..).step_by(GAP as usize) {
                let addresses: Vec<String> = (start..start + GAP).filter_map(|i| Some(branch.child(i)?.address(*form))).collect();
                let found: Vec<(f64, bool)> =
                    stream::iter(addresses).map(|a| async move { look(outside, &BITCOIN, &a).await }).buffered(4).try_collect().await?;
                if !found.iter().any(|f| f.1) {
                    break;
                }
                used = true;
                sum += found.iter().map(|f| f.0).sum::<f64>();
            }
            // Change only comes back to a wallet that was paid something.
            if !used {
                break;
            }
        }
    }
    Ok(sum)
}

async fn ethereum(outside: &Outside, address: &str) -> Result<Vec<(String, f64)>> {
    let holder = address[2..].to_lowercase();
    let call = |(i, (_, contract, _)): (usize, &(&str, &str, i32))| {
        let data = format!("0x70a08231{holder:0>64}");
        json!({ "jsonrpc": "2.0", "id": i + 1, "method": "eth_call", "params": [{ "to": format!("0x{contract}"), "data": data }, "latest"] })
    };
    let mut calls = vec![json!({ "jsonrpc": "2.0", "id": 0, "method": "eth_getBalance", "params": [address, "latest"] })];
    calls.extend(TOKENS.iter().enumerate().map(call));
    let answers = batch(outside, &ETHEREUM, &calls).await?;
    let mut coins = vec![];
    for ((sign, _, decimals), answer) in [("ETH", "", 18)].iter().chain(&TOKENS).zip(answers) {
        let digits = answer.as_str().and_then(|a| a.strip_prefix("0x")).ok_or(UNCLEAR)?;
        let units = digits.chars().filter_map(|c| c.to_digit(16)).fold(0.0, |sum, digit| sum * 16.0 + f64::from(digit));
        coins.push(((*sign).to_owned(), units / 10f64.powi(*decimals)));
    }
    Ok(coins)
}

async fn solana(outside: &Outside, address: &str) -> Result<Vec<(String, f64)>> {
    // Byte 44 of a stake account is who may withdraw from it.
    let owned = json!([{ "memcmp": { "offset": 44, "bytes": address } }]);
    let calls = [
        json!({ "jsonrpc": "2.0", "id": 0, "method": "getBalance", "params": [address] }),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "getTokenAccountsByOwner", "params": [address, { "programId": "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA" }, { "encoding": "jsonParsed" }] }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "getProgramAccounts", "params": ["Stake11111111111111111111111111111111111111", { "encoding": "base64", "dataSlice": { "offset": 0, "length": 0 }, "filters": owned }] }),
    ];
    let answers = batch(outside, &SOLANA, &calls).await?;
    let staked: f64 = answers[2].as_array().ok_or(UNCLEAR)?.iter().filter_map(|s| s["account"]["lamports"].as_f64()).sum();
    let mut coins = vec![("SOL".to_owned(), (answers[0]["value"].as_f64().ok_or(UNCLEAR)? + staked) / 1e9)];
    for token in answers[1]["value"].as_array().ok_or(UNCLEAR)? {
        let info = &token["account"]["data"]["parsed"]["info"];
        if let Some((sign, _)) = MINTS.iter().find(|m| info["mint"] == m.1) {
            let amount = info["tokenAmount"]["uiAmountString"].as_str().and_then(|a| a.parse().ok()).ok_or(UNCLEAR)?;
            coins.push(((*sign).to_owned(), amount));
        }
    }
    Ok(coins)
}

/// Sends calls together and returns their results in the same order.
async fn batch(outside: &Outside, hosts: &[&str], calls: &[Value]) -> Result<Vec<Value>> {
    let mut results = Err(UNCLEAR);
    for host in hosts {
        // A single call can fail for want of capacity while the others came.
        results = outside::json(outside.post(host).json(calls)).await.and_then(|answers| in_order(answers, calls));
        if results.is_ok() {
            break;
        }
    }
    results
}

fn in_order(mut answers: Vec<Value>, calls: &[Value]) -> Result<Vec<Value>> {
    calls.iter().map(|call| answers.iter_mut().find(|a| a["id"] == call["id"]).and_then(|a| a.get_mut("result")).map(Value::take).ok_or(UNCLEAR)).collect()
}
