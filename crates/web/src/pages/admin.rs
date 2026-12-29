//! The rooms behind the door that nothing points to.

use super::{Visit, cookie, error, failed, layout::Frame, respond, to};
use crate::{api::ApiError, auth, state::App};
use axum::{
    Form, Json,
    body::Body,
    extract::{FromRequest, FromRequestParts, Multipart, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use bytes::Bytes;
use content::{
    Lang,
    dto::{AdminArticle, ErrorBody, Imported, StringEntry, StringUpdate},
};
use maud::{Html as Markup, html};
use serde::Deserialize;
use std::collections::BTreeMap;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

/// A visitor who is signed in. Everybody else is sent to `/login`.
pub struct Keeper {
    visit: Visit,
    token: String,
}

impl FromRequestParts<App> for Keeper {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Response> {
        let visit = Visit::from_request_parts(parts, app).await?;
        match visit.token().await {
            Some(token) => Ok(Keeper { visit, token }),
            None if wants_json(&parts.headers) => Err(StatusCode::UNAUTHORIZED.into_response()),
            None => Err(to("/login")),
        }
    }
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .is_some_and(|a| a == "application/json")
}

pub async fn login(visit: Visit) -> Response {
    if visit.token().await.is_some() {
        return to("/admin");
    }
    match visit.app.sessions.begin(visit.lang()) {
        Ok((url, state)) => {
            let jar = CookieJar::new().add(cookie(&visit.app, auth::STATE_COOKIE, state, 1));
            (jar, to(&url)).into_response()
        }
        Err(e) => {
            tracing::error!("sign-in could not start: {e:#}");
            error::broken(&visit)
        }
    }
}

#[derive(Deserialize)]
pub struct Return {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
}

pub async fn callback(visit: Visit, jar: CookieJar, Query(back): Query<Return>) -> Response {
    // The state proves that this browser started the sign-in.
    let started = jar
        .get(auth::STATE_COOKIE)
        .is_some_and(|c| c.value() == back.state);
    if !started || back.code.is_empty() {
        return to("/login");
    }
    match visit.app.sessions.finish(&back.state, &back.code).await {
        Ok(key) => {
            let jar = CookieJar::new()
                .add(cookie(&visit.app, auth::COOKIE, key, 1))
                .add(cookie(&visit.app, auth::STATE_COOKIE, String::new(), 0));
            (jar, to("/admin")).into_response()
        }
        Err(e) => {
            tracing::error!("sign-in failed: {e:#}");
            error::broken(&visit)
        }
    }
}

pub async fn logout(State(app): State<App>, jar: CookieJar) -> Response {
    if let Some(session) = jar.get(auth::COOKIE) {
        app.sessions.close(session.value()).await;
    }
    (
        CookieJar::new().add(cookie(&app, auth::COOKIE, String::new(), 0)),
        to("/"),
    )
        .into_response()
}

fn refused(visit: &Visit, e: ApiError) -> Response {
    match e {
        ApiError::Refused(StatusCode::FORBIDDEN, _) => error::forbidden(visit),
        e => failed(visit, e),
    }
}

pub async fn articles(keeper: Keeper) -> Response {
    shelf(&keeper, None).await
}

type Report = Result<Imported, ErrorBody>;

async fn shelf(keeper: &Keeper, report: Option<Report>) -> Response {
    let Keeper { visit, token } = keeper;
    let articles = match visit.app.api.admin_articles(token, visit.lang()).await {
        Ok(a) => a,
        Err(e) => return refused(visit, e),
    };
    let t = &visit.t;
    let content = html! {
        main #main.workshop tabindex="-1" {
            (doors(visit, "articles"))
            section.drop aria-labelledby="drop" {
                form method="post" action="/admin" enctype="multipart/form-data" data-upload {
                    h1 #drop { (t.get("admin.new")) }
                    label.gate {
                        span { (t.get("admin.drop")) }
                        input type="file" name="tarball" required accept=".tar,.gz,.tgz,.zst,.tar.gz";
                    }
                    button { (t.get("admin.upload")) }
                    progress hidden max="100" value="0" aria-label=(t.get("admin.uploading")) {}
                    p.busy hidden { (t.get("admin.working")) }
                }
                div.report role="status" { @if let Some(r) = &report { (reported(visit, r)) } }
                details.hint {
                    summary { (t.get("admin.format")) }
                    pre dir="ltr" { (include_str!("tarball.txt")) }
                }
            }
            section.shelf aria-label=(t.get("admin.articles")) {
                @if articles.is_empty() { p.lede { (t.get("admin.none")) } }
                @for a in &articles { (spine(visit, a)) }
            }
        }
    };
    respond(visit, admin_frame(visit, "admin.articles").wrap(content))
}

fn admin_frame<'a>(visit: &'a Visit, title: &str) -> Frame<'a> {
    let mut frame = Frame::new(visit, "admin", visit.t.get(title));
    frame.index = false;
    frame
}

fn doors(visit: &Visit, here: &str) -> Markup {
    let t = &visit.t;
    html! {
        nav.doors aria-label=(t.get("admin.label")) {
            a href="/admin" aria-current=[(here == "articles").then_some("page")] { (t.get("admin.articles")) }
            a href="/admin/texts" aria-current=[(here == "texts").then_some("page")] { (t.get("admin.texts")) }
            a href="/grafana/" { (t.get("admin.numbers")) }
            form method="post" action="/logout" { button { (t.get("admin.leave")) } }
        }
    }
}

fn spine(visit: &Visit, a: &AdminArticle) -> Markup {
    let (t, card) = (&visit.t, &a.card);
    let action = |what: &str| format!("/admin/articles/{}{what}", a.id);
    html! {
        article.spine data-tone=(visit.tone(card.seq)) {
            div.spine-text {
                p.state { (t.get(if card.published { "admin.public" } else { "admin.draft" })) }
                h2 { a href=(format!("/{}/articles/{}", card.lang, card.slug)) { (card.title) } }
                p.meta {
                    span { (t.date(card.created_at)) }
                    span { (t.get("article.updated")) " " (t.date(card.updated_at)) }
                    span { (t.fill("admin.revision", &[("n", &a.revision.to_string())])) }
                    span { (card.langs.iter().map(|l| l.endonym()).collect::<Vec<_>>().join(", ")) }
                }
            }
            div.handles {
                form method="post" action=(action("/publish")) {
                    input type="hidden" name="published" value=(!card.published);
                    button.primary[!card.published] {
                        (t.get(if card.published { "admin.unpublish" } else { "admin.publish" }))
                    }
                }
                form method="post" action=(action("")) enctype="multipart/form-data" data-upload {
                    label.gate.small {
                        span { (t.get("admin.update")) }
                        input type="file" name="tarball" required accept=".tar,.gz,.tgz,.zst,.tar.gz";
                    }
                    button { (t.get("admin.upload")) }
                    progress hidden max="100" value="0" aria-label=(t.get("admin.uploading")) {}
                    p.busy hidden { (t.get("admin.working")) }
                }
                details.delete {
                    summary { (t.get("admin.delete")) }
                    form method="post" action=(action("/delete")) {
                        p { (t.get("admin.delete_sure")) }
                        button.danger { (t.get("admin.delete_yes")) }
                    }
                }
            }
            div.report role="status" {}
        }
    }
}

fn reported(visit: &Visit, report: &Report) -> Markup {
    let t = &visit.t;
    html! {
        @match report {
            Ok(made) => {
                div.good {
                    p {
                        (t.get("admin.imported")) " "
                        a href=(format!("/{}/articles/{}", t.lang, made.slug)) { (t.get("admin.look")) }
                    }
                    @if !made.warnings.is_empty() {
                        p { (t.get("admin.warnings")) }
                        ul { @for w in &made.warnings { li { (w) } } }
                    }
                }
            }
            Err(e) => {
                div.bad {
                    p { (t.get("admin.refused")) " " (e.error) }
                    @if !e.details.is_empty() { ul { @for d in &e.details { li { (d) } } } }
                }
            }
        }
    }
}

pub async fn upload(keeper: Keeper, request: Request) -> Response {
    import(keeper, None, request).await
}

pub async fn upload_update(keeper: Keeper, Path(id): Path<Uuid>, request: Request) -> Response {
    import(keeper, Some(id), request).await
}

/// Passes a tarball on to the API without ever holding all of it. A form
/// without WebAssembly sends `multipart/form-data`; the client sends the bare
/// file and only wants the report back.
async fn import(keeper: Keeper, id: Option<Uuid>, request: Request) -> Response {
    let Keeper { visit, token } = &keeper;
    let is_form = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("multipart/form-data"));
    let api = &visit.app.api;
    let result = if is_form {
        // The size limit is the API's to enforce.
        let mut request = request;
        axum::extract::DefaultBodyLimit::disable().apply(&mut request);
        let Ok(mut form) = Multipart::from_request(request, &visit.app).await else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let (send, receive) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(8);
        let feed = async move {
            while let Ok(Some(mut field)) = form.next_field().await {
                if field.name() != Some("tarball") {
                    continue;
                }
                loop {
                    let chunk = match field.chunk().await {
                        Ok(Some(chunk)) => Ok(chunk),
                        Ok(None) => break,
                        Err(e) => Err(std::io::Error::other(e)),
                    };
                    let stop = chunk.is_err();
                    if send.send(chunk).await.is_err() || stop {
                        break;
                    }
                }
                break;
            }
        };
        let body = reqwest::Body::wrap_stream(ReceiverStream::new(receive));
        tokio::join!(feed, api.import(token, id, body)).1
    } else {
        let stream = Body::into_data_stream(request.into_body());
        api.import(token, id, reqwest::Body::wrap_stream(stream))
            .await
    };
    let (status, report) = match result {
        Ok(made) => (StatusCode::OK, Ok(made)),
        Err(ApiError::Refused(StatusCode::FORBIDDEN, _)) => return error::forbidden(visit),
        Err(ApiError::Refused(status, body)) => (status, Err(body)),
        Err(ApiError::Down(e)) => {
            tracing::error!(error = %e, "an import was cut short");
            let error = visit.t.get("contact.failed").to_owned();
            (
                StatusCode::BAD_GATEWAY,
                Err(ErrorBody {
                    error,
                    details: Vec::new(),
                }),
            )
        }
    };
    if is_form {
        shelf(&keeper, Some(report)).await
    } else {
        (status, reported(visit, &report).into_string()).into_response()
    }
}

#[derive(Deserialize)]
pub struct Publishing {
    published: bool,
}

pub async fn publish(
    Keeper { visit, token }: Keeper,
    Path(id): Path<Uuid>,
    Form(form): Form<Publishing>,
) -> Response {
    match visit.app.api.publish(&token, id, form.published).await {
        Ok(()) => to("/admin"),
        Err(e) => refused(&visit, e),
    }
}

pub async fn delete(Keeper { visit, token }: Keeper, Path(id): Path<Uuid>) -> Response {
    match visit.app.api.delete(&token, id).await {
        Ok(()) => to("/admin"),
        Err(e) => refused(&visit, e),
    }
}

pub async fn texts(Keeper { visit, token }: Keeper) -> Response {
    let entries = match visit.app.api.all_strings(&token).await {
        Ok(e) => e,
        Err(e) => return refused(&visit, e),
    };
    let t = &visit.t;
    let mut groups: Vec<(&str, Vec<&StringEntry>)> = Vec::new();
    for entry in &entries {
        let group = entry.key.split('.').next().unwrap_or_default();
        match groups.last_mut() {
            Some((g, list)) if *g == group => list.push(entry),
            _ => groups.push((group, vec![entry])),
        }
    }
    let content = html! {
        main #main.workshop.texts tabindex="-1" {
            (doors(&visit, "texts"))
            header {
                h1 { (t.get("admin.texts")) }
                p.lede { (t.get("admin.texts_hint")) }
                div.finder hidden {
                    label { (t.get("admin.find")) " " input.find type="search" autocomplete="off"; }
                    fieldset.columns {
                        legend { (t.get("admin.languages")) }
                        @for l in Lang::ALL {
                            label { input type="checkbox" value=(l) checked; " " (l.endonym()) }
                        }
                    }
                    p.saved role="status" data-saved=(t.get("admin.saved")) data-failed=(t.get("admin.not_saved")) {}
                }
            }
            @for (group, list) in &groups {
                @let heading = format!("admin.group_{group}");
                details.group open[*group == "site"] {
                    summary { (t.get(&heading)) sup { (list.len()) } }
                    form method="post" action="/admin/texts" {
                        @for entry in list { (text_row(&visit, entry)) }
                        button { (t.get("admin.save")) }
                    }
                }
            }
        }
    };
    respond(&visit, admin_frame(&visit, "admin.texts").wrap(content))
}

fn text_row(visit: &Visit, entry: &StringEntry) -> Markup {
    let t = &visit.t;
    let long = entry.kind == "markdown";
    html! {
        fieldset.text.long[long] {
            legend { code { (entry.key) } @if !entry.hint.is_empty() { " " small { (entry.hint) } } }
            @for (lang, value) in &entry.values {
                div.version data-lang=(lang) data-custom[value.custom] {
                    label for=(format!("{lang}:{}", entry.key)) { (lang.endonym()) }
                    textarea id=(format!("{lang}:{}", entry.key)) name=(format!("{lang}:{}", entry.key))
                        lang=(lang.html()) dir=(lang.dir()) data-default=(value.default)
                        rows=(if long { 14 } else { 1 + value.value.chars().count() / 42 }) {
                        "\n" (value.value)
                    }
                    button.reset type="button" hidden { (t.get("admin.reset")) }
                }
            }
        }
    }
}

/// Fields are named `lang:key`. An empty one goes back to the default.
pub async fn save_texts(
    Keeper { visit, token }: Keeper,
    headers: HeaderMap,
    Form(form): Form<BTreeMap<String, String>>,
) -> Response {
    let changes: Vec<StringUpdate> = form
        .into_iter()
        .filter_map(|(name, value)| {
            let (lang, key) = name.split_once(':')?;
            Some(StringUpdate {
                key: key.into(),
                lang: lang.parse().ok()?,
                value: Some(value),
            })
        })
        .collect();
    match visit.app.api.set_strings(&token, &changes).await {
        Ok(()) if wants_json(&headers) => Json(true).into_response(),
        Ok(()) => to("/admin/texts"),
        Err(e) if wants_json(&headers) => {
            tracing::error!(?e, "texts were not saved");
            StatusCode::BAD_GATEWAY.into_response()
        }
        Err(e) => refused(&visit, e),
    }
}
