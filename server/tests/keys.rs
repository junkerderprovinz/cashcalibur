//! The ways that need nothing but keys from the user.

mod common;

use common::{Client, Fake, named};
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde_json::{Value, json};

/// A fake outside that knows the rates of the day.
async fn outside() -> Fake {
    let fake = Fake::start().await;
    let rates = [("USD", 1.25), ("AUD", 1.6), ("NZD", 2.0), ("BRL", 6.0)].map(|(c, r)| format!("<Cube currency='{c}' rate='{r}'/>")).concat();
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", &format!("<Envelope><Cube><Cube time='2026-12-22'>{rates}</Cube></Cube></Envelope>"));
    fake.answer("GET /NBUStatService/v1/statdirectory/exchange", json!([{ "r030": 978, "rate": 50.0, "cc": "EUR" }]));
    fake
}

async fn connect(fake: &Fake, way: &str, fields: Value) -> Client {
    let c = Client::with(fake);
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    c.ok("POST", "/banks", json!({ "since": 0, "way": way, "name": "Bank", "fields": fields })).await;
    c
}

async fn fetch(c: &Client) {
    c.ok("POST", "/banks/Bank/fetch", json!({ "since": 0 })).await;
}

/// Names and amounts of all bookings, by name.
async fn booked(c: &Client) -> Vec<(String, i64)> {
    let mut list: Vec<_> = c.bookings().await.iter().map(|b| (b["name"].as_str().unwrap().to_owned(), b["amount"].as_i64().unwrap())).collect();
    list.sort();
    list
}

fn pairs(list: &[(&str, i64)]) -> Vec<(String, i64)> {
    list.iter().map(|(name, amount)| ((*name).to_owned(), *amount)).collect()
}

#[tokio::test]
async fn a_missing_key_is_asked_for_before_anyone_is_called() {
    let fake = outside().await;
    let c = Client::with(&fake);
    for (way, fields) in [
        ("lunchflow", json!({})),
        ("snaptrade", json!({ "client": "a" })),
        ("akahu", json!({ "app": "a", "user": " " })),
        ("pluggy", json!({ "client": "a", "secret": "b" })),
        ("up", json!({})),
        ("monobank", json!({})),
    ] {
        let (_, answer) = c.send("POST", "/banks", json!({ "since": 0, "way": way, "name": "Bank", "fields": fields })).await;
        assert_eq!(answer, json!({ "error": "field_missing" }), "{way}");
    }
    assert!(fake.asked().is_empty());
}

fn lunchflow(fake: &Fake, third: &str) {
    fake.answer(
        "GET /api/v1/accounts",
        json!({ "total": 3, "accounts": [
            { "id": 7, "name": "Checking", "institution_name": "Harbor", "currency": "EUR", "status": "ACTIVE" },
            { "id": 8, "name": "Invest", "institution_name": "Harbor", "currency": "EUR", "status": "ACTIVE" },
            { "id": 9, "name": "Old", "institution_name": "Field Bank", "currency": "EUR", "status": third },
        ] }),
    );
    fake.answer(
        "GET /api/v1/accounts/7/transactions",
        json!({ "total": 2, "transactions": [
            { "id": "t1", "accountId": 7, "amount": -12.34, "currency": "EUR", "date": "2026-12-03", "merchant": "Kiosk", "description": "CARD 1234 KIOSK", "isPending": false },
            { "id": null, "accountId": 7, "amount": -5, "currency": "EUR", "date": "2026-12-20", "merchant": "Bakery", "isPending": true },
        ] }),
    );
    fake.answer("GET /api/v1/accounts/7/balance", json!({ "balance": { "amount": 100.1, "currency": "EUR" } }));
    fake.refuse("GET /api/v1/accounts/7/holdings", 501);
    for id in [8, 9] {
        fake.answer(&format!("GET /api/v1/accounts/{id}/transactions"), json!({ "total": 0, "transactions": [] }));
    }
    fake.answer("GET /api/v1/accounts/9/balance", json!({ "balance": { "amount": 5, "currency": "EUR" } }));
    fake.refuse("GET /api/v1/accounts/9/holdings", 501);
    fake.answer("GET /api/v1/accounts/8/balance", json!({ "balance": { "amount": 1100, "currency": "EUR" } }));
    fake.answer(
        "GET /api/v1/accounts/8/holdings",
        json!({ "totalValue": 1000, "currency": "EUR", "holdings": [
            { "security": { "name": "World ETF", "currency": "EUR", "tickerSymbol": "WLD", "figi": null, "cusp": null, "isin": "IE00B4L5Y983" }, "quantity": 10, "price": 60, "value": 600, "costBasis": 500, "currency": "EUR" },
            { "security": { "name": "Apple", "currency": "USD", "tickerSymbol": "AAPL", "figi": null, "cusp": null, "isin": null }, "quantity": 2, "price": 250, "value": 500, "costBasis": null, "currency": "USD" },
        ] }),
    );
}

#[tokio::test]
async fn lunch_flow_brings_bookings_shares_and_names_a_lost_connection() {
    let fake = outside().await;
    lunchflow(&fake, "DISCONNECTED");
    let c = connect(&fake, "lunchflow", json!({ "key": "k-1" })).await;
    let state = c.state().await;
    assert_eq!(fake.last("GET /api/v1/accounts").headers["x-api-key"], "k-1");
    assert_eq!(booked(&c).await, pairs(&[("Kiosk", -1234)]));
    assert_eq!(named(&state["accounts"], "Harbor Checking")["balance"], 10010);
    let depot = named(&state["accounts"], "Harbor Invest");
    assert_eq!((&depot["balance"], &depot["kind"]), (&json!(10000), &json!("depot")), "cash is what the shares leave over");
    let shares = state["positions"].as_array().unwrap().iter().map(|p| (p["isin"].as_str().unwrap(), p["price"].as_f64().unwrap())).collect::<Vec<_>>();
    assert_eq!(shares, [("IE00B4L5Y983", 60.0), ("AAPL", 200.0)]);
    assert_eq!((state["accounts"].as_array().unwrap().len(), &state["banks"][0]["trouble"]), (2, &json!("access_expired")));

    fetch(&c).await;
    assert!(fake.last("GET /api/v1/accounts/7/transactions").query.starts_with("from=20"));
    lunchflow(&fake, "ACTIVE");
    fetch(&c).await;
    assert_eq!(fake.last("GET /api/v1/accounts/9/transactions").query, "", "all of a bank that comes back is new");
    let state = c.state().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), &state["banks"][0]["trouble"], c.bookings().await.len()), (3, &Value::Null, 1));
}

#[tokio::test]
async fn a_bank_out_of_reach_does_not_keep_the_others_away() {
    let fake = outside().await;
    lunchflow(&fake, "ACTIVE");
    let c = connect(&fake, "lunchflow", json!({ "key": "k-1" })).await;
    let synced = c.state().await["banks"][0]["synced"].clone();
    fake.refuse("GET /api/v1/accounts/9/transactions", 503);
    fake.answer("GET /api/v1/accounts/7/balance", json!({ "balance": { "amount": 90, "currency": "EUR" } }));
    fetch(&c).await;
    let state = c.state().await;
    assert_eq!((&state["banks"][0]["trouble"], &state["banks"][0]["synced"]), (&json!("service_down"), &synced));
    assert_eq!((&c.account("Harbor Checking").await["balance"], &c.account("Field Bank Old").await["balance"]), (&json!(9000), &json!(500)));
}

fn broker(fake: &Fake, read: bool, worth: Value) {
    fake.answer("GET /authorizations", json!([{ "id": "c1", "name": "x", "disabled": false, "brokerage": { "name": "Questrade" } }]));
    let account = |id: &str, net: Value| json!({ "kind": "deposit", "id": id, "connection_id": "c1", "status": "open", "display_name": id, "net_value": net, "sync_status": { "transactions": { "initial_sync_completed": read } } });
    fake.answer("GET /accounts/all", json!({ "results": [account("Cash", worth), account("Spare", json!({ "amount": 20, "currency": "EUR" }))] }));
    for id in ["Cash", "Spare"] {
        fake.answer(&format!("GET /accounts/{id}/transactions"), json!({ "data": [], "pagination": { "offset": 0, "limit": 1000, "total": 0 } }));
    }
}

#[tokio::test]
async fn a_broker_that_does_not_know_a_worth_leaves_the_balance_as_it_was() {
    let fake = outside().await;
    broker(&fake, true, json!({ "amount": 900, "currency": "EUR" }));
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    for worth in [Value::Null, json!({ "amount": null, "currency": null })] {
        broker(&fake, true, worth);
        fetch(&c).await;
        let state = c.state().await;
        assert_eq!((&named(&state["accounts"], "Cash")["balance"], &named(&state["accounts"], "Spare")["balance"]), (&json!(90000), &json!(2000)));
        assert_eq!(state["banks"][0]["trouble"], Value::Null);
    }
}

#[tokio::test]
async fn a_history_the_broker_is_still_reading_is_asked_for_again() {
    let fake = outside().await;
    let worth = json!({ "amount": 900, "currency": "EUR" });
    broker(&fake, false, worth.clone());
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    let bank = c.state().await["banks"][0].clone();
    assert_eq!((&bank["loading"], &bank["synced"]), (&json!(true), &Value::Null));
    broker(&fake, true, worth);
    fetch(&c).await;
    assert!(!fake.last("GET /accounts/Cash/transactions").query.contains("startDate"));
    assert_eq!(c.state().await["banks"][0]["loading"], false);
    fetch(&c).await;
    assert!(fake.last("GET /accounts/Cash/transactions").query.contains("startDate=20"));
}

#[tokio::test]
async fn a_broker_that_never_finishes_reading_does_not_load_for_ever() {
    let fake = outside().await;
    broker(&fake, false, json!({ "amount": 900, "currency": "EUR" }));
    let c = Client::on(&fake, || jiff::civil::date(2026, 12, 22));
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    c.ok("POST", "/banks", json!({ "since": 0, "way": "snaptrade", "name": "Bank", "fields": { "client": "PERS-1", "key": "secret" } })).await;
    let access: Vec<u8> = c.app.db().query_row("SELECT access FROM bank", [], |r| r.get(0)).unwrap();
    let mut access: Value = c.app.vault.unseal(&access).unwrap();
    access["reading"] = json!("2026-12-19");
    c.app.db().execute("UPDATE bank SET access = ?", [c.app.vault.seal(&access).unwrap()]).unwrap();
    fetch(&c).await;
    assert_eq!(c.state().await["banks"][0]["loading"], false);
}

#[tokio::test]
async fn snaptrade_signs_each_request_and_brings_shares_and_payouts() {
    let fake = outside().await;
    fake.answer("GET /authorizations", json!([{ "id": "c1", "name": "x", "disabled": false, "brokerage": { "name": "Questrade" } }, { "id": "c2", "name": "y", "disabled": true, "brokerage": { "name": "Alpaca" } }]));
    fake.answer(
        "GET /accounts/all",
        json!({ "results": [
            { "kind": "investment", "id": "a1", "connection_id": "c1", "status": "open", "display_name": "TFSA", "masked_account_number": "**1", "is_paper": false, "net_value": { "amount": 900, "currency": "EUR" } },
            { "kind": "investment", "id": "a2", "connection_id": "c1", "status": "open", "display_name": "Play", "is_paper": true, "net_value": null },
        ] }),
    );
    fake.answer("GET /accounts/a1/balances/v2", json!({ "net_value": { "amount": "900", "currency": "EUR" }, "cash": [{ "currency": "EUR", "amount": "100.50" }, { "currency": "USD", "amount": "25" }], "data_freshness": {} }));
    fake.answer(
        "GET /accounts/a1/positions/all",
        json!({ "results": [
            { "instrument": { "kind": "stock", "id": "i1", "symbol": "AAPL", "raw_symbol": "AAPL", "description": "Apple Inc", "currency": "USD" }, "units": "3", "price": "250.00", "cost_basis": "200", "currency": "USD" },
            { "instrument": { "kind": "mutualfund", "id": "i2", "symbol": "MMF", "raw_symbol": "MMF", "description": "Money market", "currency": "EUR" }, "units": "10", "price": "1", "cost_basis": null, "currency": "EUR", "cash_equivalent": true },
            { "instrument": { "kind": "option", "id": "i3", "symbol": "AAPL  270115C00100000" }, "units": "1", "price": "5", "cost_basis": null, "currency": "USD" },
            { "instrument": { "kind": "cash", "code": "EUR" }, "units": "100.5", "price": "1", "cost_basis": null, "currency": "EUR" },
        ], "data_freshness": {} }),
    );
    let move_ = |id: &str, kind: &str, amount: &str, about: &str| json!({ "transaction_id": id, "type": kind, "date": "2026-12-04T00:00:00Z", "description": about, "instrument": null, "priced_in": { "kind": "cash", "code": "USD" }, "amount": amount });
    fake.answer("GET /accounts/a1/transactions?offset=0", json!({ "data": [move_("x1", "BUY", "-600", "Bought 3 AAPL"), move_("x2", "DIVIDEND", "2.50", "Dividend Apple")], "pagination": { "offset": 0, "limit": 2, "total": 3 } }));
    fake.answer(
        "GET /accounts/a1/transactions?offset=2",
        json!({ "data": [move_("x3", "FEE", "-1.25", "Custody fee")], "pagination": { "offset": 2, "limit": 2, "total": 3 } }),
    );
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;

    let asked = fake.last("GET /accounts/a1/balances/v2");
    assert!(asked.query.starts_with("clientId=PERS-1&timestamp="));
    let signed = format!(r#"{{"content":null,"path":"/accounts/a1/balances/v2","query":"{}"}}"#, asked.query);
    assert_eq!(asked.headers["signature"], common::hmac("secret", &signed));

    let state = c.state().await;
    assert_eq!(booked(&c).await, pairs(&[("Custody fee", -100), ("Dividend Apple", 200)]), "buying shares is no spending");
    assert_eq!(named(&state["accounts"], "Questrade TFSA")["balance"], 10050 + 2000);
    assert_eq!(state["accounts"].as_array().unwrap().len(), 1);
    let shares: Vec<_> =
        state["positions"].as_array().unwrap().iter().map(|p| (p["isin"].clone(), p["pieces"].clone(), p["price"].clone(), p["paid"].clone())).collect();
    assert_eq!(shares, [(json!("AAPL"), json!(3.0), json!(200.0), json!(160.0))]);
    assert_eq!(state["banks"][0]["trouble"], "access_expired", "the login at Alpaca ran out");
}

#[tokio::test]
async fn akahu_brings_settled_bookings_on_the_local_day() {
    let fake = outside().await;
    let account = |id: &str, name: &str, kind: &str, balance: f64, number: &str| json!({ "_id": id, "name": name, "status": "ACTIVE", "type": kind, "formatted_account": number, "connection": { "name": "ANZ" }, "balance": { "current": balance, "currency": "NZD" } });
    fake.answer(
        "GET /v1/accounts",
        json!({ "success": true, "items": [
            account("acc_1", "Go", "CHECKING", 50.0, "01-0001-0000001-00"),
            account("acc_2", "Card", "CREDITCARD", -20.5, "1234-****-****-5678"),
            account("acc_3", "Points", "REWARDS", 900.0, ""),
        ] }),
    );
    fake.answer(
        "GET /v1/transactions",
        json!({ "success": true, "cursor": { "next": "n2" }, "items": [
            { "_id": "trans_1", "_account": "acc_1", "date": "2026-12-03T11:30:00.000Z", "description": "COUNTDOWN 123", "amount": -30.4, "type": "EFTPOS", "merchant": { "name": "Countdown" } },
        ] }),
    );
    fake.answer(
        "GET /v1/transactions?cursor=n2",
        json!({ "success": true, "cursor": { "next": null }, "items": [
            { "_id": "trans_2", "_account": "acc_2", "date": "2026-12-02T00:00:00.000Z", "description": "Power Co", "amount": -10, "type": "DEBIT", "meta": { "particulars": "INV", "reference": "77" } },
            { "_id": "trans_3", "_account": "acc_3", "date": "2026-12-02T00:00:00.000Z", "description": "Bonus", "amount": 10, "type": "CREDIT" },
        ] }),
    );
    let c = connect(&fake, "akahu", json!({ "app": "app_token", "user": "user_token" })).await;
    let asked = fake.last("GET /v1/transactions");
    assert_eq!((asked.authorization.as_str(), asked.headers["x-akahu-id"].to_str().unwrap()), ("Bearer user_token", "app_token"));

    let state = c.state().await;
    assert_eq!(state["currency"], "NZD");
    assert_eq!(booked(&c).await, pairs(&[("Countdown", -3040), ("Power Co", -1000)]));
    assert_eq!(c.booking("Countdown").await["day"], "2026-12-04", "it was past midnight in Auckland");
    let (go, card) = (named(&state["accounts"], "Go"), named(&state["accounts"], "Card"));
    assert_eq!((&go["kind"], &go["balance"], &card["balance"]), (&json!("giro"), &json!(5000), &json!(-2050)));
    assert_eq!((&card["kind"], &card["sort"]), (&json!("giro"), &json!("kreditkarte")));

    fetch(&c).await;
    assert!(fake.last("GET /v1/transactions").query.contains("start=20"), "every page is asked for with the same start");
    assert_eq!(c.bookings().await.len(), 2);
}

#[tokio::test]
async fn pluggy_reads_the_direction_from_the_type_and_brings_investments() {
    let fake = outside().await;
    fake.answer("POST /auth", json!({ "apiKey": "api-1" }));
    fake.answer(
        "GET /items/item-1",
        json!({ "id": "item-1", "status": "UPDATED", "consentExpiresAt": "2027-06-01T12:00:00.000Z", "connector": { "name": "Nubank" } }),
    );
    fake.answer(
        "GET /accounts",
        json!({ "results": [
            { "id": "p1", "type": "BANK", "subtype": "CHECKING_ACCOUNT", "number": "0001-9", "name": "Conta", "marketingName": null, "balance": 150.5, "currencyCode": "BRL" },
            { "id": "p2", "type": "CREDIT", "subtype": "CREDIT_CARD", "number": "1234", "name": "Gold", "marketingName": null, "balance": 80, "currencyCode": "BRL" },
        ] }),
    );
    fake.answer(
        "GET /v2/transactions?accountId=p1",
        json!({ "next": "?accountId=p1&after=abc", "results": [
            { "id": "1", "providerId": "bank-1", "description": "PIX ENVIADO", "currencyCode": "BRL", "amount": -40.25, "date": "2026-12-03T01:00:00.000Z", "type": "DEBIT", "status": "POSTED", "paymentData": { "receiver": { "name": "Maria" }, "payer": null, "reason": "Aluguel" } },
        ] }),
    );
    fake.answer("GET /v2/transactions?accountId=p1&after=abc", json!({ "next": null, "results": [
        { "id": "2", "providerId": null, "description": "Salario", "currencyCode": "BRL", "amount": 100, "date": "2026-12-05T00:00:00.000Z", "type": "CREDIT", "status": "POSTED" },
    ] }));
    fake.answer("GET /v2/transactions?accountId=p2", json!({ "next": null, "results": [
        { "id": "3", "providerId": null, "description": "Netflix", "currencyCode": "USD", "amount": 10, "amountInAccountCurrency": 60, "date": "2026-11-05T00:00:00.000Z", "type": "DEBIT", "status": "POSTED" },
        { "id": "4", "providerId": null, "description": "Padaria", "currencyCode": "BRL", "amount": 20, "date": "2026-12-05T00:00:00.000Z", "type": "DEBIT", "status": "PENDING" },
    ] }));
    fake.answer(
        "GET /v2/investments",
        json!({ "next": null, "results": [
            { "id": "i1", "name": "Tesouro", "type": "FIXED_INCOME", "code": "T1", "isin": "BRSTNCLTN7U7", "balance": 300, "currencyCode": "BRL", "quantity": 3, "amountOriginal": 240, "status": "ACTIVE" },
            { "id": "i2", "name": "CDB", "type": "FIXED_INCOME", "code": null, "isin": null, "balance": 500, "currencyCode": "BRL", "quantity": null, "amountOriginal": null, "status": "ACTIVE" },
            { "id": "i3", "name": "Gone", "type": "EQUITY", "code": "G", "isin": null, "balance": 0, "currencyCode": "BRL", "quantity": 0, "status": "TOTAL_WITHDRAWAL" },
        ] }),
    );
    let c = connect(&fake, "pluggy", json!({ "client": "cid", "secret": "sec", "item": "item-1" })).await;
    assert_eq!(serde_json::from_str::<Value>(&fake.last("POST /auth").body).unwrap(), json!({ "clientId": "cid", "clientSecret": "sec" }));
    assert_eq!(fake.last("GET /accounts").headers["x-api-key"], "api-1");

    let state = c.state().await;
    assert_eq!(booked(&c).await, pairs(&[("Maria", -4025), ("Netflix", -6000), ("Salario", 10000)]));
    assert_eq!((&c.booking("Maria").await["day"], &c.booking("Salario").await["day"]), (&json!("2026-12-02"), &json!("2026-12-05")));
    assert_eq!((&named(&state["accounts"], "Conta")["balance"], &named(&state["accounts"], "Gold")["balance"]), (&json!(15050), &json!(-6000)));
    assert_eq!(named(&state["accounts"], "Gold")["sort"], "kreditkarte");
    let shares: Vec<_> =
        state["positions"].as_array().unwrap().iter().map(|p| (p["isin"].clone(), p["pieces"].clone(), p["price"].clone(), p["paid"].clone())).collect();
    assert_eq!(shares, [(json!("i2"), json!(1.0), json!(500.0), Value::Null), (json!("BRSTNCLTN7U7"), json!(3.0), json!(100.0), json!(80.0))]);
    assert_eq!((&state["banks"][0]["until"], &state["banks"][0]["trouble"]), (&json!("2027-06-01"), &Value::Null));

    fake.answer("GET /items/item-1", json!({ "id": "item-1", "status": "LOGIN_ERROR", "consentExpiresAt": null, "connector": { "name": "Nubank" } }));
    fetch(&c).await;
    assert_eq!((c.bookings().await.len(), &c.state().await["banks"][0]["trouble"]), (3, &json!("access_expired")));
}

#[tokio::test]
async fn the_time_a_bank_was_silent_is_asked_for_once_it_answers_again() {
    let fake = outside().await;
    fake.answer("POST /auth", json!({ "apiKey": "api-1" }));
    let item = |status: &str| {
        fake.answer("GET /items/item-1", json!({ "id": "item-1", "status": status, "consentExpiresAt": null, "connector": { "name": "Nubank" } }))
    };
    item("UPDATED");
    let account =
        json!({ "id": "p1", "type": "BANK", "subtype": "CHECKING_ACCOUNT", "name": "Conta", "marketingName": null, "balance": 150.5, "currencyCode": "BRL" });
    fake.answer("GET /accounts", json!({ "results": [account] }));
    for list in ["GET /v2/transactions", "GET /v2/investments"] {
        fake.answer(list, json!({ "next": null, "results": [] }));
    }
    let c = connect(&fake, "pluggy", json!({ "client": "cid", "secret": "sec", "item": "item-1" })).await;
    let before = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 days')";
    c.app.db().execute_batch(&format!("UPDATE bank SET synced_at = {before}; UPDATE account SET synced_at = {before}")).unwrap();
    let from = (ZonedDateTime::now() - 44.days()).strftime("dateFrom=%Y-%m-%d").to_string();
    let synced = c.state().await["banks"][0]["synced"].clone();
    item("OUTDATED");
    fetch(&c).await;
    let bank = c.state().await["banks"][0].clone();
    assert_eq!((&bank["trouble"], &bank["synced"]), (&json!("service_down"), &synced));
    item("UPDATED");
    fetch(&c).await;
    assert!(fake.last("GET /v2/transactions").query.contains(&from), "{from}");
    assert_eq!(c.state().await["banks"][0]["trouble"], Value::Null);
    fetch(&c).await;
    assert!(!fake.last("GET /v2/transactions").query.contains(&from));
}

#[tokio::test]
async fn up_leaves_held_money_out_and_ties_transfers_between_its_accounts() {
    let fake = outside().await;
    let account = |id: &str, name: &str, kind: &str, cents: i64| json!({ "type": "accounts", "id": id, "attributes": { "displayName": name, "accountType": kind, "balance": { "currencyCode": "AUD", "value": "x", "valueInBaseUnits": cents } } });
    fake.answer("GET /api/v1/accounts", json!({ "data": [account("u1", "Spending", "TRANSACTIONAL", 9000), account("u2", "Rainy Day", "SAVER", 5000)], "links": { "prev": null, "next": null } }));
    let moved = |id: &str, status: &str, about: &str, cents: i64, at: Value, other: Value| json!({ "type": "transactions", "id": id, "attributes": { "status": status, "rawText": null, "description": about, "message": null, "amount": { "currencyCode": "AUD", "value": "x", "valueInBaseUnits": cents }, "settledAt": at, "createdAt": "2026-12-01T09:00:00+11:00" }, "relationships": { "transferAccount": { "data": other } } });
    fake.answer(
        "GET /api/v1/accounts/u1/transactions",
        json!({ "data": [moved("m1", "HELD", "Taxi", -1000, Value::Null, Value::Null), moved("m2", "SETTLED", "Woolworths", -2500, json!("2026-12-02T01:00:00+11:00"), Value::Null)],
            "links": { "prev": null, "next": "https://api.up.com.au/api/v1/accounts/u1/transactions?page%5Bafter%5D=z" } }),
    );
    fake.answer(
        "GET /api/v1/accounts/u1/transactions?after",
        json!({ "data": [moved("m3", "SETTLED", "Transfer to Rainy Day", -5000, json!("2026-12-03T10:00:00+11:00"), json!({ "type": "accounts", "id": "u2" }))], "links": { "prev": null, "next": null } }),
    );
    fake.answer(
        "GET /api/v1/accounts/u2/transactions",
        json!({ "data": [moved("m4", "SETTLED", "Transfer from Spending", 5000, json!("2026-12-03T10:00:00+11:00"), json!({ "type": "accounts", "id": "u1" }))], "links": { "prev": null, "next": null } }),
    );
    let c = connect(&fake, "up", json!({ "token": "up:yeah:1" })).await;
    assert_eq!(fake.last("GET /api/v1/accounts/u1/transactions").authorization, "Bearer up:yeah:1");
    let state = c.state().await;
    assert_eq!(booked(&c).await, pairs(&[("Transfer from Spending", 5000), ("Transfer to Rainy Day", -5000), ("Woolworths", -2500)]));
    assert_eq!(c.booking("Woolworths").await["day"], "2026-12-02");
    assert_eq!(c.booking("Transfer to Rainy Day").await["category"], "Umbuchung");
    let (spending, saver) = (named(&state["accounts"], "Spending"), named(&state["accounts"], "Rainy Day"));
    assert_eq!((&spending["balance"], &saver["balance"], &saver["kind"]), (&json!(10000), &json!(5000), &json!("sparen")));
}

#[tokio::test]
async fn a_purchase_at_up_that_was_held_for_weeks_comes_once_it_is_final() {
    let fake = outside().await;
    let at = |days: i64| (Timestamp::now() - (days * 24).hours()).to_string();
    let account = |cents: i64| {
        fake.answer("GET /api/v1/accounts", json!({ "data": [{ "id": "u1", "attributes": { "displayName": "Spending", "accountType": "TRANSACTIONAL", "balance": { "currencyCode": "AUD", "valueInBaseUnits": cents } } }], "links": { "next": null } }))
    };
    let list = |status: &str, settled: Value| {
        fake.answer("GET /api/v1/accounts/u1/transactions", json!({ "data": [{ "id": "m1", "attributes": { "status": status, "description": "Hotel", "message": null, "amount": { "currencyCode": "AUD", "valueInBaseUnits": -10000 }, "settledAt": settled, "createdAt": at(21) }, "relationships": { "transferAccount": { "data": null } } }], "links": { "next": null } }))
    };
    account(40000);
    list("HELD", Value::Null);
    let c = connect(&fake, "up", json!({ "token": "up:yeah:1" })).await;
    assert_eq!((c.account("Spending").await["balance"].clone(), c.bookings().await.len()), (json!(50000), 0));
    list("SETTLED", json!(at(1)));
    fetch(&c).await;
    let asked = fake.last("GET /api/v1/accounts/u1/transactions").query;
    let since: String = asked.split("since%5D=").nth(1).unwrap().chars().take(10).collect();
    assert!(since.as_str() < &at(60)[..10], "it is found by the day it was made, {since}");
    fetch(&c).await;
    assert_eq!((c.account("Spending").await["balance"].clone(), booked(&c).await), (json!(40000), pairs(&[("Hotel", -10000)])));
}

fn monobank(fake: &Fake) {
    fake.answer(
        "GET /personal/client-info",
        json!({ "clientId": "x", "name": "x", "accounts": [
            { "id": "m1", "balance": 150000, "creditLimit": 100000, "type": "black", "currencyCode": 980, "maskedPan": ["444403******1234"], "iban": "UA733220010000026201234567890" },
            { "id": "m2", "balance": 2500, "creditLimit": 0, "type": "white", "currencyCode": 840, "maskedPan": [], "iban": "UA733220010000026201234567891" },
        ], "jars": [{ "id": "j1", "title": "Holiday", "currencyCode": 980, "balance": 70000 }] }),
    );
}

#[tokio::test]
async fn monobank_shows_every_account_at_once_and_then_reads_on_step_by_step() {
    let fake = outside().await;
    monobank(&fake);
    let at = |days: i64| (Timestamp::now() - (days * 24).hours()).as_second();
    fake.answer(
        "GET /personal/statement/m1/*",
        json!([
            { "id": "s1", "time": at(1), "description": "Сільпо", "mcc": 5411, "hold": false, "amount": -5000, "currencyCode": 980, "balance": 150000 },
            { "id": "s2", "time": at(0), "description": "АТБ", "mcc": 5411, "hold": true, "amount": -2000, "currencyCode": 980, "balance": 152000 },
        ]),
    );
    fake.answer("GET /personal/statement/m2/*", json!([{ "id": "s3", "time": at(2), "description": "Від: Олена", "mcc": 4829, "hold": false, "amount": 2500, "currencyCode": 840, "balance": 2500, "counterName": "Олена", "comment": "Дякую" }]));
    fake.answer("GET /personal/statement/j1/*", json!([]));
    let c = connect(&fake, "monobank", json!({ "token": "tok" })).await;
    assert_eq!(fake.asked().iter().filter(|a| a.what.contains("/statement/")).count(), 1, "one statement a minute is all it allows");
    let asked = fake.asked().into_iter().rfind(|a| a.what.contains("/statement/")).unwrap();
    let times: Vec<i64> = asked.what.rsplit('/').take(2).map(|t| t.parse().unwrap()).collect();
    assert!(times[0] - times[1] <= 2_682_000, "a month at most");
    assert_eq!(asked.headers["x-token"], "tok");

    let state = c.state().await;
    let balance = |state: &Value, name: &str| named(&state["accounts"], name)["balance"].as_i64().unwrap();
    assert_eq!(
        (balance(&state, "black 1234"), balance(&state, "white"), balance(&state, "Holiday")),
        (52000, 100000, 70000),
        "without the credit line and with what is only held"
    );
    assert_eq!((&state["banks"][0]["loading"], &state["banks"][0]["synced"]), (&json!(true), &Value::Null));
    assert_eq!(booked(&c).await, pairs(&[("Сільпо", -5000)]));

    fetch(&c).await;
    assert_eq!(booked(&c).await, pairs(&[("Олена", 100000), ("Сільпо", -5000)]), "dollars are shown in hryvnias");

    let windows: usize = 3 * 12;
    for _ in 2..windows {
        fetch(&c).await;
    }
    let state = c.state().await;
    assert_eq!(state["banks"][0]["loading"], false);
    assert!(state["banks"][0]["synced"].is_string());
    assert_eq!((fake.asked().iter().filter(|a| a.what.contains("/statement/")).count(), booked(&c).await.len()), (windows, 2));
    assert_eq!(balance(&state, "black 1234"), 52000, "older bookings do not move the balance");

    fetch(&c).await;
    assert_eq!(c.state().await["banks"][0]["loading"], true, "the next round has one short window for each account");
}

#[tokio::test]
async fn a_purchase_at_monobank_that_was_held_for_weeks_comes_once_it_is_final() {
    let fake = outside().await;
    let account = json!({ "id": "m1", "balance": 40000, "creditLimit": 0, "type": "black", "currencyCode": 980, "maskedPan": [], "iban": "UA733220010000026201234567890" });
    fake.answer("GET /personal/client-info", json!({ "accounts": [account], "jars": [] }));
    let made = (Timestamp::now() - (21 * 24).hours()).as_second();
    let statement =
        |hold: bool| fake.answer("GET /personal/statement/m1/*", json!([{ "id": "s1", "time": made, "description": "Hotel", "hold": hold, "amount": -10000 }]));
    statement(true);
    let c = connect(&fake, "monobank", json!({ "token": "tok" })).await;
    assert_eq!((c.account("black").await["balance"].clone(), c.bookings().await.len()), (json!(50000), 0));
    while c.state().await["banks"][0]["loading"] == true {
        fetch(&c).await;
    }
    statement(false);
    fetch(&c).await;
    let asked = fake.asked().into_iter().rfind(|a| a.what.contains("/statement/")).unwrap().what;
    assert!(asked.split('/').nth(4).unwrap().parse::<i64>().unwrap() < made);
    assert_eq!((c.account("black").await["balance"].clone(), booked(&c).await), (json!(40000), pairs(&[("Hotel", -10000)])));
    assert_eq!(c.state().await["banks"][0]["loading"], false);
}

#[tokio::test]
async fn monobank_waits_when_told_to_and_splits_a_full_page() {
    let fake = outside().await;
    monobank(&fake);
    fake.refuse("GET /personal/statement/m1/*", 429);
    let c = connect(&fake, "monobank", json!({ "token": "tok" })).await;
    let state = c.state().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), &state["banks"][0]["loading"], &state["banks"][0]["trouble"]), (3, &json!(true), &Value::Null));

    let now = Timestamp::now().as_second();
    let full: Vec<Value> = (0..500)
        .map(|n| json!({ "id": format!("f{n}"), "time": now - 100 - n, "description": format!("Shop {n}"), "hold": false, "amount": -1, "currencyCode": 980 }))
        .collect();
    fake.answer("GET /personal/statement/m1/*", json!(full));
    fetch(&c).await;
    fetch(&c).await;
    let last = fake.asked().into_iter().rfind(|a| a.what.contains("/statement/")).unwrap().what;
    assert!(last.starts_with("GET /personal/statement/m1/") && last.ends_with(&format!("/{}", now - 599)), "{last}");
    assert_eq!(c.bookings().await.len(), 500);
}

#[tokio::test]
async fn an_account_without_a_rate_stays_away_and_the_others_come() {
    let fake = outside().await;
    let account = |id: &str, name: &str, currency: &str| json!({ "_id": id, "name": name, "status": "ACTIVE", "type": "FOREIGN", "balance": { "current": 5, "currency": currency }, "connection": { "name": "Wise" } });
    fake.answer("GET /v1/accounts", json!({ "success": true, "items": [account("a1", "Kiwi", "NZD"), account("a2", "Tala", "WST")] }));
    fake.answer("GET /v1/transactions", json!({ "success": true, "cursor": { "next": null }, "items": [] }));
    let c = connect(&fake, "akahu", json!({ "app": "a", "user": "u" })).await;
    let state = c.state().await;
    assert_eq!((state["accounts"].as_array().unwrap().len(), &state["banks"][0]["trouble"]), (1, &json!("currency_unknown")));
}

#[tokio::test]
async fn an_app_that_counts_in_hryvnias_follows_the_dollar_from_day_to_day() {
    let fake = outside().await;
    monobank(&fake);
    fake.answer("GET /personal/statement/*", json!([]));
    let c = connect(&fake, "monobank", json!({ "token": "tok" })).await;
    assert_eq!((&c.state().await["currency"], &c.account("white").await["balance"]), (&json!("UAH"), &json!(100000)));
    while c.state().await["banks"][0]["loading"] == true {
        fetch(&c).await;
    }
    fake.answer("GET /NBUStatService/v1/statdirectory/exchange", json!([{ "r030": 978, "rate": 55.0, "cc": "EUR" }]));
    let yesterday = "UPDATE setting SET value = replace(value, '2026-12-22', '2026-12-21') WHERE key = 'rates'";
    assert_eq!(c.app.db().execute(yesterday, []).unwrap(), 1);
    fetch(&c).await;
    let state = c.state().await;
    assert_eq!((&named(&state["accounts"], "white")["balance"], &state["banks"][0]["trouble"]), (&json!(110000), &Value::Null));
}

fn share(symbol: &str, units: &str, price: Value, currency: &str) -> Value {
    let about = json!({ "kind": "stock", "symbol": symbol, "description": format!("{symbol} AG") });
    json!({ "instrument": about, "units": units, "price": price, "cost_basis": null, "currency": currency })
}

fn depot(fake: &Fake, shares: Value) {
    fake.answer("GET /authorizations", json!([{ "id": "c1", "disabled": false, "brokerage": { "name": "Questrade" } }]));
    let net = json!({ "amount": 900, "currency": "EUR" });
    let account = json!({ "kind": "investment", "id": "a1", "connection_id": "c1", "display_name": "Depot", "net_value": net });
    fake.answer("GET /accounts/all", json!({ "results": [account] }));
    fake.answer("GET /accounts/a1/balances/v2", json!({ "cash": [{ "currency": "EUR", "amount": "100" }] }));
    fake.answer("GET /accounts/a1/positions/all", json!({ "results": shares }));
    let about = "Dividend SAP AG";
    let payout =
        json!({ "transaction_id": "x1", "type": "DIVIDEND", "date": "2026-12-04", "description": about, "priced_in": { "code": "EUR" }, "amount": "2" });
    fake.answer("GET /accounts/a1/transactions", json!({ "data": [payout], "pagination": { "total": 1 } }));
}

#[tokio::test]
async fn shares_in_other_currencies_do_not_decide_the_main_one() {
    let fake = outside().await;
    let rates = "<Envelope><Cube><Cube time='2026-12-22'><Cube currency='USD' rate='1.25'/><Cube currency='GBP' rate='0.8'/></Cube></Cube></Envelope>";
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", rates);
    depot(&fake, json!([share("VOD", "10", json!("80"), "GBX")]));
    let net = json!({ "amount": 900, "currency": "USD" });
    fake.answer(
        "GET /accounts/all",
        json!({ "results": [{ "kind": "investment", "id": "a1", "connection_id": "c1", "display_name": "Depot", "net_value": net }] }),
    );
    fake.answer("GET /accounts/a1/balances/v2", json!({ "cash": [{ "currency": "USD", "amount": "100" }] }));
    fake.answer("GET /accounts/a1/transactions", json!({ "data": [], "pagination": { "total": 0 } }));
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    let state = c.state().await;
    assert_eq!((&state["currency"], &state["positions"][0]["price"]), (&json!("USD"), &json!(1.25)));
    assert_eq!((&state["accounts"][0]["balance"], &state["banks"][0]["trouble"]), (&json!(10000), &Value::Null));
}

#[tokio::test]
async fn a_new_share_without_a_price_is_worth_nothing_yet() {
    let fake = outside().await;
    depot(&fake, json!([share("SAP", "10", Value::Null, "EUR")]));
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    assert_eq!(c.state().await["positions"][0]["price"], 0.0);
}

#[tokio::test]
async fn a_share_the_bank_has_no_price_for_at_the_moment_keeps_the_last_one() {
    let fake = outside().await;
    depot(&fake, json!([share("SAP", "10", json!("150"), "EUR")]));
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    let known = c.state().await["positions"][0].clone();
    depot(&fake, json!([share("SAP", "12", Value::Null, "EUR")]));
    fetch(&c).await;
    let share = c.state().await["positions"][0].clone();
    assert_eq!((&share["id"], &share["price"], &share["pieces"]), (&known["id"], &json!(150.0), &json!(12.0)));
    assert_eq!(c.booking("Dividend SAP AG").await["position"], known["id"]);
}

#[tokio::test]
async fn shares_priced_in_pence_and_in_a_currency_without_a_rate_do_not_stop_a_depot() {
    let fake = outside().await;
    let pounds = "<Envelope><Cube><Cube time='2026-12-22'><Cube currency='GBP' rate='0.8'/></Cube></Cube></Envelope>";
    fake.answer_text("GET /stats/eurofxref/eurofxref-daily.xml", pounds);
    depot(&fake, json!([share("SAP", "10", json!("150"), "EUR"), share("VOD", "10", json!("80"), "GBX"), share("NOK", "10", json!("5"), "XXX")]));
    let c = connect(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await;
    let state = c.state().await;
    let mut held: Vec<_> = state["positions"].as_array().unwrap().iter().map(|p| (p["isin"].as_str().unwrap(), p["price"].as_f64().unwrap())).collect();
    held.sort_by_key(|p| p.0);
    assert_eq!(held, [("SAP", 150.0), ("VOD", 1.0)]);
    assert_eq!((&named(&state["accounts"], "Depot")["balance"], booked(&c).await), (&json!(10000), pairs(&[("Dividend SAP AG", 200)])));
    assert_eq!(state["banks"][0]["trouble"], "currency_unknown");
}

/// Connects and returns the code it is refused with.
async fn turned_down(fake: &Fake, way: &str, fields: Value) -> Value {
    let c = Client::with(fake).begun().await;
    let body = json!({ "since": 0, "way": way, "name": "Bank", "fields": fields });
    let sent = tokio::time::timeout(std::time::Duration::from_secs(20), c.send("POST", "/banks", body)).await;
    sent.expect("an end").1["error"].clone()
}

#[tokio::test]
async fn a_list_whose_pages_go_round_in_circles_is_turned_down() {
    let fake = outside().await;
    fake.answer("GET /v1/accounts", json!({ "items": [] }));
    fake.answer("GET /v1/transactions", json!({ "items": [], "cursor": { "next": "again" } }));
    assert_eq!(turned_down(&fake, "akahu", json!({ "app": "a", "user": "u" })).await, "service_unclear");

    fake.answer("POST /auth", json!({ "apiKey": "k" }));
    fake.answer("GET /items/i", json!({ "id": "i", "status": "UPDATED", "connector": { "name": "Banco" } }));
    fake.answer("GET /accounts", json!({ "results": [], "next": "?after=again" }));
    assert_eq!(turned_down(&fake, "pluggy", json!({ "client": "a", "secret": "b", "item": "i" })).await, "service_unclear");

    let next = "https://api.up.com.au/api/v1/accounts?page%5Bafter%5D=again";
    fake.answer("GET /api/v1/accounts", json!({ "data": [], "links": { "next": next } }));
    assert_eq!(turned_down(&fake, "up", json!({ "token": "t" })).await, "service_unclear");
}

#[tokio::test]
async fn the_next_page_never_takes_a_token_to_another_host() {
    let fake = outside().await;
    for next in
        ["https://elsewhere.example/api/v1/accounts?after=1", "http://api.up.com.au/api/v1/accounts?after=1", "https://api.up.com.au/api/v1.elsewhere.example/"]
    {
        let asked = fake.asked().len();
        fake.answer("GET /api/v1/accounts", json!({ "data": [], "links": { "next": next } }));
        assert_eq!(turned_down(&fake, "up", json!({ "token": "t" })).await, "service_unclear", "{next}");
        assert_eq!(fake.asked().len(), asked + 1);
    }
}

#[tokio::test]
async fn a_broker_that_always_has_more_is_turned_down() {
    let fake = outside().await;
    broker(&fake, true, json!({ "amount": 900, "currency": "EUR" }));
    let booking = json!({ "type": "FEE", "date": "2026-12-04", "amount": "-1" });
    for account in ["Cash", "Spare"] {
        fake.answer(&format!("GET /accounts/{account}/transactions"), json!({ "data": vec![booking.clone(); 5000], "pagination": { "total": 1_000_000_000 } }));
    }
    assert_eq!(turned_down(&fake, "snaptrade", json!({ "client": "PERS-1", "key": "secret" })).await, "service_unclear");
}
