use std::collections::BTreeMap;

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::Date;
use rusqlite::{Connection, Params, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::app::{App, show_accounts};
use crate::auth::{self, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::ki::{look, receipt};
use crate::{accounts, contracts, goals, limits, pot, rates, secrets, settings, web};

/// The secret that holds the key of the assistant's service.
pub const KI_KEY: &str = "ki_key";
/// The page sends a picture of 512 pixels, which stays far below this.
const LARGEST_PICTURE: usize = 512 << 10;
/// How many parts a figure may have, and how long their names may be.
const MOST_PARTS: usize = 32;
const LONGEST_PART: usize = 40;
/// How many accounts one person can offer another before they have answered.
const MOST_OPEN: i64 = 50;

pub fn prefs(db: &Connection, who: &Who) -> Result<BTreeMap<String, Value>> {
    let mut read = db.prepare("SELECT key, value FROM pref WHERE person_id = ?")?;
    let mut rows = read.query([who.person])?;
    let mut prefs = BTreeMap::new();
    while let Some(r) = rows.next()? {
        prefs.insert(r.get(0)?, serde_json::from_str(&r.get::<_, String>(1)?)?);
    }
    Ok(prefs)
}

pub fn prefer(db: &Connection, who: &Who, patch: Map<String, Value>) -> Result {
    for (key, value) in patch {
        if key == "me"
            && let Some(name) = value.get("name")
        {
            limits::short(name.as_str().ok_or(Error::Invalid("command_unknown"))?)?;
        }
        if value.is_null() {
            db.execute("DELETE FROM pref WHERE person_id = ? AND key = ?", params![who.person, key])?;
        } else {
            db.execute("INSERT OR REPLACE INTO pref VALUES (?, ?, ?)", params![who.person, key, value.to_string()])?;
        }
    }
    Ok(())
}

/// How the assistant is set up. The key stays here, a client only learns
/// whether there is one, and only the owner learns where the service is. For
/// everybody else it is on once they have switched it on for themselves.
pub fn ki(db: &Connection, who: &Who) -> Result<Map<String, Value>> {
    let mut ki: Map<String, Value> = settings::read(db, "ki")?.unwrap_or_default();
    if who.owner {
        ki.insert("hasKey".into(), db.query_row("SELECT EXISTS (SELECT 1 FROM secret WHERE key = ?)", [KI_KEY], |r| r.get::<_, bool>(0))?.into());
    } else {
        ki.remove("address");
        ki.remove("model");
        let offered = ki.get("on") == Some(&Value::Bool(true));
        let assisted: bool = db.query_row("SELECT assisted FROM person WHERE id = ?", [who.person], |r| r.get(0))?;
        ki.insert("offered".into(), offered.into());
        ki.insert("on".into(), (offered && assisted).into());
    }
    Ok(ki)
}

pub fn set_ki(app: &App, db: &Connection, who: &Who, mut patch: Map<String, Value>) -> Result {
    who.must_own()?;
    let before = ki(db, who)?;
    let moved = ["service", "address"].iter().any(|k| patch.get(*k).is_some_and(|new| Some(new) != before.get(*k)));
    match patch.remove("key") {
        Some(Value::String(key)) if !key.is_empty() => app.vault.write(db, KI_KEY, &key)?,
        Some(_) => secrets::forget(db, KI_KEY)?,
        // The key of one service is nothing for another.
        None if moved => secrets::forget(db, KI_KEY)?,
        None => {}
    }
    look::again(db, &before, &patch)?;
    merge(db, "ki", patch)
}

pub fn merge(db: &Connection, key: &str, patch: Map<String, Value>) -> Result {
    let mut all: Map<String, Value> = settings::read(db, key)?.unwrap_or_default();
    all.extend(patch);
    settings::write(db, key, &all)
}

#[derive(Serialize)]
pub struct Person {
    id: Id,
    name: String,
    owner: bool,
    /// Whether the invitation was accepted.
    joined: bool,
    /// What their picture was put together from, if it is no photo.
    #[serde(skip_serializing_if = "Option::is_none")]
    figure: Option<BTreeMap<String, String>>,
    /// The mark of their picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    photo: Option<String>,
}

pub fn everybody(db: &Connection) -> Result<Vec<Person>> {
    let mut read =
        db.prepare("SELECT id, name, owner, owner OR password IS NOT NULL, figure, mark FROM person LEFT JOIN photo ON person_id = id ORDER BY id")?;
    let list = read.query_map([], |r| {
        let figure = r.get::<_, Option<String>>(4)?.and_then(|parts| serde_json::from_str(&parts).ok());
        Ok(Person { id: r.get(0)?, name: r.get(1)?, owner: r.get(2)?, joined: r.get(3)?, figure, photo: r.get(5)? })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[derive(Serialize)]
pub struct Invited {
    id: Id,
    /// For the link.
    code: String,
}

/// Invites somebody, who is asked about these accounts of the owner at first.
pub fn invite(db: &Connection, who: &Who, name: &str, sees: &[Id], today: Date) -> Result<Invited> {
    who.must_own()?;
    db.execute("INSERT INTO person (name) VALUES (?)", [limits::name(name)?])?;
    let id = Id(db.last_insert_rowid());
    let code = auth::invite(db, id.0, today)?;
    for account in sees {
        accounts::must_hold(db, *account)?;
        offer(db, *account, &json!([id.0]).to_string())?;
    }
    Ok(Invited { id, code })
}

/// What stands for a person where they are shown.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Picture {
    None,
    /// In base64.
    Photo(String),
    /// Put together on the page, which draws it as well.
    Figure {
        parts: BTreeMap<String, String>,
        /// In base64.
        image: String,
    },
}

/// Changes the name of a person, and the picture if one is given.
pub fn put(db: &Connection, who: &Who, person: Id, name: &str, picture: Option<&Picture>) -> Result {
    if person.0 != who.person {
        who.must_own()?;
    }
    if db.execute("UPDATE person SET name = ? WHERE id = ?", params![limits::name(name)?, person])? == 0 {
        return Err(Error::NotFound);
    }
    let Some(picture) = picture else { return Ok(()) };
    db.execute("DELETE FROM photo WHERE person_id = ?", [person])?;
    let (parts, image) = match picture {
        Picture::None => (None, None),
        Picture::Photo(photo) => (None, Some(photo)),
        Picture::Figure { parts, image } => (Some(figure(parts)?), Some(image)),
    };
    db.execute("UPDATE person SET figure = ? WHERE id = ?", params![parts, person])?;
    if let Some(image) = image {
        let mark = hex::encode(secrets::random::<8>()?);
        db.execute("INSERT INTO photo VALUES (?, ?, ?)", params![person, mark, decoded(image)?])?;
    }
    Ok(())
}

/// Which parts there are is up to the page, so this only looks at the form.
fn figure(parts: &BTreeMap<String, String>) -> Result<String> {
    let is_name = |s: &str| s.len() <= LONGEST_PART && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_#".contains(&b));
    if parts.len() > MOST_PARTS || !parts.iter().all(|(part, one)| is_name(part) && is_name(one)) {
        return Err(Error::Invalid("picture_unknown"));
    }
    Ok(serde_json::to_string(parts)?)
}

fn decoded(image: &str) -> Result<Vec<u8>> {
    let bytes = STANDARD.decode(image).ok().filter(|b| receipt::kind(b).is_some()).ok_or(Error::Invalid("picture_unknown"))?;
    if bytes.len() > LARGEST_PICTURE { Err(Error::Invalid("file_too_large")) } else { Ok(bytes) }
}

/// The browser may keep a photo but asks each time, so it is gone for whoever
/// has signed out.
pub async fn photo(State(app): State<App>, Extension(who): Extension<Who>, Path(id): Path<Id>, asked: HeaderMap) -> Result<Response> {
    let (mark, image): (String, Vec<u8>) =
        app.read(&who)?.query_row("SELECT mark, image FROM photo WHERE person_id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let tag = format!("\"{mark}\"");
    let known = web::is_known(&asked, &tag);
    let head = [
        (header::CONTENT_TYPE, receipt::kind(&image).unwrap_or("application/octet-stream")),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox"),
        (header::CACHE_CONTROL, "private, no-cache"),
        (header::ETAG, tag.as_str()),
    ];
    Ok(if known { (StatusCode::NOT_MODIFIED, head).into_response() } else { (head, image).into_response() })
}

/// Lets the assistant know of the accounts this person holds, or not. The owner
/// switches the whole assistant instead.
pub fn assist(db: &Connection, who: &Who, on: bool) -> Result {
    if db.execute("UPDATE person SET assisted = ? WHERE id = ? AND NOT owner", params![on, who.person])? == 0 { Err(Error::NotFound) } else { Ok(()) }
}

fn must_be_invited(db: &Connection, person: Id) -> Result {
    Ok(db.query_row("SELECT 1 FROM person WHERE id = ? AND NOT owner", [person], |_| Ok(()))?)
}

/// A new code for somebody who lost the first one, or forgot the password.
pub fn invite_again(db: &Connection, who: &Who, person: Id, today: Date) -> Result<String> {
    who.must_own()?;
    must_be_invited(db, person)?;
    auth::invite(db, person.0, today)
}

pub fn must_be_others(db: &Connection, people: &[Id]) -> Result {
    let others = "SELECT count(*) FROM person WHERE id = ? AND id <> (SELECT person_id FROM temp.me)";
    for person in people {
        if db.query_row(others, [person], |r| r.get::<_, i64>(0))? == 0 {
            return Err(Error::NotFound);
        }
    }
    Ok(())
}

/// Shares an account with just these people. Whoever is new to it is asked
/// first. The devices of those who go start over, since the past of the account
/// goes with it.
pub fn share(db: &Connection, account: Id, with: &[Id]) -> Result {
    accounts::must_hold(db, account)?;
    must_be_others(db, with)?;
    let with = serde_json::to_string(&with.iter().map(|p| p.0).collect::<Vec<_>>())?;
    let gone = "SELECT json_group_array(person_id) FROM sees WHERE account_id = ?2 AND person_id NOT IN (SELECT value FROM json_each(?1))";
    let gone: String = db.query_row(gone, params![with, account], |r| r.get(0))?;
    db.execute("UPDATE person SET fresh_from = (SELECT rev FROM clock) WHERE id IN (SELECT value FROM json_each(?))", [&gone])?;
    goals::forget_feeds_of(db, account, &gone)?;
    db.execute("DELETE FROM sees WHERE account_id = ?2 AND person_id IN (SELECT value FROM json_each(?1))", params![gone, account])?;
    db.execute("DELETE FROM offer WHERE account_id = ?2 AND NOT declined AND person_id NOT IN (SELECT value FROM json_each(?1))", params![with, account])?;
    offer(db, account, &with)?;
    goals::untie_unseen(db)?;
    let_go(db, "b.account_id = ?", [account])
}

/// Asks those of these people about an account who do not see it.
fn offer(db: &Connection, account: Id, to: &str) -> Result {
    db.execute(
        "INSERT INTO offer (person_id, account_id) SELECT value, ?2 FROM json_each(?1) WHERE value NOT IN (SELECT person_id FROM sees WHERE account_id = ?2)
         ON CONFLICT DO UPDATE SET declined = 0",
        params![to, account],
    )?;
    let flooded = "SELECT EXISTS (SELECT 1 FROM offer o JOIN account a ON a.id = o.account_id
                                  WHERE NOT o.declined AND a.holder = (SELECT person_id FROM temp.me) GROUP BY o.person_id HAVING count(*) > ?)";
    if db.query_row(flooded, [MOST_OPEN], |r| r.get(0))? { Err(Error::Invalid("too_many")) } else { Ok(()) }
}

/// An account that somebody would like to share with this person.
#[derive(Serialize)]
pub struct Offer {
    account: Id,
    name: String,
    from: Id,
}

pub fn offers(db: &Connection) -> Result<Vec<Offer>> {
    let mut read = db.prepare(
        "SELECT a.id, a.name, a.holder FROM offer o JOIN account a ON a.id = o.account_id
         WHERE o.person_id = (SELECT person_id FROM temp.me) AND NOT o.declined ORDER BY a.id",
    )?;
    let list = read.query_map([], |r| Ok(Offer { account: r.get(0)?, name: r.get(1)?, from: r.get(2)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Lets an account in that was offered, or not. The devices of this person
/// start over with its past.
pub fn answer(db: &Connection, who: &Who, account: Id, agree: bool) -> Result {
    let sql = if agree { "DELETE FROM offer" } else { "UPDATE offer SET declined = 1" };
    if db.execute(&format!("{sql} WHERE person_id = ? AND account_id = ? AND NOT declined"), params![who.person, account])? == 0 {
        return Err(Error::NotFound);
    }
    if agree {
        db.execute("INSERT INTO sees VALUES (?, ?)", params![who.person, account])?;
        db.execute("UPDATE person SET fresh_from = (SELECT rev FROM clock) WHERE id = ?", [who.person])?;
        show_accounts(db)?;
    }
    Ok(())
}

/// Whether only its maker may change a contract or a collection `t`, which is so
/// once somebody who sees it does not see all of its bookings.
pub fn makers_alone(table: &str) -> String {
    let theirs = format!("SELECT account_id FROM booking WHERE {table}_id = t.id");
    format!(
        "(t.made_by IS NOT (SELECT person_id FROM temp.me)
          AND EXISTS (SELECT 1 FROM person p
                      WHERE (p.id = t.made_by OR EXISTS (SELECT 1 FROM temp.reach WHERE person_id = p.id AND account_id IN ({theirs})))
                        AND EXISTS ({theirs} AND account_id NOT IN (SELECT account_id FROM temp.reach WHERE person_id = p.id))))"
    )
}

/// Parts these bookings `b` from what belongs to people who do not see them any
/// more. A contract or a collection that somebody made for nothing else goes on
/// with whoever holds the account.
pub fn let_go(db: &Connection, which: &str, with: impl Params + Copy) -> Result {
    const SEES: &str = "EXISTS (SELECT 1 FROM temp.reach WHERE person_id = t.made_by AND account_id = b.account_id)";
    for table in ["contract", "project"] {
        let sql = format!("SELECT DISTINCT t.id FROM booking b JOIN {table} t ON t.id = b.{table}_id WHERE {which} AND NOT {SEES}");
        for id in db.prepare(&sql)?.query_map(with, |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()? {
            let handed = format!(
                "UPDATE {table} AS t SET made_by = (SELECT a.holder FROM booking b JOIN account a ON a.id = b.account_id WHERE b.{table}_id = t.id ORDER BY b.day DESC, b.id DESC LIMIT 1)
                 WHERE id = ? AND NOT EXISTS (SELECT 1 FROM booking b WHERE b.{table}_id = t.id AND {SEES})"
            );
            if db.execute(&handed, [id])? == 0 {
                db.execute(&format!("UPDATE booking AS b SET {table}_id = NULL FROM {table} t WHERE t.id = ? AND b.{table}_id = t.id AND NOT {SEES}"), [id])?;
                if table == "contract" {
                    contracts::settle_price(db, Some(id))?;
                }
            }
        }
    }
    db.execute(
        "UPDATE loan SET contract_id = NULL WHERE contract_id IN (SELECT id FROM contract WHERE made_by <> loan.made_by)
            AND NOT EXISTS (SELECT 1 FROM booking b JOIN temp.reach r ON r.account_id = b.account_id WHERE b.contract_id = loan.contract_id AND r.person_id = loan.made_by)",
        [],
    )?;
    // As if the purchase was gone.
    db.execute(
        "UPDATE booking AS b SET category_id = b.was_category_id, was_category_id = NULL, refund_of = NULL, aside = 0
         FROM booking p JOIN account o ON o.id = p.account_id
         WHERE p.id = b.refund_of AND p.account_id <> b.account_id
           AND NOT EXISTS (SELECT 1 FROM temp.reach WHERE person_id = o.holder AND account_id = b.account_id)
           AND NOT EXISTS (SELECT 1 FROM temp.reach WHERE person_id = (SELECT holder FROM account WHERE id = b.account_id) AND account_id = p.account_id)",
        [],
    )?;
    Ok(())
}

/// Has everybody start over who saw the account that bookings have left but does
/// not see the one they went to.
pub fn start_over(db: &Connection, left: Id, to: Option<Id>) -> Result {
    db.execute(
        "UPDATE person SET fresh_from = (SELECT rev FROM clock)
         WHERE id IN (SELECT person_id FROM temp.reach WHERE account_id = ?) AND id NOT IN (SELECT person_id FROM temp.reach WHERE account_id = ?)",
        params![left, to],
    )?;
    Ok(())
}

/// Takes somebody out with all accounts they hold. What they made that is about
/// bookings of somebody else goes on as theirs.
pub fn drop_person(db: &Connection, who: &Who, person: Id) -> Result {
    who.must_own()?;
    must_be_invited(db, person)?;
    pot::leave(db, person)?;
    goals::leave_all(db, person)?;
    let mut read = db.prepare("SELECT id FROM account WHERE holder = ?")?;
    for account in read.query_map([person], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Id>>>()? {
        start_over(db, account, None)?;
        goals::forget_feeds(db, account)?;
        goals::untie_from(db, account)?;
    }
    for table in ["contract", "project"] {
        db.execute(
            &format!(
                "UPDATE {table} SET made_by = h.holder
                 FROM (SELECT b.{table}_id AS id, a.holder, max(b.day) FROM booking b JOIN account a ON a.id = b.account_id WHERE a.holder <> ?1 GROUP BY 1) h
                 WHERE h.id = {table}.id AND made_by = ?1"
            ),
            [person],
        )?;
    }
    db.execute(
        "UPDATE contract SET made_by = l.made_by FROM loan l WHERE l.contract_id = contract.id AND contract.made_by = ?1 AND l.made_by <> ?1",
        [person],
    )?;
    db.execute("UPDATE loan SET made_by = c.made_by FROM contract c WHERE c.id = loan.contract_id AND loan.made_by = ?1", [person])?;
    db.execute(
        "UPDATE rule SET made_by = h.holder
         FROM (SELECT w.rule_id, a.holder FROM rule_word w JOIN booking b ON holds(fold(b.name), w.key) JOIN account a ON a.id = b.account_id
               WHERE a.holder <> ?1 AND a.id IN (SELECT account_id FROM sees WHERE person_id = ?1) GROUP BY 1) h
         WHERE h.rule_id = rule.id AND made_by = ?1",
        [person],
    )?;
    for table in ["contract", "loan", "project", "rule"] {
        db.execute(&format!("DELETE FROM {table} WHERE made_by = ?"), [person])?;
    }
    db.execute("DELETE FROM person WHERE id = ?", [person])?;
    rates::unsettle(db)?;
    show_accounts(db)
}
