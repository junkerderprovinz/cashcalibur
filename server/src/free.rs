//! The money that is left until the next salary.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::accounts::KIND;
use crate::contracts::Contract;
use crate::error::Result;
use crate::ids::Id;
use crate::recurring::{Expected, upcoming};
use crate::sorts;

pub struct Free {
    /// None while there is no account money is spent from.
    pub account: Option<Id>,
    /// What stays of the balance after the debits and what is put aside.
    pub left: i64,
    /// What the contracts still take before the salary.
    pub due: i64,
    pub salary: Option<Expected>,
    /// The payday, or the last day of the month while no salary is known.
    pub until: Date,
}

struct Account {
    id: Id,
    balance: i64,
    mine: bool,
    kind: String,
    /// How well money can be spent from it, the best first.
    everyday: Option<u8>,
}

impl Free {
    pub fn of(db: &Connection, contracts: &[Contract], today: Date) -> Result<Free> {
        let mut coming = upcoming(db, contracts, today)?;
        let salary = coming.iter().position(|e| e.contract.is_none() && e.amount > 0).map(|at| coming.remove(at));
        let accounts = accounts(db)?;
        let arrives = salary.as_ref().and_then(|s| s.account);
        let main = accounts
            .iter()
            .find(|a| Some(a.id) == arrives && (a.everyday.is_some() || a.kind == "depot"))
            .or_else(|| accounts.iter().filter(|a| a.everyday.is_some()).min_by_key(|a| (!a.mine, a.everyday)));
        // Another account pays its own debits. Those of an unknown or archived one
        // fall to this one.
        let elsewhere = |id: Option<Id>| accounts.iter().any(|a| Some(a.id) == id && main.is_none_or(|m| m.id != a.id));
        coming.retain(|e| !elsewhere(e.account) && salary.as_ref().is_none_or(|s| e.due < s.day));
        let due = -coming.iter().map(|e| e.amount).sum::<i64>();
        let aside: i64 =
            contracts.iter().filter(|c| !elsewhere(c.account) && !coming.iter().any(|e| e.contract.as_ref() == Some(&c.name))).filter_map(|c| c.saved).sum();
        Ok(Free {
            account: main.map(|m| m.id),
            left: main.map_or(0, |m| m.balance) - due - aside,
            due,
            until: salary.as_ref().map_or(today.last_of_month(), |s| s.day),
            salary,
        })
    }
}

/// The accounts in use.
fn accounts(db: &Connection) -> Result<Vec<Account>> {
    let mut read = db.prepare(&format!(
        "SELECT a.id, a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0), {KIND}, a.name, a.sort, a.holder = (SELECT person_id FROM temp.me)
         FROM account a WHERE a.id IN temp.visible AND NOT a.archived ORDER BY a.id",
    ))?;
    let list = read.query_map([], |r| {
        let kind: String = r.get(2)?;
        let sort = sorts::of(r.get(4)?, &r.get::<_, String>(3)?, &kind);
        Ok(Account { id: r.get(0)?, balance: r.get(1)?, everyday: sorts::everyday(&kind, sort.as_deref()), mine: r.get(5)?, kind })
    })?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}
