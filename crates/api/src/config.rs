//! Everything that can change without a new build, read from the environment.

use anyhow::Context;
use std::{env, fmt::Display, net::SocketAddr, path::PathBuf, str::FromStr};

pub const DEFAULT_CONTACT_TO: &str = "mehdi6.oueslati+blog_contact@gmail.com";

#[derive(Clone, Debug)]
pub struct Config {
    pub addr: SocketAddr,
    pub metrics_addr: SocketAddr,
    pub database_url: String,
    pub media_dir: PathBuf,
    pub max_upload_bytes: u64,
    pub max_download_bytes: u64,
    /// Lets articles use media from private addresses. Only for tests.
    pub allow_private_hosts: bool,
    /// Tarballs published on the first start, when there are no articles yet.
    pub seed_dir: Option<PathBuf>,
    pub auth: Auth,
    pub mail: Mail,
}

#[derive(Clone, Debug)]
pub struct Auth {
    /// The `iss` that tokens carry: Keycloak's public address.
    pub issuer: String,
    /// Where this server fetches the signing keys, which can be an internal address.
    pub jwks_url: String,
    pub audience: String,
    pub role: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tls {
    None,
    StartTls,
    Tls,
}

#[derive(Clone, Debug)]
pub struct Mail {
    pub host: String,
    pub port: u16,
    pub tls: Tls,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
    pub to: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let issuer: String = required("AUTH_ISSUER")?;
        Ok(Self {
            addr: or("API_ADDR", "0.0.0.0:8000")?,
            metrics_addr: or("METRICS_ADDR", "0.0.0.0:9100")?,
            database_url: required("DATABASE_URL")?,
            media_dir: or("MEDIA_DIR", "/data/media")?,
            max_upload_bytes: or::<u64>("MAX_UPLOAD_MB", "512")? << 20,
            max_download_bytes: or::<u64>("MAX_DOWNLOAD_MB", "256")? << 20,
            allow_private_hosts: or("ALLOW_PRIVATE_MEDIA_HOSTS", "false")?,
            seed_dir: var("SEED_DIR").map(PathBuf::from),
            auth: Auth {
                jwks_url: var("AUTH_JWKS_URL")
                    .unwrap_or_else(|| format!("{issuer}/protocol/openid-connect/certs")),
                issuer,
                audience: or("AUTH_AUDIENCE", "blog-api")?,
                role: or("AUTH_ROLE", "blog-admin")?,
            },
            mail: Mail {
                host: or("SMTP_HOST", "localhost")?,
                port: or("SMTP_PORT", "1025")?,
                tls: or("SMTP_TLS", "none")?,
                username: var("SMTP_USERNAME"),
                password: var("SMTP_PASSWORD"),
                from: or("MAIL_FROM", "Blog <blog@localhost.localdomain>")?,
                to: or("CONTACT_TO", DEFAULT_CONTACT_TO)?,
            },
        })
    }
}

impl FromStr for Tls {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "none" => Ok(Tls::None),
            "starttls" => Ok(Tls::StartTls),
            "tls" => Ok(Tls::Tls),
            _ => Err("use none, starttls or tls"),
        }
    }
}

/// Compose passes unset variables as empty ones, so empty means unset.
fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn required(name: &str) -> anyhow::Result<String> {
    var(name).with_context(|| format!("{name} is not set"))
}

fn or<T: FromStr<Err: Display>>(name: &str, default: &str) -> anyhow::Result<T> {
    let value = var(name).unwrap_or_else(|| default.to_owned());
    value
        .parse()
        .map_err(|e| anyhow::anyhow!("{name}={value}: {e}"))
}
