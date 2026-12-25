use quick_xml::Reader;
use quick_xml::events::Event;

use super::node::{DEEPEST, Node};
use super::{account, day, decimal};
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};

/// The attribute is kept as if it were an element.
const CURRENCY: &str = "Amt/@Ccy";

impl Node {
    fn signed(&self) -> Option<i64> {
        let amount = decimal(self.text("Amt")?)?;
        Some(if self.text("CdtDbtInd")? == "DBIT" { -amount } else { amount })
    }

    /// A time zone may stand right behind the ten characters of the day.
    fn day(&self) -> Option<jiff::civil::Date> {
        day(self.text("Dt").or(self.text("DtTm"))?.get(..10)?)
    }
}

pub fn read(text: &str) -> Result<Vec<Statement>> {
    let root = tree(text).ok_or(Error::Invalid("file_unknown"))?;
    let document = root.at("Document").ok_or(Error::Invalid("file_unknown"))?;
    let statements = document.children.iter().flat_map(|kind| kind.children.iter()).filter(|n| matches!(n.name.as_str(), "Stmt" | "Rpt"));
    let mut list = statements.map(statement).collect::<Result<Vec<_>>>()?;
    list.retain(|s| !s.entries.is_empty());
    if list.is_empty() { Err(Error::Invalid("file_empty")) } else { Ok(list) }
}

fn statement(node: &Node) -> Result<Statement> {
    let closing = node.all("Bal").filter(|b| b.text("Tp/CdOrPrtry/Cd") == Some("CLBD"));
    let balances = closing.filter_map(|b| Some((b.at("Dt")?.day()?, b.signed()?)));
    let mut currencies = node.all("Ntry").filter_map(|e| e.text(CURRENCY));
    let currency = currencies.next();
    if currencies.any(|c| Some(c) != currency) {
        return Err(Error::Invalid("currency_mixed"));
    }
    Ok(Statement {
        iban: node.text("Acct/Id/IBAN").or(node.text("Acct/Id/Othr/Id")).map(account),
        currency: currency.map(str::to_owned),
        entries: node.all("Ntry").flat_map(booked).collect(),
        balance: balances.max_by_key(|b| b.0),
        ..Statement::default()
    })
}

/// A collective order becomes as many bookings as it has parts.
fn booked(node: &Node) -> Vec<Entry> {
    if node.text("Sts/Cd").or(node.text("Sts")) == Some("PDNG") {
        return vec![];
    }
    let Some(amount) = node.signed() else { return vec![] };
    let parts: Vec<&Node> = node.all("NtryDtls").flat_map(|d| d.all("TxDtls")).collect();
    if parts.len() < 2 {
        return entry(node, parts.first().copied(), amount).into_iter().collect();
    }
    let amounts: Option<Vec<i64>> = parts.iter().map(|p| part_of(p, amount)).collect();
    match amounts.filter(|a| a.iter().sum::<i64>() == amount) {
        Some(amounts) => {
            let entries = parts.iter().zip(amounts).filter_map(|(part, amount)| entry(node, Some(part), amount));
            entries.zip(1..).map(|(e, n)| Entry { reference: e.reference.map(|r| format!("{r} {n}")), ..e }).collect()
        }
        // Naming one of the recipients would give it the money of all.
        None => entry(node, None, amount).into_iter().collect(),
    }
}

/// What one part of an order moved. It goes the way of the whole unless it says
/// otherwise.
fn part_of(details: &Node, whole: i64) -> Option<i64> {
    let amount = ["Amt", "AmtDtls/TxAmt/Amt", "AmtDtls/InstdAmt/Amt"].iter().find_map(|path| details.text(path))?;
    let out = details.text("CdtDbtInd").map_or(whole < 0, |way| way == "DBIT");
    decimal(amount).map(|a| if out { -a } else { a })
}

fn entry(node: &Node, details: Option<&Node>, amount: i64) -> Option<Entry> {
    let find = |path: &str| details.and_then(|d| d.text(path));
    let other = if amount < 0 { "Cdtr" } else { "Dbtr" };
    let purpose = details.and_then(|d| d.at("RmtInf")).map(|r| r.all("Ustrd").map(|u| u.text.as_str()).collect::<String>()).unwrap_or_default();
    let purpose = purpose.trim().to_owned();
    let name = find(&format!("RltdPties/{other}/Pty/Nm")).or(find(&format!("RltdPties/{other}/Nm")));
    let payee = name.or(Some(purpose.as_str()).filter(|p| !p.is_empty())).or(node.text("AddtlNtryInf")).unwrap_or_default().to_owned();
    Some(Entry {
        day: node.at("BookgDt").or(node.at("ValDt"))?.day()?,
        payee,
        iban: find(&format!("RltdPties/{other}Acct/Id/IBAN")).map(str::to_owned),
        amount,
        reference: node.text("AcctSvcrRef").filter(|r| *r != "NONREF").map(str::to_owned),
        purpose,
        nameless: name.is_none(),
        ..Entry::default()
    })
}

fn tree(text: &str) -> Option<Node> {
    let mut reader = Reader::from_str(text);
    let mut open = vec![Node::default()];
    while open.len() < DEEPEST {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                let currency = e.try_get_attribute("Ccy").ok()?.map(|a| Node { name: "@Ccy".into(), text: a.value.into_owned(), ..Node::default() });
                open.push(Node { name: e.local_name().as_ref().to_owned(), children: currency.into_iter().collect(), ..Node::default() });
            }
            Event::Text(t) => open.last_mut()?.text.push_str(&t),
            Event::GeneralRef(r) => {
                let resolved = r.resolve_char_ref().ok()?.map(String::from).or_else(|| quick_xml::escape::resolve_predefined_entity(&r).map(str::to_owned));
                open.last_mut()?.text.push_str(&resolved?);
            }
            Event::End(_) => {
                let done = open.pop()?;
                open.last_mut()?.children.push(done);
            }
            Event::Eof => return (open.len() == 1).then(|| open.pop()).flatten(),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const FILE: &str = r#"<?xml version="1.0"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
        <Acct><Id><IBAN>DE02120300000000202051</IBAN></Id></Acct>
        <Bal><Tp><CdOrPrtry><Cd>PRCD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">1.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-01</Dt></Dt></Bal>
        <Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">1245.87</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-22</Dt></Dt></Bal>
        <Ntry><Amt Ccy="EUR">84.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><Dt>2026-12-21</Dt></BookgDt><AcctSvcrRef>R1</AcctSvcrRef>
          <NtryDtls><TxDtls><RltdPties><Cdtr><Pty><Nm>Strom &amp; Gas</Nm></Pty></Cdtr><CdtrAcct><Id><IBAN>DE89370400440532013000</IBAN></Id></CdtrAcct></RltdPties>
          <RmtInf><Ustrd>Abschlag </Ustrd><Ustrd>Dezember</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>
        <Ntry><Amt Ccy="EUR">5.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>PDNG</Cd></Sts><BookgDt><Dt>2026-12-22</Dt></BookgDt></Ntry>
        </Stmt></BkToCstmrStmt></Document>"#;

    #[test]
    fn booked_entries_and_the_closing_balance() {
        let s = &read(FILE).unwrap()[0];
        assert_eq!(s.balance, Some((date(2026, 12, 22), 124587)));
        assert_eq!(s.entries.len(), 1);
        let e = &s.entries[0];
        assert_eq!((e.payee.as_str(), e.amount, e.reference.as_deref()), ("Strom & Gas", -8400, Some("R1")));
        assert_eq!(e.purpose, "Abschlag Dezember");
    }

    #[test]
    fn a_time_zone_behind_the_day_does_no_harm() {
        for day in ["2026-12-21+01:00", "2026-12-21Z"] {
            let s = &read(&FILE.replace("2026-12-21", day)).unwrap()[0];
            assert_eq!(s.entries[0].day, date(2026, 12, 21));
        }
    }

    #[test]
    fn entries_in_two_currencies_are_turned_down() {
        let file = FILE.replace(r#"Ccy="EUR">5.00"#, r#"Ccy="CHF">5.00"#);
        assert!(matches!(read(&file), Err(Error::Invalid("currency_mixed"))));
    }

    #[test]
    fn other_xml_is_turned_down() {
        assert!(matches!(read("<html><body/></html>"), Err(Error::Invalid("file_unknown"))));
    }
}
