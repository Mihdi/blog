//! Signs the admin in with Keycloak (OpenID Connect, authorisation code with
//! PKCE). Tokens stay on this server; the browser only holds a random key.

use crate::config::Config;
use anyhow::Context;
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use content::Lang;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;
use uuid::Uuid;

pub const COOKIE: &str = "session";
pub const STATE_COOKIE: &str = "login";

pub struct Sessions {
    config: Config,
    http: reqwest::Client,
    open: Mutex<HashMap<String, Session>>,
    pending: Mutex<HashMap<String, Pending>>,
}

#[derive(Clone)]
struct Session {
    access: String,
    refresh: String,
    access_until: Instant,
    refresh_until: Instant,
}

struct Pending {
    verifier: String,
    since: Instant,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
    refresh_expires_in: u64,
}

impl Sessions {
    pub fn new(config: &Config) -> anyhow::Result<Self> {
        Ok(Self {
            config: config.clone(),
            http: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(10))
                .build()?,
            open: Mutex::default(),
            pending: Mutex::default(),
        })
    }

    fn redirect_uri(&self) -> String {
        format!("{}/login/callback", self.config.public_url)
    }

    /// Where to send the browser, and the state it has to bring back.
    pub fn begin(&self, lang: Lang) -> anyhow::Result<(String, String)> {
        let (state, verifier) = (secret(), secret());
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = Url::parse(&format!(
            "{}/protocol/openid-connect/auth",
            self.config.auth_url
        ))?;
        // Keycloak has no Tunsi, so it is asked for Arabic next.
        let locales = if lang == Lang::Aeb {
            "aeb ar fr"
        } else {
            lang.code()
        };
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.config.client_id)
            .append_pair("redirect_uri", &self.redirect_uri())
            .append_pair("scope", "openid")
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("ui_locales", locales);
        let mut pending = lock(&self.pending);
        pending.retain(|_, p| p.since.elapsed() < Duration::from_secs(900));
        // Nobody signs in ten thousand times in a quarter of an hour.
        anyhow::ensure!(pending.len() < 10_000, "too many sign-ins are under way");
        pending.insert(
            state.clone(),
            Pending {
                verifier,
                since: Instant::now(),
            },
        );
        Ok((url.into(), state))
    }

    /// Trades the code for tokens and opens a session. Answers its key.
    pub async fn finish(&self, state: &str, code: &str) -> anyhow::Result<String> {
        let pending = lock(&self.pending)
            .remove(state)
            .context("this sign-in has expired")?;
        let tokens = self
            .token(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", &self.redirect_uri()),
                ("code_verifier", &pending.verifier),
            ])
            .await?;
        let key = secret();
        lock(&self.open).insert(key.clone(), session(tokens));
        Ok(key)
    }

    /// The access token of a session, renewed when it is about to end.
    pub async fn token_for(&self, key: &str) -> Option<String> {
        let now = Instant::now();
        let session = {
            let mut open = lock(&self.open);
            open.retain(|_, s| s.refresh_until > now);
            open.get(key)?.clone()
        };
        if session.access_until > now {
            return Some(session.access);
        }
        let renewed = self
            .token(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &session.refresh),
            ])
            .await;
        match renewed {
            Ok(tokens) => {
                let session = crate::auth::session(tokens);
                let access = session.access.clone();
                lock(&self.open).insert(key.to_owned(), session);
                Some(access)
            }
            Err(error) => {
                tracing::info!("a session ended: {error:#}");
                lock(&self.open).remove(key);
                None
            }
        }
    }

    pub async fn close(&self, key: &str) {
        let Some(session) = lock(&self.open).remove(key) else {
            return;
        };
        // Also ends the session at Keycloak, or the next visit to /login
        // would walk straight back in.
        let url = format!(
            "{}/protocol/openid-connect/logout",
            self.config.auth_internal_url
        );
        let form = [
            ("client_id", self.config.client_id.as_str()),
            ("client_secret", &self.config.client_secret),
            ("refresh_token", &session.refresh),
        ];
        if let Err(error) = self.http.post(url).form(&form).send().await {
            tracing::warn!(%error, "Keycloak did not hear about a sign-out");
        }
    }

    async fn token(&self, form: &[(&str, &str)]) -> anyhow::Result<Tokens> {
        let mut form = form.to_vec();
        form.push(("client_id", &self.config.client_id));
        form.push(("client_secret", &self.config.client_secret));
        let url = format!(
            "{}/protocol/openid-connect/token",
            self.config.auth_internal_url
        );
        let response = self.http.post(url).form(&form).send().await?;
        let status = response.status();
        if !status.is_success() {
            anyhow::bail!("Keycloak answered {status}: {}", response.text().await?);
        }
        Ok(response.json().await?)
    }
}

fn session(tokens: Tokens) -> Session {
    let now = Instant::now();
    Session {
        access: tokens.access_token,
        refresh: tokens.refresh_token,
        access_until: now + Duration::from_secs(tokens.expires_in.saturating_sub(15)),
        refresh_until: now + Duration::from_secs(tokens.refresh_expires_in),
    }
}

/// 244 random bits from the operating system.
fn secret() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}
