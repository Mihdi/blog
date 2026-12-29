//! Checks the tokens that Keycloak signs.

use crate::{
    config::Auth,
    error::{Error, Result},
    state::App,
};
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

#[derive(Debug, Deserialize)]
struct Claims {
    #[serde(default)]
    realm_access: Roles,
}

#[derive(Debug, Default, Deserialize)]
struct Roles {
    #[serde(default)]
    roles: Vec<String>,
}

/// Asking for this in a handler closes it to everyone but admins.
pub struct Admin;

impl FromRequestParts<App> for Admin {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .ok_or(Error::Unauthorised)?;
        app.keys.check(token).await?;
        Ok(Admin)
    }
}

/// Keycloak's public keys, fetched when a token names one not seen before.
pub struct Keys {
    config: Auth,
    http: reqwest::Client,
    cache: RwLock<Option<(Instant, JwkSet)>>,
}

impl Keys {
    pub fn new(config: &Auth) -> Self {
        Self {
            config: config.clone(),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .no_proxy()
                .build()
                .unwrap_or_default(),
            cache: RwLock::new(None),
        }
    }

    async fn check(&self, token: &str) -> Result<()> {
        let kid = decode_header(token)
            .ok()
            .filter(|h| h.alg == Algorithm::RS256)
            .and_then(|h| h.kid)
            .ok_or(Error::Unauthorised)?;
        let key = self.key(&kid).await?;
        let mut rules = Validation::new(Algorithm::RS256);
        rules.set_issuer(&[&self.config.issuer]);
        rules.set_audience(&[&self.config.audience]);
        rules.set_required_spec_claims(&["exp", "iss", "aud"]);
        rules.leeway = 10;
        let claims = decode::<Claims>(token, &key, &rules)
            .map_err(|error| {
                tracing::debug!(%error, "token refused");
                Error::Unauthorised
            })?
            .claims;
        if claims
            .realm_access
            .roles.contains(&self.config.role)
        {
            Ok(())
        } else {
            Err(Error::Forbidden)
        }
    }

    async fn key(&self, kid: &str) -> Result<DecodingKey> {
        let find = |set: &JwkSet| set.find(kid).and_then(|k| DecodingKey::from_jwk(k).ok());
        if let Some((fetched, set)) = &*self.cache.read().await {
            if let Some(key) = find(set) {
                return Ok(key);
            }
            // Made-up key names must not turn into a request each.
            if fetched.elapsed() < Duration::from_secs(10) {
                return Err(Error::Unauthorised);
            }
        }
        let fetch = async {
            let response = self.http.get(&self.config.jwks_url).send().await?;
            response.error_for_status()?.json::<JwkSet>().await
        };
        let set = fetch.await.map_err(|error| {
            tracing::error!(%error, "could not fetch the signing keys");
            Error::AuthUnavailable
        })?;
        let key = find(&set);
        *self.cache.write().await = Some((Instant::now(), set));
        key.ok_or(Error::Unauthorised)
    }
}
