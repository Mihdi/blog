use super::ClientIp;
use crate::{error::Result, metrics, state::App};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header::USER_AGENT},
};
use content::dto::{Event, EventKind};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Counts a visit without a cookie and without keeping the address.
pub async fn receive(
    State(app): State<App>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(event): Json<Event>,
) -> Result<StatusCode> {
    let agent = headers
        .get(USER_AGENT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let lower = agent.to_lowercase();
    let robot = ["bot", "crawl", "spider", "headless", "preview"]
        .iter()
        .any(|w| lower.contains(w));
    let known_page = matches!(
        event.page.as_str(),
        "home" | "plan" | "article" | "about" | "contact"
    );
    if agent.is_empty() || robot || !known_page {
        return Ok(StatusCode::NO_CONTENT);
    }
    // Only real articles become labels, or anyone could fill the metrics.
    let slug: Option<String> = match &event.slug {
        Some(slug) => {
            sqlx::query_scalar(
                "SELECT slug FROM articles WHERE slug = $1 AND published_at IS NOT NULL",
            )
            .bind(slug)
            .fetch_optional(&app.db)
            .await?
        }
        None => None,
    };
    if event.page == "article" && slug.is_none() {
        return Ok(StatusCode::NO_CONTENT);
    }

    let device = match event.width {
        0 => "unknown",
        1..=640 => "phone",
        641..=1100 => "tablet",
        _ => "desktop",
    };
    let lang = event.lang.code();
    let depth = event.depth.min(100);
    let seconds = event.seconds.min(6 * 3600);
    let kind = match event.kind {
        EventKind::View => {
            metrics::VIEWS
                .with_label_values(&[event.page.as_str(), lang, device])
                .inc();
            if let Some(slug) = &slug {
                metrics::ARTICLE_VIEWS
                    .with_label_values(&[slug.as_str(), lang])
                    .inc();
            }
            "view"
        }
        EventKind::Read => {
            if let Some(slug) = &slug {
                metrics::READ_DEPTH
                    .with_label_values(&[slug])
                    .observe(f64::from(depth) / 100.0);
                metrics::READ_TIME
                    .with_label_values(&[slug])
                    .observe(f64::from(seconds));
            }
            "read"
        }
    };
    let referrer = event.referrer.filter(|r| {
        !r.is_empty() && r.len() < 100 && r.chars().all(|c| c.is_alphanumeric() || ".-".contains(c))
    });

    let salt = todays_salt(&app).await?;
    let digest = Sha256::digest(format!("{salt}|{ip}|{agent}"));
    let visitor: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    sqlx::query(
        "INSERT INTO visits
             (kind, page, slug, lang, device, referrer, visitor, depth, seconds)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(kind)
    .bind(&event.page)
    .bind(slug)
    .bind(lang)
    .bind(device)
    .bind(referrer)
    .bind(visitor)
    .bind((kind == "read").then_some(i16::from(depth)))
    .bind((kind == "read").then_some(seconds as i32))
    .execute(&app.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn todays_salt(app: &App) -> sqlx::Result<Uuid> {
    let today: Option<Uuid> =
        sqlx::query_scalar("SELECT salt FROM daily_salt WHERE day = current_date")
            .fetch_optional(&app.db)
            .await?;
    if let Some(salt) = today {
        return Ok(salt);
    }
    sqlx::query("DELETE FROM daily_salt WHERE day < current_date")
        .execute(&app.db)
        .await?;
    sqlx::query_scalar(
        "INSERT INTO daily_salt (day, salt) VALUES (current_date, $1)
         ON CONFLICT (day) DO UPDATE SET salt = daily_salt.salt RETURNING salt",
    )
    .bind(Uuid::new_v4())
    .fetch_one(&app.db)
    .await
}
