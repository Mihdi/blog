//! The plan of the house: many rooms at once, next to each other. It is a page
//! of its own, and the client unfolds the same rooms over any other page.

use super::{Visit, failed, home, layout::Frame, respond};
use crate::{
    api::{ApiError, Search},
    render,
};
use axum::{
    extract::Query,
    response::{Html, IntoResponse, Response},
};
use content::dto::{ArticleCard, Page};
use maud::{Html as Markup, html};
use serde::Deserialize;

/// Two floors of the pattern in `70-plan.css`, so that every run ends flush.
const ROOMS: u8 = 16;

#[derive(Deserialize)]
pub struct Floor {
    page: Option<i64>,
}

async fn find(visit: &Visit, floor: &Floor) -> Result<Page<ArticleCard>, ApiError> {
    let search = Search {
        lang: visit.lang(),
        q: "",
        tag: "",
        page: floor.page.unwrap_or(1).max(1),
        per_page: ROOMS,
    };
    visit.app.api.articles(search).await
}

pub async fn page(visit: Visit, Query(floor): Query<Floor>) -> Response {
    let found = match find(&visit, &floor).await {
        Ok(found) => found,
        Err(e) => return failed(&visit, e),
    };
    let t = &visit.t;
    let mut frame = Frame::new(&visit, "plan", t.get("nav.plan_title"));
    frame.twin = Some("/plan".into());
    let content = html! {
        main #main.whole tabindex="-1" {
            h1 { (t.get("nav.plan_title")) }
            div.chambers { (chambers(&visit, &found)) }
        }
    };
    respond(&visit, frame.wrap(content))
}

/// The rooms on their own, for the client.
pub async fn rooms(visit: Visit, Query(floor): Query<Floor>) -> Response {
    match find(&visit, &floor).await {
        Ok(found) => Html(chambers(&visit, &found).into_string()).into_response(),
        Err(e) => failed(&visit, e),
    }
}

fn chambers(visit: &Visit, found: &Page<ArticleCard>) -> Markup {
    let t = &visit.t;
    let next = (found.page * found.per_page < found.total).then_some(found.page + 1);
    html! {
        @for card in &found.items {
            a.chamber href=(format!("/{}/articles/{}", t.lang, card.slug)) data-slug=(card.slug)
                data-tone=(visit.tone(card.seq)) {
                span.mural {
                    @match &card.cover {
                        Some(cover) if card.scene.is_none() => { (render::picture(cover, "(min-width: 52rem) 40vw, 90vw", "mural-photo", false)) }
                        _ => { (home::mural(card, false)) }
                    }
                }
                span.plaque {
                    span.name lang=[(card.lang != t.lang).then(|| card.lang.html())]
                        dir=[(card.lang != t.lang).then(|| card.lang.dir())] { (card.title) }
                    time datetime=(card.created_at.to_rfc3339()) { (t.date(card.created_at)) }
                }
            }
        }
        @if let Some(page) = next {
            a.more rel="next" href=(format!("/{}/plan?page={page}", t.lang))
                data-next=(format!("/{}/plan/rooms?page={page}", t.lang)) { (t.get("home.deeper")) }
        }
    }
}
