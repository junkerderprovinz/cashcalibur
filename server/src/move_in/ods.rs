//! The first sheet of a LibreOffice file. Its cells and rows may say how often
//! they repeat, so a few words can stand for more than fits into the memory.

use std::io::{Cursor, Read};
use std::mem::take;

use calamine::Data;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

use super::sheet::{must_fit, text};
use crate::error::{Error, Result};
use crate::import::room::{MOST_CELLS, Room, Table, too_large};

const CONTENT: &str = "content.xml";

fn unknown() -> Error {
    Error::Invalid("file_unknown")
}

pub fn is_one(bytes: &[u8]) -> bool {
    ZipArchive::new(Cursor::new(bytes)).is_ok_and(|zip| zip.index_for_name(CONTENT).is_some())
}

pub fn first_sheet(bytes: &[u8]) -> Result<Table> {
    must_fit(bytes)?;
    let mut content = String::new();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| unknown())?;
    zip.by_name(CONTENT).map_err(|_| unknown())?.read_to_string(&mut content).map_err(|_| unknown())?;
    let mut reader = Reader::from_str(&content);
    reader.config_mut().expand_empty_elements = true;
    let (mut sheet, mut within, mut times, mut cell) = (Sheet::default(), false, 1, None::<Cell>);
    loop {
        match reader.read_event().map_err(|_| unknown())? {
            Event::Start(e) => match e.local_name().as_ref() {
                "table" => within = true,
                "table-row" => times = repeats(&e, "table:number-rows-repeated"),
                // The list of tracked changes before the first table has cells too.
                "table-cell" | "covered-table-cell" if within => cell = Some(Cell::of(&e)),
                // A comment has paragraphs like the cell it belongs to.
                "annotation" => {
                    reader.read_to_end(e.name()).map_err(|_| unknown())?;
                }
                "s" | "tab" | "line-break" => say(&mut cell, " "),
                _ => {}
            },
            Event::Text(t) => say(&mut cell, &t),
            Event::GeneralRef(r) => {
                let code = r.resolve_char_ref().map_err(|_| unknown())?.map(String::from);
                let resolved = code.or_else(|| quick_xml::escape::resolve_predefined_entity(&r).map(str::to_owned));
                say(&mut cell, &resolved.ok_or_else(unknown)?);
            }
            Event::End(e) => match e.local_name().as_ref() {
                "p" => say(&mut cell, " "),
                "table-cell" | "covered-table-cell" => {
                    if let Some(Cell { value, shown, times }) = cell.take() {
                        sheet.add_cell(value.unwrap_or_else(|| shown.trim().to_owned()), times)?;
                    }
                }
                "table-row" => sheet.end_row(times)?,
                "table" => return Ok(sheet.table()),
                _ => {}
            },
            Event::Eof => return Err(unknown()),
            _ => {}
        }
    }
}

struct Cell {
    /// The day or number behind the text, which looks different in every language.
    value: Option<String>,
    shown: String,
    times: usize,
}

impl Cell {
    fn of(e: &BytesStart) -> Cell {
        let day = attribute(e, "office:date-value").and_then(|day| Some(day.get(..10)?.to_owned()));
        let number = || Some(text(&Data::Float(attribute(e, "office:value")?.parse().ok()?)));
        Cell { value: day.or_else(number), shown: String::new(), times: repeats(e, "table:number-columns-repeated") }
    }
}

fn say(cell: &mut Option<Cell>, text: &str) {
    if let Some(cell) = cell {
        cell.shown.push_str(text);
    }
}

fn attribute(e: &BytesStart, name: &str) -> Option<String> {
    Some(e.try_get_attribute(name).ok()??.value.into_owned())
}

fn repeats(e: &BytesStart, name: &str) -> usize {
    attribute(e, name).and_then(|times| times.parse().ok()).unwrap_or(1)
}

/// Empty cells and rows only count once something follows them, since a sheet is
/// filled up with them to its last column and row.
#[derive(Default)]
struct Sheet {
    rows: Table,
    row: Vec<String>,
    width: usize,
    empty_rows: usize,
    empty_cells: usize,
    room: Room,
}

impl Sheet {
    fn add_cell(&mut self, cell: String, times: usize) -> Result {
        if cell.is_empty() {
            self.empty_cells = self.empty_cells.saturating_add(times);
            return Ok(());
        }
        let before = self.row.len().saturating_add(take(&mut self.empty_cells));
        let width = before.saturating_add(times);
        if width > MOST_CELLS {
            return Err(too_large());
        }
        self.room.take(0, cell.len().saturating_mul(times))?;
        self.row.resize(before, String::new());
        self.row.resize(width, cell);
        Ok(())
    }

    fn end_row(&mut self, times: usize) -> Result {
        self.empty_cells = 0;
        let row = take(&mut self.row);
        if row.is_empty() {
            self.empty_rows = self.empty_rows.saturating_add(times);
            return Ok(());
        }
        let before = self.rows.len().saturating_add(take(&mut self.empty_rows));
        let height = before.saturating_add(times);
        self.width = self.width.max(row.len());
        if height.saturating_mul(self.width) > MOST_CELLS {
            return Err(too_large());
        }
        let text: usize = row.iter().map(String::len).sum();
        self.room.take(0, text.saturating_mul(times.saturating_sub(1)))?;
        self.rows.resize(before, vec![]);
        self.rows.resize(height, row);
        Ok(())
    }

    fn table(mut self) -> Table {
        for row in &mut self.rows {
            row.resize(self.width, String::new());
        }
        self.rows
    }
}
