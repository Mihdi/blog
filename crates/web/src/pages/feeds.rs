use super::{Visit, failed};
use crate::state::App;
use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use content::Lang;
use maud::{Html as Markup, html};

const DECLARATION: Markup =
    Markup::from_already_escaped_const("<?xml version=\"1.0\" encoding=\"utf-8\"?>");

pub async fn atom(visit: Visit) -> Response {
    let articles = match visit.app.api.all_articles(visit.lang()).await {
        Ok(a) => a,
        Err(e) => return failed(&visit, e),
    };
    let (t, base) = (&visit.t, &visit.app.config.public_url);
    let home = format!("{base}/{}", t.lang);
    let newest = articles
        .iter()
        .map(|a| a.updated_at)
        .max()
        .unwrap_or_default();
    let feed = html! {
        (DECLARATION)
        feed xmlns="http://www.w3.org/2005/Atom" xml:lang=(t.lang.html()) {
            title { (t.get("site.name")) }
            subtitle { (t.get("site.tagline")) }
            id { (home) }
            link href=(home) {}
            link rel="self" href=(format!("{home}/feed.xml")) {}
            updated { (newest.to_rfc3339()) }
            author { name { (t.get("site.name")) } }
            @for a in &articles {
                @let url = format!("{home}/articles/{}", a.slug);
                entry {
                    title { (a.title) }
                    id { (url) }
                    link href=(url) {}
                    published { (a.created_at.to_rfc3339()) }
                    updated { (a.updated_at.to_rfc3339()) }
                    summary { (a.description) }
                    @for tag in &a.tags { category term=(tag) {} }
                }
            }
        }
    };
    (
        [(header::CONTENT_TYPE, "application/atom+xml; charset=utf-8")],
        feed.into_string(),
    )
        .into_response()
}

pub async fn sitemap(State(app): State<App>) -> Response {
    let Ok(articles) = app.api.all_articles(Lang::En).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let base = &app.config.public_url;
    let map = html! {
        (DECLARATION)
        urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" {
            @for lang in Lang::ALL {
                @for page in ["", "/plan", "/about", "/contact"] { url { loc { (base) "/" (lang) (page) } } }
            }
            @for a in &articles {
                @for lang in &a.langs {
                    url {
                        loc { (base) "/" (lang) "/articles/" (a.slug) }
                        lastmod { (a.updated_at.to_rfc3339()) }
                    }
                }
            }
        }
    };
    (
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        map.into_string(),
    )
        .into_response()
}

pub async fn robots(State(app): State<App>) -> String {
    format!(
        "User-agent: *\nDisallow: /admin\nDisallow: /auth/\nDisallow: /grafana/\n\
         Sitemap: {}/sitemap.xml\n",
        app.config.public_url
    )
}
