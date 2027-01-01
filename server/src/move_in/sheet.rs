//! A table out of an Excel, a LibreOffice or a CSV file, whose columns are asked for by name.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{self, Cursor, Read};

use calamine::{Data, DataRef, Reader, Xlsx, open_workbook_from_rs};
use jiff::civil::Date;
use serde::Serialize;
use zip::ZipArchive;

use super::{ods, xls};
use crate::error::{Error, Result};
use crate::import::dates::Written;
use crate::import::room::{self, MOST_CELLS, MOST_DECODED, Room, Table, too_large};
use crate::import::{cents, decode, in_cents};
use crate::payee::without_umlauts;

/// What a table takes when it is unpacked, with room to spare.
pub const MOST_UNPACKED: u64 = 200 << 20;

/// More than any booking may have, and little enough to add up.
const MOST_WRITTEN: f64 = 1e12;

#[derive(Default, Debug)]
pub struct Sheet {
    columns: HashMap<String, usize>,
    rows: Vec<Vec<String>>,
    /// The marks before the decimals of each column.
    marks: Vec<String>,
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
        let mut tables = tables(bytes)?;
        if let Some(sheet) = tables.iter_mut().find_map(|table| Sheet::headed(table, needed)) {
            return Ok(Opened::Sheet(sheet));
        }
        let width = |t: &Table| t.iter().map(Vec::len).max().unwrap_or(0);
        let widest = tables.into_iter().max_by_key(width).unwrap_or_default();
        let all = width(&widest);
        let mut full = widest.into_iter().filter(|r| r.len() == all);
        match full.next() {
            Some(columns) if all > 2 => Ok(Opened::Unclear(Unclear { columns, sample: full.take(3).collect() })),
            _ => Err(Error::Invalid("file_unknown")),
        }
    }

    /// Takes what stands below the first line that has all the needed columns.
    pub fn headed(table: &mut Table, needed: &[Names]) -> Option<Sheet> {
        let (head, columns) = table.iter().enumerate().take(30).find_map(|(i, row)| {
            let columns: HashMap<String, usize> = row.iter().enumerate().rev().map(|(i, name)| (plain(name), i)).collect();
            needed.iter().all(|names| names.iter().any(|n| columns.contains_key(*n))).then_some((i, columns))
        })?;
        Some(Sheet::of(columns, table.split_off(head + 1)))
    }

    /// Rows whose columns are only known by where they stand.
    pub fn placed(columns: &[&str], rows: Vec<Vec<String>>) -> Sheet {
        Sheet::of(columns.iter().enumerate().map(|(i, name)| ((*name).to_owned(), i)).collect(), rows)
    }

    /// The widest table with the columns the user has picked.
    pub fn picked(bytes: &[u8], columns: &HashMap<String, usize>) -> Result<Sheet> {
        let table = tables(bytes)?.into_iter().max_by_key(|t| t.iter().map(Vec::len).max()).unwrap_or_default();
        Ok(Sheet::of(columns.clone(), table))
    }

    fn of(columns: HashMap<String, usize>, rows: Vec<Vec<String>>) -> Sheet {
        let mut marks = vec![String::new(); rows.iter().map(Vec::len).max().unwrap_or(0)];
        for row in &rows {
            for (cell, marks) in row.iter().zip(&mut marks) {
                if let Some(mark) = decimal_mark(cell)
                    && !marks.contains(mark)
                {
                    marks.push(mark);
                }
            }
        }
        Sheet { columns, rows, marks }
    }

    /// The name and the place of the column to the left of another one, for a
    /// column that is called differently in every file.
    pub fn left_of(&self, name: &str) -> Option<(&str, usize)> {
        let left = self.columns.get(name)?.checked_sub(1)?;
        self.columns.iter().find(|(_, column)| **column == left).map(|(name, _)| (name.as_str(), left))
    }

    pub fn rows(&self) -> impl Iterator<Item = Line<'_>> {
        self.rows.iter().map(|cells| Line { sheet: self, cells })
    }

    /// Settles whether `03/04` means the day or the month first, by what fits
    /// most lines. Where both do, `usually` decides.
    pub fn days(&self, names: Names, usually: First) -> Days {
        let texts = self.rows().map(|line| day_part(line.get(names)));
        let open: Vec<(&str, Written)> = texts.filter_map(|text| Some((text, Written::read(text)?))).filter(|(_, day)| !day.certain).collect();
        let fitting = |day_first| open.iter().filter(|(_, day)| day.day(day_first).is_some()).count();
        // Americans write slashes.
        let usual = usually == First::Day || open.iter().any(|(text, _)| text.contains('-'));
        let day_first = match fitting(true).cmp(&fitting(false)) {
            Ordering::Equal => usual,
            more => more.is_gt(),
        };
        Days { names, day_first }
    }
}

/// What comes first in a date with slashes.
#[derive(PartialEq)]
pub enum First {
    Day,
    Month,
}

pub struct Days {
    names: Names,
    day_first: bool,
}

impl Days {
    pub fn of(&self, line: &Line) -> Option<Date> {
        Written::read(day_part(line.get(self.names)))?.day(self.day_first)
    }
}

fn day_part(text: &str) -> &str {
    text.split([' ', 'T', ',']).next().unwrap_or_default()
}

pub struct Line<'a> {
    sheet: &'a Sheet,
    cells: &'a [String],
}

impl<'a> Line<'a> {
    /// The cell of the first column there is, empty if there is none.
    pub fn get(&self, names: Names) -> &'a str {
        self.at(names).map_or("", |(_, cell)| cell)
    }

    fn at(&self, names: Names) -> Option<(usize, &'a str)> {
        names.iter().find_map(|n| {
            let column = *self.sheet.columns.get(*n)?;
            Some((column, unescaped(self.cells.get(column)?)))
        })
    }

    pub fn some(&self, names: Names) -> Option<String> {
        Some(self.get(names)).filter(|c| !c.is_empty()).map(str::to_owned)
    }

    pub fn is_blank(&self) -> bool {
        self.cells.iter().all(String::is_empty)
    }

    pub fn cents(&self, names: Names) -> Option<i64> {
        let (column, cell) = self.at(names)?;
        amount(cell, &self.sheet.marks[column])
    }

    pub fn cents_at(&self, column: usize) -> Option<i64> {
        amount(self.cells.get(column)?, &self.sheet.marks[column])
    }
}

/// Some apps put an apostrophe before what a spreadsheet would run.
fn unescaped(cell: &str) -> &str {
    cell.strip_prefix('\'').filter(|rest| rest.starts_with(['=', '+', '-', '@'])).unwrap_or(cell)
}

fn bare(text: &str) -> String {
    text.replace('\u{2212}', "-").chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect()
}

/// The last mark of a number, unless it may also stand before thousands.
fn decimal_mark(cell: &str) -> Option<char> {
    let bare = bare(cell);
    let at = bare.rfind(['.', ','])?;
    let (before, behind) = (bare[..at].trim_start_matches('-'), bare[at + 1..].trim_end_matches('-'));
    let group = before.rsplit(['.', ',']).next().unwrap_or_default().len();
    let thousands = behind.len() == 3 && (1..=3).contains(&group) && !before.starts_with('0');
    (!thousands).then(|| bare.as_bytes()[at].into())
}

/// Reads a number whose only mark can have any number of decimals behind it.
/// Three digits there are thousands, unless the column has `marks` that say
/// otherwise.
fn amount(text: &str, marks: &str) -> Option<i64> {
    // Java writes large numbers as 1.2E7.
    if text.contains('E')
        && let Ok(number) = text.parse::<f64>()
    {
        return Some(in_cents(number.clamp(-MOST_WRITTEN, MOST_WRITTEN)));
    }
    let bare = bare(text);
    let thousands = decimal_mark(&bare).is_none() && !bare.contains(|c| marks.contains(c));
    if bare.matches(['.', ',']).count() == 1
        && !thousands
        && let Ok(number) = bare.trim_end_matches('-').replace(',', ".").parse::<f64>()
        && !bare.ends_with('-')
    {
        return Some((number * 100.0).round() as i64);
    }
    cents(text)
}

/// The first sheet of a workbook, or a text cut in each way there is.
pub fn tables(bytes: &[u8]) -> Result<Vec<Table>> {
    // Excel and LibreOffice files are containers with a fixed beginning.
    if bytes.starts_with(b"PK\x03\x04") {
        return if ods::is_one(bytes) { Ok(vec![ods::first_sheet(bytes)?]) } else { sheets(bytes, 1) };
    }
    if bytes.starts_with(xls::BEGINNING) {
        return Ok(vec![xls::first_sheet(bytes)?.rows().map(|row| row.iter().map(text).collect()).collect()]);
    }
    Ok(room::tables(&decode(bytes, MOST_DECODED)?)?.into())
}

/// Cuts a text whose cells have no quotes around them.
pub fn cut(text: &str, mark: char, cell: impl Fn(&str) -> String) -> Result<Table> {
    let cells = text.matches([mark, '\n']).count();
    if cells > MOST_CELLS { Err(too_large()) } else { Ok(text.lines().map(|line| line.split(mark).map(&cell).collect()).collect()) }
}

/// Reads up to as many sheets as asked for, cell by cell, since a single one far
/// out would make the table fill all the memory.
pub fn sheets(bytes: &[u8], most: usize) -> Result<Vec<Table>> {
    let unknown = || Error::Invalid("file_unknown");
    must_fit(bytes)?;
    let mut book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| unknown())?;
    let mut sheets = vec![];
    let mut left = MOST_CELLS;
    let mut room = Room::default();
    for name in book.sheet_names().into_iter().take(most) {
        let mut cells = book.worksheet_cells_reader(&name).map_err(|_| unknown())?;
        let mut rows = Table::new();
        let mut width = 0;
        while let Some(cell) = cells.next_cell().map_err(|_| unknown())? {
            let (row, column) = cell.get_position();
            let (row, column) = (row as usize, column as usize);
            let height = rows.len().max(row + 1);
            width = width.max(column + 1);
            if height * width > left {
                return Err(too_large());
            }
            rows.resize(height, vec![]);
            rows[row].resize(width, String::new());
            // Many cells may show the same text of the workbook.
            if let DataRef::SharedString(shown) = cell.get_value() {
                room.take(0, shown.len())?;
            }
            rows[row][column] = text(&cell.get_value().clone().into());
        }
        left -= rows.len() * width;
        for row in &mut rows {
            row.resize(width, String::new());
        }
        sheets.push(rows);
    }
    if sheets.is_empty() { Err(unknown()) } else { Ok(sheets) }
}

/// Counts what the packed files hold before any of it is kept.
pub fn must_fit(bytes: &[u8]) -> Result {
    let unknown = |_| Error::Invalid("file_unknown");
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(unknown)?;
    let mut room = MOST_UNPACKED;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(unknown)?;
        let named = file.size();
        let real = io::copy(&mut file.take(room + 1), &mut io::sink()).map_err(|_| Error::Invalid("file_unknown"))?;
        room = room.checked_sub(named.max(real)).ok_or_else(too_large)?;
    }
    Ok(())
}

pub fn text(cell: &Data) -> String {
    match cell {
        // With a comma, so that it says nothing about the dots in cells that
        // hold their amount as text.
        Data::Float(number) if number.fract() != 0.0 => format!("{number:.2}").replace('.', ","),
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
    without_umlauts(&name).split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_of_any_length() {
        for (text, expected) in [
            ("-12.340000000000", -1234),
            ("\u{2212}12,50", -1250),
            ("12.5", 1250),
            ("-1.234,56 €", -123456),
            ("€1,234.56", 123456),
            ("7", 700),
            ("1234.0", 123400),
            ("1.20000005E7", 1200000050),
        ] {
            assert_eq!(amount(text, ""), Some(expected), "{text}");
        }
        assert_eq!(amount("", ""), None);
    }

    fn amounts(column: &[&str]) -> Vec<i64> {
        let rows = column.iter().map(|cell| vec![(*cell).to_owned()]).collect();
        Sheet::of(HashMap::from([("betrag".to_owned(), 0)]), rows).rows().filter_map(|line| line.cents(&["betrag"])).collect()
    }

    #[test]
    fn three_digits_behind_a_mark_are_thousands_unless_the_column_says_otherwise() {
        assert_eq!(amounts(&["-1.200 €", "-12,50 €"]), [-120000, -1250]);
        assert_eq!(amounts(&["-1.200 €", "300 €"]), [-120000, 30000]);
        assert_eq!(amounts(&["1,200", "12.50"]), [120000, 1250]);
        assert_eq!(amounts(&["1.200", "12.5"]), [120, 1250]);
        assert_eq!(amounts(&["0.125", "1234.125"]), [13, 123413]);
    }
}
