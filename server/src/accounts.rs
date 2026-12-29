use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::app::show_accounts;
use crate::calendar::{days_later, month, months_later};
use crate::contracts::is_false;
use crate::error::{Error, Result};
use crate::ids::{Id, given};
use crate::intake::{self, Origin, Statement};
use crate::{bookings, contracts, goals, limits, people, pot, rates, sorts};

/// More accounts than one file can sensibly hold.
pub const TOO_MANY: usize = 200;

/// How many days before the bank somebody may have entered a payment.
const EARLY: i32 = 4;

/// The kind of an account `a`, guessed where nobody has said it.
pub const KIND: &str = "coalesce(a.kind, CASE
    WHEN EXISTS (SELECT 1 FROM coin WHERE account_id = a.id) THEN 'krypto'
    WHEN EXISTS (SELECT 1 FROM holding WHERE account_id = a.id) THEN 'depot'
    ELSE coalesce(guessed_kind(a.name), iif(a.bank_name IS NOT NULL, 'giro', 'bar')) END)";

#[derive(Serialize)]
pub struct Account {
    id: Id,
    name: String,
    bank: Option<String>,
    /// Whether the bank still brings it. The name stays when it does not.
    connected: bool,
    balance: i64,
    /// What one unit of the other currencies in it was worth at the last fetch.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rates: BTreeMap<String, f64>,
    kind: String,
    /// What it is more exactly, where anything tells.
    #[serde(skip_serializing_if = "Option::is_none")]
    sort: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    coins: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    art: Option<String>,
    archived: bool,
    /// What others have put aside on it that is in no goal one sees.
    #[serde(skip_serializing_if = "Option::is_none")]
    meant: Option<i64>,
    holder: Id,
    /// Who else sees it, for whoever holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    shared: Option<Vec<Id>>,
    /// Who has been asked and has not answered so far, and who does not want to
    /// see it, also for whoever holds it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    asked: Vec<Id>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declined: Vec<Id>,
    /// Whoever holds it keeps the assistant away, for others who use it.
    #[serde(skip_serializing_if = "is_false")]
    withheld: bool,
}

pub fn list(db: &Connection) -> Result<Vec<Account>> {
    let mut coins = db.prepare("SELECT sign, amount FROM coin WHERE account_id = ? ORDER BY sign")?;
    let mut shared = db.prepare("SELECT person_id FROM sees WHERE account_id = ? ORDER BY person_id")?;
    let mut offered = db.prepare("SELECT person_id FROM offer WHERE account_id = ? AND declined = ? ORDER BY person_id")?;
    let mut read = db.prepare(&format!(
        "SELECT a.id, a.name, a.bank_name, a.opening + coalesce(sum(b.amount), 0), {KIND}, a.address, a.art, a.archived, a.bank_id IS NOT NULL, a.rates,
                a.holder, a.holder = (SELECT person_id FROM temp.me), a.sort,
                (SELECT nullif(sum(saved), 0) FROM goal WHERE account_id = a.id AND person_id <> (SELECT person_id FROM temp.me)),
                NOT (SELECT assisted FROM person WHERE id = a.holder) AND (SELECT assisted FROM person WHERE id = (SELECT person_id FROM temp.me))
                    AND EXISTS (SELECT 1 FROM setting WHERE key = 'ki' AND value ->> 'on')
         FROM account a LEFT JOIN booking b ON b.account_id = a.id
         WHERE a.id IN temp.visible GROUP BY a.id ORDER BY a.id",
    ))?;
    let list = read.query_map([], |r| {
        let id: Id = r.get(0)?;
        let coins = coins.query_map([id], |c| Ok((c.get(0)?, c.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let mine = r.get(11)?;
        let shared = if mine { Some(shared.query_map([id], |p| p.get(0))?.collect::<rusqlite::Result<_>>()?) } else { None };
        let mut offered = |declined: bool| if mine { offered.query_map(params![id, declined], |p| p.get(0))?.collect() } else { Ok(vec![]) };
        let (name, kind): (String, String) = (r.get(1)?, r.get(4)?);
        Ok(Account {
            id,
            sort: sorts::of(r.get(12)?, &name, &kind),
            name,
            bank: r.get(2)?,
            balance: r.get(3)?,
            kind,
            coins,
            address: r.get(5)?,
            art: r.get(6)?,
            archived: r.get(7)?,
            connected: r.get(8)?,
            meant: r.get(13)?,
            holder: r.get(10)?,
            shared,
            asked: offered(false)?,
            declined: offered(true)?,
            withheld: r.get(14)?,
            rates: r.get::<_, Option<String>>(9)?.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default(),
        })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}

#[derive(Deserialize)]
pub struct New {
    name: String,
    #[serde(default)]
    balance: i64,
    bank: Option<String>,
    kind: Option<String>,
    /// Decides the kind.
    sort: Option<String>,
    art: Option<String>,
    /// The people who are asked whether they want to see it.
    #[serde(default)]
    pub shared: Vec<Id>,
}

pub fn create(db: &Connection, new: New, today: Date) -> Result<Id> {
    rates::settle(db, ["EUR"].into_iter())?;
    let kind = new.sort.as_deref().map(sorts::kind_of).transpose()?;
    let id = add(db, limits::name(&new.name)?, None)?;
    let typed = (new.balance != 0).then_some(today);
    db.execute(
        "UPDATE account SET opening = ?, typed_day = ?, bank_name = ?, kind = ?, sort = ?, art = ? WHERE id = ?",
        params![new.balance, typed, new.bank, kind.or(new.kind.as_deref()), new.sort, new.art, id],
    )?;
    people::share(db, id, &new.shared)?;
    Ok(id)
}

pub fn add(db: &Connection, name: &str, iban: Option<&str>) -> Result<Id> {
    let sql = "INSERT INTO account (name, iban, holder) VALUES (?, ?, (SELECT person_id FROM temp.me))";
    db.execute(sql, params![limits::name(limits::cut(name.trim(), limits::LONGEST_NAME))?, iban])?;
    let id = Id(db.last_insert_rowid());
    show_accounts(db)?;
    Ok(id)
}

#[derive(Deserialize)]
pub struct Change {
    id: Id,
    name: Option<String>,
    #[serde(default, deserialize_with = "given")]
    kind: Option<Option<String>>,
    sort: Option<String>,
    #[serde(default, deserialize_with = "given")]
    art: Option<Option<String>>,
    archived: Option<bool>,
    opening: Option<i64>,
}

pub fn change(db: &Connection, new: Change) -> Result {
    must_hold(db, new.id)?;
    if let Some(name) = new.name.filter(|n| !n.trim().is_empty()) {
        db.execute("UPDATE account SET name = ? WHERE id = ?", params![limits::name(&name)?, new.id])?;
    }
    if let Some(kind) = new.kind {
        db.execute("UPDATE account SET kind = ?, sort = NULL WHERE id = ?", params![kind, new.id])?;
    }
    if let Some(sort) = new.sort {
        db.execute("UPDATE account SET kind = ?, sort = ? WHERE id = ?", params![sorts::kind_of(&sort)?, sort, new.id])?;
    }
    if let Some(art) = new.art {
        db.execute("UPDATE account SET art = ? WHERE id = ?", params![art, new.id])?;
    }
    if let Some(archived) = new.archived {
        db.execute("UPDATE account SET archived = ? WHERE id = ?", params![archived, new.id])?;
    }
    if let Some(opening) = new.opening {
        db.execute("UPDATE account SET opening = ? WHERE id = ?", params![opening, new.id])?;
    }
    Ok(())
}

/// `contracts` takes this person's own along that only this account was debited
/// for, except that of a loan and those that have ended, which count nowhere.
pub fn remove(db: &Connection, id: Id, contracts: bool, today: Date) -> Result {
    must_hold(db, id)?;
    let bank: Option<Id> = db.query_row("SELECT bank_id FROM account WHERE id = ?", [id], |r| r.get(0))?;
    if let Some(bank) = bank {
        // Another login at the same bank can bring it as well.
        db.execute(
            "INSERT OR IGNORE INTO no_account SELECT k.id, a.bank_ref FROM account a JOIN bank own ON own.id = a.bank_id JOIN bank k ON k.way = own.way AND k.holder = own.holder
             WHERE a.id = ? AND a.bank_ref IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM account WHERE bank_id = k.id AND bank_ref = a.bank_ref AND id <> a.id)",
            [id],
        )?;
        db.execute("DELETE FROM bank WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM account WHERE bank_id = ?1 AND id <> ?2)", [bank, id])?;
    }
    if contracts {
        db.execute(
            "DELETE FROM contract WHERE id IN (SELECT contract_id FROM booking WHERE account_id = ?1) AND (until IS NULL OR until >= ?2)
               AND made_by = (SELECT person_id FROM temp.me)
               AND NOT EXISTS (SELECT 1 FROM booking WHERE contract_id = contract.id AND account_id <> ?1)
               AND NOT EXISTS (SELECT 1 FROM loan WHERE contract_id = contract.id)",
            params![id, month(today)],
        )?;
    }
    people::start_over(db, id, None)?;
    goals::forget_feeds(db, id)?;
    goals::untie_from(db, id)?;
    pot::let_go(db, id)?;
    db.execute("DELETE FROM account WHERE id = ?", [id])?;
    rates::unsettle(db)?;
    show_accounts(db)
}

/// Takes an account out of the archive, since what goes into it there would not
/// be seen anywhere. That is up to whoever holds it.
pub fn bring_back(db: &Connection, id: Id) -> Result {
    db.execute("UPDATE account SET archived = 0 WHERE id = ? AND holder = (SELECT person_id FROM temp.me)", [id])?;
    Ok(())
}

pub fn kind(db: &Connection, id: Id) -> Result<String> {
    Ok(db.query_row(&format!("SELECT {KIND} FROM account a WHERE id = ?"), [id], |r| r.get(0))?)
}

/// Whether the account of a bank can be the one kept by hand. That passes for
/// cash where nobody has said the kind, so then it could be any.
fn could_be(db: &Connection, of_bank: Id, by_hand: Id) -> Result<bool> {
    let (of_bank, by_hand) = (kind(db, of_bank)?, kind(db, by_hand)?);
    let plain = |kind: &str| matches!(kind, "giro" | "sparen");
    Ok(by_hand == "bar" || by_hand == of_bank || plain(&by_hand) && plain(&of_bank))
}

/// Lets the account of a bank go on as the one the user has kept by hand for it.
/// What both have becomes one booking and keeps what the user said about it.
pub fn join(db: &Connection, id: Id, by_hand: Id) -> Result {
    must_hold(db, id)?;
    must_hold(db, by_hand)?;
    let sql = "SELECT a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0) FROM account a, account b
               WHERE a.id = ? AND a.bank_id IS NOT NULL AND b.id = ? AND b.bank_id IS NULL AND NOT b.archived";
    let balance: i64 = db.query_row(sql, [id, by_hand], |r| r.get(0))?;
    if !could_be(db, id, by_hand)? {
        return Err(Error::Invalid("kinds_differ"));
    }
    let sql = "SELECT stated_day, opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id AND day <= stated_day), 0)
               FROM account a WHERE id = ? AND stated_day IS NOT NULL";
    let stated: Option<(Date, i64)> = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let Some((day, _)) = stated {
        // The balance of the bank stands in for a later correction as well.
        db.execute("DELETE FROM booking WHERE account_id = ? AND fix AND day > ?", params![by_hand, day])?;
        db.execute("UPDATE booking SET settled = 0 WHERE account_id = ? AND day > ?", params![by_hand, day])?;
    }
    let mut before = goals::Before::of(db)?;
    for (booking, known) in pairs(db, id, by_hand)? {
        absorb(db, booking, known)?;
        before.replaced(booking, known);
    }
    for table in ["booking", "goal", "holding", "coin", "worth"] {
        db.execute(&format!("UPDATE OR REPLACE {table} SET account_id = ? WHERE account_id = ?"), [by_hand, id])?;
    }
    for of in ["account_id", "other_id"] {
        db.execute(&format!("UPDATE OR REPLACE crossing SET {of} = ? WHERE {of} = ?"), [by_hand, id])?;
    }
    people::start_over(db, id, None)?;
    db.execute("UPDATE booking SET route_from = iif(route_from = ?1, ?2, route_from), route_to = iif(route_to = ?1, ?2, route_to)", [id, by_hand])?;
    before.follow(db)?;
    db.execute(
        "UPDATE account SET (bank_id, bank_name, bank_ref, iban, kind, sort, address, currency, rates, synced_at, first_worth, first_day)
             = (SELECT bank_id, bank_name, bank_ref, coalesce(iban, account.iban), coalesce(nullif(account.kind, 'bar'), kind),
                       iif(coalesce(account.kind, 'bar') = 'bar', sort, account.sort), address, currency, rates, synced_at,
                       coalesce(account.first_worth, first_worth), coalesce(account.first_day, first_day) FROM account b WHERE b.id = ?1)
         WHERE id = ?2",
        [id, by_hand],
    )?;
    db.execute("DELETE FROM account WHERE id = ?", [id])?;
    goals::untie_unseen(db)?;
    people::let_go(db, "b.account_id = ?", [by_hand])?;
    show_accounts(db)?;
    // Its transfers and contracts are tied anew.
    intake::take(db, by_hand, &Statement::default(), &Origin::Bank)?;
    match stated {
        Some((day, balance)) => set_balance(db, by_hand, balance, day),
        None => {
            let sql = "UPDATE account SET opening = ?1 - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2), 0) WHERE id = ?2";
            db.execute(sql, params![balance, by_hand])?;
            Ok(())
        }
    }
}

/// What a booking of the bank and the one kept by hand for it have in common:
/// the day, whether it was entered by hand, the payee as long as that matters,
/// and the amount. One in another currency has two of them, told apart by the
/// flag.
type Spot = (Date, bool, Option<String>, (Option<String>, bool, i64));

struct One {
    id: Id,
    day: Date,
    payee: String,
    amount: i64,
    raw: Option<i64>,
    currency: Option<String>,
    own: bool,
}

impl One {
    fn foreign(&self) -> Option<String> {
        self.currency.clone().filter(|_| self.raw.is_some())
    }

    /// Its amount towards one kept in this currency.
    fn towards(&self, currency: &Option<String>) -> Option<(Option<String>, bool, i64)> {
        let same = currency.is_some() && *currency == self.currency;
        Some((currency.clone(), same, if same { self.raw? } else { self.amount }))
    }
}

/// Every booking of the bank with the one that was there for it, each only
/// once. What was entered by hand can be a few days early. The nearest go
/// first, and those of the same payee before all others.
fn pairs(db: &Connection, id: Id, by_hand: Id) -> Result<Vec<(Id, Id)>> {
    let mut read = db.prepare(
        "SELECT id, day, payee_key, coalesce(split_sum, amount), raw, currency, own, fix FROM booking
         WHERE account_id = ? AND (split_of IS NULL OR split_of = id) ORDER BY day, id",
    )?;
    let mut all = |account: Id, fixed: bool| -> Result<Vec<One>> {
        let mut rows = read.query([account])?;
        let mut list = vec![];
        while let Some(r) = rows.next()? {
            if fixed || !r.get(7)? {
                list.push(One { id: r.get(0)?, day: r.get(1)?, payee: r.get(2)?, amount: r.get(3)?, raw: r.get(4)?, currency: r.get(5)?, own: r.get(6)? });
            }
        }
        Ok(list)
    };
    let (mut of_bank, known) = (all(id, true)?, all(by_hand, false)?);
    let currencies: HashSet<Option<String>> = known.iter().map(One::foreign).collect();
    let (mut pairs, mut taken) = (vec![], HashSet::new());
    for same_payee in [true, false] {
        let payee = |one: &One| same_payee.then(|| one.payee.clone());
        let mut waiting: HashMap<Spot, VecDeque<Id>> = HashMap::new();
        for one in known.iter().filter(|one| !taken.contains(&one.id)) {
            let amounts = [Some((one.foreign(), false, one.amount)), one.raw.map(|raw| (one.foreign(), true, raw))];
            for amount in amounts.into_iter().flatten() {
                waiting.entry((one.day, one.own, payee(one), amount)).or_default().push_back(one.id);
            }
        }
        for apart in 0..=EARLY {
            let days = if apart == 0 { [(0, true), (0, false)] } else { [(-apart, true), (apart, true)] };
            of_bank.retain(|one| {
                let mut next: Option<Id> = None;
                for amount in currencies.iter().filter_map(|c| one.towards(c)) {
                    for (days, own) in days {
                        let Some(list) = waiting.get_mut(&(days_later(one.day, days), own, payee(one), amount.clone())) else { continue };
                        while list.front().is_some_and(|known| taken.contains(known)) {
                            list.pop_front();
                        }
                        next = next.into_iter().chain(list.front().copied()).min();
                    }
                }
                let Some(known) = next else { return true };
                taken.insert(known);
                pairs.push((one.id, known));
                false
            });
        }
    }
    Ok(pairs)
}

/// Lets a booking of the bank go into the one the user has kept for it. What
/// was said about the bank's fills the gaps of the other.
fn absorb(db: &Connection, booking: Id, known: Id) -> Result {
    let contract = |id: Id| db.query_row("SELECT contract_id FROM booking WHERE id = ?", [id], |r| r.get::<_, Option<i64>>(0));
    if let (Some(first), Some(second)) = (contract(known)?, contract(booking)?)
        && first != second
        && contracts::is_open(db, first)?
        && contracts::is_open(db, second)?
    {
        contracts::unite(db, first, second)?;
    }
    db.execute(
        "UPDATE booking AS h SET note = coalesce(nullif(h.note, ''), b.note, h.note), art = coalesce(h.art, b.art), hint = coalesce(h.hint, b.hint),
                hint_art = coalesce(h.hint_art, b.hint_art), aside = max(h.aside, b.aside), contract_id = coalesce(h.contract_id, b.contract_id),
                was_category_id = iif(h.refund_of IS NULL AND NOT h.no_refund AND b.refund_of IS NOT NULL,
                                      coalesce(h.category_id, b.was_category_id), h.was_category_id),
                refund_of = iif(h.no_refund, NULL, coalesce(h.refund_of, b.refund_of)), no_refund = h.no_refund OR h.refund_of IS NULL AND b.no_refund,
                project_id = iif(h.no_project, NULL, coalesce(h.project_id, b.project_id)), no_project = h.no_project OR h.project_id IS NULL AND b.no_project,
                holding_id = coalesce(h.holding_id, b.holding_id), held = iif(h.holding_id IS NULL, b.held, h.held), trade_id = coalesce(h.trade_id, b.trade_id)
         FROM booking b WHERE h.id = ?2 AND b.id = ?1",
        [booking, known],
    )?;
    let divided = "UPDATE booking AS h SET split_of = h.id, split_sum = b.split_sum, amount = b.amount, category_id = coalesce(b.category_id, h.category_id)
                   FROM booking b WHERE h.id = ?2 AND h.split_of IS NULL AND b.id = ?1 AND b.split_of IS NOT NULL";
    if db.execute(divided, [booking, known])? > 0 {
        db.execute("UPDATE booking SET split_of = ?2 WHERE split_of = ?1 AND id <> ?1", [booking, known])?;
    }
    let namer = db.query_row(&format!("SELECT {} FROM booking b WHERE b.id = ?", bookings::NAMER), [known], |r| r.get(0))?;
    // Moving it to the account of the bank keeps it from being found twice.
    db.execute(
        "UPDATE booking SET (account_id, day, name, payee_key, purpose, iban, raw, currency, nameless, bank_ref)
             = (SELECT account_id, day, name, payee_key, purpose, iban, raw, currency, nameless, bank_ref FROM booking b WHERE b.id = ?1), named_by = (SELECT person_id FROM temp.me),
                named_at = (SELECT rev FROM clock), category_id = coalesce(category_id, (SELECT category_id FROM booking b WHERE b.id = ?1)), own = 0, source = NULL
         WHERE id = ?2 OR split_of = ?2",
        [booking, known],
    )?;
    if contracts::may_follow(db, known, namer)? {
        db.execute("UPDATE contract SET payee_key = b.payee_key FROM booking b WHERE b.id = ? AND contract.id = b.contract_id", [known])?;
    }
    bookings::hand_on_receipt(db, booking, known)?;
    db.execute("INSERT OR IGNORE INTO tax_booking SELECT person_id, ?2, counts FROM tax_booking WHERE booking_id = ?1", [booking, known])?;
    db.execute("UPDATE booking SET refund_of = ?2 WHERE refund_of IN (SELECT id FROM booking WHERE id = ?1 OR split_of = ?1)", [booking, known])?;
    pot::replaced(db, booking, known)?;
    db.execute("DELETE FROM booking WHERE id = ?1 OR split_of = ?1", [booking])?;
    Ok(())
}

pub fn must_see(db: &Connection, id: Id) -> Result {
    let seen = db.query_row("SELECT EXISTS (SELECT 1 FROM temp.visible WHERE account_id = ?)", [id], |r| r.get(0))?;
    if seen { Ok(()) } else { Err(Error::NotFound) }
}

/// Whether the account is this person's own. One they do not see at all is not
/// there for them.
pub fn must_hold(db: &Connection, id: Id) -> Result {
    must_see(db, id)?;
    let mine = db.query_row("SELECT holder = (SELECT person_id FROM temp.me) FROM account WHERE id = ?", [id], |r| r.get(0))?;
    if mine { Ok(()) } else { Err(Error::HolderOnly) }
}

/// Brings an account in line with what is really there today and leaves a
/// booking that says by how much it was off.
pub fn correct(db: &Connection, id: Id, balance: i64, today: Date) -> Result {
    must_see(db, id)?;
    let sql = "SELECT ?1 - opening - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2 AND day <= ?3), 0) FROM account WHERE id = ?2";
    let off: i64 = db.query_row(sql, params![balance, id, today], |r| r.get(0))?;
    // What is there already is in the balance, so a change of it is for the correction.
    db.execute("UPDATE booking SET settled = 2 WHERE account_id = ? AND day <= ? AND own AND NOT settled", params![id, today])?;
    if off != 0 {
        let sql = "INSERT INTO booking (account_id, day, name, payee_key, amount, own, fix, aside, was_stated_day, was_stated_after)
                   SELECT id, ?, '', '', ?, 1, 1, 1, stated_day, stated_after FROM account WHERE id = ?";
        db.execute(sql, params![today, off, id])?;
    }
    db.execute("UPDATE account SET stated_day = ?, stated_after = (SELECT coalesce(max(id), 0) FROM booking) WHERE id = ?", params![today, id])?;
    Ok(())
}

/// Goes back to the balance that was stated before a correction that is about
/// to go, or lets the correction after it do so later. What only this one had
/// taken in changes the balance again.
pub fn take_back_correction(db: &Connection, id: Id) -> Result {
    let sql = "UPDATE booking AS b SET (was_stated_day, was_stated_after) = (f.was_stated_day, f.was_stated_after) FROM booking f
               WHERE f.id = ?1 AND f.fix AND f.settled = 2 AND b.account_id = f.account_id AND b.was_stated_after = f.id";
    db.execute(sql, [id])?;
    let sql = "UPDATE account AS a SET (stated_day, stated_after) = (f.was_stated_day, f.was_stated_after) FROM booking f
               WHERE f.id = ?1 AND NOT f.settled AND a.id = f.account_id AND a.stated_after = f.id AND a.stated_day = f.day RETURNING id";
    let account: Option<Id> = db.query_row(sql, [id], |r| r.get(0)).optional()?;
    let sql = "UPDATE booking AS b SET settled = 0 FROM account a
               WHERE a.id = ?1 AND b.account_id = a.id AND b.settled = 2 AND (a.stated_day IS NULL OR b.day > a.stated_day OR b.id > a.stated_after)";
    db.execute(sql, [account])?;
    Ok(())
}

/// Moves the opening so that the account holds `balance` at the end of `day`.
pub fn set_balance(db: &Connection, id: Id, balance: i64, day: Date) -> Result {
    db.execute(
        "UPDATE account SET opening = ?1 - coalesce((SELECT sum(amount) FROM booking WHERE account_id = ?2 AND day <= ?3), 0), stated_day = ?3,
                stated_after = (SELECT coalesce(max(id), 0) FROM booking) WHERE id = ?2",
        params![balance, id, day],
    )?;
    db.execute("UPDATE booking SET settled = 1 WHERE account_id = ? AND day <= ? AND own AND NOT settled", params![id, day])?;
    Ok(())
}

#[derive(Serialize)]
pub struct Worth {
    month: String,
    value: i64,
}

/// What a booking is worth by the rates of the last fetch. The balance goes by
/// them too, so the two still fit together after the rates have moved.
const VALUED: &str = "coalesce(b.raw * (a.rates ->> b.currency) * iif(b.split_of IS NULL, 1, 1.0 * b.amount / b.split_sum), b.amount)";

/// Everything together at the end of each of the last twelve months. An archived
/// account only counts if it was emptied before, since its money is on another
/// one then and would seem to have come from nowhere.
pub fn worth(db: &Connection, today: Date) -> Result<Vec<Worth>> {
    const USED: &str = "(SELECT id FROM account WHERE id IN temp.visible AND (NOT archived
        OR opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = account.id), 0) = 0
           AND NOT EXISTS (SELECT 1 FROM holding WHERE account_id = account.id AND pieces <> 0)
           AND NOT EXISTS (SELECT 1 FROM coin WHERE account_id = account.id)))";
    let first: Option<Date> = db.query_row(
        &format!(
            "SELECT min(day) FROM (SELECT min(day) AS day FROM temp.seen_booking WHERE account_id IN {USED}
                                   UNION ALL SELECT min(month) || '-01' FROM worth WHERE account_id IN {USED})"
        ),
        [],
        |r| r.get(0),
    )?;
    let now: i64 = db.query_row(
        &format!(
            "SELECT coalesce((SELECT sum(opening) FROM account WHERE id IN {USED}), 0)
                  + coalesce((SELECT sum(amount) FROM temp.seen_booking WHERE account_id IN {USED}), 0)"
        ),
        [],
        |r| r.get(0),
    )?;
    let mut sum = db.prepare(
        // Before its first known month a depot counts as it was when it came, so
        // that connecting one does not look like getting rich. What was bought
        // until then was money on another account before.
        &format!(
            "SELECT coalesce(-(SELECT CAST(round(sum({VALUED})) AS INTEGER) FROM temp.seen_booking b JOIN account a ON a.id = b.account_id
                               WHERE b.day > ?1 AND b.account_id IN {USED}), 0)
                  + coalesce((SELECT sum(coalesce(
                        (SELECT value FROM worth WHERE account_id = v.id AND month <= ?2 ORDER BY month DESC LIMIT 1),
                        max(0, v.first_worth + coalesce((SELECT sum(b.amount) FROM temp.seen_booking b JOIN holding h ON h.id = b.trade_id
                                                         WHERE h.account_id = v.id AND b.account_id IN {USED} AND b.day > ?1 AND b.day <= v.first_day), 0))))
                     FROM account v WHERE v.id IN {USED}), 0)"
        ),
    )?;
    let this = today.first_of_month();
    let mut at = months_later(this, -12).max(first.unwrap_or(this).first_of_month());
    let mut list = vec![];
    while at < this {
        let moved: i64 = sum.query_row(params![at.last_of_month(), month(at)], |r| r.get(0))?;
        list.push(Worth { month: month(at), value: now + moved });
        at = months_later(at, 1);
    }
    Ok(list)
}
