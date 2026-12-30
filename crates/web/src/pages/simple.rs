use super::{Visit, cookie, failed, icons, layout::Frame, measure, preferred, respond, to};
use crate::{
    api::ApiError,
    render::{self, raw},
    state::App,
};
use axum::{
    Form, Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use content::dto::{Contact, Event};
use maud::{Html as Markup, html};
use serde::Deserialize;

/// `/` leads to the visitor's language.
pub async fn front_door(jar: CookieJar, headers: HeaderMap) -> Response {
    let mut response = to(&format!("/{}", preferred(&headers, &jar)));
    response.headers_mut().insert(
        header::VARY,
        header::HeaderValue::from_static("Cookie, Accept-Language"),
    );
    response
}

pub async fn theme_css(State(app): State<App>) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];
    (headers, app.theme.look().css.clone()).into_response()
}

pub async fn favicon(State(app): State<App>) -> Response {
    let look = app.theme.look();
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\">\
         <path fill=\"{}\" d=\"M0 0h32v32H0z\"/>\
         <g fill=\"none\" stroke=\"#fff\" stroke-width=\"2\"><circle cx=\"16\" cy=\"16\" r=\"13\"/>\
         <path stroke-linejoin=\"round\" d=\"M16.0 3.6L28.1 18.8L10.6 27.2L6.3 8.3L25.7 8.3L21.4 27.2L3.9 18.8z\"/></g></svg>",
        look.browser.0
    );
    let headers = [
        (header::CONTENT_TYPE, "image/svg+xml"),
        (header::CACHE_CONTROL, "public, max-age=86400"),
    ];
    (headers, svg).into_response()
}

#[derive(Deserialize)]
pub struct Light {
    #[serde(default)]
    back: String,
    /// Missing when the browser has no WebAssembly: then it is the opposite
    /// of the last choice.
    to: Option<String>,
}

pub async fn light(State(app): State<App>, jar: CookieJar, Form(form): Form<Light>) -> Response {
    let now = jar.get("light").map(|c| c.value().to_owned());
    let next = match (form.to.as_deref(), now.as_deref()) {
        (Some("light"), _) | (None, Some("dark")) => "light",
        _ => "dark",
    };
    // Only paths of this site, never `//elsewhere`.
    let local = form.back.starts_with('/') && !form.back[1..].starts_with(['/', '\\']);
    let back = if local { form.back.as_str() } else { "/" };
    let mut response = to(back);
    if let Ok(value) = cookie(&app, "light", next.into(), 365).to_string().parse() {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

pub async fn event(visit: Visit, Json(event): Json<Event>) -> StatusCode {
    if let Err(error) = visit.app.api.event(&event, visit.ip, &visit.agent).await {
        tracing::debug!(?error, "a visit was not counted");
    }
    StatusCode::NO_CONTENT
}

pub async fn about(visit: Visit) -> Response {
    let doc = match visit.app.api.about(visit.lang()).await {
        Ok(doc) => doc,
        Err(e) => return failed(&visit, e),
    };
    let t = &visit.t;
    let mut frame = Frame::new(&visit, "about", t.get("about.title"));
    frame.twin = Some("/about".into());
    frame.tone = 1;
    let title = t.get("about.title");
    let content = html! {
        main #main.mirror data-tone="1" tabindex="-1" {
            div.reflections aria-hidden="true" {
                @for i in 0..9 { span style=(format!("--i:{i}")) { (title) } }
            }
            (raw(art::keepsakes::aqueduct()))
            h1.title style=(measure(title)) { (title) }
            div.prose { (render::document(&doc, t)) }
        }
    };
    respond(&visit, frame.wrap(content))
}

pub async fn contact(visit: Visit) -> Response {
    let page = letter(&visit, &blank(), None);
    respond(&visit, page)
}

fn blank() -> Contact {
    let empty = String::new;
    Contact {
        name: empty(),
        email: empty(),
        message: empty(),
        website: empty(),
    }
}

/// The form's answer for browsers without WebAssembly, and for those with it,
/// which only read the status.
pub async fn send(visit: Visit, Form(form): Form<Contact>) -> Response {
    let (status, outcome) = match visit.app.api.contact(&form, visit.ip).await {
        Ok(()) => (StatusCode::OK, "sent"),
        Err(ApiError::Refused(status, body)) => match status {
            StatusCode::BAD_REQUEST => (
                status,
                match body.error.as_str() {
                    "name" => "bad_name",
                    "email" => "bad_email",
                    _ => "bad_message",
                },
            ),
            StatusCode::TOO_MANY_REQUESTS => (status, "too_many"),
            _ => (StatusCode::BAD_GATEWAY, "failed"),
        },
        Err(ApiError::Down(error)) => {
            tracing::error!(%error, "a contact message could not be passed on");
            (StatusCode::BAD_GATEWAY, "failed")
        }
    };
    let kept = if outcome == "sent" { blank() } else { form };
    let page = letter(&visit, &kept, Some(outcome));
    (status, respond(&visit, page)).into_response()
}

fn letter(visit: &Visit, form: &Contact, outcome: Option<&str>) -> Markup {
    let t = &visit.t;
    let mut frame = Frame::new(visit, "contact", t.get("contact.title"));
    frame.twin = Some("/contact".into());
    frame.tone = 3;
    let outcomes = [
        "sent",
        "bad_name",
        "bad_email",
        "bad_message",
        "too_many",
        "failed",
    ];
    let content = html! {
        main #main.postbox data-tone="3" tabindex="-1" {
            div.inscription {
                h1.title style=(measure(t.get("contact.title"))) { (t.get("contact.title")) }
                p.lede { (t.get("contact.intro")) }
            }
            div.desk {
                div.mural.circle aria-hidden="true" { (raw(art::threshold())) }
                form.letter method="post" action=(format!("/{}/contact", t.lang)) {
                    (icons::reader())
                    (icons::postage())
                    p.line {
                        label for="name" { (t.get("contact.name")) }
                        input #name name="name" required maxlength="120" autocomplete="name" value=(form.name);
                    }
                    p.line {
                        label for="email" { (t.get("contact.email")) }
                        input #email name="email" type="email" required maxlength="254" dir="ltr"
                            autocomplete="email" value=(form.email);
                    }
                    p.line.body {
                        label for="message" { (t.get("contact.message")) }
                        textarea #message name="message" required maxlength="10000" rows="7" { (form.message) }
                    }
                    p.trap aria-hidden="true" {
                        label for="website" { "Website" }
                        input #website name="website" tabindex="-1" autocomplete="off";
                    }
                    p.end {
                        small { (t.get("contact.text_only")) }
                        button { (t.get("contact.send")) }
                    }
                }
                div.answer role="status" tabindex="-1" {
                    @for o in outcomes {
                        p data-outcome=(o) hidden[outcome != Some(o)] { (t.get(&format!("contact.{o}"))) }
                    }
                }
            }
        }
    };
    frame.wrap(content)
}
