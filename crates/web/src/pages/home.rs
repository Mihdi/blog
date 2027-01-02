use super::{Visit, failed, icons, layout::Frame, measure, respond};
use crate::{
    api::Search,
    i18n::Texts,
    render::{self, raw},
};
use axum::{
    extract::Query,
    response::{Html, IntoResponse, Response},
};
use content::{
    Scene,
    dto::{ArticleCard, Page, TagCount},
};
use maud::{Html as Markup, html};
use serde::Deserialize;

#[derive(Default, Deserialize)]
pub struct Wanted {
    #[serde(default)]
    q: String,
    #[serde(default)]
    tag: String,
    page: Option<i64>,
}

impl Wanted {
    fn page(&self) -> i64 {
        self.page.unwrap_or(1).max(1)
    }

    fn query(&self, page: i64) -> String {
        let mut url = url::form_urlencoded::Serializer::new(String::new());
        if !self.q.is_empty() {
            url.append_pair("q", &self.q);
        }
        if !self.tag.is_empty() {
            url.append_pair("tag", &self.tag);
        }
        if page > 1 {
            url.append_pair("page", &page.to_string());
        }
        let query = url.finish();
        if query.is_empty() {
            query
        } else {
            format!("?{query}")
        }
    }
}

pub async fn page(visit: Visit, Query(wanted): Query<Wanted>) -> Response {
    let search = Search {
        lang: visit.lang(),
        q: &wanted.q,
        tag: &wanted.tag,
        page: wanted.page(),
        per_page: 8,
    };
    let (found, tags) = tokio::join!(visit.app.api.articles(search), visit.app.api.tags());
    let (found, tags) = match (found, tags) {
        (Ok(f), Ok(t)) => (f, t),
        (Err(e), _) | (_, Err(e)) => return failed(&visit, e),
    };
    let t = &visit.t;
    let mut frame = Frame::new(&visit, "home", t.get("site.name"));
    frame.twin = Some(String::new());
    frame.index = wanted.query(wanted.page()).is_empty();
    let content = html! {
        main #main.house tabindex="-1" {
            (vestibule(t, &wanted, &tags))
            (batch(&visit, &wanted, &found))
        }
        p.depth aria-hidden="true" hidden {
            span.now { "0" } i {} span.all { (found.total) }
            span.again { (t.get("home.again")) }
        }
    };
    respond(&visit, frame.wrap(content))
}

/// The next rooms on their own, for the browser to build onto the house.
pub async fn rooms(visit: Visit, Query(wanted): Query<Wanted>) -> Response {
    let search = Search {
        lang: visit.lang(),
        q: &wanted.q,
        tag: &wanted.tag,
        page: wanted.page(),
        per_page: 8,
    };
    match visit.app.api.articles(search).await {
        Ok(found) => Html(batch(&visit, &wanted, &found).into_string()).into_response(),
        Err(e) => failed(&visit, e),
    }
}

fn vestibule(t: &Texts, wanted: &Wanted, tags: &[TagCount]) -> Markup {
    html! {
        section.room.vestibule.current data-tone="0" data-layout="0" {
            div.mural { (raw(art::threshold())) }
            (icons::sitters())
            div.inscription {
                h1.title style=(measure(t.get("site.name"))) { (t.get("site.name")) }
                p.lede { (t.get("site.tagline")) }
                form.search role="search" action=(format!("/{}", t.lang)) {
                    label for="q" { (t.get("home.search")) }
                    input #q type="search" name="q" value=(wanted.q) maxlength="200"
                        placeholder=(t.get("home.search_hint")) autocomplete="off" enterkeyhint="search";
                    @if !wanted.tag.is_empty() { input type="hidden" name="tag" value=(wanted.tag); }
                    button { (t.get("home.search_go")) }
                }
                @if !tags.is_empty() {
                    ul.tags aria-label=(t.get("home.tags")) {
                        @for TagCount { tag, count } in tags {
                            @let on = *tag == wanted.tag;
                            @let other = Wanted {
                                q: wanted.q.clone(),
                                tag: if on { String::new() } else { tag.clone() },
                                page: None,
                            };
                            li {
                                a href=(format!("/{}{}", t.lang, other.query(1))) data-tag=(tag)
                                    aria-current=[on.then_some("true")] {
                                    (t.tag(tag)) sup { (count) }
                                }
                            }
                        }
                    }
                }
                p.found role="status" data-found=(t.get("home.found")) data-none=(t.get("home.none")) {}
                p.fall { (t.get("home.fall")) }
            }
        }
    }
}

/// A run of rooms and the way to the next run.
fn batch(visit: &Visit, wanted: &Wanted, found: &Page<ArticleCard>) -> Markup {
    let t = &visit.t;
    let first = (found.page - 1) * found.per_page;
    let next = (first + found.per_page < found.total).then(|| wanted.query(found.page + 1));
    html! {
        div.batch data-total=(found.total)
            data-next=[next.as_ref().map(|q| format!("/{}/rooms{q}", t.lang))] {
            @for (i, card) in found.items.iter().enumerate() {
                (room(visit, card, (first as usize + i + 1) % 4, found.page == 1 && i == 0))
            }
            @if found.items.is_empty() {
                section.room.empty data-tone="4" data-layout="1" {
                    div.mural { (raw(art::mural(3))) }
                    div.inscription { h2.title style=(measure(t.get("home.empty"))) { (t.get("home.empty")) } p.lede { (t.get("home.empty_hint")) } }
                }
            }
            @if let Some(q) = next {
                a.deeper rel="next" href=(format!("/{}{q}", t.lang)) { (t.get("home.deeper")) }
            }
        }
    }
}

pub fn room(visit: &Visit, card: &ArticleCard, layout: usize, eager: bool) -> Markup {
    let t = &visit.t;
    let href = format!("/{}/articles/{}", t.lang, card.slug);
    html! {
        article.room data-tone=(visit.tone(card.seq)) data-layout=(layout) data-slug=(card.slug) {
            div.mural { (mural(card, eager)) }
            (icons::sitters())
            div.inscription lang=[(card.lang != t.lang).then(|| card.lang.html())]
                dir=[(card.lang != t.lang).then(|| card.lang.dir())] {
                p.meta {
                    time datetime=(card.created_at.to_rfc3339()) { (t.date(card.created_at)) }
                    span { (t.fill("article.minutes", &[("n", &card.reading_minutes.to_string())])) }
                }
                h2.title style=(measure(&card.title)) { a href=(href) { (card.title) } }
                p.lede { (card.description) }
                @if !card.tags.is_empty() {
                    ul.tags {
                        @for tag in &card.tags {
                            li { a href=(format!("/{}?tag={tag}", t.lang)) data-tag=(tag) { (t.tag(tag)) } }
                        }
                    }
                }
            }
        }
    }
}

/// The article's own picture in the colours of its room, or a drawing.
pub fn mural(card: &ArticleCard, eager: bool) -> Markup {
    if card.scene == Some(Scene::Endymion) {
        return raw(art::endymion(card.seq.unsigned_abs()));
    }
    match &card.cover {
        Some(cover) => html! {
            (render::picture(cover, "(min-width: 60rem) 56vw, 100vw", "mural-photo", eager))
            (icons::keepsakes())
            (icons::floater())
        },
        None => raw(art::mural(card.seq.unsigned_abs())),
    }
}
