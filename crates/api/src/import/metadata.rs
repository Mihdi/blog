use super::ImportError;
use content::{Lang, Scene};
use serde::Deserialize;
use std::collections::BTreeMap;

/// `metadata.toml`. Dates are missing on purpose: the back-end keeps them.
#[derive(Debug, Default, Deserialize)]
pub struct Metadata {
    pub slug: Option<String>,
    pub title: Option<Localised>,
    pub description: Option<Localised>,
    pub image: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub language: Option<String>,
    /// A page of its own, see [`Scene`].
    pub scene: Option<String>,
}

/// A text, or the same text in several languages.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Localised {
    One(String),
    Many(BTreeMap<String, String>),
}

const KNOWN: [&str; 7] = [
    "slug",
    "title",
    "description",
    "image",
    "tags",
    "language",
    "scene",
];

pub fn parse(text: &str) -> Result<(Metadata, Vec<String>), ImportError> {
    let bad = |e: toml::de::Error| ImportError {
        message: "metadata.toml could not be read.".into(),
        details: e.to_string().lines().map(str::to_owned).collect(),
    };
    let table: toml::Table = toml::from_str(text).map_err(bad)?;
    let warnings = table
        .keys()
        .filter(|k| !KNOWN.contains(&k.as_str()))
        .map(|k| match k.as_str() {
            "date" | "created" | "updated" | "created_at" | "updated_at" => {
                format!("metadata.toml: \"{k}\" was ignored, because the site keeps the dates")
            }
            _ => format!("metadata.toml: \"{k}\" is not used"),
        })
        .collect();
    Ok((toml::from_str(text).map_err(bad)?, warnings))
}

/// The page the article asks for, or a warning if there is none by that name.
pub fn scene(name: Option<&str>) -> Result<Option<Scene>, String> {
    name.map(|name| {
        name.parse().map_err(|()| {
            let known = Scene::ALL.map(Scene::name).join(", ");
            format!("metadata.toml: there is no scene \"{name}\", only: {known}")
        })
    })
    .transpose()
}

/// Tags are compared by their address form: lower case, with dashes.
pub fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag
            .trim()
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        let tag: String = tag
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

/// `fr.md`, `article.fr.md`, `article-fr.md`, `article_fr.md` and `fr/article.md`
/// are all French.
pub fn lang_of_file(path: &str) -> Option<Lang> {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    if let Ok(lang) = stem.parse() {
        return Some(lang);
    }
    stem.rsplit(['.', '-', '_'])
        .next()
        .filter(|last| last.len() < stem.len())
        .and_then(|last| last.parse().ok())
        .or_else(|| dir.rsplit('/').next()?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_come_from_file_names() {
        for (file, lang) in [
            ("fr.md", Some(Lang::Fr)),
            ("article.ar.md", Some(Lang::Ar)),
            ("strange-loops_es.md", Some(Lang::Es)),
            ("a.tunsi.markdown", Some(Lang::Aeb)),
            ("en/index.md", Some(Lang::En)),
            ("article.md", None),
            ("on-loops.md", None),
        ] {
            assert_eq!(lang_of_file(file), lang, "{file}");
        }
    }

    #[test]
    fn an_unknown_scene_is_only_a_warning() {
        assert_eq!(scene(None), Ok(None));
        assert_eq!(scene(Some("endymion")), Ok(Some(Scene::Endymion)));
        assert!(scene(Some("opera")).unwrap_err().contains("endymion"));
    }

    #[test]
    fn dates_are_refused_politely() {
        let (meta, warnings) =
            parse("date = 2020-01-01\ntags = [\"Set Theory\"]\n[title]\nen = \"x\"").unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(clean_tags(meta.tags), ["set-theory"]);
    }
}
