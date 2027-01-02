//! The pages, and what they have in common.

pub mod admin;
mod article;
mod error;
mod feeds;
mod home;
mod icons;
mod layout;
mod plan;
mod scene;
mod simple;

use crate::{api::ApiError, auth, i18n::Texts, security, state::App};
use axum::{
    Router,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use content::Lang;
use maud::Html as Markup;
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};
use tower_http::{
    compression::CompressionLayer, services::ServeDir, set_header::SetResponseHeader,
};

pub fn router(app: App) -> Router {
    let assets = SetResponseHeader::overriding(
        ServeDir::new(&app.config.assets_dir)
            .precompressed_br()
            .precompressed_gzip(),
        header::CACHE_CONTROL,
        // Addresses carry a version, so a file can be kept for good.
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    Router::new()
        .route("/", get(simple::front_door))
        .route("/{lang}", get(home::page))
        .route("/{lang}/rooms", get(home::rooms))
        .route("/{lang}/articles/{slug}", get(article::page))
        .route("/{lang}/plan", get(plan::page))
        .route("/{lang}/plan/rooms", get(plan::rooms))
        .route("/{lang}/about", get(simple::about))
        .route("/{lang}/contact", get(simple::contact).post(simple::send))
        .route("/{lang}/feed.xml", get(feeds::atom))
        .route("/sitemap.xml", get(feeds::sitemap))
        .route("/robots.txt", get(feeds::robots))
        .route("/favicon.svg", get(simple::favicon))
        .route("/theme.css", get(simple::theme_css))
        .route("/light", post(simple::light))
        .route("/events", post(simple::event))
        .route("/login", get(admin::login))
        .route("/login/callback", get(admin::callback))
        .route("/logout", post(admin::logout))
        .route("/admin", get(admin::articles).post(admin::upload))
        .route("/admin/articles/{id}", post(admin::upload_update))
        .route("/admin/articles/{id}/publish", post(admin::publish))
        .route("/admin/articles/{id}/delete", post(admin::delete))
        .route("/admin/texts", get(admin::texts).post(admin::save_texts))
        .route("/healthz", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(2 << 20))
        .nest_service("/assets", assets)
        .fallback(|v: Visit| async move { error::not_found(&v) })
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn_with_state(
            app.clone(),
            security::headers,
        ))
        .with_state(app)
}

/// Who is visiting, in which language, and by what light.
pub struct Visit {
    pub app: App,
    pub t: Texts,
    pub path: String,
    pub light: Option<&'static str>,
    pub ip: IpAddr,
    pub agent: String,
    session: Option<String>,
}

impl FromRequestParts<App> for Visit {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Response> {
        let jar = CookieJar::from_headers(&parts.headers);
        let named = Path::<HashMap<String, String>>::from_request_parts(parts, app)
            .await
            .ok()
            .and_then(|p| p.get("lang").cloned());
        let in_url = named.map(|code| Lang::ALL.into_iter().find(|l| l.code() == code));
        let lang = in_url
            .flatten()
            .unwrap_or_else(|| preferred(&parts.headers, &jar));
        let strings = app.api.strings(lang).await.map_err(error::unavailable)?;
        let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
        let direct = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip());
        let visit = Visit {
            app: app.clone(),
            t: Texts::new(lang, strings),
            path: parts.uri.path().to_owned(),
            light: match jar.get("light").map(Cookie::value) {
                Some("light") => Some("light"),
                Some("dark") => Some("dark"),
                _ => None,
            },
            ip: header("x-real-ip")
                .and_then(|v| v.parse().ok())
                .or(direct)
                .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
            agent: header("user-agent").unwrap_or_default().to_owned(),
            session: jar.get(auth::COOKIE).map(|c| c.value().to_owned()),
        };
        if in_url == Some(None) {
            return Err(error::not_found(&visit));
        }
        Ok(visit)
    }
}

/// The language chosen before, else the browser's, else English.
fn preferred(headers: &HeaderMap, jar: &CookieJar) -> Lang {
    jar.get("lang")
        .and_then(|c| c.value().parse().ok())
        .or_else(|| Lang::negotiate(headers.get(header::ACCEPT_LANGUAGE)?.to_str().ok()?))
        .unwrap_or(Lang::En)
}

impl Visit {
    pub fn lang(&self) -> Lang {
        self.t.lang
    }

    /// The admin's access token, if this visitor is one.
    pub async fn token(&self) -> Option<String> {
        self.app.sessions.token_for(self.session.as_deref()?).await
    }

    pub fn tone(&self, seq: i64) -> usize {
        seq.rem_euclid(self.app.theme.look().tones as i64) as usize
    }
}

/// A page, with the language remembered for the next visit.
fn respond(visit: &Visit, page: Markup) -> Response {
    let jar = CookieJar::new().add(cookie(&visit.app, "lang", visit.lang().code().into(), 365));
    let headers = [
        (header::CACHE_CONTROL, "private, no-cache"),
        (header::VARY, "Cookie, Accept-Language"),
    ];
    (headers, jar, Html(page.into_string())).into_response()
}

fn cookie(app: &App, name: &'static str, value: String, days: i64) -> Cookie<'static> {
    Cookie::build((name, value))
        .path("/")
        .http_only(true)
        .secure(app.config.https())
        .same_site(SameSite::Lax)
        .max_age(cookie::time::Duration::days(days))
        .build()
}

fn to(path: &str) -> Response {
    Redirect::to(path).into_response()
}

/// What to show when the API could not answer.
fn failed(visit: &Visit, e: ApiError) -> Response {
    match e {
        ApiError::Refused(status, _) if status == 404 => error::not_found(visit),
        ApiError::Refused(status, body) => {
            tracing::error!(%status, error = body.error, "the API refused");
            error::broken(visit)
        }
        ApiError::Down(e) => {
            tracing::error!(error = %e, "the API is down");
            error::broken(visit)
        }
    }
}

/// How much room a title needs: its length and its longest word. The style
/// sheet turns these into a size that fills the wall without leaving it.
fn measure(title: &str) -> String {
    let word = title
        .split([' ', '-'])
        .map(|w| w.chars().count())
        .max()
        .unwrap_or(1);
    format!(
        "--len:{};--word:{}",
        title.chars().count().max(4),
        word.max(3)
    )
}
