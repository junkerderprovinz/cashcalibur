use rusqlite::{Connection, params};

use crate::accounts::pays_out;
use crate::error::{Error, Result};
use crate::payee::words;
use crate::places;

/// Lines of `pictures of the category | picture of the subcategory | what it
/// may be called | words in the name of a shop`.
const KEYWORDS: &str = include_str!("keywords.txt");

/// Sorts bookings without any outside help: the user's own rules first, then
/// the names and notes of the categories, then a list of well-known shops.
pub struct Sorter {
    all: Vec<Known>,
    rules: Vec<(String, i64)>,
    shares: Vec<String>,
    income: Option<i64>,
    savings: Option<i64>,
}

struct Known {
    id: i64,
    parent: Option<i64>,
    art: Option<String>,
    name: Vec<String>,
    words: Vec<String>,
}

impl Sorter {
    pub fn new(db: &Connection) -> Result<Sorter> {
        let mut read = db.prepare("SELECT id, parent_id, art, name, words FROM category WHERE kind IS NULL OR kind = 'save' ORDER BY position, id")?;
        let all = read.query_map([], |r| {
            Ok(Known { id: r.get(0)?, parent: r.get(1)?, art: r.get(2)?, name: words(&r.get::<_, String>(3)?), words: words(&r.get::<_, String>(4)?) })
        })?;
        let mut rules = db.prepare("SELECT w.key, r.category_id FROM rule_word w JOIN rule r ON r.id = w.rule_id ORDER BY length(w.key) DESC, w.key")?;
        let rules = rules.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut shares = db.prepare("SELECT isin FROM share")?;
        let shares = shares.query_map([], |r| r.get(0))?;
        Ok(Sorter {
            all: all.collect::<rusqlite::Result<_>>()?,
            rules: rules.collect::<rusqlite::Result<_>>()?,
            shares: shares.collect::<rusqlite::Result<_>>()?,
            income: places::fixed(db, "in")?,
            savings: places::fixed(db, "save")?,
        })
    }

    pub fn place(&self, name: &str, purpose: &str, amount: i64) -> Option<i64> {
        self.by_rule(name).or_else(|| {
            if self.is_trade(&format!("{name} {purpose}"), amount) {
                self.savings
            } else if amount > 0 {
                self.income
            } else {
                self.by_words(name)
            }
        })
    }

    /// Money that went into a share or came back out of it, which is neither
    /// spent nor earned. The word for a payout can be a part of a fund's name.
    fn is_trade(&self, text: &str, amount: i64) -> bool {
        let text = text.to_uppercase();
        let earned = amount > 0 && !text.contains("KAUF") && (text.contains("ZINS") || pays_out(&text));
        self.shares.iter().any(|isin| text.contains(isin)) && !earned
    }

    /// The longest word knows best, and of two as long the first by the alphabet.
    pub fn by_rule(&self, name: &str) -> Option<i64> {
        let name = name.to_lowercase();
        self.rules.iter().find(|(word, _)| holds(&name, word)).map(|(_, category)| *category)
    }

    pub fn by_words(&self, name: &str) -> Option<i64> {
        let payee = words(name);
        let own = |k: &&Known| meet(&payee, &k.words) || meet(&payee, &k.name);
        let subs = self.all.iter().filter(|k| k.parent.is_some());
        if let Some(k) = subs.clone().find(own).or_else(|| self.all.iter().find(own)) {
            return Some(k.id);
        }
        let name = payee.join(" ");
        KEYWORDS.lines().filter(|l| !l.starts_with('#')).find_map(|line| {
            let [arts, art, hints, shops] = line.splitn(4, " | ").collect::<Vec<_>>()[..] else { return None };
            // A word with an underscore stands for several that follow each other.
            let known = shops.split(' ').any(|shop| if shop.contains('_') { name.contains(&shop.replace('_', " ")) } else { payee.iter().any(|p| p == shop) });
            if !known {
                return None;
            }
            let top = arts.split(' ').find_map(|art| self.all.iter().find(|k| k.parent.is_none() && k.art.as_deref() == Some(art)))?;
            let mine = subs.clone().filter(|k| k.parent == Some(top.id));
            let hints = words(hints);
            let sub = mine.clone().find(|k| k.art.as_deref() == Some(art)).or_else(|| mine.clone().find(|k| meet(&k.name, &hints)));
            Some(sub.unwrap_or(top).id)
        })
    }
}

/// Whether the word of a rule is in a name, both in lower case. Up to four
/// letters it has to stand alone there, or `Obi` would be in every `mobil`.
pub fn holds(name: &str, word: &str) -> bool {
    let alone = |at: usize| !name[..at].ends_with(char::is_alphanumeric) && !name[at + word.len()..].starts_with(char::is_alphanumeric);
    name.match_indices(word).any(|(at, _)| word.chars().count() > 4 || alone(at))
}

/// Short words have to be equal, longer ones may also begin alike.
fn meet(a: &[String], b: &[String]) -> bool {
    let long = |w: &str| w.chars().count() > 4;
    a.iter().any(|x| b.iter().any(|y| x == y && x.chars().count() > 2 || long(x) && long(y) && (x.starts_with(y.as_str()) || y.starts_with(x.as_str()))))
}

/// Writes a rule down.
pub fn learn(db: &Connection, words: &[String], category: i64, by: &str) -> Result {
    db.execute("INSERT INTO rule (category_id, by, made_by) VALUES (?, ?, (SELECT person_id FROM temp.me))", params![category, by])?;
    teach(db, db.last_insert_rowid(), words)
}

/// Gives words to a rule. They leave the rules that had them before, and a rule
/// without words goes. Somebody invited cannot take a word from a rule they do
/// not see.
pub fn teach(db: &Connection, rule: i64, words: &[String]) -> Result {
    let hidden = "SELECT EXISTS (SELECT 1 FROM rule_word WHERE key = ? AND rule_id NOT IN (SELECT id FROM temp.seen_rule))";
    for (i, word) in (0i64..).zip(words) {
        if db.query_row(hidden, [word.to_lowercase()], |r| r.get(0))? {
            return Err(Error::Invalid("rule_taken"));
        }
        db.execute("INSERT OR REPLACE INTO rule_word (key, word, rule_id, position) VALUES (?1, ?2, ?3, ?4)", params![word.to_lowercase(), word, rule, i])?;
    }
    db.execute("DELETE FROM rule WHERE id NOT IN (SELECT rule_id FROM rule_word)", [])?;
    Ok(())
}
