//! The language of the page a request comes from.

use std::convert::Infallible;

use axum::extract::FromRequestParts;
use axum::http::header::ACCEPT_LANGUAGE;
use axum::http::request::Parts;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    /// The first one known here in a list such as "de-AT,en;q=0.5".
    pub fn of(list: &str) -> Language {
        let known = |tag: &str| match tag.split(['-', ';']).next()?.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Language::English),
            "de" => Some(Language::German),
            _ => None,
        };
        list.split(',').find_map(known).unwrap_or_default()
    }

    pub fn code(self) -> &'static str {
        self.pick("en", "de")
    }

    pub fn pick<T>(self, english: T, german: T) -> T {
        match self {
            Language::English => english,
            Language::German => german,
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Language {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Language, Infallible> {
        Ok(parts.headers.get(ACCEPT_LANGUAGE).and_then(|list| list.to_str().ok()).map(Language::of).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_known_language_counts() {
        for (list, language) in [
            ("de", Language::German),
            ("de-AT,en;q=0.5", Language::German),
            ("fr, EN-gb;q=0.9, de;q=0.8", Language::English),
            ("fr;q=0.9, de;q=0.8", Language::German),
            ("fr", Language::English),
            ("den", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::of(list), language, "{list}");
        }
    }
}
