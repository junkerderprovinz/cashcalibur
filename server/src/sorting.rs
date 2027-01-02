use rusqlite::{Connection, params};

use crate::error::{Error, Result};
use crate::payee::words;
use crate::places;
use crate::shares::is_payout;

/// Lines of `pictures of the category | picture of the subcategory | what it
/// may be called | words in the name of a shop`.
const KEYWORDS: &str = include_str!("keywords.txt");

/// Goes up with every change that finds more shops.
pub const SHOPS: i64 = 1;

/// How many words the rules of one person can have. Every new booking goes
/// through all of them.
const MOST_WORDS: i64 = 5000;

/// Sorts bookings without any outside help: the rules somebody sees first, then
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
        // Shorter words never meet a name.
        let known = |text: String| words(&text).into_iter().filter(|w| w.chars().count() > 2).collect();
        let mut read = db.prepare("SELECT id, parent_id, art, name, words FROM category WHERE kind IS NULL OR kind = 'save' ORDER BY position, id")?;
        let all = read.query_map([], |r| Ok(Known { id: r.get(0)?, parent: r.get(1)?, art: r.get(2)?, name: known(r.get(3)?), words: known(r.get(4)?) }))?;
        let mut rules = db.prepare(
            "SELECT w.key, r.category_id FROM temp.seen_word w JOIN rule r ON r.id = w.rule_id, temp.me
             ORDER BY length(w.key) DESC, w.key, r.made_by <> me.person_id, r.id",
        )?;
        let rules = rules.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut shares = db.prepare(
            "SELECT fold(isin) FROM share WHERE person_id = (SELECT person_id FROM temp.me)
             UNION SELECT fold(isin) FROM holding WHERE length(isin) = 12 AND account_id IN temp.visible",
        )?;
        let shares = shares.query_map([], |r| r.get(0))?;
        Ok(Sorter {
            all: all.collect::<rusqlite::Result<_>>()?,
            rules: rules.collect::<rusqlite::Result<_>>()?,
            shares: shares.collect::<rusqlite::Result<_>>()?,
            income: places::fixed(db, "in")?,
            savings: places::fixed(db, "save")?,
        })
    }

    /// A bank that names nobody, as with many card payments, may still say in the
    /// purpose which shop it was.
    pub fn place(&self, name: &str, purpose: &str, amount: i64, nameless: bool) -> Option<i64> {
        self.by_rule(name).or_else(|| {
            if self.is_trade(&format!("{name} {purpose}"), amount) {
                self.savings
            } else if amount > 0 {
                self.income
            } else {
                self.by_words(name).or_else(|| nameless.then(|| self.by_shop(&told(&format!("{name} {purpose}")))).flatten())
            }
        })
    }

    /// Money that went into a share or came back out of it, which is neither
    /// spent nor earned.
    fn is_trade(&self, text: &str, amount: i64) -> bool {
        let text = text.to_lowercase();
        let interest = amount > 0 && text.contains("zins") && !text.contains("kauf");
        self.shares.iter().any(|isin| text.contains(isin)) && !interest && !is_payout(&text, amount)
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
        self.by_shop(&payee)
    }

    fn by_shop(&self, payee: &[String]) -> Option<i64> {
        let name = payee.join(" ");
        let subs = self.all.iter().filter(|k| k.parent.is_some());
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

/// The words of what a bank tells. Some number its lines without a space, as in
/// `01REWE`.
fn told(text: &str) -> Vec<String> {
    words(text).iter().map(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()).to_owned()).filter(|w| !w.is_empty()).collect()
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

/// Writes rules down, each with its words and its category.
pub fn learn(db: &Connection, rules: &[(Vec<String>, i64)], by: &str) -> Result {
    forget(db, rules.iter().flat_map(|(words, _)| words))?;
    for (words, category) in rules {
        let sql = "INSERT INTO rule (category_id, by, made_by, chosen_at) VALUES (?, ?, (SELECT person_id FROM temp.me), (SELECT rev FROM clock))";
        db.execute(sql, params![category, by])?;
        give(db, db.last_insert_rowid(), words)?;
    }
    drop_empty(db)
}

/// Gives words to a rule. They leave the rules this person sees that had them
/// before, and a rule without words goes.
pub fn teach(db: &Connection, rule: i64, words: &[String]) -> Result {
    forget(db, words)?;
    give(db, rule, words)?;
    drop_empty(db)
}

/// Takes the words this person sees out of a rule. One that others have more
/// words in goes on with those.
pub fn empty(db: &Connection, rule: i64) -> Result {
    db.execute("DELETE FROM rule_word WHERE rule_id = ?1 AND key IN (SELECT key FROM temp.seen_word WHERE rule_id = ?1)", [rule])?;
    drop_empty(db)
}

/// All words at once, since finding the rules somebody sees takes a look at
/// every booking.
fn forget<'a>(db: &Connection, words: impl IntoIterator<Item = &'a String>) -> Result {
    let keys: Vec<String> = words.into_iter().map(|w| w.to_lowercase()).collect();
    let sql = "DELETE FROM rule_word WHERE key IN (SELECT value FROM json_each(?)) AND (rule_id, key) IN (SELECT rule_id, key FROM temp.seen_word)";
    db.execute(sql, [serde_json::to_string(&keys)?])?;
    Ok(())
}

fn give(db: &Connection, rule: i64, words: &[String]) -> Result {
    let mut give = db.prepare("INSERT OR REPLACE INTO rule_word (key, word, rule_id, position) VALUES (?, ?, ?, ?)")?;
    for (i, word) in (0i64..).zip(words) {
        give.execute(params![word.to_lowercase(), word, rule, i])?;
    }
    let full = "SELECT count(*) > ? FROM rule_word w JOIN rule r ON r.id = w.rule_id WHERE r.made_by = (SELECT person_id FROM temp.me)";
    if db.query_row(full, [MOST_WORDS], |r| r.get(0))? { Err(Error::Invalid("too_many")) } else { Ok(()) }
}

fn drop_empty(db: &Connection) -> Result {
    db.execute("DELETE FROM rule WHERE id NOT IN (SELECT rule_id FROM rule_word)", [])?;
    Ok(())
}
