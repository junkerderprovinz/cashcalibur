use rusqlite::Result;
use rusqlite::functions::{Aggregate, Context};
use rusqlite::types::{Value, ValueRef};

/// A hundred times what one amount may be, so that a few sums still add up.
const MOST: i64 = 1_000_000_000_000_000;

/// Stands in for the `sum` of SQLite, which fails once whole numbers run over,
/// and with it every page that shows a balance. This one stops at its end.
pub struct Sum;

#[derive(Default)]
pub struct Total {
    any: bool,
    whole: i128,
    /// Only there once a number was not whole.
    part: Option<f64>,
}

impl Aggregate<Total, Value> for Sum {
    fn init(&self, _: &mut Context) -> Result<Total> {
        Ok(Total::default())
    }

    fn step(&self, c: &mut Context, total: &mut Total) -> Result<()> {
        match c.get_raw(0) {
            ValueRef::Null => return Ok(()),
            ValueRef::Integer(n) => total.whole += i128::from(n),
            _ => *total.part.get_or_insert_default() += c.get::<f64>(0)?,
        }
        total.any = true;
        Ok(())
    }

    fn finalize(&self, _: &mut Context, total: Option<Total>) -> Result<Value> {
        Ok(match total.filter(|t| t.any) {
            None => Value::Null,
            Some(Total { whole, part: None, .. }) => Value::Integer(whole.clamp(-i128::from(MOST), i128::from(MOST)) as i64),
            Some(Total { whole, part: Some(part), .. }) => Value::Real((whole as f64 + part).clamp(-MOST as f64, MOST as f64)),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::db;

    #[test]
    fn a_sum_is_the_one_of_sqlite_until_it_reaches_its_end() {
        let db = db::in_memory().unwrap();
        let sum = |rows: &str| {
            let sql = format!("SELECT sum(column1), typeof(sum(column1)) FROM (VALUES {rows}) WHERE column1 IS NOT 0");
            db.query_row(&sql, [], |r| Ok((r.get::<_, Option<f64>>(0)?, r.get::<_, String>(1)?))).unwrap()
        };
        for (rows, total, kind) in [
            ("(1), (NULL), (-3)", Some(-2.0), "integer"),
            ("(1), (0.5)", Some(1.5), "real"),
            ("(NULL)", None, "null"),
            ("(0)", None, "null"),
            ("(9000000000000000000), (9000000000000000000)", Some(1e15), "integer"),
            ("(-1e300), (5)", Some(-1e15), "real"),
        ] {
            assert_eq!(sum(rows), (total, kind.to_owned()), "{rows}");
        }
    }
}
