use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::error::{Error, Result};
use crate::ids::{Id, given};
use crate::payee::Payee;
use crate::places::{self, Place};
use crate::sorting::{Sorter, learn};
use crate::{contracts, goals, limits, people, pot, projects, tax};

/// Who has named a booking `b`: whoever typed it, read it in or moved it, and for
/// older ones whoever holds the account.
pub const NAMER: &str = "coalesce(b.named_by, (SELECT holder FROM account WHERE id = b.account_id))";

/// The parts one purchase can have.
const MOST_PARTS: i64 = 100;

/// Fields a client reads as absent are left out, which keeps years of
/// bookings small.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Booking {
    id: Id,
    day: String,
    name: String,
    amount: i64,
    /// As the bank has it, where that is not in the main currency.
    #[serde(skip_serializing_if = "Option::is_none")]
    raw: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub: Option<String>,
    account: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    contract: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint_art: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    art: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    aside: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    own: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    fix: bool,
    /// Null for the end that lies on an account the person does not see.
    #[serde(skip_serializing_if = "Option::is_none")]
    route: Option<(Option<Id>, Option<Id>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    split: Option<Split>,
    /// Empty when the user said that it is no refund.
    #[serde(skip_serializing_if = "Option::is_none")]
    refund_of: Option<String>,
    /// Empty when the user took it out of a collection.
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    receipt: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    guarantee: Option<String>,
    /// Whether this person wants it in their tax return, where that is not what
    /// they said of its category.
    #[serde(skip_serializing_if = "Option::is_none")]
    tax: Option<bool>,
    /// What others bear of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    others: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    idea: Option<Place>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<Id>,
}

#[derive(Serialize)]
struct Split {
    id: Id,
    sum: i64,
}

fn read(r: &Row) -> rusqlite::Result<Booking> {
    let link = |id: &str, none: &str| -> rusqlite::Result<Option<String>> {
        Ok(match r.get::<_, Option<Id>>(id)? {
            Some(id) => Some(id.to_string()),
            None => r.get::<_, bool>(none)?.then(String::new),
        })
    };
    let split = r.get::<_, Option<Id>>("split_of")?.zip(r.get("split_sum")?).map(|(id, sum)| Split { id, sum });
    let amount = r.get("amount")?;
    // Every part keeps the raw sum of the whole.
    let share = split.as_ref().map_or(1.0, |s| amount as f64 / s.sum as f64);
    let raw = r.get::<_, Option<i64>>("raw")?.map(|raw| (raw as f64 * share).round() as i64);
    Ok(Booking {
        id: r.get("id")?,
        day: r.get("day")?,
        name: r.get("name")?,
        amount,
        raw,
        currency: r.get("currency")?,
        category: r.get("category")?,
        sub: r.get("sub")?,
        account: r.get("account_id")?,
        contract: r.get("contract")?,
        note: r.get("note")?,
        purpose: r.get::<_, Option<String>>("purpose")?.filter(|p| !p.is_empty()),
        hint: r.get("hint")?,
        hint_art: r.get("hint_art")?,
        art: r.get("art")?,
        aside: r.get("aside")?,
        own: r.get("own")?,
        fix: r.get("fix")?,
        route: if r.get("moved")? { Some((r.get("way_from")?, r.get("way_to")?)) } else { None },
        split,
        refund_of: link("purchase", "no_refund")?,
        project: link("project_id", "no_project")?,
        receipt: r.get::<_, Option<String>>("receipt")?.is_some(),
        guarantee: r.get("guarantee")?,
        tax: r.get("tax")?,
        others: r.get("others")?,
        idea: r.get::<_, Option<String>>("idea")?.map(|category| r.get("idea_sub").map(|sub| Place { category, sub })).transpose()?,
        position: r.get("paid_by")?,
    })
}

/// The bookings that changed after a revision, newest first.
pub fn since(db: &Connection, rev: i64) -> Result<Vec<Booking>> {
    let mut list = vec![];
    each_since(db, rev, |b| list.push(b))?;
    Ok(list)
}

pub fn each_since(db: &Connection, rev: i64, mut take: impl FnMut(Booking)) -> Result {
    // An account that is gone keeps its number, so that the page can say so.
    const HIDDEN: &str = "(SELECT id FROM account WHERE id NOT IN temp.visible)";
    let mut list = db.prepare(&format!(
        "SELECT b.*, b.route_from IS NOT NULL AS moved,
                iif(b.route_from IN {HIDDEN}, NULL, b.route_from) AS way_from, iif(b.route_to IN {HIDDEN}, NULL, b.route_to) AS way_to,
                coalesce(p.name, c.name) AS category, iif(p.id IS NULL, NULL, c.name) AS sub, k.shown AS contract,
                iif(b.holding_id IN (SELECT id FROM holding WHERE account_id IN temp.visible), b.holding_id, NULL) AS paid_by,
                iif(b.refund_of IN (SELECT id FROM temp.seen_booking), b.refund_of, NULL) AS purchase,
                coalesce(ip.name, i.name) AS idea, iif(ip.id IS NULL, NULL, i.name) AS idea_sub,
                (SELECT amount FROM borne WHERE booking_id = b.id) AS others,
                (SELECT counts FROM tax_booking WHERE booking_id = b.id AND person_id = (SELECT person_id FROM temp.me)) AS tax
         FROM booking b
         LEFT JOIN category c ON c.id = b.category_id LEFT JOIN category p ON p.id = c.parent_id
         LEFT JOIN category i ON i.id = iif(b.category_id IS NULL, b.idea_id, NULL) LEFT JOIN category ip ON ip.id = i.parent_id
         LEFT JOIN temp.seen_contract k ON k.id = b.contract_id
         WHERE b.rev > ? AND b.account_id IN temp.visible ORDER BY b.day DESC, b.id DESC",
    ))?;
    for booking in list.query_map([rev], read)? {
        take(booking?);
    }
    Ok(())
}

pub fn gone_since(db: &Connection, rev: i64) -> Result<Vec<Id>> {
    let mut list = db.prepare("SELECT booking_id FROM gone WHERE rev > ? AND account_id IN temp.visible")?;
    let list = list.query_map([rev], |r| r.get(0))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

pub fn must_see(db: &Connection, id: Id) -> Result {
    let seen = db.query_row("SELECT EXISTS (SELECT 1 FROM temp.seen_booking WHERE id = ?)", [id], |r| r.get(0))?;
    if seen { Ok(()) } else { Err(Error::NotFound) }
}

#[derive(Deserialize)]
pub struct New {
    account: Id,
    name: String,
    amount: i64,
    category: Option<String>,
    sub: Option<String>,
    day: Option<Date>,
    contract: Option<String>,
    note: Option<String>,
}

pub fn add(db: &Connection, new: New, today: Date) -> Result<Id> {
    accounts::must_see(db, new.account)?;
    let name = limits::name(&new.name)?;
    let day = limits::day(new.day.unwrap_or(today))?;
    let category = match places::optional(db, new.category, new.sub)? {
        None => Sorter::new(db)?.place(name, "", new.amount, false),
        known => known,
    };
    let contract = new.contract.map(|c| contracts::find(db, &c)).transpose()?;
    db.execute(
        "INSERT INTO booking (account_id, day, name, payee_key, amount, category_id, contract_id, note, own, named_by, named_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, (SELECT person_id FROM temp.me), (SELECT rev FROM clock))",
        params![new.account, day, name, Payee::of(name, "").key, new.amount, category, contract, new.note],
    )?;
    let id = Id(db.last_insert_rowid());
    match contract {
        Some(contract) => contracts::made_with(db, contract, new.amount)?,
        None => contracts::link(db)?,
    }
    projects::gather(db, id)?;
    goals::feed(db, id, id)?;
    Ok(id)
}

#[derive(Deserialize)]
pub struct Change {
    id: Id,
    note: Option<String>,
    #[serde(default, deserialize_with = "given")]
    art: Option<Option<String>>,
    aside: Option<bool>,
    fix: Option<bool>,
    /// Empty takes it out of its collection.
    project: Option<String>,
    /// The last day of the guarantee on what was bought.
    #[serde(default, deserialize_with = "given")]
    guarantee: Option<Option<Date>>,
    /// Null goes by the category again.
    #[serde(default, deserialize_with = "given")]
    tax: Option<Option<bool>>,
}

pub fn change(db: &Connection, new: Change) -> Result {
    let id = new.id;
    must_see(db, id)?;
    if let Some(note) = new.note {
        db.execute("UPDATE booking SET note = ? WHERE id = ?", params![note, id])?;
    }
    if let Some(art) = new.art {
        db.execute("UPDATE booking SET art = ? WHERE id = ?", params![art, id])?;
    }
    if let Some(aside) = new.aside {
        let sql = "SELECT refund_of IS NOT NULL, EXISTS (SELECT 1 FROM category WHERE id = category_id AND kind IS NOT NULL) FROM booking WHERE id = ?";
        match db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?)))? {
            (true, _) => return Err(Error::Invalid("refund_follows")),
            (_, true) => return Err(Error::Invalid("no_spending")),
            _ => {}
        }
        db.execute("UPDATE booking SET aside = ? WHERE id = ?", params![aside, id])?;
    }
    if let Some(fix) = new.fix {
        // Only stating a balance makes a correction.
        if fix {
            return Err(Error::Invalid("command_unknown"));
        }
        db.execute("UPDATE booking SET fix = ? WHERE id = ?", params![fix, id])?;
    }
    if let Some(project) = new.project {
        let project = if project.is_empty() { None } else { Some(projects::find(db, &project)?) };
        db.execute("UPDATE booking SET project_id = ?1, no_project = ?1 IS NULL WHERE id = ?2", params![project, id])?;
    }
    if let Some(Some(guarantee)) = new.guarantee {
        limits::day(guarantee)?;
    }
    if let Some(guarantee) = new.guarantee
        && db.execute("UPDATE booking SET guarantee = ? WHERE id = ? AND receipt IS NOT NULL", params![guarantee, id])? == 0
    {
        return Err(Error::Invalid("receipt_missing"));
    }
    if let Some(tax) = new.tax {
        tax::mark(db, id, tax)?;
    }
    Ok(())
}

/// Hangs the receipt of a part on another booking that has none, together with
/// the guarantee it proves.
pub fn hand_on_receipt(db: &Connection, whole: Id, to: Id) -> Result {
    db.execute(
        "UPDATE booking SET (receipt, guarantee) = (SELECT receipt, guarantee FROM booking WHERE (id = ?1 OR split_of = ?1) AND receipt IS NOT NULL)
         WHERE id = ?2 AND receipt IS NULL",
        [whole, to],
    )?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Edit {
    id: Id,
    account: Id,
    name: String,
    /// Without a sign: money spent stays money spent.
    amount: i64,
    day: Date,
}

/// Changes what the user entered by hand. The parts of a divided booking move
/// together and keep their amounts.
pub fn edit(db: &Connection, new: Edit) -> Result {
    let id = new.id;
    must_be_own(db, id)?;
    if db.query_row("SELECT fix FROM booking WHERE id = ?", [id], |r| r.get(0))? {
        return Err(Error::Invalid("correction_fixed"));
    }
    accounts::must_see(db, new.account)?;
    let name = limits::name(&new.name)?;
    limits::day(new.day)?;
    if new.amount <= 0 {
        return Err(Error::Invalid("amount_missing"));
    }
    let payee = Payee::of(name, "").key;
    let sql = "SELECT account_id, amount, split_of, refund_of, (SELECT coalesce(sum(amount), 0) FROM temp.seen_booking WHERE refund_of = ?1), name <> ?2,
                      payee_key = ?3, coalesce(split_sum, amount) FROM booking WHERE id = ?1";
    let (left, was, whole, purchase, back, renamed, same_payee, sum): (Id, i64, Option<Id>, Option<Id>, i64, bool, bool, i64) =
        db.query_row(sql, params![id, name, payee], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?;
    if left != new.account || new.amount != was.abs() {
        pot::must_not_be_shared(db, id)?;
        pot::must_stay_with_payer(db, id, new.account)?;
    }
    unsettle(db, id, 1)?;
    if new.amount != was.abs() {
        if whole.is_some() {
            return Err(Error::Invalid("booking_divided"));
        }
        if new.amount < back {
            return Err(Error::Invalid("split_refunded"));
        }
        if let Some(purchase) = purchase
            && new.amount > left_to_refund(db, purchase, id)?
        {
            return Err(Error::Invalid("refund_too_much"));
        }
        db.execute("UPDATE booking SET amount = ? WHERE id = ?", params![was.signum() * new.amount, id])?;
    }
    if renamed || left != new.account || new.amount != was.abs() {
        let sql = "UPDATE booking SET named_by = (SELECT person_id FROM temp.me), named_at = (SELECT rev FROM clock) WHERE id = ? OR split_of = ?";
        db.execute(sql, params![id, whole])?;
    }
    // On the very day of a balance only its bookings from before are in it.
    db.execute(
        "UPDATE booking SET account_id = ?1, day = ?2, name = ?3, payee_key = ?4,
                settled = coalesce((SELECT CASE WHEN account_id = ?1 AND (settled OR day <= stated_day) THEN iif(?2 <= stated_day, settled, 0)
                                                ELSE 2 * (?2 < stated_day OR ?2 = stated_day AND coalesce(split_of, booking.id) <= stated_after) END
                                    FROM account WHERE id = ?1), 0)
         WHERE id = ?5 OR split_of = ?6",
        params![new.account, new.day, name, payee, id, whole],
    )?;
    people::start_over(db, left, Some(new.account))?;
    let first = whole.unwrap_or(id);
    if !same_payee || new.amount != was.abs() {
        contracts::reconsider(db, first, sum, same_payee)?;
    }
    if renamed || left != new.account {
        goals::take_back(db, first)?;
        goals::feed(db, first, Id(i64::MAX))?;
    }
    unsettle(db, id, -1)?;
    drop_empty_corrections(db)?;
    contracts::link(db)?;
    if left == new.account {
        return Ok(());
    }
    people::let_go(db, "(b.id = ?1 OR b.split_of = ?2)", params![id, whole])
}

/// Takes a booking out of the balance that was stated while it was there, so
/// that the balance stays when it changes or goes. A correction is then off by
/// that much more or less, and for a statement the account began with it. A
/// sign of -1 puts the booking back.
fn unsettle(db: &Connection, id: Id, sign: i64) -> Result {
    let sql = "SELECT account_id, day, settled = 2, sum(amount) FROM booking
               WHERE settled AND (id = ?1 OR split_of = (SELECT split_of FROM booking WHERE id = ?1)) GROUP BY account_id";
    let held = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?;
    let Some((account, day, corrected, amount)): Option<(Id, Date, bool, i64)> = held else { return Ok(()) };
    let correction = "UPDATE booking SET amount = amount + ?1
                      WHERE id = (SELECT id FROM booking WHERE account_id = ?2 AND fix AND day >= ?3 AND id <> ?4 ORDER BY day, id LIMIT 1)";
    if !corrected || db.execute(correction, params![sign * amount, account, day, id])? == 0 {
        db.execute("UPDATE account SET opening = opening + ? WHERE id = ?", params![sign * amount, account])?;
    }
    Ok(())
}

fn drop_empty_corrections(db: &Connection) -> Result {
    db.execute("DELETE FROM booking WHERE fix AND amount = 0", [])?;
    Ok(())
}

fn must_be_own(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    let own = db.query_row("SELECT own FROM booking WHERE id = ?", [id], |r| r.get(0))?;
    if own { Ok(()) } else { Err(Error::Invalid("booking_from_bank")) }
}

pub fn remove(db: &Connection, id: Id) -> Result {
    must_be_own(db, id)?;
    pot::must_not_be_shared(db, id)?;
    unsettle(db, id, 1)?;
    let sql = "SELECT contract_id, coalesce(split_sum, amount) FROM booking WHERE id = (SELECT coalesce(split_of, id) FROM booking WHERE id = ?)";
    let (contract, amount) = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    goals::take_back(db, db.query_row("SELECT coalesce(split_of, id) FROM booking WHERE id = ?", [id], |r| r.get(0))?)?;
    accounts::take_back_correction(db, id)?;
    db.execute("DELETE FROM booking WHERE id = ?1 OR split_of = (SELECT split_of FROM booking WHERE id = ?1)", [id])?;
    drop_empty_corrections(db)?;
    contracts::put_right(db, contract, amount)?;
    Ok(())
}

/// Puts a booking into a category, and with `always` every other one of that
/// name, those to come included. A correction has no name to tell others by.
pub fn sort(db: &Connection, id: Id, place: &Place, always: bool) -> Result {
    must_see(db, id)?;
    let category = place.id(db)?;
    let sql = "SELECT name, contract_id, route_from IS NOT NULL OR fix, idea_id IS ? FROM booking WHERE id = ?";
    let (name, contract, moved, agreed): (String, Option<i64>, bool, bool) =
        db.query_row(sql, params![category, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    if !always || moved || name.is_empty() {
        sort_many(db, &[id], place)?;
        return Ok(());
    }
    let all = "UPDATE booking SET category_id = ? WHERE name = ? AND account_id IN temp.visible AND route_from IS NULL AND NOT fix";
    db.execute(all, params![category, name])?;
    left_in(db, &[id], category)?;
    match contract {
        Some(contract) => {
            if contracts::is_open(db, contract)?
                && db.execute("UPDATE contract SET category_id = ?1 WHERE id = ?2 AND category_id IS NOT ?1", params![category, contract])? > 0
            {
                pot::must_not_be_split(db, contract)?;
            }
            Ok(())
        }
        None => learn(db, &[(vec![name], category)], if agreed { "ki" } else { "du" }),
    }
}

/// Returns how many of them are there now.
pub fn sort_many(db: &Connection, ids: &[Id], place: &Place) -> Result<usize> {
    let category = place.id(db)?;
    for id in ids {
        must_see(db, *id)?;
        db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![category, id])?;
    }
    left_in(db, ids, category)
}

/// Puts bookings without a category where the assistant suggests, and returns
/// how many went. A name teaches a rule once all its bookings are in one place.
pub fn take_ideas(db: &Connection, ids: &[Id]) -> Result<usize> {
    let mut taken = vec![];
    for id in ids {
        must_see(db, *id)?;
        let sql = "UPDATE booking SET category_id = idea_id
                   WHERE id = ? AND category_id IS NULL AND idea_id IS NOT NULL AND route_from IS NULL AND NOT fix RETURNING contract_id, category_id";
        let went: Option<(Option<i64>, i64)> = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((contract, category)) = went else { continue };
        taken.push(id);
        if let Some(contract) = contract
            && contracts::is_open(db, contract)?
            && pot::must_not_be_split(db, contract).is_ok()
        {
            db.execute("UPDATE contract SET category_id = ? WHERE id = ? AND category_id IS NULL", [category, contract])?;
        }
    }
    follow_purchases(db)?;
    let mut read = db.prepare(
        "SELECT name, min(category_id) FROM temp.seen_booking
         WHERE name <> '' AND name IN (SELECT name FROM booking WHERE id IN (SELECT value FROM json_each(?))) AND route_from IS NULL AND NOT fix
         GROUP BY name HAVING count(*) = count(category_id) AND min(category_id) = max(category_id) AND count(contract_id) = 0 AND NOT max(nameless)",
    )?;
    let rules = read.query_map([serde_json::to_string(&taken)?], |r| Ok((vec![r.get(0)?], r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    learn(db, &rules, "ki")?;
    Ok(taken.len())
}

/// How many of the bookings stay in the category they were put into, which a
/// refund only does together with its purchase.
fn left_in(db: &Connection, ids: &[Id], category: i64) -> Result<usize> {
    follow_purchases(db)?;
    let mut read = db.prepare("SELECT category_id IS ? FROM booking WHERE id = ?")?;
    let stay = ids.iter().map(|id| read.query_row(params![category, id], |r| r.get(0))).collect::<rusqlite::Result<Vec<bool>>>()?;
    match stay.iter().filter(|s| **s).count() {
        0 if !ids.is_empty() => Err(Error::Invalid("refund_follows")),
        count => Ok(count),
    }
}

#[derive(Deserialize)]
pub struct Part {
    #[serde(flatten)]
    place: Place,
    amount: i64,
}

/// Divides a booking. What is left over stays with the booking itself, and
/// every part knows the first one and the whole sum. A contract stays with the
/// first part alone, or it would see two debits.
pub fn split(db: &Connection, id: Id, parts: &[Part]) -> Result {
    must_see(db, id)?;
    pot::must_not_be_shared(db, id)?;
    let sql = "SELECT amount, (SELECT count(*) FROM booking o WHERE o.split_of = b.split_of) FROM booking b WHERE id = ?";
    let (amount, there): (i64, i64) = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if there.max(1) + parts.len() as i64 > MOST_PARTS {
        return Err(Error::Invalid("too_many"));
    }
    let taken: i64 = parts.iter().map(|p| p.amount).sum();
    if parts.iter().any(|p| p.amount <= 0) || taken >= amount.abs() {
        return Err(Error::Invalid("split_too_much"));
    }
    let back: i64 = db.query_row("SELECT coalesce(sum(amount), 0) FROM temp.seen_booking WHERE refund_of = ?", [id], |r| r.get(0))?;
    if amount.abs() - taken < back {
        return Err(Error::Invalid("split_refunded"));
    }
    db.execute(
        "UPDATE booking SET split_of = coalesce(split_of, id), split_sum = coalesce(split_sum, amount), amount = ? WHERE id = ?",
        params![amount - amount.signum() * taken, id],
    )?;
    for part in parts {
        db.execute(
            "INSERT INTO booking (account_id, day, name, payee_key, purpose, iban, raw, currency, own, settled, source, aside, project_id, no_project,
                                  named_by, named_at, split_of, split_sum, amount, category_id)
             SELECT account_id, day, name, payee_key, purpose, iban, raw, currency, own, settled, source, aside, project_id, no_project,
                    named_by, named_at, split_of, split_sum, ?, ? FROM booking WHERE id = ?",
            params![amount.signum() * part.amount, part.place.id(db)?, id],
        )?;
    }
    Ok(())
}

pub fn join(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    pot::must_not_be_shared(db, id)?;
    let whole: Id = db.query_row("SELECT split_of FROM booking WHERE id = ? AND split_of IS NOT NULL", [id], |r| r.get(0))?;
    db.execute("UPDATE booking SET refund_of = ?1 WHERE refund_of IN (SELECT id FROM booking WHERE split_of = ?1)", [whole])?;
    hand_on_receipt(db, whole, whole)?;
    db.execute("DELETE FROM booking WHERE split_of = ?1 AND id <> ?1", [whole])?;
    db.execute("UPDATE booking SET amount = split_sum, split_of = NULL, split_sum = NULL WHERE id = ?", [whole])?;
    Ok(())
}

/// What was paid for a purchase and has not come back with any other booking.
fn left_to_refund(db: &Connection, purchase: Id, but: Id) -> Result<i64> {
    let sql = "SELECT -amount - coalesce((SELECT sum(amount) FROM temp.seen_booking WHERE refund_of = ?1 AND id <> ?2), 0) FROM booking WHERE id = ?1";
    Ok(db.query_row(sql, [purchase, but], |r| r.get(0))?)
}

/// Ties money that came back to its purchase, up to what was paid for it.
pub fn link_refund(db: &Connection, id: Id, to: Id) -> Result {
    must_see(db, id)?;
    must_see(db, to)?;
    pot::must_not_be_shared(db, id)?;
    pot::must_not_be_shared(db, to)?;
    let back: i64 = db.query_row("SELECT amount FROM booking WHERE id = ?", [id], |r| r.get(0))?;
    if back <= 0 || back > left_to_refund(db, to, id)? {
        return Err(Error::Invalid("refund_too_much"));
    }
    db.execute("UPDATE booking SET was_category_id = category_id WHERE id = ? AND refund_of IS NULL", [id])?;
    db.execute("UPDATE booking SET refund_of = ?, no_refund = 0 WHERE id = ?", [to, id])?;
    Ok(())
}

/// Also answers with no when the app asks whether something is a refund.
pub fn unlink_refund(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    pot::must_not_be_shared(db, id)?;
    db.execute(
        "UPDATE booking SET category_id = iif(refund_of IS NULL, category_id, was_category_id), aside = iif(refund_of IS NULL, aside, 0),
                was_category_id = NULL, refund_of = NULL, no_refund = 1
         WHERE id = ?",
        [id],
    )?;
    Ok(())
}

/// Money that came back counts where its purchase does, and only if that counts.
pub fn follow_purchases(db: &Connection) -> Result {
    db.execute(
        "UPDATE booking SET category_id = p.category_id, aside = p.aside FROM booking p
         WHERE booking.refund_of = p.id AND (booking.category_id IS NOT p.category_id OR booking.aside <> p.aside)",
        [],
    )?;
    pot::follow(db)
}
