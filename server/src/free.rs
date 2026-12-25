//! The money that is left until the next salary.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::contracts::Contract;
use crate::error::Result;
use crate::ids::Id;
use crate::recurring::{Expected, upcoming};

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
    kind: String,
}

impl Free {
    pub fn of(db: &Connection, contracts: &[Contract], today: Date) -> Result<Free> {
        let mut coming = upcoming(db, contracts, today)?;
        let salary = coming.iter().position(|e| e.contract.is_none() && e.amount > 0).map(|at| coming.remove(at));
        let accounts = accounts(db)?;
        let arrives = salary.as_ref().and_then(|s| s.account);
        let main = accounts
            .iter()
            .find(|a| Some(a.id) == arrives)
            .or_else(|| accounts.iter().find(|a| a.kind == "giro"))
            .or_else(|| accounts.iter().find(|a| a.kind != "depot" && a.kind != "krypto"));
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

/// The accounts in use with their kind, guessed where nobody has said it.
fn accounts(db: &Connection) -> Result<Vec<Account>> {
    let mut read = db.prepare(
        "SELECT a.id, a.opening + coalesce((SELECT sum(amount) FROM booking WHERE account_id = a.id), 0), coalesce(a.kind, CASE
             WHEN EXISTS (SELECT 1 FROM coin WHERE account_id = a.id) THEN 'krypto'
             WHEN EXISTS (SELECT 1 FROM holding WHERE account_id = a.id) THEN 'depot'
             WHEN EXISTS (SELECT 1 FROM json_each('[\"spar\",\"tagesgeld\",\"festgeld\",\"rücklage\",\"notgroschen\"]') WHERE instr(fold(a.name), value)) THEN 'sparen'
             WHEN a.bank_id IS NOT NULL THEN 'giro' ELSE 'bar' END)
         FROM account a WHERE a.id IN temp.visible AND NOT a.archived ORDER BY a.id",
    )?;
    let list = read.query_map([], |r| Ok(Account { id: r.get(0)?, balance: r.get(1)?, kind: r.get(2)? }))?;
    Ok(list.collect::<rusqlite::Result<_>>()?)
}
