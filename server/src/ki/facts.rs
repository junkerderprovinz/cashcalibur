//! Works out everything the assistant may talk about. The model only picks
//! from this and puts it into words.

use std::collections::HashMap;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::money::Money;
use super::plain::Plain;
use crate::calendar::{days_between, month, months_later};
use crate::error::Result;
use crate::payee::words;
use crate::{contracts, rates, recurring};

/// How many finished months say what is usual.
const PAST: i32 = 5;
/// What a category has to be above the usual before it is worth a word.
const MUCH: i64 = 1000;
/// How many of the latest bookings the model gets to see one by one.
const LATEST: i64 = 30;
/// How many digits a number in the name of a shop may have before it could be
/// one of an account.
const DIGITS: usize = 5;

/// A sum with a name, which the client shows as a line under an answer.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Row {
    /// `month`, `more`, `usual`, `contract`, `payee` or `goal`.
    pub kind: &'static str,
    pub name: String,
    pub amount: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The month the sum is from, or for a payee the first one it counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub month: Option<String>,
}

/// What an answer rests on.
#[derive(Serialize, Default)]
pub struct Basis {
    pub bookings: i64,
    pub contracts: i64,
    /// The month of the oldest booking.
    pub since: Option<String>,
}

pub struct Facts {
    money: Money,
    /// Single figures by what they are.
    figures: Map<String, Value>,
    latest: Vec<Value>,
    rows: Vec<Told>,
    /// Every sum an answer may name.
    known: Vec<i64>,
    pub basis: Basis,
}

/// A row with what the model learns about it.
struct Told {
    row: Row,
    about: String,
    /// The name without what has to stay here.
    name: String,
}

/// What is left until the next salary.
struct Free {
    left: i64,
    due: i64,
    days: i64,
    per_day: i64,
    /// What will be there on payday if spending goes on as it did this month.
    at_payday: i64,
    payday: Option<Date>,
}

struct Months {
    /// The running month first, then back.
    list: Vec<String>,
    spent: HashMap<(String, String), i64>,
    names: Vec<String>,
}

impl Months {
    fn read(db: &Connection, last: Date) -> Result<Months> {
        let oldest: Option<String> = db.query_row("SELECT min(substr(day, 1, 7)) FROM temp.seen_booking", [], |r| r.get(0))?;
        let list = (0..=PAST).map(|back| month(months_later(last.first_of_month(), -back))).filter(|m| oldest.as_ref().is_some_and(|o| m >= o)).collect();
        let mut read = db.prepare(
            "SELECT c.name, substr(s.day, 1, 7), -sum(s.amount) FROM spending s JOIN category c ON c.id = s.top_id
             WHERE s.account_id IN temp.visible AND s.day >= ? GROUP BY 1, 2",
        )?;
        let from = months_later(last.first_of_month(), -PAST);
        let spent = read.query_map([from], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut names = db.prepare("SELECT name FROM category WHERE parent_id IS NULL AND kind IS NULL ORDER BY position, id")?;
        let names = names.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(Months { list, spent, names })
    }

    fn spent(&self, category: &str, month: &str) -> i64 {
        self.spent.get(&(category.to_owned(), month.to_owned())).copied().unwrap_or(0)
    }

    /// The median of the finished months, so one holiday does not count as
    /// normal.
    fn usual(&self, category: &str) -> Option<i64> {
        let mut past: Vec<i64> = self.list.iter().skip(1).map(|m| self.spent(category, m)).collect();
        past.sort_unstable();
        past.get(past.len() / 2).copied()
    }

    /// The categories that took more than usual, the largest excess first.
    fn above(&self) -> Vec<(&str, i64)> {
        let Some(now) = self.list.first() else { return vec![] };
        let more = |name: &String| self.usual(name).map(|usual| self.spent(name, now) - usual);
        let mut list: Vec<_> = self.names.iter().filter_map(|n| Some((n.as_str(), more(n)?))).filter(|(_, more)| *more >= MUCH).collect();
        list.sort_by_key(|(_, more)| -more);
        list
    }
}

impl Facts {
    fn new(db: &Connection, german: bool) -> Result<Facts> {
        let money = Money { currency: rates::main(db)?, german };
        let sql = "SELECT count(*), min(substr(day, 1, 7)), (SELECT count(*) FROM temp.seen_contract) FROM temp.seen_booking";
        let basis = db.query_row(sql, [], |r| Ok(Basis { bookings: r.get(0)?, since: r.get(1)?, contracts: r.get(2)? }))?;
        Ok(Facts { money, figures: Map::new(), latest: vec![], rows: vec![], known: vec![], basis })
    }

    fn sum(&mut self, what: &str, cents: i64) {
        self.known.push(cents);
        self.figures.insert(what.into(), self.money.text(cents).into());
    }

    fn say(&mut self, what: &str, value: impl Into<Value>) {
        self.figures.insert(what.into(), value.into());
    }

    fn row(&mut self, about: impl Into<String>, row: Row) {
        let name = row.name.clone();
        self.tell(about.into(), name, row);
    }

    fn tell(&mut self, about: String, name: String, row: Row) {
        self.known.push(row.amount);
        self.rows.push(Told { row, about, name });
    }

    /// What is said at the top of the overview.
    pub fn now(db: &Connection, german: bool, today: Date) -> Result<Facts> {
        let mut facts = Facts::new(db, german)?;
        facts.free(&free(db, today)?);
        for (name, more) in Months::read(db, today)?.above().into_iter().take(2) {
            facts.row(
                "more than usual this month",
                Row { kind: "more", name: name.into(), amount: more, category: Some(name.into()), month: Some(month(today)) },
            );
        }
        Ok(facts)
    }

    /// How a month went.
    pub fn month(db: &Connection, german: bool, last: Date, today: Date) -> Result<Facts> {
        let mut facts = Facts::new(db, german)?;
        let this = month(last);
        let months = Months::read(db, last)?;
        let sql = "SELECT (SELECT -coalesce(sum(amount), 0) FROM spending WHERE account_id IN temp.visible AND substr(day, 1, 7) = ?1),
                          (SELECT coalesce(sum(b.amount), 0) FROM temp.seen_booking b JOIN category c ON c.id = b.category_id
                           WHERE c.kind = 'in' AND NOT b.aside AND substr(b.day, 1, 7) = ?1),
                          (SELECT count(*) FROM temp.seen_booking WHERE substr(day, 1, 7) = ?1)";
        let (out, income, count) = db.query_row(sql, [&this], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        facts.basis = Basis { bookings: count, ..Basis::default() };
        facts.say("month", this.clone());
        let running = this == month(today);
        facts.say("still running", running);
        facts.sum("spent", out);
        // The salary often comes on the last days, so until then the sum would sound like bad news.
        if !running {
            facts.sum("earned", income);
        }
        for (name, more) in months.above() {
            facts.row("more than usual", Row { kind: "more", name: name.into(), amount: more, category: Some(name.into()), month: Some(this.clone()) });
        }
        Ok(facts)
    }

    /// Everything a question may be about.
    pub fn all(db: &Connection, german: bool, today: Date, question: &str) -> Result<Facts> {
        let mut facts = Facts::new(db, german)?;
        let plain = Plain::new(db)?;
        facts.say("today", today.to_string());
        let free = free(db, today)?;
        facts.free(&free);
        for wish in facts.money.sums(question) {
            let named = facts.money.text(wish);
            facts.known.push(wish);
            facts.sum(&format!("left on payday after paying {named}"), free.at_payday - wish);
        }
        facts.savings(db)?;
        facts.categories(db, today, question)?;
        facts.contracts(db, &plain)?;
        facts.payees(db, &plain, today, question)?;
        facts.goals(db)?;
        facts.latest(db, &plain)?;
        Ok(facts)
    }

    fn free(&mut self, free: &Free) {
        match free.payday {
            Some(day) => self.say("next payday", day.to_string()),
            None => self.say("next payday", "unknown, so the end of the month counts"),
        }
        self.say("days until payday", free.days);
        self.sum("contracts still due until payday", free.due);
        self.sum("free until payday", free.left);
        self.sum("free per day until payday", free.per_day);
        self.sum("left on payday if spending goes on like this month", free.at_payday);
    }

    fn savings(&mut self, db: &Connection) -> Result {
        let sql = "SELECT sum(a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0)) FROM account a
                   WHERE a.id IN temp.visible AND NOT a.archived AND a.kind = 'sparen'";
        if let Some(sum) = db.query_row(sql, [], |r| r.get(0))? {
            self.sum("on savings accounts", sum);
        }
        Ok(())
    }

    fn categories(&mut self, db: &Connection, today: Date, question: &str) -> Result {
        let months = Months::read(db, today)?;
        for name in &months.names {
            let category = Some(name.clone());
            for month in months.list.iter().take(4) {
                let amount = months.spent(name, month);
                if amount != 0 {
                    self.row("spent in a month", Row { kind: "month", name: name.clone(), amount, category: category.clone(), month: Some(month.clone()) });
                }
            }
            if let Some(amount) = months.usual(name).filter(|a| *a != 0) {
                self.row("usual for a whole month", Row { kind: "usual", name: name.clone(), amount, category, month: None });
            }
        }
        for (name, more) in months.above() {
            let row = Row { kind: "more", name: name.into(), amount: more, category: Some(name.into()), month: months.list.first().cloned() };
            self.row("more than usual this month", row);
        }
        let mut subs = db.prepare(
            "SELECT c.name, p.name, substr(b.day, 1, 7) AS month, -sum(b.amount)
             FROM temp.seen_booking b JOIN category c ON c.id = b.category_id JOIN category p ON p.id = c.parent_id
             WHERE c.kind IS NULL AND NOT b.aside AND b.day >= ? GROUP BY c.id, month ORDER BY p.position, c.position, month DESC",
        )?;
        let mut rows = subs.query([months_later(today.first_of_month(), -3)])?;
        while let Some(r) = rows.next()? {
            let (name, category, amount): (String, String, i64) = (r.get(0)?, r.get(1)?, r.get(3)?);
            if about(question, &name) {
                self.row("spent in a month", Row { kind: "month", name, amount, category: Some(category), month: r.get(2)? });
            }
        }
        Ok(())
    }

    fn contracts(&mut self, db: &Connection, plain: &Plain) -> Result {
        for c in contracts::list(db)? {
            let name = plain.text(&c.name, DIGITS);
            let row = Row { kind: "contract", name: c.name, amount: c.amount, category: c.category, month: None };
            let mut about = match c.every {
                1 => "contract, taken every month".to_owned(),
                n => format!("contract, taken every {n} months"),
            };
            let year = c.amount * 12 / i64::from(c.every.max(1));
            self.known.push(year);
            about += &format!(", {} a year", self.money.text(year));
            if let Some(before) = c.before {
                let more = c.amount - before.amount;
                self.known.extend([before.amount, more, more * 12 / i64::from(c.every.max(1))]);
                about += &format!(", {} until {}, a difference of {}", self.money.text(before.amount), before.until, self.money.text(more));
            }
            if !c.notice.is_empty() {
                about += &format!(", notice: {}", plain.text(&c.notice, DIGITS));
            }
            self.tell(about, name, row);
        }
        Ok(())
    }

    /// Where the most went lately, and whom the question names.
    fn payees(&mut self, db: &Connection, plain: &Plain, today: Date, question: &str) -> Result {
        let from = months_later(today.first_of_month(), -2);
        let mut read = db.prepare(
            "SELECT s.name, -sum(s.amount) AS spent, c.name FROM spending s LEFT JOIN category c ON c.id = s.top_id
             WHERE s.account_id IN temp.visible AND s.day >= ? AND s.contract_id IS NULL AND NOT s.fix GROUP BY s.payee_key HAVING spent > 0 ORDER BY spent DESC",
        )?;
        let mut rows = read.query([from])?;
        let mut place = 0;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            place += 1;
            if place <= 8 || about(question, &name) {
                let shown = plain.text(&name, DIGITS);
                let row = Row { kind: "payee", name, amount: r.get(1)?, category: r.get(2)?, month: Some(month(from)) };
                self.tell("paid there in total since the start of this month".into(), shown, row);
            }
        }
        Ok(())
    }

    fn goals(&mut self, db: &Connection) -> Result {
        let mut read = db.prepare("SELECT name, saved, target, monthly FROM goal WHERE account_id IN temp.visible ORDER BY id")?;
        let goals = read.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<(String, i64, i64, i64)>>>()?;
        for (name, saved, target, monthly) in goals {
            self.known.extend([target, monthly, target - saved]);
            let text = |cents| self.money.text(cents);
            let about = format!("saved for a goal of {}, {} missing, {} added every month", text(target), text(target - saved), text(monthly));
            self.row(about, Row { kind: "goal", name, amount: saved, category: None, month: None });
        }
        Ok(())
    }

    fn latest(&mut self, db: &Connection, plain: &Plain) -> Result {
        let mut read = db.prepare("SELECT day, name, amount FROM temp.seen_booking WHERE NOT fix ORDER BY day DESC, id DESC LIMIT ?")?;
        let mut rows = read.query([LATEST])?;
        while let Some(r) = rows.next()? {
            let (day, name, amount): (String, String, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
            self.known.push(amount);
            self.latest.push(json!({ "day": day, "name": plain.text(&name, DIGITS), "amount": self.money.text(amount) }));
        }
        Ok(())
    }

    /// The facts as the model gets them. The rows are numbered from one.
    pub fn shown(&self) -> Value {
        let rows = (1..).zip(&self.rows).map(|(number, told)| {
            let mut shown = json!({ "number": number, "name": told.name, "about": told.about, "amount": self.money.text(told.row.amount) });
            if let Some(month) = &told.row.month {
                shown["month"] = month.clone().into();
            }
            shown
        });
        let mut shown = json!({ "figures": self.figures, "rows": rows.collect::<Vec<_>>() });
        if !self.latest.is_empty() {
            shown["latest bookings"] = self.latest.clone().into();
        }
        shown
    }

    /// The first three of the rows the model picked, however many it did.
    pub fn rows(&self, numbers: &[Value]) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        for told in numbers.iter().filter_map(|n| self.rows.get(usize::try_from(n.as_u64()?).ok()?.checked_sub(1)?)) {
            if rows.len() < 3 && !rows.contains(&told.row) {
                rows.push(told.row.clone());
            }
        }
        rows
    }

    /// Whether every sum in a text was worked out here.
    pub fn cover(&self, text: &str) -> bool {
        self.money.knows(&self.known, text)
    }
}

/// Whether a question names something, by a word of more than two letters.
fn about(question: &str, name: &str) -> bool {
    let asked = words(question);
    words(name).iter().any(|w| w.chars().count() > 2 && asked.contains(w))
}

fn free(db: &Connection, today: Date) -> Result<Free> {
    let sql = "SELECT a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0) FROM account a
               WHERE a.id IN temp.visible AND NOT a.archived AND coalesce(a.kind, 'giro') NOT IN ('sparen', 'depot', 'krypto')
               ORDER BY a.kind IS 'giro' DESC, a.id LIMIT 1";
    let balance: i64 = db.query_row(sql, [], |r| r.get(0)).optional()?.unwrap_or(0);
    let upcoming = recurring::upcoming(db, today)?;
    let payday = upcoming.iter().find(|e| e.amount > 0).map(|e| e.day);
    let until = payday.unwrap_or(today.last_of_month());
    let due: Vec<_> = upcoming.iter().filter(|e| e.amount < 0 && (e.day < until || payday.is_none())).collect();
    let aside = recurring::put_aside(db, &due)?;
    let due: i64 = due.iter().map(|e| -e.amount).sum();
    let sql = "SELECT -coalesce(sum(amount), 0) FROM spending WHERE account_id IN temp.visible AND contract_id IS NULL AND day >= ? AND day <= ?";
    let spent: i64 = db.query_row(sql, params![today.first_of_month(), today], |r| r.get(0))?;
    let days = i64::from(days_between(today, until));
    let left = balance - due - aside;
    Ok(Free { left, due, days, per_day: left / days.max(1), at_payday: left - spent * days / i64::from(today.day()), payday })
}
