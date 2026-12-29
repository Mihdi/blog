use crate::api::Strings;
use chrono::{DateTime, Datelike, Utc};
use content::Lang;

/// The site's texts in one language.
#[derive(Clone)]
pub struct Texts {
    pub lang: Lang,
    strings: Strings,
}

impl Texts {
    pub fn new(lang: Lang, strings: Strings) -> Self {
        Self { lang, strings }
    }

    /// The text called `key`. A missing one shows its own name, which is easy
    /// to notice and to search for.
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map_or(key, String::as_str)
    }

    pub fn fill(&self, key: &str, values: &[(&str, &str)]) -> String {
        let mut text = self.get(key).to_owned();
        for (name, value) in values {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    pub fn tag<'a>(&'a self, tag: &'a str) -> &'a str {
        self.strings
            .get(&format!("tag.{tag}"))
            .map_or(tag, String::as_str)
    }

    /// A date in words, from the editable list of months.
    pub fn date(&self, date: DateTime<Utc>) -> String {
        let months = self.get("date.months");
        let month = months
            .split_whitespace()
            .nth(date.month0() as usize)
            .unwrap_or("?");
        self.fill(
            "date.format",
            &[
                ("day", &date.day().to_string()),
                ("month", month),
                ("year", &date.year().to_string()),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn writes_dates_and_shows_missing_texts() {
        let strings = [
            ("date.months", "janvier février"),
            ("date.format", "{day} {month} {year}"),
        ];
        let strings = strings.map(|(k, v)| (k.to_owned(), v.to_owned())).into();
        let t = Texts::new(Lang::Fr, Arc::new(strings));
        assert_eq!(
            t.date("2026-02-03T10:00:00Z".parse().unwrap()),
            "3 février 2026"
        );
        assert_eq!(t.get("no.such"), "no.such");
    }
}
