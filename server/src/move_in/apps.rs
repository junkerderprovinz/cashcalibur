//! The files other finance apps write.

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;

use super::sheet::{First, Line, Names, Opened, Sheet, Unclear};
use crate::error::{Error, Result};
use crate::import::iban;
use crate::intake::Entry;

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

fn label(group: &str, name: &str) -> Option<Label> {
    let (group, name) = if name.is_empty() { ("", group) } else { (group, name) };
    (!name.is_empty()).then(|| Label { group: group.to_owned(), name: name.to_owned() })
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
        found.rows.push(Row {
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
        });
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
        let payee = [line.get(&["payee"]), note, category].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        found.rows.push(Row {
            account: line.get(&["account"]).to_owned(),
            currency: line.some(&["currency"]),
            entry: Entry { day, payee: payee.to_owned(), amount, ..Entry::default() },
            label: label("", category),
            note: Some(note).filter(|n| *n != payee && !n.is_empty()).map(str::to_owned),
            moved: line.get(&["transfer"]).eq_ignore_ascii_case("true"),
            ..Row::default()
        });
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
        found.rows.push(Row {
            account,
            entry: Entry { day, payee: other.as_deref().unwrap_or(payee).to_owned(), amount, ..Entry::default() },
            label: label(line.get(&["category group"]), line.get(&["category"])),
            note: line.some(&["memo"]),
            moved: other.is_some(),
            other,
            ..Row::default()
        });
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
        found.rows.push(Row {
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
        });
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
        found.rows.push(Row {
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
        });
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
        found.rows.push(Row {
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
        });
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
        let payee = [line.get(&["payee_name"]), line.get(&["payee"]), purpose].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        found.rows.push(Row {
            account: line.get(&["account"]).to_owned(),
            currency: line.some(&["currency"]),
            entry: Entry { day, payee: payee.to_owned(), purpose: purpose.to_owned(), amount, ..Entry::default() },
            label: label("", line.get(&["category"])),
            note: line.some(&["notes"]),
            ..Row::default()
        });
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
            "Withdrawal" => found.rows.push(side(true)),
            "Deposit" => found.rows.push(side(false)),
            "Transfer" => {
                found.rows.push(Row { moved: true, other: Some(destination.to_owned()), ..side(true) });
                found.rows.push(Row { moved: true, other: Some(source.to_owned()), ..side(false) });
            }
            "Opening balance" => opening(!ours(&["destination_type"])),
            "Reconciliation" => found.rows.push(Row { moved: true, ..side(!ours(&["destination_type"])) }),
            _ => {}
        }
    }
    Ok(found)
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
    Ok(Read::Found(Found { rows: sheet.rows().filter_map(row).collect(), undated, ..Found::default() }))
}
