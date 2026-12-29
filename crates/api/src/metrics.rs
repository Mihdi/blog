//! Numbers for Prometheus, served on a port of their own that nginx never exposes.

use crate::state::App;
use axum::{
    Router,
    extract::{MatchedPath, Request},
    middleware::Next,
    response::Response,
    routing::get,
};
use prometheus::{
    HistogramVec, IntCounterVec, IntGauge, IntGaugeVec, TextEncoder, register_histogram_vec,
    register_int_counter_vec, register_int_gauge, register_int_gauge_vec,
};
use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

macro_rules! metric {
    ($(#[$doc:meta])* $name:ident: $type:ty = $make:expr) => {
        $(#[$doc])*
        pub static $name: LazyLock<$type> =
            LazyLock::new(|| $make.expect("each metric is registered once"));
    };
}

metric!(REQUESTS: HistogramVec = register_histogram_vec!(
    "blog_http_request_duration_seconds", "Time to answer API requests",
    &["method", "route", "status"],
    vec![0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 10.0]
));
metric!(VIEWS: IntCounterVec = register_int_counter_vec!(
    "blog_page_views_total", "Pages seen by people", &["page", "lang", "device"]
));
metric!(ARTICLE_VIEWS: IntCounterVec = register_int_counter_vec!(
    "blog_article_views_total", "Articles opened", &["slug", "lang"]
));
metric!(READ_DEPTH: HistogramVec = register_histogram_vec!(
    "blog_article_read_depth_ratio", "How far down articles are read", &["slug"],
    vec![0.1, 0.25, 0.5, 0.75, 0.9, 1.0]
));
metric!(READ_TIME: HistogramVec = register_histogram_vec!(
    "blog_article_read_seconds", "How long articles are read", &["slug"],
    vec![5.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0]
));
metric!(SEARCHES: IntCounterVec = register_int_counter_vec!(
    "blog_searches_total", "Searches, by whether they found anything", &["found"]
));
metric!(CONTACTS: IntCounterVec = register_int_counter_vec!(
    "blog_contact_messages_total", "Contact forms received", &["outcome"]
));
metric!(MAILS: IntCounterVec = register_int_counter_vec!(
    "blog_mails_total", "Mails handed to the SMTP server", &["outcome"]
));
metric!(IMPORTS: HistogramVec = register_histogram_vec!(
    "blog_import_duration_seconds", "Time to import a tarball", &["outcome"],
    vec![0.1, 0.5, 1.0, 5.0, 15.0, 60.0, 300.0]
));
metric!(ARTICLES: IntGaugeVec = register_int_gauge_vec!(
    "blog_articles", "Articles, by state", &["state"]
));
metric!(MEDIA_BYTES: IntGauge = register_int_gauge!(
    "blog_media_bytes", "Size of the original media"
));
metric!(MAIL_QUEUE: IntGauge = register_int_gauge!(
    "blog_mail_queue", "Contact messages not sent yet"
));

pub fn router() -> Router {
    Router::new().route(
        "/metrics",
        get(|| async {
            TextEncoder::new()
                .encode_to_string(&prometheus::gather())
                .unwrap_or_default()
        }),
    )
}

/// Times each request under the pattern of its route, never its full path.
pub async fn time_requests(request: Request, next: Next) -> Response {
    let method = request.method().to_string();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let start = Instant::now();
    let response = next.run(request).await;
    REQUESTS
        .with_label_values(&[method.as_str(), &route, response.status().as_str()])
        .observe(start.elapsed().as_secs_f64());
    response
}

pub async fn measure_forever(app: App) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    loop {
        tick.tick().await;
        let row: Result<(i64, i64, i64, i64), _> = sqlx::query_as(
            "SELECT (SELECT count(*) FROM articles WHERE published_at IS NOT NULL),
                    (SELECT count(*) FROM articles WHERE published_at IS NULL),
                    (SELECT coalesce(sum(bytes), 0)::bigint FROM media),
                    (SELECT count(*) FROM contact_messages WHERE sent_at IS NULL)",
        )
        .fetch_one(&app.db)
        .await;
        match row {
            Ok((published, drafts, bytes, waiting)) => {
                ARTICLES.with_label_values(&["published"]).set(published);
                ARTICLES.with_label_values(&["draft"]).set(drafts);
                MEDIA_BYTES.set(bytes);
                MAIL_QUEUE.set(waiting);
            }
            Err(error) => tracing::warn!(%error, "could not measure the database"),
        }
    }
}
