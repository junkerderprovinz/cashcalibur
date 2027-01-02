//! Turns a sentence such as "Trag 12 € beim Bäcker ein" into a booking to
//! confirm.

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::choices::{Choices, number_or_null, text_or_null};
use super::day::{self, Day, bare};
use super::money::Money;
use super::plain::Plain;
use super::{Model, Question, ask_for, confided, object};
use crate::accounts::KIND;
use crate::app::App;
use crate::auth::Who;
use crate::calendar::days_later;
use crate::error::Result;
use crate::ids::Id;
use crate::places::{self, Place};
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
    /// `amount`, `account` or `day`.
    Missing(&'static str),
}

#[derive(Debug, Default, PartialEq)]
struct Said {
    amount: Option<i64>,
    /// Whether the money came in.
    income: bool,
    shop: Option<String>,
    day: Day,
}

const ORDERS: &[&str] = &["trag", "trage", "buch", "buche", "notier", "notiere"];
/// These also begin a question, as in "Schreib mir, wie viel es war".
const ORDERS_OR_QUESTIONS: &[&str] = &["schreib", "schreibe", "add", "enter", "note", "write", "log", "record"];
const QUESTION_WORDS: &[&str] = &[
    "wie", "wieviel", "was", "wo", "wofür", "wann", "warum", "wer", "ob", "welche", "welchen", "welcher", "welches", "how", "what", "where", "when", "why",
    "which", "whether",
];
const BEFORE_SHOP: &[&str] = &["beim", "bei", "im", "in", "fürs", "für", "at", "for"];
const BEFORE_PAYER: &[&str] = &["von", "vom", "from"];
const ARTICLES: &[&str] = &["der", "die", "das", "den", "dem", "einen", "eine", "ein", "the", "a", "an"];
const INCOME: &[&str] = &[
    "gehalt",
    "lohn",
    "rente",
    "kindergeld",
    "einnahme",
    "einkommen",
    "gutschrift",
    "rückzahlung",
    "rückerstattung",
    "erstattung",
    "salary",
    "wages",
    "income",
    "refund",
];
const RECEIVED: &[&str] = &["bekommen", "erhalten", "zurückbekommen", "verdient", "verkauft", "received", "earned", "sold"];

fn clean(word: &str) -> &str {
    word.trim_end_matches(['.', '!', ','])
}

/// None if the sentence is no order to write something down.
fn heard(money: &Money, sentence: &str, today: Date) -> Option<Said> {
    let mut words: Vec<&str> = sentence.split_whitespace().filter(|w| !["bitte", "please"].contains(&bare(w).as_str())).collect();
    let any = |words: &[&str], list: &[&str]| words.iter().any(|w| list.contains(&bare(w).as_str()));
    let order = words.first().map(|w| bare(w))?;
    // A question word behind the sum only explains what it was for.
    let until_sum: Vec<&str> = words.iter().copied().take_while(|w| !w.contains(|c: char| c.is_ascii_digit())).collect();
    if !ORDERS.contains(&order.as_str()) && !(ORDERS_OR_QUESTIONS.contains(&order.as_str()) && !any(&until_sum, QUESTION_WORDS)) {
        return None;
    }
    if order == "add" && words.get(1).is_some_and(|w| bare(w) == "up") {
        return None;
    }
    words.remove(0);
    let day = day::take(&mut words, today);
    let source = words.iter().find(|w| INCOME.contains(&bare(w).as_str())).copied();
    let given_to = if ORDERS.contains(&order.as_str()) || order.starts_with("schreib") { "an" } else { "to" };
    let income = (source.is_some() || any(&words, RECEIVED)) && !any(&words, &[given_to]);
    let before = if income { BEFORE_PAYER } else { BEFORE_SHOP };
    let mut shop: Vec<&str> = vec![];
    let mut at = false;
    for (i, word) in words.iter().enumerate() {
        let plain = bare(word);
        let ends = word.ends_with([',', '.']) || words.get(i + 1).is_none_or(|next| BEFORE_SHOP.contains(&bare(next).as_str()));
        if plain == "ein" && ends && !shop.is_empty() {
            break;
        }
        let of_sum = word.starts_with(|c: char| c.is_ascii_digit()) || word.contains(['€', '$', '£']) || !money.sums(word).is_empty() || money.is_name(&plain);
        if of_sum || RECEIVED.contains(&plain.as_str()) {
            continue;
        }
        if shop.is_empty() && before.contains(&plain.as_str()) {
            at = true;
        } else if at && !(shop.is_empty() && ARTICLES.contains(&plain.as_str())) {
            shop.push(clean(word));
        }
    }
    let shop = if shop.is_empty() { source.filter(|_| income).map(|w| clean(w).to_owned()) } else { Some(shop.join(" ")) };
    Some(Said { amount: money.sums(sentence).first().copied(), income, shop, day })
}

#[derive(Deserialize)]
struct Understood {
    amount: Option<f64>,
    income: bool,
    shop: Option<String>,
    days_ago: i32,
    category: Option<usize>,
}

/// Reads an order by itself and asks the model only for what it did not
/// catch. None if the sentence is a question.
pub async fn dictated(app: &App, who: &Who, sentence: &str) -> Result<Option<Dictated>> {
    let today = app.today();
    let (said, prepared) = {
        let db = confided(app, who)?;
        let money = Money { currency: rates::main(&db)?, german: true };
        let Some(said) = heard(&money, sentence, today) else { return Ok(None) };
        if said.amount.is_some() && said.shop.is_some() && said.day != Day::Unclear {
            return propose(&db, said, None, today).map(Some);
        }
        let choices = Choices::read(&db)?;
        let question = Question {
            task: "Someone dictates a booking, mostly a purchase they made. Read from it the amount, whether it is income such as a salary or \
                   money given back, the shop, what was bought or who it came from, how many days before today it was and the number of the \
                   category that fits. Use null for what was not said."
                .into(),
            text:
                json!({ "today": today.strftime("%Y-%m-%d, a %A").to_string(), "dictated": Plain::new(&db)?.text(sentence, 7), "categories": choices.shown() })
                    .to_string(),
            picture: None,
            shape: object(json!({
                "amount": { "type": ["number", "null"] },
                "income": { "type": "boolean" },
                "shop": text_or_null(),
                "days_ago": { "type": "integer" },
                "category": number_or_null(),
            })),
        };
        (said, (Model::kept(app, &db)?, question, choices))
    };
    let (model, question, choices) = prepared;
    let sane = |u: &Understood| u.amount.is_none_or(|a| (0.01..1e7).contains(&a)) && (0..400).contains(&u.days_ago);
    let Ok(more) = ask_for(app, who, &model, question, sane).await else {
        // What was understood without the model still helps.
        return propose(&*confided(app, who)?, said, None, today).map(Some);
    };
    let said = Said {
        amount: said.amount.or(more.amount.map(|a| (a * 100.0).round() as i64)),
        income: said.income || more.income,
        shop: said.shop.or(more.shop.filter(|s| !s.trim().is_empty())),
        day: match said.day {
            Day::Unsaid | Day::Unclear if more.days_ago > 0 => Day::On(days_later(today, -more.days_ago)),
            day => day,
        },
    };
    let place = more.category.and_then(|n| choices.id(n));
    propose(&*confided(app, who)?, said, place, today).map(Some)
}

fn propose(db: &Connection, said: Said, guess: Option<i64>, today: Date) -> Result<Dictated> {
    let Some(amount) = said.amount.filter(|a| *a > 0) else { return Ok(Dictated::Missing("amount")) };
    let amount = if said.income { amount } else { -amount };
    // A connected bank delivers its bookings itself, and nobody pays from their savings.
    let sql = format!(
        "SELECT a.id FROM account a WHERE a.id IN temp.visible AND NOT a.archived AND a.bank_id IS NULL AND {KIND} NOT IN ('depot', 'krypto')
         ORDER BY {KIND} = 'sparen', a.id LIMIT 1"
    );
    let Some(account) = db.query_row(&sql, [], |r| r.get(0)).optional()? else { return Ok(Dictated::Missing("account")) };
    let day = match said.day {
        Day::Unsaid => today,
        Day::On(day) => day,
        Day::Unclear => return Ok(Dictated::Missing("day")),
    };
    let sql = "SELECT name, category_id FROM temp.seen_booking WHERE (amount < 0) = (? < 0) AND contract_id IS NULL AND instr(fold(name), fold(?)) ORDER BY day DESC, id DESC LIMIT 1";
    let shop = said.shop.as_deref().filter(|s| s.chars().count() > 2);
    let known: Option<(String, Option<i64>)> =
        shop.map(|s| db.query_row(sql, params![amount, s], |r| Ok((r.get(0)?, r.get(1)?))).optional()).transpose()?.flatten();
    let (name, was) = known.map_or((said.shop.as_deref().map(capital), None), |(name, category)| (Some(name), category));
    let sorted = name.as_deref().map(|n| Sorter::new(db).map(|s| s.by_rule(n).or(was).or_else(|| s.place(n, "", amount, false)))).transpose()?.flatten();
    let guess = if said.income { places::fixed(db, "in")? } else { guess };
    let place = sorted.or(guess).map(|id| Place::of(db, id)).transpose()?;
    Ok(Dictated::Entry(Entry { account, day, name, amount, place }))
}

fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|first| first.to_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const TODAY: Date = date(2026, 12, 25);

    fn said(sentence: &str) -> Option<(Option<i64>, Option<String>, Day)> {
        heard(&Money { currency: "EUR".into(), german: true }, sentence, TODAY).map(|s| (s.amount, s.shop, s.day))
    }

    #[test]
    fn an_order_gives_its_sum_its_shop_and_its_day() {
        let yesterday = Day::On(date(2026, 12, 24));
        assert_eq!(said("Trag 12 € beim Bäcker ein"), Some((Some(1200), Some("Bäcker".into()), Day::Unsaid)));
        assert_eq!(said("Bitte notiere gestern 4,50 Euro für einen Kaffee."), Some((Some(450), Some("Kaffee".into()), yesterday)));
        assert_eq!(said("Trag 12 € beim Bäcker ein für gestern"), Some((Some(1200), Some("Bäcker".into()), yesterday)));
        assert_eq!(said("Trag 5 € für einen Kaffee und ein Eis ein, bitte"), Some((Some(500), Some("Kaffee und ein Eis".into()), Day::Unsaid)));
        assert_eq!(said("Trag beim Bäcker 12 EUR ein für Brötchen"), Some((Some(1200), Some("Bäcker".into()), Day::Unsaid)));
        assert_eq!(said("Trag 12 € bei Euronics ein"), Some((Some(1200), Some("Euronics".into()), Day::Unsaid)));
        assert_eq!(said("Add 12€ at the bakery"), Some((Some(1200), Some("bakery".into()), Day::Unsaid)));
        assert_eq!(said("Trag was ein"), Some((None, None, Day::Unsaid)));
    }

    #[test]
    fn an_order_is_understood_in_english() {
        let yesterday = Day::On(date(2026, 12, 24));
        assert_eq!(said("Add €12 at the bakery"), Some((Some(1200), Some("bakery".into()), Day::Unsaid)));
        assert_eq!(said("Please add €4.50 for a coffee yesterday"), Some((Some(450), Some("coffee".into()), yesterday)));
        assert_eq!(said("Add €12 at the bakery on 20 December"), Some((Some(1200), Some("bakery".into()), Day::On(date(2026, 12, 20)))));
        for order in ["Add", "Enter", "Note", "Record", "Log", "Write down"] {
            assert_eq!(said(&format!("{order} 12 euros at Tesco")), Some((Some(1200), Some("Tesco".into()), Day::Unsaid)), "{order}");
        }
        assert_eq!(said("Add up my spending in December"), None);
        assert_eq!(said("Write me how much I spent at Tesco"), None);
    }

    #[test]
    fn the_sum_carries_the_sign_of_the_main_currency() {
        for (currency, sentence) in [
            ("USD", "Trag beim Bäcker 12 $ ein"),
            ("CAD", "Trag 12 CA$ beim Bäcker ein"),
            ("CHF", "Trag 12 CHF beim Bäcker ein"),
            ("CHF", "Trag beim Bäcker CHF12 ein"),
        ] {
            let said = heard(&Money { currency: currency.into(), german: true }, sentence, TODAY).unwrap();
            assert_eq!((said.amount, said.shop.as_deref()), (Some(1200), Some("Bäcker")), "{sentence}");
        }
        let foreign = heard(&Money { currency: "CHF".into(), german: true }, "Trag beim Bäcker 12 € ein", TODAY).unwrap();
        assert_eq!((foreign.amount, foreign.shop.as_deref()), (None, Some("Bäcker")));
    }

    #[test]
    fn money_that_came_in_is_told_from_money_paid() {
        let income = |sentence: &str| heard(&Money { currency: "EUR".into(), german: true }, sentence, TODAY).map(|s| (s.income, s.shop));
        assert_eq!(income("Trag 500 € Gehalt ein"), Some((true, Some("Gehalt".into()))));
        assert_eq!(income("Trag 80 € von der Oma bekommen ein"), Some((true, Some("Oma".into()))));
        assert_eq!(income("Trag 80 € Rückzahlung an Oma ein"), Some((false, None)));
        assert_eq!(income("Add €500 salary"), Some((true, Some("salary".into()))));
        assert_eq!(income("Add €80 received from Grandma"), Some((true, Some("Grandma".into()))));
        assert_eq!(income("Add €900 wages"), Some((true, Some("wages".into()))));
        assert_eq!(income("Add €40 refund for an order"), Some((true, Some("refund".into()))));
        assert_eq!(income("Add €40 refund to Grandma"), Some((false, None)));
        assert_eq!(income("Trag 80 € für die Gehaltsabrechnung ein"), Some((false, Some("Gehaltsabrechnung".into()))));
    }

    #[test]
    fn a_question_is_no_order() {
        assert_eq!(said("Buchungen über 12 € im Dezember?"), None);
        assert_eq!(said("Reicht mein Geld?"), None);
        assert_eq!(said("Schreib mir, wie viel ich im November ausgegeben habe"), None);
        assert_eq!(said("Schreib mir bitte, ob ich mir 300 € leisten kann"), None);
        assert!(said("Schreib 5 € auf, was ich beim Bäcker gelassen habe").is_some());
    }
}
