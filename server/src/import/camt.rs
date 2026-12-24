use quick_xml::Reader;
use quick_xml::events::Event;

use super::{cents, day};
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};

#[derive(Default)]
struct Node {
    name: String,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    fn at(&self, path: &str) -> Option<&Node> {
        path.split('/').try_fold(self, |node, name| node.children.iter().find(|c| c.name == name))
    }

    fn text(&self, path: &str) -> Option<&str> {
        self.at(path).map(|n| n.text.trim()).filter(|t| !t.is_empty())
    }

    fn signed(&self) -> Option<i64> {
        let amount = cents(self.text("Amt")?)?;
        Some(if self.text("CdtDbtInd")? == "DBIT" { -amount } else { amount })
    }

    fn day(&self) -> Option<jiff::civil::Date> {
        day(self.text("Dt").or(self.text("DtTm"))?)
    }
}

pub fn read(text: &str) -> Result<Vec<Statement>> {
    let root = tree(text).ok_or(Error::Invalid("file_unknown"))?;
    let document = root.at("Document").ok_or(Error::Invalid("file_unknown"))?;
    let statements = document.children.iter().flat_map(|kind| kind.children.iter()).filter(|n| matches!(n.name.as_str(), "Stmt" | "Rpt"));
    let list: Vec<Statement> = statements.map(statement).filter(|s| !s.entries.is_empty()).collect();
    if list.is_empty() { Err(Error::Invalid("file_empty")) } else { Ok(list) }
}

fn statement(node: &Node) -> Statement {
    let closing = node.all("Bal").filter(|b| b.text("Tp/CdOrPrtry/Cd") == Some("CLBD"));
    let balances = closing.filter_map(|b| Some((b.at("Dt")?.day()?, b.signed()?)));
    Statement {
        iban: node.text("Acct/Id/IBAN").map(str::to_owned),
        entries: node.all("Ntry").filter_map(entry).collect(),
        balance: balances.max_by_key(|b| b.0),
        ..Statement::default()
    }
}

fn entry(node: &Node) -> Option<Entry> {
    let state = node.text("Sts/Cd").or(node.text("Sts"));
    if state == Some("PDNG") {
        return None;
    }
    let amount = node.signed()?;
    let details = node.at("NtryDtls/TxDtls");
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
        raw: None,
    })
}

fn tree(text: &str) -> Option<Node> {
    let mut reader = Reader::from_str(text);
    let mut open = vec![Node::default()];
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => open.push(Node { name: e.local_name().as_ref().to_owned(), ..Node::default() }),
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
    fn other_xml_is_turned_down() {
        assert!(matches!(read("<html><body/></html>"), Err(Error::Invalid("file_unknown"))));
    }
}
