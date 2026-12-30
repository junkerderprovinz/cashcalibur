//! Runs the server with a made-up household on a day that never ends. What the
//! data folder takes up goes when the server stops. `DEMO_LANGUAGE=en` gives the
//! shops, accounts and goals English names.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, ensure};
use axum::Router;
use axum::body::Body;
use axum::http::Request;
use cashcalibur::app::App;
use cashcalibur::{clockwork, locked, log};
use http_body_util::BodyExt;
use jiff::civil::{Date, date};
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use tower::ServiceExt;

const PLANS: &str = include_str!("plans.json");
const BOOKINGS: &str = include_str!("bookings.csv");
const ENGLISH: &str = include_str!("english.csv");

/// Names in the files, and the numbers the database gave them.
type Ids = HashMap<String, String>;

/// The made-up names in the language of the demo.
struct Names(HashMap<&'static str, &'static str>);

impl Names {
    fn chosen() -> Self {
        let english = std::env::var("DEMO_LANGUAGE").is_ok_and(|l| l == "en");
        Self(ENGLISH.lines().filter(|_| english).filter_map(|l| l.split_once(';')).collect())
    }

    fn of<'a>(&self, name: &'a str) -> &'a str {
        self.0.get(name).copied().unwrap_or(name)
    }

    /// Leaves the categories alone, since the app translates those itself.
    fn put_into(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.of(text).to_owned(),
            Value::Array(all) => all.iter_mut().for_each(|v| self.put_into(v)),
            Value::Object(all) => all.iter_mut().filter(|(k, _)| !matches!(k.as_str(), "categories" | "category" | "sub")).for_each(|(_, v)| self.put_into(v)),
            _ => {}
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    log::start();
    let port = std::env::var("PORT").ok().map_or(Ok(4481), |p| p.parse::<u16>()).context("PORT is not a port number")?;
    let folder = tempfile::tempdir()?;
    let keybox = Arc::new(App::keybox(folder.path())?);
    fill(&App::unlocked(folder.path(), keybox.clone(), today)?).await?;
    let start = {
        let (dir, keybox) = (folder.path().to_owned(), keybox.clone());
        move || {
            let app = App::unlocked(&dir, keybox.clone(), today)?.answering_to(&std::env::var("ALLOWED_HOSTS").unwrap_or_default());
            tokio::spawn(watch(app.clone()));
            Ok(app)
        }
    };
    let router = locked::router(keybox, "", start)?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("The demo runs on http://localhost:{port}");
    tokio::select! {
        done = axum::serve(listener, router).into_future() => done?,
        done = tokio::signal::ctrl_c() => done?,
    }
    Ok(())
}

fn today() -> Date {
    date(2026, 12, 22)
}

/// Lets go of the app when it closes to get a new key.
async fn watch(app: App) {
    let mut closing = app.closing();
    tokio::select! {
        () = clockwork::watch(app) => {}
        _ = closing.begun() => {}
    }
}

async fn fill(app: &App) -> anyhow::Result<()> {
    let names = Names::chosen();
    let mut plans: Value = serde_json::from_str(PLANS)?;
    names.put_into(&mut plans);
    let router = app.clone().router();
    act(&router, json!({ "do": "start", "categories": plans["categories"] })).await?;
    let accounts = accounts(&app.db(), &plans)?;
    for contract in list(&plans["contracts"]) {
        act(&router, json!({ "do": "putContract", "contract": contract })).await?;
    }
    for loan in list(&plans["loans"]) {
        act(&router, json!({ "do": "putLoan", "loan": loan["loan"], "now": loan["now"] })).await?;
    }
    let mut projects = Ids::new();
    for project in list(&plans["projects"]) {
        let saved = act(&router, json!({ "do": "putProject", "project": project["project"] })).await?;
        projects.insert(text(&project["key"]), text(&saved["id"]));
    }
    bookings(&app.db(), &accounts, &projects, &names)?;
    balances(&app.db(), &plans, &accounts)?;
    for goal in list(&plans["goals"]) {
        let mut new = goal["goal"].clone();
        new["account"] = json!(accounts[&text(&new["account"])]);
        for feed in new["feeds"].as_array_mut().into_iter().flatten() {
            let key = text(&feed["key"]);
            let (name, route) = key.split_once('|').context("a feed without a route")?;
            feed["key"] = json!(format!("{name}|{}", numbered(route, &accounts)));
        }
        let id = act(&router, json!({ "do": "putGoal", "goal": new })).await?;
        act(&router, json!({ "do": "payIn", "id": id, "amount": goal["saved"] })).await?;
    }
    for rule in list(&plans["rules"]) {
        act(&router, json!({ "do": "putRule", "words": rule["words"], "place": rule["place"], "old": false, "was": null })).await?;
    }
    app.db().execute("UPDATE rule SET by = 'ki'", [])?;
    // /?arrived=123456 asks whether to connect this bank. No code opens it, since there is none behind it.
    app.db().execute(
        "INSERT INTO consent (state_hash, person_id, until, bank, code, tries) VALUES (x'', 1, '2100-01-01T00:00:00Z', 'Sparkasse', ?, -1000000)",
        [app.vault.seal(&"")?],
    )?;
    app.db().execute(
        "UPDATE booking SET idea_id = (SELECT id FROM category WHERE name = 'Werkstatt & HU'), looked = 1 WHERE category_id IS NULL AND name = ?",
        [names.of("Werkstatt Peters")],
    )?;
    let address = std::env::var("OLLAMA_URL").unwrap_or_else(|_| "http://ki-server.local:11434".into());
    let ki = json!({
        "on": true, "service": "ollama", "address": address, "model": "qwen3:14b", "ask": true, "review": true, "sort": true,
        "notes": true, "receipts": true, "finds": true, "saving": true, "entry": true,
    });
    act(&router, json!({ "do": "ki", "patch": ki })).await?;

    // Only the gym is new enough to be asked about.
    let state = send(&router, "GET", "/api/state", Value::Null).await?;
    for candidate in list(&state["candidates"]).iter().filter(|c| c["name"] != names.of("Fitnessclub Nord")) {
        act(&router, json!({ "do": "declineCandidate", "name": candidate["name"] })).await?;
    }

    act(&router, json!({ "do": "putPerson", "id": "1", "name": plans["me"] })).await?;
    let people = people(&app.db(), &plans)?;
    for goal in list(&plans["goals"]).iter().filter(|g| g["common"].is_array()) {
        let id: i64 = app.db().query_row("SELECT id FROM goal WHERE name = ?", [goal["goal"]["name"].as_str()], |r| r.get(0))?;
        let with: Vec<String> = people.iter().skip(1).map(i64::to_string).collect();
        act(&router, json!({ "do": "shareGoal", "id": id.to_string(), "with": with })).await?;
        for part in list(&goal["common"]) {
            app.db().execute(
                "UPDATE goal SET saved = ?, monthly = ?, paid = '2026-12-01' WHERE joint_id = ? AND person_id = (SELECT id FROM person WHERE name = ?)",
                params![part["saved"].as_i64(), part["monthly"].as_i64(), id, part["person"].as_str()],
            )?;
        }
    }
    for expense in list(&plans["common"]) {
        let sql = "SELECT id FROM booking WHERE day = ? AND name = ?";
        let id: i64 = app.db().query_row(sql, params![expense["day"].as_str(), expense["name"].as_str()], |r| r.get(0))?;
        let with: Vec<Value> = people.iter().enumerate().map(|(i, person)| json!({ "person": person.to_string(), "amount": expense["amounts"][i] })).collect();
        act(&router, json!({ "do": "putCommon", "id": id.to_string(), "with": with })).await?;
    }
    for contract in list(&plans["common_contracts"]) {
        let with: Vec<Value> = people.iter().enumerate().map(|(i, person)| json!({ "person": person.to_string(), "amount": contract["amounts"][i] })).collect();
        act(&router, json!({ "do": "putCommonContract", "name": contract["name"], "with": with })).await?;
    }
    for payment in list(&plans["settled"]) {
        let from: i64 = app.db().query_row("SELECT id FROM person WHERE name = ?", [payment["from"].as_str()], |r| r.get(0))?;
        act(&router, json!({ "do": "settle", "from": from.to_string(), "to": "1", "amount": payment["amount"] })).await?;
    }
    Ok(())
}

/// Lets others use the app as well, which takes an invitation and a password
/// anywhere else. Gives back whoever is there, the owner first.
fn people(db: &Connection, plans: &Value) -> anyhow::Result<Vec<i64>> {
    let mut here = vec![1];
    for person in list(&plans["people"]) {
        db.execute("INSERT INTO person (name, password) VALUES (?, iif(?, '', NULL))", params![person["name"].as_str(), person["joined"].as_bool()])?;
        if person["joined"] == true {
            here.push(db.last_insert_rowid());
        }
    }
    for person in list(&plans["people"]).iter().filter(|p| p["joined"] == true) {
        let account = &person["account"];
        let spent: i64 = list(&person["bookings"]).iter().filter_map(|b| b["amount"].as_i64()).sum();
        db.execute(
            "INSERT INTO account (name, kind, art, opening, iban, holder) VALUES (?, ?, ?, ?, ?, (SELECT id FROM person WHERE name = ?))",
            params![
                account["name"].as_str(),
                account["kind"].as_str(),
                account["art"].as_str(),
                account["balance"].as_i64().unwrap_or_default() - spent,
                account["iban"].as_str(),
                person["name"].as_str()
            ],
        )?;
        let id = db.last_insert_rowid();
        if person["shared"] == true {
            db.execute(
                "INSERT INTO sees SELECT p.id, a.id FROM person p, account a WHERE a.id = ? AND p.id <> a.holder AND (p.owner OR p.password IS NOT NULL)",
                [id],
            )?;
        }
        if person["offered"] == true {
            db.execute("INSERT INTO offer (person_id, account_id) VALUES (1, ?)", [id])?;
        }
        db.execute("UPDATE booking SET iban = ? WHERE name = ?", params![account["iban"].as_str(), person["paid_as"].as_str()])?;
        for b in list(&person["bookings"]) {
            let name = b["name"].as_str().unwrap_or_default();
            db.execute(
                "INSERT INTO booking (day, name, payee_key, amount, category_id, account_id, looked)
                 VALUES (?, ?, ?, ?, (SELECT c.id FROM category c JOIN category p ON p.id = c.parent_id WHERE c.name = ? AND p.name = ?), ?, 1)",
                params![b["day"].as_str(), name, name.to_lowercase().replace('-', " "), b["amount"].as_i64(), b["sub"].as_str(), b["category"].as_str(), id],
            )?;
            if b["common"] == true {
                db.execute("INSERT INTO common (booking_id, added) VALUES (last_insert_rowid(), ?)", [b["day"].as_str()])?;
                let common = db.last_insert_rowid();
                for person in &here {
                    let part = -b["amount"].as_i64().unwrap_or_default() / here.len() as i64;
                    db.execute("INSERT INTO portion (common_id, person_id, weight, amount) VALUES (?, ?, 1, ?)", params![common, person, part])?;
                }
            }
        }
    }
    Ok(here)
}

async fn act(router: &Router, command: Value) -> anyhow::Result<Value> {
    Ok(send(router, "POST", "/api/do", json!({ "since": i64::MAX, "command": command })).await?["result"].take())
}

async fn send(router: &Router, method: &str, path: &str, body: Value) -> anyhow::Result<Value> {
    let request = Request::builder().method(method).uri(path).header("content-type", "application/json").body(Body::from(body.to_string()))?;
    let response = router.clone().oneshot(request).await?;
    let status = response.status();
    let answer: Value = serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
    ensure!(status.is_success(), "{body}: {answer}");
    Ok(answer)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn numbered(route: &str, accounts: &Ids) -> String {
    route.split('>').map(|a| accounts[a].as_str()).collect::<Vec<_>>().join(">")
}

fn accounts(db: &Connection, plans: &Value) -> anyhow::Result<Ids> {
    for bank in list(&plans["banks"]) {
        let sql = "INSERT INTO bank (name, way, valid_until, synced_at) VALUES (?, ?, ?, ?)";
        db.execute(sql, params![bank["name"].as_str(), bank["way"].as_str(), bank["until"].as_str(), bank["synced"].as_str()])?;
    }
    for coin in list(&plans["coins"]) {
        let sql = "INSERT INTO coin_price (sign, name, price, at) VALUES (?, ?, ?, '2026-12-22T14:20:00+01:00')";
        db.execute(sql, params![coin["sign"].as_str(), coin["name"].as_str(), coin["price"].as_f64()])?;
    }
    let mut ids = Ids::new();
    for account in list(&plans["accounts"]) {
        db.execute(
            "INSERT INTO account (name, bank_name, bank_id, kind, art, address) VALUES (?1, ?2, (SELECT id FROM bank WHERE name = ?2), ?3, ?4, ?5)",
            params![account["name"].as_str(), account["bank"].as_str(), account["kind"].as_str(), account["art"].as_str(), account["address"].as_str()],
        )?;
        let id = db.last_insert_rowid();
        for (sign, amount) in account["coins"].as_object().into_iter().flatten() {
            db.execute("INSERT INTO coin (account_id, sign, amount) VALUES (?, ?, ?)", params![id, sign, amount.as_f64()])?;
        }
        ids.insert(text(&account["id"]), id.to_string());
    }
    for p in list(&plans["positions"]) {
        db.execute(
            "INSERT INTO holding (account_id, name, isin, pieces, price, paid) VALUES (?, ?, ?, ?, ?, ?)",
            params![ids[&text(&p["account"])], p["name"].as_str(), p["isin"].as_str(), p["pieces"].as_f64(), p["price"].as_f64(), p["paid"].as_f64()],
        )?;
    }
    Ok(ids)
}

#[derive(Deserialize)]
struct Line {
    day: String,
    name: String,
    cents: i64,
    category: Option<String>,
    sub: Option<String>,
    account: String,
    contract: Option<String>,
    project: Option<String>,
    purpose: String,
    hint: Option<String>,
    art: Option<String>,
    route: Option<String>,
    position: Option<String>,
}

fn bookings(db: &Connection, accounts: &Ids, projects: &Ids, names: &Names) -> anyhow::Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO booking (day, name, payee_key, amount, category_id, account_id, contract_id, project_id, purpose, hint, hint_art,
                              route_from, route_to, aside, holding_id, looked)
         VALUES (?1, ?2, ?3, ?4,
                 (SELECT c.id FROM category c LEFT JOIN category p ON p.id = c.parent_id WHERE c.name = coalesce(?6, ?5) AND (p.name IS ?5 OR ?6 IS NULL AND p.id IS NULL)),
                 ?7, (SELECT id FROM contract WHERE name = ?8), ?9, ?10, ?11, ?12, ?13, ?14, ?13 IS NOT NULL, (SELECT id FROM holding WHERE name = ?15), ?5 IS NOT NULL)",
    )?;
    for line in csv::ReaderBuilder::new().delimiter(b';').from_reader(BOOKINGS.as_bytes()).deserialize() {
        let b: Line = line?;
        let name = names.of(&b.name);
        let key = name.to_lowercase().replace('-', " ");
        let route = b.route.as_deref().and_then(|r| r.split_once('>')).map(|(from, to)| (&accounts[from], &accounts[to]));
        let project = b.project.map(|p| &projects[&p]);
        insert.execute(params![
            b.day,
            name,
            key,
            b.cents,
            b.category,
            b.sub,
            accounts[&b.account],
            b.contract.as_deref().map(|c| names.of(c)),
            project,
            names.of(&b.purpose),
            b.hint.as_deref().map(|h| names.of(h)),
            b.art,
            route.map(|r| r.0),
            route.map(|r| r.1),
            b.position.as_deref().map(|p| names.of(p))
        ])?;
    }
    Ok(())
}

/// Lets every account end up at its balance, and the depot be worth what is
/// missing to the wealth of each month.
fn balances(db: &Connection, plans: &Value, accounts: &Ids) -> anyhow::Result<()> {
    for account in list(&plans["accounts"]) {
        let sql = "UPDATE account SET opening = ?1 - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2), 0) WHERE id = ?2";
        db.execute(sql, params![account["balance"].as_i64(), accounts[&text(&account["id"])]])?;
    }
    for (month, worth) in plans["worth"].as_object().into_iter().flatten() {
        db.execute(
            "INSERT INTO worth (account_id, month, value)
             SELECT c.account_id, ?1, CAST(round(sum(c.amount * p.price) * 100) AS INTEGER) FROM coin c JOIN coin_price p ON p.sign = c.sign GROUP BY c.account_id",
            [month],
        )?;
        db.execute(
            "INSERT INTO worth (account_id, month, value)
             SELECT ?1, ?2, ?3 - (SELECT sum(opening) FROM account) - (SELECT sum(amount) FROM booking WHERE substr(day, 1, 7) <= ?2)
                    - (SELECT sum(value) FROM worth WHERE month = ?2)",
            params![accounts["tr"], month, worth.as_i64()],
        )?;
    }
    Ok(())
}
