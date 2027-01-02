//! Takes over what a bank or a statement file delivers.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::accounts::set_balance;
use crate::app::as_person;
use crate::bookings::NAMER;
use crate::calendar::days_later;
use crate::error::Result;
use crate::ids::Id;
use crate::payee::Payee;
use crate::sorting::Sorter;
use crate::{bookings, contracts, goals, limits, loans, places, projects, shares};

/// Days between a payment and the bank having it.
const LATE: i32 = 4;

/// How many days before a new account was typed in a closing balance may be and
/// still count more, since people often type a round figure.
const FRESH: i32 = 14;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Entry {
    pub day: Date,
    pub payee: String,
    pub purpose: String,
    pub iban: Option<String>,
    pub amount: i64,
    /// The amount in the currency of the account, where that is not the main one.
    pub raw: Option<i64>,
    /// What `raw` is counted in.
    pub currency: Option<String>,
    pub reference: Option<String>,
    /// Nobody is named on the other side, and `payee` is the bank's own text.
    pub nameless: bool,
}

#[derive(Debug, Default)]
pub struct Statement {
    pub iban: Option<String>,
    /// What the file calls the account where it has no number for it.
    pub title: Option<String>,
    /// Three letters, None where the file does not say.
    pub currency: Option<String>,
    pub entries: Vec<Entry>,
    /// The balance at the end of a day.
    pub balance: Option<(Date, i64)>,
}

impl Statement {
    /// Leaves out what is from a year nobody can mean, as some write one for a day
    /// they do not know. Returns how many entries that were.
    pub fn drop_odd_days(&mut self) -> usize {
        let all = self.entries.len();
        self.entries.retain(|e| limits::day(e.day).is_ok());
        self.balance.take_if(|(day, _)| limits::day(*day).is_err());
        all - self.entries.len()
    }
}

pub enum Origin {
    /// The bank itself, whose balance is always the latest.
    Bank,
    File,
    /// Another app, which may call the payees differently than the bank.
    App(String),
}

#[derive(Serialize, Deserialize, Default)]
pub struct Taken {
    pub added: usize,
    pub known: usize,
    #[serde(skip)]
    pub fresh: Vec<Fresh>,
    /// What may add to a goal.
    #[serde(skip)]
    pub feeding: Vec<Id>,
}

/// An entry that became a booking or took over one entered by hand.
pub struct Fresh {
    pub entry: usize,
    pub booking: Id,
    /// The user had given it a category before.
    pub sorted: bool,
}

/// Adds what is new. Two statements may overlap and a file may repeat what the
/// bank has sent.
pub fn take(db: &Connection, account: Id, statement: &Statement, origin: &Origin) -> Result<Taken> {
    let before = goals::Before::of(db)?;
    let taken = enter(db, account, statement, origin)?;
    finish(db, &before, &taken)?;
    Ok(taken)
}

/// What is left to do after the last of several statements.
pub fn finish(db: &Connection, before: &goals::Before, taken: &Taken) -> Result {
    connect(db, &taken.fresh)?;
    before.grow(db, &taken.feeding)?;
    bookings::follow_purchases(db)
}

/// The same for one of several statements that belong together. Its bookings
/// are connected after the last one, and until then feed no goal.
pub fn enter(db: &Connection, account: Id, statement: &Statement, origin: &Origin) -> Result<Taken> {
    let sorter = Sorter::new(db)?;
    let standing = Standing::of(db, account)?;
    let purpose = |e: &Entry| limits::cut(&e.purpose, limits::LONGEST_PURPOSE).to_owned();
    let payees: Vec<Payee> = statement.entries.iter().map(|e| Payee::of(limits::cut(&e.payee, limits::LONGEST_PAYEE), &purpose(e))).collect();
    let source = if let Origin::App(name) = origin { Some(name) } else { None };
    let mut taken = Taken::default();
    let mut added = vec![];
    let mut renamed = vec![];
    for (i, met) in meet(db, account, &statement.entries, &payees, source.is_some())?.into_iter().enumerate() {
        let (entry, payee) = (&statement.entries[i], &payees[i]);
        let (booking, sorted) = match met {
            Met::Known => {
                taken.known += 1;
                continue;
            }
            Met::Takes(here) => {
                // One that had the name of a feed has had its turn.
                if !goals::is_feed(db, here.id)? {
                    taken.feeding.push(here.id);
                }
                db.execute(
                    "UPDATE booking SET own = 0, source = ?1, day = ?2, name = ?3, payee_key = ?4, purpose = ?5, iban = ?6, raw = ?7, currency = ?8, nameless = ?9,
                            bank_ref = ?10, category_id = coalesce(category_id, ?11), named_by = (SELECT person_id FROM temp.me),
                            named_at = (SELECT rev FROM clock)
                     WHERE id = ?12 OR split_of = ?12",
                    params![
                        source,
                        entry.day,
                        payee.name,
                        payee.key,
                        purpose(entry),
                        entry.iban,
                        entry.raw,
                        entry.currency,
                        entry.nameless,
                        entry.reference,
                        sorter.place(&payee.name, &entry.purpose, entry.amount, entry.nameless),
                        here.id
                    ],
                )?;
                renamed.push((here.id, here.namer, &payee.key));
                if !here.own {
                    taken.known += 1;
                    continue;
                }
                (here.id, here.sorted)
            }
            Met::Nobody => {
                db.execute(
                    "INSERT INTO booking (account_id, day, name, payee_key, purpose, iban, amount, raw, currency, nameless, category_id, bank_ref, source, named_by, named_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, (SELECT person_id FROM temp.me), (SELECT rev FROM clock))",
                    params![
                        account,
                        entry.day,
                        payee.name,
                        payee.key,
                        purpose(entry),
                        entry.iban,
                        entry.amount,
                        entry.raw,
                        entry.currency,
                        entry.nameless,
                        sorter.place(&payee.name, &entry.purpose, entry.amount, entry.nameless),
                        entry.reference,
                        source
                    ],
                )?;
                added.push((entry.day, entry.amount));
                let id = Id(db.last_insert_rowid());
                taken.feeding.push(id);
                (id, false)
            }
        };
        taken.fresh.push(Fresh { entry: i, booking, sorted });
        taken.added += 1;
    }
    for (booking, namer, key) in renamed {
        if !contracts::may_follow(db, booking, namer)? {
            continue;
        }
        // The bank may call the other side of a contract differently, unless it
        // already sends bookings under the name the contract has.
        db.execute(
            "UPDATE contract SET payee_key = ?1 WHERE id = (SELECT contract_id FROM booking WHERE id = ?2)
             AND NOT EXISTS (SELECT 1 FROM booking WHERE payee_key = contract.payee_key AND NOT own AND (source IS NULL OR source = ?3))",
            params![key, booking, source],
        )?;
    }
    let explained = explain(db, account, &added)?;
    match statement.balance {
        Some((day, balance)) if matches!(origin, Origin::Bank) || standing.closed.is_none_or(|closed| day >= closed) => set_balance(db, account, balance, day)?,
        _ => {
            let counted: i64 = added.iter().filter(|(day, _)| standing.counted.is_some_and(|counted| *day <= counted)).map(|(_, amount)| amount).sum();
            db.execute("UPDATE account SET opening = opening - ? WHERE id = ?", params![counted - explained, account])?;
        }
    }
    Ok(taken)
}

/// Ties the new bookings to the other accounts and to what they were paid for.
/// This goes through everything that is there, so it runs once for all of them.
pub fn connect<'a>(db: &Connection, fresh: impl IntoIterator<Item = &'a Fresh>) -> Result {
    tie_transfers(db)?;
    contracts::link(db)?;
    loans::meet_debits(db)?;
    shares::tie(db)?;
    for fresh in fresh {
        if !fresh.sorted {
            let sql = "UPDATE booking SET category_id = c.category_id FROM contract c
                       WHERE booking.id = ? AND c.id = booking.contract_id AND c.category_id IS NOT NULL AND booking.route_from IS NULL";
            db.execute(sql, [fresh.booking])?;
        }
        projects::gather(db, fresh.booking)?;
    }
    Ok(())
}

/// Gives a category to the bookings without one, each by what the holder of its
/// account sees.
pub fn sort(db: &Connection) -> Result {
    let mut read = db.prepare("SELECT DISTINCT holder FROM account")?;
    for holder in read.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()? {
        as_person(db, holder, || sort_own(db))?;
    }
    db.execute("UPDATE booking SET category_id = ? WHERE category_id IS NULL AND route_from IS NOT NULL", [places::fixed(db, "move")?])?;
    Ok(())
}

fn sort_own(db: &Connection) -> Result {
    let sorter = Sorter::new(db)?;
    let mut read = db.prepare(
        "SELECT id, name, purpose, amount, nameless FROM booking
         WHERE category_id IS NULL AND route_from IS NULL AND NOT fix AND account_id IN (SELECT id FROM account WHERE holder = (SELECT person_id FROM temp.me))",
    )?;
    let loose = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
    for (id, name, purpose, amount, nameless) in loose.collect::<rusqlite::Result<Vec<(Id, String, String, i64, bool)>>>()? {
        if let Some(place) = sorter.place(&name, &purpose, amount, nameless) {
            db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![place, id])?;
        }
    }
    Ok(())
}

/// Sorts the older bookings of a share that has just turned up, except those
/// that somebody has put elsewhere.
pub fn sort_trades(db: &Connection, before: &Sorter) -> Result {
    let sorter = Sorter::new(db)?;
    let mut read = db.prepare(
        "SELECT id, name, purpose, amount, nameless, category_id FROM temp.seen_booking
         WHERE contract_id IS NULL AND route_from IS NULL AND refund_of IS NULL AND NOT fix
           AND EXISTS (SELECT 1 FROM share WHERE person_id = (SELECT person_id FROM temp.me) AND instr(upper(name || ' ' || purpose), isin))",
    )?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let (name, purpose, amount, nameless): (String, String, i64, bool) = (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        let category: Option<i64> = r.get(5)?;
        if category.is_none() || category == before.place(&name, &purpose, amount, nameless) {
            db.execute("UPDATE booking SET category_id = ? WHERE id = ?", params![sorter.place(&name, &purpose, amount, nameless), r.get::<_, Id>(0)?])?;
        }
    }
    Ok(())
}

/// How far the balance of an account is known.
struct Standing {
    /// A closing balance from before this day is out of date.
    closed: Option<Date>,
    /// What turns up from this day or before it is in the balance already.
    counted: Option<Date>,
}

impl Standing {
    fn of(db: &Connection, account: Id) -> Result<Standing> {
        let sql = "SELECT typed_day, stated_day, (SELECT max(day) FROM booking WHERE account_id = a.id AND NOT own),
                          (SELECT max(day) FROM booking WHERE account_id = a.id)
                   FROM account a WHERE id = ?";
        let [typed, stated, booked, newest]: [Option<Date>; 4] = db.query_row(sql, [account], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]))?;
        Ok(Standing {
            closed: stated.or(typed.map(|day| days_later(day, -FRESH))).max(booked).or(newest),
            // The last day of a statement may go on after it was saved.
            counted: stated.or(typed).max(booked.map(|day| days_later(day, -1))).or(newest),
        })
    }
}

/// A correction stands for bookings that were missing, so it shrinks by those
/// that turn up. Returns by how much.
fn explain(db: &Connection, account: Id, added: &[(Date, i64)]) -> Result<i64> {
    let mut read = db.prepare("SELECT id, day, amount FROM booking WHERE account_id = ? AND fix ORDER BY day, id")?;
    let corrections = read.query_map([account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(Id, Date, i64)>>>()?;
    let mut added = added.to_vec();
    added.sort_unstable();
    let mut added = added.into_iter().peekable();
    let (mut sum, mut explained) = (0, 0);
    for (id, day, off) in corrections {
        while let Some((_, amount)) = added.next_if(|e| e.0 <= day) {
            sum += amount;
        }
        let left = sum - explained;
        let part = if off < 0 { left.clamp(off, 0) } else { left.clamp(0, off) };
        if part == off {
            db.execute("DELETE FROM booking WHERE id = ?", [id])?;
        } else if part != 0 {
            db.execute("UPDATE booking SET amount = amount - ? WHERE id = ?", params![part, id])?;
        }
        explained += part;
    }
    Ok(explained)
}

/// What an entry of a statement met here.
enum Met {
    Nobody,
    Known,
    /// The same payment from another app or entered by hand, which the entry
    /// says more about.
    Takes(Here),
}

struct Here {
    id: Id,
    day: Date,
    amount: i64,
    key: String,
    reference: Option<String>,
    nameless: bool,
    own: bool,
    from_app: bool,
    sorted: bool,
    namer: Id,
}

/// Bookings that no entry has met yet, in the order of their days, found by
/// something they have in common with an entry.
struct Waiting<K>(HashMap<K, VecDeque<usize>>);

impl<K: Hash + Eq> Waiting<K> {
    fn by(list: &[Option<Here>], key: impl Fn(&Here) -> Option<K>) -> Waiting<K> {
        let mut waiting: HashMap<K, VecDeque<usize>> = HashMap::new();
        for (at, here) in list.iter().enumerate() {
            if let Some(key) = here.as_ref().and_then(&key) {
                waiting.entry(key).or_default().push_back(at);
            }
        }
        Waiting(waiting)
    }

    fn next(&mut self, list: &mut [Option<Here>], key: &K) -> Option<Here> {
        let waiting = self.0.get_mut(key)?;
        while let Some(at) = waiting.pop_front() {
            if let Some(here) = list[at].take() {
                return Some(here);
            }
        }
        None
    }
}

/// Finds the booking behind every entry. A reference tells bookings apart, but
/// not every format has one and not every bank keeps it, so what looks alike is
/// also held against each other, and every booking stands for one entry only.
/// The nearest pairs come first, whatever the order of the statement is.
fn meet(db: &Connection, account: Id, entries: &[Entry], payees: &[Payee], app: bool) -> Result<Vec<Met>> {
    let mut met: Vec<Met> = entries.iter().map(|_| Met::Nobody).collect();
    let (own, alike): (Vec<Here>, Vec<Here>) = around(db, account, entries)?.into_iter().partition(|h| h.own);
    let (mut own, mut alike): (Vec<_>, Vec<_>) = (own.into_iter().map(Some).collect(), alike.into_iter().map(Some).collect());
    let spot = |entry: &Entry| (entry.day, entry.raw.unwrap_or(entry.amount));

    let mut read = db.prepare("SELECT EXISTS (SELECT 1 FROM booking WHERE account_id = ? AND bank_ref = ?)")?;
    let mut referenced = Waiting::by(&alike, |h| Some((h.day, h.amount, h.reference.clone()?)));
    let mut known: HashMap<&str, bool> = HashMap::new();
    for (entry, met) in entries.iter().zip(&mut met) {
        let Some(reference) = &entry.reference else { continue };
        let is_known = match known.get(reference.as_str()) {
            Some(is_known) => *is_known,
            None => {
                let is_known = read.query_row(params![account, reference], |r| r.get(0))?;
                known.insert(reference, is_known);
                is_known
            }
        };
        if is_known {
            *met = Met::Known;
            let (day, amount) = spot(entry);
            referenced.next(&mut alike, &(day, amount, reference.clone()));
        }
    }

    let meets = |here: Here| if here.from_app && !app { Met::Takes(here) } else { Met::Known };
    // Every format puts the bank's own text together in its own way, so no key
    // of a payee stands for it.
    let mut nameless = Waiting::by(&alike, |h| h.nameless.then_some((h.day, h.amount)));
    let mut same_payee = Waiting::by(&alike, |h| Some((h.day, h.amount, h.key.clone())));
    for ((entry, payee), met) in entries.iter().zip(payees).zip(&mut met).filter(|(_, met)| matches!(met, Met::Nobody)) {
        let (day, amount) = spot(entry);
        let here = if entry.nameless { nameless.next(&mut alike, &(day, amount)) } else { same_payee.next(&mut alike, &(day, amount, payee.key.clone())) };
        if let Some(here) = here {
            *met = meets(here);
        }
    }
    let mut from_apps = Waiting::by(&alike, |h| (app || h.from_app).then_some((h.day, h.amount)));
    for (entry, met) in entries.iter().zip(&mut met).filter(|(_, met)| matches!(met, Met::Nobody)) {
        if let Some(here) = from_apps.next(&mut alike, &spot(entry)) {
            *met = meets(here);
        }
    }

    for same_payee in [true, false] {
        let named = |key: &str| if same_payee { key.to_owned() } else { String::new() };
        let mut waiting = Waiting::by(&own, |h| Some((h.day, h.amount, named(&h.key))));
        for apart in 0..=LATE {
            for ((entry, payee), met) in entries.iter().zip(payees).zip(&mut met).filter(|(_, met)| matches!(met, Met::Nobody)) {
                let mut on = |days| waiting.next(&mut own, &(days_later(entry.day, days), entry.amount, named(&payee.key)));
                if let Some(here) = on(-apart).or_else(|| on(apart)) {
                    *met = Met::Takes(here);
                }
            }
        }
    }
    Ok(met)
}

/// The bookings from the time of these entries. One that was divided counts
/// with its whole sum.
fn around(db: &Connection, account: Id, entries: &[Entry]) -> Result<Vec<Here>> {
    let days = || entries.iter().map(|e| e.day);
    let (Some(first), Some(last)) = (days().min(), days().max()) else { return Ok(vec![]) };
    let mut read = db.prepare(&format!(
        "SELECT id, day, coalesce(raw, split_sum, amount), payee_key, bank_ref, nameless, own, source IS NOT NULL, category_id IS NOT NULL, {NAMER} FROM booking b
         WHERE account_id = ? AND day BETWEEN ? AND ? AND NOT fix AND (split_of IS NULL OR split_of = id) ORDER BY day, id",
    ))?;
    let list = read.query_map(params![account, days_later(first, -LATE), days_later(last, LATE)], |r| {
        Ok(Here {
            id: r.get(0)?,
            day: r.get(1)?,
            amount: r.get(2)?,
            key: r.get(3)?,
            reference: r.get(4)?,
            nameless: r.get(5)?,
            own: r.get(6)?,
            from_app: r.get(7)?,
            sorted: r.get(8)?,
            namer: r.get(9)?,
        })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

/// Money between two accounts known here is no spending. The second account
/// may have come later, so this looks at the older bookings as well. Everybody
/// only ties what they see, or a guess would tell them about the rest, and
/// whoever holds the one account has to see the other. Anybody can share an
/// account under any IBAN, so between two people both have to see the account of
/// the other, unless a goal is already fed that way or whoever holds the account
/// has said what such payments are. Two people can both have the account they
/// share, and then their own goes first.
fn tie_transfers(db: &Connection) -> Result {
    // The other account is looked up once for all bookings of an account that
    // name the same number, as many can have that number.
    db.execute(
        "WITH named AS MATERIALIZED (
             SELECT DISTINCT account_id, iban FROM temp.seen_booking WHERE route_from IS NULL AND iban IN (SELECT iban FROM account WHERE id IN temp.visible)),
         met AS MATERIALIZED (
             SELECT a.id, n.iban, o.id AS other, row_number() OVER (PARTITION BY a.id, n.iban ORDER BY o.holder <> a.holder, o.id) AS nth
             FROM named n JOIN account a ON a.id = n.account_id JOIN account o ON o.iban = n.iban AND o.id <> a.id
                  LEFT JOIN crossing c ON c.account_id = a.id AND c.other_id = o.id
             WHERE o.id IN temp.visible AND o.id IN (SELECT account_id FROM temp.reach WHERE person_id = a.holder)
               AND coalesce(c.moves, a.id IN (SELECT account_id FROM temp.reach WHERE person_id = o.holder)
                                     OR EXISTS (SELECT 1 FROM feed WHERE key LIKE '%|' || a.id || '>' || o.id)))
         UPDATE booking SET aside = 1, category_id = coalesce(?, category_id),
                route_from = iif(amount < 0, account_id, met.other), route_to = iif(amount < 0, met.other, account_id)
         FROM met WHERE met.id = booking.account_id AND met.iban = booking.iban AND met.nth = 1 AND booking.route_from IS NULL",
        [places::fixed(db, "move")?],
    )?;
    Ok(())
}
