mod admin;
mod articles;
mod contact;
mod events;
mod media;

use crate::{error::Error, metrics, state::App};
use axum::{
    Router,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts},
    http::request::Parts,
    middleware,
    routing::{get, post, put},
};
use std::{
    convert::Infallible,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};

pub fn router(app: App) -> Router {
    let v1 = Router::new()
        .route("/articles", get(articles::list))
        .route("/articles/{slug}", get(articles::one))
        .route("/tags", get(articles::tags))
        .route("/strings/{lang}", get(articles::strings))
        .route("/pages/about", get(articles::about))
        .route("/contact", post(contact::receive))
        .route("/events", post(events::receive))
        .route("/media/{file}", get(media::serve))
        .route("/admin/articles", get(admin::list).post(admin::create))
        .route(
            "/admin/articles/{id}",
            put(admin::update)
                .patch(admin::publish)
                .delete(admin::delete),
        )
        .route("/admin/drafts/{slug}", get(admin::draft))
        .route(
            "/admin/strings",
            get(admin::strings).put(admin::set_strings),
        )
        .fallback(|| async { Error::NotFound })
        // Uploads are streams with a limit of their own.
        .layer(DefaultBodyLimit::max(1 << 20));
    Router::new()
        .nest("/api/v1", v1)
        .route("/healthz", get(articles::health))
        .layer(middleware::from_fn(metrics::time_requests))
        .with_state(app)
}

/// The visitor's address. Only the proxies in front of this server can reach
/// it, and nginx overwrites the header, so it can be believed.
pub struct ClientIp(pub IpAddr);

impl<S: Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        let from_proxy = parts
            .headers
            .get("x-real-ip")
            .and_then(|h| h.to_str().ok()?.parse().ok());
        let direct = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip());
        Ok(ClientIp(
            from_proxy
                .or(direct)
                .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        ))
    }
}
