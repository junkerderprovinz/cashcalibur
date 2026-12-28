//! How much a file may turn into. Some say a text once and mean it for every
//! booking, so their size tells little about what they take in memory.

use crate::error::{Error, Result};
use crate::intake::Entry;

/// More than anybody books in a life.
pub const MOST_ROWS: usize = 200_000;

/// A hundred thousand bookings with forty columns each, cut in every way there is.
pub const MOST_CELLS: usize = 6_000_000;

/// An upload in an old encoding could turn into three times as much text.
pub const MOST_DECODED: usize = 64 << 20;

/// A kilobyte for each of the bookings.
const MOST_TEXT: usize = MOST_ROWS << 10;

pub fn too_large() -> Error {
    Error::Invalid("file_too_large")
}

/// What is left for the bookings of a file.
#[derive(Debug)]
pub struct Room {
    rows: usize,
    text: usize,
}

impl Default for Room {
    fn default() -> Room {
        Room { rows: MOST_ROWS, text: MOST_TEXT }
    }
}

impl Room {
    #[cfg(test)]
    pub fn of(rows: usize, text: usize) -> Room {
        Room { rows, text }
    }

    /// Makes room for some more rows and bytes of text, as long as there is any.
    pub fn take(&mut self, rows: usize, text: usize) -> Result {
        self.rows = self.rows.checked_sub(rows).ok_or_else(too_large)?;
        self.text = self.text.checked_sub(text).ok_or_else(too_large)?;
        Ok(())
    }

    pub fn entry(&mut self, entry: &Entry) -> Result {
        let maybe = [&entry.iban, &entry.reference].into_iter().flatten().map(String::len).sum::<usize>();
        self.take(1, entry.payee.len() + entry.purpose.len() + maybe)
    }
}

pub type Table = Vec<Vec<String>>;

/// The delimiters a table may have.
const DELIMITERS: [u8; 3] = *b";,\t";

/// A text cut in each way there is.
pub fn tables(text: &str) -> Result<[Table; 3]> {
    let mut left = MOST_CELLS;
    let mut tables = [const { Table::new() }; 3];
    for (table, delimiter) in tables.iter_mut().zip(DELIMITERS) {
        let mut reader = csv::ReaderBuilder::new().delimiter(delimiter).has_headers(false).flexible(true).from_reader(text.as_bytes());
        for record in reader.records().filter_map(|r| r.ok()) {
            left = left.checked_sub(record.len() + 1).ok_or_else(too_large)?;
            table.push(record.iter().map(|c| c.trim().to_owned()).collect());
        }
    }
    Ok(tables)
}

/// The first characters of a text that somebody may have made far too long.
pub fn first(text: &str, most: usize) -> &str {
    text.char_indices().nth(most).map_or(text, |(at, _)| &text[..at])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_nothing_but_short_lines_is_too_large() {
        assert!(tables(&"1\n".repeat(1000)).is_ok());
        assert!(matches!(tables(&"\t".repeat(MOST_CELLS)), Err(Error::Invalid("file_too_large"))));
    }

    #[test]
    fn a_long_text_is_cut_between_two_characters() {
        assert_eq!((first("Bäcker", 2), first("Bäcker", 6)), ("Bä", "Bäcker"));
    }
}
