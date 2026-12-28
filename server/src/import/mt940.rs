use jiff::civil::Date;

use super::room::Room;
use super::{cents, iban};
use crate::error::Result;
use crate::intake::{Entry, Statement};

pub fn read(text: &str, room: &mut Room) -> Result<Vec<Statement>> {
    let mut list: Vec<Statement> = vec![];
    // A text behind anything else than a booking is about the whole statement.
    let mut booked = false;
    for (tag, value) in fields(text) {
        if tag == "20" {
            list.pop_if(|last| last.entries.is_empty());
            list.push(Statement::default());
        }
        let Some(statement) = list.last_mut() else { continue };
        let entry = if tag == "61" { booking(&value) } else { None };
        match tag {
            "25" => statement.iban = Some(value),
            "60F" | "60M" => statement.currency = value.get(7..10).map(str::to_owned),
            "86" if booked => {
                if let Some(entry) = statement.entries.last_mut() {
                    describe(entry, &value);
                }
            }
            "62F" => statement.balance = closing(&value),
            _ => {}
        }
        booked = entry.is_some();
        room.take(usize::from(booked), 0)?;
        statement.entries.extend(entry);
    }
    list.retain(|s| !s.entries.is_empty());
    for statement in &mut list {
        statement.iban = statement.iban.take().and_then(|number| owner(&number, statement.currency.as_deref()));
    }
    Ok(list)
}

/// Some banks write the currency behind the number and most the bank before it,
/// which an IBAN has no need of.
fn owner(value: &str, currency: Option<&str>) -> Option<String> {
    let value = value.trim();
    let number = currency.and_then(|c| value.strip_suffix(c)).unwrap_or(value).trim();
    let last = number.split('/').next_back().and_then(iban);
    last.or_else(|| (!number.is_empty()).then(|| number.to_owned()))
}

/// Splits into `:tag:value` fields, whose values may run over several lines.
fn fields(text: &str) -> impl Iterator<Item = (&str, String)> {
    let mut lines = text.lines().peekable();
    std::iter::from_fn(move || {
        let (tag, value) = lines.by_ref().find_map(tagged)?;
        let mut value = value.to_owned();
        while let Some(line) = lines.next_if(|line| tagged(line).is_none()) {
            // `-` and `-}` end a message, and `{` begins the next one.
            if line != "-" && !line.starts_with("-}") && !line.starts_with('{') {
                value.push_str(line);
            }
        }
        Some((tag, value))
    })
}

fn tagged(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix(':')?.split_once(':').filter(|(tag, _)| tag.len() <= 3 && tag.starts_with(|c: char| c.is_ascii_digit()))
}

/// `2612211221DR38,66NMSCNONREF`: value date, booking date, sign, amount.
fn booking(value: &str) -> Option<Entry> {
    let valued = short_date(value.get(..6)?)?;
    let rest = value.get(6..)?;
    let (booked, rest) = match rest.get(..4).filter(|d| d.chars().all(|c| c.is_ascii_digit())) {
        Some(d) => (near(valued, d), &rest[4..]),
        None => (Some(valued), rest),
    };
    let (sign, rest) = match rest.as_bytes() {
        [b'R', b'C', ..] => (-1, &rest[2..]),
        [b'R', b'D', ..] => (1, &rest[2..]),
        [b'C', ..] => (1, &rest[1..]),
        [b'D', ..] => (-1, &rest[1..]),
        _ => return None,
    };
    let start = rest.find(|c: char| c.is_ascii_digit())?;
    let end = rest[start..].find(|c: char| !c.is_ascii_digit() && c != ',').map_or(rest.len(), |i| i + start);
    Some(Entry { day: booked.unwrap_or(valued), amount: sign * cents(&rest[start..end])?, ..Entry::default() })
}

fn short_date(text: &str) -> Option<Date> {
    Date::strptime("%y%m%d", text).ok()
}

/// The booking date comes without a year, which matters around New Year.
fn near(valued: Date, month_day: &str) -> Option<Date> {
    let year = valued.year();
    let days = [year - 1, year, year + 1].into_iter().filter_map(|y| Date::strptime("%Y%m%d", format!("{y}{month_day}")).ok());
    days.min_by_key(|d| crate::calendar::days_between(valued, *d).abs())
}

/// `166?00GUTSCHRIFT?20SVWZ+Gehalt?32Muster GmbH`: numbered parts behind a
/// separator the bank picks.
fn describe(entry: &mut Entry, value: &str) {
    let coded = value.get(..3).is_some_and(|code| code.bytes().all(|b| b.is_ascii_digit()));
    let separator = value.chars().nth(3).filter(|c| coded && !c.is_alphanumeric() && !c.is_whitespace());
    let Some(separator) = separator else {
        entry.payee = value.trim().to_owned();
        entry.nameless = true;
        return;
    };
    let (mut payee, mut purpose, mut kind) = (String::new(), String::new(), "");
    for part in value.split(separator).skip(1) {
        let (Some(number), Some(text)) = (part.get(..2), part.get(2..)) else { continue };
        match number.parse::<u8>() {
            Ok(0) => kind = text,
            Ok(20..=29 | 60..=63) => purpose.push_str(text),
            Ok(31) => entry.iban = iban(text),
            Ok(32 | 33) => payee.push_str(text),
            _ => {}
        }
    }
    entry.nameless = payee.trim().is_empty();
    entry.purpose = remittance(&purpose).trim().to_owned();
    entry.payee = [payee.trim(), &entry.purpose, kind].into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_owned();
}

/// The free text among the SEPA fields, which start like `EREF+` or `SVWZ+`.
fn remittance(purpose: &str) -> &str {
    let Some((_, text)) = purpose.split_once("SVWZ+") else { return purpose };
    let next = text.char_indices().find(|(i, _)| text.get(*i..i + 5).is_some_and(|t| t.ends_with('+') && t[..4].chars().all(|c| c.is_ascii_uppercase())));
    next.map_or(text, |(i, _)| &text[..i])
}

/// `C261222EUR1245,87`
fn closing(value: &str) -> Option<(Date, i64)> {
    let sign = if value.starts_with('D') { -1 } else { 1 };
    Some((short_date(value.get(1..7)?)?, sign * cents(value.get(10..)?)?))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn read(text: &str) -> Vec<Statement> {
        super::read(text, &mut Room::default()).unwrap()
    }

    const FILE: &str = ":20:STARTUMSE\n:25:DE02120300000000202051\n:28C:00000/001\n:60F:C261130EUR1000,00\n\
        :61:2612211221DR38,66NMSCNONREF\n:86:005?00LASTSCHRIFT?20EREF+4711?21SVWZ+Einkauf vom 20.?2212.ABWA+Zentrale?30GENODEF1?31DE89370400440532013000?32Markthalle?33 Sued\n\
        :61:2701021231CR2940,NTRFNONREF\n:86:166?00GEHALT?20SVWZ+Dezember?32Muster GmbH\n:62F:C261231EUR3901,34\n-\n";

    #[test]
    fn name_purpose_and_sign() {
        let s = &read(FILE)[0];
        assert_eq!(s.iban.as_deref(), Some("DE02120300000000202051"));
        let e = &s.entries[0];
        assert_eq!((e.day, e.amount), (date(2026, 12, 21), -3866));
        assert_eq!((e.payee.as_str(), e.purpose.as_str()), ("Markthalle Sued", "Einkauf vom 20.12."));
        assert_eq!(s.balance, Some((date(2026, 12, 31), 390134)));
    }

    #[test]
    fn a_booking_before_new_year_keeps_its_year() {
        assert_eq!(read(FILE)[0].entries[1].day, date(2026, 12, 31));
    }

    #[test]
    fn the_currency_behind_an_iban_is_no_part_of_it() {
        for number in ["NL91ABNA0417164300 EUR", "NL91ABNA0417164300EUR", "ABNANL2A/NL91ABNA0417164300"] {
            let file = FILE.replace("DE02120300000000202051", number);
            assert_eq!(read(&file)[0].iban.as_deref(), Some("NL91ABNA0417164300"), "{number}");
        }
    }

    #[test]
    fn a_text_belongs_to_the_booking_right_before_it() {
        let file = FILE.replace(":62F:", ":61:unreadable\n:86:166?32Somebody else\n:62F:") + ":86:166?32Hafenbank\n";
        assert_eq!(read(&file)[0].entries[1].payee, "Muster GmbH");
    }
}
