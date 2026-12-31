//! Works out everything the assistant may talk about. The model only picks
//! from this and puts it into words.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::money::Money;
use super::plain::{DIGITS, Plain};
use crate::accounts::KIND;
use crate::calendar::{days_between, days_later, month, months_later};
use crate::contracts::Contract;
use crate::error::Result;
use crate::free::Free;
use crate::goals::{self, Goal, Joint};
use crate::language::Language;
use crate::notice::{deadline, term_end};
use crate::payee::words;
use crate::{contracts, names, rates, sorts};

/// How many finished months say what is usual.
const PAST: i32 = 5;
/// What a category has to be above the usual before it is worth a word.
const MUCH: i64 = 1000;
/// How many of the latest bookings the model gets to see one by one.
const LATEST: i64 = 30;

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
    language: Language,
    money: Money,
    plain: Plain,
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

struct Months {
    /// The month it is about first, then back.
    list: Vec<String>,
    /// Those before the running one that are recorded from their first days on.
    /// They decide what counts as usual.
    finished: Vec<String>,
    spent: HashMap<(String, String), i64>,
    names: Vec<String>,
}

impl Months {
    fn read(db: &Connection, last: Date, today: Date) -> Result<Months> {
        let oldest: Option<Date> = db.query_row("SELECT min(day) FROM temp.seen_booking", [], |r| r.get(0))?;
        let known = |day: Date| oldest.is_some_and(|o| day >= o);
        let before = |day: Date, months: i32| months_later(day.first_of_month(), -months);
        let list = (0..=PAST).map(|n| before(last, n)).filter(|m| known(m.last_of_month())).map(month).collect();
        // A bank hands out its bookings from some day on, so the first month is often only half there.
        let finished = (1..=PAST).map(|n| before(today, n)).filter(|m| known(days_later(*m, 2))).map(month).collect();
        let mut read = db.prepare(
            "SELECT c.name, substr(s.day, 1, 7), -sum(s.counts) FROM spending s JOIN category c ON c.id = s.top_id
             WHERE s.account_id IN temp.visible AND s.day BETWEEN ? AND ? GROUP BY 1, 2",
        )?;
        let spent = read.query_map([before(last, PAST), today], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut names = db.prepare("SELECT name FROM category WHERE parent_id IS NULL AND kind IS NULL ORDER BY position, id")?;
        let names = names.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(Months { list, finished, spent, names })
    }

    fn spent(&self, category: &str, month: &str) -> i64 {
        self.spent.get(&(category.to_owned(), month.to_owned())).copied().unwrap_or(0)
    }

    /// The median of the finished months, so one holiday does not count as
    /// normal.
    fn usual(&self, category: &str) -> Option<i64> {
        let mut past: Vec<i64> = self.finished.iter().map(|m| self.spent(category, m)).collect();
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
    fn new(db: &Connection, language: Language) -> Result<Facts> {
        let money = Money { currency: rates::main(db)?, german: language == Language::German };
        let sql = "SELECT count(*), min(substr(day, 1, 7)), (SELECT count(*) FROM temp.seen_contract) FROM temp.seen_booking";
        let basis = db.query_row(sql, [], |r| Ok(Basis { bookings: r.get(0)?, since: r.get(1)?, contracts: r.get(2)? }))?;
        Ok(Facts { language, money, plain: Plain::new(db)?, figures: Map::new(), latest: vec![], rows: vec![], known: vec![], basis })
    }

    fn sum(&mut self, what: &str, cents: i64) {
        self.known.push(cents);
        self.figures.insert(what.into(), self.money.text(cents).into());
    }

    fn say(&mut self, what: &str, value: impl Into<Value>) {
        self.figures.insert(what.into(), value.into());
    }

    fn row(&mut self, about: impl Into<String>, row: Row) {
        let name = match row.kind {
            "month" | "more" | "usual" => names::shown(&row.name, self.language),
            _ => &row.name,
        };
        let name = self.name(name);
        self.known.push(row.amount);
        self.rows.push(Told { row, about: about.into(), name });
    }

    /// A name as the model gets it. A sum in it, as in "49 Euro Ticket", may
    /// stand in an answer.
    fn name(&mut self, name: &str) -> String {
        let name = self.plain.text(name, DIGITS);
        self.known.extend(self.money.sums(&name));
        name
    }

    /// How a month went.
    pub fn month(db: &Connection, language: Language, last: Date, today: Date) -> Result<Facts> {
        let mut facts = Facts::new(db, language)?;
        let this = month(last);
        let months = Months::read(db, last, today)?;
        let sql = "SELECT (SELECT -coalesce(sum(counts), 0) FROM spending WHERE account_id IN temp.visible AND substr(day, 1, 7) = ?1 AND day <= ?2),
                          (SELECT coalesce(sum(b.amount), 0) FROM temp.seen_booking b JOIN category c ON c.id = b.category_id
                           WHERE c.kind = 'in' AND substr(b.day, 1, 7) = ?1),
                          (SELECT count(*) FROM temp.seen_booking WHERE substr(day, 1, 7) = ?1)";
        let (out, income, count) = db.query_row(sql, params![this, last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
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
    pub fn all(db: &Connection, language: Language, today: Date, question: &str) -> Result<Facts> {
        let mut facts = Facts::new(db, language)?;
        facts.say("today", today.to_string());
        let contracts = contracts::list(db, today)?;
        let at_payday = facts.free(db, &contracts, today)?;
        for wish in facts.money.sums(question) {
            let named = facts.money.text(wish);
            facts.known.push(wish);
            facts.sum(&format!("left on payday after paying {named}"), at_payday - wish);
        }
        facts.accounts(db)?;
        let asked = words(question);
        facts.categories(db, today, &asked)?;
        facts.contracts(contracts, today);
        facts.payees(db, today, &asked)?;
        facts.goals(db, today)?;
        facts.latest(db)?;
        Ok(facts)
    }

    /// Returns what will be there on payday if spending goes on as it did this
    /// month.
    fn free(&mut self, db: &Connection, contracts: &[Contract], today: Date) -> Result<i64> {
        let free = Free::of(db, contracts, today)?;
        let sql = "SELECT -coalesce(sum(counts), 0) FROM spending WHERE account_id IN temp.visible AND paid_contract IS NULL AND day BETWEEN ? AND ?";
        let spent: i64 = db.query_row(sql, params![today.first_of_month(), today], |r| r.get(0))?;
        let days = i64::from(days_between(today, free.until)).max(1);
        let at_payday = free.left - spent * days / i64::from(today.day());
        match free.salary {
            Some(salary) => self.say("next payday", salary.day.to_string()),
            None => self.say("next payday", "unknown, so the end of the month counts"),
        }
        self.say("days until payday", days);
        self.sum("contracts still due until payday", free.due);
        self.sum("free until payday", free.left);
        self.sum("free per day until payday", free.left / days);
        self.sum("left on payday if spending goes on like this month", at_payday);
        Ok(at_payday)
    }

    fn accounts(&mut self, db: &Connection) -> Result {
        let mut read = db.prepare(&format!(
            "SELECT a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0), {KIND}, a.name, a.sort FROM account a
             WHERE a.id IN temp.visible AND NOT a.archived AND {KIND} IN ('sparen', 'giro')"
        ))?;
        let mut sums = BTreeMap::<_, i64>::new();
        let mut rows = read.query([])?;
        while let Some(r) = rows.next()? {
            let (balance, kind, name): (i64, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let sort = sorts::of(r.get(3)?, &name, &kind);
            let what = match sort.as_deref() {
                Some("kreditkarte") => "balance of the credit cards",
                sort if sorts::tied(sort) => "in pensions, life insurance, deposits and loans to others",
                _ if kind == "sparen" => "on savings accounts",
                _ => continue,
            };
            *sums.entry(what).or_default() += balance;
        }
        for (what, sum) in sums {
            self.sum(what, sum);
        }
        Ok(())
    }

    fn categories(&mut self, db: &Connection, today: Date, asked: &[String]) -> Result {
        let months = Months::read(db, today, today)?;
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
            "SELECT c.name, p.name, substr(b.day, 1, 7) AS month, -sum(b.counts)
             FROM spending b JOIN category c ON c.id = b.category_id JOIN category p ON p.id = c.parent_id
             WHERE b.account_id IN temp.visible AND b.day BETWEEN ? AND ? GROUP BY c.id, month ORDER BY p.position, c.position, month DESC",
        )?;
        let mut rows = subs.query([months_later(today.first_of_month(), -3), today])?;
        while let Some(r) = rows.next()? {
            let (name, category, amount): (String, String, i64) = (r.get(0)?, r.get(1)?, r.get(3)?);
            if about(asked, &name) || about(asked, names::shown(&name, Language::English)) {
                self.row("spent in a month", Row { kind: "month", name, amount, category: Some(category), month: r.get(2)? });
            }
        }
        Ok(())
    }

    fn contracts(&mut self, contracts: Vec<Contract>, today: Date) {
        for c in contracts {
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
                about += &format!(", notice: {}", self.plain.text(&c.notice, DIGITS));
            }
            let term = term_end(c.start, c.term);
            if let Some((months, end)) = c.term.zip(term) {
                about += &format!(", minimum term: {months} months until {end}");
            }
            if let Some(by) = deadline(&c.notice, term, today).filter(|_| c.until.is_none()) {
                about += &format!(", last day to cancel: {by}");
            }
            self.row(about, row);
        }
    }

    /// Where the most went lately, and whom the question names.
    fn payees(&mut self, db: &Connection, today: Date, asked: &[String]) -> Result {
        let from = months_later(today.first_of_month(), -2);
        let since = self.basis.since.clone().max(Some(month(from)));
        let mut read = db.prepare(
            "SELECT s.name, -sum(s.counts) AS spent, c.name FROM spending s LEFT JOIN category c ON c.id = s.top_id
             WHERE s.account_id IN temp.visible AND s.day BETWEEN ? AND ? AND s.paid_contract IS NULL AND NOT s.fix GROUP BY s.payee_key HAVING spent > 0 ORDER BY spent DESC",
        )?;
        let mut rows = read.query([from, today])?;
        let mut place = 0;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            place += 1;
            if place <= 8 || about(asked, &name) {
                let row = Row { kind: "payee", name, amount: r.get(1)?, category: r.get(2)?, month: since.clone() };
                self.row("paid there in total since the start of this month", row);
            }
        }
        Ok(())
    }

    fn goals(&mut self, db: &Connection, today: Date) -> Result {
        for Goal { name, saved, target, monthly, joint, .. } in goals::list(db, today)? {
            let confided = |joint: &Joint| db.query_row("SELECT assisted FROM person WHERE id = ?", [joint.owner], |r| r.get(0));
            if !joint.as_ref().map_or(Ok(true), confided)? {
                continue;
            }
            self.known.extend([target, monthly]);
            let text = |cents| self.money.text(cents);
            // What is missing would tell how much the others have saved.
            let (who, missing) = match joint {
                Some(_) => ("by the user, with others, ", String::new()),
                None => ("", format!("{} missing, ", text(target - saved))),
            };
            let about = format!("saved {who}for a goal of {}, {missing}{} planned every month", text(target), text(monthly));
            if !missing.is_empty() {
                self.known.push(target - saved);
            }
            self.row(about, Row { kind: "goal", name, amount: saved, category: None, month: None });
        }
        Ok(())
    }

    fn latest(&mut self, db: &Connection) -> Result {
        let mut read = db.prepare("SELECT day, name, amount FROM temp.seen_booking WHERE NOT fix ORDER BY day DESC, id DESC LIMIT ?")?;
        let mut rows = read.query([LATEST])?;
        while let Some(r) = rows.next()? {
            let (day, name, amount): (String, String, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
            self.known.push(amount);
            let name = self.name(&name);
            self.latest.push(json!({ "day": day, "name": name, "amount": self.money.text(amount) }));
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

/// Whether the words of a question name something, by one of more than two
/// letters.
fn about(asked: &[String], name: &str) -> bool {
    words(name).iter().any(|w| w.chars().count() > 2 && asked.contains(w))
}
