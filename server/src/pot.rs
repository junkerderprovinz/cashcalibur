//! What people who use the app together have paid for each other, and who owes
//! whom.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::accounts;
use crate::auth::Who;
use crate::bookings::{self, NAMER};
use crate::calendar::days_later;
use crate::contracts;
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::places;

/// What a booking `b` comes to once refunds are taken off, as far as whoever has
/// paid sees them.
const LEFT: &str = "max(0, -b.amount - coalesce((SELECT sum(amount) FROM booking WHERE refund_of = b.id AND account_id IN (
    SELECT account_id FROM temp.reach WHERE person_id = (SELECT holder FROM account WHERE id = b.account_id))), 0))";

/// Whether a booking `b` is money spent.
const SPENT: &str = "b.amount < 0 AND b.route_from IS NULL AND NOT b.fix
    AND NOT EXISTS (SELECT 1 FROM category WHERE id = b.category_id AND kind IS NOT NULL)";

#[derive(Serialize)]
pub struct Pot {
    expenses: Vec<Expense>,
    transfers: Vec<Transfer>,
    settlements: Vec<Settlement>,
}

/// Somebody who has part in it but does not see the account learns no more of
/// the booking than this.
#[derive(Serialize)]
struct Expense {
    id: Id,
    day: String,
    name: String,
    amount: i64,
    payer: Id,
    /// The picture of its category.
    art: Option<String>,
    mine: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    booking: Option<Id>,
    /// Who bears how much, for the payer alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    with: Option<Vec<Portion>>,
}

#[derive(Serialize)]
pub struct Portion {
    person: Id,
    amount: i64,
}

/// Money that has to move for everybody to be even.
#[derive(Serialize)]
pub struct Transfer {
    pub from: Id,
    pub to: Id,
    pub amount: i64,
}

#[derive(Serialize)]
struct Settlement {
    id: Id,
    from: Id,
    to: Id,
    amount: i64,
    day: String,
    /// The booking the money came with, for whoever got it.
    #[serde(skip_serializing_if = "Option::is_none")]
    booking: Option<Id>,
}

/// None until somebody else uses the app too.
pub fn of(db: &Connection, who: &Who) -> Result<Option<Pot>> {
    let sql = "SELECT EXISTS (SELECT 1 FROM person WHERE id <> ? AND (owner OR password IS NOT NULL))";
    if !db.query_row(sql, [who.person], |r| r.get(0))? {
        return Ok(None);
    }
    Ok(Some(Pot { expenses: expenses(db, who)?, transfers: transfers(&balances(db)?), settlements: settlements(db, who)? }))
}

fn expenses(db: &Connection, who: &Who) -> Result<Vec<Expense>> {
    let mut read = db.prepare(
        "SELECT c.id, b.day, b.name, (SELECT sum(amount) FROM portion WHERE common_id = c.id), a.holder, coalesce(k.art, t.art), coalesce(m.amount, 0),
                iif(b.account_id IN temp.visible, b.id, NULL)
         FROM common c JOIN booking b ON b.id = c.booking_id JOIN account a ON a.id = b.account_id
         LEFT JOIN portion m ON m.common_id = c.id AND m.person_id = ?1
         LEFT JOIN category k ON k.id = b.category_id LEFT JOIN category t ON t.id = k.parent_id
         WHERE a.holder = ?1 OR m.id IS NOT NULL ORDER BY b.day DESC, c.id DESC",
    )?;
    let list = read.query_map([who.person], |r| {
        Ok(Expense {
            id: r.get(0)?,
            day: r.get(1)?,
            name: r.get(2)?,
            amount: r.get(3)?,
            payer: r.get(4)?,
            art: r.get(5)?,
            mine: r.get(6)?,
            booking: r.get(7)?,
            with: None,
        })
    })?;
    let mut list = list.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut portions = db.prepare("SELECT person_id, amount FROM portion WHERE common_id = ? AND person_id IS NOT NULL ORDER BY person_id")?;
    for expense in list.iter_mut().filter(|e| e.payer.0 == who.person) {
        let with = portions.query_map([expense.id], |r| Ok(Portion { person: r.get(0)?, amount: r.get(1)? }))?;
        expense.with = Some(with.collect::<rusqlite::Result<_>>()?);
    }
    Ok(list)
}

fn settlements(db: &Connection, who: &Who) -> Result<Vec<Settlement>> {
    let mut read = db.prepare(
        "SELECT id, from_id, to_id, amount, day, iif(to_id = ?1, booking_id, NULL) FROM settlement WHERE ?1 IN (from_id, to_id) ORDER BY day DESC, id DESC",
    )?;
    let list = read
        .query_map([who.person], |r| Ok(Settlement { id: r.get(0)?, from: r.get(1)?, to: r.get(2)?, amount: r.get(3)?, day: r.get(4)?, booking: r.get(5)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// What everybody is owed, below zero for those who owe. It adds up to zero.
fn balances(db: &Connection) -> Result<BTreeMap<Id, i64>> {
    let mut read = db.prepare(
        "WITH owed AS (
             SELECT a.holder AS payer, p.person_id, p.amount FROM portion p JOIN common c ON c.id = p.common_id
             JOIN booking b ON b.id = c.booking_id JOIN account a ON a.id = b.account_id WHERE p.person_id <> a.holder)
         SELECT person, sum(amount) FROM (
             SELECT payer AS person, amount FROM owed UNION ALL SELECT person_id, -amount FROM owed
             UNION ALL SELECT from_id, amount FROM settlement UNION ALL SELECT to_id, -amount FROM settlement
             UNION ALL SELECT person_id, amount FROM carried)
         GROUP BY person",
    )?;
    let list = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Lets the largest debtor pay the largest creditor until everybody is even,
/// which takes fewer transfers than there are people.
fn transfers(balances: &BTreeMap<Id, i64>) -> Vec<Transfer> {
    let mut left = balances.clone();
    let mut list = vec![];
    loop {
        let debtor = left.iter().filter(|(_, sum)| **sum < 0).min_by_key(|(_, sum)| **sum).map(|(id, sum)| (*id, -sum));
        let creditor = left.iter().filter(|(_, sum)| **sum > 0).min_by_key(|(_, sum)| Reverse(**sum)).map(|(id, sum)| (*id, *sum));
        let (Some((from, owes)), Some((to, gets))) = (debtor, creditor) else { return list };
        let amount = owes.min(gets);
        list.push(Transfer { from, to, amount });
        left.insert(from, amount - owes);
        left.insert(to, gets - amount);
    }
}

/// Splits an amount by weight. Cents left over go where the fractions are the
/// largest, and among equal ones `turn` says who is first.
fn split(amount: i64, weights: &[i64], turn: i64) -> Vec<i64> {
    let whole: i128 = weights.iter().map(|w| i128::from(*w)).sum();
    let exact = |weight: i64| i128::from(amount) * i128::from(weight);
    let mut parts: Vec<i64> = weights.iter().map(|w| (exact(*w) / whole) as i64).collect();
    let count = weights.len();
    let first = turn.rem_euclid(count as i64) as usize;
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|at| (Reverse(exact(weights[*at]) % whole), (at + count - first) % count));
    let rest = amount - parts.iter().sum::<i64>();
    for at in order.into_iter().take(rest as usize) {
        parts[at] += 1;
    }
    parts
}

#[derive(Deserialize)]
pub struct Share {
    person: Id,
    /// Left out by everybody for an even split.
    amount: Option<i64>,
}

/// Whoever holds the account has paid, and only they decide who bears it too.
fn must_have_paid(db: &Connection, booking: Id) -> Result {
    accounts::must_hold(db, db.query_row("SELECT account_id FROM booking WHERE id = ?", [booking], |r| r.get(0))?)
}

pub fn put(db: &Connection, booking: Id, with: &[Share], today: Date) -> Result {
    must_have_paid(db, booking)?;
    let sql = format!("SELECT {LEFT}, {SPENT} FROM booking b WHERE b.id = ?");
    let (left, spent): (i64, bool) = db.query_row(&sql, [booking], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if !spent {
        return Err(Error::Invalid("no_spending"));
    }
    let weights = weights(db, with, left)?;
    db.execute("INSERT OR IGNORE INTO common (booking_id, added) VALUES (?, ?)", params![booking, today])?;
    let common: Id = db.query_row("SELECT id FROM common WHERE booking_id = ?", [booking], |r| r.get(0))?;
    db.execute("DELETE FROM portion WHERE common_id = ?", [common])?;
    for (person, weight) in weights {
        db.execute("INSERT INTO portion (common_id, person_id, weight, amount) VALUES (?, ?, ?, 0)", params![common, person, weight])?;
    }
    spread(db, common, booking, left)
}

/// Checks who is to bear a sum. An even split weighs everybody the same.
fn weights(db: &Connection, with: &[Share], sum: i64) -> Result<BTreeMap<Id, i64>> {
    let mut portions = BTreeMap::new();
    for share in with {
        let here = db.query_row("SELECT owner OR password IS NOT NULL FROM person WHERE id = ?", [share.person], |r| r.get::<_, bool>(0))?;
        if !here || portions.insert(share.person, share.amount).is_some() {
            return Err(Error::NotFound);
        }
    }
    let typed: Vec<i64> = portions.values().flatten().copied().collect();
    if !typed.is_empty() && (typed.len() < portions.len() || typed.iter().any(|a| *a < 0) || typed.iter().sum::<i64>() != sum) {
        return Err(Error::Invalid("portions_off"));
    }
    portions.retain(|_, amount| *amount != Some(0));
    let me: Id = db.query_row("SELECT person_id FROM temp.me", [], |r| r.get(0))?;
    if portions.keys().all(|id| *id == me) {
        return Err(Error::Invalid("nobody_else"));
    }
    Ok(portions.into_iter().map(|(person, amount)| (person, amount.unwrap_or(1))).collect())
}

/// Has every debit of a contract shared from the next one on.
pub fn put_contract(db: &Connection, name: &str, with: &[Share], today: Date) -> Result {
    let contract = must_pay(db, name)?;
    let price = db.query_row("SELECT price FROM temp.seen_contract WHERE id = ?", [contract], |r| r.get(0))?;
    let weights = weights(db, with, price)?;
    let since = contracts::last_debit(db, contract)?.map_or(days_later(today, -1), |last| last.day);
    let sql = "INSERT INTO standing (contract_id, payer_id, since, seen)
               SELECT ?1, person_id, ?2, (SELECT coalesce(max(id), 0) FROM booking WHERE contract_id = ?1) FROM temp.me WHERE true
               ON CONFLICT DO UPDATE SET since = excluded.since, seen = excluded.seen RETURNING id";
    let standing: i64 = db.query_row(sql, params![contract, since], |r| r.get(0))?;
    db.execute("DELETE FROM standing_portion WHERE standing_id = ?", [standing])?;
    for (person, weight) in weights {
        db.execute("INSERT INTO standing_portion VALUES (?, ?, ?)", params![standing, person, weight])?;
    }
    Ok(())
}

pub fn remove_contract(db: &Connection, name: &str) -> Result {
    let contract = must_pay(db, name)?;
    db.execute("DELETE FROM standing WHERE contract_id = ? AND payer_id = (SELECT person_id FROM temp.me)", [contract])?;
    Ok(())
}

/// One without a debit so far is paid by whoever has made it.
fn must_pay(db: &Connection, name: &str) -> Result<i64> {
    let contract = contracts::find(db, name)?;
    if let Some(last) = contracts::last_debit(db, contract)? {
        accounts::must_hold(db, last.account)?;
    }
    Ok(contract)
}

/// What others bear of the debits of a contract is up to whoever pays them.
pub fn must_not_be_split(db: &Connection, contract: i64) -> Result {
    let sql = "SELECT EXISTS (SELECT 1 FROM standing s JOIN standing_portion p ON p.standing_id = s.id
                              WHERE s.contract_id = ? AND s.payer_id <> (SELECT person_id FROM temp.me) AND p.person_id <> s.payer_id)";
    if db.query_row(sql, [contract], |r| r.get(0))? { Err(Error::HolderOnly) } else { Ok(()) }
}

/// The same for an expense they share, however it was divided and whatever came
/// back of it.
pub fn must_not_be_shared(db: &Connection, booking: Id) -> Result {
    let sql = "SELECT account_id FROM booking b WHERE id = ?1 AND EXISTS (
                   SELECT 1 FROM common c JOIN booking o ON o.id = c.booking_id WHERE o.id = b.id OR o.split_of = b.split_of
                       OR o.id = b.refund_of AND o.account_id IN temp.visible)";
    match db.query_row(sql, [booking], |r| r.get(0)).optional()? {
        Some(account) => accounts::must_hold(db, account),
        None => Ok(()),
    }
}

/// Keeps an expense they share on the accounts of whoever has paid it.
pub fn must_stay_with_payer(db: &Connection, booking: Id, to: Id) -> Result {
    let sql = "SELECT EXISTS (SELECT 1 FROM common c JOIN booking o ON o.id = c.booking_id JOIN booking b ON b.id = ?1
                              WHERE o.id = b.id OR o.split_of = b.split_of)";
    if db.query_row(sql, [booking], |r| r.get(0))? { accounts::must_hold(db, to) } else { Ok(()) }
}

/// How this person has the debits of a contract shared, at its current price.
pub fn of_contract(db: &Connection, contract: i64, price: i64) -> Result<Option<Vec<Portion>>> {
    let mut read = db.prepare_cached(
        "SELECT p.person_id, p.weight, s.payer_id FROM standing s JOIN standing_portion p ON p.standing_id = s.id
         WHERE s.contract_id = ? AND s.payer_id = (SELECT person_id FROM temp.me) ORDER BY p.person_id",
    )?;
    let list = read.query_map([contract], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(Id, i64, Id)>>>()?;
    if list.iter().all(|(person, _, payer)| person == payer) {
        return Ok(None);
    }
    let weights: Vec<i64> = list.iter().map(|p| p.1).collect();
    Ok(Some(list.iter().zip(split(price, &weights, contract)).map(|(p, amount)| Portion { person: p.0, amount }).collect()))
}

/// Shares the new debits of the contracts that are shared, once whoever pays them
/// has entered them. What others enter on that account would make people owe for it.
pub fn share_debits(db: &Connection, today: Date) -> Result {
    let mut read = db.prepare_cached(&format!(
        "SELECT s.id, b.id, {LEFT} FROM standing s JOIN booking b ON b.contract_id = s.contract_id AND b.id > s.seen AND b.day > s.since
             JOIN account a ON a.id = b.account_id AND a.holder = s.payer_id
         WHERE {SPENT} AND {NAMER} = s.payer_id AND NOT EXISTS (SELECT 1 FROM common WHERE booking_id = b.id)
           AND EXISTS (SELECT 1 FROM standing_portion WHERE standing_id = s.id AND person_id <> s.payer_id)"
    ))?;
    let new = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(i64, Id, i64)>>>()?;
    for (standing, booking, left) in new {
        db.execute("INSERT INTO common (booking_id, added) VALUES (?, ?)", params![booking, today])?;
        let common = Id(db.last_insert_rowid());
        let sql = "INSERT INTO portion (common_id, person_id, weight, amount) SELECT ?, person_id, weight, 0 FROM standing_portion WHERE standing_id = ?";
        db.execute(sql, params![common, standing])?;
        spread(db, common, booking, left)?;
    }
    let seen = format!("SELECT max(b.id) FROM booking b WHERE b.contract_id = standing.contract_id AND {NAMER} = standing.payer_id");
    db.execute(&format!("UPDATE standing SET seen = max(seen, coalesce(({seen}), 0))"), [])?;
    Ok(())
}

/// Keeps the split when two contracts become one.
pub fn united(db: &Connection, stays: i64, goes: i64) -> Result {
    db.execute("UPDATE OR IGNORE standing SET contract_id = ? WHERE contract_id = ?", [stays, goes])?;
    Ok(())
}

/// Gives everybody their part of what an expense comes to.
fn spread(db: &Connection, common: Id, booking: Id, left: i64) -> Result {
    let mut read = db.prepare("SELECT id, weight FROM portion WHERE common_id = ? ORDER BY id")?;
    let portions = read.query_map([common], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(Id, i64)>>>()?;
    let weights: Vec<i64> = portions.iter().map(|p| p.1).collect();
    for ((portion, _), amount) in portions.iter().zip(split(left, &weights, booking.0)) {
        db.execute("UPDATE portion SET amount = ? WHERE id = ?", params![amount, portion])?;
    }
    touch(db, booking)
}

/// The booking counts differently for whoever sees it.
fn touch(db: &Connection, booking: Id) -> Result {
    db.execute("UPDATE booking SET rev = (SELECT rev FROM clock) WHERE id = ?", [booking])?;
    Ok(())
}

/// Splits those expenses anew whose booking comes to something else by now.
pub fn follow(db: &Connection) -> Result {
    let mut read = db.prepare(&format!(
        "SELECT c.id, b.id, {LEFT} AS left FROM common c JOIN booking b ON b.id = c.booking_id
         WHERE left <> (SELECT sum(amount) FROM portion WHERE common_id = c.id)"
    ))?;
    let changed = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(Id, Id, i64)>>>()?;
    for (common, booking, left) in changed {
        spread(db, common, booking, left)?;
    }
    Ok(())
}

pub fn remove(db: &Connection, booking: Id) -> Result {
    must_have_paid(db, booking)?;
    db.execute("DELETE FROM common WHERE booking_id = ?", [booking])?;
    touch(db, booking)
}

/// Lets what hangs on a booking go on with another one that takes its place.
pub fn replaced(db: &Connection, booking: Id, by: Id) -> Result {
    for table in ["common", "settlement"] {
        db.execute(&format!("UPDATE OR IGNORE {table} SET booking_id = ? WHERE booking_id = ?"), [by, booking])?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Given {
    from: Id,
    to: Id,
    amount: i64,
    /// The booking the money came with.
    booking: Option<Id>,
}

/// Writes down that money has moved, up to what is still open between the two.
pub fn settle(db: &Connection, who: &Who, given: &Given, today: Date) -> Result<Id> {
    if ![given.from.0, given.to.0].contains(&who.person) {
        return Err(Error::NotFound);
    }
    if given.amount <= 0 {
        return Err(Error::Invalid("amount_missing"));
    }
    let open = transfers(&balances(db)?).into_iter().find(|t| t.from == given.from && t.to == given.to).ok_or(Error::Invalid("settled_already"))?;
    if given.amount > open.amount {
        return Err(Error::Invalid("settle_too_much"));
    }
    db.execute("INSERT INTO settlement (from_id, to_id, amount, day) VALUES (?, ?, ?, ?)", params![given.from, given.to, given.amount, today])?;
    let id = Id(db.last_insert_rowid());
    if let Some(booking) = given.booking {
        settled_with(db, who, id, booking)?;
        db.execute("UPDATE settlement SET day = b.day FROM booking b WHERE settlement.id = ? AND b.id = settlement.booking_id", [id])?;
    }
    Ok(id)
}

/// Ties money that arrived to what it settled, so that it is no income.
pub fn settled_with(db: &Connection, who: &Who, id: Id, booking: Id) -> Result {
    let taken: bool = db.query_row("SELECT booking_id IS NOT NULL FROM settlement WHERE id = ? AND to_id = ?", params![id, who.person], |r| r.get(0))?;
    if taken {
        return Err(Error::Invalid("settled_already"));
    }
    bookings::must_see(db, booking)?;
    let sql = "SELECT b.amount > 0 AND b.route_from IS NULL AND b.refund_of IS NULL AND NOT b.fix AND a.holder = ?2
                      AND NOT EXISTS (SELECT 1 FROM settlement WHERE booking_id = b.id)
               FROM booking b JOIN account a ON a.id = b.account_id WHERE b.id = ?1";
    if !db.query_row(sql, params![booking, who.person], |r| r.get(0))? {
        return Err(Error::Invalid("payment_unfit"));
    }
    db.execute(
        "UPDATE settlement SET (booking_id, was_category_id, was_aside) = (SELECT id, category_id, aside FROM booking WHERE id = ?1) WHERE id = ?2",
        [booking, id],
    )?;
    db.execute("UPDATE booking SET aside = 1, category_id = coalesce(?, category_id) WHERE id = ?", params![places::fixed(db, "move")?, booking])?;
    Ok(())
}

/// Takes a settlement back and lets its booking count as it did, unless somebody
/// has said since where it belongs.
pub fn unsettle(db: &Connection, who: &Who, id: Id) -> Result {
    db.query_row("SELECT 1 FROM settlement WHERE id = ? AND ? IN (from_id, to_id)", params![id, who.person], |_| Ok(()))?;
    db.execute(
        "UPDATE booking SET aside = booking.aside AND s.was_aside, category_id = s.was_category_id FROM settlement s
         WHERE s.id = ?1 AND booking.id = s.booking_id AND booking.category_id IS coalesce(?2, s.was_category_id)",
        params![id, places::fixed(db, "move")?],
    )?;
    db.execute("DELETE FROM settlement WHERE id = ?", [id])?;
    Ok(())
}

/// Ends the open sums of somebody who goes. The others are owed by each other
/// what they were before.
pub fn leave(db: &Connection, person: Id) -> Result {
    let mut kept = balances(db)?;
    for t in transfers(&kept).iter().filter(|t| [t.from, t.to].contains(&person)) {
        *kept.entry(t.from).or_default() += t.amount;
        *kept.entry(t.to).or_default() -= t.amount;
    }
    db.execute("DELETE FROM common WHERE booking_id IN (SELECT id FROM booking WHERE account_id IN (SELECT id FROM account WHERE holder = ?))", [person])?;
    db.execute("DELETE FROM settlement WHERE ? IN (from_id, to_id)", [person])?;
    db.execute("DELETE FROM carried WHERE person_id = ?", [person])?;
    db.execute("UPDATE portion SET person_id = NULL WHERE person_id = ?", [person])?;
    carry(db, kept)
}

/// Lets the expenses of an account go without changing what anybody owes.
pub fn let_go(db: &Connection, account: Id) -> Result {
    let kept = balances(db)?;
    db.execute("DELETE FROM common WHERE booking_id IN (SELECT id FROM booking WHERE account_id = ?)", [account])?;
    carry(db, kept)
}

/// Makes up for what has just been deleted.
fn carry(db: &Connection, kept: BTreeMap<Id, i64>) -> Result {
    let now = balances(db)?;
    for id in kept.keys().chain(now.keys()).copied().collect::<BTreeSet<_>>() {
        let off = kept.get(&id).unwrap_or(&0) - now.get(&id).unwrap_or(&0);
        if off != 0 {
            let sql = "INSERT INTO carried VALUES (?, ?) ON CONFLICT (person_id) DO UPDATE SET amount = amount + excluded.amount";
            db.execute(sql, params![id, off])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look random and are the same in every run.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, end: u64) -> i64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) % end) as i64
        }
    }

    #[test]
    fn a_split_adds_up_and_is_even_to_the_cent() {
        let mut dice = Dice(7);
        for _ in 0..5000 {
            let (amount, people, turn) = (dice.below(1_000_000), dice.below(8) as usize + 1, dice.below(100));
            let parts = split(amount, &vec![1; people], turn);
            assert_eq!(parts.iter().sum::<i64>(), amount);
            assert!(parts.iter().max().unwrap() - parts.iter().min().unwrap() <= 1, "{parts:?}");
            assert_eq!(parts, split(amount, &vec![1; people], turn));
        }
    }

    #[test]
    fn a_split_by_weight_adds_up_and_stays_within_a_cent() {
        let mut dice = Dice(11);
        for _ in 0..5000 {
            let amount = dice.below(10_000_000);
            let weights: Vec<i64> = (0..=dice.below(7)).map(|_| dice.below(100_000) + 1).collect();
            let parts = split(amount, &weights, dice.below(100));
            assert_eq!(parts.iter().sum::<i64>(), amount);
            let whole: i64 = weights.iter().sum();
            for (part, weight) in parts.iter().zip(&weights) {
                assert!((*part as f64 - amount as f64 * *weight as f64 / whole as f64).abs() < 1.0);
            }
        }
        assert_eq!(split(10_000_000_000_000, &[10_000_000_000_000, 1], 0), [9_999_999_999_999, 1]);
    }

    #[test]
    fn the_odd_cents_fall_to_somebody_else_each_time() {
        assert_eq!([0, 1, 2, 3].map(|turn| split(100, &[1, 1, 1], turn)), [[34, 33, 33], [33, 34, 33], [33, 33, 34], [34, 33, 33]]);
        assert_eq!(split(200, &[1, 1, 1], 2), [67, 66, 67]);
        assert_eq!(split(60, &[2, 1], 0), [40, 20]);
    }

    #[test]
    fn transfers_make_everybody_even_with_fewer_of_them_than_people() {
        let mut dice = Dice(3);
        for _ in 0..5000 {
            let people = dice.below(9) + 2;
            let mut balances: Vec<(Id, i64)> = (1..people).map(|id| (Id(id), dice.below(200_001) - 100_000)).collect();
            balances.push((Id(people), -balances.iter().map(|b| b.1).sum::<i64>()));
            let list = transfers(&balances.iter().copied().collect());
            assert!(list.len() < people as usize);
            let mut left: BTreeMap<Id, i64> = balances.into_iter().collect();
            for t in list {
                assert!(t.amount > 0 && t.from != t.to);
                *left.get_mut(&t.from).unwrap() += t.amount;
                *left.get_mut(&t.to).unwrap() -= t.amount;
            }
            assert!(left.values().all(|sum| *sum == 0), "{left:?}");
        }
    }

    #[test]
    fn the_largest_debtor_pays_the_largest_creditor() {
        let balances = BTreeMap::from([(Id(1), 5000), (Id(2), -2000), (Id(3), -4000), (Id(4), 1000)]);
        let list: Vec<_> = transfers(&balances).iter().map(|t| (t.from.0, t.to.0, t.amount)).collect();
        assert_eq!(list, [(3, 1, 4000), (2, 1, 1000), (2, 4, 1000)]);
        assert!(transfers(&BTreeMap::new()).is_empty());
    }
}
