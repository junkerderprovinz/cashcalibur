//! SUPA, the format in which Banking4 hands over its bookings. It comes with
//! commas, with tabs or as JSON, and the columns are the same in all three.

use std::collections::HashMap;
use std::fmt;

use jiff::civil::Date;
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};

use super::apps::{Found, Opening, Purses, Row, first_named, label, payable};
use super::json::{self, Cell};
use super::sheet::{Line, Names, Opened, Sheet, cut};
use crate::error::{Error, Result};
use crate::import::room::{MOST_CELLS, MOST_DECODED};
use crate::import::{day, decimal, decode, iban};
use crate::intake::Entry;

const FIELDS: [&str; 21] = [
    "Id",
    "AcctId",
    "OwnrAcctCcy",
    "OwnrAcctIBAN",
    "OwnrAcctNo",
    "BookgDt",
    "ValDt",
    "Amt",
    "AmtCcy",
    "CdtDbtInd",
    "RmtInf",
    "BookgTxt",
    "RmtdNm",
    "RmtdUltmtNm",
    "RmtdAcctIBAN",
    "BookgSts",
    "BtchBookg",
    "BtchId",
    "Category",
    "Notes",
    "TxDt",
];

const NEEDED: [Names; 3] = [&["bookgdt"], &["amt"], &["cdtdbtind"]];

/// An account by its IBAN, or else by the number it has at its bank.
const ACCOUNT: Names = &["ownracctiban"];
const NUMBER: Names = &["ownracctno"];

pub fn read(bytes: &[u8]) -> Result<Found> {
    let unknown = || Error::Invalid("file_unknown");
    let text = decode(bytes, MOST_DECODED)?;
    match text.trim_start().chars().next() {
        Some('[') => {
            json::must_fit(bytes, MOST_CELLS / FIELDS.len())?;
            found(&sheet_of(serde_json::from_str(&text).map_err(|_| unknown())?)?)
        }
        Some('{') => {
            json::must_fit(bytes, MOST_CELLS / FIELDS.len())?;
            serde_json::from_str::<Statement>(&text).map_err(|_| unknown())?.found()
        }
        _ if text.lines().next().is_some_and(|head| head.contains('\t')) => {
            found(&Sheet::headed(&mut cut(&text, '\t', unescaped)?, &NEEDED).ok_or_else(unknown)?)
        }
        _ => match Sheet::open(bytes, &NEEDED)? {
            Opened::Sheet(sheet) => found(&sheet),
            Opened::Unclear(_) => Err(unknown()),
        },
    }
}

/// With tabs there are no quotes, and a backslash stands before what would
/// break the line.
fn unescaped(cell: &str) -> String {
    let mut text = String::with_capacity(cell.len());
    let mut chars = cell.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => text.push('\t'),
            Some('n') => text.push('\n'),
            Some('r') => text.push('\r'),
            Some('0') | None => {}
            Some('u') => {
                let code: String = chars.by_ref().take(4).collect();
                text.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
            }
            Some(other) => text.push(other),
        }
    }
    text.trim().to_owned()
}

/// A booking of the JSON file as the cells of a row.
struct Cells(Vec<String>);

impl<'de> Deserialize<'de> for Cells {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Cells, D::Error> {
        deserializer.deserialize_map(OfFields)
    }
}

struct OfFields;

impl<'de> Visitor<'de> for OfFields {
    type Value = Cells;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a booking")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> std::result::Result<Cells, M::Error> {
        let mut cells = vec![String::new(); FIELDS.len()];
        while let Some(key) = map.next_key::<String>()? {
            match FIELDS.iter().position(|f| *f == key) {
                Some(at) => cells[at] = map.next_value::<Cell>()?.0,
                None => drop(map.next_value::<IgnoredAny>()?),
            }
        }
        Ok(Cells(cells))
    }
}

fn sheet_of(entries: Vec<Cells>) -> Result<Sheet> {
    let columns = FIELDS.map(str::to_lowercase);
    Ok(Sheet::placed(&columns.each_ref().map(String::as_str), entries.into_iter().map(|e| e.0).collect()))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Statement {
    acct: Account,
    #[serde(default)]
    bals: Vec<Balance>,
    #[serde(default)]
    ntrys: Vec<Cells>,
}

#[derive(Deserialize)]
struct Account {
    #[serde(rename = "AcctIBAN", default)]
    iban: Cell,
    #[serde(rename = "AcctNo", default)]
    number: Cell,
    #[serde(rename = "AcctCcy", default)]
    currency: Cell,
}

#[derive(Deserialize)]
struct Balance {
    #[serde(rename = "BalTpCd")]
    kind: String,
    #[serde(rename = "BalAmt")]
    amount: Cell,
    #[serde(rename = "BalCdtDbtInd")]
    way: String,
    #[serde(rename = "BalDt")]
    day: Date,
}

impl Statement {
    /// The bookings leave out the account, which stands above them.
    fn found(self) -> Result<Found> {
        let name = first_named([self.acct.iban.0.as_str(), &self.acct.number.0]).to_owned();
        let currency = Some(self.acct.currency.0).filter(|c| !c.is_empty());
        let mut found = found(&sheet_of(self.ntrys)?)?;
        for row in &mut found.rows {
            row.account.clone_from(&name);
            row.iban = iban(&name);
            row.currency = row.currency.take().or_else(|| currency.clone());
            found.room.take(0, 2 * name.len() + row.currency.as_ref().map_or(0, String::len))?;
        }
        let closing = self.bals.iter().filter(|b| b.kind == "CLBD").max_by_key(|b| b.day);
        if let Some(balance) = closing {
            let amount = signed(&balance.amount.0, &balance.way)?;
            if found.rows.is_empty() {
                found.openings.insert(name.clone(), Opening { amount, iban: iban(&name), currency });
            } else {
                found.balances.insert(name, (balance.day, amount));
            }
        }
        Ok(found)
    }
}

fn signed(amount: &str, way: &str) -> Result<i64> {
    let amount = payable(decimal(amount).ok_or(Error::Invalid("file_unknown"))?)?;
    match way {
        "CRDT" => Ok(amount),
        "DBIT" => Ok(-amount),
        _ => Err(Error::Invalid("file_unknown")),
    }
}

fn found(sheet: &Sheet) -> Result<Found> {
    let mut found = Found::default();
    let name = |line: &Line| first_named([line.get(ACCOUNT), line.get(NUMBER), line.get(&["acctid"])]).to_owned();
    let currency = |line: &Line| first_named([line.get(&["ownracctccy"]), line.get(&["amtccy"])]).to_owned();
    // A line that is no booking yet is only a notice.
    let booked: Vec<Line> = sheet.rows().filter(|line| matches!(line.get(&["bookgsts"]), "" | "BOOK") && !line.is_blank()).collect();
    let purses = Purses::of(booked.iter().map(|line| (name(line), currency(line))));

    let mut amounts = booked.iter().map(|line| signed(line.get(&["amt"]), line.get(&["cdtdbtind"]))).collect::<Result<Vec<_>>>()?;
    leave_out_parts(&booked, &mut amounts);

    for (line, amount) in booked.iter().zip(amounts) {
        let Some(day) = day(line.get(&["bookgdt"])).or_else(|| day(line.get(&["valdt"]))) else {
            found.undated += usize::from(amount != 0);
            continue;
        };
        let (named, purpose) = (first_named([line.get(&["rmtdnm"]), line.get(&["rmtdultmtnm"])]), line.get(&["rmtinf"]));
        let category = line.get(&["category"]);
        let (group, leaf) = category.rsplit_once(':').unwrap_or(("", category));
        found.add(Row {
            account: purses.name(&name(line), &currency(line)),
            iban: iban(line.get(ACCOUNT)),
            currency: Some(currency(line)).filter(|c| !c.is_empty()),
            entry: Entry {
                day,
                payee: first_named([named, purpose, line.get(&["bookgtxt"])]).to_owned(),
                purpose: purpose.to_owned(),
                iban: iban(line.get(&["rmtdacctiban"])),
                amount,
                reference: line.some(&["id"]),
                nameless: named.is_empty(),
                ..Entry::default()
            },
            label: label(group, leaf),
            note: line.some(&["notes"]),
            ..Row::default()
        })?;
    }
    Ok(found)
}

/// The parts of a booking follow it with amounts of their own, so the whole
/// keeps only what they leave open. Parts may also come without a whole, and
/// count for themselves then.
fn leave_out_parts(booked: &[Line], amounts: &mut [i64]) {
    let mut wholes: HashMap<&str, usize> = HashMap::new();
    let mut nameless = None;
    for (i, line) in booked.iter().enumerate() {
        match line.get(&["btchbookg"]).to_lowercase().as_str() {
            "true" => match line.get(&["id"]) {
                "" => nameless = Some(i),
                id => drop(wholes.insert(id, i)),
            },
            "false" => {
                let of = line.get(&["btchid"]);
                if let Some(whole) = if of.is_empty() { nameless } else { wholes.get(of).copied() } {
                    amounts[whole] -= amounts[i];
                }
            }
            _ => nameless = None,
        }
    }
}
