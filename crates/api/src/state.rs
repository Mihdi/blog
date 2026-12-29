use crate::{auth::Keys, config::Config, import::media, strings::Defaults};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{
    collections::HashMap,
    net::IpAddr,
    ops::Deref,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Notify;

/// What every request handler shares.
#[derive(Clone)]
pub struct App(Arc<Inner>);

pub struct Inner {
    pub config: Config,
    pub db: PgPool,
    pub keys: Keys,
    /// The client that fetches media from the web.
    pub downloads: reqwest::Client,
    /// One import at a time, so the media sweep never races a new article.
    pub importing: tokio::sync::Mutex<()>,
    pub mail_waiting: Notify,
    pub contact_limit: Limiter,
    pub strings: Defaults,
}

impl Deref for App {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl App {
    pub async fn start(config: Config) -> anyhow::Result<App> {
        let db = PgPoolOptions::new()
            .max_connections(16)
            .acquire_timeout(Duration::from_secs(30))
            .connect(&config.database_url)
            .await?;
        sqlx::migrate!().run(&db).await?;
        App::with_db(config, db)
    }

    pub fn with_db(config: Config, db: PgPool) -> anyhow::Result<App> {
        std::fs::create_dir_all(&config.media_dir)?;
        Ok(App(Arc::new(Inner {
            keys: Keys::new(&config.auth),
            downloads: media::client(config.allow_private_hosts)?,
            importing: tokio::sync::Mutex::new(()),
            mail_waiting: Notify::new(),
            contact_limit: Limiter::new(5, Duration::from_secs(3600)),
            strings: Defaults::load()?,
            db,
            config,
        })))
    }
}

/// At most `max` actions per address in any window of time.
pub struct Limiter {
    max: usize,
    window: Duration,
    seen: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

impl Limiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            max,
            window,
            seen: Mutex::default(),
        }
    }

    pub fn allow(&self, ip: IpAddr) -> bool {
        // A whole IPv6 /64 belongs to one subscriber.
        let ip = match ip.to_canonical() {
            IpAddr::V6(v6) => {
                let s = v6.segments();
                IpAddr::from([s[0], s[1], s[2], s[3], 0, 0, 0, 0])
            }
            v4 => v4,
        };
        let now = Instant::now();
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, times| {
            times.retain(|t| now.duration_since(*t) < self.window);
            !times.is_empty()
        });
        let times = seen.entry(ip).or_default();
        let allowed = times.len() < self.max;
        if allowed {
            times.push(now);
        }
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_each_address_on_its_own() {
        let limiter = Limiter::new(2, Duration::from_secs(60));
        let (a, b) = (IpAddr::from([1, 1, 1, 1]), IpAddr::from([2, 2, 2, 2]));
        assert!(limiter.allow(a) && limiter.allow(a) && !limiter.allow(a));
        assert!(limiter.allow(b));
    }
}
