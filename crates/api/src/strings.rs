//! Every word the site itself says. Defaults come from `locales/strings.toml`;
//! the admin's changes sit on top of them in the database.

use content::{
    Lang,
    dto::{StringEntry, StringUpdate, StringValue},
};
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Deserialize)]
struct Entry {
    #[serde(default)]
    hint: String,
    #[serde(default = "text")]
    kind: String,
    #[serde(flatten)]
    values: BTreeMap<Lang, String>,
}

fn text() -> String {
    "text".into()
}

pub struct Defaults(Vec<(String, Entry)>);

impl Defaults {
    pub fn load() -> anyhow::Result<Defaults> {
        let groups: toml::Table = toml::from_str(include_str!("../../../locales/strings.toml"))?;
        let mut out = Vec::new();
        for (group, entries) in groups {
            let entries: BTreeMap<String, Entry> = entries.try_into()?;
            for (name, entry) in entries {
                out.push((format!("{group}.{name}"), entry));
            }
        }
        Ok(Defaults(out))
    }

    fn default<'a>(&'a self, key: &'a str, lang: Lang) -> Option<&'a str> {
        // A tag is its own name until somebody translates it.
        if let Some(tag) = key.strip_prefix("tag.") {
            return Some(tag);
        }
        let (_, entry) = self.0.iter().find(|(k, _)| k == key)?;
        entry
            .values
            .get(&lang)
            .or_else(|| entry.values.get(&Lang::En))
            .map(String::as_str)
    }
}

type Custom = HashMap<(String, String), String>;

async fn custom(db: &PgPool) -> sqlx::Result<Custom> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT key, lang, value FROM strings")
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(k, l, v)| ((k, l), v)).collect())
}

async fn tags(db: &PgPool) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("SELECT DISTINCT 'tag.' || unnest(tags) AS key FROM articles ORDER BY key")
        .fetch_all(db)
        .await
}

/// All texts in one language.
pub async fn all(
    defaults: &Defaults,
    db: &PgPool,
    lang: Lang,
) -> sqlx::Result<BTreeMap<String, String>> {
    let mut out: BTreeMap<String, String> = defaults
        .0
        .iter()
        .filter_map(|(k, _)| Some((k.clone(), defaults.default(k, lang)?.to_owned())))
        .collect();
    for ((key, l), value) in custom(db).await? {
        if l == lang.code() {
            out.insert(key, value);
        }
    }
    Ok(out)
}

/// All texts in all languages, with where each one comes from.
pub async fn entries(defaults: &Defaults, db: &PgPool) -> sqlx::Result<Vec<StringEntry>> {
    let mut custom = custom(db).await?;
    let known = defaults
        .0
        .iter()
        .map(|(k, e)| (k.clone(), e.kind.clone(), e.hint.clone()));
    let tags = tags(db)
        .await?
        .into_iter()
        .map(|k| (k, text(), String::new()));
    Ok(known
        .chain(tags)
        .map(|(key, kind, hint)| {
            let values = Lang::ALL
                .into_iter()
                .map(|lang| {
                    let default = defaults.default(&key, lang).unwrap_or_default().to_owned();
                    let changed = custom.remove(&(key.clone(), lang.code().to_owned()));
                    let value = StringValue {
                        custom: changed.is_some(),
                        value: changed.unwrap_or_else(|| default.clone()),
                        default,
                    };
                    (lang, value)
                })
                .collect();
            StringEntry {
                key,
                kind,
                hint,
                values,
            }
        })
        .collect())
}

/// Changes one text. Writing the default, or nothing, removes the change.
/// Answers `false` for a text that does not exist.
pub async fn set(defaults: &Defaults, db: &PgPool, change: &StringUpdate) -> sqlx::Result<bool> {
    let Some(default) = defaults.default(&change.key, change.lang) else {
        return Ok(false);
    };
    let value = change.value.as_deref().map(|v| v.replace("\r\n", "\n"));
    match value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != default.trim())
    {
        Some(value) => {
            sqlx::query(
                "INSERT INTO strings (key, lang, value) VALUES ($1, $2, $3)
                 ON CONFLICT (key, lang) DO UPDATE SET value = $3, updated_at = now()",
            )
            .bind(&change.key)
            .bind(change.lang.code())
            .bind(value)
            .execute(db)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM strings WHERE key = $1 AND lang = $2")
                .bind(&change.key)
                .bind(change.lang.code())
                .execute(db)
                .await?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_exists_in_every_language() {
        for (key, entry) in Defaults::load().unwrap().0 {
            for lang in Lang::ALL {
                assert!(
                    entry
                        .values
                        .get(&lang)
                        .is_some_and(|v| !v.trim().is_empty()),
                    "{key} is missing in {lang}"
                );
            }
        }
    }
}
