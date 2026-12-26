//! The database Cashew saves as a backup. Its CSV file does not say which
//! bookings are transfers.

use std::collections::HashMap;

use jiff::Timestamp;
use rusqlite::Connection;

use super::apps::{Found, Label, MOST_ROWS, Row, first_named, label, numbered, payable};
use super::database::{self, all};
use crate::calendar::day_of;
use crate::error::{Error, Result};
use crate::import::in_cents;
use crate::intake::Entry;

const TABLES: [&str; 3] = ["wallets", "categories", "transactions"];

/// The category of transfers and of corrected balances, which is always there.
const CORRECTION: &str = "0";

pub fn read(bytes: &[u8]) -> Result<Found> {
    let unknown = |_| Error::Invalid("file_unknown");
    if !bytes.starts_with(database::BEGINNING) {
        return Err(Error::Invalid("file_unknown"));
    }
    let book = Book::of(&database::open(bytes, &TABLES).map_err(unknown)?).map_err(|_| Error::Invalid("file_unknown"))?;
    if book.bookings.len() > MOST_ROWS { Err(Error::Invalid("file_too_large")) } else { book.found() }
}

struct Wallet {
    name: String,
    currency: Option<String>,
}

struct Booking {
    id: String,
    pair: Option<String>,
    name: String,
    amount: f64,
    note: String,
    category: String,
    sub: Option<String>,
    wallet: String,
    at: i64,
}

struct Book {
    wallets: HashMap<String, Wallet>,
    categories: HashMap<String, String>,
    bookings: Vec<Booking>,
}

impl Book {
    fn of(db: &Connection) -> rusqlite::Result<Book> {
        let mut taken = HashMap::new();
        let sql = "SELECT CAST(wallet_pk AS TEXT), substr(name, 1, 200), nullif(currency, '') FROM wallets ORDER BY \"order\", rowid";
        let wallets = all(db, sql, |r| Ok((r.get(0)?, Wallet { name: numbered(&mut taken, &r.get::<_, String>(1)?), currency: r.get(2)? })))?;
        let categories = all(db, "SELECT CAST(category_pk AS TEXT), substr(name, 1, 200) FROM categories", |r| Ok((r.get(0)?, r.get(1)?)))?;

        // Older versions leave the two sides of a transfer on their own.
        let paired: bool =
            db.query_row("SELECT EXISTS (SELECT 1 FROM pragma_table_info('transactions') WHERE name = 'paired_transaction_fk')", [], |r| r.get(0))?;
        // What is not paid yet has not changed any balance.
        let sql = format!(
            "SELECT CAST(transaction_pk AS TEXT), CAST({} AS TEXT), substr(name, 1, 500), CAST(amount AS REAL), substr(note, 1, 5000),
                    CAST(category_fk AS TEXT), CAST(sub_category_fk AS TEXT), CAST(wallet_fk AS TEXT), CAST(date_created AS INTEGER)
             FROM transactions WHERE paid = 1 ORDER BY date_created, rowid LIMIT {}",
            if paired { "paired_transaction_fk" } else { "NULL" },
            MOST_ROWS + 1
        );
        let bookings = all(db, &sql, |r| {
            Ok(Booking {
                id: r.get(0)?,
                pair: r.get(1)?,
                name: r.get(2)?,
                amount: r.get(3)?,
                note: r.get(4)?,
                category: r.get(5)?,
                sub: r.get(6)?,
                wallet: r.get(7)?,
                at: r.get(8)?,
            })
        })?;
        Ok(Book { wallets: wallets.into_iter().collect(), categories: categories.into_iter().collect(), bookings })
    }

    fn label(&self, booking: &Booking) -> Option<Label> {
        let name = |id: &str| self.categories.get(id).map_or("", String::as_str);
        label(name(&booking.category), booking.sub.as_deref().map_or("", name))
    }

    fn found(&self) -> Result<Found> {
        let mut found = Found::default();
        let wallet_of: HashMap<&str, &str> = self.bookings.iter().map(|b| (b.id.as_str(), b.wallet.as_str())).collect();
        // Only one of the two sides names the other.
        let mut pairs: HashMap<&str, &str> = HashMap::new();
        for booking in &self.bookings {
            if let Some(pair) = &booking.pair {
                pairs.insert(&booking.id, pair);
                pairs.insert(pair, &booking.id);
            }
        }
        for booking in &self.bookings {
            let Some(wallet) = self.wallets.get(&booking.wallet) else { continue };
            let amount = payable(in_cents(booking.amount))?;
            let Ok(at) = Timestamp::from_second(booking.at) else {
                found.undated += usize::from(amount != 0);
                continue;
            };
            let moved = booking.category == CORRECTION;
            let other = pairs.get(booking.id.as_str()).and_then(|id| wallet_of.get(id)).filter(|id| moved && **id != booking.wallet);
            let other = other.and_then(|id| self.wallets.get(*id)).map(|w| w.name.clone());
            let label = self.label(booking);
            let named = [other.as_deref().unwrap_or_default(), &booking.name, &booking.note];
            let payee = first_named(named.into_iter().chain(label.as_ref().map(|l| l.name.as_str()))).to_owned();
            found.rows.push(Row {
                account: wallet.name.clone(),
                currency: wallet.currency.clone(),
                note: Some(booking.note.clone()).filter(|n| !n.is_empty() && *n != payee),
                entry: Entry { day: day_of(at), payee, amount, reference: Some(booking.id.clone()), ..Entry::default() },
                label,
                moved,
                other,
                ..Row::default()
            });
        }
        Ok(found)
    }
}
