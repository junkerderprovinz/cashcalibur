/// Who a booking went to, as a person would write it, and the key all of that
/// payee's bookings share.
pub struct Payee {
    pub name: String,
    pub key: String,
}

/// Words banks and shops put around a name that say nothing about whose it is.
const FILLER: &[&str] = &["sagt", "danke", "vielen", "dank", "gmbh", "mbh", "ag", "kg", "co", "se", "ohg", "inc", "ltd", "sarl"];

impl Payee {
    pub fn of(raw: &str, purpose: &str) -> Payee {
        let raw = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let shop = through_paypal(&raw, purpose).unwrap_or_else(|| raw.split("//").next().unwrap_or_default().to_owned());
        let name = readable(shop.trim());
        let words = words(&name).into_iter().filter(|w| !w.chars().any(|c| c.is_ascii_digit()) && !FILLER.contains(&w.as_str()));
        let key = words.collect::<Vec<_>>().join(" ");
        let key = without_umlauts(&if key.is_empty() { name.to_lowercase() } else { key });
        Payee { name, key }
    }
}

/// PayPal books every shop under its own name and puts the shop in the purpose.
fn through_paypal(raw: &str, purpose: &str) -> Option<String> {
    if !raw.to_lowercase().starts_with("paypal") {
        return None;
    }
    let (_, shop) = purpose.split_once("Einkauf bei ").or_else(|| purpose.split_once("purchase at "))?;
    let shop = shop.split([',', ';']).next()?.trim();
    (!shop.is_empty()).then(|| shop.to_owned())
}

fn readable(name: &str) -> String {
    let lower = name.to_lowercase();
    let end = lower.find(" sagt danke").filter(|&i| name.is_char_boundary(i)).unwrap_or(name.len());
    let name = name[..end].trim_end_matches([' ', '.', ',']);
    if name.chars().any(char::is_lowercase) {
        return name.to_owned();
    }
    let word = |w: &str| {
        if w.chars().count() <= 3 {
            return w.to_owned();
        }
        let mut chars = w.chars();
        chars.next().map(|first| first.to_string() + &chars.as_str().to_lowercase()).unwrap_or_default()
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Many banks write them out. The text has to be in lower case.
pub fn without_umlauts(text: &str) -> String {
    text.replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_payments_lose_the_city_and_the_thanks() {
        let p = Payee::of("MARKTHALLE SUED SAGT DANKE. 4711//MUSTERSTADT/DE", "");
        assert_eq!((p.name.as_str(), p.key.as_str()), ("Markthalle Sued", "markthalle sued"));
    }

    #[test]
    fn branches_of_a_shop_share_a_key() {
        assert_eq!(Payee::of("Bäckerei Korn GmbH", "").key, Payee::of("BÄCKEREI KORN 0815", "").key);
    }

    #[test]
    fn umlauts_written_out_share_a_key_but_not_the_name() {
        let (short, long) = (Payee::of("Bäckerei Müllerstraße", ""), Payee::of("BAECKEREI MUELLERSTRASSE", ""));
        assert_eq!((short.name.as_str(), short.key), ("Bäckerei Müllerstraße", long.key));
    }

    #[test]
    fn paypal_stands_back_behind_the_shop() {
        let p = Payee::of("PayPal Europe S.a.r.l.", "104711/. Buchladen Eckstein, Ihr Einkauf bei Buchladen Eckstein, Artikel 7");
        assert_eq!(p.name, "Buchladen Eckstein");
    }

    #[test]
    fn a_name_of_numbers_still_has_a_key() {
        assert_eq!(Payee::of("1234", "").key, "1234");
    }
}
