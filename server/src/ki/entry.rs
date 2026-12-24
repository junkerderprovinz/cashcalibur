//! Turns a sentence such as "Trag 12 € beim Bäcker ein" into a booking to
//! confirm.

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::choices::{Choices, number_or_null, text_or_null};
use super::money::Money;
use super::plain::Plain;
use super::{Model, Question, ask, object};
use crate::app::App;
use crate::auth::Who;
use crate::calendar::days_later;
use crate::error::Result;
use crate::ids::Id;
use crate::places::Place;
use crate::rates;
use crate::sorting::Sorter;

/// What the command `addBooking` takes.
#[derive(Serialize)]
pub struct Entry {
    account: Id,
    day: Date,
    name: Option<String>,
    amount: i64,
    #[serde(flatten)]
    place: Option<Place>,
}

pub enum Dictated {
    Entry(Entry),
    /// `amount` or `account`.
    Missing(&'static str),
}

#[derive(Debug, Default, PartialEq)]
struct Said {
    amount: Option<i64>,
    shop: Option<String>,
    days_ago: i32,
}

const ORDERS: &[&str] = &["trag", "trage", "buch", "buche", "notier", "notiere", "schreib", "schreibe", "add", "enter", "note"];
const BEFORE_SHOP: &[&str] = &["beim", "bei", "im", "in", "fürs", "für", "at", "for"];
const ARTICLES: &[&str] = &["der", "die", "das", "den", "dem", "einen", "eine", "ein", "the", "a", "an"];
const DAYS: &[(&str, i32)] = &[("heute", 0), ("today", 0), ("gestern", 1), ("yesterday", 1), ("vorgestern", 2)];

/// None if the sentence is no order to write something down.
fn heard(money: &Money, sentence: &str) -> Option<Said> {
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut words = sentence.split_whitespace().skip_while(|w| ["bitte", "please"].contains(&bare(w).as_str())).peekable();
    words.next_if(|w| ORDERS.contains(&bare(w).as_str()))?;
    let mut said = Said { amount: money.sums(sentence).first().copied(), ..Said::default() };
    let mut shop: Vec<&str> = vec![];
    let mut at = false;
    for word in words {
        let plain = bare(word);
        if let Some((_, ago)) = DAYS.iter().find(|(day, _)| *day == plain) {
            said.days_ago = *ago;
        } else if word.starts_with(|c: char| c.is_ascii_digit() || c == '€') || plain.starts_with("euro") {
            continue;
        } else if !at {
            at = BEFORE_SHOP.contains(&plain.as_str());
        } else if !(shop.is_empty() && ARTICLES.contains(&plain.as_str())) {
            shop.push(word.trim_end_matches(['.', '!', ',']));
        }
    }
    if shop.len() > 1 && shop.last() == Some(&"ein") {
        shop.pop();
    }
    said.shop = (!shop.is_empty()).then(|| shop.join(" "));
    Some(said)
}

#[derive(Deserialize)]
struct Understood {
    amount: Option<f64>,
    shop: Option<String>,
    days_ago: i32,
    category: Option<usize>,
}

/// Reads an order by itself and asks the model only for what it did not
/// catch. None if the sentence is a question.
pub async fn dictated(app: &App, who: &Who, sentence: &str) -> Result<Option<Dictated>> {
    let (said, prepared) = {
        let db = app.read(who)?;
        let money = Money { currency: rates::main(&db)?, german: true };
        let Some(said) = heard(&money, sentence) else { return Ok(None) };
        if said.amount.is_some() && said.shop.is_some() {
            return propose(&db, said, None, app.today()).map(Some);
        }
        let choices = Choices::read(&db)?;
        let question = Question {
            task: "Someone dictates a purchase they made. Read from it the amount, the shop or what was bought, how many days ago it was \
                   and the number of the category that fits. Use null for what was not said."
                .into(),
            text: json!({ "dictated": Plain::new(&db)?.text(sentence, 7), "categories": choices.shown() }).to_string(),
            picture: None,
            shape: object(
                json!({ "amount": { "type": ["number", "null"] }, "shop": text_or_null(), "days_ago": { "type": "integer" }, "category": number_or_null() }),
            ),
        };
        (said, (Model::kept(app, &db)?, question, choices))
    };
    let (model, question, choices) = prepared;
    let sane = |u: &Understood| u.amount.is_none_or(|a| (0.01..1e7).contains(&a)) && (0..400).contains(&u.days_ago);
    let Ok(more) = ask(app, &model, question, sane).await else {
        // What was understood without the model still helps.
        return propose(&*app.read(who)?, said, None, app.today()).map(Some);
    };
    let said = Said {
        amount: said.amount.or(more.amount.map(|a| (a * 100.0).round() as i64)),
        shop: said.shop.or(more.shop.filter(|s| !s.trim().is_empty())),
        days_ago: more.days_ago.max(said.days_ago),
    };
    let place = more.category.and_then(|n| choices.id(n));
    propose(&*app.read(who)?, said, place, app.today()).map(Some)
}

fn propose(db: &Connection, said: Said, guess: Option<i64>, today: Date) -> Result<Dictated> {
    let Some(amount) = said.amount.filter(|a| *a > 0) else { return Ok(Dictated::Missing("amount")) };
    // A connected bank delivers its bookings itself.
    let sql = "SELECT id FROM account WHERE id IN temp.visible AND NOT archived AND coalesce(kind, '') NOT IN ('depot', 'krypto') ORDER BY bank_id IS NOT NULL, id LIMIT 1";
    let Some(account) = db.query_row(sql, [], |r| r.get(0)).optional()? else { return Ok(Dictated::Missing("account")) };
    let sql = "SELECT name, category_id FROM temp.seen_booking WHERE amount < 0 AND contract_id IS NULL AND instr(fold(name), fold(?)) ORDER BY day DESC, id DESC LIMIT 1";
    let shop = said.shop.as_deref().filter(|s| s.chars().count() > 2);
    let known: Option<(String, Option<i64>)> = shop.map(|s| db.query_row(sql, [s], |r| Ok((r.get(0)?, r.get(1)?))).optional()).transpose()?.flatten();
    let (name, was) = known.map_or((said.shop.as_deref().map(capital), None), |(name, category)| (Some(name), category));
    let sorted = name.as_deref().map(|n| Sorter::new(db).map(|s| s.by_rule(n).or(was).or_else(|| s.by_words(n)))).transpose()?.flatten();
    let place = sorted.or(guess).map(|id| Place::of(db, id)).transpose()?;
    Ok(Dictated::Entry(Entry { account, day: days_later(today, -said.days_ago), name, amount: -amount, place }))
}

fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|first| first.to_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(sentence: &str) -> Option<(Option<i64>, Option<String>, i32)> {
        heard(&Money { currency: "EUR".into(), german: true }, sentence).map(|s| (s.amount, s.shop, s.days_ago))
    }

    #[test]
    fn an_order_gives_its_sum_its_shop_and_its_day() {
        assert_eq!(said("Trag 12 € beim Bäcker ein"), Some((Some(1200), Some("Bäcker".into()), 0)));
        assert_eq!(said("Bitte notiere gestern 4,50 Euro für einen Kaffee."), Some((Some(450), Some("Kaffee".into()), 1)));
        assert_eq!(said("Add 12€ at the bakery"), Some((Some(1200), Some("bakery".into()), 0)));
        assert_eq!(said("Trag was ein"), Some((None, None, 0)));
    }

    #[test]
    fn a_question_is_no_order() {
        assert_eq!(said("Buchungen über 12 € im Dezember?"), None);
        assert_eq!(said("Reicht mein Geld?"), None);
    }
}
