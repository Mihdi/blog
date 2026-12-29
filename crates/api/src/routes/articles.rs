use crate::{
    db::{self, Filter},
    error::{Error, Result},
    import::markdown,
    metrics,
    state::App,
    strings,
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use content::{
    Lang,
    doc::Document,
    dto::{Article, ArticleCard, Page, TagCount},
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct ListQuery {
    lang: Option<String>,
    #[serde(default)]
    q: String,
    #[serde(default)]
    tag: String,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Deserialize)]
pub struct LangQuery {
    lang: Option<String>,
}

impl LangQuery {
    pub fn lang(&self) -> Result<Lang> {
        parse_lang(self.lang.as_deref())
    }
}

fn parse_lang(code: Option<&str>) -> Result<Lang> {
    code.map_or(Ok(Lang::En), |c| {
        c.parse()
            .map_err(|_| Error::BadRequest("unknown lang".into()))
    })
}

pub async fn health(State(app): State<App>) -> Result<&'static str> {
    sqlx::query("SELECT 1").execute(&app.db).await?;
    Ok("ok")
}

pub async fn list(
    State(app): State<App>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Page<ArticleCard>>> {
    let filter = Filter {
        lang: parse_lang(query.lang.as_deref())?,
        q: query.q.trim().chars().take(200).collect(),
        tag: query.tag.trim().to_lowercase(),
        page: query.page.unwrap_or(1).clamp(1, 100_000),
        per_page: query.per_page.unwrap_or(8).clamp(1, 50),
    };
    let page = db::list(&app.db, &filter).await?;
    if !filter.q.is_empty() && filter.page == 1 {
        let found = if page.total > 0 { "yes" } else { "no" };
        metrics::SEARCHES.with_label_values(&[found]).inc();
    }
    Ok(Json(page))
}

pub async fn one(
    State(app): State<App>,
    Path(slug): Path<String>,
    Query(query): Query<LangQuery>,
) -> Result<Json<Article>> {
    read(&app, &slug, query.lang()?, false).await
}

pub async fn read(app: &App, slug: &str, lang: Lang, drafts: bool) -> Result<Json<Article>> {
    let (card, doc) = db::find(&app.db, slug, lang, drafts)
        .await?
        .ok_or(Error::NotFound)?;
    let next = db::after(&app.db, &card, lang).await?.map(Box::new);
    Ok(Json(Article { card, doc, next }))
}

pub async fn tags(State(app): State<App>) -> Result<Json<Vec<TagCount>>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT tag, count(*) FROM articles, unnest(tags) AS tag
         WHERE published_at IS NOT NULL GROUP BY tag ORDER BY count(*) DESC, tag",
    )
    .fetch_all(&app.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(tag, count)| TagCount { tag, count })
            .collect(),
    ))
}

pub async fn strings(
    State(app): State<App>,
    Path(lang): Path<String>,
) -> Result<Json<BTreeMap<String, String>>> {
    Ok(Json(
        strings::all(&app.strings, &app.db, parse_lang(Some(&lang))?).await?,
    ))
}

/// The about page is a text of the site, written in Markdown.
pub async fn about(
    State(app): State<App>,
    Query(query): Query<LangQuery>,
) -> Result<Json<Document>> {
    let lang = query.lang()?;
    let mut texts = strings::all(&app.strings, &app.db, lang).await?;
    let source = texts.remove("about.body").unwrap_or_default();
    let parsed = tokio::task::spawn_blocking(move || markdown::parse(&source, lang.code()))
        .await
        .map_err(anyhow::Error::from)?;
    Ok(Json(parsed.doc))
}
