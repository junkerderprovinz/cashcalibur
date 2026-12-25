use jiff::Timestamp;
use reqwest::Url;
use serde_json::Value;

use super::{Amounts, Codes, Login, UNCLEAR, ask_coded, number};
use crate::error::Result;
use crate::outside::Outside;

const HOST: &str = "api.huobi.pro";
const CODES: Codes = Codes { field: "status", good: "ok", busy: &[], down: &[] };

pub async fn balances(outside: &Outside, login: &Login) -> Result<Amounts> {
    let accounts = signed(outside, login, "/v1/account/accounts").await?;
    let mut all = vec![];
    for account in accounts["data"].as_array().ok_or(UNCLEAR)? {
        let answer = signed(outside, login, &format!("/v1/account/accounts/{}/balance", account["id"])).await?;
        let rows = answer.pointer("/data/list").and_then(Value::as_array).ok_or(UNCLEAR)?;
        // What is lent to the user is listed as well.
        let own = rows.iter().filter(|r| !matches!(r["type"].as_str(), Some("loan" | "interest")));
        all.extend(own.filter_map(|r| Some((r["currency"].as_str()?.to_owned(), number(&r["balance"])))));
    }
    Ok(all)
}

async fn signed(outside: &Outside, login: &Login, path: &str) -> Result<Value> {
    let at = Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let mut url = Url::parse(&format!("https://{HOST}{path}"))?;
    url.query_pairs_mut().extend_pairs([("AccessKeyId", login.key.as_str()), ("SignatureMethod", "HmacSHA256"), ("SignatureVersion", "2"), ("Timestamp", &at)]);
    let signature = login.base256(&format!("GET\n{HOST}\n{path}\n{}", url.query().unwrap_or_default()));
    url.query_pairs_mut().append_pair("Signature", &signature);
    ask_coded(outside.get(url.as_str()), &CODES).await
}
