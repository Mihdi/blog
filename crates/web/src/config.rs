use anyhow::Context;
use std::{env, net::SocketAddr, path::PathBuf};

#[derive(Clone, Debug)]
pub struct Config {
    pub addr: SocketAddr,
    /// The address visitors type, without a slash at the end.
    pub public_url: String,
    pub api_url: String,
    pub assets_dir: PathBuf,
    pub theme_file: PathBuf,
    /// Keycloak's realm as the browser sees it.
    pub auth_url: String,
    /// The same realm as this server reaches it.
    pub auth_internal_url: String,
    pub client_id: String,
    pub client_secret: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let public_url = var("PUBLIC_URL").unwrap_or_else(|| "http://localhost:8080".into());
        let public_url = public_url.trim_end_matches('/').to_owned();
        let auth_url = var("AUTH_URL").unwrap_or_else(|| format!("{public_url}/auth/realms/blog"));
        Ok(Self {
            addr: var("WEB_ADDR")
                .unwrap_or_else(|| "0.0.0.0:3000".into())
                .parse()?,
            api_url: var("API_URL").unwrap_or_else(|| "http://localhost:8000".into()),
            assets_dir: var("ASSETS_DIR")
                .unwrap_or_else(|| "crates/web/assets".into())
                .into(),
            theme_file: var("THEME_FILE")
                .unwrap_or_else(|| "theme.toml".into())
                .into(),
            auth_internal_url: var("AUTH_INTERNAL_URL").unwrap_or_else(|| auth_url.clone()),
            auth_url,
            client_id: var("AUTH_CLIENT_ID").unwrap_or_else(|| "blog-web".into()),
            client_secret: var("AUTH_CLIENT_SECRET").context("AUTH_CLIENT_SECRET is not set")?,
            public_url,
        })
    }

    pub fn https(&self) -> bool {
        self.public_url.starts_with("https://")
    }
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}
