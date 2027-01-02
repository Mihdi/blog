//! The queries behind the article lists.

use content::{
    Lang,
    doc::{Document, Media},
    dto::{ArticleCard, Page},
};
use sqlx::{PgPool, Row, postgres::PgRow, types::Json};

/// The PostgreSQL text-search configuration for each language.
pub fn search_config(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "english",
        Lang::Fr => "french",
        Lang::Es => "spanish",
        Lang::Ar => "arabic",
        // PostgreSQL has no stemmer for Tunsi.
        Lang::Aeb => "simple",
    }
}

/// An article joined with the best translation for `$1`: the language asked
/// for, else the article's own.
macro_rules! cards {
    ($columns:literal, $rest:literal) => {
        concat!(
            "SELECT a.id, a.slug, a.seq, a.tags, a.cover, a.scene, a.revision, a.created_at, a.updated_at,
                    a.published_at, t.lang, t.title, t.description, t.reading_minutes,
                    ARRAY(SELECT x.lang FROM article_translations x
                          WHERE x.article_id = a.id ORDER BY x.lang) AS langs",
            $columns,
            " FROM articles a
              CROSS JOIN LATERAL (
                  SELECT * FROM article_translations t WHERE t.article_id = a.id
                  ORDER BY t.lang = $1 DESC, t.lang = a.default_lang DESC, t.lang LIMIT 1
              ) t ",
            $rest
        )
    };
}

pub fn card(row: &PgRow) -> ArticleCard {
    let langs: Vec<String> = row.get("langs");
    ArticleCard {
        slug: row.get("slug"),
        lang: row.get::<String, _>("lang").parse().unwrap_or(Lang::En),
        langs: langs.iter().filter_map(|l| l.parse().ok()).collect(),
        title: row.get("title"),
        description: row.get("description"),
        tags: row.get("tags"),
        seq: row.get("seq"),
        cover: row.get::<Option<Json<Media>>, _>("cover").map(|j| j.0),
        scene: row
            .get::<Option<String>, _>("scene")
            .and_then(|s| s.parse().ok()),
        reading_minutes: row.get("reading_minutes"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        published: row
            .get::<Option<chrono::DateTime<chrono::Utc>>, _>("published_at")
            .is_some(),
    }
}

pub struct Filter {
    pub lang: Lang,
    pub q: String,
    pub tag: String,
    pub page: i64,
    pub per_page: i64,
}

pub async fn list(db: &PgPool, f: &Filter) -> sqlx::Result<Page<ArticleCard>> {
    let found = matching(db, f, false).await?;
    // Words that are nowhere are probably mistyped.
    if found.items.is_empty() && !f.q.is_empty() {
        matching(db, f, true).await
    } else {
        Ok(found)
    }
}

/// Words are matched by their stem in every language at once, and parts of
/// words on the title and description, which also forgive typing mistakes.
async fn matching(db: &PgPool, f: &Filter, mistyped: bool) -> sqlx::Result<Page<ArticleCard>> {
    let rows = sqlx::query(cards!(
        ", count(*) OVER () AS total",
        "CROSS JOIN LATERAL (
             SELECT max(
                 CASE WHEN $2 = '' THEN 1 ELSE
                     greatest(
                         CASE WHEN s.search @@ t.words THEN 0.01 + ts_rank(s.search, t.words) ELSE 0 END,
                         CASE WHEN strpos(s.folded, lower(unaccent($2))) > 0 THEN 0.5 ELSE 0 END,
                         CASE WHEN $6 AND length($2) > 3
                                   AND word_similarity(lower(unaccent($2)), s.folded) > 0.45
                              THEN 0.2 ELSE 0 END)
                 END) AS rank
             FROM article_translations s
             CROSS JOIN LATERAL websearch_to_tsquery(
                 (CASE s.lang WHEN 'en' THEN 'english' WHEN 'fr' THEN 'french'
                              WHEN 'es' THEN 'spanish' WHEN 'ar' THEN 'arabic'
                              ELSE 'simple' END)::regconfig, unaccent($2)) AS t (words)
             WHERE s.article_id = a.id
         ) r
         WHERE a.published_at IS NOT NULL
           AND ($3 = '' OR a.tags @> ARRAY[$3])
           AND r.rank > 0
         ORDER BY r.rank DESC, a.created_at DESC, a.seq DESC
         LIMIT $4 OFFSET $5"
    ))
    .bind(f.lang.code())
    .bind(&f.q)
    .bind(&f.tag)
    .bind(f.per_page)
    .bind((f.page - 1) * f.per_page)
    .bind(mistyped)
    .fetch_all(db)
    .await?;
    Ok(Page {
        total: rows.first().map_or(0, |r| r.get("total")),
        items: rows.iter().map(card).collect(),
        page: f.page,
        per_page: f.per_page,
    })
}

pub async fn list_all(db: &PgPool, lang: Lang) -> sqlx::Result<Vec<PgRow>> {
    sqlx::query(cards!("", "ORDER BY a.created_at DESC, a.seq DESC"))
        .bind(lang.code())
        .fetch_all(db)
        .await
}

pub async fn find(
    db: &PgPool,
    slug: &str,
    lang: Lang,
    drafts: bool,
) -> sqlx::Result<Option<(ArticleCard, Document)>> {
    let row = sqlx::query(cards!(
        ", t.doc",
        "WHERE a.slug = $2 AND ($3 OR a.published_at IS NOT NULL)"
    ))
    .bind(lang.code())
    .bind(slug)
    .bind(drafts)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| (card(&r), r.get::<Json<Document>, _>("doc").0)))
}

/// The next older article, or the newest once there is none.
pub async fn after(db: &PgPool, of: &ArticleCard, lang: Lang) -> sqlx::Result<Option<ArticleCard>> {
    let row = sqlx::query(cards!(
        "",
        "WHERE a.published_at IS NOT NULL AND a.slug <> $2
         ORDER BY (a.created_at, a.seq) < ($3, $4) DESC, a.created_at DESC, a.seq DESC
         LIMIT 1"
    ))
    .bind(lang.code())
    .bind(&of.slug)
    .bind(of.created_at)
    .bind(of.seq)
    .fetch_optional(db)
    .await?;
    Ok(row.as_ref().map(card))
}
