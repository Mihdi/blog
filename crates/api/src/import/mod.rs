//! From a tarball to an article.

pub mod archive;
pub mod highlight;
pub mod markdown;
pub mod media;
pub mod metadata;

use crate::state::App;
use archive::Archive;
use content::{
    Lang, Scene,
    doc::{Asset, Block, Document, Media, MediaKind, inline_text},
};
use futures_util::{StreamExt, TryStreamExt, stream};
use media::Store;
use metadata::{Localised, Metadata};
use sqlx::Row;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};
use uuid::Uuid;

/// The tarball's author can fix these, so they are told exactly what is wrong.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ImportError {
    pub message: String,
    pub details: Vec<String>,
}

impl ImportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            details: Vec::new(),
        }
    }
}

/// One language of an article, ready to be stored.
pub struct Translation {
    pub title: String,
    pub description: String,
    pub doc: Document,
}

pub struct Prepared {
    pub slug: Option<String>,
    pub default_lang: Lang,
    pub tags: Vec<String>,
    pub cover: Option<Media>,
    pub scene: Option<Scene>,
    pub translations: BTreeMap<Lang, Translation>,
    pub warnings: Vec<String>,
}

/// Reads the tarball, converts it and stores its media. Nothing is visible to
/// readers until [`save`] commits.
pub async fn prepare(app: &App, tarball: &Path) -> anyhow::Result<Prepared> {
    let path = tarball.to_owned();
    let limit = app.config.max_upload_bytes * 4;
    let (archive, parsed) = tokio::task::spawn_blocking(move || {
        let archive = Archive::open(&path, limit)?;
        let parsed = parse(&archive)?;
        Ok::<_, ImportError>((archive, parsed))
    })
    .await??;
    let Parsed {
        metadata,
        default_lang,
        mut docs,
        mut warnings,
    } = parsed;

    // Collect every reference first, so each file is read or downloaded once.
    let mut wanted: BTreeSet<Reference> = BTreeSet::new();
    for (_, dir, parsed) in &mut docs {
        parsed.doc.visit_assets(&mut |asset| match asset {
            Asset::Media(m) => drop(wanted.insert(Reference::new(dir, &m.src))),
            Asset::Link(href) => {
                let reference = Reference::new(dir, href);
                if matches!(&reference, Reference::Local(p) if archive.contains(p)) {
                    wanted.insert(reference);
                }
            }
        });
    }
    let cover_ref = metadata.image.as_deref().map(|src| Reference::new("", src));
    wanted.extend(cover_ref.clone());

    let store = Store::new(app);
    let resolved: Vec<(Reference, Result<Media, String>)> = stream::iter(wanted)
        .map(|reference| {
            let (store, archive) = (&store, &archive);
            async move {
                let media = match &reference {
                    Reference::Local(path) => match archive.path(path) {
                        Some(file) => store.keep_file(file).await,
                        None => Err(anyhow::anyhow!("is not in the tarball")),
                    },
                    Reference::Remote(url) => store.keep_url(url).await,
                };
                let media = media.map_err(|e| format!("{}: {e:#}", reference.name()));
                Ok::<_, anyhow::Error>((reference, media))
            }
        })
        .buffer_unordered(4)
        .try_collect()
        .await?;

    let mut found: HashMap<Reference, Media> = HashMap::new();
    let mut missing = Vec::new();
    for (reference, media) in resolved {
        match media {
            Ok(media) => drop(found.insert(reference, media)),
            Err(e) => missing.push(e),
        }
    }
    if !missing.is_empty() {
        missing.sort();
        return Err(ImportError {
            message: "Some media could not be fetched, so nothing was imported.".into(),
            details: missing,
        }
        .into());
    }

    let mut translations = BTreeMap::new();
    for (lang, dir, parsed) in docs {
        let markdown::Parsed {
            mut doc,
            title: front_title,
            warnings: found_warnings,
        } = parsed;
        warnings.extend(found_warnings.into_iter().map(|w| format!("{lang}: {w}")));
        doc.visit_assets(&mut |asset| match asset {
            Asset::Media(m) => {
                if let Some(kept) = found.get(&Reference::new(&dir, &m.src)) {
                    let (alt, caption, zoom) =
                        (std::mem::take(&mut m.alt), m.caption.take(), m.zoom);
                    *m = Media {
                        alt,
                        caption,
                        zoom,
                        ..kept.clone()
                    };
                    if m.kind == MediaKind::Image && m.alt.is_empty() {
                        warnings.push(format!("{lang}: an image has no description (alt text)"));
                    }
                }
            }
            Asset::Link(href) => {
                if let Some(kept) = found.get(&Reference::new(&dir, href)) {
                    *href = kept.src.clone();
                }
            }
        });

        let heading = match doc.blocks.first() {
            Some(Block::Heading { level: 1, c, .. }) => Some(inline_text(c)),
            _ => None,
        };
        let title = metadata
            .title
            .as_ref()
            .and_then(|t| t.get(lang, default_lang))
            .or(front_title)
            .or_else(|| heading.clone())
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                ImportError::new(format!(
                    "The {lang} version has no title. Add one to metadata.toml or start the \
                     Markdown with a first-level heading."
                ))
            })?;
        // The page shows the title itself, so a heading that repeats it goes.
        if heading.is_some() {
            doc.blocks.remove(0);
            if doc.outline.first().is_some_and(|e| e.level == 1) {
                doc.outline.remove(0);
            }
        }
        let description = metadata
            .description
            .as_ref()
            .and_then(|d| d.get(lang, default_lang))
            .unwrap_or_default();
        if description.is_empty() {
            warnings.push(format!("{lang}: metadata.toml has no description"));
        }
        translations.insert(
            lang,
            Translation {
                title,
                description,
                doc,
            },
        );
    }

    let cover = cover_ref.and_then(|r| found.remove(&r));
    if cover.as_ref().is_some_and(|c| c.kind != MediaKind::Image) {
        return Err(ImportError::new("The preview in metadata.toml is not an image.").into());
    }
    let scene = metadata::scene(metadata.scene.as_deref()).unwrap_or_else(|warning| {
        warnings.push(warning);
        None
    });
    warnings.sort();
    warnings.dedup();
    Ok(Prepared {
        slug: metadata.slug.map(slug::slugify).filter(|s| !s.is_empty()),
        default_lang,
        tags: metadata::clean_tags(metadata.tags),
        cover,
        scene,
        translations,
        warnings,
    })
}

struct Parsed {
    metadata: Metadata,
    default_lang: Lang,
    docs: Vec<(Lang, String, markdown::Parsed)>,
    warnings: Vec<String>,
}

fn parse(archive: &Archive) -> Result<Parsed, ImportError> {
    let text = archive
        .read_text("metadata.toml")
        .ok_or_else(|| ImportError::new("The tarball has no metadata.toml."))??;
    let (metadata, mut warnings) = metadata::parse(&text)?;

    let files: Vec<String> = archive.markdown_files();
    if files.is_empty() {
        return Err(ImportError::new("The tarball has no Markdown file."));
    }
    let declared = metadata
        .language
        .as_deref()
        .map(|l| {
            l.parse::<Lang>()
                .map_err(|e| ImportError::new(format!("metadata.toml: language = \"{l}\": {e}")))
        })
        .transpose()?;

    let mut by_lang: BTreeMap<Lang, String> = BTreeMap::new();
    for file in files {
        let lang = match metadata::lang_of_file(&file).or(declared) {
            Some(lang) => lang,
            None => {
                warnings.push(format!(
                    "{file}: no language in the file name or metadata.toml, so it was read as \
                     English"
                ));
                Lang::En
            }
        };
        if let Some(other) = by_lang.insert(lang, file.clone()) {
            return Err(ImportError {
                message: format!("Two Markdown files are both in {}.", lang.endonym()),
                details: vec![other, file, "Name them like article.fr.md or fr.md.".into()],
            });
        }
    }
    let default_lang = declared
        .filter(|l| by_lang.contains_key(l))
        .or_else(|| by_lang.keys().next().copied())
        .unwrap_or(Lang::En);

    let mut docs = Vec::new();
    for (lang, file) in by_lang {
        let source = archive
            .read_text(&file)
            .unwrap_or_else(|| Ok(String::new()))?;
        let dir = file
            .rsplit_once('/')
            .map(|(d, _)| d.to_owned())
            .unwrap_or_default();
        docs.push((lang, dir, markdown::parse(&source, lang.code())));
    }
    Ok(Parsed {
        metadata,
        default_lang,
        docs,
        warnings,
    })
}

/// What a Markdown file points at.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Reference {
    Local(String),
    Remote(String),
}

impl Reference {
    fn new(dir: &str, src: &str) -> Reference {
        let src = src.trim();
        if src.starts_with("http://") || src.starts_with("https://") {
            return Reference::Remote(src.to_owned());
        }
        if let Some(rest) = src.strip_prefix("//") {
            return Reference::Remote(format!("https://{rest}"));
        }
        let bare = src.split(['?', '#']).next().unwrap_or_default();
        let decoded = percent_encoding::percent_decode_str(bare).decode_utf8_lossy();
        Reference::Local(archive::join(dir, &decoded.replace('\\', "/")))
    }

    fn name(&self) -> &str {
        match self {
            Reference::Local(s) | Reference::Remote(s) => s,
        }
    }
}

/// Which article an import lands on.
pub enum Target {
    New,
    Existing(Uuid),
}

pub struct Saved {
    pub id: Uuid,
    pub slug: String,
    pub revision: i32,
}

/// Writes a prepared article in one transaction. An update keeps the address
/// and the creation date, and moves the modification date.
pub async fn save(app: &App, target: Target, article: &Prepared) -> anyhow::Result<Saved> {
    let mut tx = app.db.begin().await?;
    let cover = article.cover.as_ref().map(sqlx::types::Json);
    let scene = article.scene.map(Scene::name);
    let row = match target {
        Target::New => {
            let title = &article.translations[&article.default_lang].title;
            let slug = article.slug.clone().unwrap_or_else(|| slug::slugify(title));
            if slug.is_empty() {
                return Err(ImportError::new(
                    "No address can be made from the title. Add a slug to metadata.toml.",
                )
                .into());
            }
            sqlx::query(
                "INSERT INTO articles (id, slug, default_lang, tags, cover, scene)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (slug) DO NOTHING
                 RETURNING id, slug, revision",
            )
            .bind(Uuid::new_v4())
            .bind(&slug)
            .bind(article.default_lang.code())
            .bind(&article.tags)
            .bind(cover)
            .bind(scene)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(crate::error::Error::SlugTaken(slug))?
        }
        Target::Existing(id) => sqlx::query(
            "UPDATE articles
             SET default_lang = $2, tags = $3, cover = $4, scene = $5, updated_at = now(),
                 revision = revision + 1
             WHERE id = $1
             RETURNING id, slug, revision",
        )
        .bind(id)
        .bind(article.default_lang.code())
        .bind(&article.tags)
        .bind(cover)
        .bind(scene)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(crate::error::Error::NotFound)?,
    };
    let saved = Saved {
        id: row.get("id"),
        slug: row.get("slug"),
        revision: row.get("revision"),
    };

    sqlx::query("DELETE FROM article_translations WHERE article_id = $1")
        .bind(saved.id)
        .execute(&mut *tx)
        .await?;
    let mut files: BTreeSet<String> = BTreeSet::new();
    files.extend(
        article
            .cover
            .iter()
            .map(|m| media::file_name(&m.src).to_owned()),
    );

    for (lang, t) in &article.translations {
        let text = t.doc.plain_text();
        let minutes = text.split_whitespace().count().div_ceil(220).max(1) as i32;
        sqlx::query(
            "INSERT INTO article_translations
                 (article_id, lang, title, description, doc, reading_minutes, folded, search)
             VALUES ($1, $2, $3, $4, $5, $6,
                 lower(unaccent($3 || ' ' || $4 || ' ' || $8)),
                 setweight(to_tsvector($7::text::regconfig, unaccent($3)), 'A')
                 || setweight(to_tsvector($7::text::regconfig, unaccent($4 || ' ' || $8)), 'B')
                 || setweight(to_tsvector($7::text::regconfig, unaccent($9)), 'C'))",
        )
        .bind(saved.id)
        .bind(lang.code())
        .bind(&t.title)
        .bind(&t.description)
        .bind(sqlx::types::Json(&t.doc))
        .bind(minutes)
        .bind(crate::db::search_config(*lang))
        .bind(article.tags.join(" "))
        // A tsvector holds at most 1 MB.
        .bind(text.chars().take(200_000).collect::<String>())
        .execute(&mut *tx)
        .await?;

        t.doc.clone().visit_assets(&mut |asset| match asset {
            Asset::Media(m) => {
                files.insert(media::file_name(&m.src).to_owned());
            }
            Asset::Link(href) if href.starts_with(media::PUBLIC_PATH) => {
                files.insert(media::file_name(href).to_owned());
            }
            Asset::Link(_) => {}
        });
    }
    sqlx::query("DELETE FROM article_media WHERE article_id = $1")
        .bind(saved.id)
        .execute(&mut *tx)
        .await?;
    // An image's `src` can be one of its renditions, which belong to it.
    sqlx::query(
        "INSERT INTO article_media (article_id, file)
         SELECT DISTINCT $1::uuid, m.file FROM media m
         WHERE m.file = ANY($2) OR m.renditions && $2",
    )
    .bind(saved.id)
    .bind(files.into_iter().collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(saved)
}

impl Localised {
    fn get(&self, lang: Lang, default: Lang) -> Option<String> {
        match self {
            Localised::One(s) => Some(s.trim().to_owned()),
            Localised::Many(map) => {
                let find = |wanted: Lang| {
                    map.iter()
                        .find(|(k, _)| k.parse::<Lang>().is_ok_and(|l| l == wanted))
                        .map(|(_, v)| v.trim().to_owned())
                };
                find(lang).or_else(|| find(default))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_resolved_against_the_markdown_file() {
        assert_eq!(
            Reference::new("text", "../img/a%20b.png?x=1"),
            Reference::Local("img/a b.png".into())
        );
        assert_eq!(
            Reference::new("", "./a.png"),
            Reference::Local("a.png".into())
        );
        assert_eq!(
            Reference::new("x", "//cdn.example/a.png"),
            Reference::Remote("https://cdn.example/a.png".into())
        );
    }
}
