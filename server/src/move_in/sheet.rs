//! A table out of an Excel or a CSV file, whose columns are asked for by name.

use std::collections::HashMap;
use std::io::Cursor;

use calamine::{Data, Reader, Xls, Xlsx, open_workbook_from_rs};
use jiff::civil::Date;
use serde::Serialize;

use crate::error::{Error, Result};
use crate::import::{cents, decode};

/// Decades of bookings with twenty columns each.
const MOST_CELLS: usize = 2_000_000;

#[derive(Default, Debug)]
pub struct Sheet {
    columns: HashMap<String, usize>,
    rows: Vec<Vec<String>>,
}

/// A table whose columns the user has to name.
#[derive(Debug, Serialize)]
pub struct Unclear {
    columns: Vec<String>,
    sample: Vec<Vec<String>>,
}

pub enum Opened {
    Sheet(Sheet),
    Unclear(Unclear),
}

/// Several names a column may have.
pub type Names = &'static [&'static str];

impl Sheet {
    /// Looks for the first line that has all the needed columns.
    pub fn open(bytes: &[u8], needed: &[Names]) -> Result<Opened> {
        let tables = tables(bytes)?;
        for table in &tables {
            for (i, row) in table.iter().enumerate().take(30) {
                let columns: HashMap<String, usize> = row.iter().enumerate().rev().map(|(i, name)| (plain(name), i)).collect();
                if needed.iter().all(|names| names.iter().any(|n| columns.contains_key(*n))) {
                    return Ok(Opened::Sheet(Sheet { columns, rows: table[i + 1..].to_vec() }));
                }
            }
        }
        let width = |t: &Vec<Vec<String>>| t.iter().map(Vec::len).max().unwrap_or(0);
        let widest = tables.into_iter().max_by_key(width).unwrap_or_default();
        let all = width(&widest);
        let mut full = widest.into_iter().filter(|r| r.len() == all);
        match full.next() {
            Some(columns) if all > 2 => Ok(Opened::Unclear(Unclear { columns, sample: full.take(3).collect() })),
            _ => Err(Error::Invalid("file_unknown")),
        }
    }

    /// The widest table with the columns the user has picked.
    pub fn picked(bytes: &[u8], columns: &HashMap<String, usize>) -> Result<Sheet> {
        let table = tables(bytes)?.into_iter().max_by_key(|t| t.iter().map(Vec::len).max()).unwrap_or_default();
        Ok(Sheet { columns: columns.clone(), rows: table })
    }

    pub fn rows(&self) -> impl Iterator<Item = Line<'_>> {
        self.rows.iter().map(|cells| Line { columns: &self.columns, cells })
    }

    /// Finds the way days are written that fits every line, since `03/04` alone
    /// can be either of two.
    pub fn days(&self, names: Names, formats: &[&'static str]) -> Result<Days> {
        let days: Vec<&str> = self.rows().map(|r| day_part(r.get(names))).filter(|d| d.contains(|c: char| c.is_ascii_digit())).collect();
        let fits = |f: &&&str| days.iter().all(|d| Date::strptime(f, d).is_ok());
        let format = formats.iter().find(fits).or_else(|| formats.iter().max_by_key(|f| days.iter().filter(|d| Date::strptime(f, d).is_ok()).count()));
        Ok(Days { names, format: format.ok_or(Error::Invalid("file_unknown"))? })
    }
}

pub struct Days {
    names: Names,
    format: &'static str,
}

impl Days {
    pub fn of(&self, line: &Line) -> Option<Date> {
        Date::strptime(self.format, day_part(line.get(self.names))).ok()
    }
}

fn day_part(text: &str) -> &str {
    text.split([' ', 'T']).next().unwrap_or_default()
}

pub struct Line<'a> {
    columns: &'a HashMap<String, usize>,
    cells: &'a [String],
}

impl<'a> Line<'a> {
    /// The cell of the first column there is, empty if there is none.
    pub fn get(&self, names: Names) -> &'a str {
        let cell = names.iter().find_map(|n| self.cells.get(*self.columns.get(*n)?));
        cell.map_or("", |c| unescaped(c))
    }

    pub fn some(&self, names: Names) -> Option<String> {
        Some(self.get(names)).filter(|c| !c.is_empty()).map(str::to_owned)
    }

    pub fn cents(&self, names: Names) -> Option<i64> {
        amount(self.get(names))
    }
}

/// Some apps put an apostrophe before what a spreadsheet would run.
fn unescaped(cell: &str) -> &str {
    cell.strip_prefix('\'').filter(|rest| rest.starts_with(['=', '+', '-', '@'])).unwrap_or(cell)
}

/// A number with a single mark in it has its decimals behind it, however many
/// there are.
fn amount(text: &str) -> Option<i64> {
    let bare: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    if bare.matches(['.', ',']).count() == 1
        && let Ok(number) = bare.trim_end_matches('-').replace(',', ".").parse::<f64>()
        && !bare.ends_with('-')
    {
        return Some((number * 100.0).round() as i64);
    }
    cents(text)
}

fn tables(bytes: &[u8]) -> Result<Vec<Vec<Vec<String>>>> {
    // Both kinds of Excel files are containers with a fixed beginning.
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(vec![first_sheet(bytes)?]);
    }
    if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        let unknown = || Error::Invalid("file_unknown");
        let mut book: Xls<_> = open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| unknown())?;
        let range = book.worksheet_range_at(0).and_then(|r| r.ok()).ok_or_else(unknown)?;
        return Ok(vec![range.rows().map(|row| row.iter().map(text).collect()).collect()]);
    }
    let text = decode(bytes);
    let read = |delimiter| {
        let reader = csv::ReaderBuilder::new().delimiter(delimiter).has_headers(false).flexible(true).from_reader(text.as_bytes());
        reader.into_records().filter_map(|r| r.ok()).map(|r| r.iter().map(|c| c.trim().to_owned()).collect()).collect()
    };
    Ok(b";,\t".map(read).into())
}

/// Reads cell by cell, since a single one far out would make the table fill all
/// the memory.
fn first_sheet(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let unknown = || Error::Invalid("file_unknown");
    let mut book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| unknown())?;
    let name = book.sheet_names().first().cloned().ok_or_else(unknown)?;
    let mut cells = book.worksheet_cells_reader(&name).map_err(|_| unknown())?;
    let mut rows: Vec<Vec<String>> = vec![];
    let mut width = 0;
    while let Some(cell) = cells.next_cell().map_err(|_| unknown())? {
        let (row, column) = cell.get_position();
        let (row, column) = (row as usize, column as usize);
        let height = rows.len().max(row + 1);
        width = width.max(column + 1);
        if height * width > MOST_CELLS {
            return Err(Error::Invalid("file_too_large"));
        }
        rows.resize(height, vec![]);
        rows[row].resize(width, String::new());
        rows[row][column] = text(&cell.get_value().clone().into());
    }
    for row in &mut rows {
        row.resize(width, String::new());
    }
    Ok(rows)
}

fn text(cell: &Data) -> String {
    match cell {
        Data::DateTime(at) => {
            let (year, month, day, ..) = at.to_ymd_hms_milli();
            format!("{year:04}-{month:02}-{day:02}")
        }
        other => other.to_string().trim().to_owned(),
    }
}

/// Column names without case, umlauts and extra spaces.
fn plain(name: &str) -> String {
    let name = name.trim_start_matches('\u{feff}').to_lowercase();
    name.replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_of_any_length() {
        for (text, expected) in [("-12.340000000000", -1234), ("12.5", 1250), ("-1.234,56 €", -123456), ("€1,234.56", 123456), ("7", 700), ("1234.0", 123400)]
        {
            assert_eq!(amount(text), Some(expected), "{text}");
        }
        assert_eq!(amount(""), None);
    }
}
