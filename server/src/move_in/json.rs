//! JSON from strangers, read without keeping more of it than is needed.

use std::fmt;

use serde::de::{Deserialize, Deserializer, Visitor};

use crate::error::Result;
use crate::import::room::too_large;

/// Every object takes many times its own size in memory, so a file has to do
/// with so many.
pub fn must_fit(bytes: &[u8], objects: usize) -> Result {
    if bytes.iter().filter(|b| **b == b'{').count() > objects { Err(too_large()) } else { Ok(()) }
}

/// What may be written as text, as a number or as nothing.
#[derive(Default)]
pub struct Cell(pub String);

impl<'de> Deserialize<'de> for Cell {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Cell, D::Error> {
        deserializer.deserialize_any(AnyCell)
    }
}

struct AnyCell;

impl Visitor<'_> for AnyCell {
    type Value = Cell;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a single value")
    }

    fn visit_str<E>(self, value: &str) -> std::result::Result<Cell, E> {
        Ok(Cell(value.trim().to_owned()))
    }

    fn visit_bool<E>(self, value: bool) -> std::result::Result<Cell, E> {
        Ok(Cell(value.to_string()))
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Cell, E> {
        Ok(Cell(value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> std::result::Result<Cell, E> {
        Ok(Cell(value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> std::result::Result<Cell, E> {
        Ok(Cell(value.to_string()))
    }

    fn visit_unit<E>(self) -> std::result::Result<Cell, E> {
        Ok(Cell::default())
    }
}
