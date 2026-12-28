//! The files other finance apps write.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use jiff::civil::{Date, date};

use super::sheet::{First, Line, Names, Opened, Sheet, Unclear, cut, sheets, tables};
use super::{actual, cashew, gnucash, qif, supa, sure};
use crate::calendar::days_later;
use crate::error::{Error, Result};
use crate::import::room::{MOST_DECODED, Room, Table};
use crate::import::{day, decimal, decode, iban};
use crate::intake::Entry;
use crate::rates;

/// A category as the other app calls it, with the one above it if there is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Label {
    pub group: String,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct Row {
    /// The account as the file calls it, empty where it does not say.
    pub account: String,
    pub iban: Option<String>,
    pub currency: Option<String>,
    pub entry: Entry,
    pub label: Option<Label>,
    pub note: Option<String>,
    /// Money between own accounts, and which account is on the other side.
    pub moved: bool,
    pub other: Option<String>,
}

#[derive(Debug, Default)]
pub struct Found {
    pub rows: Vec<Row>,
    pub openings: BTreeMap<String, Opening>,
    pub balances: HashMap<String, (Date, i64)>,
    /// Lines with an amount whose day nobody can read.
    pub undated: usize,
    /// Bookings of shares, which stay behind.
    pub trades: usize,
    /// Accounts that are only kept for their past.
    pub closed: HashSet<String>,
    pub room: Room,
}

impl Found {
    pub fn add(&mut self, row: Row) -> Result {
        self.make_room(&row)?;
        self.rows.push(row);
        Ok(())
    }

    /// Counts a row that is only added with the rest of its booking.
    pub fn make_room(&mut self, row: &Row) -> Result {
        let maybe = [&row.iban, &row.currency, &row.note, &row.other].into_iter().flatten().map(String::len).sum::<usize>();
        let label = row.label.as_ref().map_or(0, |l| l.group.len() + l.name.len());
        self.room.take(0, row.account.len() + maybe + label)?;
        self.room.entry(&row.entry)
    }
}

/// What an account held before its first booking.
#[derive(Debug, Default)]
pub struct Opening {
    pub amount: i64,
    pub iban: Option<String>,
    pub currency: Option<String>,
}

pub enum Read {
    Found(Found),
    Unclear(Unclear),
}

pub fn read(from: &str, bytes: &[u8], columns: Option<&HashMap<String, usize>>, today: Date) -> Result<Read> {
    if from == "tabelle" {
        return table(bytes, columns);
    }
    let read = match from {
        "finanzguru" => |bytes: &[u8], today| finanzguru(bytes, today),
        "wallet" => |bytes: &[u8], _| wallet(bytes),
        "ynab" => |bytes: &[u8], _| ynab(bytes),
        "moneymoney" => |bytes: &[u8], _| moneymoney(bytes),
        "outbank" => |bytes: &[u8], _| outbank(bytes),
        "monarch" => |bytes: &[u8], _| monarch(bytes),
        "securo" => |bytes: &[u8], _| securo(bytes),
        "firefly" => |bytes: &[u8], _| firefly(bytes),
        "finanzblick" => |bytes: &[u8], _| finanzblick(bytes),
        "moneymanager" => |bytes: &[u8], _| money_manager(bytes),
        "monefy" => |bytes: &[u8], _| monefy(bytes),
        "actual" => |bytes: &[u8], _| actual::read(bytes),
        "lexware" | "quicken" => |bytes: &[u8], _| qif::read(bytes),
        "banking4" => |bytes: &[u8], _| supa::read(bytes),
        "gnucash" => |bytes: &[u8], _| gnucash::read(bytes),
        "onemoney" => |bytes: &[u8], today| one_money(bytes, today),
        "moneytracker" => |bytes: &[u8], _| money_tracker(bytes),
        "sure" => |bytes: &[u8], today| sure::read(bytes, today),
        "cashew" => |bytes: &[u8], _| cashew::read(bytes),
        "ezbookkeeping" => |bytes: &[u8], _| ezbookkeeping(bytes),
        _ => return Err(Error::Invalid("app_unknown")),
    };
    read(bytes, today).map(Read::Found)
}

fn open(bytes: &[u8], needed: &[Names]) -> Result<Sheet> {
    match Sheet::open(bytes, needed)? {
        Opened::Sheet(sheet) => Ok(sheet),
        Opened::Unclear(_) => Err(Error::Invalid("file_unknown")),
    }
}

pub fn label(group: &str, name: &str) -> Option<Label> {
    let (group, name) = if name.is_empty() { ("", group) } else { (group, name) };
    (!name.is_empty()).then(|| Label { group: group.to_owned(), name: name.to_owned() })
}

pub fn first_named<'a>(names: impl IntoIterator<Item = &'a str>) -> &'a str {
    names.into_iter().find(|n| !n.is_empty()).unwrap_or_default()
}

/// Refuses what no account can hold, before anything is added to it.
pub fn payable(amount: i64) -> Result<i64> {
    if amount.unsigned_abs() > 10_000_000_000_000 { Err(Error::Invalid("amount_too_large")) } else { Ok(amount) }
}

/// The name, with a number behind it where an account before has the same one.
/// `taken` holds the last number of each name.
pub fn numbered(taken: &mut HashMap<String, usize>, name: &str) -> String {
    let mut number = taken.get(name).copied().unwrap_or(1);
    let mut free = name.to_owned();
    while taken.contains_key(&free) {
        number += 1;
        free = format!("{name} {number}");
    }
    taken.insert(name.to_owned(), number);
    taken.entry(free.clone()).or_insert(1);
    free
}

/// The currencies under each name, as some apps let accounts share one.
pub struct Purses(HashMap<String, BTreeSet<String>>);

impl Purses {
    pub fn of(accounts: impl Iterator<Item = (String, String)>) -> Purses {
        let mut purses: HashMap<String, BTreeSet<String>> = HashMap::new();
        for (name, currency) in accounts {
            purses.entry(name).or_default().insert(currency);
        }
        Purses(purses)
    }

    /// The name, with the currency behind it where only that tells the accounts apart.
    pub fn name(&self, account: &str, currency: &str) -> String {
        let several = self.0.get(account).is_some_and(|c| c.len() > 1);
        if several { format!("{account} {currency}").trim_end().to_owned() } else { account.to_owned() }
    }
}

/// The day for which a file without dates on its balances states them.
pub fn stated(rows: &[Row], today: Date) -> Date {
    rows.iter().map(|r| r.entry.day).filter(|day| *day <= today).max().unwrap_or(today)
}

/// One side of a move, as the account, its currency and what the move does to it.
type Side = (String, Option<String>, i64);

/// Both sides of a move that the file has in one line.
fn both_sides(day: Date, out: Side, back: Side, purpose: &str) -> [Row; 2] {
    let side = |(account, currency, amount): &Side, other: &Side| Row {
        account: account.clone(),
        currency: currency.clone(),
        entry: Entry { day, payee: other.0.clone(), purpose: purpose.to_owned(), amount: *amount, ..Entry::default() },
        moved: true,
        other: Some(other.0.clone()),
        ..Row::default()
    };
    [side(&out, &back), side(&back, &out)]
}

fn finanzguru(bytes: &[u8], today: Date) -> Result<Found> {
    let sheet = open(bytes, &[&["buchungstag"], &["referenzkonto"], &["betrag"], &["analyse-hauptkategorie"]])?;
    let days = sheet.days(&["buchungstag"], First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        // The parts of a divided booking follow as lines of their own.
        if line.get(&["split-typ"]) == "Original" {
            continue;
        }
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["betrag"])) else { continue };
        let account = line.some(&["name referenzkonto"]).or_else(|| line.some(&["referenzkonto"])).unwrap_or_default();
        // The newest line comes first.
        if let Some(balance) = line.cents(&["kontostand"])
            && day <= today
        {
            found.balances.entry(account.clone()).or_insert((day, balance));
        }
        found.add(Row {
            iban: iban(line.get(&["referenzkonto"])),
            currency: line.some(&["waehrung"]),
            entry: Entry {
                day,
                payee: line.get(&["beguenstigter/auftraggeber"]).to_owned(),
                purpose: line.get(&["verwendungszweck"]).to_owned(),
                iban: iban(line.get(&["iban beguenstigter/auftraggeber"])),
                amount,
                reference: line.some(&["buchungs-id"]),
                ..Entry::default()
            },
            label: label(line.get(&["analyse-hauptkategorie"]), line.get(&["analyse-unterkategorie"])),
            note: line.some(&["notiz"]),
            moved: line.get(&["analyse-umbuchung"]).eq_ignore_ascii_case("ja"),
            account,
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn wallet(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["account"], &["category"], &["amount"], &["type"], &["date"]])?;
    let days = sheet.days(&["date"], First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        // Wallet writes this word in the language of the app and the amount
        // without a sign.
        let amount = match line.get(&["type"]).to_lowercase().as_str() {
            "expense" | "expenses" | "ausgabe" | "ausgaben" | "gasto" => -amount.abs(),
            "income" | "einnahme" | "einnahmen" | "einkommen" | "ingreso" => amount.abs(),
            _ => return Err(Error::Invalid("file_unknown")),
        };
        let (category, note) = (line.get(&["category"]), line.get(&["note"]));
        let payee = first_named([line.get(&["payee"]), note, category]);
        found.add(Row {
            account: line.get(&["account"]).to_owned(),
            currency: line.some(&["currency"]),
            entry: Entry { day, payee: payee.to_owned(), amount, ..Entry::default() },
            label: label("", category),
            note: Some(note).filter(|n| *n != payee && !n.is_empty()).map(str::to_owned),
            moved: line.get(&["transfer"]).eq_ignore_ascii_case("true"),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn ynab(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["account"], &["date"], &["payee"], &["outflow"], &["inflow"]])?;
    let days = sheet.days(&["date"], First::Month);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(out), Some(back)) = (days.of(&line), line.cents(&["outflow"]), line.cents(&["inflow"])) else { continue };
        let account = line.get(&["account"]).to_owned();
        let (payee, amount) = (line.get(&["payee"]), back - out);
        if payee == "Starting Balance" {
            found.openings.entry(account).or_default().amount += amount;
            continue;
        }
        let other = payee.strip_prefix("Transfer : ").map(str::to_owned);
        found.add(Row {
            account,
            entry: Entry { day, payee: other.as_deref().unwrap_or(payee).to_owned(), amount, ..Entry::default() },
            label: label(line.get(&["category group"]), line.get(&["category"])),
            note: line.some(&["memo"]),
            moved: other.is_some(),
            other,
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn moneymoney(bytes: &[u8]) -> Result<Found> {
    const DAY: Names = &["datum", "date"];
    let sheet = open(bytes, &[DAY, &["kategorie", "category"], &["betrag", "amount"], &["verwendungszweck", "purpose"]])?;
    let days = sheet.days(DAY, First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["betrag", "amount"])) else { continue };
        let category = line.get(&["kategorie", "category"]);
        let (group, name) = category.rsplit_once('\\').unwrap_or(("", category));
        found.add(Row {
            currency: line.some(&["waehrung", "currency"]),
            entry: Entry {
                day,
                payee: line.get(&["name"]).to_owned(),
                purpose: line.get(&["verwendungszweck", "purpose"]).to_owned(),
                iban: iban(line.get(&["konto", "account"])),
                amount,
                ..Entry::default()
            },
            label: label(group, name),
            note: line.some(&["notiz", "note", "comment"]),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn outbank(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["account"], &["date"], &["amount"], &["reason"], &["category"]])?;
    let days = sheet.days(&["date"], First::Month);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        let account = line.get(&["account"]);
        found.add(Row {
            account: account.to_owned(),
            iban: iban(account),
            currency: line.some(&["currency"]),
            entry: Entry {
                day,
                payee: line.get(&["name"]).to_owned(),
                purpose: line.get(&["reason"]).to_owned(),
                iban: iban(line.get(&["number"])),
                amount,
                ..Entry::default()
            },
            label: label(line.get(&["category"]), line.get(&["subcategory"])),
            note: line.some(&["note"]),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn monarch(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["date"], &["merchant"], &["category"], &["account"], &["amount"]])?;
    let days = sheet.days(&["date"], First::Month);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        let category = line.get(&["category"]);
        found.add(Row {
            account: line.get(&["account"]).to_owned(),
            entry: Entry {
                day,
                payee: line.get(&["merchant"]).to_owned(),
                purpose: line.get(&["original statement"]).to_owned(),
                amount,
                reference: line.some(&["id"]),
                ..Entry::default()
            },
            label: label("", category),
            note: line.some(&["notes"]),
            moved: matches!(category, "Transfer" | "Credit Card Payment"),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn securo(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["date"], &["description"], &["amount"], &["type"], &["account"]])?;
    let days = sheet.days(&["date"], First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        if line.get(&["status"]) == "pending" {
            continue;
        }
        let amount = if line.get(&["type"]) == "debit" { -amount.abs() } else { amount.abs() };
        let purpose = line.get(&["description"]);
        let payee = first_named([line.get(&["payee_name"]), line.get(&["payee"]), purpose]);
        found.add(Row {
            account: line.get(&["account"]).to_owned(),
            currency: line.some(&["currency"]),
            entry: Entry { day, payee: payee.to_owned(), purpose: purpose.to_owned(), amount, ..Entry::default() },
            label: label("", line.get(&["category"])),
            note: line.some(&["notes"]),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn firefly(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["type"], &["amount"], &["date"], &["source_name"], &["destination_name"]])?;
    let days = sheet.days(&["date"], First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"]).map(i64::abs)) else { continue };
        let (source, destination) = (line.get(&["source_name"]), line.get(&["destination_name"]));
        let side = |out: bool| {
            let (own, other) = if out { (source, destination) } else { (destination, source) };
            let ibans: [Names; 2] = [&["source_iban"], &["destination_iban"]];
            let [own_iban, other_iban] = if out { ibans } else { [ibans[1], ibans[0]] };
            let id = line.some(&["journal_id"]);
            Row {
                account: own.to_owned(),
                iban: iban(line.get(own_iban)),
                currency: line.some(&["currency_code"]),
                entry: Entry {
                    day,
                    payee: other.to_owned(),
                    purpose: line.get(&["description"]).to_owned(),
                    iban: iban(line.get(other_iban)),
                    amount: if out { -amount } else { amount },
                    // Both sides of a transfer share the number.
                    reference: id.map(|id| if out { id } else { format!("{id}+") }),
                    ..Entry::default()
                },
                label: label("", line.get(&["category"])),
                note: line.some(&["notes"]),
                ..Row::default()
            }
        };
        let ours = |kind: Names| line.get(kind) == "Asset account";
        let mut opening = |out: bool| {
            let Row { account, iban, currency, entry, .. } = side(out);
            let opening = found.openings.entry(account).or_default();
            *opening = Opening { amount: opening.amount + entry.amount, iban, currency };
        };
        match line.get(&["type"]) {
            "Withdrawal" => found.add(side(true))?,
            "Deposit" => found.add(side(false))?,
            "Transfer" => {
                found.add(Row { moved: true, other: Some(destination.to_owned()), ..side(true) })?;
                found.add(Row { moved: true, other: Some(source.to_owned()), ..side(false) })?;
            }
            "Opening balance" => opening(!ours(&["destination_type"])),
            "Reconciliation" => found.add(Row { moved: true, ..side(!ours(&["destination_type"])) })?,
            _ => {}
        }
    }
    Ok(found)
}

fn finanzblick(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["buchungsdatum"], &["empfaenger"], &["betrag"], &["kategorie"], &["parentkategorie"]])?;
    let days = sheet.days(&["buchungsdatum"], First::Day);
    let mut found = Found::default();
    // The parts of divided bookings, by what they share with the whole.
    let mut parts: HashMap<(String, Date, String), Vec<i64>> = HashMap::new();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["betrag"])) else { continue };
        let (account, purpose) = (line.get(&["konto"]), line.get(&["verwendungszweck"]));
        let payee = first_named([line.get(&["empfaenger"]), line.get(&["abweichenderempfaenger"]), purpose]);
        if line.get(&["splitbuchung"]).eq_ignore_ascii_case("true") {
            parts.entry((account.to_owned(), day, payee.to_owned())).or_default().push(payable(amount)?);
        }
        found.add(Row {
            account: account.to_owned(),
            iban: iban(account),
            entry: Entry { day, payee: payee.to_owned(), purpose: purpose.to_owned(), iban: iban(line.get(&["iban"])), amount, ..Entry::default() },
            label: label(line.get(&["parentkategorie"]), line.get(&["kategorie"])),
            note: line.some(&["notiz"]),
            moved: line.get(&["umbuchung"]).eq_ignore_ascii_case("true"),
            ..Row::default()
        })?;
    }
    // The whole has a line of its own, marked as divided or not.
    let mut wholes: HashMap<_, i64> = HashMap::new();
    for (key, amounts) in parts {
        let sum: i64 = amounts.iter().sum();
        let marked = amounts.iter().find(|a| amounts.len() > 2 && sum == **a * 2);
        if amounts.len() > 1 {
            wholes.insert(key, marked.copied().unwrap_or(sum));
        }
    }
    found.rows.retain(|r| {
        let key = (r.account.clone(), r.entry.day, r.entry.payee.clone());
        let whole = wholes.get(&key) == Some(&r.entry.amount);
        if whole {
            wholes.remove(&key);
        }
        !whole
    });
    Ok(found)
}

fn money_manager(bytes: &[u8]) -> Result<Found> {
    const DAY: Names = &["date", "period"];
    const ACCOUNT: Names = &["account", "accounts"];
    const KIND: &str = "income/expense";
    let sheet = open(bytes, &[DAY, ACCOUNT, &["category"], &["amount"], &[KIND]])?;
    let days = sheet.days(DAY, First::Day);
    let kind = |line: &Line| line.get(&[KIND]).to_lowercase().replace('-', " ");
    // Only iPhones write a line for the account that gets the money.
    let both_sides = sheet.rows().any(|line| matches!(kind(&line).as_str(), "transfer in" | "eingehender transfer"));
    let mut found = Found::default();
    let mut in_main = vec![];
    // It is called after its currency.
    let main_column = sheet.left_of(KIND).and_then(|(name, column)| Some((rates::code(name)?, column)));
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        let kind = kind(&line);
        let sign = match kind.as_str() {
            "income" | "einkommen" | "income balance" | "transfer in" | "eingehender transfer" => 1,
            "expense" | "expenses" | "exp." | "ausgabe" | "expense balance" | "transfer out" | "ausgehender transfer" => -1,
            _ => return Err(Error::Invalid("file_unknown")),
        };
        let (account, category, sub, note) = (line.get(ACCOUNT), line.get(&["category"]), line.get(&["subcategory"]), line.get(&["note"]));
        let moved = kind.contains("transfer");
        let corrected = kind.ends_with("balance") || matches!(category, "Modified Bal." | "Bestand ändern");
        let side = |account: &str, other: &str, amount| Row {
            account: account.to_owned(),
            currency: line.some(&["currency"]),
            entry: Entry {
                day,
                payee: if moved { other } else { first_named([note, sub, category]) }.to_owned(),
                purpose: if moved { note } else { "" }.to_owned(),
                amount,
                ..Entry::default()
            },
            label: label(category, sub),
            note: line.some(&["description"]),
            moved: moved || corrected,
            other: moved.then(|| other.to_owned()),
            ..Row::default()
        };
        let main = main_column.as_ref().and_then(|(currency, column)| Some((currency.clone(), line.cents_at(*column)?)));
        found.add(side(account, category, sign * payable(amount)?))?;
        in_main.push(main.clone().map(|(currency, amount)| (currency, sign * amount)));
        if moved && !both_sides {
            found.add(side(category, account, amount))?;
            in_main.push(main);
        }
    }
    // An account holds one currency here. One with a mix is kept in the main one.
    let mut currencies: HashMap<&str, HashSet<&Option<String>>> = HashMap::new();
    for row in &found.rows {
        currencies.entry(&row.account).or_default().insert(&row.currency);
    }
    let mixed: HashSet<String> = currencies.into_iter().filter(|(_, all)| all.len() > 1).map(|(account, _)| account.to_owned()).collect();
    for (row, main) in found.rows.iter_mut().zip(in_main) {
        if let Some((currency, amount)) = main
            && mixed.contains(&row.account)
        {
            row.currency = Some(currency);
            row.entry.amount = amount;
        }
    }
    Ok(found)
}

fn monefy(bytes: &[u8]) -> Result<Found> {
    let sheet = open(bytes, &[&["date"], &["account"], &["category"], &["amount"], &["currency"], &["converted amount"]])?;
    let days = sheet.days(&["date"], First::Day);
    let mut found = Found::default();
    for line in sheet.rows() {
        let (Some(day), Some(amount)) = (days.of(&line), line.cents(&["amount"])) else { continue };
        let (account, category, currency) = (line.get(&["account"]).to_owned(), line.get(&["category"]), line.some(&["currency"]));
        let named = |before: &str| category.strip_prefix(before)?.strip_suffix('\'');
        if named("Initial balance '").is_some() {
            let opening = found.openings.entry(account).or_default();
            opening.amount += payable(amount)?;
            opening.currency = currency;
            continue;
        }
        let other = named("To '").or_else(|| named("From '"));
        let description = line.get(&["description"]);
        let payee = other.unwrap_or(first_named([description, category]));
        found.add(Row {
            account,
            currency,
            entry: Entry { day, payee: payee.to_owned(), amount, ..Entry::default() },
            label: label("", category),
            note: Some(description).filter(|d| *d != payee && !d.is_empty()).map(str::to_owned),
            moved: other.is_some(),
            other: other.map(str::to_owned),
            ..Row::default()
        })?;
    }
    Ok(found)
}

fn ezbookkeeping(bytes: &[u8]) -> Result<Found> {
    const FIRST: (Names, Names) = (&["account"], &["account currency"]);
    const SECOND: (Names, Names) = (&["account2"], &["account2 currency"]);
    let unknown = || Error::Invalid("file_unknown");
    let text = decode(bytes, MOST_DECODED)?;
    // No cell is quoted. A mark within a text has become a space instead.
    let mark = if text.lines().next().is_some_and(|head| head.contains('\t')) { '\t' } else { ',' };
    let mut table = cut(&text, mark, |cell| cell.trim().to_owned())?;
    let needed: [Names; 6] = [&["time"], &["type"], &["account"], &["account currency"], &["amount"], &["account2 amount"]];
    let sheet = Sheet::headed(&mut table, &needed).ok_or_else(unknown)?;
    let lines: Vec<Line> = sheet.rows().filter(|line| !line.is_blank()).collect();
    let named = lines.iter().flat_map(|line| [FIRST, SECOND].map(|(name, currency)| (line.get(name).to_owned(), line.get(currency).to_owned())));
    let purses = Purses::of(named.filter(|(name, _)| !name.is_empty()));
    let mut found = Found::default();
    for line in &lines {
        let amount = |names: Names| payable(decimal(line.get(names)).ok_or_else(unknown)?);
        let side = |(name, currency): (Names, Names), amount| (purses.name(line.get(name), line.get(currency)), line.some(currency), amount);
        let (kind, first) = (line.get(&["type"]), amount(&["amount"])?);
        let (account, currency, _) = side(FIRST, 0);
        if kind == "Balance Modification" {
            let opening = found.openings.entry(account).or_default();
            opening.amount += first;
            opening.currency = currency;
            continue;
        }
        let Some(day) = day(line.get(&["time"])) else {
            found.undated += 1;
            continue;
        };
        let (category, sub, text) = (line.get(&["category"]), line.get(&["sub category"]), line.get(&["description"]));
        let amount = match kind {
            "Income" => first,
            // One below zero is money that came back.
            "Expense" => -first,
            "Transfer" => {
                both_sides(day, side(FIRST, -first), side(SECOND, amount(&["account2 amount"])?), text).into_iter().try_for_each(|row| found.add(row))?;
                continue;
            }
            _ => return Err(unknown()),
        };
        found.add(Row {
            account,
            currency,
            entry: Entry { day, payee: first_named([text, sub, category]).to_owned(), amount, ..Entry::default() },
            label: label(category, if sub == category { "" } else { sub }),
            ..Row::default()
        })?;
    }
    Ok(found)
}

/// Every phone writes the heads and the kinds in its own language, so the
/// columns go by their place. The balances follow in a table of their own.
fn one_money(bytes: &[u8], today: Date) -> Result<Found> {
    const COLUMNS: [&str; 10] = ["day", "kind", "from", "to", "amount", "currency", "amount 2", "currency 2", "tags", "note"];
    const DAY: Names = &["day"];
    const AMOUNTS: [Names; 2] = [&["amount"], &["amount 2"]];
    let unknown = || Error::Invalid("file_unknown");
    let table = tables(bytes)?.into_iter().find(|t| t.first().is_some_and(|head| head.len() == COLUMNS.len())).ok_or_else(unknown)?;
    let mut rows: Vec<_> = table.into_iter().skip(1).filter(|row| row.iter().any(|cell| !cell.is_empty())).collect();
    let mut held = rows.split_off(rows.iter().position(|row| row.len() == 3).unwrap_or(rows.len()));
    if rows.iter().any(|row| row.len() != COLUMNS.len()) || held.iter().any(|row| row.len() != 3) || (rows.is_empty() && held.is_empty()) {
        return Err(unknown());
    }
    held.drain(..held.len().min(1));
    let (sheet, held) = (Sheet::placed(&COLUMNS, rows), Sheet::placed(&["name", "amount", "currency"], held));

    // Most files have a dot and up to twenty decimals, in which three digits
    // are no thousands.
    let written = || sheet.rows().flat_map(|line| AMOUNTS.map(|names| line.get(names))).chain(held.rows().map(|line| line.get(&["amount"])));
    let exact = written().all(|cell| cell.is_empty() || decimal(cell).is_some());
    let cents = |line: &Line, names: Names| payable(if exact { decimal(line.get(names)) } else { line.cents(names) }.ok_or_else(unknown)?);

    let lines: Vec<(Kind, Line)> = sheet.rows().map(|line| Some((Kind::of(line.get(&["kind"]))?, line))).collect::<Option<_>>().ok_or_else(unknown)?;
    let mut accounts: Vec<(&str, &str)> = held.rows().map(|line| (line.get(&["name"]), line.get(&["currency"]))).collect();
    for (kind, line) in &lines {
        if *kind != Kind::Income {
            accounts.push((line.get(&["from"]), line.get(&["currency"])));
        }
        if *kind == Kind::Transfer {
            accounts.push((line.get(&["to"]), line.get(&["currency 2"])));
        }
    }
    let known: HashSet<&str> = accounts.iter().map(|(name, _)| *name).collect();
    // An income has its account first in the files known so far. Where only the
    // second name is an account, the two stand the other way round.
    let turned = |kind: &Kind, line: &Line| *kind == Kind::Income && known.contains(line.get(&["to"])) && !known.contains(line.get(&["from"]));
    let sides = |turned: bool| {
        let (from, to): ([Names; 3], [Names; 3]) = ([&["from"], &["currency"], &["amount"]], [&["to"], &["currency 2"], &["amount 2"]]);
        if turned { (to, from) } else { (from, to) }
    };
    let incomes = lines.iter().filter(|(kind, _)| *kind == Kind::Income).map(|(kind, line)| {
        let ([name, currency, _], _) = sides(turned(kind, line));
        (line.get(name), line.get(currency))
    });
    let purses = Purses::of(accounts.iter().copied().chain(incomes).map(|(name, currency)| (name.to_owned(), currency.to_owned())));

    let days = sheet.days(DAY, First::Day);
    let mut found = Found::default();
    for (kind, line) in &lines {
        let (own, other) = sides(turned(kind, line));
        let side = |[name, currency, amount]: [Names; 3], sign: i64| -> Result<Side> {
            Ok((purses.name(line.get(name), line.get(currency)), line.some(currency), sign * cents(line, amount)?))
        };
        let (account, currency, amount) = side(own, if *kind == Kind::Income { 1 } else { -1 })?;
        let Some(day) = days.of(line) else {
            found.undated += 1;
            continue;
        };
        let note = line.get(&["note"]);
        if *kind == Kind::Transfer {
            both_sides(day, (account, currency, amount), side(other, 1)?, note).into_iter().try_for_each(|row| found.add(row))?;
            continue;
        }
        let (group, name) = nested(line.get(other[0]));
        found.add(Row {
            account,
            currency,
            entry: Entry { day, payee: first_named([note, name]).to_owned(), amount, ..Entry::default() },
            label: label(group, name),
            ..Row::default()
        })?;
    }

    let day = stated(&found.rows, today);
    let used: HashSet<String> = found.rows.iter().map(|r| r.account.clone()).collect();
    for line in held.rows() {
        let (currency, amount) = (line.get(&["currency"]), cents(&line, &["amount"])?);
        let name = purses.name(line.get(&["name"]), currency);
        // Two accounts of one name cannot be told apart in the bookings either.
        if used.contains(&name) {
            found.balances.entry(name).or_insert((day, 0)).1 += amount;
        } else {
            let opening = found.openings.entry(name).or_default();
            opening.amount += amount;
            opening.currency = line.some(&["currency"]);
        }
    }
    Ok(found)
}

#[derive(PartialEq)]
enum Kind {
    Expense,
    Income,
    Transfer,
}

impl Kind {
    fn of(word: &str) -> Option<Kind> {
        match word.to_lowercase().as_str() {
            "expense" | "ausgabe" | "ausgaben" | "расход" | "wydatek" => Some(Kind::Expense),
            "income" | "einnahme" | "einnahmen" | "einkommen" | "доход" | "dochód" | "przychód" => Some(Kind::Income),
            "transfer" | "überweisung" | "umbuchung" | "перевод" | "przelew" => Some(Kind::Transfer),
            _ => None,
        }
    }
}

/// `Kleidung (Schuhe)` is a category within another one. Both names may have
/// brackets of their own.
fn nested(category: &str) -> (&str, &str) {
    let mut depth = 0;
    for (at, c) in category.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let group = category[..at].trim_end();
            return if c == '(' && !group.is_empty() { (group, &category[at + 1..category.len() - 1]) } else { ("", category) };
        }
    }
    ("", category)
}

/// The names of its sheets and columns are in the language of the phone, so
/// both go by their place.
fn money_tracker(bytes: &[u8]) -> Result<Found> {
    const BOOKED: [&str; 11] =
        ["day", "category", "account", "main amount", "main currency", "amount", "currency", "paid amount", "paid currency", "tags", "note"];
    const MOVED: [&str; 8] = ["day", "from", "to", "amount", "currency", "amount 2", "currency 2", "note"];
    const DAY: Names = &["day"];
    let unknown = || Error::Invalid("file_unknown");
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err(unknown());
    }
    let sheets: [_; 3] = sheets(bytes, 4)?.try_into().map_err(|_| unknown())?;
    let placed = |(mut rows, columns): (Table, &[&str])| {
        // A title comes first, then the names of the columns.
        let head = rows.get(1).filter(|head| head.iter().filter(|cell| !cell.is_empty()).count() >= columns.len());
        head.is_some().then(|| Sheet::placed(columns, rows.split_off(2))).ok_or_else(unknown)
    };
    let [spent, earned, moved] = sheets;
    let (spent, earned, moved) = (placed((spent, &BOOKED))?, placed((earned, &BOOKED))?, placed((moved, &MOVED))?);
    let is_booked = |line: &Line| !line.is_blank();

    // What an account holds in its own currency is left out where that is the main one.
    let own = |line: &Line| -> (Names, Names) {
        if line.get(&["amount"]).is_empty() { (&["main amount"], &["main currency"]) } else { (&["amount"], &["currency"]) }
    };
    let back =
        |line: &Line| -> (Names, Names) { if line.get(&["amount 2"]).is_empty() { (&["amount"], &["currency"]) } else { (&["amount 2"], &["currency 2"]) } };
    let mut named: Vec<(&str, &str)> = spent.rows().chain(earned.rows()).map(|line| (line.get(&["account"]), line.get(own(&line).1))).collect();
    named.extend(moved.rows().flat_map(|line| [(line.get(&["from"]), line.get(&["currency"])), (line.get(&["to"]), line.get(back(&line).1))]));
    // The group of an account stands behind its name.
    let mut groups: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (account, _) in &named {
        groups.entry(account.split(" | ").next().unwrap_or_default()).or_default().insert(*account);
    }
    let short = |account: &str| {
        let name = account.split(" | ").next().unwrap_or_default();
        if groups.get(name).is_some_and(|g| g.len() > 1) { account.to_owned() } else { name.to_owned() }
    };
    let purses = Purses::of(named.iter().map(|(account, currency)| (short(account), (*currency).to_owned())));
    let side = |line: &Line, account: &str, (amount, currency): (Names, Names), sign: i64| -> Result<Side> {
        Ok((purses.name(&short(account), line.get(currency)), line.some(currency), sign * payable(line.cents(amount).ok_or_else(unknown)?)?))
    };

    let mut found = Found::default();
    for (sheet, sign) in [(&spent, -1), (&earned, 1)] {
        let days = sheet.days(DAY, First::Day);
        for line in sheet.rows().filter(is_booked) {
            let Some(day) = days.of(&line).or_else(|| counted(line.get(DAY))) else {
                found.undated += 1;
                continue;
            };
            let (account, currency, amount) = side(&line, line.get(&["account"]), own(&line), sign)?;
            let category = line.get(&["category"]);
            found.add(Row {
                account,
                currency,
                entry: Entry { day, payee: first_named([line.get(&["note"]), category]).to_owned(), amount, ..Entry::default() },
                label: label("", category),
                ..Row::default()
            })?;
        }
    }
    let days = moved.days(DAY, First::Day);
    for line in moved.rows().filter(is_booked) {
        let Some(day) = days.of(&line).or_else(|| counted(line.get(DAY))) else {
            found.undated += 1;
            continue;
        };
        let out = side(&line, line.get(&["from"]), (&["amount"], &["currency"]), -1)?;
        both_sides(day, out, side(&line, line.get(&["to"]), back(&line), 1)?, line.get(&["note"])).into_iter().try_for_each(|row| found.add(row))?;
    }
    Ok(found)
}

/// A day the way Excel counts them, where the cell is not marked as one. The
/// time may stand behind it as a fraction.
fn counted(cell: &str) -> Option<Date> {
    let days = cell.split([',', '.']).next()?.parse().ok().filter(|days| (1..100_000).contains(days))?;
    Some(days_later(date(1899, 12, 30), days))
}

const DAY: Names = &["day", "tag", "datum", "buchungstag", "buchungsdatum", "date", "booking date"];
const NAME: Names =
    &["name", "empfaenger", "auftraggeber", "beguenstigter", "beguenstigter/auftraggeber", "payee", "merchant", "haendler", "beschreibung", "description"];
const AMOUNT: Names = &["amount", "betrag", "umsatz", "betrag (eur)", "betrag (€)", "summe"];

/// A table somebody keeps by hand. Only day, name and amount have to be there.
fn table(bytes: &[u8], picked: Option<&HashMap<String, usize>>) -> Result<Read> {
    let sheet = match picked {
        Some(columns) if ["day", "name", "amount"].iter().all(|c| columns.contains_key(*c)) => Sheet::picked(bytes, columns)?,
        Some(_) => return Err(Error::Invalid("columns_unknown")),
        None => match Sheet::open(bytes, &[DAY, NAME, AMOUNT])? {
            Opened::Sheet(sheet) => sheet,
            Opened::Unclear(unclear) => return Ok(Read::Unclear(unclear)),
        },
    };
    let days = sheet.days(DAY, First::Day);
    let row = |line: Line| {
        let (day, amount) = (days.of(&line)?, line.cents(AMOUNT)?);
        Some(Row {
            account: line.get(&["account", "konto"]).to_owned(),
            currency: line.some(&["currency", "waehrung"]),
            entry: Entry {
                day,
                payee: line.get(NAME).to_owned(),
                purpose: line.get(&["purpose", "verwendungszweck"]).to_owned(),
                iban: iban(line.get(&["iban"])),
                amount,
                ..Entry::default()
            },
            label: label(line.get(&["category", "kategorie"]), line.get(&["sub", "unterkategorie", "subcategory"])),
            note: line.some(&["note", "notiz", "notizen", "notes", "kommentar"]),
            ..Row::default()
        })
    };
    let undated = sheet.rows().filter(|line| days.of(line).is_none() && line.cents(AMOUNT).is_some_and(|amount| amount != 0)).count();
    let mut found = Found { undated, ..Found::default() };
    sheet.rows().filter_map(row).try_for_each(|row| found.add(row))?;
    Ok(Read::Found(found))
}
