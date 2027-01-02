//! Payments between an account of one's own and one that somebody else shares.
//! Whether they are transfers is up to whoever holds the first.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::accounts::{must_hold, must_see};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::sorting::Sorter;
use crate::{goals, intake, places};

#[derive(Serialize)]
pub struct Crossing {
    account: Id,
    other: Id,
    /// Null until they have said it.
    moves: Option<bool>,
    bookings: Vec<Id>,
}

/// Every pair of accounts that this person was asked about or is still to be
/// asked. What is tied without asking, such as to an account of their own under
/// the same number, is no question.
pub fn list(db: &Connection) -> Result<Vec<Crossing>> {
    let mut read = db.prepare(
        "SELECT a.id, o.id, c.moves, b.id
         FROM account o CROSS JOIN booking b ON b.iban = o.iban JOIN account a ON a.id = b.account_id
              LEFT JOIN crossing c ON c.account_id = a.id AND c.other_id = o.id, temp.me
         WHERE o.id IN temp.visible AND o.holder <> me.person_id AND a.holder = me.person_id
           AND NOT EXISTS (SELECT 1 FROM account x WHERE x.iban = o.iban AND x.id <> a.id AND x.id IN temp.visible AND (x.holder = me.person_id OR x.id < o.id))
           AND iif(c.moves IS NULL,
                   b.route_from IS NULL AND NOT EXISTS (SELECT 1 FROM sees WHERE person_id = o.holder AND account_id = a.id),
                   b.route_from IS NULL OR o.id IN (b.route_from, b.route_to))
         ORDER BY a.id, o.id, b.id",
    )?;
    let mut rows = read.query([])?;
    let mut list: Vec<Crossing> = vec![];
    while let Some(r) = rows.next()? {
        let (account, other, booking) = (r.get(0)?, r.get(1)?, r.get(3)?);
        match list.last_mut().filter(|c| c.account == account && c.other == other) {
            Some(crossing) => crossing.bookings.push(booking),
            None => list.push(Crossing { account, other, moves: r.get(2)?, bookings: vec![booking] }),
        }
    }
    Ok(list)
}

/// Says for all payments between the two accounts whether they are transfers,
/// for those to come as well. The bookings on the other account stay as they are.
pub fn put(db: &Connection, account: Id, other: Id, moves: bool) -> Result {
    must_hold(db, account)?;
    must_see(db, other)?;
    let sql = "SELECT EXISTS (SELECT 1 FROM account o JOIN booking b ON b.iban = o.iban WHERE o.id = ?1 AND o.holder <> (SELECT person_id FROM temp.me) AND b.account_id = ?2)";
    if !db.query_row(sql, [other, account], |r| r.get::<_, bool>(0))? {
        return Err(Error::NotFound);
    }
    let sql = "INSERT INTO crossing VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET moves = excluded.moves";
    db.execute(sql, params![account, other, moves])?;
    let before = goals::Before::of(db)?;
    if moves {
        db.execute(
            "UPDATE booking SET was_category_id = category_id
             WHERE account_id = ? AND iban = (SELECT iban FROM account WHERE id = ?) AND route_from IS NULL AND refund_of IS NULL",
            [account, other],
        )?;
        intake::connect(db, [])?;
    } else {
        part(db, account, other)?;
    }
    before.follow(db)
}

/// Lets the payments between two accounts count for themselves again, in the
/// category they had.
fn part(db: &Connection, account: Id, other: Id) -> Result {
    let (sorter, transfers) = (Sorter::new(db)?, places::fixed(db, "move")?);
    let mut read = db.prepare(
        "SELECT id, name, purpose, amount, nameless, was_category_id FROM booking
         WHERE account_id = ?1 AND iban = (SELECT iban FROM account WHERE id = ?2) AND (route_from, route_to) IN (VALUES (?1, ?2), (?2, ?1))",
    )?;
    let tied = read.query_map([account, other], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    for (id, name, purpose, amount, nameless, was) in tied.collect::<rusqlite::Result<Vec<(Id, String, String, i64, bool, Option<i64>)>>>()? {
        let place = was.or_else(|| sorter.place(&name, &purpose, amount, nameless));
        db.execute(
            "UPDATE booking SET route_from = NULL, route_to = NULL, aside = refund_of IS NOT NULL OR EXISTS (SELECT 1 FROM settlement WHERE booking_id = booking.id),
                    category_id = iif(category_id IS ?2, ?3, category_id), was_category_id = iif(refund_of IS NULL, NULL, was_category_id)
             WHERE id = ?1",
            params![id, transfers, place],
        )?;
    }
    Ok(())
}
