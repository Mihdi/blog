use super::{Visit, failed, home, layout::Frame, measure, respond, scene};
use crate::render;
use axum::{
    extract::{Path, Query},
    response::Response,
};
use content::{Lang, Scene, doc::Block, dto::Article};
use maud::{Html as Markup, html};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Reading {
    /// Reads the text in another language than the page around it.
    text: Option<String>,
}

pub async fn page(
    visit: Visit,
    Path((_, slug)): Path<(String, String)>,
    Query(reading): Query<Reading>,
) -> Response {
    let lang = reading
        .text
        .and_then(|l| l.parse().ok())
        .unwrap_or(visit.lang());
    let mut found = visit.app.api.article(&slug, lang, None).await;
    if found.is_err()
        && let Some(token) = visit.token().await
    {
        found = visit.app.api.article(&slug, lang, Some(&token)).await;
    }
    let article = match found {
        Ok(a) => a,
        Err(e) => return failed(&visit, e),
    };
    let card = &article.card;
    let mut frame = Frame::new(&visit, "article", &card.title);
    frame.description = card.description.clone();
    frame.tone = visit.tone(card.seq);
    frame.twin = Some(format!("/articles/{}", card.slug));
    frame.langs = card.langs.clone();
    frame.image = card.cover.as_ref().map(|c| c.src.clone());
    frame.index = card.published && card.lang == visit.lang();
    frame.scene = card.scene;
    frame.slug = card.published.then_some(card.slug.as_str());
    respond(&visit, frame.wrap(content(&visit, &article)))
}

fn content(visit: &Visit, article: &Article) -> Markup {
    let t = &visit.t;
    let Article { card, doc, next } = article;
    let foreign = card.lang != t.lang;
    let (text_lang, text_dir) = (card.lang.html(), card.lang.dir());
    let outlined = doc.outline.len() > 2 && !doc.blocks.iter().any(|b| matches!(b, Block::Toc));
    // Dates move by a moment even when nobody updates anything.
    let updated = (card.updated_at - card.created_at).num_minutes() > 0;
    html! {
        main #main tabindex="-1" {
            article {
                header.threshold data-tone=(visit.tone(card.seq)) {
                    div.mural { (home::mural(card, true)) }
                    div.inscription {
                        @if !card.published { p.draft { (t.get("article.draft")) } }
                        h1.title style=(measure(&card.title)) lang=(text_lang) dir=(text_dir) { (card.title) }
                        p.lede lang=(text_lang) dir=(text_dir) { (card.description) }
                        p.meta {
                            time datetime=(card.created_at.to_rfc3339()) { (t.date(card.created_at)) }
                            @if updated {
                                span { (t.get("article.updated")) " "
                                    time datetime=(card.updated_at.to_rfc3339()) { (t.date(card.updated_at)) }
                                }
                            }
                            span { (t.fill("article.minutes", &[("n", &card.reading_minutes.to_string())])) }
                        }
                        @if !card.tags.is_empty() {
                            ul.tags {
                                @for tag in &card.tags {
                                    li { a href=(format!("/{}?tag={tag}", t.lang)) { (t.tag(tag)) } }
                                }
                            }
                        }
                    }
                }
                div.corridor.endymion[card.scene == Some(Scene::Endymion)] {
                    @if card.scene == Some(Scene::Endymion) { (scene::firmament(visit)) }
                    @if foreign || card.langs.len() > 1 {
                        div.versions {
                            @if foreign {
                                p { (t.fill("article.untranslated", &[("lang", card.lang.endonym())])) }
                            }
                            ul aria-label=(t.get("article.versions")) {
                                @for l in &card.langs { li { (version(t.lang, card.lang, *l, &card.slug)) } }
                            }
                        }
                    }
                    @if outlined {
                        nav.outline aria-label=(t.get("article.outline")) { (render::stairs(&doc.outline)) }
                    }
                    div.prose lang=(text_lang) dir=(text_dir) {
                        @match card.scene {
                            Some(Scene::Endymion) => (scene::endymion(doc, t)),
                            None => (render::document(doc, t)),
                        }
                    }
                }
            }
            @if let Some(next) = next {
                section.exit aria-label=(t.get("article.next")) {
                    p.exit-hint { (t.get("article.next")) }
                    div.doorway { (home::room(visit, next, 0, false)) }
                }
            }
        }
        (descent())
    }
}

/// A link to the text in `to`. The page around it changes too, when it can.
fn version(page: Lang, now: Lang, to: Lang, slug: &str) -> Markup {
    html! {
        a href=(format!("/{to}/articles/{slug}")) hreflang=(to.html()) lang=(to.html())
            aria-current=[(to == now && to == page).then_some("true")] { (to.endonym()) }
    }
}

/// Rooms within rooms that light up one by one on the way down.
fn descent() -> Markup {
    html! {
        svg.descent viewBox="0 0 40 40" width="40" height="40" aria-hidden="true" {
            @for i in 0..8 {
                @let inset = 1.0 + f64::from(i) * 2.4;
                rect style=(format!("--i:{i}")) x=(inset) y=(inset)
                    width=(40.0 - 2.0 * inset) height=(40.0 - 2.0 * inset) {}
            }
        }
    }
}
