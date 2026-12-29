use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

/// The languages the site speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Fr,
    Es,
    Ar,
    /// Tunsi, Tunisian Arabic, written in Latin letters.
    Aeb,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::En, Lang::Fr, Lang::Es, Lang::Ar, Lang::Aeb];

    /// The code used in URLs, file names and the database.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::Es => "es",
            Lang::Ar => "ar",
            Lang::Aeb => "aeb",
        }
    }

    /// The BCP 47 tag for the HTML `lang` attribute.
    pub fn html(self) -> &'static str {
        match self {
            Lang::Aeb => "aeb-Latn",
            other => other.code(),
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Lang::Ar => "rtl",
            _ => "ltr",
        }
    }

    /// The language's name, in that language.
    pub fn endonym(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::Ar => "العربية",
            Lang::Aeb => "Tounsi",
        }
    }

    /// The best supported match for an `Accept-Language` header.
    pub fn negotiate(header: &str) -> Option<Lang> {
        let mut best: Option<(f32, Lang)> = None;
        for part in header.split(',') {
            let mut bits = part.split(';');
            let Some(tag) = bits.next() else { continue };
            let quality = bits
                .find_map(|b| b.trim().strip_prefix("q=")?.parse::<f32>().ok())
                .unwrap_or(1.0);
            let tag = tag.trim().to_ascii_lowercase();
            let primary = tag.split('-').next().unwrap_or_default();
            // `tn` is an alias in file names only: in a browser it means Setswana.
            let lang = Lang::ALL.into_iter().find(|l| l.code() == primary);
            if let Some(lang) = lang
                && quality > 0.0
                && best.is_none_or(|(q, _)| quality > q)
            {
                best = Some((quality, lang));
            }
        }
        best.map(|(_, lang)| lang)
    }
}

impl fmt::Display for Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownLang;

impl fmt::Display for UnknownLang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown language; use en, fr, es, ar or aeb (Tunsi)")
    }
}

impl std::error::Error for UnknownLang {}

impl FromStr for Lang {
    type Err = UnknownLang;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().replace('_', "-").as_str() {
            "en" | "eng" | "english" | "en-us" | "en-gb" => Ok(Lang::En),
            "fr" | "fra" | "fre" | "french" | "francais" | "fr-fr" => Ok(Lang::Fr),
            "es" | "spa" | "spanish" | "espanol" | "es-es" => Ok(Lang::Es),
            "ar" | "ara" | "arabic" => Ok(Lang::Ar),
            "aeb" | "tn" | "tunsi" | "tounsi" | "aeb-latn" | "ar-tn" => Ok(Lang::Aeb),
            _ => Err(UnknownLang),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiates_by_quality() {
        assert_eq!(Lang::negotiate("de, es;q=0.4, fr-CA;q=0.9"), Some(Lang::Fr));
        assert_eq!(Lang::negotiate("de-DE,de"), None);
        assert_eq!(Lang::negotiate("en;q=0, ar"), Some(Lang::Ar));
    }

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(lang.code().parse(), Ok(lang));
        }
        assert_eq!("tunsi".parse(), Ok(Lang::Aeb));
    }
}
