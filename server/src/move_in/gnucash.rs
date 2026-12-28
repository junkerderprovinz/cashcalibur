//! The book of GnuCash, from the file it saves, which is XML with or without
//! gzip around it or else SQLite.
//!
//! Every booking there moves values between accounts of all kinds, categories
//! included, and adds up to nothing. Here it belongs to the account of the
//! user that moves the most, and the others are what the money went to.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;

use flate2::read::GzDecoder;
use jiff::civil::Date;
use quick_xml::Reader;
use quick_xml::events::Event;
use rusqlite::{Connection, Row as Record};

use super::apps::{Found, Label, Row, first_named, label, numbered, payable};
use super::database::{self, all, has};
use super::sheet::MOST_UNPACKED;
use crate::error::{Error, Result};
use crate::import::decode;
use crate::import::node::{DEEPEST, Node};
use crate::import::room::{MOST_DECODED, MOST_ROWS, too_large};
use crate::intake::Entry;
use crate::limits::cut;

const TABLES: [&str; 5] = ["books", "commodities", "accounts", "transactions", "splits"];

/// The elements a booking may have, enough for thousands of splits.
const MOST_NODES: usize = 100_000;

/// A path of categories that can still be read.
const LONGEST_GROUP: usize = 500;

/// More than any chart of accounts has.
const MOST_ACCOUNTS: usize = 20_000;

pub fn read(bytes: &[u8]) -> Result<Found> {
    if bytes.starts_with(database::BEGINNING) {
        return Book::of_database(&database::open(bytes, &TABLES)?)?.found();
    }
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return Book::of_xml(&unpacked(bytes, MOST_UNPACKED as usize)?)?.found();
    }
    Book::of_xml(&decode(bytes, MOST_DECODED)?)?.found()
}

fn unpacked(bytes: &[u8], most: usize) -> Result<String> {
    let mut unpacked = vec![];
    GzDecoder::new(bytes).take(most as u64 + 1).read_to_end(&mut unpacked).map_err(|_| Error::Invalid("file_unknown"))?;
    if unpacked.len() > most {
        return Err(too_large());
    }
    String::from_utf8(unpacked).or_else(|e| Ok(decode(e.as_bytes(), most)?.into_owned()))
}

#[derive(Default)]
struct Account {
    name: String,
    kind: String,
    /// Three letters where it holds money, None for shares and the like.
    currency: Option<String>,
    parent: Option<String>,
    hidden: bool,
    opening: bool,
}

struct Booking {
    day: Option<Date>,
    name: String,
    note: String,
    splits: Vec<Split>,
}

struct Split {
    id: String,
    account: String,
    memo: String,
    /// In cents of the currency of the booking.
    value: i64,
    /// In cents of the currency of the account.
    quantity: i64,
}

#[derive(PartialEq)]
enum Role {
    Own,
    Category,
    Equity,
    Shares,
    /// Balances out currencies, and says nothing that the others do not.
    Trading,
}

impl Account {
    fn role(&self) -> Role {
        match self.kind.as_str() {
            "INCOME" | "EXPENSE" => Role::Category,
            "EQUITY" => Role::Equity,
            "TRADING" | "ROOT" => Role::Trading,
            "STOCK" | "MUTUAL" => Role::Shares,
            _ if self.currency.is_none() => Role::Shares,
            _ => Role::Own,
        }
    }
}

fn currency(space: &str, code: &str) -> Option<String> {
    matches!(space, "CURRENCY" | "ISO4217").then(|| cut(code, 20).to_owned())
}

/// A fraction in cents.
fn cents(number: i64, of: i64) -> Option<i64> {
    let (number, of) = (i128::from(number) * 100, i128::from(of));
    if of <= 0 {
        return None;
    }
    let half = if number < 0 { -of / 2 } else { of / 2 };
    i64::try_from((number + half) / of).ok()
}

/// A fraction as text, like `-4250/100`.
fn fraction(text: &str) -> Option<i64> {
    let (number, of) = text.split_once('/').unwrap_or((text, "1"));
    cents(number.parse().ok()?, of.parse().ok()?)
}

#[derive(Default)]
struct Book {
    accounts: HashMap<String, Account>,
    /// The accounts in the order of the file.
    order: Vec<String>,
    bookings: Vec<Booking>,
}

impl Book {
    /// Keeps only what belongs to one account or booking at a time. Templates
    /// for planned bookings lie one level deeper and are left out.
    fn of_xml(text: &str) -> Result<Book> {
        let unknown = || Error::Invalid("file_unknown");
        const BOOK: [&str; 2] = ["gnc-v2", "book"];
        let mut reader = Reader::from_str(text);
        let mut book = Book::default();
        let (mut open, mut nodes, mut splits) = (vec![Node::default()], 0, 0);
        let is_kept =
            |open: &[Node]| open.len() > 3 && open[1..3].iter().map(|n| n.name.as_str()).eq(BOOK) && matches!(open[3].name.as_str(), "account" | "transaction");
        loop {
            match reader.read_event().map_err(|_| unknown())? {
                Event::Start(e) if open.len() < DEEPEST => open.push(Node { name: e.local_name().as_ref().to_owned(), ..Node::default() }),
                Event::Start(_) => return Err(unknown()),
                Event::Text(t) if is_kept(&open) => open.last_mut().ok_or_else(unknown)?.text.push_str(&t),
                Event::GeneralRef(r) if is_kept(&open) => {
                    let code = r.resolve_char_ref().map_err(|_| unknown())?.map(String::from);
                    let resolved = code.or_else(|| quick_xml::escape::resolve_predefined_entity(&r).map(str::to_owned));
                    open.last_mut().ok_or_else(unknown)?.text.push_str(&resolved.ok_or_else(unknown)?);
                }
                Event::End(_) => {
                    let kept = is_kept(&open);
                    let done = open.pop().ok_or_else(unknown)?;
                    if !kept {
                        continue;
                    }
                    nodes += 1;
                    if nodes > MOST_NODES {
                        return Err(too_large());
                    }
                    if open.len() > 3 {
                        open.last_mut().ok_or_else(unknown)?.children.push(done);
                        continue;
                    }
                    nodes = 0;
                    if done.name == "account" {
                        book.add_account(done.text("id").ok_or_else(unknown)?.to_owned(), account(&done))?;
                    } else {
                        let booking = booking(&done).ok_or_else(unknown)?;
                        splits += booking.splits.len();
                        if splits > MOST_ROWS {
                            return Err(too_large());
                        }
                        book.bookings.push(booking);
                    }
                }
                Event::Eof if open.len() == 1 && !book.order.is_empty() => return Ok(book),
                Event::Eof => return Err(unknown()),
                _ => {}
            }
        }
    }

    fn of_database(db: &Connection) -> Result<Book> {
        let mut book = Book::default();
        // Before the accounts are looked through again for each of them.
        if all(db, "SELECT 1 FROM accounts", |_| Ok(()))?.len() > MOST_ACCOUNTS {
            return Err(too_large());
        }
        let currencies: HashMap<String, Option<String>> =
            all(db, "SELECT guid, namespace, mnemonic FROM commodities WHERE namespace IN ('CURRENCY', 'ISO4217')", |r| {
                Ok((r.get(0)?, currency(&r.get::<_, String>(1)?, &r.get::<_, String>(2)?)))
            })?
            .into_iter()
            .collect();
        let sql = "WITH RECURSIVE within (guid) AS (
                       SELECT root_account_guid FROM books UNION SELECT a.guid FROM accounts a JOIN within w ON a.parent_guid = w.guid
                   )
                   SELECT a.guid, substr(a.name, 1, 200), a.account_type, a.parent_guid, ifnull(a.hidden, 0), ifnull(a.commodity_guid, '')
                   FROM accounts a WHERE a.guid IN (SELECT guid FROM within) ORDER BY a.rowid";
        let accounts = all(db, sql, |r| {
            let currency = currencies.get(&r.get::<_, String>(5)?).cloned().flatten();
            Ok((r.get(0)?, Account { name: r.get(1)?, kind: r.get(2)?, currency, parent: r.get(3)?, hidden: r.get(4)?, opening: false }))
        })?;
        for (id, account) in accounts {
            book.add_account(id, account)?;
        }

        let mut days = HashMap::new();
        let mut notes = HashMap::new();
        if has(db, "slots")? {
            let sql = "SELECT obj_guid FROM slots WHERE name = 'equity-type' AND string_val = 'opening-balance'";
            for id in all(db, sql, |r| r.get::<_, String>(0))? {
                if let Some(account) = book.accounts.get_mut(&id) {
                    account.opening = true;
                }
            }
            let text = |r: &Record| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?));
            days.extend(all(db, "SELECT obj_guid, gdate_val FROM slots WHERE name = 'date-posted' AND gdate_val IS NOT NULL", text)?);
            notes.extend(all(db, "SELECT obj_guid, substr(string_val, 1, 5000) FROM slots WHERE name = 'notes' AND string_val IS NOT NULL", text)?);
        }

        let mut at = HashMap::new();
        for (id, posted, name) in
            all(db, "SELECT guid, ifnull(post_date, ''), substr(ifnull(description, ''), 1, 500) FROM transactions ORDER BY post_date, rowid", |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?))
            })?
        {
            let day = day_of(days.get(&id).unwrap_or(&posted));
            let note = notes.remove(&id).unwrap_or_default();
            at.insert(id, book.bookings.len());
            book.bookings.push(Booking { day, name, note, splits: vec![] });
        }
        let sql = "SELECT tx_guid, guid, account_guid, substr(ifnull(memo, ''), 1, 500), value_num, value_denom, quantity_num, quantity_denom
                   FROM splits ORDER BY rowid";
        for (booking, split) in all(db, sql, |r| {
            let broken = || rusqlite::Error::InvalidQuery;
            let (value, quantity) = (cents(r.get(4)?, r.get(5)?).ok_or_else(broken)?, cents(r.get(6)?, r.get(7)?).ok_or_else(broken)?);
            Ok((r.get::<_, String>(0)?, Split { id: r.get(1)?, account: r.get(2)?, memo: r.get(3)?, value, quantity }))
        })? {
            if let Some(at) = at.get(&booking) {
                book.bookings[*at].splits.push(split);
            }
        }
        Ok(book)
    }

    fn add_account(&mut self, id: String, account: Account) -> Result {
        if self.order.len() == MOST_ACCOUNTS {
            return Err(too_large());
        }
        self.order.push(id.clone());
        self.accounts.insert(id, account);
        Ok(())
    }

    /// The names from the account up to the one below the root. None if they
    /// go round in a circle.
    fn path(&self, id: &str) -> Option<Vec<&str>> {
        let mut path = vec![];
        let mut next = self.accounts.get(id);
        while let Some(account) = next.filter(|a| a.kind != "ROOT") {
            path.push(account.name.as_str());
            if path.len() > DEEPEST {
                return None;
            }
            next = account.parent.as_ref().and_then(|parent| self.accounts.get(parent));
        }
        Some(path)
    }

    /// The names of the accounts that hold money. One that is there twice
    /// carries the account above it as well.
    fn names(&self) -> Option<HashMap<&str, String>> {
        let own = || self.order.iter().filter(|id| self.accounts[*id].role() == Role::Own);
        let mut met: HashMap<&str, usize> = HashMap::new();
        for id in own() {
            *met.entry(&self.accounts[id].name).or_default() += 1;
        }
        let mut taken = HashMap::new();
        let name = |id: &'_ String| {
            let path = self.path(id)?;
            let name = path.first().copied().unwrap_or_default();
            let full = match path.get(1) {
                Some(above) if met[name] > 1 => format!("{above}:{name}"),
                _ => name.to_owned(),
            };
            Some(numbered(&mut taken, &full))
        };
        let names: Option<Vec<String>> = own().map(name).collect();
        Some(own().map(String::as_str).zip(names?).collect())
    }

    /// The topmost category only says that money came in or went out.
    fn label(&self, id: &str) -> Option<Label> {
        let mut path = self.path(id)?;
        if path.len() > 1 {
            path.pop();
        }
        path.reverse();
        let (name, group) = path.split_last()?;
        label(cut(&group.join(":"), LONGEST_GROUP), name)
    }

    fn found(mut self) -> Result<Found> {
        let unknown = || Error::Invalid("file_unknown");
        if self.bookings.iter().map(|b| b.splits.len()).sum::<usize>() > MOST_ROWS {
            return Err(too_large());
        }
        for split in self.bookings.iter().flat_map(|b| &b.splits) {
            payable(split.value)?;
            payable(split.quantity)?;
        }
        self.bookings.sort_by_key(|b| b.day);
        let names = self.names().ok_or_else(unknown)?;
        if self.accounts.keys().any(|id| self.path(id).is_none()) {
            return Err(unknown());
        }
        let mut found = Found { closed: names.iter().filter(|(id, _)| self.accounts[**id].hidden).map(|(_, name)| name.clone()).collect(), ..Found::default() };
        let mut begun: HashSet<&str> = HashSet::new();
        for booking in &self.bookings {
            Draft { book: &self, names: &names, booking }.write(&mut found, &mut begun)?;
        }
        Ok(found)
    }
}

/// What one booking did to an account of the user.
struct Purse<'a> {
    id: &'a str,
    split: &'a Split,
    value: i64,
    quantity: i64,
}

/// One booking on its way into rows.
struct Draft<'a> {
    book: &'a Book,
    names: &'a HashMap<&'a str, String>,
    booking: &'a Booking,
}

impl<'a> Draft<'a> {
    fn with(&self, role: Role) -> impl Iterator<Item = &'a Split> {
        let book = self.book;
        self.booking.splits.iter().filter(move |s| book.accounts.get(&s.account).is_some_and(|a| a.role() == role))
    }

    fn write(&self, found: &mut Found, begun: &mut HashSet<&'a str>) -> Result {
        found.trades += self.with(Role::Shares).count();
        let mut own: Vec<Purse> = vec![];
        let mut at: HashMap<&str, usize> = HashMap::new();
        for split in self.with(Role::Own) {
            let at = *at.entry(&split.account).or_insert_with(|| {
                own.push(Purse { id: &split.account, split, value: 0, quantity: 0 });
                own.len() - 1
            });
            own[at].value += split.value;
            own[at].quantity += split.quantity;
        }
        // Nothing of what the accounts hold has changed.
        let Some(most) = (0..own.len()).rev().max_by_key(|i| own[*i].value.abs()) else { return Ok(()) };
        let first: HashSet<&str> = own.iter().map(|p| p.id).filter(|id| begun.insert(*id)).collect();
        let only_equity = self.with(Role::Equity).next().is_some() && self.with(Role::Category).chain(self.with(Role::Shares)).next().is_none();
        let one_way = own.iter().all(|p| p.quantity >= 0) || own.iter().all(|p| p.quantity <= 0);
        if only_equity && one_way {
            let opens = self.with(Role::Equity).any(|s| self.book.accounts[&s.account].opening);
            for purse in &own {
                if opens || first.contains(purse.id) {
                    let opening = found.openings.entry(self.names[purse.id].clone()).or_default();
                    opening.amount += purse.quantity;
                    opening.currency.clone_from(&self.book.accounts[purse.id].currency);
                } else {
                    let row = Row { moved: true, ..self.row(purse, purse.split, purse.quantity) };
                    found.make_room(&row)?;
                    self.push(found, row);
                }
            }
            return Ok(());
        }

        let payer = own.remove(most);
        let rate = if payer.value == 0 { 1.0 } else { payer.quantity as f64 / payer.value as f64 };
        let mut rows: Vec<Row> = vec![];
        let mut keep = |found: &mut Found, row: Row| -> Result {
            found.make_room(&row)?;
            rows.push(row);
            Ok(())
        };
        let share = |split: &Split, value: i64| self.row(&payer, split, (-value as f64 * rate).round() as i64);
        for split in self.with(Role::Category) {
            keep(found, Row { label: self.book.label(&split.account), ..share(split, split.value) })?;
        }
        for split in self.with(Role::Equity).chain(self.with(Role::Shares)) {
            keep(found, Row { moved: true, ..share(split, split.value) })?;
        }
        for other in &own {
            let named = |row: Row, name: &String| Row {
                moved: true,
                other: Some(name.clone()),
                entry: Entry { purpose: first_named([row.entry.purpose.as_str(), &row.entry.payee]).to_owned(), payee: name.clone(), ..row.entry },
                ..row
            };
            keep(found, named(share(other.split, other.value), &self.names[other.id]))?;
            let mut back = named(self.row(other, other.split, other.quantity), &self.names[payer.id]);
            // Both sides go by the same split.
            back.entry.reference = Some(format!("{}+", other.split.id));
            found.make_room(&back)?;
            self.push(found, back);
        }
        // Whatever the others leave open, the account has to end up with what
        // the book says. A few cents are only lost by rounding.
        let left = payer.quantity - rows.iter().map(|r| r.entry.amount).sum::<i64>();
        match rows.last_mut() {
            Some(last) if left.unsigned_abs() <= self.booking.splits.len() as u64 => last.entry.amount += left,
            _ => {
                let rest = self.row(&payer, payer.split, left);
                found.make_room(&rest)?;
                rows.push(rest);
            }
        }
        for row in rows {
            self.push(found, row);
        }
        Ok(())
    }

    /// A row on the account of `purse` that tells about `split`.
    fn row(&self, purse: &Purse, split: &Split, amount: i64) -> Row {
        let named = |split: &Split| self.book.accounts.get(&split.account).map_or("", |a| a.name.as_str()).to_owned();
        let memo = first_named([split.memo.as_str(), &purse.split.memo]);
        let payee = first_named([self.booking.name.as_str(), memo, &named(split)]).to_owned();
        Row {
            account: self.names[purse.id].clone(),
            currency: self.book.accounts[purse.id].currency.clone(),
            entry: Entry {
                day: self.booking.day.unwrap_or_default(),
                purpose: if memo == payee { "" } else { memo }.to_owned(),
                payee,
                amount,
                reference: Some(split.id.clone()),
                ..Entry::default()
            },
            note: Some(self.booking.note.clone()).filter(|n| !n.is_empty()),
            ..Row::default()
        }
    }

    fn push(&self, found: &mut Found, row: Row) {
        if self.booking.day.is_some() {
            found.rows.push(row);
        } else {
            found.undated += usize::from(row.entry.amount != 0);
        }
    }
}

fn account(node: &Node) -> Account {
    let text = |path| node.text(path).unwrap_or_default().to_owned();
    let slots = slots(node);
    Account {
        name: cut(node.text("name").unwrap_or_default(), 200).to_owned(),
        kind: text("type"),
        currency: currency(&text("commodity/space"), &text("commodity/id")),
        parent: node.text("parent").map(str::to_owned),
        hidden: slots.get("hidden") == Some(&"true"),
        opening: slots.get("equity-type") == Some(&"opening-balance"),
    }
}

fn booking(node: &Node) -> Option<Booking> {
    let split = |node: &Node| {
        let text = |path| node.text(path).unwrap_or_default().to_owned();
        let quantity = fraction(node.text("quantity")?)?;
        let value = node.text("value").map_or(Some(quantity), fraction)?;
        Some(Split { id: text("id"), account: text("account"), memo: cut(node.text("memo").unwrap_or_default(), 500).to_owned(), value, quantity })
    };
    Some(Booking {
        day: node.text("date-posted/date").and_then(day_of),
        name: cut(node.text("description").unwrap_or_default(), 500).to_owned(),
        note: cut(slots(node).get("notes").copied().unwrap_or_default(), 5000).to_owned(),
        splits: node.at("splits").map_or(Some(vec![]), |splits| splits.all("split").map(split).collect())?,
    })
}

fn slots(node: &Node) -> BTreeMap<&str, &str> {
    let slots = node.at("slots").into_iter().flat_map(|slots| slots.all("slot"));
    slots.filter_map(|slot| Some((slot.text("key")?, slot.text("value")?))).collect()
}

/// The day of `2026-11-02 10:59:00 +0000`, which older files write without marks.
fn day_of(text: &str) -> Option<Date> {
    let digits: String = text.chars().filter(char::is_ascii_digit).take(8).collect();
    Date::strptime("%Y%m%d", digits).ok()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;
    use crate::import::room::Room;

    fn book(accounts: &[(&str, &str, &str, &str)]) -> Book {
        let mut book = Book::default();
        for (id, name, kind, parent) in accounts {
            let account = Account {
                name: (*name).to_owned(),
                kind: (*kind).to_owned(),
                currency: currency("CURRENCY", "EUR"),
                parent: Some((*parent).to_owned()).filter(|p| !p.is_empty()),
                ..Account::default()
            };
            book.accounts.insert((*id).to_owned(), account);
        }
        book
    }

    #[test]
    fn what_is_unpacked_has_to_fit_as_text_as_well() {
        let unpacked = |bytes: &[u8]| {
            let mut packed = GzEncoder::new(vec![], Compression::fast());
            packed.write_all(bytes).unwrap();
            unpacked(&packed.finish().unwrap(), 100)
        };
        assert_eq!(unpacked(&[b'a'; 100]).unwrap().len(), 100);
        assert_eq!(unpacked(&[0x80; 30]).unwrap(), "€".repeat(30));
        // Each of these bytes is a euro sign, which takes three in UTF-8.
        for bytes in [[b'a'; 101].as_slice(), &[0x80; 40]] {
            assert!(matches!(unpacked(bytes), Err(Error::Invalid("file_too_large"))));
        }
    }

    #[test]
    fn a_booking_without_room_for_all_of_its_splits_leaves_none() {
        let book = book(&[("giro", "Giro", "BANK", ""), ("food", "Essen", "EXPENSE", "")]);
        let split = |account: &str, value| Split { id: String::new(), account: account.to_owned(), memo: String::new(), value, quantity: value };
        let mut splits = vec![split("giro", -1000)];
        splits.extend((0..10).map(|_| split("food", 100)));
        let booking = Booking { day: day_of("20261201"), name: "Markt".to_owned(), note: "a".repeat(100), splits };
        let names = HashMap::from([("giro", "Giro".to_owned())]);
        let draft = Draft { book: &book, names: &names, booking: &booking };
        let written = |text| {
            let mut found = Found { room: Room::of(100, text), ..Found::default() };
            (draft.write(&mut found, &mut HashSet::new()).is_ok(), found.rows.len())
        };
        assert_eq!((written(2000), written(1000)), ((true, 10), (false, 0)));
    }

    #[test]
    fn a_category_far_down_and_a_code_without_end_are_cut() {
        let long = "a".repeat(200);
        let book = book(&[
            ("root", "Root", "ROOT", ""),
            ("a", &long, "EXPENSE", "root"),
            ("b", &long, "EXPENSE", "a"),
            ("c", &long, "EXPENSE", "b"),
            ("d", "Essen", "EXPENSE", "c"),
        ]);
        let label = book.label("d").unwrap();
        assert!(label.group.len() <= LONGEST_GROUP && label.name == "Essen", "{label:?}");
        assert_eq!(currency("CURRENCY", &long).unwrap().len(), 20);
    }
}
