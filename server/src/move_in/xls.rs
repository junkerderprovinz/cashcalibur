//! The first sheet of an old Excel file. The library that reads them keeps every
//! sheet, a copy of a text for each cell that shows it and all formulas, so it
//! only gets to see what is needed.

use std::io::{Cursor, Read, Write};
use std::ops::Range;

use calamine::{Data, Reader, Xls, XlsError, XlsOptions};
use cfb::CompoundFile;

use crate::error::{Error, Result};
use crate::import::room::{MOST_CELLS, Room, too_large};

pub const BEGINNING: &[u8] = &[0xd0, 0xcf, 0x11, 0xe0];

/// Kinds of records, by the names Microsoft gives them.
const EOF: u16 = 0x000a;
const LBL: u16 = 0x0018;
const FORMULA: u16 = 0x0006;
const CONTINUE: u16 = 0x003c;
const BOUND_SHEET: u16 = 0x0085;
const SST: u16 = 0x00fc;
const LABEL_SST: u16 = 0x00fd;
const ARRAY: u16 = 0x0221;
const SHR_FMLA: u16 = 0x04bc;

/// A kind nobody knows, whose records are skipped.
const NOTHING: u16 = 0xffff;

/// Records that the list of texts may go on in. Full ones hold 8 KB each, and the
/// library shifts all that are left for every one it takes.
const MOST_CONTINUED: usize = 20_000;

fn unknown() -> Error {
    Error::Invalid("file_unknown")
}

pub fn first_sheet(bytes: &[u8]) -> Result<calamine::Range<Data>> {
    let mut stream = workbook(bytes)?;
    leave_out(&mut stream).ok_or_else(unknown)??;
    let mut options = XlsOptions::default();
    options.max_cells = MOST_CELLS;
    let mut book = Xls::new_with_options(Cursor::new(packed(&stream).map_err(|_| unknown())?), options).map_err(|e| match e {
        XlsError::CellLimitExceeded { .. } => too_large(),
        _ => unknown(),
    })?;
    book.worksheet_range_at(0).and_then(|r| r.ok()).ok_or_else(unknown)
}

fn workbook(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut file = CompoundFile::open(Cursor::new(bytes)).map_err(|_| unknown())?;
    let stream = file.open_stream("Workbook").or_else(|_| file.open_stream("Book")).map_err(|_| unknown())?;
    let mut workbook = vec![];
    stream.take(bytes.len() as u64).read_to_end(&mut workbook).map_err(|_| unknown())?;
    Ok(workbook)
}

fn packed(stream: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut file = CompoundFile::create(Cursor::new(vec![]))?;
    file.create_stream("Workbook")?.write_all(stream)?;
    file.flush()?;
    Ok(file.into_inner().into_inner())
}

fn number(stream: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(stream.get(at..at + 2)?.try_into().ok()?).into())
}

fn long(stream: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(stream.get(at..at + 4)?.try_into().ok()?)).ok()
}

/// The kind and the place of the record that begins here.
fn record(stream: &[u8], at: usize) -> Option<(u16, Range<usize>)> {
    let end = at + 4 + number(stream, at + 2)?;
    (end <= stream.len()).then_some((number(stream, at)? as u16, at + 4..end))
}

fn rename(stream: &mut [u8], data: &Range<usize>, kind: u16) {
    stream[data.start - 4..data.start - 2].copy_from_slice(&kind.to_le_bytes());
}

/// Takes out all sheets but the first and everything about formulas, and sees
/// that there is room for the texts. None if the file makes no sense.
fn leave_out(stream: &mut [u8]) -> Option<Result> {
    let (mut at, mut first, mut texts, mut continued) = (0, None, vec![], 0);
    while let Some((kind, data)) = record(stream, at) {
        at = data.end;
        match kind {
            EOF => break,
            LBL => rename(stream, &data, NOTHING),
            BOUND_SHEET if first.is_none() => first = Some(long(stream, data.start)?),
            BOUND_SHEET => rename(stream, &data, NOTHING),
            SST => {
                let mut parts = vec![stream.get(data.start + 8..data.end)?];
                while let Some((CONTINUE, more)) = record(stream, at) {
                    at = more.end;
                    parts.push(&stream[more]);
                }
                continued += parts.len();
                if continued > MOST_CONTINUED {
                    return Some(Err(too_large()));
                }
                texts = Texts { parts: parts.into_iter(), left: &[] }.lengths()?;
            }
            _ => {}
        }
    }

    // A sheet inside of what comes before it would change that on the way.
    at = first.filter(|first| *first >= at)?;
    let mut room = Room::default();
    while let Some((kind, data)) = record(stream, at) {
        at = data.end;
        match kind {
            // Its value stands before the formula, whose length comes first.
            FORMULA => stream.get_mut(data.start + 20..data.start + 22)?.fill(0),
            ARRAY | SHR_FMLA => rename(stream, &data, NOTHING),
            LABEL_SST => {
                let text = texts.get(long(stream, data.start + 6)?).copied().unwrap_or_default();
                if let Err(full) = room.take(0, text) {
                    return Some(Err(full));
                }
            }
            _ => {}
        }
    }
    Some(Ok(()))
}

/// The list of texts, which goes on in the next record wherever one is full.
struct Texts<'a, I> {
    parts: I,
    left: &'a [u8],
}

impl<'a, I: Iterator<Item = &'a [u8]>> Texts<'a, I> {
    fn lengths(mut self) -> Option<Vec<usize>> {
        let mut lengths = vec![];
        while !self.left.is_empty() || self.goes_on() {
            lengths.push(self.length()?);
        }
        Some(lengths)
    }

    fn goes_on(&mut self) -> bool {
        self.parts.next().map(|part| self.left = part).is_some()
    }

    fn cut(&mut self, most: usize) -> &'a [u8] {
        let (cut, left) = self.left.split_at(most.min(self.left.len()));
        self.left = left;
        cut
    }

    fn length(&mut self) -> Option<usize> {
        if self.left.is_empty() {
            return Some(0);
        }
        let head = self.cut(3);
        let (length, flags) = (number(head, 0)?, *head.get(2)?);
        let runs = if flags & 8 == 0 { 0 } else { number(self.cut(2), 0)? * 4 };
        let more = if flags & 4 == 0 { 0 } else { long(self.cut(4), 0)? };

        let (mut chars, mut width, mut size) = (length, 1 + usize::from(flags & 1), 0);
        loop {
            let text = self.cut((self.left.len() / width).min(chars) * width);
            size += text.chunks(width).map(in_utf8).sum::<usize>();
            chars -= text.len() / width;
            if chars == 0 {
                break;
            }
            if !self.goes_on() {
                return None;
            }
            width = 1 + usize::from(self.cut(1).first()? & 1);
        }
        let mut behind = runs + more;
        while behind > 0 {
            if self.left.is_empty() && !self.goes_on() {
                return None;
            }
            behind -= self.cut(behind).len();
        }
        Some(size)
    }
}

/// The most a character takes in UTF-8. Half of a pair counts as a whole one,
/// and a single byte may come from any code page.
fn in_utf8(char: &[u8]) -> usize {
    match char {
        [_, 8..=0xff] | [0x80..=0xff] => 3,
        [_, 1..=7] | [0x80..=0xff, _] => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOF: u16 = 0x0809;
    const NUMBER: u16 = 0x0203;

    fn record(kind: u16, data: &[u8]) -> Vec<u8> {
        [&kind.to_le_bytes(), &(data.len() as u16).to_le_bytes(), data].concat()
    }

    fn begin() -> Vec<u8> {
        record(BOF, &[0, 6, 5, 0, 0, 0, 0, 0])
    }

    fn cell(kind: u16, row: u16, column: u16, value: &[u8]) -> Vec<u8> {
        record(kind, &[&row.to_le_bytes()[..], &column.to_le_bytes(), &[0, 0], value].concat())
    }

    fn label(row: u16, column: u16, text: u32) -> Vec<u8> {
        cell(LABEL_SST, row, column, &text.to_le_bytes())
    }

    /// A file whose sheets share their texts.
    fn file(texts: &[Vec<u8>], sheets: &[Vec<Vec<u8>>]) -> Vec<u8> {
        let mut book = begin();
        let mut places = vec![];
        for i in 0..sheets.len() {
            places.push(book.len() + 4);
            book.extend(record(BOUND_SHEET, &[0, 0, 0, 0, 0, 0, 1, 0, b'A' + i as u8]));
        }
        book.extend(texts.concat());
        book.extend(record(EOF, &[]));
        for (sheet, place) in sheets.iter().zip(places) {
            let at = book.len() as u32;
            book[place..place + 4].copy_from_slice(&at.to_le_bytes());
            book.extend([begin(), sheet.concat(), record(EOF, &[])].concat());
        }
        packed(&book).unwrap()
    }

    fn texts(of: &[&str]) -> Vec<u8> {
        let text = |text: &&str| [&(text.len() as u16).to_le_bytes()[..], &[0], text.as_bytes()].concat();
        record(SST, &[vec![0; 8], of.iter().flat_map(text).collect()].concat())
    }

    fn refusal(bytes: &[u8]) -> Option<&'static str> {
        match first_sheet(bytes) {
            Err(Error::Invalid(code)) => Some(code),
            _ => None,
        }
    }

    #[test]
    fn a_text_goes_on_in_the_next_record() {
        let broken =
            [texts(&["Betrag"]), record(CONTINUE, &[6, 0, 8, 1, 0, b'B']), record(CONTINUE, &[1, 0xe4, 0, b'c', 0, b'k', 0, b'e', 0, b'r', 0, 1, 2, 3, 4])];
        let after = [label(0, 0, 1), label(0, 1, 0), cell(NUMBER, 1, 1, &12.5f64.to_le_bytes())];
        let sheet = first_sheet(&file(&broken, &[after.to_vec(), vec![label(0, 0, 0)]])).unwrap();
        let rows: Vec<Vec<String>> = sheet.rows().map(|row| row.iter().map(Data::to_string).collect()).collect();
        assert_eq!(rows, [["Bäcker", "Betrag"], ["", "12.5"]]);
    }

    #[test]
    fn a_long_text_in_very_many_cells_is_too_large() {
        let long = [texts(&[&"a".repeat(50_000)])];
        let shown = |cells| vec![(0..cells).map(|row| label(row, 0, 0)).collect::<Vec<_>>()];
        assert_eq!(refusal(&file(&long, &shown(20))), None);
        assert_eq!(refusal(&file(&long, &shown(5000))), Some("file_too_large"));
    }

    #[test]
    fn a_text_counts_with_what_it_takes_in_utf8() {
        let lengths = |flags: u8, chars: &[u8]| {
            let length = (chars.len() / (1 + usize::from(flags))) as u16;
            let list = [&length.to_le_bytes()[..], &[flags], chars].concat();
            Texts { parts: std::iter::once(list.as_slice()), left: &[] }.lengths()
        };
        let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!((lengths(0, b"B\xe4cker"), lengths(1, &wide("Bäcker 5 €"))), (Some(vec![8]), Some(vec![13])));
    }

    #[test]
    fn cells_far_apart_are_too_large() {
        let apart = vec![label(0, 0, 0), label(u16::MAX, 255, 0)];
        assert_eq!(refusal(&file(&[texts(&["a"])], &[apart])), Some("file_too_large"));
    }

    #[test]
    fn a_formula_is_left_out_and_its_value_stays() {
        let formula = cell(FORMULA, 0, 0, &[&2.5f64.to_le_bytes()[..], &[0; 6], &[3, 0, 0x1e, 7, 0]].concat());
        assert_eq!(first_sheet(&file(&[], &[vec![formula]])).unwrap().get_value((0, 0)), Some(&Data::Float(2.5)));
    }
}
