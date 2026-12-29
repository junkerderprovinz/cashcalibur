use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::bookings::NAMER;
use crate::calendar::{days_later, month, months_later};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::payee::Payee;
use crate::places::Place;
use crate::{contracts, limits, people, pot, recurring};

/// How many loans one person can have.
const MOST: i64 = 100;

/// `rate` is the interest of a year in percent, `pay` the first monthly
/// payment, `from` its month. What is left follows from these.
#[derive(Serialize, Deserialize)]
pub struct Loan {
    id: Option<Id>,
    name: String,
    art: String,
    sum: i64,
    rate: f64,
    pay: i64,
    from: String,
    extras: Vec<Extra>,
    /// What the user can tie it to, for as long as none of its debits is known.
    #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
    debits: Option<Vec<Offer>>,
    /// Only whoever made its contract may change it.
    #[serde(skip_serializing_if = "contracts::is_false", skip_deserializing)]
    theirs: bool,
}

#[derive(Serialize, Deserialize)]
struct Extra {
    day: String,
    amount: i64,
    mode: String,
}

/// What a loan comes to at present, which the client works out. A loan that is
/// paid off has none.
#[derive(Deserialize)]
pub struct Now {
    pay: i64,
    end: String,
}

/// A payee that takes about as much as the rate of a loan every month.
#[derive(Clone, Serialize)]
struct Offer {
    name: String,
    amount: i64,
    /// The day of the latest debit.
    day: Date,
    #[serde(flatten)]
    place: Option<Place>,
    #[serde(skip)]
    account: Id,
    #[serde(skip)]
    known: Known,
}

/// What ties a debit to a loan.
#[derive(Clone)]
struct Known {
    contract: Option<i64>,
    payee_key: String,
    category: Option<i64>,
}

#[derive(Deserialize)]
pub struct Pick {
    name: String,
    amount: i64,
}

const SEEN: &str = "SELECT l.* FROM loan l, temp.me WHERE l.made_by = me.person_id OR l.contract_id IN (SELECT id FROM temp.seen_contract)";

/// The contract of a loan, unless it is on an account this person does not see
/// any more.
const CONTRACT: &str = "(SELECT id FROM temp.seen_contract WHERE id = contract_id)";

pub fn list(db: &Connection) -> Result<Vec<Loan>> {
    let mut read = db.prepare(&format!(
        "SELECT l.id, iif(k.alias IS NULL, l.name, k.shown), l.art, l.sum, l.rate, l.pay, l.since, l.extras,
                EXISTS (SELECT 1 FROM temp.seen_contract t WHERE t.id = l.contract_id AND {})
         FROM ({SEEN}) l LEFT JOIN temp.seen_contract k ON k.id = l.contract_id ORDER BY l.id",
        people::makers_alone("contract")
    ))?;
    let mut rows = read.query([])?;
    let mut payments = None;
    let mut list = vec![];
    while let Some(r) = rows.next()? {
        let extras: String = r.get(7)?;
        list.push(Loan {
            id: r.get(0)?,
            name: r.get(1)?,
            art: r.get(2)?,
            sum: r.get(3)?,
            rate: r.get(4)?,
            pay: r.get(5)?,
            from: r.get(6)?,
            extras: serde_json::from_str(&extras)?,
            debits: offers(db, r.get(0)?, &mut payments)?,
            theirs: r.get(8)?,
        });
    }
    Ok(list)
}

fn must_see(db: &Connection, id: Id) -> Result {
    if db.query_row(&format!("SELECT ? IN (SELECT id FROM ({SEEN}))"), [id], |r| r.get(0))? { Ok(()) } else { Err(Error::NotFound) }
}

/// Saves a loan and keeps the contract that pays it in step.
pub fn put(db: &Connection, loan: Loan, now: Option<Now>, debit: Option<Pick>) -> Result<Id> {
    let name = limits::name(&loan.name)?;
    limits::month(&loan.from)?;
    now.as_ref().map_or(Ok(()), |now| limits::end(&now.end))?;
    loan.extras.iter().try_for_each(|extra| limits::written_day(&extra.day))?;
    let id = match loan.id {
        Some(id) => {
            must_see(db, id)?;
            id
        }
        None => {
            if db.query_row("SELECT count(*) >= ? FROM loan WHERE made_by = (SELECT person_id FROM temp.me)", [MOST], |r| r.get(0))? {
                return Err(Error::Invalid("too_many"));
            }
            db.execute("INSERT INTO loan (name, art, sum, rate, pay, since, made_by) VALUES ('', '', 0, 0, 0, '', (SELECT person_id FROM temp.me))", [])?;
            Id(db.last_insert_rowid())
        }
    };
    let debit = match debit {
        Some(d) => Some(offers(db, id, &mut None)?.into_iter().flatten().find(|o| o.name == d.name && o.amount == d.amount).ok_or(Error::NotFound)?),
        None => None,
    };
    let contract: Option<i64> = db.query_row(&format!("SELECT {CONTRACT} FROM loan WHERE id = ?"), [id], |r| r.get(0))?;
    let contract = match now {
        Some(now) => Some(pays(db, contract, name, &loan.from, &now)?),
        None => {
            drop_contract(db, contract)?;
            None
        }
    };
    db.execute(
        "UPDATE loan SET contract_id = ?, name = ?, art = ?, sum = ?, rate = ?, pay = ?, since = ?, extras = ? WHERE id = ?",
        params![contract, name, loan.art, loan.sum, loan.rate, loan.pay, loan.from, serde_json::to_string(&loan.extras)?, id],
    )?;
    let mine = "SELECT made_by IS (SELECT person_id FROM temp.me) FROM contract WHERE id = ?";
    // One that somebody else has made goes on with the payee they know it by.
    if let Some((contract, debit)) = contract.zip(debit)
        && db.query_row(mine, [contract], |r| r.get(0))?
    {
        tie(db, contract, &debit.known)?;
        db.execute("UPDATE contract SET chosen_at = (SELECT rev FROM clock) WHERE id = ?", [contract])?;
    }
    contracts::link(db)?;
    meet_debits(db)?;
    Ok(id)
}

/// What this person pays regularly, read once for all of their loans.
struct Payments {
    newest: Date,
    /// By contracts that belong to no loan.
    known: Vec<Offer>,
    loose: BTreeMap<String, Vec<recurring::Seen>>,
}

impl Payments {
    fn of(db: &Connection) -> Result<Option<Payments>> {
        let Some(newest) = db.query_row("SELECT max(day) FROM temp.seen_booking", [], |r| r.get::<_, Option<Date>>(0))? else { return Ok(None) };
        let mut known = db.prepare(&format!(
            "SELECT t.shown, t.price, max(b.day), b.account_id, t.id, t.payee_key, t.category_id
             FROM temp.seen_contract t JOIN temp.seen_booking b ON b.contract_id = t.id AND b.payee_key = t.payee_key AND b.route_from IS NULL
             WHERE t.every = 1 AND t.until IS NULL AND t.id NOT IN (SELECT contract_id FROM loan WHERE contract_id IS NOT NULL) AND NOT {}
             GROUP BY t.id HAVING max(b.day) >= ?",
            people::makers_alone("contract")
        ))?;
        // One whose last payment is longer ago has stopped.
        let known = known.query_map([days_later(newest, -41)], |r| {
            Ok(Offer {
                name: r.get(0)?,
                amount: r.get(1)?,
                day: r.get(2)?,
                place: None,
                account: r.get(3)?,
                known: Known { contract: r.get(4)?, payee_key: r.get(5)?, category: r.get(6)? },
            })
        })?;
        Ok(Some(Payments { newest, known: known.collect::<rusqlite::Result<_>>()?, loose: recurring::loose(db, newest)? }))
    }
}

/// The debits a loan can be tied to, the nearest to its rate first. None once
/// it has one of its own.
fn offers(db: &Connection, loan: Id, payments: &mut Option<Payments>) -> Result<Option<Vec<Offer>>> {
    let sql = "SELECT coalesce(k.price, l.pay), l.since, k.made_by FROM loan l LEFT JOIN temp.seen_contract k ON k.id = l.contract_id
               WHERE l.id = ? AND NOT EXISTS (SELECT 1 FROM booking WHERE contract_id = l.contract_id)";
    let waiting: Option<(i64, String, Option<i64>)> = db.query_row(sql, [loan], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((price, from, maker)) = waiting else { return Ok(None) };
    if payments.is_none() {
        *payments = Payments::of(db)?;
    }
    let Some(Payments { newest, known, loose }) = payments else { return Ok(Some(vec![])) };
    let mut list: Vec<Offer> = known.iter().filter(|o| contracts::fits(-o.amount, price)).cloned().collect();
    list.extend(recurring::near(loose, price, *newest).into_iter().filter(|c| c.every == 1).map(|c| Offer {
        name: c.name,
        amount: c.amount,
        day: c.last,
        place: None,
        account: c.account,
        known: Known { contract: None, payee_key: c.key, category: c.category },
    }));
    // A contract is only tied to what whoever made it sees too.
    let mut hidden = db.prepare("SELECT ?2 NOT IN (SELECT account_id FROM temp.reach WHERE person_id = coalesce(?1, (SELECT person_id FROM temp.me)))")?;
    let mut offers = vec![];
    for mut offer in list {
        // A payment for the 1st can be booked a few days early.
        if month(months_later(offer.day, 1)) < from || hidden.query_row(params![maker, offer.account], |r| r.get(0))? {
            continue;
        }
        offer.place = offer.known.category.map(|c| Place::of(db, c)).transpose()?;
        offers.push(offer);
    }
    offers.sort_by_key(|o| (o.amount - price).abs());
    Ok(Some(offers))
}

fn tie(db: &Connection, contract: i64, debit: &Known) -> Result {
    drop_contract(db, debit.contract)?;
    db.execute("UPDATE contract SET payee_key = ?, category_id = coalesce(?, category_id) WHERE id = ?", params![debit.payee_key, debit.category, contract])?;
    Ok(())
}

fn pays(db: &Connection, contract: Option<i64>, name: &str, from: &str, now: &Now) -> Result<i64> {
    // The payments may be known as a contract already.
    let known = match contract {
        None => db.query_row("SELECT id FROM temp.seen_contract WHERE fold(shown) = fold(?)", [name], |r| r.get(0)).optional()?,
        known => known,
    };
    contracts::free(db, name, known)?;
    let id = match known {
        Some(id) => {
            contracts::must_be_open(db, id)?;
            contracts::rename(db, id, name)?;
            id
        }
        None => {
            let id = contracts::add(db, name, &Payee::of(name, "").key)?;
            db.execute("UPDATE contract SET category_id = (SELECT id FROM category WHERE art = 'kredit' AND parent_id IS NULL) WHERE id = ?", [id])?;
            id
        }
    };
    // While the rate is the same, what the bank really takes stands.
    if db.query_row("SELECT typed IS NOT ? FROM contract WHERE id = ?", params![now.pay, id], |r| r.get(0))? {
        pot::must_not_be_split(db, id)?;
        contracts::set_price(db, id, now.pay)?;
    }
    if db.query_row("SELECT until IS NOT ? FROM contract WHERE id = ?", params![now.end, id], |r| r.get(0))? {
        pot::must_not_be_split(db, id)?;
    }
    db.execute("UPDATE contract SET since = ?, until = ? WHERE id = ?", params![from, now.end, id])?;
    Ok(id)
}

/// A loan none of whose payments has turned up yet.
struct Waiting {
    contract: i64,
    from: String,
    pays: [i64; 2],
}

/// What a payee takes every month.
struct Debit {
    known: Known,
    amount: i64,
    /// The month after the first, since a payment for the 1st can be booked a
    /// few days early.
    second: String,
}

impl Waiting {
    fn fits(&self, debit: &Debit) -> bool {
        self.pays.contains(&debit.amount) && debit.second >= self.from
    }
}

/// Ties loans to their debits, which the bank books under a name of its own. A
/// loan only takes those of its exact rate, and only where nothing else fits.
pub fn meet_debits(db: &Connection) -> Result {
    let sql = "SELECT k.id, l.since, l.pay, k.amount FROM loan l JOIN temp.seen_contract k ON k.id = l.contract_id
               WHERE NOT EXISTS (SELECT 1 FROM booking WHERE contract_id = k.id)";
    let mut read = db.prepare(sql)?;
    let waiting = read.query_map([], |r| Ok(Waiting { contract: r.get(0)?, from: r.get(1)?, pays: [r.get(2)?, r.get(3)?] }))?;
    let waiting = waiting.collect::<rusqlite::Result<Vec<_>>>()?;
    if !waiting.is_empty() {
        let debits = debits(db)?;
        let sql = format!("SELECT EXISTS (SELECT 1 FROM temp.seen_booking b, contract c WHERE b.payee_key = ? AND c.id = ? AND {NAMER} = c.made_by)");
        let mut own = db.prepare(&sql)?;
        for loan in &waiting {
            let fits: Vec<&Debit> = debits.iter().filter(|d| loan.fits(d)).collect();
            let [debit] = fits[..] else { continue };
            if waiting.iter().filter(|l| l.fits(debit)).count() > 1 {
                continue;
            }
            // Anybody can enter a debit on an account they share.
            if !own.query_row(params![debit.known.payee_key, loan.contract], |r| r.get(0))?
                || debit.known.contract.is_some_and(|c| contracts::may_go(db, c).is_err())
            {
                continue;
            }
            tie(db, loan.contract, &debit.known)?;
        }
        contracts::link(db)?;
    }
    // Nobody is asked for the day of a loan, so it is the usual one of its debits.
    db.execute(
        "UPDATE contract SET day = d.day
         FROM (SELECT contract_id, CAST(substr(day, 9, 2) AS INTEGER) AS day,
                      row_number() OVER (PARTITION BY contract_id ORDER BY substr(day, 9, 2)) AS nth, count(*) OVER (PARTITION BY contract_id) AS total
               FROM temp.seen_booking WHERE contract_id IN (SELECT contract_id FROM loan)) d
         WHERE contract.id = d.contract_id AND d.nth = d.total / 2 + 1",
        [],
    )?;
    Ok(())
}

/// The monthly payees that belong to no loan, known as a contract or not.
fn debits(db: &Connection) -> Result<Vec<Debit>> {
    let mut read = db.prepare(
        "SELECT id, payee_key, category_id, amount, coalesce(strftime('%Y-%m', since || '-01', '+1 month'), '') FROM temp.seen_contract c
         WHERE every = 1 AND until IS NULL AND id NOT IN (SELECT contract_id FROM loan WHERE contract_id IS NOT NULL)
           AND EXISTS (SELECT 1 FROM booking WHERE contract_id = c.id)",
    )?;
    let known = read.query_map([], |r| {
        Ok(Debit { known: Known { contract: r.get(0)?, payee_key: r.get(1)?, category: r.get(2)? }, amount: r.get(3)?, second: r.get(4)? })
    })?;
    let mut list = known.collect::<rusqlite::Result<Vec<_>>>()?;
    if let Some(newest) = db.query_row("SELECT max(day) FROM temp.seen_booking", [], |r| r.get(0))? {
        let offered = recurring::regular(db, newest)?.into_iter().filter(|c| c.every == 1);
        list.extend(offered.map(|c| Debit {
            known: Known { contract: None, payee_key: c.key, category: c.category },
            amount: c.amount,
            second: month(months_later(c.since, 1)),
        }));
    }
    Ok(list)
}

fn drop_contract(db: &Connection, contract: Option<i64>) -> Result {
    contract.map_or(Ok(()), |id| contracts::delete(db, id))
}

pub fn remove(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    let contract = db.query_row(&format!("SELECT {CONTRACT} FROM loan WHERE id = ?"), [id], |r| r.get(0))?;
    db.execute("DELETE FROM loan WHERE id = ?", [id])?;
    drop_contract(db, contract)
}
