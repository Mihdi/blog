use super::{Visit, layout::Frame, measure};
use crate::api::ApiError;
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use maud::{Html as Markup, html};

/// A room whose door leads back into the same room.
pub fn not_found(visit: &Visit) -> Response {
    let t = &visit.t;
    let page = recursion(visit, t.get("error.lost_title"), t.get("error.lost"), 4);
    (StatusCode::NOT_FOUND, Html(page.into_string())).into_response()
}

pub fn broken(visit: &Visit) -> Response {
    let t = &visit.t;
    let page = recursion(visit, t.get("error.broken_title"), t.get("error.broken"), 1);
    (StatusCode::BAD_GATEWAY, Html(page.into_string())).into_response()
}

pub fn forbidden(visit: &Visit) -> Response {
    let t = &visit.t;
    let page = recursion(
        visit,
        t.get("error.forbidden_title"),
        t.get("error.forbidden"),
        1,
    );
    (StatusCode::FORBIDDEN, Html(page.into_string())).into_response()
}

/// Without the API there are not even words to apologise with.
pub fn unavailable(error: ApiError) -> Response {
    tracing::error!(?error, "no texts to build a page with");
    let page = "<!doctype html><meta name=viewport content=\"width=device-width\">\
                <title>503</title><style>:root{color-scheme:light dark;font:1.5rem Georgia,serif}\
                body{display:grid;place-content:center;min-height:90vh}</style><p>503</p>";
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [("retry-after", "10")],
        Html(page),
    )
        .into_response()
}

fn recursion(visit: &Visit, title: &str, text: &str, tone: usize) -> Markup {
    let t = &visit.t;
    let mut frame = Frame::new(visit, "lost", title);
    frame.index = false;
    frame.tone = tone;
    let content = html! {
        main #main.lost data-tone=(tone) tabindex="-1" {
            div.recursion {
                h1.title style=(measure(title)) { (title) }
                p.lede { (text) }
                a href=(format!("/{}", t.lang)) { (t.get("error.home")) }
                (again(title, 7))
            }
        }
    };
    frame.wrap(content)
}

fn again(title: &str, left: u8) -> Markup {
    html! {
        div.recursion aria-hidden="true" {
            p.again-title { (title) }
            @if left > 0 { (again(title, left - 1)) }
        }
    }
}
