//! OFX. Since version 2 it is XML, before that SGML in which only the elements
//! around others are closed.

use std::collections::HashSet;

use jiff::civil::Date;

use super::node::{self, DEEPEST, Node};
use super::room::Room;
use super::{account, cents, decimal, safe_reference};
use crate::error::{Error, Result};
use crate::intake::{Entry, Statement};

pub fn read(text: &str, room: &mut Room) -> Result<Vec<Statement>> {
    node::must_fit(text)?;
    let root = tree(text).ok_or(Error::Invalid("file_unknown"))?;
    let mut found = vec![];
    root.within(&["STMTRS", "CCSTMTRS", "INVSTMTRS"], &mut found);
    let mut list = found.into_iter().map(|s| statement(s, room)).collect::<Result<Vec<_>>>()?;
    list.retain(|s| !s.entries.is_empty());
    if list.is_empty() { Err(Error::Invalid("file_empty")) } else { Ok(list) }
}

fn statement(node: &Node, room: &mut Room) -> Result<Statement> {
    let number = ["BANKACCTFROM/ACCTID", "CCACCTFROM/ACCTID", "INVACCTFROM/ACCTID"].iter().find_map(|path| node.text(path));
    let mut booked = vec![];
    node.within(&["STMTTRN"], &mut booked);
    let entries: Vec<Entry> = booked.into_iter().filter_map(entry).collect();
    entries.iter().try_for_each(|e| room.entry(e))?;
    let balance = node.at("LEDGERBAL").and_then(|b| Some((day(b.text("DTASOF")?)?, amount(b.text("BALAMT")?)?)));
    let currency = node.text("CURDEF").map(str::to_owned);
    Ok(Statement { iban: number.map(account), currency, entries, balance, ..Statement::default() })
}

fn entry(node: &Node) -> Option<Entry> {
    let (day, amount) = (day(node.text("DTPOSTED")?)?, amount(node.text("TRNAMT")?)?);
    let name = node.text("NAME").or(node.text("PAYEE/NAME")).or(node.text("EXTDNAME"));
    let memo = node.text("MEMO");
    Some(Entry {
        day,
        payee: name.or(memo).unwrap_or_default().to_owned(),
        purpose: memo.filter(|_| name.is_some()).unwrap_or_default().to_owned(),
        iban: node.text("BANKACCTTO/ACCTID").or(node.text("CCACCTTO/ACCTID")).map(account),
        amount,
        reference: node.text("FITID").map(|id| safe_reference(id, day, amount)),
        nameless: name.is_none(),
        ..Entry::default()
    })
}

/// The time zone behind it is that of the bank, so the day is right as it
/// stands.
fn day(text: &str) -> Option<Date> {
    Date::strptime("%Y%m%d", text.get(..8)?).ok()
}

/// The standard allows a comma for the decimals and forbids separators for
/// thousands, which some banks write all the same.
fn amount(text: &str) -> Option<i64> {
    decimal(&text.replace(',', ".")).or_else(|| cents(text))
}

fn tree(text: &str) -> Option<Node> {
    let closed: HashSet<&str> = text.split("</").skip(1).filter_map(|rest| rest.split_once('>')).map(|(name, _)| name.trim()).collect();
    let mut open = vec![Node::default()];
    for part in text.split('<').skip(1) {
        let Some((tag, value)) = part.split_once('>') else { continue };
        if let Some(name) = tag.strip_prefix('/') {
            if let Some(at) = open.iter().skip(1).rposition(|n| n.name.eq_ignore_ascii_case(name.trim())) {
                close(&mut open, at + 1);
            }
            continue;
        }
        let name = tag.trim();
        let node = Node { name: name.to_ascii_uppercase(), text: unescaped(value.trim()), children: vec![] };
        if node.text.is_empty() && closed.contains(name) {
            open.push(node);
            if open.len() > DEEPEST {
                return None;
            }
        } else if let Some(parent) = open.last_mut() {
            parent.children.push(node);
        }
    }
    close(&mut open, 1);
    open.pop()
}

/// Puts the open elements from this depth on into their parents.
fn close(open: &mut Vec<Node>, depth: usize) {
    while open.len() > depth {
        if let Some(done) = open.pop()
            && let Some(parent) = open.last_mut()
        {
            parent.children.push(done);
        }
    }
}

fn unescaped(text: &str) -> String {
    quick_xml::escape::unescape(text).map_or_else(|_| text.to_owned(), |t| t.into_owned())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn read(text: &str) -> Result<Vec<Statement>> {
        super::read(text, &mut Room::default())
    }

    const OLD: &str = "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\n\r\n<OFX><SIGNONMSGSRSV1><SONRS><STATUS><CODE>0<SEVERITY>INFO</STATUS><LANGUAGE>ENG</SONRS></SIGNONMSGSRSV1>
<BANKMSGSRSV1><STMTTRNRS><TRNUID>1<STMTRS><CURDEF>USD
<BANKACCTFROM><BANKID>121000358<ACCTID>999888777<ACCTTYPE>CHECKING</BANKACCTFROM>
<BANKTRANLIST><DTSTART>20261201<DTEND>20261222
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261203120000.000[-5:EST]<TRNAMT>-42.5<FITID>1<NAME>Barnes & Noble<MEMO></STMTTRN>
<STMTTRN><TRNTYPE>XFER<DTPOSTED>20261204<TRNAMT>+1000<FITID>2<NAME>SAVINGS<BANKACCTTO><BANKID>121000358<ACCTID>111<ACCTTYPE>SAVINGS</BANKACCTTO><MEMO>Rent &amp; food</STMTTRN>
</BANKTRANLIST>
<BANKTRANLISTP><DTASOF>20261222<STMTTRNP><TRNTYPE>POS<DTTRAN>20261222<TRNAMT>-9<NAME>Kiosk</STMTTRNP></BANKTRANLISTP>
<LEDGERBAL><BALAMT>1957.50<DTASOF>20261222</LEDGERBAL><AVAILBAL><BALAMT>1948.50<DTASOF>20261222</AVAILBAL>
</STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

    const NEW: &str = r#"<?xml version="1.0"?><?OFX OFXHEADER="200" VERSION="220"?>
<OFX><CREDITCARDMSGSRSV1><CCSTMTTRNRS><CCSTMTRS><CURDEF>EUR</CURDEF><CCACCTFROM><ACCTID>4111</ACCTID></CCACCTFROM><BANKTRANLIST>
<STMTTRN><TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>20261203</DTPOSTED><TRNAMT>-1234,56</TRNAMT><FITID>a</FITID><PAYEE><NAME>Möbel</NAME><CITY>Köln</CITY></PAYEE><MEMO></MEMO></STMTTRN>
</BANKTRANLIST><LEDGERBAL><BALAMT>-1234,56</BALAMT><DTASOF>20261210</DTASOF></LEDGERBAL></CCSTMTRS></CCSTMTTRNRS></CREDITCARDMSGSRSV1></OFX>"#;

    #[test]
    fn sgml_without_closing_tags() {
        let s = &read(OLD).unwrap()[0];
        assert_eq!((s.iban.as_deref(), s.balance), (Some("999888777"), Some((date(2026, 12, 22), 195750))));
        assert_eq!(s.currency.as_deref(), Some("USD"));
        assert_eq!(s.entries.len(), 2, "pending bookings wait until they are booked");
        let [a, b] = &s.entries[..] else { panic!() };
        assert_eq!((a.day, a.payee.as_str(), a.amount), (date(2026, 12, 3), "Barnes & Noble", -4250));
        assert_eq!((b.iban.as_deref(), b.purpose.as_str(), b.amount), (Some("111"), "Rent & food", 100000));
    }

    #[test]
    fn xml_with_a_decimal_comma() {
        let s = &read(NEW).unwrap()[0];
        assert_eq!((s.iban.as_deref(), s.balance), (Some("4111"), Some((date(2026, 12, 10), -123456))));
        assert_eq!((s.entries[0].payee.as_str(), s.entries[0].amount), ("Möbel", -123456));
    }

    #[test]
    fn numbers_that_start_again_in_every_file_do_not_hide_bookings() {
        let other = OLD.replace("20261203120000", "20261213120000");
        assert_ne!(read(OLD).unwrap()[0].entries[0].reference, read(&other).unwrap()[0].entries[0].reference);
    }

    #[test]
    fn a_file_without_bookings_is_empty() {
        assert!(matches!(read("<OFX></OFX>"), Err(Error::Invalid("file_empty"))));
    }
}
